//! What a view is written on, and where on it each part is.
//!
//! A part writes itself into the middle of whatever template it is in, and only the text as a whole knows how far along
//! that is. So what is written on is held beside the call that draws, as the page is in [`here`](crate::here).
//!
//! What is in the block of a filter is not written on it. The filter has that first, and what it makes of it may depend on
//! all that is there, so it could be something else once a part in it says something else. So the filter is given a [`mark`]
//! in place of each part, and the part goes where that ends up.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::future::{Future, poll_fn};
use std::mem;
use std::ops::Range;
use std::pin::pin;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use askama::NO_VALUES;
use foldhash::fast::FixedState;

use super::mark::{mark, marks};
use super::markup::splice;
use super::nested::{self, Nested as _, Place, Swap, surround};
use super::written::{Found, Loaded, Written};
use crate::View;
use crate::here::holding;
use crate::part::AnyPart;

#[cfg(test)]
mod tests;

/// What is being written on.
#[derive(Default)]
struct Sheet {
    html: String,
    found: Vec<Found>,
    /// Where in memory its [`Pen`] is. What is handed that writes straight onto it. 0 while something is loaded, since nothing
    /// is written on it then.
    pen: usize,
    handed: Handed,
}

/// The parts that something else was handed in the innermost one that is being written, or if that is none in what is.
#[derive(Default)]
struct Handed {
    /// Those that a mark stands for, by what that says, each as it was drawn by itself.
    marked: HashMap<u64, Drawing, FixedState>,
    /// Those whose mark was changed or left out by what had it. It is given what they say.
    lost: HashSet<u64, FixedState>,
}

/// What was written on a sheet, and the parts in it.
type Drawing = (String, Vec<Found>);

/// What writes something, the same each time.
type Write<'a> = &'a dyn Fn(&mut dyn fmt::Write) -> askama::Result<()>;

/// What a template is given to write with.
struct Pen(Rc<RefCell<Sheet>>);

impl fmt::Write for Pen {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.borrow_mut().html.push_str(text);
        Ok(())
    }
}

fn address(pen: &dyn fmt::Write) -> usize {
    std::ptr::from_ref(pen).addr()
}

thread_local! {
    static SHEET: RefCell<Option<Rc<RefCell<Sheet>>>> = const { RefCell::new(None) };
}

/// Draws `view`, of which this was `gathered` as it was loaded, and which is about `room` long.
pub fn draw(
    view: &dyn View,
    gathered: &[Found],
    began: Instant,
    room: usize,
) -> askama::Result<Written> {
    let (html, found) = fill(room + room / 8, &|pen| {
        paste(pen, "", gathered)?;
        view.write(pen, NO_VALUES)
    })?;
    Ok(Written { html, found, began })
}

/// What `write` writes on a sheet of its own.
fn fill(room: usize, write: Write<'_>) -> askama::Result<Drawing> {
    let sheet = Rc::<RefCell<Sheet>>::default();
    let mut pen = Pen(Rc::clone(&sheet));
    *sheet.borrow_mut() = Sheet {
        html: String::with_capacity(room),
        pen: address(&pen),
        ..Sheet::default()
    };
    holding(&SHEET, Rc::clone(&sheet), || onto(&sheet, &mut pen, write))?;
    let Sheet {
        html, mut found, ..
    } = sheet.take();
    surround(&mut found);
    Ok((html, found))
}

/// Has `write` write onto its sheet, again if what it hands on there takes that.
fn onto(sheet: &RefCell<Sheet>, pen: &mut dyn fmt::Write, write: Write<'_>) -> askama::Result<()> {
    let (start, first, around) = {
        let Sheet {
            html,
            found,
            handed,
            ..
        } = &mut *sheet.borrow_mut();
        (html.len(), found.len(), mem::take(handed))
    };
    write(pen)?;
    while !sheet.borrow_mut().settle(start, first) {
        write(pen)?;
    }
    sheet.borrow_mut().handed = around;
    Ok(())
}

/// Runs `load`, with the parts that it writes itself, as into markup that it hands to a component. What it loads for has
/// them somewhere.
pub async fn gather<F: Future>(load: F) -> (F::Output, Vec<Found>) {
    let mut load = pin!(load);
    let mut gathered = Sheet::default();
    let loaded = poll_fn(|cx| {
        let sheet = Rc::<RefCell<Sheet>>::default();
        let polled = holding(&SHEET, Rc::clone(&sheet), || load.as_mut().poll(cx));
        gathered.note(sheet.take().found, true);
        polled
    });
    (loaded.await, gathered.found)
}

/// Writes a part, by `write`, noting where it is.
pub fn place(
    pen: &mut dyn fmt::Write,
    part: &Arc<dyn AnyPart>,
    loaded: &Loaded,
    write: Write<'_>,
) -> askama::Result<()> {
    let Some(sheet) = SHEET.with_borrow(Clone::clone) else {
        return write(pen);
    };
    if sheet.borrow().pen != address(pen) {
        let drawing = fill(0, &|pen| place(pen, part, loaded, write))?;
        let given = sheet.borrow_mut().hand(drawing);
        return Ok(pen.write_str(&given)?);
    }
    let node = {
        let Sheet { html, found, .. } = &mut *sheet.borrow_mut();
        found.push(Found {
            part: Arc::clone(part),
            place: Place::new(html.len()..html.len()),
            is_gathered: false,
            loaded: loaded.clone(),
        });
        found.len() - 1
    };
    onto(&sheet, pen, write)?;
    let Sheet { html, found, .. } = &mut *sheet.borrow_mut();
    let next = found.len();
    let place = &mut found[node].place;
    (place.at.end, place.next) = (html.len(), next);
    Ok(())
}

/// Writes what was written on a sheet of its own, noting the parts in it.
pub fn paste(pen: &mut dyn fmt::Write, html: &str, found: &[Found]) -> askama::Result<()> {
    if let Some(sheet) = SHEET.with_borrow(Clone::clone) {
        sheet.borrow_mut().note(found.iter().cloned(), false);
    }
    Ok(pen.write_str(html)?)
}

impl Sheet {
    /// Notes the parts of something that was written on a sheet of its own, and comes here next.
    fn note(&mut self, found: impl IntoIterator<Item = Found>, is_gathered: bool) {
        let (start, first) = (self.html.len(), self.found.len());
        self.found.extend(found.into_iter().map(|mut part| {
            if is_gathered {
                (part.is_gathered, part.place.at) = (true, 0..0);
            }
            part.shift(start.cast_signed());
            part.place.next += first;
            part
        }));
    }

    /// Takes a part, as it was drawn by itself, that is written in something else, and says what that is given.
    fn hand(&mut self, (html, found): Drawing) -> String {
        let Handed { marked, lost } = &mut self.handed;
        let part = &found[0].part;
        let name = part.hash();
        let is_another = |(_, marked): &Drawing| !marked[0].part.is(&**part);
        if self.pen == 0 || lost.contains(&name) || marked.get(&name).is_some_and(is_another) {
            self.note(found, true);
            return html;
        }
        marked.insert(name, (html, found));
        mark(name)
    }

    /// Puts each part that was handed on since there was this much here where its mark is. If a mark is not there, or is not as
    /// it was, this takes off all that was written since, to be written again.
    fn settle(&mut self, start: usize, first: usize) -> bool {
        let Handed { marked, lost } = &mut self.handed;
        if marked.is_empty() {
            return true;
        }
        let marked = mem::take(marked);
        let mut html = self.html.split_off(start);
        let mut found = self.found.split_off(first);
        for part in &mut found {
            part.shift(-start.cast_signed());
            part.place.next -= first;
        }
        surround(&mut found);

        let before = |end: usize| found.partition_point(|part| part.place.at.start < end);
        let (mut missing, mut changed) =
            (marked.keys().copied().collect::<HashSet<_>>(), Vec::new());
        let (mut texts, mut swaps) = (Vec::new(), Vec::new());
        for (name, at) in marks(&html) {
            let Some((html, new)) = marked.get(&name) else {
                continue;
            };
            // What was gathered while some of it was on the page has no place in it.
            let is_apart = |at: &Range<usize>| before(at.start + 1) == before(at.end);
            let Some(at) = at.filter(is_apart) else {
                changed.push(name);
                continue;
            };
            missing.remove(&name);
            let next = before(at.end);
            let mut around = next.checked_sub(1);
            while let Some(outer) = around.map(|outer| &found[outer].place)
                && outer.at.end <= at.start
            {
                around = outer.around;
            }
            swaps.push(Swap {
                at: at.clone(),
                len: html.len(),
                old: next..next,
                around,
                new: new.clone(),
            });
            texts.push((at, html));
        }
        if !missing.is_empty() || !changed.is_empty() {
            lost.extend(missing.into_iter().chain(changed));
            return false;
        }
        splice(&mut html, &texts);
        nested::swap(&mut found, swaps);
        self.note(found, false);
        self.html += &html;
        true
    }
}
