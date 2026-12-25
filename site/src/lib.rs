//! askamastar.radiosilence.dev, an application of askamastar. Its pages are the README, `docs/` and the changelog as they
//! are in the repository, and it serves `examples/todo` to whoever is reading.
//!
//! The example is an application by itself, whose files name one another by `crate`, so it is in a crate of its own, which is
//! the binary, and is given to this.

pub mod assets;
pub mod bookshop;
pub mod docs;
pub mod lists;
pub mod routes;
mod search;
mod visitor;

use askama_datastar::Csp;
use askamastar::RouterExt as _;
use axum::Router;
use axum::http::header::{
    CONTENT_SECURITY_POLICY, HeaderName, HeaderValue, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
};
use tower_http::compression::CompressionLayer;
use tower_http::compression::predicate::{NotForContentType, Predicate as _, SizeAbove};
use tower_http::set_header::SetResponseHeaderLayer;

use lists::Lists;

/// What a page may load. The first has two windows in it with the list in each.
fn policy() -> Csp {
    Csp::new().datastar().allow("frame-src", "'self'")
}

/// The site, where each visitor has a list that `new` makes.
pub fn app(new: fn() -> Router) -> Router {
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
        .merge(lists::router(Lists::new(new)))
        .merge(assets::router())
        .datastar()
        .merge(bookshop::router())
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
