//! A shelf of albums, in which each thing that the crate's `reference` describes is done once. The code there is cut from
//! here.
//!
//! `cargo run --example albums`, then open <http://127.0.0.1:3000>. The page of one artist is also at
//! <http://127.0.0.1:3001/artists/Burial>, wired to Datastar by hand.

pub(crate) mod by_hand;
pub(crate) mod shelf;

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use askamastar::{
    Address, Back, Changes, Live, Page, Part, RouterExt, Said, get, instead, post, view, watch,
};
use axum::Router;
use axum::extract::{FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Redirect, Response, Result};

use shelf::{App, AppError, Record, Sort, Topic};

// The pages.

/// Every album.
#[get("/")]
struct All {
    sort: Sort,
    #[default(50)]
    shown: usize,
}

/// The title of every album, from A to Z, some of which are open.
#[get("/index")]
struct Index {
    whole: bool,
    open: Vec<u32>,
}

/// An artist's albums, searched.
#[get("/artists/{artist}")]
struct Albums {
    artist: String,
    q: String,
    #[default(1)]
    page: u32,
}

#[get("/albums/{id}")]
struct Album {
    id: u32,
}

#[view("albums/artist.html")]
struct AlbumsView {
    at: Albums,
    albums: Vec<Record>,
}

impl Page for Albums {
    type Cx = State<App>;
    type View = AlbumsView;

    async fn load(&self, app: &State<App>) -> Result<AlbumsView> {
        let albums = app.albums(&self.artist, &self.q, self.page).await;
        let at = self.clone();
        Ok(AlbumsView { at, albums })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        watch(app.changed.subscribe())
    }
}

#[view("albums/album.html")]
struct AlbumView {
    album: Record,
}

/// In place of an album that is not there.
#[view("albums/missing.html")]
struct Missing {
    id: u32,
}

impl Page for Album {
    type Cx = State<App>;
    type View = AlbumView;

    async fn load(&self, app: &State<App>) -> Result<AlbumView> {
        let Some(album) = app.album(self.id).await else {
            return Err(instead(StatusCode::NOT_FOUND, Missing { id: self.id }).into());
        };
        Ok(AlbumView { album })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        watch(app.changed.subscribe())
    }
}

#[view("albums/all.html")]
struct AllView {
    at: All,
    cards: Vec<Live<Card>>,
    more: bool,
}

impl Page for All {
    type Cx = State<App>;
    type View = AllView;

    async fn load(&self, app: &State<App>) -> Result<AllView> {
        let (albums, more) = app.all(self.sort, self.shown).await;
        let cards = albums.into_iter();
        let cards = cards.map(|album| Card { album }.into_live(app)).collect();
        let at = self.clone();
        Ok(AllView { at, cards, more })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        app.topics.follow([Topic::Albums])
    }
}

#[view("albums/index.html")]
struct IndexView {
    at: Index,
    total: usize,
    version: u64,
    first: Vec<Vec<Record>>,
    others: Vec<Vec<Record>>,
}

impl IndexView {
    fn is_open(&self, album: &Record) -> bool {
        self.at.open.contains(&album.id)
    }

    fn without(&self, album: &Record) -> Index {
        let mut open = self.at.open.clone();
        open.retain(|id| *id != album.id);
        self.at.whole(false).open(open)
    }
}

impl Index {
    /// How many are in a piece, and on the page as it opens.
    const PIECE: usize = 24;
    const FIRST: usize = 3 * Self::PIECE;
}

impl Page for Index {
    type Cx = State<App>;
    type View = IndexView;

    async fn load(&self, app: &State<App>) -> Result<IndexView> {
        let shown = if self.whole { usize::MAX } else { Index::FIRST };
        let (titles, total, version) = app.titles(shown).await;
        let mut pieces = titles.chunks(Index::PIECE).map(<[_]>::to_vec);
        let first = pieces.by_ref().take(3).collect();
        let others = pieces.collect();
        let at = self.clone();
        Ok(IndexView {
            at,
            total,
            version,
            first,
            others,
        })
    }
}

#[view("albums/card.html")]
struct Card {
    album: Record,
}

impl Part for Card {
    type Key = u32;
    type Cx = App;

    fn key(&self) -> u32 {
        self.album.id
    }

    async fn load(id: u32, app: &App) -> Result<Self> {
        let album = app.album(id).await.ok_or(StatusCode::NOT_FOUND)?;
        Ok(Self { album })
    }

    fn changes(id: u32, app: &App) -> Changes {
        app.topics.follow([Topic::Album(id)])
    }
}

// What can be done.

#[post("/albums/{id}/star")]
struct Star {
    id: u32,
}

async fn star(State(app): State<App>, back: Back, Star { id }: Star) -> Back {
    app.star(id).await;
    back
}

#[post("/albums/{id}/rename")]
struct Rename {
    id: u32,
    title: String,
}

async fn rename(
    State(app): State<App>,
    Rename { id, title }: Rename,
) -> Result<Redirect, AppError> {
    app.rename(id, &title).await?;
    Ok(Album::at(id).redirect())
}

#[post("/albums/{id}/remove")]
struct Remove {
    id: u32,
}

/// Leaves somebody where they are, unless that is the page of what they removed.
async fn remove(State(app): State<App>, back: Back, Remove { id }: Remove) -> Redirect {
    app.remove(id).await;
    match back.at::<Album>() {
        Some(shown) if shown.id == id => All::at().redirect(),
        _ => back.or(&All::at()),
    }
}

#[post("/ban")]
struct Ban {
    user: String,
}

async fn ban(
    State(app): State<App>,
    back: Back,
    Ban { user }: Ban,
) -> Result<(Said, Back), AppError> {
    app.ban(&user).await?;
    Ok((askamastar::said(format!("Banned {user}")), back))
}

#[post("/sign-out")]
struct SignOut {}

async fn sign_out(session: Session, SignOut {}: SignOut) -> impl IntoResponse {
    session.clear();
    askamastar::afresh(Redirect::to("/"))
}

/// As much of a session as has a cookie to take away.
#[derive(Clone, Default)]
struct Session {
    is_cleared: Arc<AtomicBool>,
}

impl Session {
    fn clear(&self) {
        self.is_cleared.store(true, Ordering::Relaxed);
    }

    /// Around the router, as a session's layer is: it sets the cookie when the handler has answered.
    async fn layer(mut request: Request, next: Next) -> Response {
        let session = Self::default();
        request.extensions_mut().insert(session.clone());
        let mut answer = next.run(request).await;
        if session.is_cleared.load(Ordering::Relaxed) {
            let gone = HeaderValue::from_static("session=; Max-Age=0");
            answer.headers_mut().append(header::SET_COOKIE, gone);
        }
        answer
    }
}

impl<S: Sync> FromRequestParts<S> for Session {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(parts.extensions.get().cloned().unwrap_or_default())
    }
}

pub(crate) fn app(app: App) -> Router {
    Router::new()
        .page::<All>()
        .page::<Albums>()
        .page::<Album>()
        .page::<Index>()
        .handle(star)
        .handle(rename)
        .handle(remove)
        .handle(ban)
        .handle(sign_out)
        .datastar()
        .with_state(app)
        .layer(from_fn(Session::layer))
}

/// A few artists, one of them with more than a page.
pub(crate) fn shelf() -> App {
    let app = App::default();
    let burial = [
        ("South London Boroughs", 2005),
        ("Burial", 2006),
        ("Distant Lights", 2006),
        ("Ghost Hardware", 2007),
        ("Untrue", 2007),
        ("Street Halo", 2011),
        ("Kindred", 2012),
        ("Truant", 2012),
        ("Rival Dealer", 2013),
        ("Temple Sleeper", 2015),
        ("Young Death", 2016),
        ("Subtemple", 2017),
        ("Rodent", 2017),
        ("Pre Dawn", 2017),
        ("Claustro", 2019),
        ("Tunes 2011 to 2019", 2019),
        ("Chemz", 2020),
        ("Antidawn", 2022),
        ("Streetlands", 2022),
        ("Dreamfear", 2024),
    ];
    for (title, year) in burial {
        app.add("Burial", title, year);
    }
    app.add("Actress", "Splazsh", 2010);
    app.add("Actress", "R.I.P", 2012);
    app.add("Kode9", "Nothing", 2015);
    app
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let state = shelf();
    let by_hand = tokio::net::TcpListener::bind("127.0.0.1:3001").await?;
    let by_hand = axum::serve(by_hand, by_hand::app(state.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    tokio::try_join!(axum::serve(listener, app(state)), by_hand)?;
    Ok(())
}
