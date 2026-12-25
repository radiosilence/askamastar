//! `/search`, which finds words in the docs.

use askamastar::{Address as _, Page, RouterExt as _, get, view};
use axum::Router;
use axum::response::Result;
use koan_kit_web as kit;

use crate::search::{Found, find};

pub fn router() -> Router {
    Router::new().page::<Search>()
}

#[get("/search")]
pub struct Search {
    q: String,
}

#[view("search/page.html")]
pub struct SearchView {
    at: Search,
    found: Vec<Found>,
}

impl Page for Search {
    type Cx = ();
    type View = SearchView;

    async fn load(&self, (): &()) -> Result<SearchView> {
        Ok(SearchView {
            found: find(&self.q),
            at: self.clone(),
        })
    }
}
