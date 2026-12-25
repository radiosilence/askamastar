//! What every page has around it, and what every form is held to.

use askamastar::{Changes, Live, Part, view};
use axum::http::StatusCode;
use axum::response::Result;

use crate::db::{Db, Topic};
use crate::list::Count;

/// What a page is loaded from.
pub type Context = Db;

pub struct Layout {
    pub progress: Live<Progress>,
    pub queries: Live<Queries>,
}

impl Layout {
    pub async fn of(db: &Db) -> Result<Self> {
        let (progress, queries) = tokio::join!(Progress::live((), db), Queries::live((), db));
        Ok(Self {
            progress: progress?,
            queries: queries?,
        })
    }
}

/// How much is done, on every page.
#[view("todo/__root/progress.html")]
pub struct Progress {
    count: Count,
}

impl Part for Progress {
    type Key = ();
    type Cx = Db;

    fn key(&self) {}

    async fn load((): (), db: &Db) -> Result<Self> {
        let count = db.count().await;
        Ok(Self { count })
    }

    fn changes((): (), db: &Db) -> Changes {
        db.topics.follow([Topic::Done])
    }
}

/// The last things that the database was asked, for you to see what a press costs.
#[view("todo/__root/queries.html")]
pub struct Queries {
    count: usize,
    last: Vec<String>,
}

impl Part for Queries {
    type Key = ();
    type Cx = Db;

    fn key(&self) {}

    async fn load((): (), db: &Db) -> Result<Self> {
        Ok(Self {
            count: db.log.count(),
            last: db.log.last(16),
        })
    }

    fn changes((): (), db: &Db) -> Changes {
        db.log.changes()
    }
}

pub type Refusal = (StatusCode, &'static str);

/// How many letters a title may have. The browser is told as well, but anything can be sent.
pub const LONGEST: usize = 80;

/// What somebody typed, if it says anything and everybody's page has room for it.
pub fn title(typed: &str) -> Result<&str, Refusal> {
    let title = typed.trim();
    if title.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Say what has to be done."));
    }
    if title.chars().count() > LONGEST {
        return Err((StatusCode::BAD_REQUEST, "Say it in 80 letters or fewer."));
    }
    Ok(title)
}
