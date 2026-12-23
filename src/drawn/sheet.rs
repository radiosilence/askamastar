//! What a view is written on, and where on it each part is.
//!
//! A part writes itself into the middle of whatever template it is in, and only the text as a whole knows how far along
//! that is. So what is written on is held beside the call that draws, as the page is in [`here`](crate::here).
//!
//! What is in the block of a filter is not written on it, since the filter has that first. It is given a
//! [mark](super::mark) in place of each part.

use std::cell::RefCell;
use std::fmt;
use std::future::{Future, poll_fn};
use std::mem;
use std::pin::pin;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use askama::NO_VALUES;

use super::mark::Marks;
use super::nested::{Nested as _, Place, surround};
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
    /// Where in memory its [`Pen`] is. What is given that writes straight onto this. 0 while something is loaded, since
    /// nothing is written here then.
    pen: usize,
    /// Of the innermost part that is being written, or of the view outside of any.
    marks: Marks,
}

/// What was written on a sheet, and the parts in it.
pub type Drawing = (String, Vec<Found>);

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

/// Has `write` write onto its sheet, again if a mark did not come through what had it.
fn onto(sheet: &RefCell<Sheet>, pen: &mut dyn fmt::Write, write: Write<'_>) -> askama::Result<()> {
    let around = mem::take(&mut sheet.borrow_mut().marks);
    let (start, first) = sheet.borrow().ends();
    let mut written = write(pen);
    while written.is_ok() && !sheet.borrow_mut().settle(start, first) {
        written = write(pen);
    }
    sheet.borrow_mut().marks = around;
    written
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
    /// How much there is, and how many parts.
    fn ends(&self) -> (usize, usize) {
        (self.html.len(), self.found.len())
    }

    /// Notes the parts of something that was written on a sheet of its own, and comes here next.
    fn note(&mut self, found: impl IntoIterator<Item = Found>, is_gathered: bool) {
        let (start, first) = self.ends();
        self.found.extend(found.into_iter().map(|mut part| {
            if is_gathered {
                (part.is_gathered, part.place.at) = (true, 0..0);
            }
            part.shift(start.cast_signed());
            part.place.next += first;
            part
        }));
    }

    /// What something else is given of a part that is in it, which was drawn by itself.
    fn hand(&mut self, part: Drawing) -> String {
        let is_loading = self.pen == 0;
        let given = if is_loading {
            Err(part)
        } else {
            self.marks.add(part)
        };
        given.unwrap_or_else(|(html, found)| {
            self.note(found, true);
            html
        })
    }

    /// Has the parts in place of their marks in what was written since there was this much. If they cannot be, that is
    /// taken off again.
    fn settle(&mut self, start: usize, first: usize) -> bool {
        if self.marks.is_empty() {
            return true;
        }
        let html = self.html.split_off(start);
        let mut found = self.found.split_off(first);
        for part in &mut found {
            part.shift(-start.cast_signed());
            part.place.next -= first;
        }
        let Some((html, found)) = self.marks.put((html, found)) else {
            return false;
        };
        self.note(found, false);
        self.html += &html;
        true
    }
}
