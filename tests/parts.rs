//! What is loaded, drawn and sent of a page for each way that a part can be on it.

mod client;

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

    fn set(&self, id: u32, value: u32) {
        self.rows.lock().unwrap().insert(id, value);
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
    /// Through a filter.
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
    app.did.lock().unwrap().clear();
    let page = Following::of(&router, &address, version(&shown)).await;
    let mut open = Open { app, page };
    assert_eq!(open.comes().await.1, "", "nothing has changed");
    open
}

impl Open {
    /// What was done since the last time, but for following, and what was sent for it.
    async fn comes(&mut self) -> (Vec<String>, String) {
        let mut sent = String::new();
        while let Some(said) = self.page.next().await {
            sent.push_str(&said);
        }
        (mem::take(&mut *self.app.did.lock().unwrap()), sent)
    }
}

#[tokio::test(start_paused = true)]
async fn one_of_many_is_loaded_drawn_and_sent_by_itself() {
    for how in ["read", "plain"] {
        let mut page = open(1000, how).await;
        page.app.set(700, 1);
        page.app.topics.changed([Topic::Row(700)]);
        let (did, sent) = page.comes().await;
        assert_eq!(did, ["load 700", "draw 700"]);
        assert_eq!(sent.matches("<li").count(), 1, "{sent}");
        assert!(
            sent.contains("elements <li id=\"row-700\">1</li>\n"),
            "{sent}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn look() {
    for how in [
        "read", "plain", "bare", "twice", "filtered", "kept", "watched",
    ] {
        let mut page = open(3, how).await;
        page.app.set(2, 1);
        page.app.topics.changed([Topic::Row(2)]);
        page.app.any.send_replace(());
        let (did, sent) = page.comes().await;
        println!("== {how} row 2\n{did:?}\n{sent}");
        page.app.set(1, 1);
        page.app.topics.changed([Topic::Row(1)]);
        page.app.any.send_replace(());
        let (did, sent) = page.comes().await;
        println!("== {how} row 1\n{did:?}\n{sent}");
        page.app.set(4, 1);
        page.app.topics.changed([Topic::Rows]);
        let (did, sent) = page.comes().await;
        println!("== {how} another\n{did:?}\n{sent}");
        page.app.rows.lock().unwrap().remove(&3);
        page.app.topics.changed([Topic::Row(3)]);
        let (did, sent) = page.comes().await;
        println!("== {how} gone\n{did:?}\n{sent}");
    }
}
