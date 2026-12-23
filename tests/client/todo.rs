//! A page of the to-do example that somebody has open, and what comes of what is done.

use std::time::Duration;

use axum::Router;
use tokio::time::{Instant, advance};

use crate::client::{Following, ask, send, text};
use crate::example::db::Db;
use crate::example::{self, start};
use crate::sent;

pub struct Open {
    pub db: Db,
    pub address: &'static str,
    app: Router,
    page: Following,
}

/// What a change came to.
#[derive(Clone)]
pub struct Came {
    /// What the database was asked, in alphabetical order.
    pub asked: Vec<String>,
    /// What the page was sent. What the database was asked is on the page too, and is not among it.
    pub sent: Vec<String>,
    /// How long after the change the first of them came.
    pub after: Duration,
}

impl Open {
    /// The page at `address`, of the list that the example begins with.
    pub async fn new(address: &'static str) -> Self {
        let db = Db::default();
        start::fill(&db);
        Self::of(db, address).await
    }

    /// The page at `address` of a list that others may have open too.
    pub async fn of(db: Db, address: &'static str) -> Self {
        let app = example::app(db.clone());
        let page = follow(&app, address).await;
        Self {
            db,
            address,
            app,
            page,
        }
    }

    /// Lets the time go by. A page connects again about once a minute, as this one does at the end of it.
    pub async fn wait(&mut self, time: Duration) {
        advance(time).await;
        self.page = follow(&self.app, self.address).await;
    }

    /// What comes of whatever has just been done, until nothing more does for a second.
    pub async fn comes(&mut self) -> Came {
        let before = self.db.log.count();
        let (began, mut after) = (Instant::now(), None);
        let mut sent = Vec::new();
        while let Some(said) = self.page.next().await {
            let was = sent.len();
            sent.extend(sent::sent(&said).into_iter().filter(|id| id != "queries"));
            if sent.len() > was {
                after.get_or_insert(began.elapsed());
            }
        }
        let mut asked = self.db.log.last(self.db.log.count() - before);
        asked.sort();
        sent.sort();
        Came {
            asked,
            sent,
            after: after.unwrap_or_default(),
        }
    }

    /// Posts `form` from this page.
    pub async fn post(&mut self, action: &str, form: &str) -> Came {
        let from = format!("http://localhost{}", self.address);
        let answer = send(&self.app, action, form, &[("referer", &from)]).await;
        assert_eq!(answer.status(), 303, "{action}");
        self.comes().await
    }
}

async fn follow(app: &Router, address: &str) -> Following {
    let shown = text(ask(app, address, &[]).await).await;
    let mut page = Following::of(app, address, &shown).await;
    while page.next().await.is_some() {}
    page
}
