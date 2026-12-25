//! What the list is made of. Each part says how to load itself and what it follows; what is inside what is where the
//! templates write them.

use std::time::Duration;

use askamastar::{Address as _, Changes, Live, Part, every, view};
use axum::http::StatusCode;
use axum::response::Result;
use tokio::time::Instant;

use super::_actions::{AskPrice, TickStep};
use crate::db::{Db, Topic};
use crate::list::{Price, Step, Task};
use crate::routes::tasks::id::{Details, Tick};

/// A task on the list, and its steps.
#[view("todo/index/task.html")]
pub struct TaskRow {
    task: Task,
    steps: Vec<Live<StepRow>>,
}

impl TaskRow {
    pub fn of(task: Task, db: &Db) -> Self {
        let steps = StepRow::all_of(&task, db);
        Self { task, steps }
    }
}

impl Part for TaskRow {
    type Key = u32;
    type Cx = Db;

    fn key(&self) -> u32 {
        self.task.id
    }

    async fn load(id: u32, db: &Db) -> Result<Self> {
        let task = db.task(id).await.ok_or(StatusCode::NOT_FOUND)?;
        Ok(Self::of(task, db))
    }

    fn changes(id: u32, db: &Db) -> Changes {
        db.topics.follow([Topic::Task(id)])
    }
}

/// A step, in the list and on the page of its task.
#[view("todo/index/step.html")]
pub struct StepRow {
    step: Step,
}

impl StepRow {
    /// A task is read with its steps, so they are made from that.
    pub fn all_of(task: &Task, db: &Db) -> Vec<Live<Self>> {
        let steps = task.steps.iter().cloned();
        steps.map(|step| Self { step }.into_live(db)).collect()
    }
}

impl Part for StepRow {
    type Key = u32;
    type Cx = Db;

    fn key(&self) -> u32 {
        self.step.id
    }

    async fn load(id: u32, db: &Db) -> Result<Self> {
        let step = db.step(id).await.ok_or(StatusCode::NOT_FOUND)?;
        Ok(Self { step })
    }

    fn changes(id: u32, db: &Db) -> Changes {
        db.topics.follow([Topic::Step(id)])
    }
}

/// What the removal firm asks for, once they have said.
#[view("todo/index/quote.html")]
pub struct Quote {
    price: Price,
    ago: Option<Live<Ago>>,
}

impl Part for Quote {
    type Key = ();
    type Cx = Db;

    fn key(&self) {}

    async fn load((): (), db: &Db) -> Result<Self> {
        let price = db.price().await;
        let ago = match price {
            Price::Pounds(_, since) => Some(Ago::live(since, db).await?),
            Price::Unknown | Price::Asked => None,
        };
        Ok(Self { price, ago })
    }

    fn changes((): (), db: &Db) -> Changes {
        db.topics.follow([Topic::Price])
    }
}

/// How long ago the firm said so. Its key is when that was, and what it loads is the time since.
#[view("todo/index/ago.html")]
pub struct Ago {
    since: Instant,
    minutes: u64,
}

impl Part for Ago {
    type Key = Instant;
    type Cx = Db;

    fn key(&self) -> Instant {
        self.since
    }

    async fn load(since: Instant, _: &Db) -> Result<Self> {
        let minutes = since.elapsed().as_secs() / 60;
        Ok(Self { since, minutes })
    }

    fn changes(_: Instant, _: &Db) -> Changes {
        every(Duration::from_secs(20))
    }
}
