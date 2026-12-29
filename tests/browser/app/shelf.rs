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

/// What has been done says what is on it: `mark 7` marks a row and `clear 7` takes that off, `drop 7` takes the row away
/// and `put 7` puts it back, `title 300` is in a field that is kept, `cut` leaves no more than the page has as it opens,
/// and `break` has the whole of it fail until `mend`, `lead` has it lead elsewhere, `refuse` has it refused, `hold` has
/// every answer wait for what is held, and `keep` has each piece kept by itself. `pad` has a border and a padding around
/// each, `front 1` puts a row before all others, and `lift` has the open rows above the list and not in it. `named` has
/// the `id` of its first row in that of each piece, and `lone` has each row of the rest be a piece, as `split` has one that
/// is open, between those before it and after it. `known` has each piece that the page has as it opens be known by an `id`.
/// `unnamed` has the link not say which list it is, and `blank` has it say nothing.
#[get("/shelf")]
pub struct Shelf {
    whole: bool,
    q: String,
    is_live: bool,
    /// Whether the whole of it waits for what is held.
    is_held: bool,
    /// The rows that are open.
    open: Vec<usize>,
}

#[view("browser/shelf.html")]
pub struct ShelfView {
    at: Shelf,
    total: usize,
    version: usize,
    /// What has been done.
    done: Vec<String>,
    /// What the link says that the list is.
    list: Option<String>,
    /// The rows that are above the list.
    lifted: Vec<Row>,
    first: Vec<Vec<Row>>,
    others: Vec<Vec<Row>>,
}

impl ShelfView {
    fn does(&self, what: &str) -> bool {
        does(&self.done, what)
    }

    fn is_alone(&self, piece: &[Row]) -> bool {
        is_alone(&self.done, &piece[0])
    }
}

fn does(done: &[String], what: &str) -> bool {
    done.iter().any(|name| name == what)
}

/// Whether the row is a piece by itself.
fn is_alone(done: &[String], row: &Row) -> bool {
    does(done, "lone") || does(done, "split") && row.is_open()
}

#[view("browser/row.html")]
pub struct Row {
    n: usize,
    is_marked: bool,
    is_titled: bool,
    /// The page that it is on, if it is not drawn alone.
    on: Option<Shelf>,
}

impl Row {
    fn is_open(&self) -> bool {
        self.on.as_ref().is_some_and(|on| on.open.contains(&self.n))
    }

    /// The page without it open.
    fn closed(&self, on: &Shelf) -> Shelf {
        let others = on.open.iter().copied().filter(|n| *n != self.n);
        on.open(others.collect::<Vec<_>>()).whole(false)
    }
}

#[post("/shelf/{n}/mark")]
pub struct Mark {
    n: usize,
}

impl Row {
    fn of(done: &[String], n: usize, on: Option<&Shelf>) -> Option<Self> {
        let of = |what: &str| {
            let is = |name: &String| *name == format!("{what} {n}");
            done.iter().rposition(is)
        };
        (of("drop") <= of("put")).then(|| Self {
            n,
            is_marked: of("mark") > of("clear"),
            is_titled: of("title").is_some(),
            on: on.cloned(),
        })
    }
}

/// Answers with the row alone.
pub async fn mark(State(app): State<App>, Mark { n }: Mark) -> Result<Row> {
    app.act(&format!("mark {n}"));
    Ok(Row::of(&app.done(), n, None).ok_or(StatusCode::NOT_FOUND)?)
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
        let front = done.iter().filter(|name| name.starts_with("front"));
        let all = (ALL..ALL + front.count()).rev().chain(0..ALL);
        let all = all.filter(|n| format!("row {n}.").contains(&self.q));
        let is_cut = done.iter().any(|name| name == "cut");
        let all = all.take_while(|n| !is_cut || *n < FIRST * PIECE);
        let all: Vec<_> = all.filter_map(|n| Row::of(&done, n, Some(self))).collect();
        let total = all.len();
        let lifts = done.iter().any(|name| name == "lift");
        let lifted = self.open.iter().filter(|_| lifts);
        let lifted = lifted.filter_map(|n| Row::of(&done, *n, Some(self)));
        let mut all = all.into_iter();
        let mut pieces = std::iter::from_fn(|| {
            let mut piece: Vec<_> = all.by_ref().take(PIECE).collect();
            piece.retain(|row| !lifts || !row.is_open());
            (!piece.is_empty()).then_some(piece)
        });
        let first = pieces.by_ref().take(FIRST).collect();
        let others = pieces.take_while(|_| self.whole).flat_map(|piece| {
            let mut parts: Vec<Vec<Row>> = vec![];
            for row in piece {
                match parts.last_mut() {
                    Some(part) if ![&part[0], &row].iter().any(|row| is_alone(&done, row)) => {
                        part.push(row);
                    }
                    _ => parts.push(vec![row]),
                }
            }
            parts
        });
        let others = others.collect();
        Ok(ShelfView {
            at: self.clone(),
            total,
            // What is done to a row has its number.
            version: done.iter().filter(|name| name.contains(' ')).count(),
            list: match done
                .iter()
                .find(|name| ["unnamed", "blank"].contains(&name.as_str()))
            {
                Some(name) => (name == "blank").then(String::new),
                None => Some(self.open(vec![]).to_string()),
            },
            lifted: lifted.collect(),
            first,
            others,
            done,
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
