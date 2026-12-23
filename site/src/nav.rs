//! What leads to every page. It is the same around the site's own pages and around the list, which is an application by
//! itself, so it goes by addresses alone.

use std::fmt::Display;

use askamastar::view;
use koan_kit_web as kit;

use crate::assets::{LOGO, VERSION};
use crate::docs::{API, chapters};
use crate::lists::WHOLE;

#[view("nav.html")]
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
