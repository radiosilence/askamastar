//! A page on which forms and their fields change places as something is done.

use askamastar::{Address as _, Changes, Page, get, view, watch};
use axum::extract::State;
use axum::response::Result;

use super::App;
use super::actions::Do;

#[get("/mixed")]
pub struct Mixed {
    q: String,
}

#[view("browser/mixed.html")]
pub struct MixedView {
    done: usize,
    q: String,
    lists: Vec<(&'static str, Vec<Sheet>)>,
}

/// A form that fails at something of its own, which is told by how long that takes.
struct Sheet {
    ms: u64,
    id: Option<&'static str>,
    fields: &'static [&'static str],
}

const fn sheet(nth: u64, fields: &'static [&'static str]) -> Sheet {
    Sheet {
        ms: 1200 + nth,
        id: None,
        fields,
    }
}

const fn named(nth: u64, id: &'static str, fields: &'static [&'static str]) -> Sheet {
    Sheet {
        id: Some(id),
        ..sheet(nth, fields)
    }
}

/// What is in each list once `done` things are.
fn lists(done: usize) -> Vec<(&'static str, Vec<Sheet>)> {
    match done {
        0 => vec![
            ("ready", vec![]),
            ("waiting", vec![sheet(1, &["note"])]),
            ("later", vec![sheet(2, &["draft"])]),
            ("parted", vec![sheet(4, &["first", "second"])]),
            ("joined", vec![sheet(6, &["guest"]), sheet(7, &["own"])]),
            (
                "hosted",
                vec![sheet(8, &["visitor"]), named(9, "host", &["resident"])],
            ),
        ],
        1 => vec![
            ("ready", vec![sheet(1, &["note"])]),
            ("waiting", vec![sheet(2, &["draft"])]),
            ("later", vec![]),
            ("parted", vec![sheet(4, &["first"]), sheet(5, &["second"])]),
            ("joined", vec![sheet(7, &["own", "guest"])]),
            ("hosted", vec![named(9, "host", &["resident", "visitor"])]),
        ],
        _ => vec![("ready", vec![sheet(3, &["note"])])],
    }
}

impl Page for Mixed {
    type Cx = State<App>;
    type View = MixedView;

    async fn load(&self, app: &State<App>) -> Result<MixedView> {
        let done = app.done().len();
        Ok(MixedView {
            done,
            q: self.q.clone(),
            lists: lists(done),
        })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        watch(app.changed.subscribe())
    }
}
