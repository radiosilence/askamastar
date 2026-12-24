//! What runs as several processes: a page of what is in a queue, which all of them read from the same place.

use std::hash::Hash;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use askamastar::{Changes, Page, RouterExt as _, Topics, get, view};
use axum::Router;
use axum::extract::State;
use axum::response::Result;
use serde::Serialize;

use crate::client::{Following, ask, text};

#[derive(Hash, Serialize)]
pub enum Topic {
    Queue,
    Job(u32),
}

/// What all of them share.
#[derive(Clone, Default)]
pub struct Data(Arc<[AtomicU32; 2]>);

/// One of them.
#[derive(Clone)]
pub struct Process {
    data: Data,
    pub topics: Topics<Topic>,
}

#[get("/{job}")]
struct Job {
    job: u32,
}

#[view("shared.html")]
struct JobView {
    job: u32,
    done: u32,
}

impl Page for Job {
    type Cx = State<Process>;
    type View = JobView;

    async fn load(&self, at: &State<Process>) -> Result<JobView> {
        let job = self.job;
        let done = at.data.0[job as usize].load(Relaxed);
        Ok(JobView { job, done })
    }

    fn changes(&self, at: &State<Process>) -> Changes {
        at.topics.follow([Topic::Queue, Topic::Job(self.job)])
    }
}

impl Process {
    pub fn new(data: &Data, topics: Topics<Topic>) -> Self {
        let data = data.clone();
        Self { data, topics }
    }

    /// Does some more of a job, and tells of it.
    pub fn work(&self, job: u32) {
        self.data.0[job as usize].fetch_add(1, Relaxed);
        self.topics.changed([Topic::Job(job)]);
    }

    /// The page of a job, as this one shows it.
    pub async fn show(&self, job: u32) -> Shown {
        let app = Router::new().page::<Job>().with_state(self.clone());
        let address = format!("/{job}");
        let page = text(ask(&app, &address, &[]).await).await;
        Shown { app, address, page }
    }

    /// The same, open.
    pub async fn open(&self, job: u32) -> Following {
        self.show(job).await.follow().await
    }
}

/// A page whose stream is yet to be opened.
pub struct Shown {
    app: Router,
    address: String,
    page: String,
}

impl Shown {
    pub async fn follow(&self) -> Following {
        Following::of(&self.app, &self.address, &self.page).await
    }
}
