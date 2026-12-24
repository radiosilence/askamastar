//! A view as it was drawn, with where in it each part is.

use std::sync::{Arc, Mutex};

use super::markup::splice;
use super::nested::{self, Nested, Place, Swap};
use crate::Changes;
use crate::clock::Instant;
use crate::part::AnyPart;

/// A view as it was drawn.
pub struct Written {
    pub html: String,
    /// The parts in it.
    pub found: Vec<Found>,
    /// When what it shows began to be loaded.
    pub began: Instant,
}

/// A part in it.
#[derive(Clone)]
pub struct Found {
    pub part: Arc<dyn AnyPart>,
    pub place: Place,
    pub way: Way,
    pub loaded: Loaded,
}

/// How what a part says came to be on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    /// As it was written, and so would whatever else it said.
    Straight,
    /// It says nothing, so there was nothing to tell that by.
    Unknown,
    /// Something else had it first, and may have put it anywhere or changed it. Its place is where the page had come to by
    /// then, and is empty.
    Gathered,
}

/// How a part was loaded.
#[derive(Clone)]
pub enum Loaded {
    /// With what is around it.
    Around,
    /// By itself, since this moment. This has what it follows, if that was asked for before it was loaded.
    Alone(Instant, Option<Asked>),
}

/// What a part follows. Only the first that takes it has it.
pub type Asked = Arc<Mutex<Option<Changes>>>;

impl Nested for Found {
    fn place(&self) -> &Place {
        &self.place
    }

    fn place_mut(&mut self) -> &mut Place {
        &mut self.place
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
