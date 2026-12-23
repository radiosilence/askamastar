//! A kitchen: the pass, where tickets wait for their dishes, and a page for each station that cooks them. Everything on
//! it that can change is loaded, drawn and sent by itself, and what the database was asked is listed beside it.
//!
//! `cargo run --example kitchen`, then open <http://127.0.0.1:3000>, and again in another window.
//!
//! This file is what can be done. `pages.rs` is the two pages, `parts.rs` what they are made of, `kitchen.rs` the kitchen,
//! which knows nothing of the web, and `log.rs` what its database was asked.

pub(crate) mod kitchen;
mod log;
mod pages;
mod parts;

use askamastar::{Back, RouterExt, get, post};
use axum::Router;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::response::Redirect;

pub(crate) use kitchen::Kitchen;
use kitchen::{Stage, Station};

/// The open tickets, for whoever is putting them together.
#[get("/")]
struct Pass {}

/// What one station has to cook, for whoever is on it.
#[get("/stations/{station}")]
struct Line {
    station: Station,
}

/// The evening begins again.
#[post("/evening")]
struct Begin {}

/// A table orders.
#[post("/tickets")]
struct Order {}

#[post("/tickets/{id}/serve")]
struct Serve {
    id: u32,
}

#[post("/dishes/{id}/stage")]
struct Step {
    id: u32,
    stage: Stage,
}

#[post("/dishes/{id}/cancel")]
struct Cancel {
    id: u32,
}

async fn begin(State(kitchen): State<Kitchen>, back: Back, _: Begin) -> Redirect {
    kitchen.begin();
    back.or(&Pass::at())
}

async fn order(State(kitchen): State<Kitchen>, back: Back, _: Order) -> Redirect {
    kitchen.order();
    back.or(&Pass::at())
}

async fn serve(State(kitchen): State<Kitchen>, back: Back, Serve { id }: Serve) -> Redirect {
    kitchen.serve(id);
    back.or(&Pass::at())
}

async fn step(State(kitchen): State<Kitchen>, back: Back, Step { id, stage }: Step) -> Redirect {
    kitchen.step(id, stage);
    back.or(&Pass::at())
}

async fn cancel(State(kitchen): State<Kitchen>, back: Back, Cancel { id }: Cancel) -> Redirect {
    kitchen.cancel(id);
    back.or(&Pass::at())
}

pub(crate) fn app(kitchen: Kitchen) -> Router {
    let style = ([(CONTENT_TYPE, "text/css")], include_str!("style.css"));
    Router::new()
        .page::<Pass>()
        .page::<Line>()
        .handle(begin)
        .handle(order)
        .handle(serve)
        .handle(step)
        .handle(cancel)
        .datastar()
        .route("/style.css", axum::routing::get(style))
        .with_state(kitchen)
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let kitchen = Kitchen::default();
    kitchen.begin();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    axum::serve(listener, app(kitchen)).await
}
