//! A to-do list that a household shares while it moves house. Whatever one of them ticks, adds or renames shows wherever
//! the list is open, and what the database was asked for it is listed beside it.
//!
//! `cargo run --example todo`, then open <http://127.0.0.1:3000>, and again in another window.
//!
//! This file is what can be done. `pages.rs` is the two pages and `parts.rs` what they are made of. The rest knows nothing
//! of the web: `list.rs` is what a task is, `start.rs` what is on the list to begin with, `db.rs` the database, `log.rs`
//! what it was asked, and `firm.rs` a service that is slow to answer.

pub(crate) mod db;
pub(crate) mod firm;
pub(crate) mod list;
#[path = "../kitchen/log.rs"]
mod log;
mod pages;
mod parts;
pub(crate) mod start;

use askamastar::{Address as _, Back, RouterExt, get, post};
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::Redirect;

use db::Db;
use list::{Person, Section};

/// The list, or what of it is asked for.
#[get("/")]
struct List {
    /// Only what is not done.
    left: bool,
    /// Only what this one does.
    whose: Option<Person>,
}

/// One task, to be changed.
#[get("/tasks/{id}")]
struct Details {
    id: u32,
}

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

#[post("/sections/{section}/tasks")]
struct Add {
    section: Section,
    title: String,
}

#[post("/tasks/{id}/steps")]
struct AddStep {
    id: u32,
    title: String,
}

#[post("/tasks/{id}")]
struct Edit {
    id: u32,
    title: String,
    who: Option<Person>,
}

#[post("/tasks/{id}/remove")]
struct Remove {
    id: u32,
}

/// Asks the removal firm for a price.
#[post("/price")]
struct AskPrice {}

type Refusal = (StatusCode, &'static str);

/// How many letters a title may have. The browser is told as well, but anything can be sent.
const LONGEST: usize = 80;

/// What somebody typed, if it says anything and everybody's page has room for it.
fn title(typed: &str) -> Result<&str, Refusal> {
    let title = typed.trim();
    if title.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Say what has to be done."));
    }
    if title.chars().count() > LONGEST {
        return Err((StatusCode::BAD_REQUEST, "Say it in 80 letters or fewer."));
    }
    Ok(title)
}

async fn tick(State(db): State<Db>, back: Back, Tick { id, done }: Tick) -> Redirect {
    db.tick(id, done);
    back.or(&List::at())
}

async fn tick_step(State(db): State<Db>, back: Back, TickStep { id, done }: TickStep) -> Redirect {
    db.tick_step(id, done);
    back.or(&List::at())
}

/// What is added to one person's list is theirs.
async fn add(State(db): State<Db>, back: Back, form: Add) -> Result<Redirect, Refusal> {
    let whose = back.at::<List>().and_then(|list| list.whose);
    db.add(form.section, title(&form.title)?, whose);
    Ok(back.or(&List::at()))
}

async fn add_step(State(db): State<Db>, form: AddStep) -> Result<Redirect, Refusal> {
    db.add_step(form.id, title(&form.title)?);
    Ok(Details::at(form.id).redirect())
}

async fn edit(State(db): State<Db>, form: Edit) -> Result<Redirect, Refusal> {
    db.edit(form.id, title(&form.title)?, form.who);
    Ok(List::at().redirect())
}

async fn remove(State(db): State<Db>, Remove { id }: Remove) -> Redirect {
    db.remove(id);
    List::at().redirect()
}

async fn ask_price(State(db): State<Db>, back: Back, _: AskPrice) -> Redirect {
    firm::ask(&db);
    back.or(&List::at())
}

pub(crate) fn app(db: Db) -> Router {
    let style = ([(CONTENT_TYPE, "text/css")], include_str!("style.css"));
    Router::new()
        .page::<List>()
        .page::<Details>()
        .handle(tick)
        .handle(tick_step)
        .handle(add)
        .handle(add_step)
        .handle(edit)
        .handle(remove)
        .handle(ask_price)
        .datastar()
        .route("/style.css", axum::routing::get(style))
        .with_state(db)
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let db = Db::default();
    start::fill(&db);
    firm::ask(&db);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    axum::serve(listener, app(db)).await
}
