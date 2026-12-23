//! The kitchen's pass as one page, which is loaded whole whenever anything on it changes. The crate's `tutorial` starts
//! here and ends at `examples/kitchen`.
//!
//! `cargo run --example pass`, then open <http://127.0.0.1:3000>. The terminal lists what the database is asked.

#[path = "kitchen/kitchen.rs"]
#[expect(dead_code, reason = "`examples/kitchen` asks for more")]
pub(crate) mod kitchen;
#[path = "kitchen/log.rs"]
#[expect(dead_code, reason = "`examples/kitchen` lists it on its pages")]
mod log;

use askamastar::{Back, Changes, Page, RouterExt, get, post, view, watch};
use axum::Router;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::response::{Redirect, Result};
use tokio::sync::watch::Sender;

use kitchen::{Dish, Kitchen, Stage, Ticket};

#[derive(Clone, Default)]
pub(crate) struct App {
    pub(crate) kitchen: Kitchen,
    /// Sent to whenever something is done.
    changed: Sender<()>,
}

/// The open tickets, for whoever is putting them together.
#[get("/")]
struct Pass {}

#[post("/dishes/{id}/stage")]
struct Step {
    id: u32,
    stage: Stage,
}

#[view("pass.html")]
struct PassView {
    tickets: Vec<(Ticket, Vec<Dish>)>,
}

impl Page for Pass {
    type Cx = State<App>;
    type View = PassView;

    async fn load(&self, app: &State<App>) -> Result<PassView> {
        let mut tickets = Vec::new();
        for id in app.kitchen.tickets().await {
            tickets.extend(app.kitchen.ticket(id).await);
        }
        Ok(PassView { tickets })
    }

    fn changes(&self, app: &State<App>) -> Option<Changes> {
        Some(watch(app.changed.subscribe()))
    }
}

async fn step(State(app): State<App>, back: Back, Step { id, stage }: Step) -> Redirect {
    app.kitchen.step(id, stage);
    app.changed.send_replace(());
    back.or(&Pass::at())
}

pub(crate) fn app(app: App) -> Router {
    let style = (
        [(CONTENT_TYPE, "text/css")],
        include_str!("kitchen/style.css"),
    );
    Router::new()
        .page::<Pass>()
        .handle(step)
        .datastar()
        .route("/style.css", axum::routing::get(style))
        .with_state(app)
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let state = App::default();
    state.kitchen.begin();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    axum::serve(listener, app(state)).await
}
