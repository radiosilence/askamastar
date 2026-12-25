//! What a build is told that asks if a page can be drawn as the site is built.

use std::time::Duration;

use askamastar::{Changes, Page, Part, RouterExt as _, View, every, get, instead};
use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, Request, StatusCode};
use axum::response::Result;
use tower::ServiceExt as _;

use crate::{Rename, Tab};

/// This, with what every layout has around it.
struct Around(String);

impl View for Around {
    fn draw(&self) -> askama::Result<String> {
        let (head, body) = (askamastar::head(), askamastar::body());
        Ok(format!("<head>{head}</head><body{body}>{}</body>", self.0))
    }
}

/// A part that changes.
struct Count;

impl View for Count {
    fn draw(&self) -> askama::Result<String> {
        Ok(r#"<b id="count">1</b>"#.to_owned())
    }
}

impl Part for Count {
    type Key = ();
    type Cx = ();

    fn key(&self) {}

    async fn load((): (), (): &()) -> Result<Self> {
        Ok(Self)
    }

    fn changes((): (), (): &()) -> Changes {
        every(Duration::from_secs(60))
    }
}

/// Pages that differ in what is on them.
#[get("/{name}")]
struct Named {
    name: String,
}

impl Page for Named {
    type Cx = State<()>;
    type View = Around;

    async fn load(&self, State(()): &State<()>) -> Result<Around> {
        let form = || format!("<form{}></form>", Rename::at(7, Tab::Notes).form());
        Ok(Around(match self.name.as_str() {
            "contact" => form(),
            "plain" => format!("<noscript>{}</noscript>", form()),
            "count" => Count::live((), &()).await?.to_string(),
            "albums" => format!("<ul{}></ul>", askamastar::rest("albums")),
            "chat" => format!("<div{}></div>", askama_datastar::reopen("/said")),
            "gone" => {
                return Err(instead(StatusCode::NOT_FOUND, Around("Gone".to_owned())).into());
            }
            _ => "All about it".to_owned(),
        }))
    }
}

/// A job, which changes until it is done.
#[get("/jobs/{done}")]
struct Job {
    done: bool,
}

impl Page for Job {
    type Cx = ();
    type View = Around;

    async fn load(&self, (): &()) -> Result<Around> {
        Ok(Around("How far it is".to_owned()))
    }

    fn changes(&self, (): &()) -> Changes {
        if self.done {
            Changes::default()
        } else {
            every(Duration::from_secs(1))
        }
    }
}

#[get("/things/search")]
struct Search {
    q: String,
}

impl Page for Search {
    type Cx = ();
    type View = Around;

    async fn load(&self, (): &()) -> Result<Around> {
        Ok(Around("Nothing found".to_owned()))
    }
}

#[get("/things/mine")]
struct Mine;

impl Page for Mine {
    type Cx = HeaderMap;
    type View = Around;

    async fn load(&self, headers: &HeaderMap) -> Result<Around> {
        Ok(Around(format!("{} cookies", headers.len())))
    }
}

/// What is said of the page at this address to whoever asks so.
async fn told(at: &str, asks: Option<&str>) -> Option<String> {
    let app: Router = Router::new()
        .page::<Named>()
        .page::<Job>()
        .page::<Search>()
        .page::<Mine>();
    let mut request = Request::get(at);
    if let Some(asks) = asks {
        request = request.header("sando-prerender", asks);
    }
    let request = request.body(Body::empty()).unwrap();
    let response = app.oneshot(request).await.unwrap();
    let told = response.headers().get("sando-prerender")?;
    Some(told.to_str().unwrap().to_owned())
}

#[tokio::test]
async fn a_page_can_be_drawn_ahead_unless_something_says_that_it_may_differ() {
    let changes = Some("it says when it changes, or a part of it does");
    let posts = Some("something on it posts, and it may show what that does");
    for (at, says) in [
        ("/about", Some("true")),
        ("/things/search", Some("its address has a search")),
        ("/jobs/false", changes),
        ("/jobs/true", changes),
        ("/count", changes),
        ("/things/mine", Some("its Cx may depend on who asks")),
        ("/contact", posts),
        ("/plain", posts),
        ("/albums", Some("a list on it is asked for in pieces")),
        ("/chat", Some("it has a stream of its own")),
        ("/gone", None),
    ] {
        assert_eq!(told(at, Some("true")).await.as_deref(), says, "{at}");
        assert_eq!(told(at, None).await, None, "{at} is said of to nobody else");
    }
}
