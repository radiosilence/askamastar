//! What is loaded, drawn and sent of a page for each way that a part can be on it.

#[expect(dead_code, reason = "nothing is posted here")]
mod client;
#[path = "client/sent.rs"]
mod sent;

use std::collections::BTreeMap;
use std::mem;
use std::sync::{Arc, Mutex};

use askamastar::{Changes, Live, Page, Part, RouterExt as _, Topics, get, view, watch};
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Result;
use client::{Following, ask, text, version};
use futures_util::future::try_join_all;
use serde::{Deserialize, Serialize};
use tokio::sync::watch::Sender;

/// Rows by their numbers, and what is done to show them.
#[derive(Clone, Default)]
struct App {
    rows: Arc<Mutex<BTreeMap<u32, u32>>>,
    topics: Topics<Topic>,
    any: Sender<()>,
    did: Arc<Mutex<Vec<String>>>,
}

#[derive(PartialEq, Eq, Hash)]
enum Topic {
    Rows,
    Row(u32),
}

impl App {
    fn of(rows: u32) -> Self {
        let app = Self::default();
        *app.rows.lock().unwrap() = (1..=rows).map(|id| (id, 0)).collect();
        app
    }

    fn does(&self, what: impl Into<String>) {
        self.did.lock().unwrap().push(what.into());
    }

    fn router(&self) -> Router {
        let answer = async |State(app): State<App>| {
            let row = Row::live((1, How::Plain), &app).await?;
            Ok::<_, axum::response::ErrorResponse>(RowsView {
                at: Rows::at(),
                rows: vec![row],
                again: None,
            })
        };
        Router::new()
            .page::<Rows>()
            .route("/answer", axum::routing::get(answer))
            .with_state(self.clone())
    }
}

/// How a row is on the page.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum How {
    /// From what the page has read.
    #[default]
    Read,
    /// Read by itself, as are all below.
    Plain,
    /// With no `id`.
    Bare,
    /// The first of them once more after the others.
    Twice,
    /// Through a filter that passes on what is in its block.
    Passed,
    /// Through one that makes a string of it.
    Filtered,
    /// In something that is kept.
    Kept,
    /// Following something that only says so when it changes.
    Watched,
}

#[view("parts/one.html")]
struct Row {
    id: u32,
    how: How,
    value: u32,
    app: App,
}

impl Row {
    fn drawn(&self) -> &'static str {
        self.app.does(format!("draw {}", self.id));
        ""
    }
}

impl Part for Row {
    type Key = (u32, How);
    type Cx = App;

    fn key(&self) -> (u32, How) {
        (self.id, self.how)
    }

    async fn load((id, how): (u32, How), app: &App) -> Result<Self> {
        app.does(format!("load {id}"));
        let value = app.rows.lock().unwrap().get(&id).copied();
        Ok(Self {
            id,
            how,
            value: value.ok_or(StatusCode::NOT_FOUND)?,
            app: app.clone(),
        })
    }

    fn changes((id, how): (u32, How), app: &App) -> Changes {
        app.does(format!("follow {id}"));
        if how == How::Watched {
            return watch(app.any.subscribe());
        }
        app.topics.follow([Topic::Row(id)])
    }
}

mod filters {
    use std::fmt::{self, Display, Formatter};

    use askama::filters::{HtmlSafe, Safe};

    /// What is in a block, written where it goes in the box.
    pub struct Boxed<T>(T);

    impl<T: Display> Display for Boxed<T> {
        fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
            write!(f, "<div class=\"box\">{}</div>", self.0)
        }
    }

    impl<T: Display> HtmlSafe for Boxed<T> {}

    #[askama::filter_fn]
    pub fn boxed<T: Display + Copy>(
        content: &Safe<T>,
        _: &dyn askama::Values,
    ) -> askama::Result<Boxed<T>> {
        Ok(Boxed(content.0))
    }
}

#[get("/")]
struct Rows {
    how: How,
}

#[view("parts/rows.html")]
struct RowsView {
    at: Rows,
    rows: Vec<Live<Row>>,
    again: Option<Live<Row>>,
}

impl Page for Rows {
    type Cx = State<App>;
    type View = RowsView;

    async fn load(&self, app: &State<App>) -> Result<RowsView> {
        app.does("load all");
        let how = self.how;
        let rows = app.rows.lock().unwrap().clone();
        let rows = if how == How::Read {
            let rows = rows.into_iter().map(|(id, value)| Row {
                id,
                how,
                value,
                app: app.0.clone(),
            });
            rows.map(|row| row.into_live(app)).collect()
        } else {
            try_join_all(rows.into_keys().map(|id| Row::live((id, how), app))).await?
        };
        let again = if how == How::Twice {
            Some(Row::live((1, how), app).await?)
        } else {
            None
        };
        Ok(RowsView {
            at: self.clone(),
            rows,
            again,
        })
    }

    fn changes(&self, app: &State<App>) -> Option<Changes> {
        Some(app.topics.follow([Topic::Rows]))
    }
}

/// An open page of rows.
struct Open {
    app: App,
    page: Following,
}

async fn open(rows: u32, how: &str) -> Open {
    let app = App::of(rows);
    let router = app.router();
    let address = format!("/?how={how}");
    let shown = text(ask(&router, &address, &[]).await).await;
    let page = Following::of(&router, &address, version(&shown)).await;
    let mut open = Open { app, page };
    assert_eq!(open.comes().await.1, [""; 0], "nothing has changed");
    open
}

impl Open {
    /// What has been done since this was last asked, and what the page was sent for it.
    async fn comes(&mut self) -> (Vec<String>, Vec<String>) {
        let mut sent = Vec::new();
        while let Some(said) = self.page.next().await {
            sent.extend(sent::sent(&said));
        }
        (mem::take(&mut *self.app.did.lock().unwrap()), sent)
    }

    /// The same, once a row has another value and that has been told.
    async fn changes(&mut self, id: u32) -> (Vec<String>, Vec<String>) {
        *self.app.rows.lock().unwrap().get_mut(&id).unwrap() += 1;
        self.app.topics.changed([Topic::Row(id)]);
        self.comes().await
    }

    /// The same, once there is one more.
    async fn grows(&mut self) -> (Vec<String>, Vec<String>) {
        {
            let mut rows = self.app.rows.lock().unwrap();
            let next = rows.keys().max().unwrap() + 1;
            rows.insert(next, 0);
        }
        self.app.topics.changed([Topic::Rows]);
        self.comes().await
    }

    /// The same, once there is one less and only that has been told of it.
    async fn loses(&mut self, id: u32) -> (Vec<String>, Vec<String>) {
        self.app.rows.lock().unwrap().remove(&id);
        self.app.topics.changed([Topic::Row(id)]);
        self.comes().await
    }
}

#[tokio::test(start_paused = true)]
async fn one_of_many_is_loaded_drawn_and_sent_by_itself() {
    for how in ["read", "plain"] {
        let mut page = open(1000, how).await;
        let (did, sent) = page.changes(700).await;
        assert_eq!(did, ["load 700", "draw 700"]);
        assert_eq!(sent, ["row-700"]);
    }
}

#[tokio::test(start_paused = true)]
async fn what_was_read_already_is_drawn_and_the_rest_is_as_it_was_unless_it_changed() {
    let mut page = open(3, "read").await;
    let (did, sent) = page.grows().await;
    let drawn = ["draw 1", "draw 2", "draw 3", "draw 4"];
    assert_eq!(did, [&["load all"], &drawn[..], &["follow 4"]].concat());
    assert_eq!(sent, ["heading", "rows"]);

    let mut page = open(3, "plain").await;
    let (did, sent) = page.grows().await;
    assert_eq!(did, ["load all", "follow 4", "load 4", "draw 4"]);
    assert_eq!(sent, ["heading", "rows"]);
}

#[tokio::test(start_paused = true)]
async fn one_that_is_gone_is_left_to_what_it_is_in() {
    let mut page = open(3, "plain").await;
    let (did, sent) = page.loses(3).await;
    assert_eq!(did, ["load 3", "load all"]);
    assert_eq!(sent, ["heading", "no row-3"]);
}

/// One element with an `id` that no other has is how it would be found on the page.
#[tokio::test(start_paused = true)]
async fn one_that_cannot_be_found_by_itself_is_sent_with_what_it_is_in() {
    let mut page = open(3, "bare").await;
    let (did, sent) = page.changes(2).await;
    assert_eq!(did, ["load 2", "draw 2"]);
    assert_eq!(sent, ["rows"]);

    let mut page = open(3, "twice").await;
    let (did, sent) = page.changes(1).await;
    assert_eq!(did, ["load 1", "load 1", "draw 1", "draw 1"]);
    assert_eq!(sent, ["page"]);
    assert_eq!(page.changes(2).await.1, ["row-2"]);
}

#[tokio::test(start_paused = true)]
async fn one_in_the_block_of_a_filter_is_loaded_by_itself_if_that_passes_it_on() {
    let mut page = open(3, "passed").await;
    for _ in 0..2 {
        let (did, sent) = page.changes(2).await;
        assert_eq!(did, ["load 2", "draw 2"]);
        assert_eq!(sent, ["row-2"]);
    }
    let (did, sent) = page.grows().await;
    assert_eq!(did, ["load all", "follow 4", "load 4", "draw 4"]);
    assert_eq!(sent, ["heading", "rows"]);
    assert_eq!(page.changes(4).await.0, ["load 4", "draw 4"]);

    let mut page = open(2, "filtered").await;
    let (did, sent) = page.changes(2).await;
    assert_eq!(did, ["load all", "load 1", "load 2", "draw 1", "draw 2"]);
    assert_eq!(sent, ["row-2"]);
}

#[tokio::test(start_paused = true)]
async fn one_that_is_kept_is_the_browsers() {
    let mut page = open(3, "kept").await;
    let (did, sent) = page.changes(2).await;
    assert!(did.is_empty() && sent.is_empty(), "{did:?}, {sent:?}");
    assert_eq!(page.grows().await.1, ["heading"]);
}

/// What it follows cannot be asked if it has changed.
#[tokio::test(start_paused = true)]
async fn one_that_follows_a_stream_is_loaded_whenever_what_it_is_in_is() {
    let mut page = open(2, "watched").await;
    let (did, _) = page.grows().await;
    let loaded = did.iter().filter(|did| did.starts_with("load"));
    assert_eq!(loaded.count(), 4, "{did:?}");
}

#[tokio::test(start_paused = true)]
async fn a_page_that_connects_again_loads_everything() {
    let app = App::of(2);
    let router = app.router();
    let shown = text(ask(&router, "/?how=plain", &[]).await).await;
    for _ in 0..2 {
        app.did.lock().unwrap().clear();
        let mut page = Following::of(&router, "/?how=plain", version(&shown)).await;
        assert!(page.next().await.is_none());
        let did = mem::take(&mut *app.did.lock().unwrap());
        assert_eq!(did.iter().filter(|did| did.starts_with("load")).count(), 3);
    }
}

#[tokio::test(start_paused = true)]
async fn one_in_the_answer_of_a_handler_is_the_view_it_is() {
    let app = App::of(1);
    let answer = ask(&app.router(), "/answer", &[]).await;
    assert_eq!(answer.status(), StatusCode::OK);
    assert!(text(answer).await.contains("<li id=\"row-1\">0</li>"));
}
