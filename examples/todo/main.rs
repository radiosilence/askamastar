//! A to-do list that a household shares while it moves house. Whatever one of them ticks, adds or renames shows wherever
//! the list is open, and what the database was asked for it is listed beside it.
//!
//! `cargo run --example todo`, then open <http://127.0.0.1:3000>, and again in another window.
//!
//! `routes/` has the two pages and what can be done on them, each in the file that is named for its address. The rest knows
//! nothing of the web: `list.rs` is what a task is, `start.rs` what is on the list to begin with, `db.rs` the database,
//! `log.rs` what it was asked, and `firm.rs` a service that is slow to answer.

pub(crate) mod db;
pub(crate) mod firm;
pub(crate) mod list;
pub(crate) mod log;
pub(crate) mod routes;
pub(crate) mod start;

use askamastar::RouterExt as _;
use axum::Router;
use axum::http::header::CONTENT_TYPE;

use db::Db;

pub(crate) fn app(db: Db) -> Router {
    let style = ([(CONTENT_TYPE, "text/css")], include_str!("style.css"));
    routes::router()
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
