//! What is drawn for a page, with where in it each part is, and what an open page shows, for a load that takes parts of it
//! as they are.
//!
//! A part writes itself into the middle of whatever template it is in, and only the text as a whole knows how far along
//! that is. So what a page is drawn into is held beside the call that draws it, as the page is in
//! [`here`](crate::here).

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::mem;
use std::ops::Range;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use askama::NO_VALUES;
use foldhash::fast::FixedState;
use futures_util::future::join_all;
use smallvec::SmallVec;
use tracing::debug;

use crate::changes::{Moments, PAGE, is_since};
use crate::here::{Drawing, Here, Loading, during, within};
use crate::part::{AnyPart, Of, hash, same};
use crate::view::{Drawn, Node};
use crate::{Changes, Part, View};

/// A view as it was drawn.
pub struct Written {
    pub html: String,
    pub found: Vec<Found>,
}

/// A part in it, in the order they start, each followed by those inside it.
pub struct Found {
    pub part: Arc<dyn AnyPart>,
    /// `None` if it was gathered by something else before it was written here, which may have changed it.
    pub at: Option<Range<usize>>,
    /// The one after this and all those inside it.
    pub next: usize,
    pub loaded: Loaded,
}

/// How a part was loaded.
pub enum Loaded {
    /// With what is around it.
    Around,
    /// By itself, since this moment. It has what it follows, if that was asked for before it was loaded, until that is
    /// taken.
    Alone(Instant, Option<Changes>),
    /// Not at all: the open page has it, at this place among the parts of that.
    Same(usize),
}

impl Loaded {
    /// The same, with all there is to take.
    pub fn take(&mut self) -> Self {
        match self {
            Self::Around => Self::Around,
            Self::Alone(began, changes) => Self::Alone(*began, changes.take()),
            Self::Same(node) => Self::Same(*node),
        }
    }
}

/// What a page is drawn into, or a part of one that is written through something else.
struct Out(Rc<Noted>);

/// What is noted of a drawing as it is made.
#[derive(Default)]
struct Noted {
    into: RefCell<Into>,
    found: RefCell<Vec<Found>>,
}

#[derive(Default)]
struct Into {
    html: String,
    /// Where in memory the [`Out`] is. What is handed that to write to writes straight into it.
    out: usize,
}

impl fmt::Write for Out {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.into.borrow_mut().html.push_str(text);
        Ok(())
    }
}

thread_local! {
    static NOTED: RefCell<Option<Rc<Noted>>> = const { RefCell::new(None) };
}

/// Draws `view`, which is about `room` long, on the page that is `here`.
pub fn draw(here: Here, view: &dyn View, room: usize) -> askama::Result<Written> {
    /// Puts back what was there, a panic in a template included.
    struct Restore(Option<Rc<Noted>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            NOTED.set(self.0.take());
        }
    }
    let noted = Rc::new(Noted::default());
    let _restore = Restore(NOTED.replace(Some(Rc::clone(&noted))));
    let html = noted.draw(room + room / 8, |out| {
        within(here, || view.write(out, NO_VALUES))
    })?;
    Ok(Written {
        html,
        found: noted.found.take(),
    })
}

fn address(of: &dyn fmt::Write) -> usize {
    std::ptr::from_ref(of).addr()
}

impl Noted {
    fn written(&self) -> usize {
        self.into.borrow().html.len()
    }

    /// How much is written, if it is straight into what is being drawn that `dest` writes.
    fn start(&self, dest: &dyn fmt::Write) -> Option<usize> {
        let into = self.into.borrow();
        (address(dest) == into.out).then(|| into.html.len())
    }

    /// What `write` writes, which is about `room` long. Until it has, that is what is being drawn.
    fn draw(
        self: &Rc<Self>,
        room: usize,
        write: impl FnOnce(&mut dyn fmt::Write) -> askama::Result<()>,
    ) -> askama::Result<String> {
        let mut out = Out(Rc::clone(self));
        let around = self.into.replace(Into {
            html: String::with_capacity(room),
            out: address(&out),
        });
        let written = write(&mut out);
        let Into { html, .. } = self.into.replace(around);
        written.map(|()| html)
    }

    /// Writes `own` to `dest`, and says where it is if that passed it on as it is.
    ///
    /// A formatter does. What gathers it first may change it, or put it anywhere, or nowhere. Text without a tag is not
    /// enough to tell by: there may be none of it, and what escapes markup leaves it as it is.
    fn pass(
        &self,
        own: &str,
        dest: &mut dyn fmt::Write,
    ) -> Result<Option<Range<usize>>, fmt::Error> {
        let start = self.written();
        dest.write_str(own)?;
        let is_there = own.contains('<') && self.into.borrow().html.get(start..) == Some(own);
        Ok(is_there.then(|| start..start + own.len()))
    }
}

/// Writes a part, by `write`, noting where it is.
pub fn place(
    dest: &mut dyn fmt::Write,
    part: Arc<dyn AnyPart>,
    loaded: Loaded,
    write: impl FnOnce(&mut dyn fmt::Write) -> askama::Result<()>,
) -> askama::Result<()> {
    let Some(noted) = NOTED.with_borrow(Clone::clone) else {
        return write(dest);
    };
    let first = noted.found.borrow().len();
    noted.found.borrow_mut().push(Found {
        part,
        at: None,
        next: 0,
        loaded,
    });
    let start = noted.start(dest);
    let at = if let Some(start) = start {
        write(dest)?;
        Some(start..noted.written())
    } else {
        // The parts in it are where they are in what it says, wherever that goes.
        let own = noted.draw(0, write)?;
        let at = noted.pass(&own, dest)?;
        for part in &mut noted.found.borrow_mut()[first + 1..] {
            part.at = at.as_ref().and_then(|at| {
                let inside = part.at.take()?;
                Some(at.start + inside.start..at.start + inside.end)
            });
        }
        at
    };
    let mut found = noted.found.borrow_mut();
    let next = found.len();
    (found[first].at, found[first].next) = (at, next);
    Ok(())
}

/// Writes what was drawn on its own, noting where the parts in it are.
fn copy(
    dest: &mut dyn fmt::Write,
    html: &str,
    inside: impl Iterator<Item = Found>,
) -> askama::Result<()> {
    let noted = NOTED.with_borrow(Clone::clone);
    let start = noted.as_ref().and_then(|noted| noted.start(dest));
    dest.write_str(html)?;
    if let Some(noted) = noted {
        let mut found = noted.found.borrow_mut();
        let first = found.len();
        found.extend(inside.map(|part| Found {
            at: start.and_then(|start| {
                let at = part.at?;
                Some(start + at.start..start + at.end)
            }),
            next: first + part.next,
            ..part
        }));
    }
    Ok(())
}

/// What an open page shows while it, or some of it, is loaded again.
pub struct Shown {
    pub drawn: Arc<Drawn>,
    /// When it began to be loaded, but for the parts of it that have been since.
    began: Instant,
    /// Who was told of a change before this load of it.
    told: Moments,
    by_hash: OnceLock<HashMap<u64, SmallVec<[usize; 1]>, FixedState>>,
}

/// A part of it that has been loaded and drawn again by itself.
pub struct Fresh {
    /// Its place among those of the page.
    pub node: usize,
    pub began: Instant,
    pub written: Written,
}

impl Shown {
    pub fn new(drawn: Arc<Drawn>, began: Instant, told: Moments) -> Self {
        Self {
            drawn,
            began,
            told,
            by_hash: OnceLock::new(),
        }
    }

    /// The parts of the page that are likely to be the one with this hash.
    fn with_hash(&self, hash: u64) -> &[usize] {
        let by_hash = self.by_hash.get_or_init(|| {
            let mut by_hash: HashMap<u64, SmallVec<[usize; 1]>, FixedState> = HashMap::default();
            by_hash.reserve(self.drawn.nodes.len());
            for (i, node) in self.drawn.nodes.iter().enumerate() {
                by_hash.entry(node.part.hash()).or_default().push(i);
            }
            by_hash
        });
        by_hash.get(&hash).map_or(&[], SmallVec::as_slice)
    }

    /// The part of the page that is the one of this type with this key, and its place among them.
    pub fn find_same<P: Part>(&self, key: &P::Key) -> Option<(Arc<Of<P>>, usize)> {
        let mut nodes = self.with_hash(hash::<P>(key)).iter();
        nodes.find_map(|&node| Some((same::<P>(&self.drawn.nodes[node].part, key)?, node)))
    }

    /// Which part of the page `part` is, the one at `likely` if it is that.
    pub fn find(&self, part: &dyn AnyPart, likely: usize) -> Option<usize> {
        let is = |node: usize| part.is(&*self.drawn.nodes[node].part);
        if likely < self.drawn.nodes.len() && is(likely) {
            return Some(likely);
        }
        let mut nodes = self.with_hash(part.hash()).iter();
        nodes.find(|&&node| is(node)).copied()
    }

    /// Whether the page itself has changed since it was loaded.
    pub fn is_changed(&self) -> bool {
        is_since(&self.told, PAGE, self.began)
    }

    fn has_changed(&self, node: &Node) -> bool {
        is_since(&self.told, node.id, node.began)
    }

    /// Whether this part can be taken as the page has it, by all that it follows itself.
    pub fn is_known(&self, node: usize) -> bool {
        let node = &self.drawn.nodes[node];
        node.is_known && !node.is_loose && !self.has_changed(node)
    }

    /// The parts inside that one, or on the page, that have changed since they were loaded and are in no other that has,
    /// in order. For one that cannot be found by itself, this has what that was written into. `None` if any is in
    /// nothing smaller than what they are all in.
    fn changed_in(&self, around: Option<usize>) -> Option<Vec<usize>> {
        let nodes = &self.drawn.nodes;
        let mut changed = Vec::new();
        for mut node in inside(nodes, around) {
            if !self.has_changed(&nodes[node]) {
                continue;
            }
            while nodes[node].is_loose {
                debug!(
                    part = nodes[node].part.name(),
                    "loaded with what is around it: something gathers it before it is written to the page, such as a \
                     filter that makes a string of its block"
                );
                node = nodes[node]
                    .place
                    .around
                    .filter(|outer| Some(*outer) != around)?;
            }
            changed.push(node);
        }
        Some(outermost(nodes, changed))
    }

    /// Loads and draws those of the parts inside that one, or on the page, that have changed since they were loaded, all
    /// at once and nothing else. One that cannot be is left to what it is in, and `None` if what they are all in has to be
    /// loaded for that.
    pub async fn fresh(&self, here: &Here, around: Option<usize>) -> Option<Vec<Fresh>> {
        let nodes = &self.drawn.nodes;
        let mut fresh: Vec<Fresh> = Vec::new();
        let mut due = self.changed_in(around)?;
        while !due.is_empty() {
            let loads = due.iter().map(|&node| {
                let here = Here {
                    loading: Some(Arc::new(Loading {
                        node,
                        within: here.loading.clone(),
                    })),
                    ..here.clone()
                };
                let load = Arc::clone(&nodes[node].part).load();
                async move { (node, Instant::now(), during(here, load).await) }
            });
            let mut failed = Vec::new();
            for (node, began, view) in join_all(loads).await {
                let here = Here {
                    drawing: Drawing::Part,
                    ..here.clone()
                };
                let room = nodes[node].place.at.len();
                if let Ok(Ok(written)) = view.map(|view| draw(here, &*view, room)) {
                    fresh.push(Fresh {
                        node,
                        began,
                        written,
                    });
                } else {
                    let outer = nodes[node].place.around;
                    failed.push(outer.filter(|_| outer != around)?);
                }
            }
            due = outermost(nodes, failed);
            fresh.retain(|part| !due.iter().any(|&outer| is_inside(nodes, part.node, outer)));
        }
        fresh.sort_unstable_by_key(|part| part.node);
        Some(fresh)
    }

    /// Whether this part has one inside it that is being loaded now, for which it may be asked for itself.
    pub fn is_loading(&self, node: usize, loading: Option<&Loading>) -> bool {
        let mut of = loading;
        while let Some(Loading {
            node: inner,
            within,
        }) = of
        {
            if is_inside(&self.drawn.nodes, *inner, node) {
                return true;
            }
            of = within.as_deref();
        }
        false
    }

    pub fn has(&self, node: usize, part: &Arc<dyn AnyPart>) -> bool {
        let node = self.drawn.nodes.get(node);
        node.is_some_and(|node| Arc::ptr_eq(&node.part, part))
    }

    /// Writes a part as the page has it, with all that is inside it, but for those that are `fresh`.
    pub fn write(
        &self,
        node: usize,
        fresh: &mut [Fresh],
        dest: &mut dyn fmt::Write,
    ) -> askama::Result<()> {
        let nodes = &self.drawn.nodes;
        let Node {
            part, place: all, ..
        } = &nodes[node];
        match fresh {
            [] => return self.write_as_is(all.at.clone(), node..all.next, dest),
            [this] if this.node == node => return this.write(Arc::clone(part), dest),
            _ => {}
        }
        place(dest, Arc::clone(part), Loaded::Same(node), |dest| {
            let (mut at, mut next, mut left) = (all.at.start, node + 1, fresh);
            while let Some(first) = left.first() {
                let mut child = next;
                while nodes[child].place.next <= first.node {
                    child = nodes[child].place.next;
                }
                let place = &nodes[child].place;
                self.write_as_is(at..place.at.start, next..child, dest)?;
                let inside = left.partition_point(|part| part.node < place.next);
                let (inside, after) = mem::take(&mut left).split_at_mut(inside);
                self.write(child, inside, dest)?;
                (at, next, left) = (place.at.end, place.next, after);
            }
            self.write_as_is(at..all.at.end, next..all.next, dest)
        })
    }

    /// Writes some of the page as it is, with these parts in it.
    fn write_as_is(
        &self,
        at: Range<usize>,
        parts: Range<usize>,
        dest: &mut dyn fmt::Write,
    ) -> askama::Result<()> {
        let (markup, nodes) = (&self.drawn.markup, &self.drawn.nodes);
        let first = parts.start;
        let inside = parts.map(|i| {
            let Node { part, place, .. } = &nodes[i];
            Found {
                part: Arc::clone(part),
                at: (!nodes[i].is_loose).then(|| {
                    let from = markup.drawn_len(at.start..place.at.start);
                    from..from + markup.drawn_len(place.at.clone())
                }),
                next: place.next - first,
                loaded: Loaded::Same(i),
            }
        });
        copy(dest, &markup.drawn(at.clone()), inside)
    }
}

impl Fresh {
    /// Writes it. What there is to take of it goes with the first.
    fn write(&mut self, part: Arc<dyn AnyPart>, dest: &mut dyn fmt::Write) -> askama::Result<()> {
        let Written { html, found } = &mut self.written;
        place(dest, part, Loaded::Alone(self.began, None), |dest| {
            let inside = found.iter_mut().map(|found| Found {
                part: Arc::clone(&found.part),
                at: found.at.clone(),
                next: found.next,
                loaded: found.loaded.take(),
            });
            copy(dest, html, inside)
        })
    }
}

/// Those inside that one of `nodes`, or all of them.
fn inside(nodes: &[Node], around: Option<usize>) -> Range<usize> {
    around.map_or(0..nodes.len(), |node| node + 1..nodes[node].place.next)
}

fn is_inside(nodes: &[Node], node: usize, outer: usize) -> bool {
    inside(nodes, Some(outer)).contains(&node)
}

/// Those of `some` of `nodes` that are in no other of them, in order.
fn outermost(nodes: &[Node], mut some: Vec<usize>) -> Vec<usize> {
    some.sort_unstable();
    let mut next = 0;
    some.retain(|&node| {
        let is_outside = node >= next;
        if is_outside {
            next = nodes[node].place.next;
        }
        is_outside
    });
    some
}
