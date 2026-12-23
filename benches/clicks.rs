//! How long it is from a click to ten thousand rows laid out again with what it did, in Chrome.
//!
//! `cargo bench --bench clicks`, which opens one. Rows are changed and added as in `rows.rs`, on a page that is one view
//! and on one with each row a part. It says the middle of the times until the first of it is on the page, and until all of
//! it is laid out, over the loopback.

#[path = "../tests/browser/chrome.rs"]
#[expect(dead_code, reason = "a click needs little of it")]
mod chrome;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use askamastar::{
    Address as _, Back, Changes, Live, Page, Part, RouterExt, Topics, get, post, view,
};
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use chrome::Chrome;
use tokio::net::TcpListener;
use tokio::time::sleep;

const ROWS: u32 = 10_000;
const CLICKS: usize = 15;

#[derive(Clone)]
struct Item {
    id: u32,
    label: String,
    count: u32,
}

impl Item {
    fn new(id: u32) -> Self {
        let label = format!("Row number {id}");
        Self {
            id,
            label,
            count: 0,
        }
    }
}

#[derive(Clone)]
struct App {
    /// By their number. The page has the last first.
    rows: Arc<Mutex<BTreeMap<u32, Item>>>,
    topics: Topics<Topic>,
}

#[derive(Hash)]
enum Topic {
    List,
    Row(u32),
}

impl App {
    fn all(&self) -> impl Iterator<Item = OneRow> {
        let rows = self.rows.lock().expect("nobody panicked").clone();
        rows.into_values().rev().map(|row| OneRow { row })
    }
}

#[get("/rows/{id}")]
struct Row {
    id: u32,
}

/// Only written, not answered.
#[expect(dead_code)]
#[post("/rows/{id}/remove")]
struct Remove {
    id: u32,
}

#[view("bench/row.html")]
struct OneRow {
    row: Item,
}

impl Part for OneRow {
    type Key = u32;
    type Cx = App;

    fn key(&self) -> u32 {
        self.row.id
    }

    async fn load(id: u32, app: &App) -> axum::response::Result<Self> {
        let rows = app.rows.lock().expect("nobody panicked");
        let row = rows.get(&id).cloned().ok_or(StatusCode::NOT_FOUND)?;
        Ok(Self { row })
    }

    fn changes(id: u32, app: &App) -> Changes {
        app.topics.follow([Topic::Row(id)])
    }
}

#[get("/")]
struct Whole;

#[view("bench/clicks.html")]
struct WholeView {
    rows: Vec<OneRow>,
}

impl Page for Whole {
    type Cx = State<App>;
    type View = WholeView;

    async fn load(&self, app: &State<App>) -> axum::response::Result<WholeView> {
        Ok(WholeView {
            rows: app.all().collect(),
        })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        let rows = (1..=ROWS).map(Topic::Row);
        app.topics.follow(rows.chain([Topic::List]))
    }
}

#[get("/parts")]
struct Parts;

#[view("bench/clicks.html")]
struct PartsView {
    rows: Vec<Live<OneRow>>,
}

impl Page for Parts {
    type Cx = State<App>;
    type View = PartsView;

    async fn load(&self, app: &State<App>) -> axum::response::Result<PartsView> {
        let rows = app.all().map(|row| row.into_live(app));
        Ok(PartsView {
            rows: rows.collect(),
        })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        app.topics.follow([Topic::List])
    }
}

/// Changes so many rows, in the middle of the list.
#[post("/change/{many}")]
struct Change {
    many: usize,
}

async fn change(State(app): State<App>, back: Back, Change { many }: Change) -> Back {
    let mut rows = app.rows.lock().expect("nobody panicked");
    let before = (rows.len() - many) / 2;
    let changed = rows.iter_mut().skip(before).take(many);
    let changed = changed.map(|(id, row)| {
        row.count += 1;
        Topic::Row(*id)
    });
    app.topics.changed(changed);
    back
}

#[post("/add")]
struct Add;

async fn add(State(app): State<App>, back: Back, _: Add) -> Back {
    let mut rows = app.rows.lock().expect("nobody panicked");
    let id = u32::try_from(rows.len()).expect("few") + 1;
    rows.insert(id, Item::new(id));
    app.topics.changed([Topic::List]);
    back
}

/// Notes when the first change to the rows was made and the last was laid out, since the click before them.
const WATCH: &str = "
    addEventListener('click', event => { clicked = event.timeStamp; made = laid = null }, true);
    new MutationObserver(() => {
        made ??= performance.now() - clicked;
        document.body.offsetHeight;
        laid = performance.now() - clicked;
    }).observe(document.querySelector('#rows'), {childList: true, subtree: true, characterData: true});
    var clicked, made, laid;
";

#[tokio::main]
async fn main() {
    let app = App {
        rows: Arc::new(Mutex::new(
            (1..=ROWS).map(|id| (id, Item::new(id))).collect(),
        )),
        topics: Topics::default(),
    };
    let router = Router::new()
        .page::<Whole>()
        .page::<Parts>()
        .handle(change)
        .handle(add)
        .datastar()
        .with_state(app);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let at = listener.local_addr().expect("it has one");
    tokio::spawn(async { axum::serve(listener, router).await });

    println!("{:<28}{:>14}{:>14}", "", "on the page", "laid out");
    for (page, path) in [("one view", "/"), ("each a part", "/parts")] {
        let mut chrome = Chrome::open(&format!("http://{at}{path}")).await;
        chrome.read(WATCH).await;
        // Its stream is open by then.
        sleep(Duration::from_secs(2)).await;
        for (what, button) in [
            ("one row", "#one"),
            ("a new row", "#add"),
            ("a thousand rows", "#thousand"),
        ] {
            let mut times = [const { Vec::new() }; 2];
            for _ in 0..CLICKS {
                chrome.press(button).await;
                chrome.until("laid != null").await;
                sleep(Duration::from_millis(400)).await;
                for (times, name) in times.iter_mut().zip(["made", "laid"]) {
                    times.push(chrome.read(name).await.as_f64().expect("a time"));
                }
            }
            let [made, laid] = times.map(|mut times| {
                times.sort_by(f64::total_cmp);
                times[CLICKS / 2]
            });
            let what = format!("{what}, {page}");
            println!("{what:<28}{made:>11.0} ms{laid:>11.0} ms");
        }
        chrome.close().await;
    }
}
