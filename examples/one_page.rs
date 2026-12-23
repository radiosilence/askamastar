//! The to-do list as one page, which is loaded whole whenever anything on it changes. The crate's `tutorial` starts here
//! and ends at `examples/todo`.
//!
//! `cargo run --example one_page`, then open <http://127.0.0.1:3000>. The terminal lists what the database is asked.

#[path = "todo/db.rs"]
#[expect(dead_code, reason = "`examples/todo` asks for more")]
pub(crate) mod db;
#[path = "todo/list.rs"]
#[expect(dead_code, reason = "`examples/todo` shows more of it")]
mod list;
#[path = "kitchen/log.rs"]
#[expect(dead_code, reason = "`examples/todo` lists it on its pages")]
mod log;
#[path = "todo/start.rs"]
pub(crate) mod start;

use askamastar::{Address as _, Back, Changes, Page, RouterExt, get, post, view, watch};
use axum::Router;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::response::{Redirect, Result};
use tokio::sync::watch::Sender;

use db::Db;
use list::{Count, Section, Task};

#[derive(Clone, Default)]
pub(crate) struct App {
    pub(crate) db: Db,
    /// Sent to whenever something is done.
    changed: Sender<()>,
}

/// The list.
#[get("/")]
struct List {}

#[post("/tasks/{id}/tick")]
struct Tick {
    id: u32,
    done: bool,
}

#[post("/steps/{id}/tick")]
struct TickStep {
    id: u32,
    done: bool,
}

#[view("one_page.html")]
struct ListView {
    count: Count,
    tasks: Vec<Task>,
}

impl Page for List {
    type Cx = State<App>;
    type View = ListView;

    async fn load(&self, app: &State<App>) -> Result<ListView> {
        // All of them, done or not and whoever does them.
        let tasks = app.db.list(false, None).await;
        let count = Count::of(&tasks);
        Ok(ListView { count, tasks })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        watch(app.changed.subscribe())
    }
}

async fn tick(State(app): State<App>, back: Back, Tick { id, done }: Tick) -> Redirect {
    app.db.tick(id, done);
    app.changed.send_replace(());
    back.or(&List::at())
}

async fn tick_step(
    State(app): State<App>,
    back: Back,
    TickStep { id, done }: TickStep,
) -> Redirect {
    app.db.tick_step(id, done);
    app.changed.send_replace(());
    back.or(&List::at())
}

pub(crate) fn app(app: App) -> Router {
    let style = ([(CONTENT_TYPE, "text/css")], include_str!("todo/style.css"));
    Router::new()
        .page::<List>()
        .handle(tick)
        .handle(tick_step)
        .datastar()
        .route("/style.css", axum::routing::get(style))
        .with_state(app)
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let state = App::default();
    start::fill(&state.db);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    axum::serve(listener, app(state)).await
}
