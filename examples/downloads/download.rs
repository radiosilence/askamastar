//! One download.

use askamastar::{Address as _, Changes, Page, instead, view, watch};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Result;

use super::jobs::{self, Format, Job};
use super::{Act, Choose, Download, Downloads, Jobs, Layout, Remove, What};

#[view("downloads/download.html")]
pub struct Detail {
    layout: Layout,
    job: Job,
}

/// In place of a download that has been removed, or never was.
#[view("downloads/missing.html")]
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

    fn changes(&self, jobs: &State<Jobs>) -> Option<Changes> {
        Some(watch(jobs.changes()))
    }
}
