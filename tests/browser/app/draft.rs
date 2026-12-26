//! A page with fields that are kept, one of them saved as it is changed, and with styles that a script gave it. Its policy
//! refuses a style that is written in markup.

use std::sync::atomic::Ordering;

use askama_datastar::Csp;
use askamastar::{Page, RouterExt as _, get, post, view};
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::http::header::CONTENT_SECURITY_POLICY;
use axum::middleware::map_response;
use axum::response::{IntoResponse, Response, Result};

use super::App;
use super::actions::Do;

#[get("/draft")]
pub struct Draft {
    /// Whether it waits for what is held, once it has read what it shows.
    is_held: bool,
}

#[view("browser/draft.html")]
pub struct DraftView {
    title: String,
    drawn: u32,
}

#[post("/draft/{title}")]
struct Save {
    title: String,
}

async fn save(State(app): State<App>, Save { title }: Save) -> StatusCode {
    app.act(&title);
    StatusCode::NO_CONTENT
}

impl Page for Draft {
    type Cx = State<App>;
    type View = DraftView;

    async fn load(&self, app: &State<App>) -> Result<DraftView> {
        let title = app.done().pop().unwrap_or_else(|| "Old".to_owned());
        if self.is_held {
            app.is_answered().await;
        }
        Ok(DraftView {
            title,
            drawn: app.drawn.fetch_add(1, Ordering::Relaxed),
        })
    }
}

async fn strictly(answer: Response) -> impl IntoResponse {
    let policy = Csp::new().datastar().to_string();
    ([(CONTENT_SECURITY_POLICY, policy)], answer)
}

/// The page and what saves it, under the policy.
pub fn draft() -> Router<App> {
    Router::new()
        .page::<Draft>()
        .handle(save)
        .layer(map_response(strictly))
}
