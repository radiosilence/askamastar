//! A page that somebody has open: what it is sent when something on it changes.

use std::future::pending;
use std::iter::once;
use std::mem;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use askama_datastar::{Html, Pace, paced};
use axum::response::Response;
use axum::response::sse::Event;
use futures_util::StreamExt as _;
use futures_util::stream::{self, unfold};
use tracing::debug;

use crate::Page;
use crate::body::Stream;
use crate::drawn::{Drawn, Patch, Written};
use crate::here::{Drawing, Here};
use crate::page::{Instead, write};
use crate::step;
use crate::until::Until;

mod follows;
mod kept;
mod shown;
#[cfg(test)]
mod tests;

pub use follows::{Told, lock};
pub use kept::{Asked, Was, take};
pub use shown::{Had, Loading, Shown, had};

use follows::{Follows, PAGE, hear};
use kept::{Left, Ticket, keep};

/// A page as it was loaded, and what it follows from before that on.
pub struct Open<P: Page> {
    page: P,
    cx: Arc<P::Cx>,
    stream: Stream,
    drawn: Arc<Drawn>,
    /// Asked by the stream if anybody has been told, and by what is loaded for that whom.
    follows: Arc<Mutex<Follows>>,
    /// Whether the page says when it changes, though it may be that nothing changes it now.
    says_when: bool,
}

impl<P: Page> Open<P> {
    /// Loads `page`, which is what was `asked` for.
    pub async fn load(page: P, cx: Arc<P::Cx>, asked: Asked) -> Result<Self, Instead> {
        let mut follows = Follows::default();
        // Before the page is loaded, so that a change while it loads is drawn after it, not missed.
        let changes = page.changes(&cx);
        let says_when = !changes.is_unsaid();
        let changes = changes.begun();
        let is_whole = !changes.is_empty();
        follows.page(changes);
        let here = Here::new(Arc::clone(&asked.address), Drawing::Loading);
        let drawn = number(write(&page, &cx, here, 0).await?, PAGE, None, &mut follows);
        let stream = Stream { asked, is_whole };
        Ok(Self {
            page,
            cx,
            stream,
            drawn: Arc::new(drawn),
            follows: Arc::new(Mutex::new(follows)),
            says_when,
        })
    }

    /// Whether anything on it may change at some time, if not now.
    pub fn may_change(&self) -> bool {
        self.says_when || !self.drawn.nodes.is_empty()
    }

    /// Whether anything on it can change now.
    fn is_live(&self) -> bool {
        !lock(&self.follows).is_empty()
    }

    /// The page, for whoever asked for it. If it is live, this is kept for them to follow.
    pub fn show(self) -> Html {
        let drawn = Arc::clone(&self.drawn);
        drawn.whole(self.shown().as_ref())
    }

    /// What makes the page this one that a step is taken `from`, which was drawn once more as `was`. The page itself if
    /// that is not what the browser has, or if all of it would be sent.
    pub fn step(mut self, was: Written, from: &step::From) -> Result<Response, Box<Self>> {
        let mut drawn = Drawn::once(was);
        if drawn.version() != from.seen {
            return Err(Box::new(self));
        }
        let now = Drawn::clone(&self.drawn);
        let Some(patches) = drawn.step(now, &from.address, &self.stream.asked.address) else {
            debug!(
                address = %self.stream.asked.address,
                "a step of a list that grows is sent whole: what differs from the page before takes an `id` to be sent alone"
            );
            return Err(Box::new(self));
        };
        self.drawn = Arc::new(drawn);
        let (at, version) = (Arc::clone(&self.stream.asked.address), self.drawn.version());
        Ok(step::answer(patches, &at, &version, self.shown().as_ref()))
    }

    /// Keeps this for whoever is shown it to follow, if it is live, and says where they do.
    fn shown(mut self) -> Option<Stream> {
        if !self.is_live() {
            return None;
        }
        self.stream.asked.ticket = Ticket::new();
        let (stream, size) = (self.stream.clone(), self.drawn.size());
        let hear = hear(Arc::clone(&self.follows));
        let follow = Box::new(|seen: &str, until| self.follow(seen, None, until));
        keep(stream.asked.clone(), size, hear, Was::Loaded(follow));
        Some(stream)
    }

    /// Whether a page that is opened as this one ends would follow anything.
    fn has_more(&self) -> bool {
        let parts = self.drawn.nodes.iter().map(|node| node.part.changes());
        let mut changes = once(self.page.changes(&self.cx)).chain(parts);
        changes.any(|changes| !changes.begun().is_empty())
    }

    /// What is said last on its stream. Unless nothing can change it any more, what it shows is kept for the next one.
    fn end(self) -> Vec<Event> {
        let is_over = lock(&self.follows).is_over();
        if is_over && !self.has_more() {
            // The page asks for nothing from then on. One from before it knew of this is told to wait.
            let day = Duration::from_hours(24);
            return vec![Event::default().event("datastar-over").retry(day)];
        }
        let Self { stream, drawn, .. } = self;
        let Stream { asked, is_whole } = stream;
        let size = drawn.size();
        keep(asked, size, pending(), Was::Shown(Left { drawn, is_whole }));
        Vec::new()
    }

    /// Answers with what changes on it from the version that is `seen`, for as long as anybody is there to be sent it and
    /// the application goes on. That is how it was `left`, if that is known.
    pub fn follow(mut self, seen: &str, left: Option<Left>, until: Option<Until>) -> Response {
        let first = self.since(seen, left);
        let told = {
            let follows = Arc::clone(&self.follows);
            stream::poll_fn(move |cx| lock(&follows).poll_told(cx))
        };
        let told = Box::pin(paced(told, Pace::default()));
        let rest = unfold(Some((self, told)), |open| async {
            let (mut open, mut told) = open?;
            loop {
                if told.next().await.is_none() {
                    return Some((stream::iter(open.end()), None));
                }
                let events = open.again().await?;
                if !events.is_empty() {
                    return Some((stream::iter(events), Some((open, told))));
                }
            }
        });
        let events = stream::iter(first).chain(rest.flatten());
        askama_datastar::stream(events.take_until(Until::wait(until)))
    }

    /// What a page at the version `seen` is sent to be as this is: what differs from it if that is how it was `left`, or all
    /// of this. It is told if it is followed for all that is on it by the `<body>`, which is in that alone.
    fn since(&mut self, seen: &str, left: Option<Left>) -> Vec<Event> {
        let version = self.drawn.version();
        if version == seen {
            return Vec::new();
        }
        let is_it =
            |left: &Left| left.drawn.version() == seen && left.is_whole == self.stream.is_whole;
        let Some(left) = left.filter(is_it) else {
            let whole = self.drawn.whole(Some(&self.stream));
            return vec![whole.patch().id(version).into()];
        };
        let now = Arc::unwrap_or_clone(mem::replace(&mut self.drawn, left.drawn));
        let patches = Arc::make_mut(&mut self.drawn).next(now, &self.stream);
        sent(patches, seen, version)
    }

    /// Loads what has changed, and says what the page is sent for it. `None` if it is over, since the page cannot be
    /// loaded.
    async fn again(&mut self) -> Option<Vec<Event>> {
        let was = self.drawn.version();
        let patches = self.change().await?;
        Some(sent(patches, &was, self.drawn.version()))
    }

    /// Makes the page what it is now, by loading no more of it than has changed, and says how that differs from what it was.
    async fn change(&mut self) -> Option<Vec<Patch>> {
        let told = lock(&self.follows).take();
        let shown = Arc::new(Shown::new(Arc::clone(&self.drawn), told));
        let here = Here {
            shown: Some(Arc::clone(&shown)),
            ..Here::new(Arc::clone(&self.stream.asked.address), Drawing::Loading)
        };
        // Whether the same parts are on it as were.
        let has_the_same;
        let patches = if let Some(parts) = shown.fresh(&here, None).await {
            let parts = parts.into_iter().map(|(node, written)| {
                let of = shown.followed(node).id;
                (node, self.number(written, of, &shown))
            });
            let parts: Vec<_> = parts.collect();
            let mut each = parts.iter();
            has_the_same =
                each.all(|(node, is)| is.numbers(None).eq(self.drawn.numbers(Some(*node))));
            // What they have of the page would be copied for it to be changed.
            drop((here, shown));
            Arc::make_mut(&mut self.drawn).swap(parts, &self.stream)
        } else {
            let room = self.drawn.markup.html.len();
            // Datastar opens the stream again in a second, and is told why then. Whoever deleted what the page shows is
            // on their way to another by that time, and should not be sent back to see it gone.
            let written = write(&self.page, &self.cx, here, room).await.ok()?;
            let is = self.number(written, PAGE, &shown);
            has_the_same = is.numbers(None).eq(self.drawn.numbers(None));
            drop(shown);
            Arc::make_mut(&mut self.drawn).next(is, &self.stream)
        };
        if !has_the_same {
            lock(&self.follows).retain(self.drawn.numbers(None));
        }
        Some(patches)
    }

    fn number(&self, written: Written, of: usize, shown: &Shown) -> Drawn {
        number(written, of, Some(shown), &mut lock(&self.follows))
    }
}

/// The events that make the version `was` this one.
fn sent(patches: Vec<Patch>, was: &str, version: String) -> Vec<Event> {
    if patches.is_empty() && version != was {
        // It says the same in other parts. A browser that did not know would be sent all of it when it connects again.
        return vec![Event::default().event("datastar-version").id(version)];
    }
    patches.into_iter().map(Event::from).collect()
}

/// What was `written` of the page, or of the part with this number. Each part in it is followed as it is on the page that is
/// `shown`, or from now on if it is not there.
fn number(written: Written, of: usize, shown: Option<&Shown>, follows: &mut Follows) -> Drawn {
    // Most are where they were, one after another.
    let mut likely = 0;
    Drawn::of(written, |new| {
        let known = shown.and_then(|shown| Some((shown, shown.find(new.part, likely)?)));
        let Some((shown, node)) = known else {
            let around = new.around.unwrap_or(of);
            return follows.part(new, around);
        };
        likely = node + 1;
        shown.followed(node)
    })
}
