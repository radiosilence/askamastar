//! `/artists/{artist}`, the albums of one.

use askamastar::{Address as _, Changes, Page, RouterExt as _, get, view, watch};
use axum::Router;
use axum::extract::State;
use axum::response::Result;

use super::super::__root::SignOut;
use super::super::albums::id::Star;
use super::super::index::All;
use super::super::titles::Titles;
use crate::shelf::{App, Record};

pub fn router() -> Router<App> {
    Router::new().page::<Albums>()
}

/// An artist's albums, searched.
#[get("/artists/{artist}")]
pub struct Albums {
    artist: String,
    q: String,
    #[default(1)]
    page: u32,
}

#[view("albums/artists/artist/page.html")]
pub struct AlbumsView {
    at: Albums,
    albums: Vec<Record>,
}

impl Page for Albums {
    type Cx = State<App>;
    type View = AlbumsView;

    async fn load(&self, app: &State<App>) -> Result<AlbumsView> {
        let albums = app.albums(&self.artist, &self.q, self.page).await;
        let at = self.clone();
        Ok(AlbumsView { at, albums })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        watch(app.changed.subscribe())
    }
}
