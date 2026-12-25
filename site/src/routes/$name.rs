//! `/{name}`, one of the docs, or the changelog.

use askamastar::{Page, get, instead, view};
use axum::http::StatusCode;
use axum::response::Result;
use koan_kit_web as kit;

use crate::docs::{self, Doc};
use crate::routes::__root::Missing;

#[get("/{name}")]
pub struct Chapter {
    name: String,
}

#[view("$name/page.html")]
pub struct ChapterView {
    doc: &'static Doc,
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
