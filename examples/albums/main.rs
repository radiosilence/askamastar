//! A shelf of albums, in which each thing that the crate's `reference` describes is done once. The code there is cut from
//! here.
//!
//! `cargo run --example albums`, then open <http://127.0.0.1:3000>. The page of one artist is also at
//! <http://127.0.0.1:3001/artists/Burial>, wired to Datastar by hand.
//!
//! `routes/` has the pages and what can be done, each in the file that is named for its address. `shelf.rs` is the albums,
//! `session.rs` a session, and `by_hand.rs` the page that does without the crate.

pub(crate) mod by_hand;
pub(crate) mod routes;
pub(crate) mod session;
pub(crate) mod shelf;

use askamastar::RouterExt as _;
use axum::Router;
use axum::middleware::from_fn;

use session::Session;
use shelf::App;

pub(crate) fn app(app: App) -> Router {
    routes::router()
        .nowhere(routes::__root::lost)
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
