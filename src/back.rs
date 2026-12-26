//! Back to the page a form was sent from.

use std::convert::Infallible;
use std::future::{Future, ready};

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::uri::PathAndQuery;
use axum::http::{HeaderMap, HeaderName, StatusCode, Uri, header};
use axum::response::{IntoResponse, Redirect, Response};

use crate::Address;
use crate::route::from_text;
use crate::under::own;

/// The page an action was asked for on, for a handler that leaves the person there, with whatever they had searched
/// for:
///
/// ```
/// use askamastar::{Back, post};
/// use axum::extract::State;
///
/// #[post("/albums/{id}/star")]
/// struct Star {
///     id: u32,
/// }
///
/// async fn star(State(app): State<()>, back: Back, Star { id }: Star) -> Back {
///     back
/// }
/// ```
///
/// Where the browser did not say which page that was, the answer is a 204: it stays on the page it has, which shows what
/// was done if it is [live](crate::Page::changes) and otherwise once it is loaded again. [`or`](Self::or) leads
/// to a page of the application's choosing instead.
///
/// An [`Action::form`](crate::Action::form) that is sent in place says which page it is on. Without scripts, and where an
/// attribute of the application's own posts the action, it is the request's `Referer`, which a browser leaves out under a
/// `Referrer-Policy` of `no-referrer`. Either way it leads nowhere but this site, and nowhere on it outside the path that
/// the application is [under](crate::RouterExt::under). An action that takes away the page it is asked for on redirects
/// somewhere else.
#[derive(Clone, Debug)]
pub struct Back(Option<SentFrom>);

/// The header in which the `<body>` says which page a form is sent from. A browser does not leave this one out.
const FROM: HeaderName = HeaderName::from_static("askamastar-from");

#[derive(Clone, Debug)]
struct SentFrom {
    address: String,
    /// Where in that the application's own begins, after the path that it is [under](crate::RouterExt::under).
    own: usize,
}

impl Back {
    /// That page, if it is an `A`: for an action that does one thing where what it acts on is shown, and another
    /// elsewhere.
    ///
    /// ```
    /// use askamastar::{Address, Back, get, post};
    /// use axum::response::Redirect;
    ///
    /// #[get("/albums")]
    /// struct Albums {}
    ///
    /// #[get("/albums/{id}")]
    /// struct Album {
    ///     id: u32,
    /// }
    ///
    /// #[post("/albums/{id}/delete")]
    /// struct Delete {
    ///     id: u32,
    /// }
    ///
    /// async fn delete(back: Back, Delete { id }: Delete) -> Redirect {
    ///     match back.at::<Album>() {
    ///         Some(at) if at.id == id => Albums::at().redirect(),
    ///         _ => back.or(&Albums::at()),
    ///     }
    /// }
    /// ```
    ///
    /// It is read as a request for the page would be, so what the search says wrongly has its default. `None` as well if
    /// the browser did not say.
    ///
    /// Only the address is looked at, not which route answered it. With a page at `/albums/new` beside `/albums/{id}`
    /// whose `id` is text, this is an album called `new` on the former, where axum gives the page to the other route.
    #[must_use]
    pub fn at<A: Address>(&self) -> Option<A> {
        let SentFrom { address, own } = self.0.as_ref()?;
        let at = &address[*own..];
        let (path, query) = at.split_once('?').unwrap_or((at, ""));
        from_text(path, query)
    }

    pub(crate) fn of(headers: &HeaderMap) -> Self {
        let from = headers.get(FROM).or_else(|| headers.get(header::REFERER));
        let from = from.and_then(|from| Uri::try_from(from.as_bytes()).ok());
        let at = from.as_ref().and_then(Uri::path_and_query);
        let at = at.map(PathAndQuery::as_str).filter(|at| {
            // `//host` and `/\host` are addresses on another site.
            let rest = at.strip_prefix('/');
            rest.is_some_and(|rest| !rest.starts_with(['/', '\\']))
        });
        Self(at.and_then(|at| {
            Some(SentFrom {
                own: at.len() - own(at)?.len(),
                address: at.to_owned(),
            })
        }))
    }

    /// That page's address, as a link to it is written.
    pub(crate) fn address(self) -> Option<String> {
        self.0.map(|from| from.address)
    }

    /// Back to that page, or to `other` if the browser did not say.
    pub fn or(self, other: &impl Address) -> Redirect {
        self.address()
            .map_or_else(|| other.redirect(), |at| Redirect::to(&at))
    }
}

/// A redirect to that page, or a 204 if the browser did not say which it was.
impl IntoResponse for Back {
    fn into_response(self) -> Response {
        self.address().map_or_else(
            || StatusCode::NO_CONTENT.into_response(),
            |at| Redirect::to(&at).into_response(),
        )
    }
}

impl<S: Sync> FromRequestParts<S> for Back {
    type Rejection = Infallible;

    fn from_request_parts(
        parts: &mut Parts,
        _: &S,
    ) -> impl Future<Output = Result<Self, Infallible>> + Send {
        ready(Ok(Self::of(&parts.headers)))
    }
}
