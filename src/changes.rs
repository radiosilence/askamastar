//! When what is shown may have changed, and which part of an open page that is about.

use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use foldhash::fast::{FixedState, RandomState};
use futures_util::stream::{BoxStream, Stream, StreamExt as _, unfold};
use futures_util::task::AtomicWaker;
use smallvec::SmallVec;
use tokio::sync::watch::Receiver;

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
    Stream(BoxStream<'static, ()>),
    Either(Box<(Changes, Changes)>),
}

impl Changes {
    /// These and `other`.
    #[must_use]
    pub fn or(self, other: impl Into<Self>) -> Self {
        Self(Of::Either(Box::new((self, other.into()))))
    }

    /// Whether they can be asked if any has come since a moment. Only topics can; a stream says so as it comes.
    fn are_known(&self) -> bool {
        match &self.0 {
            Of::Topics(_) => true,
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
    Changes::from(unfold((), move |()| async move {
        tokio::time::sleep(period).await;
        Some(((), ()))
    }))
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
    who: Mutex<HashMap<T, SmallVec<[u64; 1]>, RandomState>>,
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
                lock(&page.told.who).extend(following.flatten());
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
    fn join(self: Box<Self>, page: &mut Follows, who: u64, began: Instant);
}

impl<T: Eq + Hash + Send + Sync + 'static> Follow for Following<T> {
    fn join(self: Box<Self>, page: &mut Follows, who: u64, began: Instant) {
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
                lock(&page.told.who).insert(who);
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
    fn retain(&self, is_there: &dyn Fn(u64) -> bool);
}

impl<T: Eq + Hash + Send + Sync + 'static> Leave for Joined<T> {
    fn retain(&self, is_there: &dyn Fn(u64) -> bool) {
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

/// Who has been told of a change, and is not loaded again yet.
#[derive(Default)]
pub struct Told {
    who: Mutex<HashSet<u64, FixedState>>,
    waker: AtomicWaker,
}

impl Told {
    /// Whether `who` has been told of one. It is no longer among them.
    pub fn take_one(&self, who: u64) -> bool {
        lock(&self.who).remove(&who)
    }
}

/// What an open page follows, for itself and for each part of it. Each has a number, by which it is told.
#[derive(Default)]
pub struct Follows {
    told: Arc<Told>,
    joined: Vec<Box<dyn Leave>>,
    streams: Vec<(u64, BoxStream<'static, ()>)>,
}

/// The number of the page itself.
pub const PAGE: u64 = 0;

/// The most that is taken of a stream at once. One that is always ready would be asked for ever.
const AT_ONCE: usize = 64;

impl Follows {
    /// Has `who` told of `changes`, and of those there have been since it `began` to be loaded. `is_late` if it was loaded
    /// before they were asked for.
    ///
    /// Says whether they can be asked if any has come, so that what has none can be taken to be as it was loaded.
    pub fn join(&mut self, who: u64, changes: Changes, began: Instant, is_late: bool) -> bool {
        let are_known = changes.are_known();
        // A stream may have started too late to say what changed meanwhile.
        if is_late && !are_known {
            lock(&self.told.who).insert(who);
        }
        self.join_each(who, changes, began);
        are_known
    }

    fn join_each(&mut self, who: u64, changes: Changes, began: Instant) {
        match changes.0 {
            Of::Topics(topics) => topics.join(self, who, began),
            Of::Stream(stream) => self.streams.push((who, stream)),
            Of::Either(both) => {
                self.join_each(who, both.0, began);
                self.join_each(who, both.1, began);
            }
        }
    }

    /// Whether there is nothing that could tell of a change.
    pub fn is_empty(&self) -> bool {
        self.joined.is_empty() && self.streams.is_empty()
    }

    /// Whether anybody has been told since this was [taken](Self::take). `None` once nobody can be.
    pub fn poll_told(&mut self, cx: &mut Context<'_>) -> Poll<Option<()>> {
        self.told.waker.register(cx.waker());
        let told = &self.told.who;
        self.streams.retain_mut(|(who, stream)| {
            for _ in 0..AT_ONCE {
                match stream.poll_next_unpin(cx) {
                    Poll::Ready(Some(())) => {
                        lock(told).insert(*who);
                    }
                    Poll::Ready(None) => return false,
                    Poll::Pending => break,
                }
            }
            true
        });
        if !lock(told).is_empty() {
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
    pub fn take(&self) -> HashSet<u64, FixedState> {
        std::mem::take(&mut lock(&self.told.who))
    }

    /// Follows only what is for one of these from now on.
    pub fn retain(&mut self, is_there: impl Fn(u64) -> bool) {
        self.streams.retain(|(who, _)| is_there(*who));
        for joined in &self.joined {
            joined.retain(&is_there);
        }
    }
}

/// Nothing is left half done under one of these but by a panic in an application's own `Hash` or `Eq`.
pub fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}
