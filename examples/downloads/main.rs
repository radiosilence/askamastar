//! A queue of downloads, two at a time, which asks when a link has several formats. The files are pretend; the queue is
//! not: its progress shows in every window open on it, and all of it works with scripts turned off.
//!
//! `cargo run --example downloads`, then open <http://127.0.0.1:3000>.
//!
//! `routes/` has the two pages, each in the file that is named for its address, and `jobs.rs` is the queue, which knows
//! nothing of the web.

pub(crate) mod jobs;
pub(crate) mod routes;

use askamastar::RouterExt as _;
use axum::Router;
use axum::http::header::CONTENT_TYPE;

pub(crate) use jobs::Jobs;

pub(crate) fn app(jobs: Jobs) -> Router {
    let style = ([(CONTENT_TYPE, "text/css")], include_str!("style.css"));
    routes::router()
        .datastar()
        .route("/style.css", axum::routing::get(style))
        .with_state(jobs)
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let jobs = Jobs::sample().await;
    tokio::spawn(jobs.clone().run());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    axum::serve(listener, app(jobs)).await
}
