//! The albums, and who has something to say about them. It knows nothing of the web but what to answer when it refuses.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::{Arc, Mutex, MutexGuard};

use askamastar::Topics;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use tokio::sync::watch::Sender;

/// How many are on a page.
const PAGE: usize = 20;

#[derive(Clone, Default)]
pub struct App {
    data: Arc<Mutex<Data>>,
    /// Sent to whenever something is done, for what follows everything.
    pub changed: Sender<()>,
    pub topics: Topics<Topic>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Topic {
    /// Which albums there are, and in what order.
    Albums,
    Album(u32),
}

#[derive(Default)]
struct Data {
    albums: Vec<Record>,
    banned: Vec<String>,
}

#[derive(Clone)]
pub struct Record {
    pub id: u32,
    pub artist: String,
    pub title: String,
    pub year: u16,
    pub stars: u32,
}

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Title,
    Year,
}

/// What the application says no with.
pub enum AppError {
    Missing,
    Untitled,
    Nobody,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            Self::Missing => (StatusCode::NOT_FOUND, "There is no such album."),
            Self::Untitled => (StatusCode::BAD_REQUEST, "An album has a title."),
            Self::Nobody => (StatusCode::BAD_REQUEST, "Say who."),
        }
        .into_response()
    }
}

impl App {
    pub fn add(&self, artist: &str, title: &str, year: u16) {
        let mut data = self.data();
        let id = data.albums.last().map_or(1, |last| last.id + 1);
        data.albums.push(Record {
            id,
            artist: artist.to_owned(),
            title: title.to_owned(),
            year,
            stars: 0,
        });
        drop(data);
        self.tell([Topic::Albums]);
    }

    /// An artist's, or those of them with `q` in the title, a page at a time.
    #[expect(clippy::unused_async, reason = "it stands for a query")]
    pub async fn albums(&self, artist: &str, q: &str, page: u32) -> Vec<Record> {
        let q = q.to_lowercase();
        let before = page.saturating_sub(1) as usize * PAGE;
        let data = self.data();
        let albums = data.albums.iter().filter(|album| album.artist == artist);
        let albums = albums.filter(|album| album.title.to_lowercase().contains(&q));
        albums.skip(before).take(PAGE).cloned().collect()
    }

    /// The first `shown` of every artist's, and whether there are more.
    #[expect(clippy::unused_async, reason = "it stands for a query")]
    pub async fn all(&self, sort: Sort, shown: usize) -> (Vec<Record>, bool) {
        let mut albums = self.data().albums.clone();
        match sort {
            Sort::Title => albums.sort_by(|a, b| a.title.cmp(&b.title)),
            Sort::Year => albums.sort_by_key(|album| album.year),
        }
        let more = albums.len() > shown;
        albums.truncate(shown);
        (albums, more)
    }

    /// The first `shown` of them by title, how many there are, and a number that is another whenever they are.
    #[expect(clippy::unused_async, reason = "it stands for a query")]
    pub async fn titles(&self, shown: usize) -> (Vec<Record>, usize, u64) {
        let mut titles = self.data().albums.clone();
        titles.sort_by(|a, b| a.title.cmp(&b.title));
        let mut version = DefaultHasher::new();
        for album in &titles {
            (album.id, &album.title).hash(&mut version);
        }
        let total = titles.len();
        titles.truncate(shown);
        (titles, total, version.finish())
    }

    #[expect(clippy::unused_async, reason = "it stands for a query")]
    pub async fn album(&self, id: u32) -> Option<Record> {
        self.data().albums.iter().find(|a| a.id == id).cloned()
    }

    #[expect(clippy::unused_async, reason = "it stands for a query")]
    pub async fn star(&self, id: u32) {
        let mut data = self.data();
        for album in data.albums.iter_mut().filter(|album| album.id == id) {
            album.stars += 1;
        }
        drop(data);
        self.tell([Topic::Album(id)]);
    }

    #[expect(clippy::unused_async, reason = "it stands for a query")]
    pub async fn rename(&self, id: u32, title: &str) -> Result<(), AppError> {
        if title.trim().is_empty() {
            return Err(AppError::Untitled);
        }
        let mut data = self.data();
        let mut albums = data.albums.iter_mut();
        let album = albums.find(|album| album.id == id);
        album.ok_or(AppError::Missing)?.title = title.trim().into();
        drop(data);
        // All of them are in the order of their titles.
        self.tell([Topic::Album(id), Topic::Albums]);
        Ok(())
    }

    #[expect(clippy::unused_async, reason = "it stands for a query")]
    pub async fn remove(&self, id: u32) {
        self.data().albums.retain(|album| album.id != id);
        self.tell([Topic::Albums]);
    }

    #[expect(clippy::unused_async, reason = "it stands for a query")]
    pub async fn ban(&self, user: &str) -> Result<(), AppError> {
        if user.trim().is_empty() {
            return Err(AppError::Nobody);
        }
        self.data().banned.push(user.trim().to_owned());
        Ok(())
    }

    fn tell(&self, topics: impl IntoIterator<Item = Topic>) {
        self.topics.changed(topics);
        self.changed.send_replace(());
    }

    fn data(&self) -> MutexGuard<'_, Data> {
        self.data.lock().expect("nobody panicked holding it")
    }
}
