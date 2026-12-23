//! Until when the pages of an application are open.

use std::future::pending;

use futures_util::FutureExt as _;
use futures_util::future::{BoxFuture, Shared};

/// Done as an application begins to stop.
#[derive(Clone)]
pub struct Until(Shared<BoxFuture<'static, ()>>);

impl Until {
    pub fn new(stopping: impl Future<Output = ()> + Send + 'static) -> Self {
        Self(stopping.boxed().shared())
    }

    /// Waits for that. One that does not say when it stops is never done.
    pub async fn wait(until: Option<Self>) {
        match until {
            Some(Self(stopping)) => stopping.await,
            None => pending().await,
        }
    }
}
