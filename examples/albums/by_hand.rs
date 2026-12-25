//! The page of an artist's albums wired to Datastar by hand, as the crate's `guide` sets it beside the one in
//! `routes/artists/artist.rs`.

use askama::Template;
use askama_datastar::{Html, Pace, paced, script, stream};
use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use futures_util::StreamExt as _;
use serde::Deserialize;
use tokio_stream::wrappers::WatchStream;

use super::shelf::{App, Record};

#[derive(Clone, Deserialize)]
struct Search {
    #[serde(default)]
    q: String,
    #[serde(default = "first")]
    page: u32,
}

fn first() -> u32 {
    1
}

#[derive(Template)]
#[template(path = "albums/by_hand.html", blocks = ["list"])]
struct AlbumsPage {
    artist: String,
    search: Search,
    albums: Vec<Record>,
}

impl AlbumsPage {
    async fn load(app: &App, artist: String, search: Search) -> Self {
        let albums = app.albums(&artist, &search.q, search.page).await;
        Self {
            artist,
            search,
            albums,
        }
    }
}

async fn albums(
    State(app): State<App>,
    Path(artist): Path<String>,
    Query(search): Query<Search>,
) -> impl IntoResponse {
    Html::render(&AlbumsPage::load(&app, artist, search).await)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn albums_stream(
    State(app): State<App>,
    Path(artist): Path<String>,
    Query(search): Query<Search>,
) -> impl IntoResponse {
    let changes = WatchStream::from_changes(app.changed.subscribe());
    stream(paced(changes, Pace::default()).filter_map(move |()| {
        let (app, artist, search) = (app.clone(), artist.clone(), search.clone());
        async move {
            let page = AlbumsPage::load(&app, artist, search).await;
            Some(Html::render(&page.as_list()).ok()?.patch())
        }
    }))
}

async fn star(State(app): State<App>, Path(id): Path<u32>) -> StatusCode {
    app.star(id).await;
    StatusCode::NO_CONTENT
}

pub fn app(app: App) -> Router {
    Router::new()
        .route("/artists/{artist}", get(albums))
        .route("/artists/{artist}/stream", get(albums_stream))
        .route("/albums/{id}/star", post(star))
        .route("/datastar.js", get(script::serve))
        .with_state(app)
}
