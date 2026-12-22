//! The pages that are read, and the search of them.

use askamastar::{Address as _, Changes, Page, RouterExt as _, get, instead, view};
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Result};

pub use crate::assets::url;
use crate::docs::{self, Doc};
use crate::pass::kitchen::Kitchen;
use crate::pass::{Begin, Kit, Order, Pass};
use crate::search::{Found, find};

/// The README.
#[get("/")]
pub struct Story {}

/// One of the docs, or the changelog.
#[get("/{name}")]
pub struct Chapter {
    name: String,
}

#[get("/search")]
pub struct Search {
    q: String,
}

/// What every page has around it.
pub struct Layout;

impl Layout {
    fn chapters() -> impl Iterator<Item = &'static Doc> {
        docs::all().iter().filter(|doc| !doc.name.is_empty())
    }
}

#[view("chapter.html")]
pub struct ChapterView {
    layout: Layout,
    doc: &'static Doc,
    kit: Option<Kit>,
}

#[view("search.html")]
pub struct SearchView {
    layout: Layout,
    at: Search,
    found: Vec<Found>,
}

/// In place of whatever is not there.
#[view("missing.html")]
struct Missing {
    layout: Layout,
}

impl Page for Story {
    type Cx = State<Kitchen>;
    type View = ChapterView;

    async fn load(&self, _: &State<Kitchen>) -> Result<ChapterView> {
        Ok(ChapterView {
            layout: Layout,
            doc: docs::named("").expect("the README is always there"),
            kit: None,
        })
    }
}

impl Page for Chapter {
    type Cx = State<Kitchen>;
    type View = ChapterView;

    async fn load(&self, kitchen: &State<Kitchen>) -> Result<ChapterView> {
        let doc = docs::named(&self.name).filter(|doc| !doc.name.is_empty());
        let doc = doc.ok_or_else(|| instead(StatusCode::NOT_FOUND, Missing { layout: Layout }))?;
        let kit = if doc.has_kitchen {
            Some(Kit::load(kitchen).await?)
        } else {
            None
        };
        Ok(ChapterView {
            layout: Layout,
            doc,
            kit,
        })
    }

    fn changes(&self, kitchen: &State<Kitchen>) -> Option<Changes> {
        let doc = docs::named(&self.name)?;
        doc.has_kitchen.then(|| Kit::changes(kitchen))
    }
}

impl Page for Search {
    type Cx = State<Kitchen>;
    type View = SearchView;

    async fn load(&self, _: &State<Kitchen>) -> Result<SearchView> {
        Ok(SearchView {
            layout: Layout,
            found: find(&self.q),
            at: self.clone(),
        })
    }
}

pub async fn missing() -> impl IntoResponse {
    instead(StatusCode::NOT_FOUND, Missing { layout: Layout })
}

pub fn router() -> Router<Kitchen> {
    Router::new()
        .page::<Story>()
        .page::<Chapter>()
        .page::<Search>()
}
