//! `/website`, the bookshop with this site around it.

use askamastar::{Page, get, view};
use axum::response::Result;
use koan_kit_web as kit;

use crate::bookshop::AT;

#[get("/website")]
pub struct Website {}

#[view("website/page.html")]
pub struct WebsiteView {}

impl Page for Website {
    type Cx = ();
    type View = WebsiteView;

    async fn load(&self, (): &()) -> Result<WebsiteView> {
        Ok(WebsiteView {})
    }
}
