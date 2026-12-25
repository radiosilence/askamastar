//! Pages and actions on an axum router.

use askama_datastar::{is_datastar, script};
use axum::extract::{FromRequestParts, Request, State};
use axum::handler::Handler;
use axum::http::uri::Authority;
use axum::http::{HeaderName, Method, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, on};
use axum::{Extension, Router};

use crate::answer::in_place;
use crate::body::SCRIPT;
use crate::here::{Drawing, Here, during};
use crate::nowhere::Nowhere;
use crate::under::under;
use crate::until::Until;
use crate::{Back, Page, Route, page};

/// What askamastar adds to axum's [`Router`]. The routes are axum's own, so they merge, take layers and share state
/// with any others.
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

    /// Has `handler` answer for an address that leads nowhere: one that no route has, and one of a page whose path cannot
    /// be read, such as `/albums/abc` where the `id` is a number.
    ///
    /// ```ignore
    /// async fn missing(State(app): State<App>) -> impl IntoResponse {
    ///     instead(StatusCode::NOT_FOUND, Missing { layout: Layout::of(&app).await })
    /// }
    ///
    /// let app = Router::new().page::<Album>().nowhere(missing);
    /// ```
    ///
    /// What it answers with [`instead`](crate::instead()) is a page at the address that was asked for, shown in place where
    /// a link leads there. It takes the state of the router that the pages are on, or none. It is for the pages that this has already, and is this router's
    /// [`fallback`](Router::fallback), so there is one in an application. An action whose path cannot be read is still
    /// answered with a line of text.
    #[doc(alias = "404")]
    #[doc(alias = "fallback")]
    #[must_use]
    fn nowhere<H, T>(self, handler: H) -> Self
    where
        H: Handler<T, S>,
        T: 'static;

    /// Serves Datastar where [`head`](crate::head) loads it from.
    #[must_use]
    fn datastar(self) -> Self;

    /// Serves all of this at a path of the site, such as `/music`, instead of at its root:
    ///
    /// ```
    /// use askamastar::{RouterExt, get};
    /// use axum::Router;
    ///
    /// #[get("/albums/{id}")]
    /// struct Album {
    ///     id: u32,
    /// }
    ///
    /// // Leads to `/music/albums/3`.
    /// async fn random(_: Random) -> String {
    ///     Album::at(3).to_string()
    /// }
    ///
    /// #[get("/random")]
    /// struct Random;
    ///
    /// let app: Router = Router::new().handle(random).datastar().under("/music");
    /// ```
    ///
    /// Every address that is written while it answers begins with that: in a page and its parts, in a stream, by a handler,
    /// and by a layer that this has already. The routes are declared as they were, and take what is under the path. `/` is
    /// where it is without this, and a `/` at the end makes no difference, so it can be the path of an address in a
    /// configuration.
    ///
    /// Use it in place of axum's [`nest`](Router::nest), which what writes an address is not told of. A proxy in front has to
    /// leave the path on what it passes on.
    ///
    /// As in a `nest`, the `Uri` that a layer or a handler of this reads is without the path. The one to compare with an
    /// address, or to come back to after a login, is axum's [`OriginalUri`](axum::extract::OriginalUri), which has it.
    ///
    /// An address that is only text in a template, such as `/style.css`, still leads to the root of the site. One that a
    /// route writes does not, and what is no page can have a route too. What is written outside a request, by a job or in
    /// another thread as with `spawn_blocking`, has no path before it.
    ///
    /// # Panics
    ///
    /// If `path` does not begin with one `/`, or has something in it other than letters, digits, `-`, `.`, `_` and `~`.
    #[must_use]
    fn under(self, path: &str) -> Self;

    /// Ends the streams of open pages once `stopping` is done. A server that stops gracefully waits for what it has begun to
    /// answer, and would wait for as long as somebody has a page open:
    ///
    /// ```no_run
    /// use askamastar::RouterExt;
    /// use axum::Router;
    /// use futures_util::FutureExt;
    /// use tokio::net::TcpListener;
    ///
    /// # async fn asked_to_stop() {}
    /// # async fn serve(app: Router, listener: TcpListener) -> std::io::Result<()> {
    /// let stopping = asked_to_stop().shared();
    /// axum::serve(listener, app.open_until(stopping.clone()))
    ///     .with_graceful_shutdown(stopping)
    ///     .await
    /// # }
    /// ```
    ///
    /// The page stays as it is meanwhile. Its browser opens the stream again by itself, and is sent what has changed by
    /// whatever answers at its address then.
    ///
    /// It is for the pages that this has already. A stream that a handler of the application's own answers with is its own to
    /// end.
    #[doc(alias = "graceful shutdown")]
    #[must_use]
    fn open_until(self, stopping: impl Future<Output = ()> + Send + 'static) -> Self;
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

    fn nowhere<H, T>(self, handler: H) -> Self
    where
        H: Handler<T, S>,
        T: 'static,
    {
        let nowhere = Nowhere::new(handler);
        let unknown = nowhere.clone();
        self.fallback(move |State(state): State<S>, request: Request| {
            unknown.clone().answer(request, state)
        })
        .layer(Extension(nowhere))
    }

    fn datastar(self) -> Self {
        self.route(SCRIPT, get(script::serve))
    }

    fn under(self, path: &str) -> Self {
        under(self, path)
    }

    fn open_until(self, stopping: impl Future<Output = ()> + Send + 'static) -> Self {
        self.layer(Extension(Until::new(stopping)))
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
