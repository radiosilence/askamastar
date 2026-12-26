//! A page on which forms and their fields change places as something is done.

use std::time::Duration;

use askamastar::{Address as _, Changes, Page, get, view, watch};
use axum::extract::State;
use axum::response::Result;
use tokio::time::sleep;

use super::App;
use super::actions::{Do, Tell};
use super::pages::Plain;
use Field::{Box, Number, Pick, Radio, Select, Text};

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

/// Fields, and the form that they are in.
struct Sheet {
    form: Form,
    id: Option<&'static str>,
    fields: &'static [Field],
}

enum Form {
    /// One that fails when the test has it answered, and posts a number that tells it from the others.
    Action(u64),
    /// One that searches this page as it is typed in.
    Live,
    /// One that leads to another page.
    Search,
    None,
}

/// A field by its `id`. Only what is written in it is posted.
enum Field {
    Text(&'static str),
    Number(&'static str),
    Box(&'static str),
    /// With whether it is the one that is chosen at first.
    Radio(&'static str, bool),
    Select(&'static str),
    /// An element of the page's own.
    Pick(&'static str),
}

/// One of each kind that is emptied in a way of its own.
const KINDS: &[Field] = &[Number("number"), Box("box"), Select("select"), Pick("pick")];

const fn sheet(nth: u64, fields: &'static [Field]) -> Sheet {
    Sheet {
        form: Form::Action(nth),
        id: None,
        fields,
    }
}

const fn named(nth: u64, id: &'static str, fields: &'static [Field]) -> Sheet {
    Sheet {
        id: Some(id),
        ..sheet(nth, fields)
    }
}

const fn outside(form: Form, fields: &'static [Field]) -> Sheet {
    Sheet {
        form,
        ..sheet(0, fields)
    }
}

/// What is in each list once `done` things are.
fn lists(done: usize) -> Vec<(&'static str, Vec<Sheet>)> {
    match done {
        0 => vec![
            ("ready", vec![]),
            ("waiting", vec![sheet(1, &[Text("note")])]),
            ("later", vec![sheet(2, &[Text("draft"), Select("choice")])]),
            ("parted", vec![sheet(4, &[Text("first"), Text("second")])]),
            (
                "joined",
                vec![sheet(6, &[Text("guest")]), sheet(7, &[Text("own")])],
            ),
            (
                "hosted",
                vec![
                    sheet(8, &[Text("visitor")]),
                    named(9, "host", &[Text("resident")]),
                ],
            ),
            ("kinds", vec![sheet(10, KINDS), sheet(11, &[Text("kept")])]),
            ("turned", vec![sheet(12, &[Pick("other"), Text("beside")])]),
            ("loose", vec![sheet(14, &[Text("stray")])]),
            (
                "chosen",
                vec![
                    sheet(17, &[Radio("two", true)]),
                    sheet(16, &[Radio("one", false)]),
                ],
            ),
            ("found", vec![]),
            ("lost", vec![sheet(18, &[Text("late")])]),
            (
                "merged",
                vec![sheet(19, &[Text("typed")]), sheet(19, &[Text("sent")])],
            ),
            ("sought", vec![outside(Form::Live, &[Text("seek")])]),
        ],
        1 => vec![
            ("ready", vec![sheet(1, &[Text("note")])]),
            (
                "waiting",
                vec![sheet(2, &[Text("draft"), Select("choice")])],
            ),
            ("later", vec![]),
            (
                "parted",
                vec![sheet(4, &[Text("first")]), sheet(5, &[Text("second")])],
            ),
            ("joined", vec![sheet(7, &[Text("own"), Text("guest")])]),
            (
                "hosted",
                vec![named(9, "host", &[Text("resident"), Text("visitor")])],
            ),
            (
                "kinds",
                vec![sheet(
                    11,
                    &[
                        Text("kept"),
                        Number("number"),
                        Box("box"),
                        Select("select"),
                        Pick("pick"),
                    ],
                )],
            ),
            ("turned", vec![sheet(12, &[Pick("other"), Text("beside")])]),
            ("loose", vec![outside(Form::None, &[Text("stray")])]),
            (
                "chosen",
                vec![sheet(17, &[Radio("one", false), Radio("two", true)])],
            ),
            ("found", vec![sheet(18, &[Text("late")])]),
            ("lost", vec![outside(Form::Search, &[])]),
            ("merged", vec![sheet(19, &[Text("sent"), Text("typed")])]),
            ("sought", vec![outside(Form::Search, &[])]),
        ],
        _ => vec![
            ("ready", vec![sheet(3, &[Text("note")])]),
            ("turned", vec![sheet(13, &[Pick("other"), Text("beside")])]),
            ("loose", vec![sheet(15, &[Text("stray")])]),
        ],
    }
}

/// Fields for what somebody else changes too, each of which says something else each time that anything is done.
#[get("/shared")]
pub struct Shared {
    q: String,
}

#[view("browser/shared.html")]
pub struct SharedView {
    done: usize,
    /// Of fields without an `id`, each of which has the place of another then.
    names: [&'static str; 2],
    /// One that is searched for.
    q: String,
}

/// Forms that are typed in while they are on their way.
#[get("/ahead")]
pub struct Ahead {
    is_live: bool,
    /// How long it takes to load once something is done, so that a live page is told of that after the action is answered.
    ms: u64,
}

#[view("browser/ahead.html")]
pub struct AheadView {
    done: Vec<String>,
}

impl Page for Ahead {
    type Cx = State<App>;
    type View = AheadView;

    async fn load(&self, app: &State<App>) -> Result<AheadView> {
        let done = app.done();
        if !done.is_empty() {
            sleep(Duration::from_millis(self.ms)).await;
        }
        Ok(AheadView { done })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        if self.is_live {
            watch(app.changed.subscribe())
        } else {
            Changes::default()
        }
    }
}

impl Page for Shared {
    type Cx = State<App>;
    type View = SharedView;

    async fn load(&self, app: &State<App>) -> Result<SharedView> {
        let done = app.done().len();
        Ok(SharedView {
            done,
            names: if done == 0 { ["a", "b"] } else { ["b", "c"] },
            q: self.q.clone(),
        })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        watch(app.changed.subscribe())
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
