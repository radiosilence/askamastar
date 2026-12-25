//! What can be done on every page.

use askamastar::{Back, RouterExt as _, Said, post};
use axum::Router;
use axum::extract::State;
use axum::response::{IntoResponse, Redirect};

use crate::session::Session;
use crate::shelf::{App, AppError};

pub fn router() -> Router<App> {
    Router::new().handle(ban).handle(sign_out)
}

#[post("/ban")]
pub struct Ban {
    user: String,
}

async fn ban(
    State(app): State<App>,
    back: Back,
    Ban { user }: Ban,
) -> Result<(Said, Back), AppError> {
    app.ban(&user).await?;
    Ok((askamastar::said(format!("Banned {user}")), back))
}

#[post("/sign-out")]
pub struct SignOut {}

async fn sign_out(session: Session, SignOut {}: SignOut) -> impl IntoResponse {
    session.clear();
    askamastar::afresh(Redirect::to("/"))
}
