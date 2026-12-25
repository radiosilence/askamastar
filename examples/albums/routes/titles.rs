//! `/titles`, the title of every album.

use askamastar::{Address as _, Page, RouterExt as _, get, view};
use axum::Router;
use axum::extract::State;
use axum::response::Result;

use super::__root::SignOut;
use super::index::All;
use crate::shelf::{App, Record};

pub fn router() -> Router<App> {
    Router::new().page::<Titles>()
}

/// The title of every album, from A to Z, some of which are open.
#[get("/titles")]
pub struct Titles {
    whole: bool,
    open: Vec<u32>,
}

#[view("albums/titles/page.html")]
pub struct TitlesView {
    at: Titles,
    total: usize,
    version: u64,
    first: Vec<Vec<Record>>,
    others: Vec<Vec<Record>>,
}

impl TitlesView {
    fn is_open(&self, album: &Record) -> bool {
        self.at.open.contains(&album.id)
    }

    fn without(&self, album: &Record) -> Titles {
        let mut open = self.at.open.clone();
        open.retain(|id| *id != album.id);
        self.at.whole(false).open(open)
    }
}

impl Titles {
    /// How many are in a piece, and on the page as it opens.
    const PIECE: usize = 24;
    const FIRST: usize = 3 * Self::PIECE;
}

impl Page for Titles {
    type Cx = State<App>;
    type View = TitlesView;

    async fn load(&self, app: &State<App>) -> Result<TitlesView> {
        let shown = if self.whole {
            usize::MAX
        } else {
            Titles::FIRST
        };
        let (titles, total, version) = app.titles(shown).await;
        let mut pieces = titles.chunks(Titles::PIECE).map(<[_]>::to_vec);
        let first = pieces.by_ref().take(3).collect();
        let others = pieces.collect();
        let at = self.clone();
        Ok(TitlesView {
            at,
            total,
            version,
            first,
            others,
        })
    }
}
