//! What the pages are made of. Each part says how to load itself and what it follows; what is inside what is where the
//! templates write them.

use std::time::Duration;

use askamastar::{Address as _, Changes, Live, Part, every, view};
use axum::http::StatusCode;
use axum::response::Result;
use tokio::time::Instant;

use super::db::{Db, Topic};
use super::list::{Count, Price, Step, Task};
use super::{AskPrice, Details, Tick, TickStep};

/// How much is done, on every page.
#[view("todo/progress.html")]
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

/// A task on the list, and its steps.
#[view("todo/task.html")]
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
#[view("todo/step.html")]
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
#[view("todo/quote.html")]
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

/// How long ago the firm said so. Its key is all that it shows, so there is nothing to read.
#[view("todo/ago.html")]
pub struct Ago {
    since: Instant,
}

impl Ago {
    fn minutes(&self) -> u64 {
        self.since.elapsed().as_secs() / 60
    }
}

impl Part for Ago {
    type Key = Instant;
    type Cx = Db;

    fn key(&self) -> Instant {
        self.since
    }

    async fn load(since: Instant, _: &Db) -> Result<Self> {
        Ok(Self { since })
    }

    fn changes(_: Instant, _: &Db) -> Changes {
        every(Duration::from_secs(20))
    }
}

/// The last things that the database was asked, for you to see what a press costs.
#[view("todo/queries.html")]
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
