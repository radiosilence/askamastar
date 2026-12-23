//! What a page is to its application until somebody follows it.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use askamastar::{Changes, Live, Page, Part, RouterExt as _, View, get};
use axum::Router;
use axum::extract::FromRequestParts;
use axum::http::StatusCode;
use axum::http::request::Parts;
use futures_util::StreamExt as _;
use futures_util::stream::{empty, once, pending, poll_fn};
use tokio::sync::{mpsc, watch};
use tokio::time::{sleep, timeout};
use tokio_stream::wrappers::{ReceiverStream, WatchStream};

use crate::client::{Following, IN_PLACE, OVER, ask, seen, text, ticket};

/// A page that says how often it has been loaded.
#[get("/counted")]
struct Counted;

/// One that has a part which says that of itself, and is all that changes.
#[get("/held")]
struct Held;

struct Count(usize);

struct Counts(Count);

struct Holds(Live<Count>);

impl View for Count {
    fn draw(&self) -> askama::Result<String> {
        Ok(format!("<p id=\"count\">{}</p>", self.0))
    }
}

impl View for Counts {
    fn draw(&self) -> askama::Result<String> {
        let (body, count) = (askamastar::body(), self.0.draw()?);
        Ok(format!("<body{body}>{count}</body>"))
    }
}

impl View for Holds {
    fn draw(&self) -> askama::Result<String> {
        let body = askamastar::body();
        Ok(format!("<body{body}>{}</body>", self.0))
    }
}

/// What tells of its changes. It is given what is told as the page is loaded for the first time.
type Says = dyn Fn(&watch::Sender<()>) -> Changes + Send + Sync;

/// Somebody who may see it for as long as they are let in.
#[derive(Clone)]
struct Visitor {
    is_let_in: Arc<AtomicBool>,
    loaded: Arc<AtomicUsize>,
    changed: watch::Sender<()>,
    says: Arc<Says>,
}

impl FromRequestParts<Self> for Visitor {
    type Rejection = StatusCode;

    async fn from_request_parts(_: &mut Parts, visitor: &Self) -> Result<Self, StatusCode> {
        let is_let_in = visitor.is_let_in.load(Ordering::Relaxed);
        let visitor = is_let_in.then(|| visitor.clone());
        visitor.ok_or(StatusCode::UNAUTHORIZED)
    }
}

impl Page for Counted {
    type Cx = Visitor;
    type View = Counts;

    async fn load(&self, visitor: &Visitor) -> axum::response::Result<Counts> {
        Ok(Counts(Count::load((), visitor).await?))
    }

    fn changes(&self, visitor: &Visitor) -> Changes {
        (visitor.says)(&visitor.changed)
    }
}

impl Page for Held {
    type Cx = Visitor;
    type View = Holds;

    async fn load(&self, visitor: &Visitor) -> axum::response::Result<Holds> {
        Ok(Holds(Count::live((), visitor).await?))
    }
}

impl Part for Count {
    type Key = ();
    type Cx = Visitor;

    fn key(&self) {}

    async fn load((): (), visitor: &Visitor) -> axum::response::Result<Self> {
        let before = visitor.loaded.fetch_add(1, Ordering::Relaxed);
        if before == 0 {
            visitor.changed.send_replace(());
        }
        Ok(Self(before + 1))
    }

    fn changes((): (), visitor: &Visitor) -> Changes {
        (visitor.says)(&visitor.changed)
    }
}

/// The page as somebody was just given it.
async fn given(
    says: impl Fn(&watch::Sender<()>) -> Changes + Send + Sync + 'static,
) -> (Visitor, Router, String) {
    given_at("/counted", says).await
}

async fn given_at(
    address: &str,
    says: impl Fn(&watch::Sender<()>) -> Changes + Send + Sync + 'static,
) -> (Visitor, Router, String) {
    let visitor = Visitor {
        is_let_in: Arc::new(AtomicBool::new(true)),
        loaded: Arc::default(),
        changed: watch::Sender::default(),
        says: Arc::new(says),
    };
    let router = Router::new().page::<Counted>().page::<Held>();
    let router = router.with_state(visitor.clone());
    let page = text(ask(&router, address, &[]).await).await;
    sleep(Duration::from_millis(1)).await;
    (visitor, router, page)
}

/// How often it has been loaded once somebody has followed it for a while.
async fn loaded(visitor: &Visitor, router: &Router, page: &str) -> usize {
    let mut following = Following::of(router, "/counted", page).await;
    let _ = timeout(Duration::from_secs(2), following.next()).await;
    visitor.loaded.load(Ordering::Relaxed)
}

/// As when they sign out everywhere from another browser, and this one still has its cookie.
#[tokio::test(start_paused = true)]
async fn whoever_may_no_longer_see_it_is_not_let_in() {
    let (visitor, router, page) = given(|_| pending().into()).await;
    visitor.is_let_in.store(false, Ordering::Relaxed);
    let headers = [IN_PLACE, seen(&page), ticket(&page)];
    let answer = text(ask(&router, "/counted", &headers).await).await;
    assert!(answer.contains(r#"data-go="/counted""#), "{answer}");
}

/// As one made with `stream!` does.
#[tokio::test(start_paused = true)]
async fn a_stream_may_begin_to_listen_as_it_is_first_polled() {
    let (visitor, router, page) = given(|changed| {
        let changed = changed.clone();
        let listens = async move { WatchStream::from_changes(changed.subscribe()) };
        once(listens).flatten().into()
    })
    .await;
    assert_eq!(loaded(&visitor, &router, &page).await, 2, "it had changed");
}

#[tokio::test(start_paused = true)]
async fn what_a_stream_says_at_once_was_so_before() {
    let (visitor, router, page) = given(|_| once(async {}).chain(pending()).into()).await;
    assert_eq!(loaded(&visitor, &router, &page).await, 1);
}

/// As where an answer from elsewhere comes before the page has connected.
#[tokio::test(start_paused = true)]
async fn the_last_that_a_stream_said_meanwhile_is_shown() {
    let answers = |_: &_| once(sleep(Duration::from_millis(5))).into();
    let (visitor, router, page) = given(answers).await;
    sleep(Duration::from_millis(5)).await;
    assert_eq!(loaded(&visitor, &router, &page).await, 2);
}

/// It would be loaded again a second later otherwise, as the browser asks for more.
#[tokio::test(start_paused = true)]
async fn a_page_is_told_once_nothing_is_left_that_it_waits_for() {
    for address in ["/counted", "/held"] {
        let has_asked = AtomicBool::new(false);
        let answers = move |_: &_| {
            if has_asked.swap(true, Ordering::Relaxed) {
                Changes::default()
            } else {
                once(sleep(Duration::from_secs(5))).into()
            }
        };
        let (_, router, page) = given_at(address, answers).await;
        let said = Following::of(&router, address, &page).await.rest().await;
        assert!(said.contains(r#"<p id="count">2</p>"#), "{address}: {said}");
        assert!(said.ends_with(OVER), "{address}: {said}");
    }
}

/// As one that waits for the next of many each time that it is asked.
#[tokio::test(start_paused = true)]
async fn a_page_with_more_to_come_connects_again_for_it() {
    for address in ["/counted", "/held"] {
        let next = |_: &_| once(sleep(Duration::from_secs(5))).into();
        let (_, router, page) = given_at(address, next).await;
        let said = Following::of(&router, address, &page).await.rest().await;
        assert!(said.contains(r#"<p id="count">2</p>"#), "{address}: {said}");
        assert!(!said.contains("datastar-over"), "{address}: {said}");
        let said = Following::again(&router, address, "").await.rest().await;
        assert!(said.contains(r#"<p id="count">4</p>"#), "{address}: {said}");
    }
}

/// The second is a moment that has passed, which would otherwise be waited for again each second.
#[tokio::test(start_paused = true)]
async fn a_page_whose_stream_is_over_is_not_followed() {
    let says: [fn(&watch::Sender<()>) -> Changes; 2] =
        [|_| empty().into(), |_| once(async {}).into()];
    for says in says {
        for address in ["/counted", "/held"] {
            let (_, _, page) = given_at(address, says).await;
            assert!(!page.contains(" data-live="), "{address}: {page}");
        }
    }
}

/// As where each page has to have taken a change before the next is made.
#[tokio::test(start_paused = true)]
async fn nobody_waits_for_it_to_be_followed() {
    let (tell, told) = mpsc::channel(1);
    let told = Mutex::new(Some(told));
    let (visitor, router, page) = given(move |_| {
        let told = told.lock().unwrap().take().expect("it is loaded once");
        ReceiverStream::new(told).into()
    })
    .await;
    for _ in 0..3 {
        let tells = timeout(Duration::from_secs(1), tell.send(()));
        tells.await.expect("there is room").unwrap();
    }
    assert_eq!(loaded(&visitor, &router, &page).await, 2);
}

#[tokio::test(start_paused = true)]
async fn a_stream_that_never_waits_is_asked_now_and_then() {
    let polled = Arc::new(AtomicUsize::new(0));
    let polls = Arc::clone(&polled);
    let (_visitor, _router, _page) = given(move |_| {
        let polls = Arc::clone(&polls);
        poll_fn(move |_| {
            polls.fetch_add(1, Ordering::Relaxed);
            Poll::Ready(Some(()))
        })
        .into()
    })
    .await;
    let before = polled.load(Ordering::Relaxed);
    sleep(Duration::from_secs(1)).await;
    let polled = polled.load(Ordering::Relaxed) - before;
    assert!((1..=5 * 1024).contains(&polled), "{polled} times");
}
