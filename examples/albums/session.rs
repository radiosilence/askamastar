//! A session, as far as signing out goes.

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::extract::{FromRequestParts, Request};
use axum::http::request::Parts;
use axum::http::{HeaderValue, header};
use axum::middleware::Next;
use axum::response::Response;

/// As much of a session as has a cookie to take away.
#[derive(Clone, Default)]
pub struct Session {
    is_cleared: Arc<AtomicBool>,
}

impl Session {
    pub fn clear(&self) {
        self.is_cleared.store(true, Ordering::Relaxed);
    }

    /// Around the router, as a session's layer is: it sets the cookie when the handler has answered.
    pub async fn layer(mut request: Request, next: Next) -> Response {
        let session = Self::default();
        request.extensions_mut().insert(session.clone());
        let mut answer = next.run(request).await;
        if session.is_cleared.load(Ordering::Relaxed) {
            let gone = HeaderValue::from_static("session=; Max-Age=0");
            answer.headers_mut().append(header::SET_COOKIE, gone);
        }
        answer
    }
}

impl<S: Sync> FromRequestParts<S> for Session {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(parts.extensions.get().cloned().unwrap_or_default())
    }
}
