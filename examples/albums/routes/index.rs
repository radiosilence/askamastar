//! `/`, every album.

use askamastar::{Address as _, Changes, Live, Page, Part, get, view};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Result;

use crate::routes::__root::{Ban, SignOut};
use crate::routes::albums::id::{Album, Star};
use crate::routes::artists::artist::Albums;
use crate::routes::titles::Titles;
use crate::shelf::{App, Record, Sort, Topic};

/// Every album.
#[get("/")]
pub struct All {
    sort: Sort,
    #[default(50)]
    shown: usize,
}

#[view("albums/index/page.html")]
pub struct AllView {
    at: All,
    cards: Vec<Live<Card>>,
    more: bool,
}

impl Page for All {
    type Cx = State<App>;
    type View = AllView;

    async fn load(&self, app: &State<App>) -> Result<AllView> {
        let (albums, more) = app.all(self.sort, self.shown).await;
        let cards = albums.into_iter();
        let cards = cards.map(|album| Card { album }.into_live(app)).collect();
        let at = self.clone();
        Ok(AllView { at, cards, more })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        app.topics.follow([Topic::Albums])
    }
}

#[view("albums/index/card.html")]
pub struct Card {
    album: Record,
}

impl Part for Card {
    type Key = u32;
    type Cx = App;

    fn key(&self) -> u32 {
        self.album.id
    }

    async fn load(id: u32, app: &App) -> Result<Self> {
        let album = app.album(id).await.ok_or(StatusCode::NOT_FOUND)?;
        Ok(Self { album })
    }

    fn changes(id: u32, app: &App) -> Changes {
        app.topics.follow([Topic::Album(id)])
    }
}
