//! A page in place of one that is not there.

use askamastar::{Address, Changes, DrawError, Page, RouterExt, View, get, instead};
use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{Request, StatusCode};
use axum::response::{IntoResponse, Response};
use tower::ServiceExt as _;

use crate::views::{Broken, Drawn};
use crate::{Rename, Tab, text};

/// A live page of a job, for some of which there is something else to draw.
#[get("/jobs/{name}")]
struct Job {
    name: String,
}

/// What is said of a job that is not there, with a link to it and a form.
struct NoJob;

impl View for NoJob {
    fn draw(&self) -> askama::Result<String> {
        let body = askamastar::body();
        let form = Rename::at(7, Tab::Notes).form();
        let link = Job::at("gone").link();
        Ok(format!(
            "<body{body}><a{link}></a><form{form}></form></body>"
        ))
    }
}

/// An error of the application's own.
struct Forgotten;

impl IntoResponse for Forgotten {
    fn into_response(self) -> Response {
        instead(StatusCode::GONE, NoJob).into_response()
    }
}

impl Page for Job {
    type Cx = ();
    type View = Drawn;

    async fn load(&self, (): &()) -> axum::response::Result<Drawn> {
        tokio::task::yield_now().await;
        match self.name.as_str() {
            "gone" => Err(instead(StatusCode::NOT_FOUND, NoJob).into()),
            "forgotten" => Err(Forgotten.into()),
            "broken" => Err(instead(StatusCode::NOT_FOUND, Broken).into()),
            "bare" => Err(StatusCode::NOT_FOUND.into()),
            _ => Ok(Drawn("a job".into())),
        }
    }

    fn changes(&self, (): &()) -> Changes {
        futures_util::stream::pending().into()
    }
}

/// Asks for `at` in place from the page of the job that is gone, or as a browser does.
async fn ask(app: &Router, at: &str, in_place: bool) -> Response {
    let mut request = Request::get(at);
    if in_place {
        request = request
            .header("datastar-request", "true")
            .header("referer", "https://example.org/jobs/gone");
    }
    let request = request.body(Body::empty()).unwrap();
    app.clone().oneshot(request).await.unwrap()
}

#[tokio::test]
async fn a_page_drawn_instead_is_a_page_at_the_address_that_was_asked_for() {
    let app: Router = Router::new().page::<Job>();
    for in_place in [false, true] {
        for (name, status) in [("gone", 404), ("forgotten", 410)] {
            let response = ask(&app, &format!("/jobs/{name}"), in_place).await;
            assert_eq!(response.status(), status);
            assert_eq!(response.headers()["askamastar-page"], "/");
            let kind = &response.headers()["content-type"];
            assert_eq!(kind, "text/html; charset=utf-8");

            let page = text(response).await;
            let at = format!(r#"<body data-at="/jobs/{name}" data-under="/" data-seen=""#);
            let seen = page.strip_prefix(&at).expect(&page);
            assert!(!seen.starts_with('"'), "it has its version: {page}");
            for live in ["data-live", "data-reopen-url"] {
                assert!(!page.contains(live), "there is nothing to follow: {page}");
            }
            let is_here = page.contains(r#"<a href="/jobs/gone" aria-current="page">"#);
            assert_eq!(is_here, name == "gone", "{page}");
            assert!(
                page.contains("<form method=\"post\" action=\"/albums/7/notes\" data-on:submit")
            );
        }
        let bare = ask(&app, "/jobs/bare", in_place).await;
        assert_eq!(bare.status(), StatusCode::NOT_FOUND);
        assert_eq!(bare.headers()["askamastar-page"], "none");
    }
}

/// A stream is of changes to the page that asked, so the page drawn instead is not sent in one: the browser is sent to it.
#[tokio::test]
async fn what_follows_a_page_that_is_gone_is_sent_to_its_address() {
    let app: Router = Router::new().page::<Job>();
    for name in ["gone", "forgotten"] {
        let request = Request::get(format!("/jobs/{name}"))
            .header("datastar-request", "true")
            .header("last-event-id", "an earlier version");
        let request = request.body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "text/event-stream");
        assert!(!response.headers().contains_key("askamastar-page"));
        let sent = text(response).await;
        assert!(
            sent.contains(&format!(r#"data-go="/jobs/{name}""#)),
            "{sent}"
        );
        assert!(!sent.contains("<body"), "{sent}");
    }
}

#[tokio::test]
async fn a_view_is_only_a_page_instead_of_one() {
    #[get("/part")]
    struct Part;
    async fn part(_: Part) -> impl IntoResponse {
        instead(StatusCode::NOT_FOUND, NoJob)
    }
    let app: Router = Router::new()
        .handle(part)
        .fallback(async || instead(StatusCode::NOT_FOUND, NoJob));
    for (at, in_place, is_on_the_page) in [
        ("/part", false, false),
        ("/part", true, true),
        ("/nowhere", false, false),
        ("/nowhere", true, false),
    ] {
        let response = ask(&app, at, in_place).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert!(!response.headers().contains_key("askamastar-page"));
        let part = text(response).await;
        assert!(part.starts_with("<body>"), "{part}");
        for mark in ["aria-current", "data-on:submit"] {
            assert_eq!(part.contains(mark), is_on_the_page, "{at}: {part}");
        }
    }
}

#[tokio::test]
async fn a_page_instead_of_another_that_cannot_be_drawn_is_an_error_like_any() {
    let app: Router = Router::new()
        .page::<Job>()
        .fallback(async || instead(StatusCode::NOT_FOUND, Broken));
    // An error of a page says that it is none. What no page answers says nothing.
    for (at, page) in [("/jobs/broken", Some("none")), ("/nowhere", None)] {
        let response = ask(&app, at, false).await;
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR, "{at}");
        let is = response.headers().get("askamastar-page");
        assert_eq!(is.map(|is| is.to_str().unwrap()), page, "{at}");
        assert!(response.extensions().get::<DrawError>().is_some());
        assert_eq!(text(response).await, "This page could not be drawn.");
    }
}

#[get("/numbered/{id}")]
struct Numbered {
    id: u32,
}

impl Page for Numbered {
    type Cx = ();
    type View = Drawn;

    async fn load(&self, (): &()) -> axum::response::Result<Drawn> {
        Ok(Drawn("a number".into()))
    }
}

#[tokio::test]
async fn an_address_that_leads_nowhere_is_answered_with_the_applications_page() {
    async fn missing(State(status): State<StatusCode>) -> impl IntoResponse {
        instead(status, NoJob)
    }
    async fn stateless() -> impl IntoResponse {
        instead(StatusCode::NOT_FOUND, NoJob)
    }
    let app = || Router::new().page::<Numbered>();
    let before: Router = app().nowhere(missing).with_state(StatusCode::NOT_FOUND);
    let after: Router = app().with_state(StatusCode::NOT_FOUND).nowhere(stateless);
    for (app, in_place) in [
        (&before, false),
        (&before, true),
        (&after, false),
        (&after, true),
    ] {
        assert_eq!(ask(app, "/numbered/7", in_place).await.status(), 200);
        for at in ["/numbered/seven", "/nothing/here"] {
            let response = ask(app, at, in_place).await;
            assert_eq!(response.status(), StatusCode::NOT_FOUND);
            assert_eq!(response.headers()["askamastar-page"], "/");
            let page = text(response).await;
            assert!(
                page.starts_with(&format!(r#"<body data-at="{at}""#)),
                "{page}"
            );
        }
    }
}
