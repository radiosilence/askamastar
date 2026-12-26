//! An application with something on it for each thing a browser could get wrong.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use askama_datastar::{Html, events};
use askamastar::{RouterExt, Submission, keep};
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Redirect;
use axum::routing::get;
use tokio::sync::watch::Sender;

mod actions;
mod draft;
mod forms;
mod named;
mod others;
mod pages;
mod released;
mod saving;
mod server;
mod shelf;

pub use actions::WORDS;
pub use server::{Server, serve};

use actions::{LOGIN, SignOut, act, gate, note, note_on, sign_out, sign_out_layered, step, tell};
use draft::draft;
use forms::{Ahead, Mixed, Shared};
use named::Named;
use others::{POSTED, large, leads_away};
use pages::{Album, Closed, Ends, Feed, First, Home, Moved, Order, Plain, Slow, Still, Third};
use released::released;
use saving::{Saving, choose};
use shelf::{Shelf, mark};

#[derive(Clone)]
pub struct App {
    done: Arc<Mutex<Vec<String>>>,
    changed: Sender<()>,
    answered: Sender<bool>,
    is_locked: Arc<Mutex<bool>>,
    drawn: Arc<AtomicU32>,
    asked: Arc<AtomicU32>,
    /// Which submission each of those was.
    submissions: Arc<Mutex<Vec<Submission>>>,
    /// Which release of it this is.
    release: Arc<AtomicU32>,
    /// Another site.
    away: Arc<str>,
    /// How much of the large file has been read by something other than the browser.
    read: Arc<AtomicU32>,
}

impl App {
    /// How many times a page has been loaded.
    pub fn loads(&self) -> u32 {
        self.drawn.load(Ordering::Relaxed)
    }

    /// How many times something has been asked for with [`actions::Do`], whether it was done yet or not.
    pub fn asked(&self) -> u32 {
        self.asked.load(Ordering::Relaxed)
    }

    /// Which submission each of those was.
    pub fn submissions(&self) -> Vec<Submission> {
        self.submissions.lock().unwrap().clone()
    }

    /// Kilobytes of the large file that a visit has read.
    pub fn read(&self) -> u32 {
        self.read.load(Ordering::Relaxed)
    }

    /// Does something, as somebody else would.
    pub fn act(&self, name: &str) {
        self.done.lock().unwrap().push(name.to_owned());
        self.changed.send_replace(());
    }

    /// Has it be the next release of itself.
    pub fn deploy(&self) {
        self.release.fetch_add(1, Ordering::Relaxed);
    }

    /// Has what is held answered from now on.
    pub fn answer(&self) {
        self.answered.send_replace(true);
    }

    /// Has it held again.
    pub fn hold(&self) {
        self.answered.send_replace(false);
    }

    async fn is_answered(&self) {
        let _ = self.answered.subscribe().wait_for(|&is| is).await;
    }

    pub fn done(&self) -> Vec<String> {
        self.done.lock().unwrap().clone()
    }
}

fn router(app: App) -> Router {
    let out = format!("{}pretend", app.away);
    let posted = POSTED
        .into_iter()
        .fold(Router::new(), |router, (at, kind, text)| {
            router.route(at, get(async move || ([("content-type", kind)], text)))
        });
    posted
        .route("/large", get(large))
        .route("/ran", get(async |State(app): State<App>| app.act("ran")))
        .page::<Home>()
        .page::<Plain>()
        .page::<Third>()
        .page::<Slow>()
        .page::<Closed>()
        .page::<Feed>()
        .page::<Still>()
        .page::<Ends>()
        .page::<First>()
        .page::<Moved>()
        .page::<Order>()
        .page::<Named>()
        .page::<Mixed>()
        .page::<Ahead>()
        .page::<Shared>()
        .page::<Album>()
        .page::<Saving>()
        .page::<Shelf>()
        .merge(draft())
        .merge(released())
        .handle(choose)
        .handle(mark)
        .handle(act)
        .handle(step)
        .handle(note)
        .handle(note_on)
        .handle(tell)
        .handle(gate)
        .handle(sign_out)
        .handle(sign_out_layered)
        .datastar()
        .route("/login", get(async || axum::response::Html(LOGIN)))
        .route("/nothing", get(async || StatusCode::NO_CONTENT))
        .route("/file", get(async || "a file"))
        .route(
            "/suggest",
            get(async || {
                axum::response::Html(r#"<input id="title" name="name" value="suggested">"#)
            }),
        )
        .route("/sign-out", get(async || sign_out(SignOut {}).await))
        .route("/away", get(leads_away))
        .route(
            "/restarting",
            get(async || (StatusCode::BAD_GATEWAY, "a proxy says this")),
        )
        .route("/out", get(async move || Redirect::to(&out)))
        .route(
            "/into",
            get(async || {
                let read = Html::trusted("<p id=\"said\">read since</p>");
                events([read.patch().into()])
            }),
        )
        .route(
            "/nested",
            get(async || {
                let inner = keep("inner");
                let read = format!("<p id=\"said\">read since<i{inner}></i></p>");
                events([Html::trusted(read).patch().into()])
            }),
        )
        .with_state(app)
}
