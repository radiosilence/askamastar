//! Pages with parts, as they are written.

use std::sync::Arc;
use std::time::Instant;

use axum::response::Result;
use futures_util::future::BoxFuture;

use crate::Changes;
use crate::drawn::nested::surround;
use crate::drawn::{Found, Loaded, Place, Way, Written};
use crate::part::AnyPart;

/// A part that is never loaded.
struct Unloaded {
    is_read_with_others: bool,
}

impl AnyPart for Unloaded {
    fn hash(&self) -> u64 {
        0
    }

    fn is(&self, _: &dyn AnyPart) -> bool {
        false
    }

    fn changes(&self) -> Changes {
        unreachable!("nobody follows it")
    }

    fn is_read_with_others(&self) -> bool {
        self.is_read_with_others
    }

    fn load(self: Arc<Self>, _: usize) -> BoxFuture<'static, Result<Written>> {
        unreachable!("it is drawn already")
    }

    fn name(&self) -> &'static str {
        "a part"
    }
}

/// A part of its own, that is like no other and has the hash of every other.
pub fn unloaded(is_read_with_others: bool) -> Arc<dyn AnyPart> {
    Arc::new(Unloaded {
        is_read_with_others,
    })
}

/// A page as it is written, with parts.
#[derive(Default)]
pub struct Pages {
    pub html: String,
    found: Vec<Found>,
    /// Those that have not ended.
    open: Vec<usize>,
}

impl Pages {
    /// One with a part between every `{` and its `}`, and between every `[` and its `]` one that is read by itself. There is
    /// one for every `?` that says nothing, in something that may do more than pass on what it says next.
    pub fn of(text: &str) -> Written {
        let mut page = Self::default();
        for c in text.chars() {
            match c {
                '{' => page.start_part(true),
                '[' => page.start_part(false),
                '}' | ']' => page.end_part(),
                '?' => {
                    page.start_part(true);
                    page.found.last_mut().unwrap().way = Way::Unknown;
                    page.end_part();
                }
                _ => page.html.push(c),
            }
        }
        page.written()
    }

    pub fn start_part(&mut self, is_read_with_others: bool) {
        self.open.push(self.found.len());
        self.found.push(Found {
            part: unloaded(is_read_with_others),
            place: Place::new(self.html.len()..self.html.len()),
            way: Way::Straight,
            loaded: Loaded::Around,
        });
    }

    pub fn end_part(&mut self) {
        let next = self.found.len();
        let place = &mut self.found[self.open.pop().unwrap()].place;
        (place.at.end, place.next) = (self.html.len(), next);
    }

    pub fn written(mut self) -> Written {
        surround(&mut self.found);
        Written {
            html: self.html,
            found: self.found,
            began: Instant::now(),
        }
    }
}
