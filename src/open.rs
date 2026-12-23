//! A page that somebody has open: what it is sent when something on it changes.

use std::sync::{Arc, Mutex};

use askama_datastar::{Html, Pace, PatchElements, events, paced};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::Event;
use axum::response::{IntoResponse as _, Response};
use futures_util::StreamExt as _;
use futures_util::stream::{self, unfold};

use crate::body::Stream;
use crate::drawn::{Drawn, Written};
use crate::here::{Drawing, Here};
use crate::page::{Instead, write};
use crate::until::Until;
use crate::{Changes, Page};

mod follows;
mod kept;
mod shown;
#[cfg(test)]
mod tests;

pub use follows::{Told, lock};
pub use kept::{Ticket, take};
pub use shown::{Had, Loading, Shown, had};

use follows::{Follows, PAGE, hear};
use kept::{Asked, keep};

/// A page as it was loaded, and what it follows from before that on.
pub struct Open<P: Page> {
    page: P,
    cx: P::Cx,
    stream: Stream,
    drawn: Arc<Drawn>,
    /// Asked by the stream if anybody has been told, and by what is loaded for that whom.
    follows: Arc<Mutex<Follows>>,
}

impl<P: Page> Open<P> {
    /// Loads `page`, which is at `address`.
    pub async fn load(page: P, cx: P::Cx, address: Arc<str>) -> Result<Self, Instead> {
        let mut follows = Follows::default();
        // Before the page is loaded, so that a change while it loads is drawn after it, not missed.
        let changes = page.changes(&cx).map(Changes::begun);
        let stream = Stream {
            address: Arc::clone(&address),
            is_whole: changes.is_some(),
            ticket: None,
        };
        if let Some(changes) = changes {
            follows.page(changes);
        }
        let here = Here::new(address, Drawing::Loading);
        let drawn = number(write(&page, &cx, here, 0).await?, PAGE, None, &mut follows);
        Ok(Self {
            page,
            cx,
            stream,
            drawn: Arc::new(drawn),
            follows: Arc::new(Mutex::new(follows)),
        })
    }

    /// The page, for whoever asked for it with these `headers`. If anything on it can change, this is kept for them to
    /// follow.
    pub fn show(self, headers: &HeaderMap) -> Html {
        if lock(&self.follows).is_empty() {
            return self.drawn.whole(None);
        }
        let ticket = Ticket::new();
        let stream = Stream {
            ticket,
            ..self.stream.clone()
        };
        let html = self.drawn.whole(Some(&stream));
        if let Some(ticket) = ticket {
            let asked = Asked::of(headers, &stream.address);
            let size = self.drawn.size();
            let hear = hear(Arc::clone(&self.follows));
            let follow = Box::new(|seen: &str, until| self.follow(seen, until));
            keep(ticket, asked, size, hear, follow);
        }
        html
    }

    /// Answers with what changes on it from the version that is `seen`, for as long as anybody is there to be sent it and
    /// the application goes on.
    pub fn follow(self, seen: &str, until: Option<Until>) -> Response {
        let version = self.drawn.version();
        let is_new = version != seen;
        if lock(&self.follows).is_empty() {
            // Nothing is asked for after either: the first has no address to ask, and Datastar takes the second for the
            // end.
            return if is_new {
                events([self.drawn.whole(None).patch().id(version).into()])
            } else {
                StatusCode::NO_CONTENT.into_response()
            };
        }
        let whole = || self.drawn.whole(Some(&self.stream)).patch();
        let first = is_new.then(|| whole().id(version).into());
        let told = {
            let follows = Arc::clone(&self.follows);
            stream::poll_fn(move |cx| lock(&follows).poll_told(cx))
        };
        let told = Box::pin(paced(told, Pace::default()));
        let rest = unfold((self, told), |(mut open, mut told)| async {
            loop {
                told.next().await?;
                let events = open.again().await?;
                if !events.is_empty() {
                    return Some((stream::iter(events), (open, told)));
                }
            }
        });
        let events = stream::iter(first).chain(rest.flatten());
        askama_datastar::stream(events.take_until(Until::wait(until)))
    }

    /// Loads what has changed, and says what the page is sent for it. `None` if it is over, since the page cannot be
    /// loaded.
    async fn again(&mut self) -> Option<Vec<Event>> {
        let was = self.drawn.version();
        let patches = self.change().await?;
        let version = self.drawn.version();
        if patches.is_empty() && version != was {
            // It says the same in other parts. A browser that did not know would be sent all of it when it connects again.
            return Some(vec![Event::default().event("datastar-version").id(version)]);
        }
        Some(patches.into_iter().map(Event::from).collect())
    }

    /// Makes the page what it is now, by loading no more of it than has changed, and says how that differs from what it was.
    async fn change(&mut self) -> Option<Vec<PatchElements>> {
        let told = lock(&self.follows).take();
        let shown = Arc::new(Shown::new(Arc::clone(&self.drawn), told));
        let here = Here {
            shown: Some(Arc::clone(&shown)),
            ..Here::new(Arc::clone(&self.stream.address), Drawing::Loading)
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
