//! What a page is to its application between being shown and being followed.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use askamastar::{Changes, Page, RouterExt as _, View, get};
use axum::Router;
use axum::extract::FromRequestParts;
use axum::http::StatusCode;
use axum::http::request::Parts;
use futures_util::StreamExt as _;
use futures_util::stream::{once, pending};
use tokio::sync::{mpsc, watch};
use tokio::time::{sleep, timeout};
use tokio_stream::wrappers::{ReceiverStream, WatchStream};

use crate::client::{Following, IN_PLACE, ask, seen, text, ticket};

/// A page that says how often it has been loaded.
#[get("/counted")]
struct Counted;

struct Count(usize);

impl View for Count {
    fn draw(&self) -> askama::Result<String> {
        let body = askamastar::body();
        Ok(format!("<body{body}><p id=\"count\">{}</p></body>", self.0))
    }
}

/// Whoever may see it, for as long as they may.
#[derive(Clone)]
struct Visitor {
    is_let_in: Arc<AtomicBool>,
    loaded: Arc<AtomicUsize>,
    changes: Arc<dyn Fn() -> Changes + Send + Sync>,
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
    type View = Count;

    async fn load(&self, visitor: &Visitor) -> axum::response::Result<Count> {
        let before = visitor.loaded.fetch_add(1, Ordering::Relaxed);
        Ok(Count(before + 1))
    }

    fn changes(&self, visitor: &Visitor) -> Option<Changes> {
        Some((visitor.changes)())
    }
}

/// The page as somebody was just given it, that changes at these times.
async fn given(changes: impl Fn() -> Changes + Send + Sync + 'static) -> (Visitor, Router, String) {
    let visitor = Visitor {
        is_let_in: Arc::new(AtomicBool::new(true)),
        loaded: Arc::default(),
        changes: Arc::new(changes),
    };
    let router = Router::new().page::<Counted>().with_state(visitor.clone());
    let page = text(ask(&router, "/counted", &[]).await).await;
    sleep(Duration::from_millis(1)).await;
    (visitor, router, page)
}

/// As when they sign out everywhere from another browser, and this one still has its cookie.
#[tokio::test(start_paused = true)]
async fn whoever_may_no_longer_see_it_is_not_let_in() {
    let (visitor, router, page) = given(|| pending().into()).await;
    visitor.is_let_in.store(false, Ordering::Relaxed);
    let headers = [IN_PLACE, seen(&page), ticket(&page)];
    let answer = text(ask(&router, "/counted", &headers).await).await;
    assert!(answer.contains(r#"data-go="/counted""#), "{answer}");
}

/// As one does that connects to a database for it.
#[tokio::test(start_paused = true)]
async fn a_stream_may_begin_to_listen_once_it_is_polled() {
    let changed = watch::Sender::new(());
    let of = changed.clone();
    let (_, router, page) = given(move || {
        let of = of.clone();
        let listen = async move { WatchStream::from_changes(of.subscribe()) };
        once(listen).flatten().into()
    })
    .await;
    changed.send_replace(());
    let mut following = Following::of(&router, "/counted", &page).await;
    let said = following.next().await.expect("it has changed");
    assert!(said.contains(">2<"), "{said}");
}

/// Where each page has to have taken a change before the next is made.
#[tokio::test(start_paused = true)]
async fn nobody_waits_for_it_to_be_followed() {
    let (tell, told) = mpsc::channel(1);
    let told = Mutex::new(Some(told));
    let (_, router, page) = given(move || {
        let told = told.lock().unwrap().take().expect("it is loaded once");
        ReceiverStream::new(told).into()
    })
    .await;
    for _ in 0..3 {
        let tells = timeout(Duration::from_secs(1), tell.send(()));
        tells.await.expect("there is room").unwrap();
    }
    let mut following = Following::of(&router, "/counted", &page).await;
    let said = following.next().await.expect("it has changed");
    assert!(said.contains(">2<"), "{said}");
}
