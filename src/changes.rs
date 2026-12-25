//! When what is shown may have changed.

use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use futures_util::stream::{BoxStream, Stream, StreamExt as _, unfold};
use smallvec::{SmallVec, smallvec};
use tokio::sync::watch::Receiver;

use crate::topics::Bus;

/// When what a page shows, or a [`Part`](crate::Part) of one, may have changed, and so is to be loaded again.
///
/// It is made of the [topics](crate::Topics::follow) that an application announces, of a stream, or of either:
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
/// `Changes::default()` is nothing for now, for what stays as it was loaded.
///
/// Any stream of `()` can be made into one with `into`. It is first polled just before what it is for is loaded, so it may begin
/// to listen then, and what it says at once, as one does that starts with the value there is, is no change. Several that
/// come while a page is being loaded are one, and so are several that come sooner than it is loaded again.
#[derive(Default)]
pub struct Changes {
    pub(crate) sources: SmallVec<[Source; 1]>,
    /// Whether nothing was said of when it changes, which is not the same as that nothing can change it for now.
    is_unsaid: bool,
}

/// Where some of them come from.
pub(crate) enum Source {
    /// Topics on a bus, by the number that has for each.
    Topics(Arc<Bus>, SmallVec<[u64; 1]>),
    Every(Duration),
    Stream(BoxStream<'static, ()>),
}

impl Changes {
    pub(crate) fn of(source: Source) -> Self {
        Self {
            sources: smallvec![source],
            is_unsaid: false,
        }
    }

    /// None, of a page that does not say when it changes.
    pub(crate) fn unsaid() -> Self {
        Self {
            is_unsaid: true,
            ..Self::default()
        }
    }

    /// These and `other`.
    #[must_use]
    pub fn or(mut self, other: impl Into<Self>) -> Self {
        let mut other = other.into();
        self.sources.append(&mut other.sources);
        self.is_unsaid &= other.is_unsaid;
        self
    }

    /// Whether none can come.
    pub(crate) fn is_empty(&self) -> bool {
        self.sources.is_empty()
    }

    pub(crate) fn is_unsaid(&self) -> bool {
        self.is_unsaid
    }

    /// Has each stream begin to listen, before what it is for is loaded. One that is over, or is after what it says at once,
    /// is nothing.
    pub(crate) fn begun(mut self) -> Self {
        let mut cx = Context::from_waker(Waker::noop());
        self.sources.retain(|source| match source {
            Source::Stream(changes) => match changes.poll_next_unpin(&mut cx) {
                Poll::Ready(Some(())) => changes.poll_next_unpin(&mut cx) != Poll::Ready(None),
                Poll::Ready(None) => false,
                Poll::Pending => true,
            },
            Source::Topics(..) | Source::Every(_) => true,
        });
        self
    }

    /// Whether they can be asked if any has come since a moment. A stream only says so as it comes.
    pub(crate) fn can_be_asked(&self) -> bool {
        let is_stream = |source: &Source| matches!(source, Source::Stream(_));
        !self.sources.iter().any(is_stream)
    }
}

impl<S: Stream<Item = ()> + Send + 'static> From<S> for Changes {
    fn from(stream: S) -> Self {
        Self::of(Source::Stream(stream.boxed()))
    }
}

/// The changes of a [`watch`](tokio::sync::watch) channel: one for each value sent, or for several sent at once.
#[must_use]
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
    Changes::of(Source::Every(period))
}
