//! An application at a path of its site.

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use askamastar::{
    Address as _, Back, Changes, Live, Page, Part, RouterExt, Topics, get, post, view,
};
use axum::Router;
use axum::body::{Body, HttpBody as _};
use axum::extract::{OriginalUri, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse as _, Response, Result};
use axum::routing;
use futures_util::{StreamExt as _, stream};
use http_body::Frame;
use http_body_util::{BodyExt as _, StreamBody};
use tower::ServiceExt as _;

use crate::text;

#[get("/")]
struct Home {
    q: String,
}

#[post("/star")]
struct Star;

#[derive(Clone, Default)]
struct App {
    stars: Arc<AtomicU32>,
    changed: Topics<()>,
}

#[view("routes/home.html")]
struct HomeView {
    at: Home,
    stars: Live<Stars>,
}

#[view("routes/stars.html")]
struct Stars {
    how_many: u32,
}

impl Page for Home {
    type Cx = State<App>;
    type View = HomeView;

    async fn load(&self, app: &State<App>) -> Result<HomeView> {
        Ok(HomeView {
            at: self.clone(),
            stars: Stars::live((), app).await?,
        })
    }
}

impl Part for Stars {
    type Key = ();
    type Cx = App;

    fn key(&self) {}

    async fn load((): (), app: &App) -> Result<Self> {
        let how_many = app.stars.load(Relaxed);
        Ok(Self { how_many })
    }

    fn changes((): (), app: &App) -> Changes {
        app.changed.follow([()])
    }
}

async fn star(State(app): State<App>, back: Back, _: Star) -> Result<Back> {
    app.stars.fetch_add(1, Relaxed);
    app.changed.changed([()]);
    let from = back.at::<Home>().ok_or(StatusCode::NO_CONTENT)?;
    // As it is written again, and as the browser said it.
    if from.q == "again" {
        return Err(from.q("a b").redirect().into());
    }
    Ok(back)
}

/// Sends whoever is a stranger to where they can say who they are, unless they are there.
async fn signed_in(OriginalUri(at): OriginalUri, request: Request, next: Next) -> Response {
    let first = Home::at().q("who?");
    if request.headers().contains_key("stranger") && at != *first.to_string() {
        return first.redirect().into_response();
    }
    next.run(request).await
}

fn app() -> Router {
    let app = Router::new().page::<Home>().handle(star).datastar();
    app.layer(from_fn(signed_in)).with_state(App::default())
}

async fn ask(app: &Router, method: &str, at: &str, headers: &[(&str, &str)]) -> Response {
    let mut request = Request::builder().method(method).uri(at);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(Body::empty()).unwrap();
    app.clone().oneshot(request).await.unwrap()
}

/// What each of these attributes says on a page, without what is searched for.
fn addresses(page: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for name in [" href", " action", " src", " data-at", " data-reopen-url"] {
        let all = page.split(name).skip(1);
        found.extend(all.filter_map(|rest| Some(rest.strip_prefix("=\"")?.split_once('"')?.0)));
    }
    found
}

#[tokio::test]
async fn what_a_page_writes_leads_to_where_it_is() {
    let app = app().under("/music");
    let response = ask(&app, "GET", "/music/?q=a", &[]).await;
    assert_eq!(response.headers()["askamastar-page"], "/music/");
    let page = text(response).await;
    assert!(page.contains(r#" data-under="/music/""#), "{page}");
    let (all, elsewhere): (Vec<_>, Vec<_>) = addresses(&page)
        .into_iter()
        .partition(|address| address.starts_with("/music/"));
    assert_eq!((all.len(), elsewhere), (9, vec![]), "{page}");
    for address in all {
        let is_action = address.ends_with("/star");
        let method = if is_action { "POST" } else { "GET" };
        let status = ask(&app, method, address, &[]).await.status();
        assert!(status.is_success(), "{method} {address}: {status}");
    }
    let current = r#"<a href="/music/?q=a" aria-current="page">Here</a> <a href="/music/" aria-current="true">"#;
    assert!(page.contains(current), "{page}");
}

#[tokio::test(start_paused = true)]
async fn what_a_page_is_sent_later_leads_there_too() {
    let app = app().under("/music");
    let headers = [("datastar-request", "true"), ("last-event-id", "")];
    let response = ask(&app, "GET", "/music/", &headers).await;
    let mut events = response.into_body().into_data_stream();
    let mut next = async || String::from_utf8(events.next().await.unwrap().unwrap().to_vec());
    assert!(next().await.unwrap().contains("data-at=\"/music/\""));
    ask(&app, "POST", "/music/star", &[]).await;
    let sent = next().await.unwrap();
    assert!(sent.contains(r#"action="/music/star""#), "{sent}");
}

#[tokio::test]
async fn back_is_to_a_page_of_the_application() {
    let app = app().under("/music");
    let from = async |from: &str| {
        let from = format!("https://example.org{from}");
        let response = ask(&app, "POST", "/music/star", &[("referer", &from)]).await;
        let to = response.headers().get("location");
        to.map(|to| to.to_str().unwrap().to_owned())
    };
    for asked in ["/music/?q=a+b", "/music/?q=again"] {
        assert_eq!(from(asked).await.as_deref(), Some("/music/?q=a+b"));
    }
    for elsewhere in ["/?q=a+b", "/musical/?q=a+b", "/films/?q=a+b"] {
        assert_eq!(from(elsewhere).await, None, "{elsewhere}");
    }
}

#[tokio::test]
async fn a_layer_leads_there_too() {
    let app = app().under("/music");
    let response = ask(&app, "GET", "/music/", &[("stranger", "")]).await;
    let first = response.headers()["location"].to_str().unwrap();
    assert_eq!(first, "/music/?q=who%3F");
    assert_eq!(
        ask(&app, "GET", first, &[("stranger", "")]).await.status(),
        200
    );
}

#[tokio::test]
async fn an_answer_is_read_as_it_was_written() {
    let written = || {
        let frames = [Frame::data("a".into()), Frame::trailers(HeaderMap::new())];
        StreamBody::new(stream::iter(frames.map(Ok::<_, Infallible>)))
    };
    let app = Router::new()
        .route("/ends", routing::get(async move || Body::new(written())))
        .route("/whole", routing::get(async || "all of it"))
        .under("/music");
    let read = ask(&app, "GET", "/music/ends", &[]).await.into_body();
    let read = read.collect().await.unwrap();
    assert!(read.trailers().is_some());
    let whole = ask(&app, "GET", "/music/whole", &[]).await;
    assert_eq!(whole.body().size_hint().exact(), Some(9));
}

#[tokio::test]
async fn the_path_by_itself_leads_to_the_first_page() {
    for (path, asked) in [("/music", "/music?q=a"), ("/music/", "/music?q=a")] {
        let response = ask(&app().under(path), "GET", asked, &[]).await;
        assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT);
        assert_eq!(response.headers()["location"], "/music/?q=a");
    }
}

#[tokio::test]
async fn an_application_can_be_in_one_that_is_at_a_path_itself() {
    let site = Router::new().merge(app().under("/music")).under("/~jc");
    let page = text(ask(&site, "GET", "/~jc/music/", &[]).await).await;
    assert!(page.contains(r#" data-at="/~jc/music/""#), "{page}");
    let response = ask(&site, "GET", "/~jc/music", &[]).await;
    assert_eq!(response.headers()["location"], "/~jc/music/");
}

#[tokio::test]
async fn the_root_is_where_it_is_without_a_path() {
    let written = async |app: Router| {
        let page = text(ask(&app, "GET", "/?q=a", &[]).await).await;
        let (before, ticket) = page.split_once(" data-ticket=\"").unwrap();
        let (_, after) = ticket.split_once('"').unwrap();
        [before, after].concat()
    };
    assert_eq!(written(app().under("/")).await, written(app()).await);
}
