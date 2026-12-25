//! `/`, the list: what needs an answer, what is under way, and what is done with.

use askamastar::{Address as _, Changes, Page, RouterExt as _, get, post, view, watch};
use axum::Router;
use axum::extract::State;
use axum::response::{Redirect, Result};

use super::__root::Layout;
use super::downloads::id::{Act, Choose, Download, What};
use crate::jobs::{self, Format, Job, Jobs, Problem};

pub fn router() -> Router<Jobs> {
    Router::new().page::<Downloads>().handle(add)
}

/// Every download, by what it needs.
#[get("/")]
pub struct Downloads {
    /// Narrows the finished ones.
    q: String,
    #[default(1)]
    page: usize,
    /// A link that was not added, for the page to say why.
    refused: String,
}

const PAGE: usize = 8;

#[view("downloads/index/page.html")]
pub struct List {
    layout: Layout,
    at: Downloads,
    problem: Option<Problem>,
    attention: Vec<Job>,
    under_way: Vec<Job>,
    settled: Vec<Job>,
    more: bool,
    /// Some are settled, whether or not the search finds them.
    any_settled: bool,
}

impl Page for Downloads {
    type Cx = State<Jobs>;
    type View = List;

    async fn load(&self, jobs: &State<Jobs>) -> Result<List> {
        let (mut attention, mut under_way, mut settled) = (Vec::new(), Vec::new(), Vec::new());
        for job in jobs.all().await {
            match job.state {
                jobs::State::Choosing | jobs::State::Failed => attention.push(job),
                jobs::State::Waiting | jobs::State::Running => under_way.push(job),
                jobs::State::Cancelled | jobs::State::Done => settled.push(job),
            }
        }
        let any_settled = !settled.is_empty();
        let q = self.q.trim().to_lowercase();
        settled.retain(|job| job.name.to_lowercase().contains(&q));
        settled.reverse();
        let before = self.page.saturating_sub(1).saturating_mul(PAGE);
        Ok(List {
            layout: Layout::of(jobs).await,
            at: self.clone(),
            problem: match self.refused.as_str() {
                "" => None,
                link => jobs.problem(link).await,
            },
            attention,
            under_way,
            more: settled.len() > before.saturating_add(PAGE),
            settled: settled.into_iter().skip(before).take(PAGE).collect(),
            any_settled,
        })
    }

    fn changes(&self, jobs: &State<Jobs>) -> Changes {
        watch(jobs.changes())
    }
}

#[post("/downloads")]
struct Add {
    link: String,
}

/// A link that cannot be added goes back in the address, so the page that explains it can be reloaded like any other.
async fn add(State(jobs): State<Jobs>, Add { link }: Add) -> Redirect {
    match jobs.add(&link).await {
        Ok(_) => Downloads::at().redirect(),
        Err(_) => Downloads::at().refused(link).redirect(),
    }
}
