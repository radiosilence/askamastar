//! The pages, each with something on it that a browser could get wrong.

use std::sync::atomic::Ordering;
use std::time::Duration;

use askamastar::{Address as _, Changes, Live, Page, Part, get, instead, view, watch};
use axum::extract::{FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{Redirect, Result};
use futures_util::StreamExt as _;
use tokio::time::sleep;
use tokio_stream::wrappers::WatchStream;

use super::App;
use super::actions::{Do, Gate, Note, NoteOn, SignOut, SignOutLayered, Step, Tell};

#[get("/")]
pub struct Home {
    q: String,
}

#[get("/plain")]
pub struct Plain {}

#[get("/third")]
pub struct Third {}

/// A page that takes half a second to load, or until what is held is answered.
#[get("/slow")]
pub struct Slow {
    is_held: bool,
}

/// A page that is closed, which the application says itself, with the status of a server that is away.
#[get("/closed")]
pub struct Closed {}

/// Tabs, a search, and a list that says there is more of it, which fails once it is asked for `fails_at` rows, leads to
/// another page at `leaves_at`, and at `gone_at`, or once `gone` is done, is a page that says it is not there.
#[get("/feed")]
pub struct Feed {
    tab: String,
    q: String,
    #[default(5)]
    shown: u32,
    #[default(1000)]
    fails_at: u32,
    #[default(1000)]
    leaves_at: u32,
    #[default(1000)]
    gone_at: u32,
    /// How long all but the first five rows take.
    ms: u64,
    /// It has a second list that does the same.
    is_double: bool,
    is_live: bool,
}

#[view("browser/feed.html")]
pub struct FeedView {
    at: Feed,
    /// The first of the rows that can be written on, which have no `id`.
    first: usize,
    /// How many times a page was loaded, with this one.
    nth: u32,
}

/// A page there are many of, with fields that are in no form.
#[get("/albums/{id}")]
pub struct Album {
    id: String,
    #[default(false)]
    is_open: bool,
}

#[view("browser/album.html")]
pub struct AlbumView {
    at: Album,
}

/// A list that has what was done last at its start, with something in each row that only the browser knows of.
#[get("/order")]
pub struct Order {}

#[view("browser/order.html")]
pub struct OrderView {
    rows: Vec<String>,
    done: usize,
}

/// A page that follows nothing itself, and has something on it that does.
#[get("/still")]
pub struct Still {}

#[view("browser/still.html")]
pub struct StillView {
    done: Vec<String>,
    count: Live<Count>,
}

/// A page that follows nothing itself, and has something on it that does until there is nothing more to it. It is different
/// each time it is drawn.
#[get("/ends")]
pub struct Ends {}

#[view("browser/ends.html")]
pub struct EndsView {
    count: Option<Live<Count>>,
    drawn: u32,
}

/// A page that waits for the first thing that is done, and for nothing after it.
#[get("/first")]
pub struct First {}

#[view("browser/first.html")]
pub struct FirstView {
    first: Option<String>,
}

/// How much has been done, until that is `over`.
#[view("browser/count.html")]
pub struct Count {
    done: usize,
}

/// A page whose forms are in another element each time something is done.
#[get("/moved")]
pub struct Moved {
    is_live: bool,
    q: String,
}

#[view("browser/moved.html")]
pub struct MovedView {
    q: String,
    done: Vec<String>,
}

/// A form that posts [`Do`].
struct Button {
    id: &'static str,
    ms: u64,
    to: String,
}

#[view("browser/page.html")]
pub struct Screen {
    heading: &'static str,
    home: Home,
    buttons: Vec<Button>,
    done: Vec<String>,
    items: Vec<u32>,
    /// Different each time it is drawn.
    drawn: u32,
}

impl Screen {
    fn of(app: &App, heading: &'static str, home: Home) -> Self {
        let button = |id, ms, to: &str| Button {
            id,
            ms,
            to: to.to_owned(),
        };
        let items = (0..60).filter(|i| format!("item {i}.").contains(&home.q));
        Self {
            heading,
            buttons: vec![
                button("here", 400, "/"),
                button("here-too", 400, "/"),
                button("plain", 600, "/plain"),
                button("third", 200, "/third"),
                button("fails", 0, "fail"),
                button("says", 0, "words"),
                button("says-too", 0, "other words"),
                button("away", 0, &app.away),
                button("afresh", 0, "/nothing"),
                button("txt", 0, "/post.txt"),
                button("js", 0, "/post.js"),
                button("json", 0, "/post.json"),
                button("html", 0, "/post.html"),
                button("out", 0, "/out"),
                button("restarts", 0, "/restarting"),
            ],
            items: items.collect(),
            home,
            done: app.done(),
            drawn: app.drawn.fetch_add(1, Ordering::Relaxed),
        }
    }
}

/// The application, to somebody the login has not stopped.
pub struct Entered(App);

impl FromRequestParts<App> for Entered {
    type Rejection = Redirect;

    async fn from_request_parts(_: &mut Parts, app: &App) -> Result<Self, Redirect> {
        if *app.is_locked.lock().unwrap() {
            return Err(Redirect::to("/login"));
        }
        Ok(Self(app.clone()))
    }
}

impl Page for Home {
    type Cx = Entered;
    type View = Screen;

    async fn load(&self, Entered(app): &Entered) -> Result<Screen> {
        Ok(Screen::of(app, "Home", self.clone()))
    }

    fn changes(&self, Entered(app): &Entered) -> Changes {
        watch(app.changed.subscribe())
    }
}

impl Page for Plain {
    type Cx = Entered;
    type View = Screen;

    async fn load(&self, Entered(app): &Entered) -> Result<Screen> {
        Ok(Screen::of(app, "Plain", Home::at()))
    }
}

impl Page for Third {
    type Cx = Entered;
    type View = Screen;

    async fn load(&self, Entered(app): &Entered) -> Result<Screen> {
        Ok(Screen::of(app, "Third", Home::at()))
    }
}

impl Page for Slow {
    type Cx = Entered;
    type View = Screen;

    async fn load(&self, Entered(app): &Entered) -> Result<Screen> {
        if self.is_held {
            app.is_answered().await;
        } else {
            sleep(Duration::from_millis(500)).await;
        }
        Ok(Screen::of(app, "Slow", Home::at()))
    }
}

impl Page for Closed {
    type Cx = ();
    type View = Screen;

    async fn load(&self, (): &()) -> Result<Screen> {
        Err((StatusCode::SERVICE_UNAVAILABLE, "Closed on Sundays.").into())
    }
}

impl Page for Feed {
    type Cx = Entered;
    type View = FeedView;

    async fn load(&self, Entered(app): &Entered) -> Result<FeedView> {
        if self.shown >= self.gone_at || app.done().iter().any(|name| name == "gone") {
            let gone = Screen::of(app, "Gone", Home::at());
            return Err(instead(StatusCode::NOT_FOUND, gone).into());
        }
        app.drawn.fetch_add(1, Ordering::Relaxed);
        if self.shown > 5 {
            sleep(Duration::from_millis(self.ms)).await;
        }
        if self.shown >= self.fails_at {
            return Err((StatusCode::INTERNAL_SERVER_ERROR, "no more").into());
        }
        if self.shown >= self.leaves_at {
            return Err(Third::at().redirect().into());
        }
        Ok(FeedView {
            at: self.clone(),
            first: app.done().len() + 10 * self.tab.len(),
            nth: app.loads(),
        })
    }

    fn changes(&self, Entered(app): &Entered) -> Changes {
        if self.is_live {
            watch(app.changed.subscribe())
        } else {
            Changes::default()
        }
    }
}

impl Page for Album {
    type Cx = ();
    type View = AlbumView;

    async fn load(&self, (): &()) -> Result<AlbumView> {
        Ok(AlbumView { at: self.clone() })
    }
}

impl Page for Order {
    type Cx = State<App>;
    type View = OrderView;

    async fn load(&self, app: &State<App>) -> Result<OrderView> {
        let done = app.done();
        let mut rows: Vec<_> = ["a", "b", "c", "d"].map(str::to_owned).into();
        for name in &done {
            rows.retain(|row| row != name);
            rows.insert(0, name.clone());
        }
        Ok(OrderView {
            rows,
            done: done.len(),
        })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        watch(app.changed.subscribe())
    }
}

impl Page for Still {
    type Cx = State<App>;
    type View = StillView;

    async fn load(&self, app: &State<App>) -> Result<StillView> {
        Ok(StillView {
            done: app.done(),
            count: Count::live((), app).await?,
        })
    }
}

impl Page for Moved {
    type Cx = State<App>;
    type View = MovedView;

    async fn load(&self, app: &State<App>) -> Result<MovedView> {
        Ok(MovedView {
            q: self.q.clone(),
            done: app.done(),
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

impl Page for Ends {
    type Cx = State<App>;
    type View = EndsView;

    async fn load(&self, app: &State<App>) -> Result<EndsView> {
        Ok(EndsView {
            count: Count::live((), app).await.ok(),
            drawn: app.drawn.fetch_add(1, Ordering::Relaxed),
        })
    }
}

impl Page for First {
    type Cx = State<App>;
    type View = FirstView;

    async fn load(&self, app: &State<App>) -> Result<FirstView> {
        app.drawn.fetch_add(1, Ordering::Relaxed);
        let first = app.done().into_iter().next();
        Ok(FirstView { first })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        if app.done().is_empty() {
            let changed = WatchStream::from_changes(app.changed.subscribe());
            changed.take(1).into()
        } else {
            Changes::default()
        }
    }
}

impl Part for Count {
    type Key = ();
    type Cx = App;

    fn key(&self) {}

    async fn load((): (), app: &App) -> Result<Self> {
        let done = app.done();
        if done.iter().any(|name| name == "over") {
            return Err(StatusCode::NOT_FOUND.into());
        }
        Ok(Self { done: done.len() })
    }

    fn changes((): (), app: &App) -> Changes {
        watch(app.changed.subscribe())
    }
}
