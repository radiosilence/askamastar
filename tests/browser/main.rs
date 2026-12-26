//! What a browser does with the attributes, in Chrome. They are ignored unless asked for, since they need it:
//! `mise run browser`.

mod actions;
mod app;
mod away;
mod chrome;
#[path = "../../examples/todo/main.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod example;
mod forms;
mod kept;
mod lists;
mod live;
mod opens;
mod released;
mod rest;
mod said;
mod strangers;
mod submitted;
mod typing;
mod under;
mod visits;

use app::Server;
use chrome::Chrome;
// Its files name these as an application's do, by `crate`.
use example::{db, firm, list, routes, start};

async fn at(path: &str) -> (Server, Chrome) {
    let server = Server::start();
    let page = Chrome::open(&server.address(path)).await;
    (server, page)
}

/// That the page shown is `heading`, at `path`.
fn shows(heading: &str, path: &str) -> String {
    format!(
        "document.querySelector('#heading')?.textContent == '{heading}' && location.pathname + location.search == '{path}'"
    )
}

/// That what has been done, as the page says it, is `names`.
fn did(names: &str) -> String {
    format!(
        "[...document.querySelectorAll('#done li')].map(li => li.textContent).join() == '{names}'"
    )
}

/// The list that the example begins with.
fn list() -> db::Db {
    let db = db::Db::default();
    start::fill(&db);
    db
}

const IDLE: &str = "!document.querySelector('[aria-busy], [data-failed]')";
