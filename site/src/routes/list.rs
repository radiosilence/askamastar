//! `/list`, which is the example as it is, `examples/todo`. The same list is at `/window` by itself, for a frame in another
//! page.

use axum::extract::{Request, State};
use axum::http::header::CONTENT_SECURITY_POLICY;
use axum::http::{Method, StatusCode};
use axum::middleware::from_fn;
use axum::response::{IntoResponse as _, Response};
use axum::routing::any;
use axum::{Extension, Router};
use tower::ServiceExt as _;
use tower_http::limit::RequestBodyLimitLayer;

use super::index::Story;
use crate::lists::Lists;
use crate::policy;
use crate::visitor::{Visitor, known};

/// Where a list is with the site around it, and where it is by itself.
pub const WHOLE: &str = "/list";
pub const WINDOW: &str = "/window";

/// How much a form may say.
const FORM: usize = 1024;

pub fn router() -> Router {
    let theirs = any(theirs).layer(RequestBodyLimitLayer::new(FORM));
    let at = |path: &str| {
        Router::new()
            .route(path, theirs.clone())
            .route(&format!("{path}/"), theirs.clone())
            .route(&format!("{path}/{{*rest}}"), theirs.clone())
    };
    at(WHOLE)
        .merge(at(WINDOW))
        .with_state(Lists::default())
        .layer(from_fn(known))
}

/// Whether the page being drawn is for a frame.
pub fn is_in_a_window() -> bool {
    // Every address begins with where the application is.
    Story::at().to_string().starts_with(WINDOW)
}

async fn theirs(
    State(lists): State<Lists>,
    Extension(who): Extension<Visitor>,
    request: Request,
) -> Response {
    let path = request.uri().path();
    let is_in_a_window = path.starts_with(WINDOW);
    let is_to = |list| path.ends_with(list);
    let adds = request.method() == Method::POST && ["/tasks", "/steps"].into_iter().any(is_to);
    let (app, is_full) = lists.of(who, request.headers());
    if adds && is_full {
        return (StatusCode::CONFLICT, "This list is full.").into_response();
    }
    let Ok(mut answer) = app.oneshot(request).await;
    // What the example refuses is not on the list.
    if adds && !answer.status().is_client_error() {
        lists.grew(who);
    }
    if is_in_a_window {
        let policy = policy().allow("frame-ancestors", "'self'").header_value();
        answer.headers_mut().insert(CONTENT_SECURITY_POLICY, policy);
    }
    answer
}
