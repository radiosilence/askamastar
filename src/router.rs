//! Pages and actions on an axum router.

use std::convert::Infallible;

use askama_datastar::{is_datastar, script};
use axum::Router;
use axum::body::{Body, HttpBody as _, to_bytes};
use axum::extract::{FromRequestParts, Request};
use axum::handler::Handler;
use axum::http::uri::Authority;
use axum::http::{HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, IntoResponseParts, Response, ResponseParts};
use axum::routing::{get, on};

use crate::body::SCRIPT;
use crate::here::{Drawing, Here, during};
use crate::route::Unread;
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

#[derive(Clone)]
struct Afresh;

/// The answer of an action after which nothing of the page it was sent from should be left: who is signed in has
/// changed. The browser loads the page the answer leads to, where it would have been read in place, so what was typed,
/// what is in signals and what is [kept](crate::keep()) are gone with the page they were on.
///
/// ```
/// use askamastar::{afresh, post};
/// use axum::response::{IntoResponse, Redirect};
///
/// #[post("/sign-out")]
/// struct SignOut {}
///
/// async fn sign_out(SignOut {}: SignOut) -> impl IntoResponse {
///     // The session ends here.
///     afresh(Redirect::to("/"))
/// }
/// ```
///
/// An answer that sets a cookie is one already. This is for an application whose sessions are a layer around its router,
/// which sets the cookie after the action has answered.
///
/// It says something only of a redirect with a 301, a 302 or a 303, as `Redirect::to` answers, from a handler added with
/// [`handle`](RouterExt::handle). Any other answer is as it was. Pages the person was on before are the browser's, which
/// may show one as it was left: a page with something private on it sends `Cache-Control: no-store`.
pub fn afresh(answer: impl IntoResponse) -> Response {
    let mut answer = answer.into_response();
    answer.extensions_mut().insert(Afresh);
    answer
}

/// What an action did, as [`said`] has it.
#[derive(Clone, Debug)]
pub struct Said(String);

/// Tells the person what an action did, where nothing on the page shows it. It goes before any answer:
///
/// ```
/// use askamastar::{Back, Said, post, said};
///
/// #[post("/users/{user}/ban")]
/// struct Ban {
///     user: String,
/// }
///
/// async fn ban(back: Back, Ban { user }: Ban) -> (Said, Back) {
///     // The user is banned here.
///     (said(format!("Banned {user}")), back)
/// }
/// ```
///
/// The `<body>` raises a `datastar-fetch` event on `document` once the page the answer leads to is shown. That is at once
/// if it is shown already, if the answer leads nowhere, as a 204 does, or if the person has gone elsewhere meanwhile. The
/// event's `detail.type` is `datastar-said`, `detail.el` the form, or whatever else posted the action, and
/// `detail.argsRaw.text` the words:
///
/// ```html
/// <output data-on:datastar-fetch="evt.detail.type == 'datastar-said' && (el.textContent = evt.detail.argsRaw.text)"></output>
/// ```
///
/// It is the event in which a component hears [why an action failed](crate::Action::form), whose type is `error`.
///
/// The words are only ever text. They are dropped if they are over 4 kB, and from an answer that is an error, has a body,
/// or is a 307 or a 308, which has the form posted again. Where the answer leads to a file, they are said on the page
/// shown, which stays as the browser downloads it.
///
/// They are kept nowhere, so they can be lost. The browser loads the page itself after a redirect that is [`afresh`], sets
/// a cookie or leads off the site, and without scripts, and is told nothing. Somebody on their way to another page when the
/// answer comes is told on the one they are leaving, and what shows it goes with that. So this is never the only place that
/// says something that matters.
#[must_use]
pub fn said(words: impl Into<String>) -> Said {
    Said(words.into())
}

impl IntoResponseParts for Said {
    type Error = Infallible;

    fn into_response_parts(self, mut answer: ResponseParts) -> Result<ResponseParts, Infallible> {
        answer.extensions_mut().insert(self);
        Ok(answer)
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
    let here = Here {
        address: from.unwrap_or_default().into(),
        drawing: Drawing::Part,
        shown: None,
    };
    let response = during(here, next.run(request)).await;
    if !is_action {
        return response;
    }
    if response.status().is_client_error() || response.status().is_server_error() {
        failed(response).await
    } else {
        told(response)
    }
}

/// The most that an action says of what it did, or an error of why: some sentences, for a person.
const WORDS: usize = 4096;

/// `words` as lines of an event's data, whatever is in them, or no lines if they are blank or too long to be for a person.
fn text(words: &str) -> String {
    if words.len() > WORDS || words.trim().is_empty() {
        return String::new();
    }
    // A carriage return ends a line of an event too.
    let words = words.trim().replace("\r\n", "\n");
    let mut lines = String::new();
    for line in words.split(['\n', '\r']) {
        lines.push_str("data: text ");
        lines.push_str(line);
        lines.push('\n');
    }
    lines
}

/// An error as the page that asked is told of it, with what the handler said if that is plain text. Datastar drops the
/// body of an error, and says only its status, so it is told in an event that `body` makes that error of.
///
/// The page only ever sets the words as text.
async fn failed(response: Response) -> Response {
    let kind = response.headers().get(header::CONTENT_TYPE);
    let is_text = kind.is_some_and(|kind| kind.as_bytes().starts_with(b"text/plain"));
    if !is_text || response.extensions().get::<Unread>().is_some() {
        return response;
    }
    let (parts, body) = response.into_parts();
    let status = parts.status.as_u16();
    // One too long to be for a person is an error like any other, with nothing to say.
    let said = to_bytes(body, WORDS).await.unwrap_or_default();
    let text = text(std::str::from_utf8(&said).unwrap_or_default());
    let mut response = Response::from_parts(parts, Body::empty());
    response.headers_mut().remove(header::CONTENT_LENGTH);
    if text.is_empty() {
        return response;
    }
    in_event(
        response,
        format!("event: datastar-failed\ndata: status {status}\n{text}\n"),
    )
}

/// `response` answering with `event`. The rest of it stands, a cookie it sets above all.
fn in_event(mut response: Response, event: String) -> Response {
    *response.status_mut() = StatusCode::OK;
    *response.body_mut() = Body::from(event);
    let headers = response.headers_mut();
    headers.remove(header::LOCATION);
    headers.remove(header::CONTENT_LENGTH);
    let stream = HeaderValue::from_static("text/event-stream");
    headers.insert(header::CONTENT_TYPE, stream);
    response
}

/// A redirect as the page that asked is told of it, for its `<body>` to go there as it would to a link. The browser's
/// `fetch` would follow the redirect itself, to a page Datastar cannot say the address of, and would fail if it left
/// the site.
///
/// A 307 or a 308 asks for the form to be posted again, which `fetch` does and a visit would not.
///
/// What the action [`said`] goes with it, for the `<body>` to say there. Beside an answer that leads nowhere and has
/// nothing in it, that is an event by itself, the one an application listens for.
///
/// Datastar passes on any event whose name starts with its own, and does nothing with those it does not know.
fn told(response: Response) -> Response {
    let said = response.extensions().get::<Said>();
    let text = said.map_or_else(String::new, |Said(words)| text(words));
    let is_redirect = matches!(
        response.status(),
        StatusCode::SEE_OTHER | StatusCode::FOUND | StatusCode::MOVED_PERMANENTLY
    );
    let to = response.headers().get(header::LOCATION);
    let Some(to) = to
        .filter(|_| is_redirect)
        .and_then(|to| std::str::from_utf8(to.as_bytes()).ok())
    else {
        let is_empty = response.status().is_success() && response.body().is_end_stream();
        if text.is_empty() || !is_empty {
            return response;
        }
        return in_event(response, format!("event: datastar-said\n{text}\n"));
    };
    // A page's stream was opened with the cookies there were, and goes on drawing by those.
    let is_afresh = response.extensions().get::<Afresh>().is_some()
        || response.headers().contains_key(header::SET_COOKIE);
    let afresh = if is_afresh { "data: afresh true\n" } else { "" };
    let event = format!("event: datastar-go\ndata: to {to}\n{afresh}{text}\n");
    in_event(response, event)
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
