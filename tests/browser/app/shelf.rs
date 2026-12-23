//! A list so long that the page has the first of it, and asks for the rest by itself.

use std::sync::atomic::Ordering;

use askamastar::{Address as _, Changes, Page, get, post, view, watch};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Result;

use super::App;
use super::actions::{Do, SignOut};
use super::pages::{Plain, Third};

/// How many there are, how many are in a piece, and how many pieces the page has as it opens.
const ALL: usize = 600;
const PIECE: usize = 20;
const FIRST: usize = 2;

/// What has been done says what is on it: `mark 7` marks a row and `clear 7` takes that off, `drop 7` takes the row away,
/// `cut` leaves no more than the page has as it opens, and `break` has the whole of it fail until `mend`, `lead` has it
/// lead elsewhere, `refuse` has it refused, `hold` has every answer wait for what is held, and `keep` has each piece kept
/// by itself.
#[get("/shelf")]
pub struct Shelf {
    whole: bool,
    q: String,
    is_live: bool,
    /// Whether the whole of it waits for what is held.
    is_held: bool,
}

#[view("browser/shelf.html")]
pub struct ShelfView {
    at: Shelf,
    total: usize,
    version: usize,
    /// Whether each piece is kept by itself.
    has_kept: bool,
    first: Vec<Vec<Row>>,
    others: Vec<Vec<Row>>,
}

#[view("browser/row.html")]
pub struct Row {
    n: usize,
    is_marked: bool,
}

#[post("/shelf/{n}/mark")]
pub struct Mark {
    n: usize,
}

impl Row {
    fn of(done: &[String], n: usize) -> Option<Self> {
        let of = |what: &str| {
            let is = |name: &String| *name == format!("{what} {n}");
            done.iter().rposition(is)
        };
        (of("drop").is_none()).then(|| Self {
            n,
            is_marked: of("mark") > of("clear"),
        })
    }
}

/// Answers with the row alone.
pub async fn mark(State(app): State<App>, Mark { n }: Mark) -> Result<Row> {
    app.act(&format!("mark {n}"));
    Ok(Row::of(&app.done(), n).ok_or(StatusCode::NOT_FOUND)?)
}

impl Page for Shelf {
    type Cx = State<App>;
    type View = ShelfView;

    async fn load(&self, app: &State<App>) -> Result<ShelfView> {
        app.drawn.fetch_add(1, Ordering::Relaxed);
        let done = app.done();
        if done.iter().any(|name| name == "hold") {
            app.is_answered().await;
        }
        if self.whole {
            if self.is_held {
                app.is_answered().await;
            }
            let last = |what: &str| done.iter().rposition(|name| name == what);
            if last("break") > last("mend") {
                return Err((StatusCode::INTERNAL_SERVER_ERROR, "no more").into());
            }
            if last("refuse").is_some() {
                return Err((StatusCode::UNAUTHORIZED, "not for you").into());
            }
            if last("lead").is_some() {
                return Err(Third::at().redirect().into());
            }
        }
        let all = (0..ALL).filter(|n| format!("row {n}.").contains(&self.q));
        let is_cut = done.iter().any(|name| name == "cut");
        let all = all.take_while(|n| !is_cut || *n < FIRST * PIECE);
        let all: Vec<_> = all.filter_map(|n| Row::of(&done, n)).collect();
        let total = all.len();
        let mut all = all.into_iter();
        let mut pieces = std::iter::from_fn(|| {
            let piece: Vec<_> = all.by_ref().take(PIECE).collect();
            (!piece.is_empty()).then_some(piece)
        });
        let first = pieces.by_ref().take(FIRST).collect();
        let others = pieces.take_while(|_| self.whole).collect();
        Ok(ShelfView {
            at: self.clone(),
            total,
            // What is done to a row has its number.
            version: done.iter().filter(|name| name.contains(' ')).count(),
            has_kept: done.iter().any(|name| name == "keep"),
            first,
            others,
        })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        if self.is_live {
            watch(app.changed.subscribe())
        } else {
            Changes::default()
        }
    }
}
