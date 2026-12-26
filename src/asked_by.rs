//! What asks for something: a browser that is loading a page, a page that is open, or anything else.

use std::convert::Infallible;
use std::future::{Future, ready};

use askama_datastar::is_datastar;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{HeaderMap, header};

/// What a request comes from, for what answers one differently: a page that is opened may lead to a sign-in on another
/// site, which one that is loaded in place cannot, and is where something that failed may be tried again, which it is not
/// each time that an open page connects.
///
/// It is an extractor, for a [`Cx`](crate::Page::Cx), and [`of`](Self::of) reads it from the headers, for a layer:
///
/// ```
/// use askamastar::AskedBy;
/// use axum::extract::Request;
/// use axum::http::StatusCode;
/// use axum::middleware::Next;
/// use axum::response::{IntoResponse, Redirect, Response};
/// # fn is_signed_in(_: &Request) -> bool { false }
///
/// async fn signed_in(asked_by: AskedBy, request: Request, next: Next) -> Response {
///     if is_signed_in(&request) {
///         return next.run(request).await;
///     }
///     match asked_by {
///         AskedBy::Browser => Redirect::to("https://login.example/").into_response(),
///         _ => StatusCode::UNAUTHORIZED.into_response(),
///     }
/// }
/// ```
///
/// After an answer that is no page, as that 401 is, the page has the browser load the address itself, which is then sent
/// to sign in. So does one whose stream is answered so. A script that follows a redirect cannot leave the site.
///
/// It says how a page came to be asked for, and not what [`load`](crate::Page::load) is called for. The `Cx` of a page that
/// is opened is kept for its first stream, and `load` is given that at each change too. So what is to be done once, as a
/// page is opened, is done where the `Cx` is extracted. The first stream is [`Stream`](Self::Stream), like those after it.
///
/// It is read from what a request says of itself, which anybody can write, so it is no protection against another site.
/// [`handle`](crate::RouterExt::handle) refuses what that sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AskedBy {
    /// A browser, for somebody who opens the page or loads it again, or who sent a form without scripts. It follows a
    /// redirect to any site.
    Browser,
    /// A page that is open: for a link that was followed in place, an action, or a part of it.
    Page,
    /// The stream of a page that is open, to be sent what has changed.
    Stream,
    /// Anything that does not ask for a page, such as an `<img>`, a script's own `fetch`, or another program.
    Other,
}

impl AskedBy {
    /// What sent a request with these headers.
    ///
    /// A browser that loads a page says that it takes `text/html`, which it does not for anything that is on one. What
    /// does not say what it takes is counted with it.
    #[must_use]
    pub fn of(headers: &HeaderMap) -> Self {
        if is_datastar(headers) {
            return if headers.contains_key("last-event-id") {
                Self::Stream
            } else {
                Self::Page
            };
        }
        let takes = headers.get(header::ACCEPT);
        let takes_page = takes.is_none_or(|takes| {
            let takes = String::from_utf8_lossy(takes.as_bytes());
            takes.to_ascii_lowercase().contains("text/html")
        });
        if takes_page {
            Self::Browser
        } else {
            Self::Other
        }
    }
}

impl<S: Sync> FromRequestParts<S> for AskedBy {
    type Rejection = Infallible;

    fn from_request_parts(
        parts: &mut Parts,
        _: &S,
    ) -> impl Future<Output = Result<Self, Infallible>> + Send {
        ready(Ok(Self::of(&parts.headers)))
    }
}
