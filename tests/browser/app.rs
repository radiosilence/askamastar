//! An application with something on it for each thing a browser could get wrong.

use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use askama_datastar::{Html, events};
use askamastar::{
    Address, Back, Changes, Live, Page, Part, RouterExt, Said, afresh, get, instead, keep, post,
    said, view, watch,
};
use axum::Router;
use axum::body::Body;
use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response, Result};
use axum::routing::get;
use futures_util::{StreamExt as _, stream};
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tokio::sync::watch::Sender;
use tokio::time::sleep;

#[get("/")]
pub struct Home {
    q: String,
}

#[get("/plain")]
pub struct Plain {}

#[get("/third")]
pub struct Third {}

/// A page that takes half a second to load.
#[get("/slow")]
pub struct Slow {}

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

/// A page that follows nothing itself, and has something on it that does.
#[get("/still")]
pub struct Still {}

#[view("browser/still.html")]
pub struct StillView {
    done: Vec<String>,
    count: Live<Count>,
}

/// How much has been done.
#[view("browser/count.html")]
pub struct Count {
    done: usize,
}

/// Does something more, which is another thing each time, and answers once that has been shown.
#[post("/steps/{done}")]
pub struct Step {
    done: usize,
}

/// Writes on a row.
#[post("/rows/{id}/note")]
pub struct Note {
    id: usize,
    text: String,
}

/// Writes on a row that the form names.
#[post("/note")]
pub struct NoteOn {
    id: usize,
    text: String,
}

/// What an action has to say, whether it fails or not, which would be markup, an event and an expression to anything that read it so.
pub const WORDS: &str = "\"Two\" <img src=x onerror=\"window.ran = 1\"> & one\n\nevent: datastar-go\ndata: to /plain ${window.ran = 1}";

/// Does `name` after `ms`, and leads to `to`, or fails.
#[post("/do")]
pub struct Do {
    name: String,
    #[default(0)]
    ms: u64,
    to: String,
}

/// Says that it did something, and leads `way`, or nowhere.
#[post("/tell/{way}")]
pub struct Tell {
    way: String,
}

/// Leads to the page it is on, with a cookie.
#[post("/sign-out")]
pub struct SignOut {}

#[post("/sign-out-layered")]
pub struct SignOutLayered {}

/// Answered by a login in place of what was asked for, as every page is from then on.
#[post("/gate")]
pub struct Gate {}

#[derive(Clone)]
pub struct App {
    done: Arc<Mutex<Vec<String>>>,
    changed: Sender<()>,
    is_locked: Arc<Mutex<bool>>,
    drawn: Arc<AtomicU32>,
    /// Another site.
    away: Arc<str>,
    /// How much of the large file has been read by something other than the browser.
    read: Arc<AtomicU32>,
}

impl App {
    /// How many times a page has been loaded.
    pub fn loads(&self) -> u32 {
        self.drawn.load(Ordering::Relaxed)
    }

    /// Kilobytes of the large file that a visit has read.
    pub fn read(&self) -> u32 {
        self.read.load(Ordering::Relaxed)
    }

    /// Does something, as somebody else would.
    pub fn act(&self, name: &str) {
        self.done.lock().unwrap().push(name.to_owned());
        self.changed.send_replace(());
    }

    pub fn done(&self) -> Vec<String> {
        self.done.lock().unwrap().clone()
    }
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

    fn changes(&self, Entered(app): &Entered) -> Option<Changes> {
        Some(watch(app.changed.subscribe()))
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
        sleep(Duration::from_millis(500)).await;
        Ok(Screen::of(app, "Slow", Home::at()))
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
        })
    }

    fn changes(&self, Entered(app): &Entered) -> Option<Changes> {
        self.is_live.then(|| watch(app.changed.subscribe()))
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

impl Part for Count {
    type Key = ();
    type Cx = App;

    fn key(&self) {}

    async fn load((): (), app: &App) -> Result<Self> {
        Ok(Self {
            done: app.done().len(),
        })
    }

    fn changes((): (), app: &App) -> Changes {
        watch(app.changed.subscribe())
    }
}

impl Page for Album {
    type Cx = ();
    type View = AlbumView;

    async fn load(&self, (): &()) -> Result<AlbumView> {
        Ok(AlbumView { at: self.clone() })
    }
}

async fn step(State(app): State<App>, Step { done }: Step) -> StatusCode {
    app.act(&format!("step {done}"));
    sleep(Duration::from_millis(400)).await;
    StatusCode::NO_CONTENT
}

async fn note(State(app): State<App>, back: Back, Note { id, text }: Note) -> Redirect {
    app.act(&format!("{text} on {id}"));
    back.or(&Feed::at())
}

async fn note_on(State(app): State<App>, back: Back, NoteOn { id, text }: NoteOn) -> Redirect {
    app.act(&format!("{text} on {id}"));
    back.or(&Feed::at())
}

async fn act(State(app): State<App>, back: Back, Do { name, ms, to }: Do) -> Result<Response> {
    sleep(Duration::from_millis(ms)).await;
    if to == "fail" {
        return Err(StatusCode::INTERNAL_SERVER_ERROR.into());
    }
    if to == "words" {
        return Err((StatusCode::CONFLICT, WORDS).into());
    }
    if to == "other words" {
        return Err((StatusCode::BAD_REQUEST, "Say which.").into());
    }
    app.act(&name);
    if to == "back" {
        return Ok(back.or(&Home::at()).into_response());
    }
    let answer = Redirect::to(&to);
    Ok(if name == "afresh" {
        afresh(answer)
    } else {
        answer.into_response()
    })
}

async fn tell(State(app): State<App>, back: Back, Tell { way }: Tell) -> (Said, Response) {
    if way == "late" {
        sleep(Duration::from_millis(400)).await;
    }
    app.act(&way);
    let answer = match way.as_str() {
        "plain" | "late" => Plain::at().redirect().into_response(),
        "here" => back.into_response(),
        "afresh" => afresh(Plain::at().redirect()),
        _ => StatusCode::NO_CONTENT.into_response(),
    };
    (said(WORDS), answer)
}

/// What somebody has posted, served as what it is. Each says `ran` if a page acts on it.
const POSTED: [(&str, &str, &str); 4] = [
    (
        "/post.txt",
        "text/plain",
        "event: datastar-patch-elements\ndata: elements <h1 id=\"heading\" data-init=\"@get('/ran')\">Posted</h1>\n\n",
    ),
    ("/post.js", "text/javascript", "fetch('/ran')"),
    ("/post.json", "application/json", "{\"ran\": true}"),
    ("/post.html", "text/html", PRETENCE),
];

/// What has the marks of a page.
const PRETENCE: &str = "<title>Away</title><h1 id=\"heading\" data-init=\"@get('/ran')\">Posted</h1>\
    <i data-at=\"/\"></i><!-- data-at=\"/\" </body> -->";

/// Another site that says it is a page of this one, and lets this one read it.
async fn pretend() -> impl IntoResponse {
    let says = [
        ("askamastar-page", ""),
        ("access-control-allow-origin", "*"),
        ("access-control-allow-headers", "*"),
        ("access-control-expose-headers", "*"),
    ];
    (says, axum::response::Html(PRETENCE))
}

/// More than anything holds before it is read. The browser itself is given a short one.
async fn large(State(app): State<App>, headers: HeaderMap) -> Response {
    if !headers.contains_key("datastar-request") {
        return "a large file".into_response();
    }
    let chunks = stream::iter(0..100_000).map(move |_| {
        app.read.fetch_add(64, Ordering::Relaxed);
        Ok::<_, Infallible>(vec![b'x'; 64 << 10])
    });
    Body::from_stream(chunks).into_response()
}

const LOGIN: &str = "<!doctype html><html><body><p>Log in</p></body></html>";

async fn sign_out(SignOut {}: SignOut) -> impl IntoResponse {
    sleep(Duration::from_millis(500)).await;
    ([("set-cookie", "session=; Max-Age=0")], Redirect::to("/"))
}

/// Where a layer around the router would set the cookie.
async fn sign_out_layered(SignOutLayered {}: SignOutLayered) -> impl IntoResponse {
    afresh(Redirect::to("/"))
}

async fn gate(State(app): State<App>, Gate {}: Gate) -> Response {
    *app.is_locked.lock().unwrap() = true;
    axum::response::Html(LOGIN).into_response()
}

fn router(app: App) -> Router {
    let away = app.away.to_string();
    let out = format!("{away}pretend");
    let posted = POSTED
        .into_iter()
        .fold(Router::new(), |router, (at, kind, text)| {
            router.route(at, get(async move || ([("content-type", kind)], text)))
        });
    posted
        .route("/large", get(large))
        .route("/ran", get(async |State(app): State<App>| app.act("ran")))
        .page::<Home>()
        .page::<Plain>()
        .page::<Third>()
        .page::<Slow>()
        .page::<Feed>()
        .page::<Still>()
        .page::<Album>()
        .handle(act)
        .handle(step)
        .handle(note)
        .handle(note_on)
        .handle(tell)
        .handle(gate)
        .handle(sign_out)
        .handle(sign_out_layered)
        .datastar()
        .route("/login", get(async || axum::response::Html(LOGIN)))
        .route("/nothing", get(async || StatusCode::NO_CONTENT))
        .route("/file", get(async || "a file"))
        .route("/sign-out", get(async || sign_out(SignOut {}).await))
        .route("/away", get(async move || Redirect::to(&away)))
        .route("/out", get(async move || Redirect::to(&out)))
        .route(
            "/into",
            get(async || {
                let read = Html::trusted("<p id=\"said\">read since</p>");
                events([read.patch().into()])
            }),
        )
        .route(
            "/nested",
            get(async || {
                let inner = keep("inner");
                let read = format!("<p id=\"said\">read since<i{inner}></i></p>");
                events([Html::trusted(read).patch().into()])
            }),
        )
        .with_state(app)
}

/// The application on a port, which can be stopped and started there again.
pub struct Server {
    pub app: App,
    at: SocketAddr,
    running: Option<Runtime>,
    away: Option<Runtime>,
}

/// Runs `router` by itself, so that stopping it drops every connection it has.
pub fn serve(at: SocketAddr, router: impl FnOnce(SocketAddr) -> Router) -> (SocketAddr, Runtime) {
    let runtime = Runtime::new().unwrap();
    let listener = std::thread::scope(|scope| {
        let bound = scope.spawn(|| runtime.block_on(TcpListener::bind(at)));
        bound.join().unwrap().unwrap()
    });
    let at = listener.local_addr().unwrap();
    let router = router(at);
    runtime.spawn(async move { axum::serve(listener, router).await.unwrap() });
    (at, runtime)
}

impl Server {
    pub fn start() -> Self {
        let any = SocketAddr::from(([127, 0, 0, 1], 0));
        let page = get(async || axum::response::Html("<title>Away</title><p>Another site</p>"));
        let (away, elsewhere) = serve(any, |_| {
            Router::new()
                .route("/", page)
                .route("/pretend", axum::routing::any(pretend))
        });
        let app = App {
            done: Arc::default(),
            changed: Sender::new(()),
            is_locked: Arc::default(),
            drawn: Arc::default(),
            read: Arc::default(),
            away: format!("http://{away}/").into(),
        };
        let (at, running) = serve(any, |_| router(app.clone()));
        Self {
            app,
            at,
            running: Some(running),
            away: Some(elsewhere),
        }
    }

    pub fn address(&self, path: &str) -> String {
        format!("http://{}{path}", self.at)
    }

    pub fn stop(&mut self) {
        if let Some(running) = self.running.take() {
            running.shutdown_background();
        }
    }

    /// Answers as a proxy does while what is behind it, which has been stopped, restarts.
    pub fn stand_in(&mut self) {
        let answer = async || StatusCode::SERVICE_UNAVAILABLE;
        self.running = Some(serve(self.at, |_| Router::new().fallback(answer)).1);
    }

    pub fn start_again(&mut self) {
        let app = self.app.clone();
        self.running = Some(serve(self.at, |_| router(app)).1);
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // A runtime waits for its tasks if it is only dropped, which a test that is one itself may not do.
        self.stop();
        if let Some(away) = self.away.take() {
            away.shutdown_background();
        }
    }
}
