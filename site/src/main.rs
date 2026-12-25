//! Serves the site, with the example that is on it.
//!
//! `mise run dev`, then open <http://127.0.0.1:3000>.

#[cfg(test)]
mod card;
#[cfg(test)]
mod in_chrome;
#[cfg(test)]
mod tests;
#[path = "../../examples/todo/main.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod todo;

use std::time::Duration;

use askamastar::RouterExt as _;
use askamastar_site::docs;
use axum::Router;
use futures_util::FutureExt as _;
// The files of the example name these as an application's do, by `crate`.
use todo::{db, firm, list, routes, start};
use tokio::net::TcpListener;
use tokio::time::sleep;

fn app() -> Router {
    askamastar_site::app(|| {
        let db = db::Db::default();
        start::fill(&db);
        firm::ask(&db);
        todo::app(db)
    })
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    // Every page is drawn now, so one that cannot be stops the site from starting.
    let _ = docs::all();
    // `sdo dev` says where in the first of these, and the image in the second.
    let at = ["SANDO_ADDR", "BIND_ADDR"].map(std::env::var).into_iter();
    let at = at.flatten().next();
    let at = at.unwrap_or_else(|| "127.0.0.1:3000".to_owned());
    let listener = TcpListener::bind(&at).await?;
    println!("http://{}", listener.local_addr()?);
    let stopping = asked_to_stop().shared();
    let app = app().open_until(stopping.clone());
    let served = axum::serve(listener, app).with_graceful_shutdown(stopping.clone());
    // Whoever has asked for half of something is not waited for.
    let late = stopping.then(|()| sleep(Duration::from_secs(5)));
    tokio::select! {
        served = served => served,
        () = late => Ok(()),
    }
}

/// A process that is the first of its container is not stopped by a signal that it does not listen for.
async fn asked_to_stop() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut stop = signal(SignalKind::terminate()).expect("signals can be listened for");
    tokio::select! {
        _ = stop.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}
