//! `/downloads/{id}`, one of them: its files, what has happened to it, and what can be done about it.

use askamastar::{
    Address as _, Back, Changes, Page, RouterExt as _, get, instead, post, view, watch,
};
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{Redirect, Result};
use serde::{Deserialize, Serialize};

use super::super::__root::Layout;
use super::super::index::Downloads;
use crate::jobs::{self, Format, Job, Jobs};

pub fn router() -> Router<Jobs> {
    Router::new()
        .page::<Download>()
        .handle(choose)
        .handle(act)
        .handle(remove)
}

#[get("/downloads/{id}")]
pub struct Download {
    id: u32,
}

#[view("downloads/downloads/id/page.html")]
pub struct Detail {
    layout: Layout,
    job: Job,
}

/// In place of a download that has been removed, or never was.
#[view("downloads/downloads/id/missing.html")]
struct Missing {
    layout: Layout,
}

impl Page for Download {
    type Cx = State<Jobs>;
    type View = Detail;

    async fn load(&self, jobs: &State<Jobs>) -> Result<Detail> {
        let layout = Layout::of(jobs).await;
        let Some(job) = jobs.get(self.id).await else {
            return Err(instead(StatusCode::NOT_FOUND, Missing { layout }).into());
        };
        Ok(Detail { layout, job })
    }

    fn changes(&self, jobs: &State<Jobs>) -> Changes {
        watch(jobs.changes())
    }
}

/// An answer to which format it should be.
#[post("/downloads/{id}/format")]
pub struct Choose {
    id: u32,
    format: Format,
}

async fn choose(State(jobs): State<Jobs>, back: Back, Choose { id, format }: Choose) -> Redirect {
    jobs.choose(id, format).await;
    back.or(&Downloads::at())
}

#[post("/downloads/{id}/{what}")]
pub struct Act {
    id: u32,
    what: What,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Cancel,
    Retry,
}

async fn act(State(jobs): State<Jobs>, back: Back, Act { id, what }: Act) -> Redirect {
    match what {
        What::Cancel => jobs.cancel(id).await,
        What::Retry => jobs.retry(id).await,
    }
    back.or(&Downloads::at())
}

#[post("/downloads/{id}/remove")]
struct Remove {
    id: u32,
}

/// Asked for on the download's own page, which is then gone.
async fn remove(State(jobs): State<Jobs>, Remove { id }: Remove) -> Redirect {
    jobs.remove(id).await;
    Downloads::at().redirect()
}
