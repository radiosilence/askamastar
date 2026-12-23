//! An application with rows on a page in every way that a part can be on one, which says what it does to show them.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::{fmt, mem};

use askamastar::{Changes, Live, Page, Part, RouterExt as _, Topics, get, post, view, watch};
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Result;
use futures_util::StreamExt as _;
use futures_util::future::try_join_all;
use futures_util::stream::{empty, once};
use serde::{Deserialize, Serialize};
use tokio::sync::watch::Sender;
use tokio_stream::wrappers::WatchStream;

#[expect(
    clippy::inline_always,
    clippy::unnecessary_wraps,
    reason = "what Askama makes of a filter"
)]
mod filters;

use filters::Filter;

/// Rows by their numbers, and what is done to show them.
#[derive(Clone, Default)]
pub struct App {
    rows: Arc<Mutex<BTreeMap<u32, u32>>>,
    topics: Topics<Topic>,
    any: Sender<()>,
    did: Arc<Mutex<Vec<String>>>,
    /// The row to change as something is next loaded.
    meanwhile: Arc<Mutex<Option<(&'static str, u32)>>>,
}

#[derive(Hash)]
pub enum Topic {
    Rows,
    Row(u32),
    /// What is around the rows of a group.
    Group,
}

impl App {
    pub fn of(rows: u32) -> Self {
        let app = Self::default();
        *app.rows.lock().unwrap() = (1..=rows).map(|id| (id, 0)).collect();
        app
    }

    fn does(&self, what: impl Into<String>) {
        self.did.lock().unwrap().push(what.into());
    }

    /// It is loading `what`.
    fn loads(&self, what: impl fmt::Display) {
        let what = what.to_string();
        self.does(format!("load {what}"));
        let mut meanwhile = self.meanwhile.lock().unwrap();
        if let Some((_, id)) = meanwhile.take_if(|(loading, _)| *loading == what) {
            self.change(Topic::Row(id), |rows| *rows.get_mut(&id).unwrap() += 1);
            self.any.send_replace(());
        }
    }

    /// Changes a row as this is next loaded.
    pub fn change_as_it_loads(&self, loading: &'static str, id: u32) {
        *self.meanwhile.lock().unwrap() = Some((loading, id));
    }

    /// How many follow the stream that says when anything has changed.
    pub fn followers(&self) -> usize {
        self.any.receiver_count()
    }

    /// What has been done since this was last asked.
    pub fn did(&self) -> Vec<String> {
        mem::take(&mut *self.did.lock().unwrap())
    }

    /// Changes the rows, and says that `topic` did.
    pub fn change(&self, topic: Topic, change: impl FnOnce(&mut BTreeMap<u32, u32>)) {
        change(&mut self.rows.lock().unwrap());
        self.topics.changed([topic]);
    }

    /// Reads every row at once.
    fn read(&self, how: How) -> Vec<Live<Row>> {
        let mut rows = self.rows.lock().unwrap();
        if how == How::Others {
            let next = rows.keys().max().map_or(0, |last| last + 1);
            *rows = (next..).zip(rows.values().copied()).collect();
        }
        let rows = rows.clone().into_iter().map(|(id, value)| Row {
            id,
            how,
            value,
            app: self.clone(),
        });
        rows.map(|row| row.into_live(self)).collect()
    }

    pub fn router(&self) -> Router {
        let answer = async |State(app): State<App>| {
            let row = Row::live((1, How::Plain), &app).await?;
            Ok::<_, axum::response::ErrorResponse>(RowsView {
                at: Rows::at(),
                rows: vec![row],
                again: None,
                early: String::new(),
            })
        };
        Router::new()
            .page::<Rows>()
            .page::<Grouped>()
            .page::<Nested>()
            .handle(bump)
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
    /// As nothing at all, until it has changed twice.
    Late,
    /// The first of them once more after the others.
    Twice,
    /// Read in a task of its own.
    Spawned,
    /// Made into markup as the page is loaded.
    Early,
    /// In something that is kept.
    Kept,
    /// Each right after a field that is kept.
    Beside,
    /// Following something that only says so when it changes, from when it is first asked.
    Watched,
    /// The same, from when it is made, and from what the page has read.
    ReadWatched,
    /// The same, where that is other rows each time.
    Others,
}

/// Something to do with a row.
#[post("/rows/{id}")]
struct Bump {
    id: u32,
}

async fn bump(Bump { id }: Bump, State(app): State<App>) {
    app.change(Topic::Row(id), |rows| *rows.get_mut(&id).unwrap() += 1);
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
        app.loads(id);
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
        if matches!(how, How::ReadWatched | How::Others) {
            return watch(app.any.subscribe());
        }
        if how == How::Watched {
            let any = app.any.clone();
            let listens = async move { WatchStream::from_changes(any.subscribe()) };
            return once(listens).flatten().into();
        }
        app.topics.follow([Topic::Row(id)])
    }
}

#[get("/")]
struct Rows {
    how: How,
    /// What each row goes through, if it is in the block of a filter.
    through: Option<Filter>,
    /// What the first does, if that is something else.
    first: Option<Filter>,
    follows: Follows,
}

/// What a page of rows follows itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Follows {
    #[default]
    Rows,
    Nothing,
    /// Every topic in a list that is empty.
    None,
    /// A stream that is over before the page is loaded.
    Over,
    /// The rows, while there are two.
    Two,
}

impl Rows {
    fn filter(&self, is_first: bool) -> Filter {
        let first = self.first.filter(|_| is_first);
        first.or(self.through).unwrap_or_default()
    }
}

#[view("parts/rows.html")]
struct RowsView {
    at: Rows,
    rows: Vec<Live<Row>>,
    again: Option<Live<Row>>,
    early: String,
}

impl Page for Rows {
    type Cx = State<App>;
    type View = RowsView;

    async fn load(&self, app: &State<App>) -> Result<RowsView> {
        app.loads("all");
        let how = self.how;
        let mut rows = if matches!(how, How::Read | How::ReadWatched | How::Others) {
            app.read(how)
        } else {
            let ids: Vec<u32> = app.rows.lock().unwrap().keys().copied().collect();
            let rows = ids.into_iter().map(|id| {
                let row = Row::live((id, how), app);
                async move {
                    if how == How::Spawned {
                        return tokio::spawn(row).await.unwrap();
                    }
                    row.await
                }
            });
            try_join_all(rows).await?
        };
        let again = if how == How::Twice {
            Some(Row::live((1, how), app).await?)
        } else {
            None
        };
        let mut early = String::new();
        if how == How::Early {
            early.extend(rows.drain(..).map(|row| row.to_string()));
        }
        Ok(RowsView {
            at: self.clone(),
            rows,
            again,
            early,
        })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        match self.follows {
            Follows::Rows => app.topics.follow([Topic::Rows]),
            Follows::Nothing => Changes::default(),
            Follows::None => app.topics.follow([]),
            Follows::Over => empty().into(),
            Follows::Two if app.rows.lock().unwrap().len() == 2 => app.topics.follow([Topic::Rows]),
            Follows::Two => Changes::default(),
        }
    }
}

/// The same rows in a part of their own, which has read them.
#[get("/grouped")]
struct Grouped {
    how: How,
}

#[view("parts/grouped.html")]
struct GroupedView {
    group: Live<Group>,
}

#[view("parts/group.html")]
struct Group {
    how: How,
    rows: Vec<Live<Row>>,
}

impl Page for Grouped {
    type Cx = State<App>;
    type View = GroupedView;

    async fn load(&self, app: &State<App>) -> Result<GroupedView> {
        app.loads("all");
        let group = Group::live(self.how, app).await?;
        Ok(GroupedView { group })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        app.topics.follow([Topic::Group])
    }
}

impl Part for Group {
    type Key = How;
    type Cx = App;

    fn key(&self) -> How {
        self.how
    }

    async fn load(how: How, app: &App) -> Result<Self> {
        app.loads("group");
        let rows = app.read(how);
        Ok(Self { how, rows })
    }

    fn changes(_: How, app: &App) -> Changes {
        app.topics.follow([Topic::Rows])
    }
}

/// Rows that are inside one another. The value of each is the one inside it, and that of 0 is the outermost.
#[get("/nested")]
struct Nested;

#[view("parts/nested.html")]
struct NestedView {
    outermost: Live<Nest>,
}

#[view("parts/nest.html")]
struct Nest {
    id: u32,
    inside: Vec<Live<Self>>,
}

impl Page for Nested {
    type Cx = State<App>;
    type View = NestedView;

    async fn load(&self, app: &State<App>) -> Result<NestedView> {
        app.loads("all");
        let outermost = app.rows.lock().unwrap()[&0];
        let outermost = Nest::live(outermost, app).await?;
        Ok(NestedView { outermost })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        app.topics.follow([Topic::Row(0)])
    }
}

impl Part for Nest {
    type Key = u32;
    type Cx = App;

    fn key(&self) -> u32 {
        self.id
    }

    async fn load(id: u32, app: &App) -> Result<Self> {
        app.loads(id);
        let inside = app.rows.lock().unwrap()[&id];
        let inside = (inside > 0).then(|| Self::live(inside, app));
        let inside = try_join_all(inside).await?;
        Ok(Self { id, inside })
    }

    fn changes(id: u32, app: &App) -> Changes {
        app.topics.follow([Topic::Row(id)])
    }
}
