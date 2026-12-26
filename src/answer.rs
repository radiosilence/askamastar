//! What an action answers, and how a page that sent it in place is told of that.
//!
//! Such a page asks with `fetch`, which would follow a redirect itself, and Datastar drops what comes with an error. So both
//! are told in an event that `body` acts on. Datastar passes on any event whose name starts with its own, and does nothing
//! with those it does not know.

use std::convert::Infallible;

use axum::body::{Body, HttpBody as _, to_bytes};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, IntoResponseParts, Response, ResponseParts};

use crate::DrawError;
use crate::route::Unread;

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
/// [`handle`](crate::RouterExt::handle). Any other answer is as it was. Pages the person was on before are the browser's,
/// which may show one as it was left: a page with something private on it sends `Cache-Control: no-store`.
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
/// <output{{ askamastar::keep("said") }} data-on:datastar-fetch="evt.detail.type == 'datastar-said' && (el.textContent = evt.detail.argsRaw.text)"></output>
/// ```
///
/// It is the event in which a component hears [why an action failed](crate::Action::form), whose type is `error`.
///
/// An action that answers with a [view](macro@crate::view) says them beside it, once that is on the page:
/// `(said("Two-step sign-in is off."), Factors { .. })`.
///
/// The words are only ever text. They are dropped if they are over 4 kB, and from an answer that is an error, has a body
/// other than a view's, or is a 307 or a 308, which has the form posted again. Where the answer leads to a file, they are
/// said on the page shown, which stays as the browser downloads it.
///
/// They are kept nowhere, so they can be lost. The browser loads the page itself after a redirect that is [`afresh`], sets
/// a cookie or leads off the site, for a page with [a newer script](crate::body()), and
/// without scripts, and is told nothing. Somebody on their way to another page when the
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

/// `answer` as a page that sent the action in place is told of it.
pub async fn in_place(answer: Response) -> Response {
    let status = answer.status();
    if status.is_client_error() || status.is_server_error() {
        failed(answer).await
    } else {
        told(answer).await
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

/// An error, with what the handler said if that is plain text. The `<body>` makes the event of it that Datastar would, and
/// the page only ever sets the words as text.
async fn failed(response: Response) -> Response {
    let kind = response.headers().get(header::CONTENT_TYPE);
    let is_text = kind.is_some_and(|kind| kind.as_bytes().starts_with(b"text/plain"));
    let own = response.extensions();
    // What this crate says itself is for whoever wrote the application.
    if !is_text || own.get::<Unread>().is_some() || own.get::<DrawError>().is_some() {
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

/// Whether Datastar puts what it is answered with on the page.
fn is_view(response: &Response) -> bool {
    let kind = response.headers().get(header::CONTENT_TYPE);
    response.status() == StatusCode::OK
        && kind.is_some_and(|kind| kind.as_bytes().starts_with(b"text/html"))
}

/// What a header of an answer says of where a view goes, and the name that an event has for the same.
const PLACES: [(&str, &str); 5] = [
    ("datastar-selector", "selector"),
    ("datastar-mode", "mode"),
    ("datastar-namespace", "namespace"),
    ("datastar-use-view-transition", "useViewTransition"),
    (
        "datastar-view-transition-selector",
        "viewTransitionSelector",
    ),
];

/// A view as the event that Datastar would have made of it, and then what was `said`.
async fn beside(response: Response, said: &str) -> Response {
    let (mut parts, body) = response.into_parts();
    let Ok(view) = to_bytes(body, usize::MAX).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let view = String::from_utf8_lossy(&view);
    // After a whole page the browser loads its own again, and nothing is told on one that may have been somebody else's.
    if view.contains("</body>") {
        return Response::from_parts(parts, Body::from(view.into_owned()));
    }
    let mut event = String::from("event: datastar-patch-elements\n");
    let mut say = |name: &str, text: &str| {
        for part in ["data: ", name, " ", text, "\n"] {
            event.push_str(part);
        }
    };
    for (header, name) in PLACES {
        let place = parts.headers.remove(header);
        if let Some(place) = place.as_ref().and_then(|place| place.to_str().ok()) {
            say(name, place);
        }
    }
    // A carriage return would end a line of an event, and is a line feed to whoever reads markup.
    let view = view.replace("\r\n", "\n");
    for line in view.split(['\n', '\r']) {
        say("elements", line);
    }
    event.push('\n');
    event.push_str(said);
    in_event(Response::from_parts(parts, Body::empty()), event)
}

/// A redirect, for the `<body>` to go there as it would to a link. A `fetch` would end at a page that Datastar cannot say
/// the address of, and would fail if it left the site. A 307 or a 308 asks for the form to be posted again, which `fetch`
/// does and a visit would not.
///
/// What the action [`said`] goes with it, for the `<body>` to say there. Beside an answer that leads nowhere and has
/// nothing in it, that is an event by itself, the one an application listens for, and beside a view it comes after that.
async fn told(response: Response) -> Response {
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
        if text.is_empty() || !response.status().is_success() {
            return response;
        }
        let said = format!("event: datastar-said\n{text}\n");
        if response.body().is_end_stream() {
            return in_event(response, said);
        }
        return if is_view(&response) {
            beside(response, &said).await
        } else {
            response
        };
    };
    // A page's stream was opened with the cookies there were, and goes on drawing by those.
    let is_afresh = response.extensions().get::<Afresh>().is_some()
        || response.headers().contains_key(header::SET_COOKIE);
    let afresh = if is_afresh { "data: afresh true\n" } else { "" };
    let event = format!("event: datastar-go\ndata: to {to}\n{afresh}{text}\n");
    in_event(response, event)
}
