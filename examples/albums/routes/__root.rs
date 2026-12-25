//! What can be done on every page.

use askamastar::{Back, Said, post};
use axum::extract::State;
use axum::response::{IntoResponse, Redirect};

use crate::session::Session;
use crate::shelf::{App, AppError};

/// What a page is loaded from.
pub type Context = App;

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
