//! A page as it was drawn, and what turns one drawing into the next. Nothing here reads data, or waits.

use std::ops::Range;
use std::sync::Arc;

use askama_datastar::Html;
use tracing::debug;

use crate::Changes;
use crate::body::{Stream, said_at, versioned};
use crate::clock::Instant;
use crate::open::lock;
use crate::part::AnyPart;

#[cfg(test)]
pub mod browser;
mod details;
mod diff;
mod digest;
mod elements;
mod html;
mod markup;
pub mod nested;
#[cfg(test)]
pub mod pages;
mod patch;
mod read;
mod same;
mod sheet;
#[cfg(test)]
mod tests;
mod written;

use details::left_open;
use diff::{FEW, Inside, Text, changes, size};
use elements::{Elements, Reread};
pub use html::{attribute, elements, tag, tag_around, tags_have};
pub use markup::{Markup, kept};
use nested::{Nested, Place, Swap};
pub use patch::Patch;
use patch::Patches;
use read::Ids;
use same::Same;
pub use sheet::{draw, gather, paste, place};
pub use written::{Found, Loaded, Way, Written};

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
    pub way: Way,
    pub followed: Followed,
    /// How many are before it, directly inside the same, that are where they were written.
    nth: usize,
    digest: u64,
}

/// How a part is followed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Followed {
    /// The number that it is told of a change by.
    pub id: usize,
    /// Whether what it follows can be asked if it has changed since a moment, so that what has not can be taken as it is.
    pub can_be_asked: bool,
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
    /// The number of the part that it is directly inside of, if that is in what was written as well.
    pub around: Option<usize>,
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
                Loaded::Alone(began, asked) => (began, asked.and_then(|asked| lock(&asked).take())),
            };
            let followed = follow(New {
                part: &*found.part,
                began,
                changes,
                around: around.map(|around| around.followed.id),
            });
            nodes.push(Node {
                part: found.part,
                place: found.place,
                began,
                way: found.way,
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

    /// How many bytes it takes, about, before anything on it has changed: all that was drawn, and for each part what that is
    /// and follows.
    pub fn size(&self) -> usize {
        self.markup.drawn_at(self.markup.html.len()) + self.nodes.len() * 256
    }

    /// The page whole, for a browser, with where that asks for what changes on it, if anything can.
    pub fn whole(&self, stream: Option<&Stream>) -> Html {
        let html = self.markup.drawn(0..self.markup.html.len());
        versioned(&html, &self.version(), stream)
    }

    /// The page whole, for one that shows what was drawn as `was`.
    fn instead(&self, was: &str, stream: &Stream) -> Patch {
        let html = left_open(self.markup.drawn(0..self.markup.html.len()), was);
        let version = self.version();
        let whole = versioned(&html, &version, Some(stream));
        Patch::Elements(whole.patch().id(version))
    }

    /// Makes it `now`, and says what a page showing it as it was is sent to show that, in order. Nothing if it does
    /// already.
    ///
    /// Whatever is sent, the page it makes is this one, but for the space that is left where something was removed.
    pub fn next(&mut self, now: Self, stream: &Stream) -> Vec<Patch> {
        let was = std::mem::replace(self, now);
        let read = was.elements.unwrap_or_else(|| Elements::of(&was.markup));
        self.after(&was.markup, read, stream)
    }

    /// The same, where all that is new is the parts at these places among [`nodes`](Self::nodes), which are in order, and in
    /// no other of them. Nothing else of the page is read, if each of them can be sent without what is around it.
    pub fn swap(&mut self, parts: Vec<(usize, Self)>, stream: &Stream) -> Vec<Patch> {
        let mut read = self
            .elements
            .take()
            .unwrap_or_else(|| Elements::of(&self.markup));
        if parts.len() <= FEW
            && let Some((rereads, patches)) = self.alone(&parts, &read)
        {
            self.put(parts);
            read.swap(rereads);
            self.elements = Some(read);
            return patches.events(self.version());
        }
        let was = self.markup.clone();
        self.put(parts);
        self.after(&was, read, stream)
    }

    /// Makes it `now`, which is at the address `to`, and says what a page showing it as it was at `from` is sent to show
    /// that, but for the address and the version. `None` if that is all of it.
    pub fn step(&mut self, now: Self, from: &str, to: &str) -> Option<Vec<Patch>> {
        let mut was = std::mem::replace(self, now);
        let (from, to) = (said_at(from), said_at(to));
        // It is in the tag of the `<body>`, which is sent only with all that is in it.
        let at = was.markup.html.find(&from)?;
        was.markup.swap(&[(at..at + from.len(), Markup::plain(to))]);
        let read = Elements::of(&was.markup);
        self.differs(&was.markup, read)
    }

    /// What a page that showed `was`, with these elements, is sent.
    fn after(&mut self, was: &Markup, read: Elements, stream: &Stream) -> Vec<Patch> {
        let sent = self.differs(was, read);
        sent.unwrap_or_else(|| vec![self.instead(&was.html, stream)])
    }

    /// The same, or `None` if that is all of the page.
    fn differs(&mut self, was: &Markup, read: Elements) -> Option<Vec<Patch>> {
        let is = &self.markup;
        let Some(same) = Same::of(&was.html, &is.html) else {
            self.elements = Some(read);
            return Some(Vec::new());
        };
        let elements = read.next(was, is, same);
        let (old, new) = (Text::of(was, &read), Text::of(is, &elements));
        let changes = changes(&Inside::all(old), &Inside::all(new), same);
        let changes = changes.filter(|all| size(all) < is.html.len());
        let sent = changes.map(|changes| {
            let mut patches = Patches::default();
            patches.add(&was.html, is, &changes);
            patches.events(self.version())
        });
        self.elements = Some(elements);
        sent
    }

    /// The elements to take the place of those in each of `parts`, and what is sent for them alone. `None` if one of them
    /// takes looking at what is around it.
    fn alone(&self, parts: &[(usize, Self)], read: &Elements) -> Option<(Vec<Reread>, Patches)> {
        let (mut added, mut patches) = (Ids::default(), Patches::default());
        let mut rereads = Vec::with_capacity(parts.len());
        for (node, now) in parts {
            let Node { place, part, .. } = &self.nodes[*node];
            let (at, was, is) = (&place.at, &self.markup, &now.markup);
            let Some(same) = Same::of(&was.html[at.clone()], &is.html) else {
                continue;
            };
            let reread = read.part(was, at, is, &mut added).and_then(|reread| {
                let old = Inside::new(Text::of(was, read), at.clone(), reread.swap.old.clone());
                let new = Inside::all(Text {
                    html: &is.html,
                    elements: &reread.swap.new,
                });
                patches.add(&was.html, is, &changes(&old, &new, same.further(at.start))?);
                Some(reread)
            });
            let Some(reread) = reread else {
                debug!(
                    part = part.name(),
                    "sent with what is around it: it takes one element around a part, with an `id` that is on the page \
                     once, for it to be sent alone"
                );
                return None;
            };
            rereads.push(reread);
        }
        Some((rereads, patches))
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
