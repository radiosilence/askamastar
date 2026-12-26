//! A list whose items have an `id` with more in it than letters and digits.

use askamastar::{Changes, Page, get, view, watch};
use axum::extract::State;
use axum::response::Result;

use super::App;

/// Each thing that was done, the last first, and once. One that begins with a `-` takes another out.
#[get("/named")]
pub struct Named {}

#[view("browser/named.html")]
pub struct NamedView {
    rows: Vec<String>,
}

impl Page for Named {
    type Cx = State<App>;
    type View = NamedView;

    async fn load(&self, app: &State<App>) -> Result<NamedView> {
        let mut rows: Vec<String> = Vec::new();
        for name in app.done() {
            let row = name.trim_start_matches('-');
            rows.retain(|other| other != row);
            if row == name {
                rows.insert(0, name);
            }
        }
        Ok(NamedView { rows })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        watch(app.changed.subscribe())
    }
}
