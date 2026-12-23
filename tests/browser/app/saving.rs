//! A form to save something with, and a button in it that chooses where.

use askamastar::{Page, get, view};
use axum::response::Result;

use super::actions::Do;

#[get("/saving")]
pub struct Saving {}

#[view("browser/saving.html")]
pub struct SavingView {
    folder: Folder,
}

#[view("browser/folder.html")]
pub struct Folder {
    to: String,
}

#[get("/folder")]
pub struct Choose {
    to: String,
}

impl Page for Saving {
    type Cx = ();
    type View = SavingView;

    async fn load(&self, (): &()) -> Result<SavingView> {
        let to = "/plain".to_owned();
        Ok(SavingView {
            folder: Folder { to },
        })
    }
}

pub async fn choose(Choose { to }: Choose) -> Folder {
    Folder { to }
}
