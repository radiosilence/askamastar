//! When what is shown may have changed, and which part of an open page that is about.

use std::any::Any;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::future::Future as _;
use std::hash::Hash;
use std::mem;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use foldhash::fast::{FixedState, RandomState};
use futures_util::stream::{BoxStream, SelectAll, Stream, StreamExt as _, unfold};
use futures_util::task::AtomicWaker;
use smallvec::SmallVec;
use tokio::sync::watch::Receiver;
use tokio::time::{self, Sleep, sleep_until};

/// When what a page shows, or a [`Part`](crate::Part) of one, may have changed, and so is to be loaded again.
///
/// It is made of the [topics](Topics::follow) that an application announces, of a stream, or of either:
///
/// ```
/// use std::time::Duration;
///
/// use askamastar::{Changes, Topics, every, watch};
/// use tokio::sync::watch::Receiver;
///
/// fn changes(topics: &Topics<&'static str>, speed: Receiver<u32>) -> Changes {
///     topics
///         .follow(["queue"])
///         .or(watch(speed))
///         .or(every(Duration::from_secs(60)))
/// }
/// ```
///
/// Any stream of `()` can be made into one with `into`. Several that come while a page is being loaded are one, and so are
/// several that come sooner than it is loaded again.
pub struct Changes(Of);

enum Of {
    Topics(Box<dyn Follow>),
    Every(Duration),
    Stream(BoxStream<'static, ()>),
    Either(Box<(Changes, Changes)>),
}

impl Changes {
    /// These and `other`.
    #[must_use]
    pub fn or(self, other: impl Into<Self>) -> Self {
        Self(Of::Either(Box::new((self, other.into()))))
    }

    /// Whether they can be asked if any has come since a moment. A stream only says so as it comes.
    fn are_known(&self) -> bool {
        match &self.0 {
            Of::Topics(_) | Of::Every(_) => true,
            Of::Stream(_) => false,
            Of::Either(both) => both.0.are_known() && both.1.are_known(),
        }
    }
}

impl<S: Stream<Item = ()> + Send + 'static> From<S> for Changes {
    fn from(stream: S) -> Self {
        Self(Of::Stream(stream.boxed()))
    }
}

/// The changes of a [`watch`](tokio::sync::watch) channel: one for each value sent, or for several sent at once.
pub fn watch<T: Send + Sync + 'static>(changed: Receiver<T>) -> Changes {
    Changes::from(unfold(changed, |mut changed| async {
        changed.changed().await.ok()?;
        Some(((), changed))
    }))
}

/// A change each time this much has passed, for what cannot say that it changed: another service that has to be asked, or
/// how long ago something was.
#[must_use]
pub fn every(period: Duration) -> Changes {
    Changes(Of::Every(period))
}

/// What an application's data is about, for telling a page of a change to what it shows and of no other.
///
/// It goes in the application's state, beside the data. What writes says what it [`changed`](Self::changed), and what
/// shows it says what it [`follow`](Self::follow)s:
///
/// ```
/// use askamastar::Topics;
///
/// #[derive(PartialEq, Eq, Hash)]
/// enum Topic {
///     /// Which jobs there are, and in what order.
///     Queue,
///     /// Whatever is said of one.
///     Job(u32),
/// }
///
/// let topics = Topics::default();
///
/// // In the `changes` of what shows job 7:
/// let changes = topics.follow([Topic::Job(7)]);
///
/// // Once a change to it is written:
/// topics.changed([Topic::Job(7)]);
/// ```
///
/// A topic takes no setting up, and little is kept of one for longer than a page follows it, so each of any number of
/// things can have its own. A clone is the same one.
///
/// Nothing is missed between reading something and following it, since a page is told of what has changed since it began
/// to be loaded.
pub struct Topics<T>(Arc<Mutex<Bus<T>>>);

struct Bus<T> {
    /// When each changed last.
    last: HashMap<T, Instant, RandomState>,
    /// What changed before this may be missing from `last`.
    complete: Instant,
    /// How many there are in `last` when the old ones are next taken out of it.
    room: usize,
    pages: Vec<Arc<Index<T>>>,
}

/// How long it is remembered that a topic changed. What began to be loaded longer ago than that is told that it did.
const REMEMBERED: Duration = Duration::from_secs(60);
const ROOM: usize = 1024;

/// What an open page follows of the topics of one application.
struct Index<T> {
    who: Mutex<HashMap<T, SmallVec<[usize; 1]>, RandomState>>,
    told: Arc<Told>,
}

impl<T> Clone for Topics<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Default for Topics<T> {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Bus {
            last: HashMap::default(),
            complete: Instant::now(),
            room: ROOM,
            pages: Vec::new(),
        })))
    }
}

impl<T: Eq + Hash + Send + Sync + 'static> Topics<T> {
    /// Says that these have changed. What changed has to be there to be read by then, so this comes after a transaction is
    /// committed.
    pub fn changed(&self, topics: impl IntoIterator<Item = T>) {
        let topics: SmallVec<[T; 1]> = topics.into_iter().collect();
        let mut told: Vec<Arc<Told>> = Vec::new();
        let mut bus = lock(&self.0);
        let now = Instant::now();
        for page in &bus.pages {
            let who = lock(&page.who);
            let mut following = topics.iter().filter_map(|topic| who.get(topic)).peekable();
            if following.peek().is_some() {
                let following = following.flatten().map(|who| (*who, now));
                lock(&page.told.who).extend(following);
                told.push(Arc::clone(&page.told));
            }
        }
        bus.last
            .extend(topics.into_iter().map(|topic| (topic, now)));
        bus.forget(now);
        drop(bus);
        // What this wakes may end, and a page that ends takes itself off the bus.
        for page in told {
            page.waker.wake();
        }
    }

    /// The changes to any of these.
    pub fn follow(&self, topics: impl IntoIterator<Item = T>) -> Changes {
        Changes(Of::Topics(Box::new(Following {
            bus: Arc::clone(&self.0),
            topics: topics.into_iter().collect(),
        })))
    }
}

impl<T: Eq + Hash> Bus<T> {
    fn forget(&mut self, now: Instant) {
        if self.last.len() < self.room {
            return;
        }
        if let Some(since) = now.checked_sub(REMEMBERED) {
            self.last.retain(|_, last| *last >= since);
            self.complete = self.complete.max(since);
        }
        self.room = ROOM.max(self.last.len() * 2);
    }

    /// Whether `topic` has changed since `began`, or may have.
    fn has_changed(&self, topic: &T, began: Instant) -> bool {
        began < self.complete || self.last.get(topic).is_some_and(|last| *last >= began)
    }
}

/// Topics that something is to follow.
struct Following<T> {
    bus: Arc<Mutex<Bus<T>>>,
    topics: SmallVec<[T; 1]>,
}

trait Follow: Send {
    fn join(self: Box<Self>, page: &mut Follows, who: usize, began: Instant);
}

impl<T: Eq + Hash + Send + Sync + 'static> Follow for Following<T> {
    fn join(self: Box<Self>, page: &mut Follows, who: usize, began: Instant) {
        let Self { bus, topics } = *self;
        let joined = page.joined.iter().find_map(|joined| {
            let joined = (&**joined as &dyn Any).downcast_ref::<Joined<T>>()?;
            Arc::ptr_eq(&joined.bus, &bus).then(|| Arc::clone(&joined.index))
        });
        let index = joined.unwrap_or_else(|| {
            let index = Arc::new(Index {
                who: Mutex::default(),
                told: Arc::clone(&page.told),
            });
            lock(&bus).pages.push(Arc::clone(&index));
            page.joined.push(Box::new(Joined {
                bus: Arc::clone(&bus),
                index: Arc::clone(&index),
            }));
            index
        });
        // Held for both, or a change could come between them and be told to nobody.
        let bus = lock(&bus);
        let mut following = lock(&index.who);
        for topic in topics {
            if bus.has_changed(&topic, began) {
                page.told.tell(who);
            }
            let following = following.entry(topic).or_default();
            if !following.contains(&who) {
                following.push(who);
            }
        }
    }
}

/// An open page's place among those that a bus tells.
struct Joined<T> {
    bus: Arc<Mutex<Bus<T>>>,
    index: Arc<Index<T>>,
}

trait Leave: Any + Send {
    /// Follows only what is for one of these.
    fn retain(&self, is_there: &dyn Fn(usize) -> bool);
}

impl<T: Eq + Hash + Send + Sync + 'static> Leave for Joined<T> {
    fn retain(&self, is_there: &dyn Fn(usize) -> bool) {
        lock(&self.index.who).retain(|_, who| {
            who.retain(|who| is_there(*who));
            !who.is_empty()
        });
    }
}

impl<T> Drop for Joined<T> {
    fn drop(&mut self) {
        let mut bus = lock(&self.bus);
        bus.pages.retain(|page| !Arc::ptr_eq(page, &self.index));
    }
}

/// Who has been told of a change, and when they last were.
#[derive(Default)]
pub struct Told {
    who: Mutex<Moments>,
    waker: AtomicWaker,
}

pub type Moments = HashMap<usize, Instant, FixedState>;

impl Told {
    fn tell(&self, who: usize) {
        lock(&self.who).insert(who, Instant::now());
    }

    /// Whether `who` has been told of one since it `began` to be loaded.
    pub fn since(&self, who: usize, began: Instant) -> bool {
        is_since(&lock(&self.who), who, began)
    }
}

/// Whether `who` is `told` of a change that what `began` to be loaded then may not have.
pub fn is_since(told: &Moments, who: usize, began: Instant) -> bool {
    told.get(&who).is_some_and(|at| *at >= began)
}

/// What an open page follows, for itself and for each part of it. Each has a number, by which it is told.
#[derive(Default)]
pub struct Follows {
    told: Arc<Told>,
    joined: Vec<Box<dyn Leave>>,
    streams: SelectAll<Followed>,
    ticks: Ticks,
}

/// The number of the page itself.
pub const PAGE: usize = 0;

struct Followed {
    who: usize,
    changes: BoxStream<'static, ()>,
}

impl Stream for Followed {
    type Item = usize;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<usize>> {
        let next = self.changes.poll_next_unpin(cx);
        next.map(|change| change.map(|()| self.who))
    }
}

/// The most that is taken of the streams at once. One that is always ready would be asked for ever.
const AT_ONCE: usize = 1024;

impl Follows {
    /// Has `who` told of `changes`, and of those there have been since it `began` to be loaded. `is_late` if they were
    /// asked for after that.
    ///
    /// Says whether they can be asked if any has come, so that what has none can be taken to be as it was loaded.
    pub fn join(&mut self, who: usize, changes: Changes, began: Instant, is_late: bool) -> bool {
        let are_known = changes.are_known();
        // A stream may have started too late to say what changed meanwhile.
        if is_late && !are_known {
            self.told.tell(who);
        }
        self.join_each(who, changes, began);
        are_known
    }

    fn join_each(&mut self, who: usize, changes: Changes, began: Instant) {
        match changes.0 {
            Of::Topics(topics) => topics.join(self, who, began),
            Of::Every(period) => self.ticks.add(who, period),
            Of::Stream(changes) => self.streams.push(Followed { who, changes }),
            Of::Either(both) => {
                self.join_each(who, both.0, began);
                self.join_each(who, both.1, began);
            }
        }
    }

    /// Whether there is nothing that could tell of a change.
    pub fn is_empty(&self) -> bool {
        self.joined.is_empty() && self.streams.is_empty() && self.ticks.next.is_empty()
    }

    /// Whether anybody has been told since this was [taken](Self::take). `None` once nobody can be.
    pub fn poll_told(&mut self, cx: &mut Context<'_>) -> Poll<Option<()>> {
        self.told.waker.register(cx.waker());
        for _ in 0..AT_ONCE {
            match self.streams.poll_next_unpin(cx) {
                Poll::Ready(Some(who)) => self.told.tell(who),
                Poll::Ready(None) | Poll::Pending => break,
            }
        }
        self.ticks.poll(cx, &self.told);
        if !lock(&self.told.who).is_empty() {
            Poll::Ready(Some(()))
        } else if self.is_empty() {
            Poll::Ready(None)
        } else {
            Poll::Pending
        }
    }

    pub fn told(&self) -> &Arc<Told> {
        &self.told
    }

    /// Who has been told since this was last asked.
    pub fn take(&self) -> Moments {
        mem::take(&mut lock(&self.told.who))
    }

    /// Forgets that these were told of a change, but for those that `have_not` got it.
    pub fn settle(&self, have_not: impl FnOnce(&Moments) -> Moments) {
        let mut told = lock(&self.told.who);
        if !told.is_empty() {
            *told = have_not(&told);
        }
    }

    /// Follows only what is for one of these from now on.
    pub fn retain(&mut self, is_there: impl Fn(usize) -> bool) {
        let streams = mem::take(&mut self.streams).into_iter();
        self.streams = streams.filter(|stream| is_there(stream.who)).collect();
        self.ticks
            .next
            .retain(|Reverse((_, who, _))| is_there(*who));
        for joined in &self.joined {
            joined.retain(&is_there);
        }
    }
}

/// Changes that come as time passes, all on one timer.
#[derive(Default)]
struct Ticks {
    /// When whom is told next, and how long after that again.
    next: BinaryHeap<Reverse<(time::Instant, usize, Duration)>>,
    timer: Option<Pin<Box<Sleep>>>,
}

impl Ticks {
    fn add(&mut self, who: usize, period: Duration) {
        // One that comes at once would come for ever.
        let period = period.max(Duration::from_millis(1));
        let at = time::Instant::now() + period;
        self.next.push(Reverse((at, who, period)));
    }

    fn poll(&mut self, cx: &mut Context<'_>, told: &Told) {
        while let Some(Reverse((at, _, _))) = self.next.peek() {
            let at = *at;
            let timer = self.timer.get_or_insert_with(|| Box::pin(sleep_until(at)));
            if timer.deadline() != at {
                timer.as_mut().reset(at);
            }
            if timer.as_mut().poll(cx).is_pending() {
                return;
            }
            let now = time::Instant::now();
            while let Some(mut next) = self.next.peek_mut().filter(|next| next.0.0 <= now) {
                let Reverse((at, who, period)) = &mut *next;
                told.tell(*who);
                *at = now + *period;
            }
        }
    }
}

/// Nothing is left half done under one of these but by a panic in an application's own `Hash` or `Eq`.
pub fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}
