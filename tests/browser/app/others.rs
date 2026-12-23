//! What is not a page of the application, though it may say that it is.

use std::convert::Infallible;
use std::future::pending;
use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, Method};
use axum::response::{IntoResponse, Redirect, Response};
use futures_util::{StreamExt as _, stream};
use serde::Deserialize;
use tokio::time::sleep;

use super::App;

/// What somebody has posted, served as what it is. Each says `ran` if a page acts on it.
pub const POSTED: [(&str, &str, &str); 4] = [
    (
        "/post.txt",
        "text/plain",
        "event: datastar-patch-elements\ndata: elements <h1 id=\"heading\" data-init=\"@get('/ran')\">Posted</h1>\n\n",
    ),
    ("/post.js", "text/javascript", "fetch('/ran')"),
    ("/post.json", "application/json", "{\"ran\": true}"),
    ("/post.html", "text/html", PRETENCE),
];

/// What has the marks of a page.
const PRETENCE: &str = "<title>Away</title><h1 id=\"heading\" data-init=\"@get('/ran')\">Posted</h1>\
    <i data-at=\"/\"></i><!-- data-at=\"/\" </body> -->";

/// Another site that says it is a page of this one, and lets this one read it.
pub async fn pretend() -> impl IntoResponse {
    let says = [
        ("askamastar-page", ""),
        ("access-control-allow-origin", "*"),
        ("access-control-allow-headers", "*"),
        ("access-control-expose-headers", "*"),
    ];
    (says, axum::response::Html(PRETENCE))
}

/// An address that leads to another site after `ms`. If it `is_held`, it never says so to a `HEAD`, which is noted.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct LeadsAway {
    ms: u64,
    is_held: bool,
}

pub async fn leads_away(
    State(app): State<App>,
    method: Method,
    Query(LeadsAway { ms, is_held }): Query<LeadsAway>,
) -> Redirect {
    if is_held && method == Method::HEAD {
        app.act("asked again");
        pending::<()>().await;
    }
    sleep(Duration::from_millis(ms)).await;
    Redirect::to(&app.away)
}

/// More than anything holds before it is read. The browser itself is given a short one.
pub async fn large(State(app): State<App>, headers: HeaderMap) -> Response {
    if !headers.contains_key("datastar-request") {
        return "a large file".into_response();
    }
    let chunks = stream::iter(0..100_000).map(move |_| {
        app.read.fetch_add(64, Ordering::Relaxed);
        Ok::<_, Infallible>(vec![b'x'; 64 << 10])
    });
    Body::from_stream(chunks).into_response()
}
