//! What a view is written on, and where on it each part is.
//!
//! A part writes itself into the middle of whatever template it is in, and only the text as a whole knows how far along
//! that is. So what is written on is held beside the call that draws, as the page is in [`here`](crate::here).
//!
//! What is in the block of a filter is written to whatever the filter gives it. If that only passes it on, a part is where
//! its text comes to. If not, the filter may make anything of what the part says.

use std::cell::RefCell;
use std::fmt;
use std::future::{Future, poll_fn};
use std::mem;
use std::pin::pin;
use std::rc::Rc;
use std::sync::Arc;

use askama::NO_VALUES;

use super::nested::{Nested as _, Place, surround};
use super::written::{Found, Loaded, Way, Written};
use crate::View;
use crate::clock::Instant;
use crate::here::holding;
use crate::part::AnyPart;

#[cfg(test)]
mod tests;

/// What is being written on.
#[derive(Default)]
struct Sheet {
    html: String,
    found: Vec<Found>,
    /// Where in memory its [`Pen`] is. `None` while something is loaded, since nothing is written here then.
    pen: Option<usize>,
    /// How many texts came here, and how many single characters.
    calls: (usize, usize),
}

/// What a template is given to write with.
struct Pen(Rc<RefCell<Sheet>>);

impl fmt::Write for Pen {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let mut sheet = self.0.borrow_mut();
        sheet.html.push_str(text);
        sheet.calls.0 += 1;
        Ok(())
    }

    fn write_char(&mut self, c: char) -> fmt::Result {
        let mut sheet = self.0.borrow_mut();
        sheet.html.push(c);
        sheet.calls.1 += 1;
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
    let (html, found) = fill(room + room / 8, |pen| {
        paste(pen, "", gathered)?;
        view.write(pen, NO_VALUES)
    })?;
    Ok(Written { html, found, began })
}

/// What `write` writes on a sheet of its own, and the parts in that.
fn fill(
    room: usize,
    write: impl FnOnce(&mut dyn fmt::Write) -> askama::Result<()>,
) -> askama::Result<(String, Vec<Found>)> {
    let sheet = Rc::<RefCell<Sheet>>::default();
    let mut pen = Pen(Rc::clone(&sheet));
    *sheet.borrow_mut() = Sheet {
        html: String::with_capacity(room),
        pen: Some(address(&pen)),
        ..Sheet::default()
    };
    holding(&SHEET, Rc::clone(&sheet), || write(&mut pen))?;
    let Sheet {
        html, mut found, ..
    } = sheet.take();
    surround(&mut found);
    Ok((html, found))
}

/// Runs `load`, with the parts that it writes itself, as into markup that it hands to a component. What it loads for has
/// them somewhere.
pub async fn gather<F: Future>(load: F) -> (F::Output, Vec<Found>) {
    let mut load = pin!(load);
    let mut gathered = Sheet::default();
    let loaded = poll_fn(|cx| {
        let sheet = Rc::new(RefCell::new(mem::take(&mut gathered)));
        let polled = holding(&SHEET, Rc::clone(&sheet), || load.as_mut().poll(cx));
        gathered = sheet.take();
        polled
    });
    (loaded.await, gathered.found)
}

/// Writes a part, by `write`, noting where it is.
pub fn place(
    pen: &mut dyn fmt::Write,
    part: &Arc<dyn AnyPart>,
    loaded: &Loaded,
    write: impl FnOnce(&mut dyn fmt::Write) -> askama::Result<()>,
) -> askama::Result<()> {
    let Some(sheet) = SHEET.with_borrow(Clone::clone) else {
        return write(pen);
    };
    if sheet.borrow().pen != Some(address(pen)) {
        let (html, found) = fill(0, |pen| place(pen, part, loaded, write))?;
        let start = sheet.borrow().html.len();
        let way = hand(&sheet, pen, &html);
        // What stops short of its end may go on as if it had not, so it is on the page.
        let known = way.unwrap_or(Way::Gathered);
        sheet.borrow_mut().note(start, known, found);
        way?;
        return Ok(());
    }
    let node = sheet.borrow_mut().start(part, loaded);
    write(pen)?;
    sheet.borrow_mut().end(node);
    Ok(())
}

/// Writes what was written on a sheet of its own, noting the parts in it.
pub fn paste(pen: &mut dyn fmt::Write, html: &str, found: &[Found]) -> askama::Result<()> {
    if let Some(sheet) = SHEET.with_borrow(Clone::clone) {
        let start = sheet.borrow().html.len();
        sheet
            .borrow_mut()
            .note(start, Way::Straight, found.iter().cloned());
    }
    Ok(pen.write_str(html)?)
}

/// Writes a part, which was drawn by itself, to something that is not the pen of this sheet, and says how it came here.
///
/// It came straight if each call did as it was made: an empty text, a single character, and the rest. A formatter passes
/// them on so. A writer that looks at the text is given a character as text and has no use for an empty one, unless it was
/// written to pass both on.
fn hand(sheet: &RefCell<Sheet>, pen: &mut dyn fmt::Write, html: &str) -> Result<Way, fmt::Error> {
    let (start, (texts, chars)) = (sheet.borrow().html.len(), sheet.borrow().calls);
    let mut rest = html.chars();
    let first = rest.next();
    pen.write_str("")?;
    if let Some(first) = first {
        pen.write_char(first)?;
    }
    let is_direct = sheet.borrow().calls == (texts + 1, chars + usize::from(first.is_some()));
    pen.write_str(rest.as_str())?;
    Ok(if !is_direct || sheet.borrow().html[start..] != *html {
        Way::Gathered
    } else if html.is_empty() {
        Way::Unknown
    } else {
        Way::Straight
    })
}

impl Sheet {
    /// Notes a part that is written next, and says which of those found it is.
    fn start(&mut self, part: &Arc<dyn AnyPart>, loaded: &Loaded) -> usize {
        let start = self.html.len();
        self.found.push(Found {
            part: Arc::clone(part),
            place: Place::new(start..start),
            way: Way::Straight,
            loaded: loaded.clone(),
        });
        self.found.len() - 1
    }

    /// Notes that it has been written.
    fn end(&mut self, node: usize) {
        let next = self.found.len();
        let place = &mut self.found[node].place;
        (place.at.end, place.next) = (self.html.len(), next);
    }

    /// Notes the parts of something that was written on a sheet of its own. It starts here, and came this way.
    fn note(&mut self, start: usize, way: Way, found: impl IntoIterator<Item = Found>) {
        let first = self.found.len();
        self.found.extend(found.into_iter().map(|mut part| {
            part.way = part.way.max(way);
            if way == Way::Gathered {
                part.place.at = 0..0;
            }
            part.shift(start.cast_signed());
            part.place.next += first;
            part
        }));
    }
}
