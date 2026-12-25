//! What answers for an address that leads nowhere: one that no route has, or that a page's cannot be read from.

use std::pin::Pin;
use std::sync::Arc;

use askama_datastar::address;
use axum::RequestExt as _;
use axum::extract::{OriginalUri, Request};
use axum::handler::Handler;
use axum::http::Method;
use axum::response::Response;

use crate::here::{Drawing, Here, during};

type Answer = Pin<Box<dyn Future<Output = Response> + Send>>;

/// The application's own handler for it.
pub struct Nowhere<S>(Arc<dyn Fn(Request, S) -> Answer + Send + Sync>);

impl<S> Clone for Nowhere<S> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<S: Send + 'static> Nowhere<S> {
    pub fn new<H: Handler<T, S>, T: 'static>(handler: H) -> Self {
        Self(Arc::new(move |request, state| {
            Box::pin(handler.clone().call(request, state))
        }))
    }

    /// Its answer, in which [`instead`](crate::instead()) is a page at the address that was asked for.
    pub async fn answer(self, mut request: Request, state: S) -> Response {
        if !matches!(*request.method(), Method::GET | Method::HEAD) {
            return (self.0)(request, state).await;
        }
        let Ok(OriginalUri(at)) = request.extract_parts().await;
        let here = Here::new(address(&at), Drawing::Loading);
        during(here, (self.0)(request, state)).await
    }
}
