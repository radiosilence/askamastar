//! The path of the site that an application is at, which begins every address that it writes.
//!
//! What writes an address is not given it, so it is kept beside each poll of what answers, as the page being drawn is.

use std::cell::RefCell;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use axum::Router;
use axum::body::{Body, Bytes, HttpBody};
use axum::extract::{RawQuery, Request};
use axum::middleware::{Next, from_fn};
use axum::response::{Redirect, Response};
use axum::routing::any;
use http_body::{Frame, SizeHint};

use crate::here::{holding, keeping};

thread_local! {
    static UNDER: RefCell<Option<Arc<str>>> = const { RefCell::new(None) };
}

/// `router` at `path`, with what it writes leading there.
///
/// # Panics
///
/// If that is not a path that is written as it is read.
pub fn under<S>(router: Router<S>, path: &str) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    let path = path.trim_end_matches('/');
    if path.is_empty() {
        return router;
    }
    assert!(is_plain(path), "`{path}` is not a path to serve pages at");
    let at: Arc<str> = path.into();
    let first = format!("{path}/");
    let to_first = async |RawQuery(query): RawQuery| {
        let query = query.map_or_else(String::new, |query| format!("?{query}"));
        Redirect::permanent(&format!("{}/{query}", start()))
    };
    Router::new()
        .nest(&first, router)
        .route(path, any(to_first))
        .layer(from_fn(move |request, next| {
            answer(Arc::clone(&at), request, next)
        }))
}

/// Whether each segment is made of what an address has no other meaning for. `//` would name another site.
fn is_plain(path: &str) -> bool {
    let is_plain = |c: u8| c.is_ascii_alphanumeric() || b"-._~".contains(&c);
    path.strip_prefix('/').is_some_and(|path| {
        let mut segments = path.split('/');
        segments.all(|segment| !matches!(segment, "" | "." | "..") && segment.bytes().all(is_plain))
    })
}

async fn answer(path: Arc<str>, request: Request, next: Next) -> Response {
    let path: Arc<str> = format!("{}{path}", start()).into();
    let answer = keeping(&UNDER, Arc::clone(&path), next.run(request)).await;
    answer.map(|body| Body::new(Read { path, body }))
}

/// A body with the path beside each poll of it, since a stream is drawn as it is read.
struct Read {
    path: Arc<str>,
    body: Body,
}

impl HttpBody for Read {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        let Self { path, body } = &mut *self;
        holding(&UNDER, Arc::clone(path), || Pin::new(body).poll_frame(cx))
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

/// What an address begins with.
#[must_use]
pub fn start() -> String {
    UNDER.with_borrow(|path| path.as_deref().unwrap_or_default().to_owned())
}

/// The application's first page, which is also what an answer that is one of its pages is known by. It is never empty: a host
/// that is told of headers in a file has none that are.
#[must_use]
pub fn first() -> String {
    format!("{}/", start())
}

/// `address` without that, if it is one of the application's.
pub fn own(address: &str) -> Option<&str> {
    let own = address.strip_prefix(&*start())?;
    own.starts_with('/').then_some(own)
}

#[cfg(test)]
mod tests {
    use super::is_plain;

    #[test]
    fn a_path_is_one_that_is_read_as_it_is_written() {
        assert!(["/music", "/a/b-c", "/~jc/v1.0"].into_iter().all(is_plain));
        let refused = [
            "music", "//music", "/a//b", "/{id}", "/a b", "/a?b", "/a#b", "/%2F", "/é", "/..",
        ];
        assert_eq!(refused.into_iter().find(|path| is_plain(path)), None);
    }
}
