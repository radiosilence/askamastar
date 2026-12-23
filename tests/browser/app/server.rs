//! The application on a port, which can be stopped and started there again.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tokio::sync::watch::Sender;

use super::others::pretend;
use super::{App, router};

pub struct Server {
    pub app: App,
    at: SocketAddr,
    running: Option<Runtime>,
    away: Option<Runtime>,
}

/// Runs `router` by itself, so that stopping it drops every connection it has.
pub fn serve(at: SocketAddr, router: impl FnOnce(SocketAddr) -> Router) -> (SocketAddr, Runtime) {
    let runtime = Runtime::new().unwrap();
    let listener = std::thread::scope(|scope| {
        let bound = scope.spawn(|| runtime.block_on(TcpListener::bind(at)));
        bound.join().unwrap().unwrap()
    });
    let at = listener.local_addr().unwrap();
    let router = router(at);
    runtime.spawn(async move { axum::serve(listener, router).await.unwrap() });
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
            is_locked: Arc::default(),
            drawn: Arc::default(),
            read: Arc::default(),
            away: format!("http://{away}/").into(),
        };
        let (at, running) = serve(any, |_| router(app.clone()));
        Self {
            app,
            at,
            running: Some(running),
            away: Some(elsewhere),
        }
    }

    pub fn address(&self, path: &str) -> String {
        format!("http://{}{path}", self.at)
    }

    pub fn stop(&mut self) {
        if let Some(running) = self.running.take() {
            running.shutdown_background();
        }
    }

    /// Answers as a proxy does while what is behind it, which has been stopped, restarts.
    pub fn stand_in(&mut self) {
        let answer = async || StatusCode::SERVICE_UNAVAILABLE;
        self.running = Some(serve(self.at, |_| Router::new().fallback(answer)).1);
    }

    pub fn start_again(&mut self) {
        let app = self.app.clone();
        self.running = Some(serve(self.at, |_| router(app)).1);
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
