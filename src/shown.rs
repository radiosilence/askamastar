//! What is drawn for a page, with where in it each part is, and what an open page shows, for a load that takes parts of it
//! as they are.
//!
//! A part writes itself into the middle of whatever template it is in, and only the text as a whole knows how far along
//! that is. So what a page is drawn into counts what is written, beside the call that draws it, as the page is in
//! [`here`](crate::here). One that is written into something else first, as into the block of a filter, is looked for in
//! the page once that is there.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::iter;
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
use crate::elements::{Elements, first_id};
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
    /// `None` if it was written into something else first and is not here as it was drawn, or has no `id` to be found by.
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

/// Something to be drawn into, which is all that is on the page or what a part in it says.
struct Out {
    html: String,
    noted: Rc<Noted>,
}

/// What is noted of a drawing as it is made.
#[derive(Default)]
struct Noted {
    into: RefCell<Into>,
    found: RefCell<Vec<Found>>,
}

/// What is being drawn into.
#[derive(Default)]
struct Into {
    /// Where in memory the [`Out`] is. What is handed that to write to writes straight into it.
    out: usize,
    written: usize,
    /// The parts that were written into something else, by where they are in `found`, and what each says.
    apart: Vec<(usize, String)>,
}

impl fmt::Write for Out {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.html.push_str(text);
        self.noted.into.borrow_mut().written = self.html.len();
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
    let write = |out: &mut dyn fmt::Write| within(here, || view.write(out, NO_VALUES));
    let html = noted.draw(room + room / 8, 0, write)?;
    Ok(Written {
        html,
        found: noted.found.take(),
    })
}

fn address(of: &dyn fmt::Write) -> usize {
    std::ptr::from_ref(of).addr()
}

impl Noted {
    /// How much is written, if it is straight into what is being drawn that `dest` writes.
    fn start(&self, dest: &dyn fmt::Write) -> Option<usize> {
        let into = self.into.borrow();
        (address(dest) == into.out).then_some(into.written)
    }

    /// What `write` writes, which is about `room` long, with the parts in it, from the one at `first` on, where they are
    /// in that.
    fn draw(
        self: &Rc<Self>,
        room: usize,
        first: usize,
        write: impl FnOnce(&mut dyn fmt::Write) -> askama::Result<()>,
    ) -> askama::Result<String> {
        let mut out = Out {
            html: String::with_capacity(room),
            noted: Rc::clone(self),
        };
        let around = self.into.replace(Into {
            out: address(&out),
            ..Into::default()
        });
        let written = write(&mut out);
        let Into { apart, .. } = self.into.replace(around);
        written?;
        if !apart.is_empty() {
            find(&out.html, apart, &mut self.found.borrow_mut(), first);
        }
        Ok(out.html)
    }
}

/// Finds in `html` those of the parts `found` in it, from the one at `first` on, that were written `apart`.
///
/// Whatever it was written into may have changed it, repeated it or left it out. So it is only where the first `id` in it
/// is on the one element that has it, and everything around that is what it says.
fn find(html: &str, apart: Vec<(usize, String)>, found: &mut [Found], first: usize) {
    let elements = Elements::of(html, iter::empty());
    let by_id = elements.all.iter().map(|element| {
        let id = &html[element.id.clone()];
        (id, element.place.at.start)
    });
    let by_id: HashMap<&str, usize, FixedState> = by_id.collect();
    for (part, own) in apart {
        let at = first_id(&own).and_then(|(id, before)| {
            let start = by_id.get(id)?.checked_sub(before)?;
            let at = start..start + own.len();
            (html.get(at.clone()) == Some(&*own)).then_some(at)
        });
        let next = found[part].next;
        for inside in &mut found[part + 1..next] {
            let start = at.as_ref().map(|at| at.start);
            inside.at = start.and_then(|start| {
                let at = inside.at.take()?;
                Some(start + at.start..start + at.end)
            });
        }
        found[part].at = at;
    }
    // They may have been put here in another order than they were written in.
    let (mut part, mut end) = (first, 0);
    while part < found.len() {
        let next = found[part].next;
        match &found[part].at {
            Some(at) if at.start < end => {
                for part in &mut found[part..next] {
                    part.at = None;
                }
            }
            Some(at) => end = at.end,
            None => {}
        }
        part = next;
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
    let start = noted.start(dest);
    let first = noted.found.borrow().len();
    noted.found.borrow_mut().push(Found {
        part,
        at: None,
        next: 0,
        loaded,
    });
    let own = if start.is_some() {
        write(dest)?;
        None
    } else {
        let own = noted.draw(0, first + 1, write)?;
        dest.write_str(&own)?;
        Some(own)
    };
    let mut found = noted.found.borrow_mut();
    let next = found.len();
    found[first].next = next;
    let mut into = noted.into.borrow_mut();
    match own {
        None => found[first].at = start.map(|start| start..into.written),
        Some(own) => into.apart.push((first, own)),
    }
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
                    "loaded with what is around it: it was written through something else, as the block of a filter, and \
                     is not on the page as it was drawn, once, by an `id` in it"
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
