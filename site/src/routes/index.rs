//! `/`, the README.

use askamastar::{Address as _, Page, RouterExt as _, get, view};
use axum::Router;
use axum::middleware::from_fn;
use axum::response::Result;
use koan_kit_web as kit;

use crate::assets::AHEAD_OF;
use crate::docs::{self, Doc};
use crate::visitor::known;

pub fn router() -> Router {
    // It has the list in two frames, which ask for it at the same moment and have to do so as one visitor.
    Router::new().page::<Story>().layer(from_fn(known))
}

#[get("/")]
pub struct Story {}

#[view("index/page.html")]
pub struct StoryView {
    doc: &'static Doc,
    /// The command that adds the crate that the page describes.
    add: &'static str,
}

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
