//! A wishlist, the application that the crate's `guide` is written from: its Rust is cut from here and its HTML from
//! `templates/wishes/`, which `tests/guide.rs` checks.
//!
//! `cargo run --example wishes`, then open <http://127.0.0.1:3000>.

use std::sync::Arc;

use askamastar::{Address, Changes, Page, RouterExt, get, post, view, watch};
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response, Result};
use tokio::sync::{RwLock, watch::Sender};

#[get("/")]
struct Wishlist {
    q: String,
    #[default(20)]
    shown: usize,
}

#[post("/wishes")]
struct Add {
    title: String,
    // A box left unticked is not sent.
    #[default(false)]
    lossless: bool,
}

#[post("/wishes/{id}/remove")]
struct Remove {
    id: usize,
}

#[view("wishes/page.html")]
struct WishlistView {
    at: Wishlist,
    wishes: Vec<Wish>,
    more: bool,
}

impl Page for Wishlist {
    type Cx = State<App>;
    type View = WishlistView;

    async fn load(&self, app: &State<App>) -> Result<WishlistView> {
        let mut wishes = app.matching(&self.q).await;
        let more = wishes.len() > self.shown;
        wishes.truncate(self.shown);
        Ok(WishlistView {
            at: self.clone(),
            wishes,
            more,
        })
    }

    fn changes(&self, app: &State<App>) -> Option<Changes> {
        Some(watch(app.changed.subscribe()))
    }
}

async fn add(State(app): State<App>, Add { title, lossless }: Add) -> Result<Redirect, Refusal> {
    app.wish(title.trim(), lossless).await?;
    Ok(Wishlist::at().redirect())
}

async fn remove(State(app): State<App>, Remove { id }: Remove) -> Redirect {
    app.forget(id).await;
    Wishlist::at().redirect()
}

/// Why a wish was not taken.
enum Refusal {
    Empty,
    Known(String),
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        match self {
            Self::Empty => (StatusCode::BAD_REQUEST, "Say what to look for.").into_response(),
            Self::Known(title) => {
                (StatusCode::CONFLICT, format!("{title} is on the list.")).into_response()
            }
        }
    }
}

pub(crate) fn app(app: App) -> Router {
    Router::new()
        .page::<Wishlist>()
        .handle(add)
        .handle(remove)
        .datastar()
        .with_state(app)
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    axum::serve(listener, self::app(App::default())).await
}

#[derive(Clone)]
struct Wish {
    id: usize,
    title: String,
    lossless: bool,
}

/// The wishes, newest last, and word of every change to them.
#[derive(Clone, Default)]
pub(crate) struct App {
    wishes: Arc<RwLock<(usize, Vec<Wish>)>>,
    changed: Sender<()>,
}

impl App {
    async fn matching(&self, q: &str) -> Vec<Wish> {
        let (_, wishes) = &*self.wishes.read().await;
        let found = wishes.iter().filter(|wish| wish.title.contains(q));
        found.cloned().collect()
    }

    async fn wish(&self, title: &str, lossless: bool) -> Result<(), Refusal> {
        if title.is_empty() {
            return Err(Refusal::Empty);
        }
        let (next, wishes) = &mut *self.wishes.write().await;
        if wishes.iter().any(|wish| wish.title == title) {
            return Err(Refusal::Known(title.to_owned()));
        }
        wishes.push(Wish {
            id: *next,
            title: title.to_owned(),
            lossless,
        });
        *next += 1;
        self.changed.send_replace(());
        Ok(())
    }

    async fn forget(&self, id: usize) {
        self.wishes.write().await.1.retain(|wish| wish.id != id);
        self.changed.send_replace(());
    }
}
