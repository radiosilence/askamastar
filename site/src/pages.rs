//! The pages that are read, and the search of them.

use askamastar::{Address as _, Changes, Page, RouterExt as _, get, instead, view};
use axum::Router;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Result};

use crate::docs::{self, Doc};
use crate::pass::cover::{self, Slip};
use crate::pass::kitchen::Kitchen;
use crate::pass::{Kit, Visited};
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

#[view("story.html")]
pub struct StoryView {
    doc: &'static Doc,
    cover: &'static [Slip],
}

#[view("chapter.html")]
pub struct ChapterView {
    doc: &'static Doc,
    kit: Option<Kit>,
}

#[view("search.html")]
pub struct SearchView {
    at: Search,
    found: Vec<Found>,
}

/// In place of whatever is not there.
#[view("missing.html")]
struct Missing {}

impl Page for Story {
    type Cx = ();
    type View = StoryView;

    async fn load(&self, (): &()) -> Result<StoryView> {
        Ok(StoryView {
            doc: docs::named("").expect("the README is always there"),
            cover: cover::slips().await,
        })
    }
}

impl Page for Chapter {
    type Cx = Visited;
    type View = ChapterView;

    async fn load(&self, kitchen: &Visited) -> Result<ChapterView> {
        let doc = docs::named(&self.name);
        let doc = doc.ok_or_else(|| instead(StatusCode::NOT_FOUND, Missing {}))?;
        let kit = if doc.has_kitchen {
            Some(Kit::load(kitchen).await?)
        } else {
            None
        };
        Ok(ChapterView { doc, kit })
    }

    fn changes(&self, kitchen: &Visited) -> Changes {
        match docs::named(&self.name) {
            Some(doc) if doc.has_kitchen => Kit::changes(kitchen),
            _ => Changes::default(),
        }
    }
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

pub async fn missing() -> impl IntoResponse {
    instead(StatusCode::NOT_FOUND, Missing {})
}

pub fn router() -> Router<Kitchen> {
    Router::new()
        .page::<Story>()
        .page::<Chapter>()
        .page::<Search>()
}
