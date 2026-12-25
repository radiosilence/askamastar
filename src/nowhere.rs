//! What answers for an address that leads nowhere: one that no route has, or that a page's cannot be read from.

use std::any::Any;
use std::future::ready;
use std::pin::Pin;
use std::sync::Arc;

use askama_datastar::address;
use axum::RequestExt as _;
use axum::extract::{OriginalUri, Request};
use axum::handler::Handler;
use axum::http::Method;
use axum::response::{IntoResponse as _, Response};

use crate::here::{Drawing, Here, during};
use crate::route::Refused;

type Answer = Pin<Box<dyn Future<Output = Response> + Send>>;
type Asked = dyn Fn(Request, &dyn Any) -> Answer + Send + Sync;

/// The application's own handler for it, which is given the state of whichever router had the request.
#[derive(Clone)]
pub struct Nowhere(Arc<Asked>);

impl Nowhere {
    pub fn new<H, T, S>(handler: H) -> Self
    where
        H: Handler<T, S>,
        T: 'static,
        S: Clone + Send + Sync + 'static,
    {
        Self(Arc::new(move |request, state| {
            // A handler that was given to a router which had its state by then takes `()`, and the pages another.
            let none: &dyn Any = &();
            let state = state.downcast_ref::<S>().or_else(|| none.downcast_ref());
            let Some(state) = state.cloned() else {
                return Box::pin(ready(Refused::nowhere().into_response()));
            };
            Box::pin(handler.clone().call(request, state))
        }))
    }

    /// Its answer, in which [`instead`](crate::instead()) is a page at the address that was asked for.
    pub async fn answer<S: Send + Sync + 'static>(
        self,
        mut request: Request,
        state: S,
    ) -> Response {
        if !matches!(*request.method(), Method::GET | Method::HEAD) {
            let answer = (self.0)(request, &state);
            return answer.await;
        }
        let Ok(OriginalUri(at)) = request.extract_parts().await;
        let here = Here::new(address(&at), Drawing::Loading);
        let answer = (self.0)(request, &state);
        during(here, answer).await
    }
}
