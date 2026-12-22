//! A page as it was drawn, and what turns one drawing into the next. Nothing here reads data, or waits.

use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

use askama_datastar::{Html, PatchElements};
use tracing::debug;

use crate::Changes;
use crate::body::{Stream, versioned};
use crate::open::{Followed, PAGE};
use crate::part::AnyPart;

#[cfg(test)]
pub mod browser;
mod diff;
mod digest;
mod elements;
mod html;
mod markup;
pub mod nested;
mod patch;
mod same;
#[cfg(test)]
mod tests;
mod written;

use diff::{FEW, Inside, Text, changes, size};
use elements::{Element, Elements, Ids};
pub use markup::Markup;
use nested::{Nested, Place, Swap};
use patch::Patches;
use same::Same;
pub use written::{Found, Loaded, Written, draw, gather, paste, place};

/// A page as it was drawn, or part of one.
#[derive(Clone)]
pub struct Drawn {
    pub markup: Markup,
    /// The parts in it.
    pub nodes: Vec<Node>,
    /// When it began to be loaded, but for the parts of it that have been since.
    pub began: Instant,
    digest: u64,
    /// Read once they are first needed.
    elements: Option<Elements>,
}

/// A [`Part`](crate::Part) in it.
#[derive(Clone)]
pub struct Node {
    pub part: Arc<dyn AnyPart>,
    pub place: Place,
    /// When it began to be loaded. What it is told of from then on may be missing from it.
    pub began: Instant,
    /// Whether what it says next may not go where it is, since it is written through something else.
    pub is_loose: bool,
    pub followed: Followed,
    /// How many are before it, directly inside the same, that are not loose.
    nth: usize,
    digest: u64,
}

impl Nested for Node {
    fn place(&self) -> &Place {
        &self.place
    }

    fn place_mut(&mut self) -> &mut Place {
        &mut self.place
    }
}

/// A part in what was written, before it is known if the page has it already.
pub struct New<'a> {
    pub part: &'a dyn AnyPart,
    /// When it began to be loaded.
    pub began: Instant,
    /// What it follows, if that was asked for before it was loaded.
    pub changes: Option<Changes>,
    /// What it is directly inside of, by the number that is told by.
    pub around: usize,
}

impl Drawn {
    /// What was `written`, for a page that nobody follows.
    pub fn once(written: Written) -> Self {
        Self::of(written, |_| Followed::default())
    }

    /// What was `written`. `follow` says how each part of it is followed.
    pub fn of(written: Written, mut follow: impl FnMut(New<'_>) -> Followed) -> Self {
        let Written { html, found, began } = written;
        let (markup, found) = Markup::of(html, found);
        let mut nodes: Vec<Node> = Vec::with_capacity(found.len());
        for found in found {
            let around = found.place.around.map(|around| &nodes[around]);
            let (began, changes) = match found.loaded {
                Loaded::Around => (around.map_or(began, |around| around.began), None),
                Loaded::Alone(began, changes) => (began, changes),
            };
            let followed = follow(New {
                part: &*found.part,
                began,
                changes,
                around: around.map_or(PAGE, |around| around.followed.id),
            });
            nodes.push(Node {
                part: found.part,
                place: found.place,
                began,
                is_loose: found.is_loose,
                followed,
                nth: 0,
                digest: 0,
            });
        }
        let digest = digest::digest(&markup.html, &mut nodes);
        Self {
            markup,
            nodes,
            began,
            digest,
            elements: None,
        }
    }

    /// The parts inside that one, or on the page.
    pub fn inside(&self, around: Option<usize>) -> Range<usize> {
        let nodes = &self.nodes;
        around.map_or(0..nodes.len(), |node| node + 1..nodes[node].place.next)
    }

    /// The numbers by which those are told of a change.
    pub fn numbers(&self, around: Option<usize>) -> impl Iterator<Item = usize> {
        let nodes = self.nodes[self.inside(around)].iter();
        nodes.map(|node| node.followed.id)
    }

    /// Names the page, the same for the same page whichever process drew it.
    pub fn version(&self) -> String {
        format!("{:016x}", self.digest)
    }

    /// The page whole, for a browser, with where that asks for what changes on it, if anything can.
    pub fn whole(&self, stream: Option<&Stream>) -> Html {
        let html = self.markup.drawn(0..self.markup.html.len());
        versioned(&html, &self.version(), stream)
    }

    /// Makes it `now`, and says what a page showing it as it was is sent to show that, in order. Nothing if it does
    /// already.
    ///
    /// Whatever is sent, the page it makes is this one, but for the space that is left where something was removed.
    pub fn next(&mut self, now: Self, stream: &Stream) -> Vec<PatchElements> {
        let was = std::mem::replace(self, now);
        let read = was.elements.unwrap_or_else(|| elements(&was.markup));
        self.after(&was.markup, read, stream)
    }

    /// The same, where all that is new is the parts at these places among [`nodes`](Self::nodes), which are in order, and in
    /// no other of them. Nothing else of the page is read, if each of them can be sent without what is around it.
    pub fn swap(&mut self, parts: Vec<(usize, Self)>, stream: &Stream) -> Vec<PatchElements> {
        let mut read = self
            .elements
            .take()
            .unwrap_or_else(|| elements(&self.markup));
        if parts.len() <= FEW
            && let Some((swaps, patches)) = self.alone(&parts, &read)
        {
            self.put(parts);
            nested::swap(&mut read.all, swaps);
            self.elements = Some(read);
            return patches.events(self.version());
        }
        let was = self.markup.clone();
        self.put(parts);
        self.after(&was, read, stream)
    }

    /// What a page that showed `was`, with these elements, is sent.
    fn after(&mut self, was: &Markup, read: Elements, stream: &Stream) -> Vec<PatchElements> {
        let is = &self.markup;
        let keeps_the_same = was.keeps_as(&(0..was.html.len()), is);
        let Some(same) = Same::of(&was.html, &is.html) else {
            self.elements = keeps_the_same.then_some(read);
            return Vec::new();
        };
        let elements = if keeps_the_same {
            read.next(&was.html, is, same)
        } else {
            elements(is)
        };
        let (old, new) = (Text::of(was, &read), Text::of(is, &elements));
        let changes = changes(&Inside::all(old), &Inside::all(new), same);
        let sent = if let Some(changes) = changes.filter(|all| size(all) < is.html.len()) {
            let mut patches = Patches::default();
            patches.add(&was.html, is, &changes);
            patches.events(self.version())
        } else {
            vec![self.whole(Some(stream)).patch().id(self.version())]
        };
        self.elements = Some(elements);
        sent
    }

    /// What is sent for each of `parts` alone, and the elements to take the place of those in it. `None` if one of them
    /// takes looking at what is around it.
    fn alone(&self, parts: &[(usize, Self)], read: &Elements) -> Option<Alone> {
        let mut added = Ids::default();
        let mut patches = Patches::default();
        let mut swaps = Vec::with_capacity(parts.len());
        for (node, now) in parts {
            let Node { place, part, .. } = &self.nodes[*node];
            let (was, is) = (&self.markup.html[place.at.clone()], &now.markup);
            let Some(same) = Same::of(was, &is.html) else {
                if self.markup.keeps_as(&place.at, is) {
                    continue;
                }
                return None;
            };
            let swap = self.one(&place.at, is, same, read, &mut added, &mut patches);
            if swap.is_none() {
                debug!(
                    part = part.name(),
                    "sent with what is around it: it takes one element around a part, with an `id` that is on the page \
                     once, for it to be sent alone"
                );
            }
            swaps.push(swap?);
        }
        Some((swaps, patches))
    }

    /// The same for one, which is `at` this place and `is` now this.
    fn one(
        &self,
        at: &Range<usize>,
        is: &Markup,
        same: Same,
        read: &Elements,
        added: &mut Ids<String>,
        patches: &mut Patches,
    ) -> Option<Swap<Element>> {
        let was = &self.markup;
        let swap = read.part(was, at, is, added)?;
        let new = Text {
            html: &is.html,
            elements: &swap.new,
        };
        let changes = changes(
            &Inside::new(Text::of(was, read), at.clone(), swap.old.clone()),
            &Inside::all(new),
            Same {
                before: same.before + at.start,
                was_after: same.was_after + at.start,
                ..same
            },
        )?;
        patches.add(&was.html, is, &changes);
        Some(swap)
    }

    /// Puts each of `parts` in its place, in the text and among the parts.
    fn put(&mut self, parts: Vec<(usize, Self)>) {
        let mut texts = Vec::with_capacity(parts.len());
        let mut swaps = Vec::with_capacity(parts.len());
        for (node, part) in parts {
            digest::change(&mut self.digest, &mut self.nodes, node, part.digest);
            self.nodes[node].began = part.began;
            let Place { at, next, .. } = self.nodes[node].place.clone();
            swaps.push(Swap {
                at: at.clone(),
                len: part.markup.html.len(),
                old: node + 1..next,
                around: Some(node),
                new: part.nodes,
            });
            texts.push((at, part.markup));
        }
        self.markup.swap(&texts);
        nested::swap(&mut self.nodes, swaps);
    }
}

/// The elements to take the place of those in each of some parts, and what is sent for them.
type Alone = (Vec<Swap<Element>>, Patches);

fn elements(markup: &Markup) -> Elements {
    Elements::of(&markup.html, markup.ids_kept())
}
