//! The path of the site that an application is at, which begins every address that it writes.
//!
//! What writes an address is not given it, so it is kept beside each poll of what answers, as the page being drawn is.

use std::cell::RefCell;
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, HttpBody as _};
use axum::extract::{RawQuery, Request};
use axum::middleware::{Next, from_fn};
use axum::response::{Redirect, Response};
use axum::routing::any;
use futures_util::StreamExt as _;
use futures_util::stream::poll_fn;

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
    let (parts, body) = answer.into_parts();
    if body.size_hint().exact().is_some() {
        return Response::from_parts(parts, body);
    }
    // A stream is drawn as it is read, which is from now on.
    let mut body = body.into_data_stream();
    let read = poll_fn(move |cx| {
        holding(&UNDER, Arc::clone(&path), || body.poll_next_unpin(cx))
    });
    Response::from_parts(parts, Body::from_stream(read))
}

/// What an address begins with.
pub fn start() -> String {
    UNDER.with_borrow(|path| path.as_deref().unwrap_or_default().to_owned())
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
