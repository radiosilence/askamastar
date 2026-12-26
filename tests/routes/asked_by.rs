//! What a page is asked for by.

use askamastar::{AskedBy, Page, RouterExt, get, view};
use axum::Router;
use axum::body::Body;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Request, StatusCode};
use axum::response::{IntoResponse, Redirect, Response, Result};
use tower::ServiceExt as _;

#[test]
fn a_request_says_what_it_comes_from() {
    let page = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";
    let datastar = "text/event-stream, text/html, application/json";
    for (headers, asked_by) in [
        (&[][..], AskedBy::Browser),
        (&[("accept", page)], AskedBy::Browser),
        (
            &[("accept", page), ("last-event-id", "a")],
            AskedBy::Browser,
        ),
        (&[("accept", "*/*")], AskedBy::Other),
        (
            &[("accept", "image/avif,image/webp,*/*;q=0.8")],
            AskedBy::Other,
        ),
        (
            &[("accept", "text/event-stream"), ("last-event-id", "a")],
            AskedBy::Other,
        ),
        (
            &[("accept", "*/*"), ("datastar-request", "true")],
            AskedBy::Page,
        ),
        (
            &[("accept", datastar), ("datastar-request", "true")],
            AskedBy::Page,
        ),
        (
            &[
                ("accept", datastar),
                ("datastar-request", "true"),
                ("last-event-id", ""),
            ],
            AskedBy::Stream,
        ),
    ] {
        let headers: HeaderMap = headers
            .iter()
            .map(|(name, value)| (name.parse().unwrap(), HeaderValue::from_static(value)))
            .collect();
        assert_eq!(AskedBy::of(&headers), asked_by, "{headers:?}");
    }
}

/// Lets nobody in, but for the page that somebody has open.
struct Theirs;

impl<S: Sync> FromRequestParts<S> for Theirs {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Response> {
        let Ok(asked_by) = AskedBy::from_request_parts(parts, state).await;
        match asked_by {
            AskedBy::Stream => Ok(Self),
            AskedBy::Browser => Err(Redirect::to("https://login.example/").into_response()),
            AskedBy::Page | AskedBy::Other => Err(StatusCode::UNAUTHORIZED.into_response()),
        }
    }
}

#[get("/theirs")]
struct Mine;

#[view("parts/told.html")]
struct MineView {}

impl Page for Mine {
    type Cx = Theirs;
    type View = MineView;

    async fn load(&self, _: &Theirs) -> Result<MineView> {
        Ok(MineView {})
    }
}

#[tokio::test]
async fn a_page_can_answer_whoever_opens_it_and_whoever_has_it_open_differently() {
    let app: Router = Router::new().page::<Mine>();
    for (headers, status) in [
        (&[][..], 303),
        (&[("datastar-request", "true")], 401),
        (&[("accept", "*/*")], 401),
        (&[("datastar-request", "true"), ("last-event-id", "a")], 200),
    ] {
        let mut request = Request::get("/theirs");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status().as_u16(), status, "{headers:?}");
    }
}
