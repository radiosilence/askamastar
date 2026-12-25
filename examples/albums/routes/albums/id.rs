//! `/albums/{id}`, one of them, and what is done to it from here or from any list.

use askamastar::{
    Address as _, Back, Changes, Page, RouterExt as _, get, instead, post, view, watch,
};
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{Redirect, Result};

use super::super::__root::SignOut;
use super::super::artists::artist::Albums;
use super::super::index::All;
use super::super::titles::Titles;
use crate::shelf::{App, AppError, Record};

pub fn router() -> Router<App> {
    Router::new()
        .page::<Album>()
        .handle(star)
        .handle(rename)
        .handle(remove)
}

#[get("/albums/{id}")]
pub struct Album {
    id: u32,
}

#[view("albums/albums/id/page.html")]
pub struct AlbumView {
    album: Record,
}

/// In place of an album that is not there.
#[view("albums/albums/id/missing.html")]
struct Missing {
    id: u32,
}

impl Page for Album {
    type Cx = State<App>;
    type View = AlbumView;

    async fn load(&self, app: &State<App>) -> Result<AlbumView> {
        let Some(album) = app.album(self.id).await else {
            return Err(instead(StatusCode::NOT_FOUND, Missing { id: self.id }).into());
        };
        Ok(AlbumView { album })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        watch(app.changed.subscribe())
    }
}

#[post("/albums/{id}/star")]
pub struct Star {
    id: u32,
}

async fn star(State(app): State<App>, back: Back, Star { id }: Star) -> Back {
    app.star(id).await;
    back
}

#[post("/albums/{id}/rename")]
struct Rename {
    id: u32,
    title: String,
}

async fn rename(
    State(app): State<App>,
    Rename { id, title }: Rename,
) -> Result<Redirect, AppError> {
    app.rename(id, &title).await?;
    Ok(Album::at(id).redirect())
}

#[post("/albums/{id}/remove")]
struct Remove {
    id: u32,
}

/// Leaves somebody where they are, unless that is the page of what they removed.
async fn remove(State(app): State<App>, back: Back, Remove { id }: Remove) -> Redirect {
    app.remove(id).await;
    match back.at::<Album>() {
        Some(shown) if shown.id == id => All::at().redirect(),
        _ => back.or(&All::at()),
    }
}
