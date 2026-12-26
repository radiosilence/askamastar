//! A page: an address, what it loads, and what it draws. However it is asked for, it is drawn the same way.

use std::convert::Infallible;
use std::future::Future;
use std::sync::Arc;

use askama_datastar::{Html, address, events, go};
use axum::body::Body;
use axum::extract::{FromRequestParts, OriginalUri, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use futures_util::future::join;

use crate::body::PAGE;
use crate::clock::Instant;
use crate::drawn::{Written, draw, gather};
use crate::here::{Drawing, Here, during, within};
use crate::nowhere::Nowhere;
use crate::open::{Asked, Open, Was, take};
use crate::route::Unread;
use crate::under::first;
use crate::{Address, AskedBy, Changes, View, prerender, rest, step};

/// What is at an [`Address`].
///
/// ```ignore
/// impl Page for Album {
///     type Cx = State<App>;
///     type View = AlbumView;
///
///     async fn load(&self, cx: &State<App>) -> axum::response::Result<AlbumView> {
///         let album = cx.albums.get(self.id).ok_or(StatusCode::NOT_FOUND)?;
///         Ok(AlbumView { layout: Layout::of(cx), at: self.clone(), album })
///     }
///
///     fn changes(&self, cx: &State<App>) -> Changes {
///         watch(cx.albums.changed.subscribe())
///     }
/// }
/// ```
///
/// What it draws depends on its address and what it loads, and nothing else. A browser asking for the address, a link
/// followed in place and a change to the data are all answered by [`load`](Self::load), so there is no second way of
/// drawing it to keep in step.
pub trait Page: Address + Send + Sync + 'static {
    /// What it needs of the request: axum's `State<App>`, or an extractor of the application's own that reads the
    /// session too. One that refuses the request, as when nobody is signed in, answers it.
    ///
    /// It is asked for each time that the page connects: as it opens, and about once a minute from then on. That is how long
    /// a page may still be sent to somebody who may no longer see it. [`AskedBy`] says which of these it is asked for.
    ///
    /// One is kept for as long as the page is open, and for ten seconds after a page is sent to somebody who does not open
    /// its stream, so it holds nothing that there are few of, such as a connection to the database.
    type Cx: Send + Sync + 'static;
    /// What it draws.
    type View: View + Send;

    /// Reads what the page shows.
    ///
    /// An error is the answer: a status, a redirect, the application's own error type, or a page drawn
    /// [`instead`](crate::instead()), as for something that is not there. In place, that page is shown, a redirect to
    /// another page shows that one, and after anything else the browser loads the address itself.
    fn load(
        &self,
        cx: &Self::Cx,
    ) -> impl Future<Output = axum::response::Result<Self::View>> + Send;

    /// When what it shows may have changed. A page that does not say so stays as it was loaded, but for the
    /// [parts](crate::Part) of it. One that changes only at times answers `Changes::default()`, which is nothing, at the
    /// others.
    ///
    /// An open page is loaded again at each, four times a second at most, and sent what differs; a change that touches
    /// nothing on the page sends nothing.
    ///
    /// It is asked each time that the page connects, and once more when all that the page and its parts follow has ended. If
    /// nothing can still come, the page asks for nothing from then on. So a page that waits for one thing, as with the
    /// first item of a stream, answers `Changes::default()` once it has that.
    ///
    /// They have to include what the page's own actions change. An action that leads to the page it is on is not followed
    /// by another load, unless its answer sets a cookie or nothing changes the page: these are what show what it did. `cx`
    /// is read from the request once, when the page opens, so what an action may change is read in [`load`](Self::load)
    /// instead.
    fn changes(&self, cx: &Self::Cx) -> Changes {
        let _ = cx;
        Changes::unsaid()
    }
}

/// Why a template could not be drawn. It is not for whoever asked for the page, who is answered with a bare 500. It is in
/// that response's [`extensions`](axum::http::Extensions), for a layer of the application's to log.
#[derive(Clone, Debug)]
pub struct DrawError(pub Arc<askama::Error>);

/// The answer in place of a page that could not be drawn.
pub type Instead = Box<Response>;

/// Loads `page` and draws it, whole. It is about `room` long.
pub async fn write<P: Page>(
    page: &P,
    cx: &P::Cx,
    here: Here,
    room: usize,
) -> Result<Written, Instead> {
    let began = Instant::now();
    let (view, gathered) = during(here.clone(), gather(page.load(cx))).await;
    let view = view.map_err(|e| Box::new(Err::<Infallible, _>(e).into_response()))?;
    let here = Here {
        drawing: Drawing::Whole,
        ..here
    };
    within(here, || draw(&view, &gathered, began, room)).map_err(|e| Box::new(undrawn(e)))
}

pub fn undrawn(e: askama::Error) -> Response {
    let failed = "This page could not be drawn.";
    let mut failed = (StatusCode::INTERNAL_SERVER_ERROR, failed).into_response();
    failed.extensions_mut().insert(DrawError(Arc::new(e)));
    failed
}

/// A view as a handler's answer: what is to be put on the page that asked.
pub fn part(view: &impl View) -> Response {
    match view.draw() {
        Ok(html) => Html::trusted(html).into_response(),
        Err(e) => undrawn(e),
    }
}

/// Answers for a page: whole, whether a browser asks or the page before it does, or as a stream of what has changed
/// since the version of it named in `Last-Event-ID`.
pub async fn serve<P, S>(State(state): State<S>, mut parts: Parts) -> Response
where
    P: Page + FromRequestParts<S, Rejection: IntoResponse>,
    P::Cx: FromRequestParts<S, Rejection: IntoResponse>,
    S: Clone + Send + Sync + 'static,
{
    let asked_by = AskedBy::of(&parts.headers);
    let seen = parts.headers.get("last-event-id");
    let seen = seen.filter(|_| asked_by == AskedBy::Stream);
    let Some(seen) = seen.map(|seen| seen.to_str().unwrap_or_default().to_owned()) else {
        let asked = rest::Asked::of(&parts.headers).filter(|_| asked_by == AskedBy::Page);
        let is_rest = asked.is_some();
        let answer = match asked {
            Some(asked) => piece_by_piece::<P, S>(&state, &mut parts, asked).await,
            None => answer::<P, S>(&state, &mut parts, None).await,
        };
        let mut error = match answer {
            Ok(rest) if is_rest => return rest::unstored(rest),
            Ok(page) => return page,
            Err(instead) => *instead,
        };
        if error.status() == StatusCode::NOT_FOUND
            && error.extensions().get::<Unread>().is_some()
            && let Some(nowhere) = parts.extensions.get::<Nowhere>().cloned()
        {
            let request = Request::from_parts(parts, Body::empty());
            error = nowhere.answer(request, state).await;
        }
        // Tells it from what a proxy says while the application is away. It is no page of any path.
        let no_page = HeaderValue::from_static("none");
        error.headers_mut().entry(PAGE).or_insert(no_page);
        return if is_rest {
            rest::unstored(error)
        } else {
            error
        };
    };
    let at = OriginalUri::from_request_parts(&mut parts, &()).await;
    let at = at.map_or_else(
        |never: Infallible| match never {},
        |OriginalUri(uri)| address(&uri),
    );
    match answer::<P, S>(&state, &mut parts, Some(&seen)).await {
        Ok(response) => response,
        // Datastar asks again after a server's error, waiting longer each time.
        Err(instead) if instead.status().is_server_error() => *instead,
        // It would ask for ever after any other. What was a page is now something else, so the browser is sent to it.
        Err(_) => events([go(&at).into()]),
    }
}

/// The page that is asked for, and what it needs of the request.
async fn read<P, S>(state: &S, parts: &mut Parts) -> Result<(P, P::Cx), Instead>
where
    P: Page + FromRequestParts<S, Rejection: IntoResponse>,
    P::Cx: FromRequestParts<S, Rejection: IntoResponse>,
    S: Send + Sync,
{
    let page = P::from_request_parts(parts, state)
        .await
        .map_err(|e| Box::new(e.into_response()))?;
    let cx = P::Cx::from_request_parts(parts, state)
        .await
        .map_err(|e| Box::new(e.into_response()))?;
    Ok((page, cx))
}

/// Answers with part of the page, which nobody follows.
///
/// Beside a visit, that is of the page which this one has a link to. The link is read first, so that what is sent is no
/// older than the version that it says.
async fn piece_by_piece<P, S>(
    state: &S,
    parts: &mut Parts,
    asked: rest::Asked,
) -> Result<Response, Instead>
where
    P: Page + FromRequestParts<S, Rejection: IntoResponse>,
    P::Cx: FromRequestParts<S, Rejection: IntoResponse>,
    S: Send + Sync,
{
    let (page, cx) = read::<P, S>(state, parts).await?;
    let here = Here::new(page.to_string(), Drawing::Loading);
    let html = write(&page, &cx, here, 0).await?.html;
    let Some(list) = &asked.beside else {
        return Ok(asked.answer(&html));
    };
    let link = asked.link(&html, list);
    let Some(link) = link.filter(|link| link.follow(parts).is_some()) else {
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let (page, cx) = read::<P, S>(state, parts).await?;
    let here = Here::new(page.to_string(), Drawing::Loading);
    let html = write(&page, &cx, here, 0).await?.html;
    Ok(link.answered(asked.answer(&html)))
}

async fn answer<P, S>(state: &S, parts: &mut Parts, seen: Option<&str>) -> Result<Response, Instead>
where
    P: Page + FromRequestParts<S, Rejection: IntoResponse>,
    P::Cx: FromRequestParts<S, Rejection: IntoResponse>,
    S: Send + Sync,
{
    // A page that was kept has a `Cx`, and goes on with that. This may still refuse whoever has been signed out meanwhile.
    let (page, cx) = read::<P, S>(state, parts).await?;
    let cx = Arc::new(cx);
    let asked = Asked::of(&parts.headers, page.to_string());
    let Some(seen) = seen else {
        let open = match step::From::of(&parts.headers) {
            Some(from) => {
                let open = Open::load(page, Arc::clone(&cx), asked);
                match step::<P, S>(state, parts, open, &cx, &from).await? {
                    Ok(step) => return Ok(step),
                    Err(open) => *open,
                }
            }
            None => Open::load(page, cx, asked).await?,
        };
        let may_change = open.may_change();
        let page = open.show();
        let told = prerender::told::<P>(&parts.headers, &page, may_change);
        return Ok(([(PAGE, first())], told, page).into_response());
    };
    let until = parts.extensions.get().cloned();
    let left = match take(&asked).await {
        Some(Was::Loaded(follow)) => return Ok(follow(seen, until)),
        Some(Was::Shown(left)) => Some(left),
        None => None,
    };
    let open = Open::load(page, cx, asked).await?;
    Ok(open.follow(seen, left, until))
}

/// Answers with what makes the page `open` of the one that a step is taken `from`. Both are loaded at once. That is the page
/// `open` itself where all of it is to be sent. Both have the `cx` of this request, so what is done where that is extracted is
/// done once. One that depends on the address makes another page than the browser has, whose version says so.
async fn step<P, S>(
    state: &S,
    parts: &Parts,
    open: impl Future<Output = Result<Open<P>, Instead>>,
    cx: &P::Cx,
    from: &step::From,
) -> Result<Result<Response, Box<Open<P>>>, Instead>
where
    P: Page + FromRequestParts<S, Rejection: IntoResponse>,
    P::Cx: FromRequestParts<S, Rejection: IntoResponse>,
    S: Send + Sync,
{
    let was = async {
        let mut parts = parts.clone();
        rest::search(&mut parts, &from.address)?;
        let page = P::from_request_parts(&mut parts, state).await.ok()?;
        let here = Here::new(page.to_string(), Drawing::Loading);
        write(&page, cx, here, 0).await.ok()
    };
    let (open, was) = join(open, was).await;
    let open = open?;
    Ok(match was {
        Some(was) => open.step(was, from),
        None => Err(Box::new(open)),
    })
}
