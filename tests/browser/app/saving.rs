//! A form with something inside it that asks by itself: for another folder to save what is typed beside it in, or for the
//! next thing to save.

use askamastar::{Address as _, Page, get, view};
use axum::http::StatusCode;
use axum::response::Result;

use super::actions::Do;

#[get("/saving")]
pub struct Saving {}

#[view("browser/saving.html")]
pub struct SavingView {
    form: Form,
}

#[view("browser/save.html")]
pub struct Form {
    folder: Folder,
}

/// A part of the form that says in a hidden field where it leads.
#[view("browser/folder.html")]
pub struct Folder {
    to: String,
}

#[get("/folder")]
pub struct Choose {
    to: String,
}

#[get("/next")]
pub struct Next {
    to: String,
}

impl Page for Saving {
    type Cx = ();
    type View = SavingView;

    async fn load(&self, (): &()) -> Result<SavingView> {
        let form = Form::of("/plain".to_owned());
        Ok(SavingView { form })
    }
}

impl Form {
    fn of(to: String) -> Self {
        Self {
            folder: Folder { to },
        }
    }
}

pub async fn choose(Choose { to }: Choose) -> Result<Folder> {
    if to == "nowhere" {
        return Err((StatusCode::NOT_FOUND, "There is no such folder.").into());
    }
    Ok(Folder { to })
}

pub async fn next(Next { to }: Next) -> Form {
    Form::of(to)
}
