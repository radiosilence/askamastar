//! askamastar.radiosilence.dev, an application of askamastar. Its pages are the README, `docs/` and the changelog as they
//! are in the repository, and it runs `examples/kitchen` for whoever is reading.
//!
//! `cargo run` in `site/`, then open <http://127.0.0.1:3000>. With `BRAND=litacanrana` it has another name and another look.

mod assets;
mod brand;
mod docs;
#[cfg(test)]
mod in_chrome;
mod pages;
mod pass;
#[cfg(test)]
mod scene;
mod search;
#[cfg(test)]
mod tests;

use std::time::Duration;

use askama_datastar::Csp;
use askamastar::RouterExt as _;
use axum::Router;
use axum::http::header::{
    CONTENT_SECURITY_POLICY, HeaderName, HeaderValue, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
};
use axum::middleware::from_fn_with_state;
use futures_util::FutureExt as _;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::time::{sleep, timeout};
use tower_http::compression::CompressionLayer;
use tower_http::compression::predicate::{NotForContentType, Predicate as _, SizeAbove};
use tower_http::set_header::SetResponseHeaderLayer;

use pass::kitchen::Kitchen;
use pass::log::{Visitors, recognise};

/// How long nothing is pressed for before the evening begins again.
const QUIET: Duration = Duration::from_mins(10);

/// The site over `kitchen`, which tells `pressed` of each press.
fn app(kitchen: Kitchen, pressed: watch::Sender<()>) -> Router {
    let header =
        |name: HeaderName, value: HeaderValue| SetResponseHeaderLayer::if_not_present(name, value);
    let policy = Csp::new().datastar().to_string();
    let policy = HeaderValue::from_str(&policy).expect("a policy is printable");
    // By default the streams of open pages are left out, and the encoder that is taken for them keeps megabytes.
    let compressible = SizeAbove::default()
        .and(NotForContentType::IMAGES)
        .and(NotForContentType::const_new("font/woff2"));
    let compression = CompressionLayer::new()
        .no_br()
        .no_zstd()
        .compress_when(compressible);
    Router::new()
        .merge(pages::router())
        .merge(pass::router(pressed))
        .route_layer(from_fn_with_state(Visitors::default(), recognise))
        .merge(assets::router())
        .datastar()
        .fallback(pages::missing)
        .with_state(kitchen)
        .layer(compression)
        .layer(header(CONTENT_SECURITY_POLICY, policy))
        .layer(header(
            X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(header(
            REFERRER_POLICY,
            HeaderValue::from_static("same-origin"),
        ))
}

/// Begins the evening again whenever nothing has been pressed for a while, so that whoever comes finds the kitchen that
/// the pages describe. It is over when there is nobody left to press anything.
async fn begin_when_quiet(kitchen: Kitchen, mut pressed: watch::Receiver<()>) {
    loop {
        kitchen.begin();
        while let Ok(press) = timeout(QUIET, pressed.changed()).await {
            if press.is_err() {
                return;
            }
        }
    }
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    // Every page is drawn now, so one that cannot be stops the site from starting.
    let _ = docs::all();
    let at = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".to_owned());
    let listener = TcpListener::bind(&at).await?;
    println!("http://{}", listener.local_addr()?);
    let (pressed, heard) = watch::channel(());
    let kitchen = Kitchen::default();
    tokio::spawn(begin_when_quiet(kitchen.clone(), heard));
    let stopping = asked_to_stop().shared();
    let app = app(kitchen, pressed).open_until(stopping.clone());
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
