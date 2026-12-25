//! `/artists/{artist}`, the albums of one.

use askamastar::{Address as _, Changes, Page, get, view, watch};
use axum::extract::State;
use axum::response::Result;

use crate::routes::__root::SignOut;
use crate::routes::albums::id::Star;
use crate::routes::index::All;
use crate::routes::titles::Titles;
use crate::shelf::{App, Record};

/// An artist's albums, searched.
#[get("/artists/{artist}")]
pub struct Albums {
    artist: String,
    q: String,
    #[default(1)]
    page: u32,
}

#[view("albums/artists/$artist/page.html")]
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
