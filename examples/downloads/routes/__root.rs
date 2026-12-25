//! What every page has around it.

use crate::jobs::{Jobs, Overall};

/// What a page is loaded from.
pub type Context = Jobs;

pub struct Layout {
    pub overall: Overall,
}

impl Layout {
    pub async fn of(jobs: &Jobs) -> Self {
        Self {
            overall: jobs.overall().await,
        }
    }
}
