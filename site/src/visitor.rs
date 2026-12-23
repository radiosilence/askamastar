//! Who is asking, so that each has a list of their own: a number in a cookie, which says nothing else of them.

use std::hash::{BuildHasher as _, RandomState};

use axum::extract::Request;
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Visitor(u64);

const NAME: &str = "visitor";

impl Visitor {
    /// Each `RandomState` has keys of its own, which nobody is told.
    fn new() -> Self {
        Self(RandomState::new().hash_one(NAME))
    }

    fn of(headers: &HeaderMap) -> Option<Self> {
        let cookies = headers.get_all(COOKIE).iter();
        let cookies = cookies.filter_map(|cookies| cookies.to_str().ok());
        let mut cookies = cookies.flat_map(|cookies| cookies.split(';'));
        let number = cookies.find_map(|cookie| cookie.trim().strip_prefix(NAME)?.strip_prefix('='));
        u64::from_str_radix(number?, 16).ok().map(Self)
    }
}

/// Gives whoever has no number one, and says to the rest of the site which it is.
///
/// They are answered as if they had asked with it. A page's stream goes on from the page if both were asked for with the
/// same cookies.
pub async fn known(mut request: Request, next: Next) -> Response {
    if let Some(visitor) = Visitor::of(request.headers()) {
        request.extensions_mut().insert(visitor);
        return next.run(request).await;
    }
    let visitor = Visitor::new();
    let cookie = format!("{NAME}={:x}", visitor.0);
    let header = |text: &str| HeaderValue::from_str(text).expect("a number is all ASCII");
    request.extensions_mut().insert(visitor);
    request.headers_mut().insert(COOKIE, header(&cookie));
    let mut answer = next.run(request).await;
    let cookie = header(&format!("{cookie}; Path=/; HttpOnly; SameSite=Lax"));
    answer.headers_mut().append(SET_COOKIE, cookie);
    answer
}

#[cfg(test)]
impl Visitor {
    pub fn number(number: u64) -> Self {
        Self(number)
    }
}
