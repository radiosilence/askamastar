//! What an open page shows, while it or some of it is loaded again: which parts have changed, and which can be taken as they
//! are.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};

use axum::response::{IntoResponse as _, Result};
use foldhash::fast::FixedState;
use futures_util::future::join_all;
use smallvec::SmallVec;
use tracing::debug;

use super::follows::{Moments, PAGE};
use crate::drawn::nested::Place;
use crate::drawn::{Drawn, Followed, Found, Loaded, Node, Way, Written};
use crate::here::{Here, during, here};
use crate::part::AnyPart;

#[cfg(test)]
mod tests;

/// What an open page shows.
pub struct Shown {
    drawn: Arc<Drawn>,
    /// Who was told of a change before this load of it.
    told: Moments,
    by_hash: OnceLock<HashMap<u64, SmallVec<[usize; 1]>, FixedState>>,
}

/// A part of it that is being loaded by itself.
pub struct Loading {
    /// Its place among those of the page.
    node: usize,
    /// The one whose load this is for.
    within: Option<Arc<Self>>,
}

/// A part, by its place among those of the page, that has been loaded by itself and drawn.
pub type Fresh = (usize, Written);

/// Whether so many of `all` are to be loaded that reading them together takes less. One by itself takes about as long as 32
/// that are read with others, and what reads those reads more than them.
fn are_many(due: usize, all: usize) -> bool {
    due > 32 && due > all / 32
}

/// What an open page has of a part, which it therefore follows.
pub enum Had {
    /// The part as it is now.
    Now(Written),
    /// The part as it was before something changed.
    Before,
}

/// What the page that is being loaded again has of a part. It is as it is now if nothing that the part follows has changed,
/// but for what has in the parts inside it, which are loaded for this.
pub async fn had(part: &dyn AnyPart) -> Option<Had> {
    let here = here()?;
    let shown = here.shown.as_ref()?;
    let node = shown.find(part, 0)?;
    if shown.is_as_it_was(node, here.loading.as_deref())
        && let Some(fresh) = shown.fresh(&here, Some(node)).await
    {
        return Some(Had::Now(shown.with(node, fresh)));
    }
    Some(Had::Before)
}

impl Shown {
    pub fn new(drawn: Arc<Drawn>, told: Moments) -> Self {
        Self {
            drawn,
            told,
            by_hash: OnceLock::new(),
        }
    }

    /// Which part of the page `part` is, the one at `likely` if it is that.
    pub fn find(&self, part: &dyn AnyPart, likely: usize) -> Option<usize> {
        let nodes = &self.drawn.nodes;
        let is = |node: &usize| nodes.get(*node).is_some_and(|node| part.is(&*node.part));
        if is(&likely) {
            return Some(likely);
        }
        let by_hash = self.by_hash.get_or_init(|| {
            let mut by_hash: HashMap<u64, SmallVec<[usize; 1]>, FixedState> = HashMap::default();
            by_hash.reserve(nodes.len());
            for (i, node) in nodes.iter().enumerate() {
                by_hash.entry(node.part.hash()).or_default().push(i);
            }
            by_hash
        });
        by_hash.get(&part.hash())?.iter().copied().find(is)
    }

    pub fn followed(&self, node: usize) -> Followed {
        self.drawn.nodes[node].followed
    }

    fn has_changed(&self, node: &Node) -> bool {
        let told = self.told.get(&node.followed.id);
        told.is_some_and(|at| *at >= node.began)
    }

    /// Whether nothing that this part follows itself has changed, and all the parts inside it are known.
    ///
    /// If one inside it is being loaded, and that has come to ask for this one, then this has, and has not been told yet.
    /// One in what is kept is not known, and this may be about to be written where that shows.
    fn is_as_it_was(&self, node: usize, loading: Option<&Loading>) -> bool {
        let mut loading = std::iter::successors(loading, |of| of.within.as_deref());
        let inside = self.drawn.inside(Some(node));
        let node = &self.drawn.nodes[node];
        node.followed.can_be_asked
            && node.way != Way::Gathered
            && !self.has_changed(node)
            && !self.drawn.markup.has_parts_kept(&node.place.at)
            && !loading.any(|inner| inside.contains(&inner.node))
    }

    /// What a part is directly inside of, if that is another part inside `around`.
    fn outer(&self, node: usize, around: Option<usize>) -> Option<usize> {
        let outer = self.drawn.nodes[node].place.around;
        outer.filter(|_| outer != around)
    }

    /// Those of `some` that are in no other of them, in order.
    fn outermost(&self, mut some: Vec<usize>) -> Vec<usize> {
        some.sort_unstable();
        let mut next = 0;
        some.retain(|node| {
            let is_outside = *node >= next;
            if is_outside {
                next = self.drawn.nodes[*node].place.next;
            }
            is_outside
        });
        some
    }

    /// The parts to load for all that has changed inside that one, or on the page. For one that something else had first, that
    /// is what is around it. `None` if it takes loading what they are all in.
    fn changed(&self, around: Option<usize>) -> Option<Vec<usize>> {
        let page = self.told.get(&PAGE);
        if around.is_none() && page.is_some_and(|at| *at >= self.drawn.began) {
            return None;
        }
        let nodes = &self.drawn.nodes;
        let mut changed = Vec::new();
        for mut node in self.drawn.inside(around) {
            if !self.has_changed(&nodes[node]) {
                continue;
            }
            while nodes[node].way == Way::Gathered {
                debug!(
                    part = nodes[node].part.name(),
                    "loaded with what is around it: something had it first, such as a string or a filter that does more \
                     than write its block where it goes"
                );
                node = self.outer(node, around)?;
            }
            changed.push(node);
        }
        self.fewer(self.outermost(changed), around)
    }

    /// The same as `due`, or what many of those are in and that read them together. `None` if it is what they are all in.
    fn fewer(&self, mut due: Vec<usize>, around: Option<usize>) -> Option<Vec<usize>> {
        // How many loads each takes, with all inside it that it would read. One comes after what it is in.
        let mut loads: BTreeMap<_, _> = due.iter().map(|node| (Some(*node), 1)).collect();
        while let Some((node, mut count)) = loads.pop_last() {
            if are_many(count, self.drawn.inside(node.or(around)).len()) {
                due.push(node?);
                count = 1;
            }
            if let Some(node) = node
                && self.drawn.nodes[node].part.is_read_with_others()
            {
                *loads.entry(self.outer(node, around)).or_default() += count;
            }
        }
        Some(self.outermost(due))
    }

    /// Loads and draws what has changed inside that part, or on the page, all at once and nothing else. One that cannot be
    /// is left to what it is in, and `None` if what they are all in has to be loaded.
    pub async fn fresh(&self, here: &Here, around: Option<usize>) -> Option<Vec<Fresh>> {
        let mut fresh: Vec<Fresh> = Vec::new();
        let mut due = self.changed(around)?;
        while !due.is_empty() {
            let loads = due.iter().map(|node| self.load(*node, here));
            let mut failed = Vec::new();
            for (node, loaded) in due.iter().zip(join_all(loads).await) {
                if let Some(written) = self.alone(*node, loaded) {
                    fresh.push((*node, written));
                } else {
                    failed.push(self.outer(*node, around)?);
                }
            }
            due = self.outermost(failed);
            fresh.retain(|(node, _)| {
                let mut outer = due.iter();
                !outer.any(|outer| self.drawn.inside(Some(*outer)).contains(node))
            });
        }
        fresh.sort_unstable_by_key(|(node, _)| *node);
        Some(fresh)
    }

    /// What a part that was loaded by itself says, if that can go where the part is.
    fn alone(&self, node: usize, loaded: Result<Written>) -> Option<Written> {
        let Node { part, way, .. } = &self.drawn.nodes[node];
        let part = part.name();
        let mut written = match loaded {
            Ok(written) => written,
            Err(error) => {
                let status = Err::<(), _>(error).into_response().status();
                debug!(part, %status, "loaded with what is around it: it cannot be by itself");
                return None;
            }
        };
        if *way == Way::Unknown && !written.html.is_empty() {
            debug!(
                part,
                "loaded with what is around it: it had said nothing in its block, which may do more than pass this on"
            );
            return None;
        }
        for inner in &mut written.found {
            inner.way = inner.way.max(*way);
        }
        Some(written)
    }

    async fn load(&self, node: usize, here: &Here) -> Result<Written> {
        let here = Here {
            loading: Some(Arc::new(Loading {
                node,
                within: here.loading.clone(),
            })),
            ..here.clone()
        };
        let Node { part, place, .. } = &self.drawn.nodes[node];
        during(here, Arc::clone(part).load(place.at.len())).await
    }

    /// A part as the page has it, but for these inside it.
    fn with(&self, node: usize, fresh: Vec<Fresh>) -> Written {
        let Drawn { markup, nodes, .. } = &*self.drawn;
        let inside = self.drawn.inside(Some(node));
        let Node { place, began, .. } = &nodes[node];
        let start = markup.drawn_at(place.at.start);
        let found = nodes[inside.clone()].iter().map(|part| {
            let Place { at, next, around } = &part.place;
            Found {
                part: Arc::clone(&part.part),
                place: Place {
                    at: markup.drawn_at(at.start) - start..markup.drawn_at(at.end) - start,
                    next: next - inside.start,
                    around: around.and_then(|around| around.checked_sub(inside.start)),
                },
                way: part.way,
                loaded: Loaded::Alone(part.began, None),
            }
        });
        let mut written = Written {
            html: markup.drawn(place.at.clone()).into_owned(),
            found: found.collect(),
            began: *began,
        };
        let fresh = fresh.into_iter();
        let fresh = fresh.map(|(node, part)| (node - inside.start, part));
        written.swap(fresh.collect());
        written
    }
}
