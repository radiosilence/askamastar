//! A page that somebody has open: what it shows, what each part of it follows, and what it is sent when one changes.

use std::collections::HashSet;
use std::future::poll_fn;
use std::ops::Range;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use askama_datastar::{Pace, PatchElements, paced};
use axum::http::StatusCode;
use axum::response::{IntoResponse as _, Response};
use foldhash::fast::FixedState;
use futures_util::StreamExt as _;
use futures_util::future::join_all;
use futures_util::stream::{self, unfold};

use crate::Page;
use crate::changes::{Follows, PAGE, lock};
use crate::here::{Drawing, Here, during};
use crate::page::{Instead, write};
use crate::shown::{Found, Shown, Written, draw};
use crate::view::{Drawn, Node};

struct Open<P: Page> {
    page: P,
    cx: P::Cx,
    address: Arc<str>,
    drawn: Arc<Drawn>,
    /// Asked by the stream if anybody has been told, and by what is loaded for that whom.
    follows: Arc<Mutex<Follows>>,
    numbers: Numbers,
}

/// The number that each part of an open page is told by.
#[derive(Default)]
struct Numbers {
    last: u64,
}

/// A part that has been loaded and drawn, by its place among those of the page.
struct Loaded {
    node: usize,
    began: Instant,
    written: Written,
}

/// Answers with what changes on `page` from the version that is `seen`, for as long as anybody is there to be sent it.
pub async fn follow<P: Page>(
    page: P,
    cx: P::Cx,
    address: Arc<str>,
    seen: &str,
) -> Result<Response, Instead> {
    let mut follows = Follows::default();
    let began = Instant::now();
    // Before the page is loaded, so that a change while it loads is drawn after it, not missed.
    if let Some(changes) = page.changes(&cx) {
        follows.join(PAGE, changes, began, false);
    }
    let here = Here {
        address: Arc::clone(&address),
        drawing: Drawing::Loading,
        shown: None,
    };
    let written = write(&page, &cx, here, 0).await?;
    let mut numbers = Numbers::default();
    let drawn = numbers.give(written, began, None, &mut follows);
    if follows.is_empty() {
        // Which Datastar takes for the end of it, where it asks again after anything else.
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let version = drawn.version();
    let first = (version != seen).then(|| drawn.whole(Some(&address)).patch().id(version));
    let follows = Arc::new(Mutex::new(follows));
    let told = {
        let follows = Arc::clone(&follows);
        stream::poll_fn(move |cx| lock(&follows).poll_told(cx))
    };
    let open = Open {
        page,
        cx,
        address,
        drawn: Arc::new(drawn),
        follows,
        numbers,
    };
    let told = Box::pin(paced(told, Pace::default()));
    let rest = unfold((open, told), |(mut open, mut told)| async {
        loop {
            told.next().await?;
            let events = open.again().await?;
            if !events.is_empty() {
                return Some((stream::iter(events), (open, told)));
            }
        }
    });
    Ok(askama_datastar::stream(
        stream::iter(first).chain(rest.flatten()),
    ))
}

impl<P: Page> Open<P> {
    /// Loads what has changed, and says what the page is sent for it. `None` if it is over, since the page cannot be
    /// loaded.
    async fn again(&mut self) -> Option<Vec<PatchElements>> {
        let shown = {
            let follows = lock(&self.follows);
            let told = Arc::clone(follows.told());
            Arc::new(Shown::new(Arc::clone(&self.drawn), follows.take(), told))
        };
        let here = Here {
            address: Arc::clone(&self.address),
            drawing: Drawing::Part,
            shown: Some(Arc::clone(&shown)),
        };
        let parts = match shown.due() {
            Some(due) if !shown.is_due(PAGE) => self.parts(&here, due).await,
            _ => None,
        };
        let Some(parts) = parts else {
            return self.whole(here, &shown).await;
        };
        let mut were = HashSet::default();
        let mut now = Vec::with_capacity(parts.len());
        for Loaded {
            node,
            began,
            written,
        } in parts
        {
            let inside = &self.drawn.nodes[node + 1..self.drawn.nodes[node].place.next];
            were.extend(inside.iter().map(|node| node.id));
            let mut follows = lock(&self.follows);
            let part = self
                .numbers
                .give(written, began, Some(&shown), &mut follows);
            for node in &part.nodes {
                were.remove(&node.id);
            }
            now.push((node, part));
        }
        drop((here, shown));
        let events = Arc::make_mut(&mut self.drawn).swap(now, &self.address);
        self.leave(&were);
        Some(events)
    }

    /// The same for all of it.
    async fn whole(&mut self, here: Here, shown: &Arc<Shown>) -> Option<Vec<PatchElements>> {
        let here = Here {
            drawing: Drawing::Loading,
            ..here
        };
        let began = Instant::now();
        let room = self.drawn.markup.html.len();
        // Datastar opens the stream again in a second, and is told why then. Whoever deleted what the page shows is on
        // their way to another by that time, and should not be sent back to see it gone.
        let written = write(&self.page, &self.cx, here, room).await.ok()?;
        let now = {
            let mut follows = lock(&self.follows);
            self.numbers.give(written, began, Some(shown), &mut follows)
        };
        let mut were: HashSet<u64, FixedState> = ids(&self.drawn.nodes).collect();
        for id in ids(&now.nodes) {
            were.remove(&id);
        }
        let events = Arc::make_mut(&mut self.drawn).next(now, &self.address);
        self.leave(&were);
        Some(events)
    }

    /// Follows nothing more for those that `were` somewhere on the page, and are not where they were.
    fn leave(&self, were: &HashSet<u64, FixedState>) {
        if were.is_empty() {
            return;
        }
        let are: HashSet<u64, FixedState> = ids(&self.drawn.nodes).collect();
        lock(&self.follows).retain(|id| id == PAGE || are.contains(&id));
    }

    /// Loads and draws those of the parts at `due` that are in no other, all at once. One that cannot be is left to what
    /// it is in, and `None` if that is the page.
    async fn parts(&self, here: &Here, due: Vec<usize>) -> Option<Vec<Loaded>> {
        let nodes = &self.drawn.nodes;
        let within = |node: usize| -> Range<usize> { node..nodes[node].place.next };
        let mut loaded: Vec<Loaded> = Vec::new();
        let mut due = outermost(nodes, due);
        while !due.is_empty() {
            let loads = due.iter().map(|&node| {
                let part = Arc::clone(&nodes[node].part);
                async move { (node, Instant::now(), part.load().await) }
            });
            let mut around = Vec::new();
            for (node, began, view) in during(here.clone(), join_all(loads)).await {
                let room = nodes[node].place.at.len();
                match view.map(|view| draw(here.clone(), &*view, room)) {
                    Ok(Ok(written)) => loaded.push(Loaded {
                        node,
                        began,
                        written,
                    }),
                    _ => around.push(nodes[node].place.around?),
                }
            }
            due = outermost(nodes, around);
            loaded.retain(|part| !due.iter().any(|&outer| within(outer).contains(&part.node)));
        }
        loaded.sort_unstable_by_key(|part| part.node);
        Some(loaded)
    }
}

fn ids(nodes: &[Node]) -> impl Iterator<Item = u64> {
    nodes.iter().map(|node| node.id)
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

impl Numbers {
    /// What was `written`, each part of it with the number it has on the page that is `shown`, or with a new one if it is
    /// not there, which then follows what the part does. It `began` to be loaded at this moment.
    fn give(
        &mut self,
        written: Written,
        began: Instant,
        shown: Option<&Arc<Shown>>,
        follows: &mut Follows,
    ) -> Drawn {
        let mut begun: Vec<Instant> = Vec::with_capacity(written.found.len());
        // Most are where they were, one after another.
        let mut likely = 0;
        Drawn::of(written, |found: &mut Found, around| {
            let with = around.map_or(began, |around| begun[around]);
            let began = found.loaded.as_ref().map_or(with, |loaded| loaded.began);
            begun.push(began);
            let known = shown.and_then(|shown| {
                let node = found.same.or_else(|| shown.find(&*found.part, likely))?;
                Some((node, &shown.drawn.nodes[node]))
            });
            if let Some((at, node)) = known {
                likely = at + 1;
                return (node.id, node.is_known);
            }
            self.last += 1;
            let is_late = found.loaded.is_none();
            let is_known = match found.changes() {
                Some(changes) => follows.join(self.last, changes, began, is_late),
                None => false,
            };
            (self.last, is_known)
        })
    }
}
