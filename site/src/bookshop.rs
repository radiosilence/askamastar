//! The bookshop, an example of sandō's: a website whose books come from an API that it asks in GraphQL. It is an application
//! by itself, at `/bookshop`, which the page about it has in a frame.
//!
//! What a visitor does there is only looked at, so everybody has the same one.

use std::net::TcpListener as Bound;

use axum::Router;
use axum::http::HeaderValue;
use axum::http::header::{CONTENT_SECURITY_POLICY, HeaderName, X_FRAME_OPTIONS};
use axum::middleware::map_response;
use axum::response::Response;
use graphql_example::{api::Api, under};
use tokio::net::TcpListener;

/// Where it is.
pub const AT: &str = "/bookshop";

/// The shop, with the API that it asks, which is served to this machine alone.
///
/// # Panics
///
/// If there is no port for that, or this is not called within tokio.
pub fn router() -> Router {
    let api = serve_the_api().expect("there is a port for the API");
    let api = Api::at(api).expect("a client without TLS needs nothing");
    let shop = under(AT, api).expect("the feature `carried` builds its assets in");
    shop.layer(map_response(by_the_site))
}

fn serve_the_api() -> std::io::Result<String> {
    let bound = Bound::bind("127.0.0.1:0")?;
    bound.set_nonblocking(true)?;
    let at = bound.local_addr()?;
    let listener = TcpListener::from_std(bound)?;
    tokio::spawn(async { axum::serve(listener, graphql_example_api::router()).await });
    Ok(format!("http://{at}/graphql"))
}

/// The shop refuses to be in a frame, and is in one of this site's. Nobody is to find it in a search as if it sold books.
async fn by_the_site(mut answer: Response) -> Response {
    let headers = answer.headers_mut();
    headers.remove(X_FRAME_OPTIONS);
    if let Some(policy) = headers.get(CONTENT_SECURITY_POLICY) {
        let policy = policy.to_str().unwrap_or_default();
        let policy = policy.replace("frame-ancestors 'none'", "frame-ancestors 'self'");
        let policy = HeaderValue::from_str(&policy).expect("it was one before");
        headers.insert(CONTENT_SECURITY_POLICY, policy);
    }
    headers.insert(
        HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex"),
    );
    answer
}
