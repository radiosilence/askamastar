//! The application on a port, which can be stopped and started there again.

use std::future::pending;
use std::net::SocketAddr;
use std::sync::Arc;

use askamastar::RouterExt as _;
use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use futures_util::FutureExt as _;
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tokio::sync::oneshot;
use tokio::sync::watch::Sender;

use super::others::pretend;
use super::{App, router};

pub struct Server {
    pub app: App,
    at: SocketAddr,
    running: Option<Runtime>,
    /// Has it stop gracefully as this is dropped.
    goes_on: Option<oneshot::Sender<()>>,
    away: Option<Runtime>,
}

/// Runs `router` by itself, so that stopping it drops every connection it has.
pub fn serve(at: SocketAddr, router: impl FnOnce(SocketAddr) -> Router) -> (SocketAddr, Runtime) {
    serve_until(at, router, pending())
}

/// The same until `stopping` is done, and what it has begun to answer from then on.
fn serve_until(
    at: SocketAddr,
    router: impl FnOnce(SocketAddr) -> Router,
    stopping: impl Future<Output = ()> + Send + 'static,
) -> (SocketAddr, Runtime) {
    let runtime = Runtime::new().unwrap();
    let listener = std::thread::scope(|scope| {
        let bound = scope.spawn(|| runtime.block_on(TcpListener::bind(at)));
        bound.join().unwrap().unwrap()
    });
    let at = listener.local_addr().unwrap();
    let router = router(at);
    let served = axum::serve(listener, router).with_graceful_shutdown(stopping);
    runtime.spawn(async move { served.await.unwrap() });
    (at, runtime)
}

impl Server {
    pub fn start() -> Self {
        let any = SocketAddr::from(([127, 0, 0, 1], 0));
        let page = get(async || axum::response::Html("<title>Away</title><p>Another site</p>"));
        let (away, elsewhere) = serve(any, |_| {
            Router::new()
                .route("/", page)
                .route("/pretend", axum::routing::any(pretend))
        });
        let app = App {
            done: Arc::default(),
            changed: Sender::new(()),
            answered: Sender::new(false),
            is_locked: Arc::default(),
            drawn: Arc::default(),
            asked: Arc::default(),
            submissions: Arc::default(),
            release: Arc::default(),
            read: Arc::default(),
            away: format!("http://{away}/").into(),
        };
        let mut server = Self {
            app,
            at: any,
            running: None,
            goes_on: None,
            away: Some(elsewhere),
        };
        server.start_again();
        server
    }

    pub fn address(&self, path: &str) -> String {
        format!("http://{}{path}", self.at)
    }

    pub fn stop(&mut self) {
        if let Some(running) = self.running.take() {
            running.shutdown_background();
        }
    }

    /// Answers what it has been asked, and nothing from then on.
    pub fn finish(&mut self) {
        self.goes_on = None;
    }

    /// Answers with `status` as a proxy does while what is behind it, which has been stopped, restarts.
    pub fn stand_in(&mut self, status: StatusCode) {
        let answer = async move || status;
        self.running = Some(serve(self.at, |_| Router::new().fallback(answer)).1);
    }

    pub fn start_again(&mut self) {
        self.stop();
        let (goes_on, stopping) = oneshot::channel::<()>();
        let stopping = stopping.map(drop).shared();
        let router = router(self.app.clone()).open_until(stopping.clone());
        let (at, running) = serve_until(self.at, |_| router, stopping);
        self.at = at;
        self.running = Some(running);
        self.goes_on = Some(goes_on);
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // A runtime waits for its tasks if it is only dropped, which a test that is one itself may not do.
        self.stop();
        if let Some(away) = self.away.take() {
            away.shutdown_background();
        }
    }
}
