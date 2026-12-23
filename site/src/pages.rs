//! The pages that are read, and the search of them.

use askamastar::{Address as _, Page, RouterExt as _, get, instead, view};
use axum::Router;
use axum::http::StatusCode;
use axum::middleware::from_fn;
use axum::response::{IntoResponse, Result};
use koan_kit_web as kit;

use crate::assets::AHEAD_OF;
use crate::docs::{self, Doc};
use crate::search::{Found, find};
use crate::visitor::known;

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
    /// The command that adds the crate that the page describes.
    add: &'static str,
}

#[view("chapter.html")]
pub struct ChapterView {
    doc: &'static Doc,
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
            add: match AHEAD_OF {
                Some(_) => "cargo add askamastar --git https://github.com/radiosilence/askamastar",
                None => "cargo add askamastar",
            },
        })
    }
}

impl Page for Chapter {
    type Cx = ();
    type View = ChapterView;

    async fn load(&self, (): &()) -> Result<ChapterView> {
        let doc = docs::named(&self.name);
        let doc = doc.ok_or_else(|| instead(StatusCode::NOT_FOUND, Missing {}))?;
        Ok(ChapterView { doc })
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

pub fn router() -> Router {
    // The first page has the list in two frames, which ask for it at the same moment and have to do so as one visitor.
    Router::new()
        .page::<Story>()
        .layer(from_fn(known))
        .page::<Chapter>()
        .page::<Search>()
}
