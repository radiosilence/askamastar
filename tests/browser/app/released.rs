//! Pages with a script and a stylesheet whose addresses say which release they are of.

use std::sync::atomic::Ordering;

use askamastar::{Address as _, Changes, Live, Page, Part as _, RouterExt as _, get, view, watch};
use axum::Router;
use axum::extract::{RawQuery, State};
use axum::response::{IntoResponse, Result};
use axum::routing;

use super::App;
use super::actions::Do;
use super::pages::Count;

#[get("/released/{name}")]
pub struct Released {
    name: String,
    q: String,
}

#[view("browser/released.html")]
pub struct ReleasedView {
    at: Released,
    release: u32,
    done: Vec<String>,
    /// On the draft, which follows nothing else.
    count: Option<Live<Count>>,
}

impl Page for Released {
    type Cx = State<App>;
    type View = ReleasedView;

    /// The draft is at another address from the second release on.
    async fn load(&self, app: &State<App>) -> Result<ReleasedView> {
        let release = app.release.load(Ordering::Relaxed);
        let is_draft = self.name == "draft";
        if is_draft && release > 0 {
            return Err(Self::at("two").redirect().into());
        }
        Ok(ReleasedView {
            at: self.clone(),
            release,
            count: if is_draft {
                Count::live((), app).await.ok()
            } else {
                None
            },
            done: app.done(),
        })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        if self.name == "draft" {
            Changes::default()
        } else {
            watch(app.changed.subscribe())
        }
    }
}

/// Notes which release it is of.
async fn script(RawQuery(query): RawQuery) -> impl IntoResponse {
    let script = format!("(window.ran ??= []).push('{}')", query.unwrap_or_default());
    ([("content-type", "text/javascript")], script)
}

async fn style(RawQuery(query): RawQuery) -> impl IntoResponse {
    let style = format!("#heading {{ --release: {} }}", query.unwrap_or_default());
    ([("content-type", "text/css")], style)
}

pub fn released() -> Router<App> {
    Router::new()
        .page::<Released>()
        .route("/release.js", routing::get(script))
        .route("/unversioned.js", routing::get(script))
        .route("/more.js", routing::get(script))
        .route("/release.css", routing::get(style))
}
