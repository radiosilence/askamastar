//! What an application's data is about, and which open pages show it.

use std::collections::HashMap;
use std::hash::{BuildHasher as _, Hash};
use std::marker::PhantomData;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use foldhash::fast::FixedState;
use foldhash::quality::RandomState;
use serde::Serialize;
use smallvec::SmallVec;

use crate::Changes;
use crate::changes::Source;
use crate::clock::Instant;
use crate::open::{Told, lock};

mod exchange;
#[cfg(feature = "redis")]
mod redis;

pub use exchange::Exchange;

use exchange::Teller;

/// What an application's data is about, for telling a page of a change to what it shows and of no other.
///
/// It goes in the application's state, beside the data. What writes says what it [`changed`](Self::changed), and what
/// shows it says what it [`follow`](Self::follow)s:
///
/// ```
/// use askamastar::Topics;
///
/// #[derive(Hash)]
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
///
/// These tell the pages that are open in this process. An application that runs as several has [`redis`](Self::redis) in
/// place of `default`, or anything else that can carry a message between them, with [`shared`](Self::shared). Only the place
/// where they are made differs.
pub struct Topics<T> {
    bus: Arc<Bus>,
    shared: Option<Shared<T>>,
    of: PhantomData<fn(T)>,
}

/// What it takes for other processes to be told.
struct Shared<T> {
    /// What a topic is called in all of them.
    name: fn(&T) -> String,
    teller: Arc<Teller>,
}

impl<T> Clone for Topics<T> {
    fn clone(&self) -> Self {
        Self {
            bus: Arc::clone(&self.bus),
            shared: self.shared.as_ref().map(|shared| Shared {
                name: shared.name,
                teller: Arc::clone(&shared.teller),
            }),
            of: PhantomData,
        }
    }
}

impl<T> Default for Topics<T> {
    fn default() -> Self {
        Self {
            bus: Arc::default(),
            shared: None,
            of: PhantomData,
        }
    }
}

impl<T: Hash> Topics<T> {
    /// Says that these have changed. What changed has to be there to be read by then, so this comes after a transaction is
    /// committed.
    pub fn changed(&self, topics: impl IntoIterator<Item = T>) {
        let Some(Shared { name, teller }) = &self.shared else {
            return self.bus.changed(&self.numbers(topics));
        };
        let names: Vec<String> = topics.into_iter().map(|topic| name(&topic)).collect();
        self.bus.changed(&self.bus.named(&names));
        teller.tell(names);
    }

    /// The changes to any of these, which is nothing if there are none.
    pub fn follow(&self, topics: impl IntoIterator<Item = T>) -> Changes {
        let topics = self.numbers(topics);
        if topics.is_empty() {
            return Changes::default();
        }
        Changes::of(Source::Topics(Arc::clone(&self.bus), topics))
    }

    fn numbers(&self, topics: impl IntoIterator<Item = T>) -> SmallVec<[u64; 1]> {
        let topics = topics.into_iter();
        match &self.shared {
            None => topics.map(|topic| self.bus.by.hash_one(topic)).collect(),
            Some(Shared { name, .. }) => {
                let names = topics.map(|topic| name(&topic));
                names.map(|name| self.bus.by.hash_one(name)).collect()
            }
        }
    }
}

impl<T: Hash + Serialize> Topics<T> {
    /// Topics that several processes share, and what carries the changes between them:
    ///
    /// ```
    /// use askamastar::{Exchange, Topics};
    /// use serde::Serialize;
    /// # struct Channel;
    /// # impl Channel {
    /// #     async fn send(&self, _: String) {}
    /// #     async fn next(&mut self) -> Option<String> { std::future::pending().await }
    /// # }
    ///
    /// #[derive(Hash, Serialize)]
    /// enum Topic {
    ///     Queue,
    ///     Job(u32),
    /// }
    ///
    /// # async fn start(channel: Channel) {
    /// let (topics, exchange) = Topics::<Topic>::shared();
    /// tokio::spawn(carry(channel, exchange));
    /// # }
    ///
    /// /// `channel` gives each process what any of them sends.
    /// async fn carry(mut channel: Channel, mut exchange: Exchange) {
    ///     // It is listened to from here on, and what was sent before that is lost.
    ///     exchange.missed();
    ///     loop {
    ///         tokio::select! {
    ///             Some(message) = channel.next() => exchange.hear(&message),
    ///             message = exchange.next() => match message {
    ///                 Some(message) => channel.send(message).await,
    ///                 None => return,
    ///             },
    ///         }
    ///     }
    /// }
    /// ```
    ///
    /// The other processes are told which topics changed and no more, and load what their pages show from data that all of
    /// them share. A page in this one is told at once, and `changed` waits for nothing.
    ///
    /// A topic is called what it is as JSON, so that is what has to stay the same while one version of the application takes
    /// over from another. A page that is open in one that calls it something else shows the change when its stream next
    /// opens, within a minute.
    #[must_use]
    pub fn shared() -> (Self, Exchange) {
        let bus = Arc::default();
        let (teller, exchange) = exchange::exchange(Arc::clone(&bus));
        let shared = Shared {
            // Any that JSON has no way to write are one topic, whose pages are told of each.
            name: |topic| serde_json::to_string(topic).unwrap_or_default(),
            teller: Arc::new(teller),
        };
        let topics = Self {
            bus,
            shared: Some(shared),
            of: PhantomData,
        };
        (topics, exchange)
    }
}

/// What tells open pages of changes to topics. It has a number for each, and two with the same are told of together: once in
/// a very long while, something is loaded that has not changed.
pub struct Bus {
    by: RandomState,
    known: Mutex<Known>,
}

struct Known {
    /// When each changed last.
    last: HashMap<u64, Instant, FixedState>,
    /// What changed before this may be missing from `last`.
    complete: Instant,
    /// How many there are in `last` when the old ones are next taken out of it.
    room: usize,
    pages: Vec<Arc<Following>>,
}

/// What an open page follows.
struct Following {
    /// Who of it follows each topic.
    who: Mutex<HashMap<u64, SmallVec<[usize; 1]>, FixedState>>,
    told: Arc<Told>,
}

/// How long it is remembered that a topic changed. What began to be loaded longer ago than that is told that it did.
const REMEMBERED: Duration = Duration::from_secs(60);
const ROOM: usize = 1024;

impl Default for Bus {
    fn default() -> Self {
        Self {
            by: RandomState::default(),
            known: Mutex::new(Known {
                last: HashMap::default(),
                complete: Instant::now(),
                room: ROOM,
                pages: Vec::new(),
            }),
        }
    }
}

impl Bus {
    /// The numbers of topics with these names.
    fn named(&self, names: &[String]) -> SmallVec<[u64; 1]> {
        names.iter().map(|name| self.by.hash_one(name)).collect()
    }

    /// Has each page told that all it follows may have changed.
    fn missed(&self) {
        let mut known = lock(&self.known);
        let now = Instant::now();
        // What began to be loaded at this very moment may have missed something too.
        known.complete = now + Duration::from_nanos(1);
        for page in &known.pages {
            let who = lock(&page.who);
            page.told.tell(who.values().flatten().copied(), now);
        }
        let told: Vec<_> = known.pages.iter().map(|page| &page.told).cloned().collect();
        drop(known);
        for page in told {
            page.wake();
        }
    }

    fn changed(&self, topics: &[u64]) {
        let mut told: Vec<Arc<Told>> = Vec::new();
        let mut known = lock(&self.known);
        let now = Instant::now();
        for page in &known.pages {
            let who = lock(&page.who);
            let who = topics.iter().filter_map(|topic| who.get(topic));
            let mut who = who.flatten().copied().peekable();
            if who.peek().is_some() {
                page.told.tell(who, now);
                told.push(Arc::clone(&page.told));
            }
        }
        known.last.extend(topics.iter().map(|topic| (*topic, now)));
        known.forget(now);
        drop(known);
        // What this wakes may end, and a page that ends takes itself off the bus.
        for page in told {
            page.wake();
        }
    }
}

impl Known {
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
    fn has_changed(&self, topic: u64, began: Instant) -> bool {
        began < self.complete || self.last.get(&topic).is_some_and(|last| *last >= began)
    }
}

/// An open page's place on a bus, for as long as it is open.
pub struct Subscription {
    bus: Arc<Bus>,
    page: Arc<Following>,
}

impl Subscription {
    pub fn new(bus: Arc<Bus>, told: Arc<Told>) -> Self {
        let page = Arc::new(Following {
            who: Mutex::default(),
            told,
        });
        lock(&bus.known).pages.push(Arc::clone(&page));
        Self { bus, page }
    }

    pub fn is_to(&self, bus: &Arc<Bus>) -> bool {
        Arc::ptr_eq(&self.bus, bus)
    }

    /// Has `who` told of these topics, and of what they have changed since it `began` to be loaded.
    pub fn follow(&self, who: usize, topics: &[u64], began: Instant) {
        // Held for both, or a change could come between them and be told to nobody.
        let known = lock(&self.bus.known);
        let mut following = lock(&self.page.who);
        for topic in topics {
            if known.has_changed(*topic, began) {
                self.page.told.tell([who], Instant::now());
            }
            let following = following.entry(*topic).or_default();
            if !following.contains(&who) {
                following.push(who);
            }
        }
    }

    /// Follows only what is for one of these from now on.
    pub fn retain(&self, is_there: impl Fn(usize) -> bool) {
        lock(&self.page.who).retain(|_, who| {
            who.retain(|who| is_there(*who));
            !who.is_empty()
        });
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        let mut known = lock(&self.bus.known);
        known.pages.retain(|page| !Arc::ptr_eq(page, &self.page));
    }
}
