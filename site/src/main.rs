//! askamastar.radiosilence.dev, an application of askamastar. Its pages are the README, `docs/` and the changelog as they
//! are in the repository, and it serves `examples/todo` to whoever is reading.
//!
//! `mise run dev`, then open <http://127.0.0.1:3000>.

mod assets;
#[cfg(test)]
mod card;
mod docs;
#[cfg(test)]
mod in_chrome;
mod lists;
mod routes;
mod search;
#[cfg(test)]
mod tests;
mod visitor;

use std::time::Duration;

use askama_datastar::Csp;
use askamastar::RouterExt as _;
use axum::Router;
use axum::http::header::{
    CONTENT_SECURITY_POLICY, HeaderName, HeaderValue, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
};
use futures_util::FutureExt as _;
// The files of the example name these as an application's do, by `crate`.
use lists::todo::{db, firm, list};
use tokio::net::TcpListener;
use tokio::time::sleep;
use tower_http::compression::CompressionLayer;
use tower_http::compression::predicate::{NotForContentType, Predicate as _, SizeAbove};
use tower_http::set_header::SetResponseHeaderLayer;

/// What a page may load. The first has two windows in it with the list in each.
fn policy() -> Csp {
    Csp::new().datastar().allow("frame-src", "'self'")
}

fn app() -> Router {
    let header =
        |name: HeaderName, value: HeaderValue| SetResponseHeaderLayer::if_not_present(name, value);
    // By default the streams of open pages are left out, and the encoder that is taken for them keeps megabytes.
    let compressible = SizeAbove::default()
        .and(NotForContentType::IMAGES)
        .and(NotForContentType::const_new("font/woff2"));
    let compression = CompressionLayer::new()
        .no_br()
        .no_zstd()
        .compress_when(compressible);
    routes::router()
        .merge(assets::router())
        .datastar()
        .layer(compression)
        .layer(header(CONTENT_SECURITY_POLICY, policy().header_value()))
        .layer(header(
            X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(header(
            REFERRER_POLICY,
            HeaderValue::from_static("same-origin"),
        ))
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
