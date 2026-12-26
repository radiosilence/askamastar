//! What a page is asked for by.

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use askamastar::{Address as _, AskedBy, Page, RouterExt, get, view};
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

/// Counts who comes, as what is to be done once for a page is done.
struct Seen;

impl FromRequestParts<Arc<AtomicU32>> for Seen {
    type Rejection = Infallible;

    async fn from_request_parts(_: &mut Parts, seen: &Arc<AtomicU32>) -> Result<Self, Infallible> {
        seen.fetch_add(1, Ordering::Relaxed);
        Ok(Self)
    }
}

#[get("/names")]
struct Names {
    #[default(2)]
    shown: u32,
}

#[view("parts/names.html")]
struct NamesView {
    at: Names,
}

impl Page for Names {
    type Cx = Seen;
    type View = NamesView;

    async fn load(&self, _: &Seen) -> Result<NamesView> {
        Ok(NamesView { at: self.clone() })
    }
}

/// The page before it is loaded once more for that, which nobody opens.
#[tokio::test]
async fn a_step_of_a_list_reads_who_asks_once() {
    let seen = Arc::new(AtomicU32::new(0));
    let app: Router = Router::new().page::<Names>().with_state(Arc::clone(&seen));
    let ask = async |at: &str, headers: &[(&str, &str)]| {
        let mut request = Request::get(at);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(Body::empty()).unwrap();
        let answer = app.clone().oneshot(request).await.unwrap().into_body();
        let answer = axum::body::to_bytes(answer, usize::MAX).await.unwrap();
        String::from_utf8(answer.to_vec()).unwrap()
    };
    let page = ask("/names", &[]).await;
    let (_, version) = page.split_once(" data-seen=\"").unwrap();
    let (version, _) = version.split_once('"').unwrap();
    let step = [
        ("datastar-request", "true"),
        ("askamastar-from", "/names"),
        ("askamastar-seen", version),
    ];
    let step = ask("/names?shown=4", &step).await;
    assert!(step.contains("event: datastar-at\n"), "{step}");
    assert!(!step.contains("name-1\">"), "{step}");
    assert_eq!(seen.load(Ordering::Relaxed), 2, "the page, and the step");
}
