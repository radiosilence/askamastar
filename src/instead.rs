//! A page drawn in place of the one that was asked for.

use askama_datastar::Html;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::View;
use crate::body::PAGE;
use crate::clock::Instant;
use crate::drawn::{Drawn, draw};
use crate::here::{Drawing, Here, here, within};
use crate::page::undrawn;
use crate::under::first;

/// What [`Page::load`](crate::Page::load) fails with for `view` to be drawn in place of the page, with `status`: that
/// there is no such album, in the layout that every page has.
///
/// ```ignore
/// #[view("missing.html")]
/// struct Missing {
///     layout: Layout,
/// }
///
/// async fn load(&self, app: &State<App>) -> axum::response::Result<AlbumView> {
///     let layout = Layout::of(app).await;
///     let Some(album) = app.album(self.id).await else {
///         return Err(instead(StatusCode::NOT_FOUND, Missing { layout }).into());
///     };
///     Ok(AlbumView { layout, at: self.clone(), album })
/// }
/// ```
///
/// The view can be of any type, so an application has one for everything that may be missing. It is drawn as the page
/// would be, at the address that was asked for: a link has its `aria-current`, a form posts in place, and a link that
/// leads there shows it in place. An application's own error type can answer with it too.
///
/// It is never live. A page that is open when `load` comes to fail with this is loaded again by the browser, which shows
/// it, unless `status` is a server's error: then the page is left as it is, and asks again until it has an answer.
///
/// A list that grows by itself does not become it. The link to [`more`](crate::Address::more) waits to be pressed, as it
/// does after any other error.
///
/// It is a page in the handler of [`RouterExt::nowhere`](crate::RouterExt::nowhere) as well. In any other, it is `view` as an ordinary answer with `status`.
pub fn instead(status: StatusCode, view: impl View) -> impl IntoResponse {
    Instead { status, view }
}

struct Instead<V> {
    status: StatusCode,
    view: V,
}

impl<V: View> IntoResponse for Instead<V> {
    /// Draws it, while the page it is in place of is known: an error is made an answer before `load` returns it.
    fn into_response(self) -> Response {
        let Self { status, view } = self;
        let Some(here) = here().filter(|here| here.drawing == Drawing::Loading) else {
            return view.draw().map_or_else(undrawn, |html| {
                (status, Html::trusted(html)).into_response()
            });
        };
        let here = Here {
            drawing: Drawing::Whole,
            ..here
        };
        let drawn = within(here, || draw(&view, &[], Instant::now(), 0));
        drawn.map_or_else(undrawn, |written| {
            let page = Drawn::once(written).whole(None);
            (status, [(PAGE, first())], page).into_response()
        })
    }
}
