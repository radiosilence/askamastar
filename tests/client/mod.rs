//! A browser with a page open, as far as a server can tell.

use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use axum::response::Response;
use futures_util::StreamExt as _;
use tower::ServiceExt as _;

pub async fn ask(app: &Router, address: &str, headers: &[(&str, &str)]) -> Response {
    let mut request = Request::get(address);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(Body::empty()).unwrap();
    app.clone().oneshot(request).await.unwrap()
}

pub async fn text(response: Response) -> String {
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    String::from_utf8(body.to_vec()).unwrap()
}

pub const IN_PLACE: (&str, &str) = ("datastar-request", "true");

/// How a page is told that nothing on it changes any more.
#[allow(dead_code, reason = "most of the pages here can always change")]
pub const OVER: &str = "event: datastar-over\nretry: 86400000\n\n";

/// The stream of the page at an address.
pub struct Following(pub axum::body::BodyDataStream);

impl Following {
    /// As a browser opens it that was just given this `page`.
    pub async fn of(app: &Router, address: &str, page: &str) -> Self {
        Self::with(app, address, &[IN_PLACE, seen(page), ticket(page)]).await
    }

    /// As one opens it again that has shown the page for a while, and has this version of it.
    #[allow(dead_code, reason = "most of the pages here are followed as they open")]
    pub async fn again(app: &Router, address: &str, version: &str) -> Self {
        Self::with(app, address, &[IN_PLACE, ("last-event-id", version)]).await
    }

    /// All that it says until it ends, as each does after a minute.
    #[allow(dead_code, reason = "most of the pages here are followed for less")]
    pub async fn rest(&mut self) -> String {
        let mut said = String::new();
        while let Some(bytes) = self.0.next().await {
            said.push_str(std::str::from_utf8(&bytes.unwrap()).unwrap());
        }
        said
    }

    async fn with(app: &Router, address: &str, headers: &[(&str, &str)]) -> Self {
        let response = ask(app, address, headers).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "text/event-stream");
        Self(response.into_body().into_data_stream())
    }

    /// What it says next, or nothing if it is quiet for a second: every event of a change, the last of which has the
    /// version.
    pub async fn next(&mut self) -> Option<String> {
        let mut said = String::new();
        loop {
            let next = tokio::time::timeout(Duration::from_secs(1), self.0.next()).await;
            let bytes = next.ok()??.unwrap();
            said.push_str(std::str::from_utf8(&bytes).unwrap());
            if said.contains("\nid: ") || said.contains("data-go=") || said.starts_with(':') {
                return Some(said);
            }
        }
    }
}

/// The version that a page is at once it has been sent this.
pub fn brought(said: &str) -> Option<&str> {
    said.rsplit_once("\nid: ")?.1.lines().next()
}

/// What the page says its version is.
pub fn version(page: &str) -> &str {
    attribute(page, "data-seen").unwrap()
}

fn attribute<'a>(page: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = page.split_once(&format!(" {name}=\""))?;
    rest.split_once('"').map(|(value, _)| value)
}

/// What a browser says of the `page` that it shows as it asks for what changes on it.
pub fn seen(page: &str) -> (&str, &str) {
    ("last-event-id", version(page))
}

pub fn ticket(page: &str) -> (&str, &str) {
    (
        "askamastar-ticket",
        attribute(page, "data-ticket").unwrap_or_default(),
    )
}

/// Posts `form`.
pub async fn send(app: &Router, action: &str, form: &str, headers: &[(&str, &str)]) -> Response {
    let mut request = Request::post(action);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(form.to_owned()))
        .unwrap();
    app.clone().oneshot(request).await.unwrap()
}
