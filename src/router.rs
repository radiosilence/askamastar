//! Pages and actions on an axum router.

use askama_datastar::{is_datastar, script};
use axum::Router;
use axum::extract::{FromRequestParts, Request};
use axum::handler::Handler;
use axum::http::uri::Authority;
use axum::http::{HeaderName, Method, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, on};

use crate::answer::in_place;
use crate::body::SCRIPT;
use crate::here::{Drawing, Here, during};
use crate::{Back, Page, Route, page};

/// What askamastar adds to axum's [`Router`]. The routes are axum's own, so they merge, take layers and share state
/// with any others.
///
/// An address is written from the root of the site, so a router with these is merged into another, not nested under a
/// prefix.
pub trait RouterExt<S> {
    /// Puts page `P` at its address.
    #[must_use]
    fn page<P>(self) -> Self
    where
        P: Page + FromRequestParts<S, Rejection: IntoResponse>,
        P::Cx: FromRequestParts<S, Rejection: IntoResponse>;

    /// Puts `handler` at the route that is its first or last argument:
    ///
    /// ```
    /// use askamastar::{RouterExt, post};
    /// use axum::{Router, extract::State};
    ///
    /// #[post("/albums/{id}/rename")]
    /// struct Rename {
    ///     id: u32,
    ///     title: String,
    /// }
    ///
    /// async fn rename(State(app): State<()>, Rename { id, title }: Rename) {}
    ///
    /// let app: Router<()> = Router::new().handle(rename);
    /// ```
    ///
    /// A POST that another site's page sent is refused with 403. Browsers say so themselves, except on plain HTTP and in
    /// some old versions; there the `Origin` is compared with the `Host`, which a proxy has to pass on unchanged.
    #[must_use]
    fn handle<H, T, I>(self, handler: H) -> Self
    where
        H: Handler<T, S>,
        T: Handles<I> + 'static;

    /// Serves Datastar where [`head`](crate::head) loads it from.
    #[must_use]
    fn datastar(self) -> Self;
}

impl<S: Clone + Send + Sync + 'static> RouterExt<S> for Router<S> {
    fn page<P>(self) -> Self
    where
        P: Page + FromRequestParts<S, Rejection: IntoResponse>,
        P::Cx: FromRequestParts<S, Rejection: IntoResponse>,
    {
        self.route(P::PATH, get(page::serve::<P, S>))
    }

    fn handle<H, T, I>(self, handler: H) -> Self
    where
        H: Handler<T, S>,
        T: Handles<I> + 'static,
    {
        self.route(
            T::Route::PATH,
            on(T::Route::METHOD, handler).layer(from_fn(act)),
        )
    }

    fn datastar(self) -> Self {
        self.route(SCRIPT, get(script::serve))
    }
}

/// What every action goes through. One that another site's page asked for is refused.
///
/// What a handler draws for a page that asked in place is drawn as that page's own parts are.
async fn act(request: Request, next: Next) -> Response {
    let is_action = request.method() == Method::POST;
    if is_action && !is_own(&request) {
        return (StatusCode::FORBIDDEN, "This came from another site.").into_response();
    }
    if !is_datastar(request.headers()) {
        return next.run(request).await;
    }
    let from = Back::of(request.headers()).address();
    let here = Here::new(from.unwrap_or_default(), Drawing::Part);
    let answer = during(here, next.run(request)).await;
    if is_action {
        in_place(answer).await
    } else {
        answer
    }
}

/// Whether one of this site's own pages sent it. A browser says where a request comes from in `Sec-Fetch-Site`, and an
/// older one in `Origin`; a request with neither is not a browser's, so it carries nobody's cookies.
fn is_own(request: &Request) -> bool {
    let text = |name: HeaderName| {
        let value = request.headers().get(name);
        value.map(|value| value.to_str().unwrap_or_default())
    };
    if let Some(site) = text(HeaderName::from_static("sec-fetch-site")) {
        return matches!(site, "same-origin" | "none");
    }
    let Some(origin) = text(header::ORIGIN) else {
        return true;
    };
    let host = origin.split_once("://").map(|(_, host)| host);
    // HTTP/2 names the host in the request's own address.
    let own = text(header::HOST).or_else(|| request.uri().authority().map(Authority::as_str));
    host.is_some() && host == own
}

/// The arguments of a handler, one of them a [`Route`]: the first, or the last, which is where one that reads a form
/// has to be.
#[diagnostic::on_unimplemented(
    message = "neither the first argument of this handler nor its last is a route",
    note = "`handle` reads the path off the handler: its first or last argument is a struct under `#[askamastar::get]` or `#[askamastar::post]`"
)]
pub trait Handles<I> {
    /// The route it answers.
    type Route: Route;
}

#[doc(hidden)]
pub struct First;
#[doc(hidden)]
pub struct Last;

macro_rules! handles {
    (@last) => {};
    (@last $($arg:ident)+) => {
        impl<M, $($arg,)+ R: Route> Handles<Last> for (M, $($arg,)+ R) {
            type Route = R;
        }
    };
    ($($arg:ident)*) => {
        impl<M, R: Route, $($arg),*> Handles<First> for (M, R, $($arg,)*) {
            type Route = R;
        }
        handles!(@last $($arg)*);
    };
}

handles!();
handles!(A);
handles!(A B);
handles!(A B C);
handles!(A B C D);
handles!(A B C D E);
handles!(A B C D E F);
handles!(A B C D E F G);
