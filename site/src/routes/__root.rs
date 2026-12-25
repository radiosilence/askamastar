//! What leads to every page, and what there is where no page is.

use std::fmt::Display;

use askamastar::{instead, view};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use koan_kit_web as kit;

use crate::assets::{LOGO, VERSION};
use crate::docs;
use crate::lists::WHOLE;

/// No page is loaded from anything but its address.
pub type Context = ();

/// It is the same around the site's own pages and around the list, which is an application by itself, so it goes by
/// addresses alone.
#[view("__root/nav.html")]
pub struct Nav {
    here: String,
}

impl Nav {
    /// As it is on the page at `here`, or on one that it does not lead to.
    pub fn at(here: impl Display) -> Self {
        Self {
            here: here.to_string(),
        }
    }

    fn is_here(&self, address: &str) -> bool {
        self.here == address
    }
}

/// In place of whatever is not there.
#[view("__root/missing.html")]
pub struct Missing {}

pub async fn not_found() -> impl IntoResponse {
    instead(StatusCode::NOT_FOUND, Missing {})
}
