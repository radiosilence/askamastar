//! What can be done on every page.

use askamastar::{Address as _, Back, Said, instead, post, view};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect};

use crate::routes::index::All;
use crate::routes::titles::Titles;
use crate::session::Session;
use crate::shelf::{App, AppError};

/// What a page is loaded from.
pub type Context = App;

/// At an address that leads nowhere.
#[view("albums/__root/lost.html")]
struct Lost {}

pub async fn lost() -> impl IntoResponse {
    instead(StatusCode::NOT_FOUND, Lost {})
}

#[post("/ban")]
pub struct Ban {
    user: String,
}

pub async fn ban(
    State(app): State<App>,
    back: Back,
    Ban { user }: Ban,
) -> Result<(Said, Back), AppError> {
    app.ban(&user).await?;
    Ok((askamastar::said(format!("Banned {user}")), back))
}

#[post("/sign-out")]
pub struct SignOut {}

pub async fn sign_out(session: Session, SignOut {}: SignOut) -> impl IntoResponse {
    session.clear();
    askamastar::afresh(Redirect::to("/"))
}
