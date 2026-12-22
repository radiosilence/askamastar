//! What is written as a view is drawn, and where in it each part is.
//!
//! A part writes itself into the middle of whatever template it is in, and only the text as a whole knows how far along
//! that is. So what is written on is held beside the call that draws, as the page is in [`here`](crate::here).

use std::cell::RefCell;
use std::fmt;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use askama::NO_VALUES;

use super::markup::splice;
use super::nested::{self, Nested, Place, Swap, surround};
use crate::here::holding;
use crate::part::AnyPart;
use crate::{Changes, View};

/// A view as it was drawn.
pub struct Written {
    pub html: String,
    /// The parts in it.
    pub found: Vec<Found>,
    /// When what it shows began to be loaded.
    pub began: Instant,
}

/// A part in it.
pub struct Found {
    pub part: Arc<dyn AnyPart>,
    pub place: Place,
    pub hold: Hold,
    pub loaded: Loaded,
}

/// How a part is held at its place. What is inside one is held no better than that is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hold {
    /// It is there, and so will be whatever it says next.
    Firm,
    /// It is there, but what it was written through may not pass on what it says next: text without markup in it is the same
    /// once it is escaped.
    Loose,
    /// Something gathered it, and it could be anywhere or be changed. Its place is where that was handed it, and is empty.
    Gathered,
}

/// How a part was loaded.
pub enum Loaded {
    /// With what is around it.
    Around,
    /// By itself, since this moment. This has what it follows, if that was asked for before it was loaded.
    Alone(Instant, Option<Changes>),
}

impl Nested for Found {
    fn place(&self) -> &Place {
        &self.place
    }

    fn place_mut(&mut self) -> &mut Place {
        &mut self.place
    }
}

impl Found {
    /// The same, with all that only one can have.
    fn take(&mut self) -> Self {
        Self {
            part: Arc::clone(&self.part),
            place: self.place.clone(),
            hold: self.hold,
            loaded: match &mut self.loaded {
                Loaded::Around => Loaded::Around,
                Loaded::Alone(began, changes) => Loaded::Alone(*began, changes.take()),
            },
        }
    }
}

impl Written {
    /// Puts each of `parts` where the one is that it was, by its place among those here. They are in order, and in no
    /// other of them.
    pub fn swap(&mut self, parts: Vec<(usize, Self)>) {
        let mut texts = Vec::with_capacity(parts.len());
        let mut swaps = Vec::with_capacity(parts.len());
        for (node, part) in parts {
            self.found[node].loaded = Loaded::Alone(part.began, None);
            let Place { at, next, .. } = self.found[node].place.clone();
            swaps.push(Swap {
                at: at.clone(),
                len: part.html.len(),
                old: node + 1..next,
                around: Some(node),
                new: part.found,
            });
            texts.push((at, part.html));
        }
        splice(&mut self.html, &texts);
        nested::swap(&mut self.found, swaps);
    }
}

/// What is being written on.
#[derive(Default)]
struct Sheet {
    html: String,
    found: Vec<Found>,
    /// Where in memory its [`Pen`] is. What is handed that writes straight onto it.
    pen: usize,
}

/// What a template is given to write with.
struct Pen(Rc<RefCell<Sheet>>);

impl fmt::Write for Pen {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.borrow_mut().html.push_str(text);
        Ok(())
    }
}

thread_local! {
    static SHEET: RefCell<Option<Rc<RefCell<Sheet>>>> = const { RefCell::new(None) };
}

fn address(pen: &dyn fmt::Write) -> usize {
    std::ptr::from_ref(pen).addr()
}

/// Draws `view`, of which this was `gathered` as it was loaded, and which is about `room` long.
pub fn draw(
    view: &dyn View,
    mut gathered: Vec<Found>,
    began: Instant,
    room: usize,
) -> askama::Result<Written> {
    let (html, mut found) = fill(room + room / 8, |pen| {
        paste(pen, "", &mut gathered)?;
        view.write(pen, NO_VALUES)
    })?;
    surround(&mut found);
    Ok(Written { html, found, began })
}

/// What `write` writes on a sheet of its own.
fn fill(
    room: usize,
    write: impl FnOnce(&mut dyn fmt::Write) -> askama::Result<()>,
) -> askama::Result<(String, Vec<Found>)> {
    let sheet = Rc::<RefCell<Sheet>>::default();
    let mut pen = Pen(Rc::clone(&sheet));
    *sheet.borrow_mut() = Sheet {
        html: String::with_capacity(room),
        found: Vec::new(),
        pen: address(&pen),
    };
    holding(&SHEET, Rc::clone(&sheet), || write(&mut pen))?;
    let Sheet { html, found, .. } = sheet.take();
    Ok((html, found))
}

/// Runs `load`, with the parts that it writes itself, as into markup that it hands to a component. What it loads for has
/// them somewhere.
pub async fn gather<F: Future>(load: F) -> (F::Output, Vec<Found>) {
    let mut load = pin!(load);
    let mut gathered = Sheet::default();
    let loaded = poll_fn(|cx| {
        // Nothing is written onto this one, so all that is written meanwhile is taken for gathered.
        let sheet = Rc::<RefCell<Sheet>>::default();
        let polled = holding(&SHEET, Rc::clone(&sheet), || load.as_mut().poll(cx));
        gathered.note(sheet.take().found, 0, Hold::Gathered);
        polled
    });
    (loaded.await, gathered.found)
}

impl Sheet {
    /// Notes the parts of something that was written on a sheet of its own, and is here from `start` on, held like this.
    fn note(&mut self, found: impl IntoIterator<Item = Found>, start: usize, hold: Hold) {
        let first = self.found.len();
        self.found.extend(found.into_iter().map(|mut part| {
            part.hold = part.hold.max(hold);
            if hold == Hold::Gathered {
                part.place.at = 0..0;
            }
            part.shift(start.cast_signed());
            part.place.next += first;
            part
        }));
    }
}

/// Writes a part, by `write`, noting where it is.
pub fn place(
    pen: &mut dyn fmt::Write,
    part: Arc<dyn AnyPart>,
    loaded: Loaded,
    write: impl FnOnce(&mut dyn fmt::Write) -> askama::Result<()>,
) -> askama::Result<()> {
    let Some(sheet) = SHEET.with_borrow(Clone::clone) else {
        return write(pen);
    };
    let (start, node, is_straight) = {
        let sheet = &mut *sheet.borrow_mut();
        let start = sheet.html.len();
        sheet.found.push(Found {
            part,
            place: Place::new(start..start),
            hold: Hold::Firm,
            loaded,
        });
        (start, sheet.found.len() - 1, sheet.pen == address(pen))
    };
    if is_straight {
        write(pen)?;
        let Sheet { html, found, .. } = &mut *sheet.borrow_mut();
        let next = found.len();
        let place = &mut found[node].place;
        (place.at.end, place.next) = (html.len(), next);
        return Ok(());
    }
    // What this is written to may pass it on, as a formatter does, or gather it to do anything with.
    let (html, found) = fill(0, write)?;
    pen.write_str(&html)?;
    let sheet = &mut *sheet.borrow_mut();
    let hold = if sheet.html.get(start..) != Some(&html) {
        Hold::Gathered
    } else if html.contains('<') {
        Hold::Firm
    } else {
        Hold::Loose
    };
    sheet.note(found, start, hold);
    let next = sheet.found.len();
    let this = &mut sheet.found[node];
    (this.hold, this.place.next) = (hold, next);
    if hold != Hold::Gathered {
        this.place.at.end += html.len();
    }
    Ok(())
}

/// Writes what was written on a sheet of its own, noting the parts in it.
pub fn paste(pen: &mut dyn fmt::Write, html: &str, found: &mut [Found]) -> askama::Result<()> {
    if let Some(sheet) = SHEET.with_borrow(Clone::clone) {
        let sheet = &mut *sheet.borrow_mut();
        let start = sheet.html.len();
        sheet.note(found.iter_mut().map(Found::take), start, Hold::Firm);
    }
    Ok(pen.write_str(html)?)
}
