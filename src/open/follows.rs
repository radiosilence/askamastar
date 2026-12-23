//! What an open page follows, for itself and for each part of it.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::convert::Infallible;
use std::future::{Future as _, poll_fn};
use std::mem;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use askama_datastar::Pace;
use foldhash::fast::FixedState;
use futures_util::stream::{BoxStream, SelectAll, Stream, StreamExt as _};
use futures_util::task::AtomicWaker;
use tokio::time::{self, Sleep, sleep, sleep_until};

use crate::Changes;
use crate::changes::Source;
use crate::drawn::{Followed, New};
use crate::topics::Subscription;

/// The number of the page itself.
pub const PAGE: usize = 0;

/// What an open page follows, for itself and for each part of it.
#[derive(Default)]
pub struct Follows {
    told: Arc<Told>,
    /// The number that was given last.
    last: usize,
    subscriptions: Vec<Subscription>,
    streams: SelectAll<Numbered>,
    ticks: Ticks,
    /// Those that have read something which may have changed as they did, to be loaded once more for that.
    late: Vec<usize>,
    /// Whether that is all that anything is loaded for now.
    is_again: bool,
}

/// A stream, with whom it is for.
struct Numbered {
    who: usize,
    changes: BoxStream<'static, ()>,
}

impl Stream for Numbered {
    type Item = usize;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<usize>> {
        let next = self.changes.poll_next_unpin(cx);
        next.map(|change| change.map(|()| self.who))
    }
}

/// The most that is taken of the streams at once. One that is always ready would be asked for ever.
const AT_ONCE: usize = 1024;

impl Follows {
    /// Has the page told of `changes`. It is yet to be loaded.
    pub fn page(&mut self, changes: Changes) {
        self.follow(PAGE, changes, Instant::now());
    }

    /// Has a part told of what it follows, and of what has changed of that since it began to be loaded. `around` is the number
    /// of what it is in.
    pub fn part(&mut self, new: New<'_>, around: usize) -> Followed {
        self.last += 1;
        let is_late = new.changes.is_none();
        let changes = new.changes.unwrap_or_else(|| new.part.changes());
        let can_be_asked = changes.can_be_asked();
        if is_late && !can_be_asked && !self.is_again {
            // It was read with what is around it, and may have changed since. One load of that is enough for any number, and if
            // that reads others in their place, so would the next.
            self.late.push(around);
        }
        self.follow(self.last, changes, new.began);
        Followed {
            id: self.last,
            can_be_asked,
        }
    }

    fn follow(&mut self, who: usize, changes: Changes, began: Instant) {
        for source in changes.0 {
            match source {
                Source::Every(period) => self.ticks.add(who, period),
                Source::Stream(changes) => self.streams.push(Numbered { who, changes }),
                Source::Topics(bus, topics) => {
                    let mut subscriptions = self.subscriptions.iter();
                    if let Some(subscription) = subscriptions.find(|to| to.is_to(&bus)) {
                        subscription.follow(who, &topics, began);
                    } else {
                        let subscription = Subscription::new(bus, Arc::clone(&self.told));
                        subscription.follow(who, &topics, began);
                        self.subscriptions.push(subscription);
                    }
                }
            }
        }
    }

    /// Follows only what is for the page and for the parts with these numbers from now on.
    pub fn retain(&mut self, parts: impl Iterator<Item = usize>) {
        let mut is_there = vec![false; self.last + 1];
        for id in parts.chain([PAGE]) {
            is_there[id] = true;
        }
        let streams = mem::take(&mut self.streams).into_iter();
        self.streams = streams.filter(|stream| is_there[stream.who]).collect();
        self.ticks.next.retain(|Reverse(next)| is_there[next.who]);
        for subscription in &self.subscriptions {
            subscription.retain(|who| is_there[who]);
        }
    }

    /// Whether there is nothing that could tell of a change.
    pub fn is_empty(&self) -> bool {
        self.subscriptions.is_empty() && self.streams.is_empty() && self.ticks.next.is_empty()
    }

    /// Whether anybody is to be loaded for what has been told.
    fn has_told(&self) -> bool {
        !self.late.is_empty() || !lock(&self.told.who).is_empty()
    }

    /// Whether nothing has told of a change that nobody has been loaded for, and nothing can.
    pub fn is_over(&self) -> bool {
        self.is_empty() && !self.has_told()
    }

    /// Notes whom the streams have told. It is ready once that is so many that they may never be done.
    fn poll_streams(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        for _ in 0..AT_ONCE {
            match self.streams.poll_next_unpin(cx) {
                Poll::Ready(Some(who)) => self.told.tell([who], Instant::now()),
                Poll::Ready(None) | Poll::Pending => return Poll::Pending,
            }
        }
        Poll::Ready(())
    }

    /// Whether anybody has been told since this was [taken](Self::take). `None` once nobody can be.
    pub fn poll_told(&mut self, cx: &mut Context<'_>) -> Poll<Option<()>> {
        self.told.waker.register(cx.waker());
        // Those that are not done are asked again once whom they told has been loaded.
        let _ = self.poll_streams(cx);
        self.ticks.poll(cx, &self.told);
        if self.has_told() {
            Poll::Ready(Some(()))
        } else if self.is_empty() {
            Poll::Ready(None)
        } else {
            Poll::Pending
        }
    }

    /// Who has been told since this was last asked, and who is to be loaded once more.
    pub fn take(&mut self) -> Moments {
        let mut told = mem::take(&mut *lock(&self.told.who));
        self.is_again = told.is_empty();
        let now = Instant::now();
        told.extend(self.late.drain(..).map(|who| (who, now)));
        told
    }
}

/// Notes whom the streams tell while nobody follows the page yet, since one that is not polled may keep what writes to it
/// waiting.
pub async fn hear(follows: Arc<Mutex<Follows>>) -> Infallible {
    loop {
        poll_fn(|cx| lock(&follows).poll_streams(cx)).await;
        sleep(Pace::default().throttle).await;
    }
}

/// When whom was last told of a change.
pub type Moments = HashMap<usize, Instant, FixedState>;

/// Who has been told of a change.
#[derive(Default)]
pub struct Told {
    who: Mutex<Moments>,
    waker: AtomicWaker,
}

impl Told {
    pub fn tell(&self, who: impl IntoIterator<Item = usize>, at: Instant) {
        let mut told = lock(&self.who);
        for who in who {
            // Two that come at once may come here in the other order.
            told.entry(who)
                .and_modify(|last| *last = at.max(*last))
                .or_insert(at);
        }
    }

    pub fn wake(&self) {
        self.waker.wake();
    }
}

/// Changes that come as time passes, all on one timer.
#[derive(Default)]
struct Ticks {
    next: BinaryHeap<Reverse<Tick>>,
    timer: Option<Pin<Box<Sleep>>>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Tick {
    at: time::Instant,
    who: usize,
    /// How long after that the next one is.
    period: Duration,
}

impl Ticks {
    fn add(&mut self, who: usize, period: Duration) {
        // One that comes at once would come for ever.
        let period = period.max(Duration::from_millis(1));
        let at = time::Instant::now() + period;
        self.next.push(Reverse(Tick { at, who, period }));
    }

    fn poll(&mut self, cx: &mut Context<'_>, told: &Told) {
        while let Some(Reverse(Tick { at, .. })) = self.next.peek() {
            let at = *at;
            let timer = self.timer.get_or_insert_with(|| Box::pin(sleep_until(at)));
            if timer.deadline() != at {
                timer.as_mut().reset(at);
            }
            if timer.as_mut().poll(cx).is_pending() {
                return;
            }
            let now = time::Instant::now();
            while let Some(mut next) = self.next.peek_mut().filter(|next| next.0.at <= now) {
                let Reverse(Tick { at, who, period }) = &mut *next;
                told.tell([*who], Instant::now());
                *at = now + *period;
            }
        }
    }
}

/// Only what an application wrote can panic under one of these, and nothing is half done when it is asked.
pub fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Told, lock};

    #[test]
    fn whoever_is_told_twice_was_told_at_the_later() {
        let told = Told::default();
        let earlier = Instant::now();
        let later = earlier + Duration::from_secs(1);
        told.tell([1, 2], later);
        told.tell([2, 3], earlier);
        let who = lock(&told.who);
        assert_eq!((who[&1], who[&2], who[&3]), (later, later, earlier));
    }
}
