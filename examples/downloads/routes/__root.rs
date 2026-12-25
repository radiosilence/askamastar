//! What every page has around it.

use crate::jobs::{Jobs, Overall};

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
