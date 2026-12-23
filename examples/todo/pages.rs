//! The two pages, and what both have around them.

use askamastar::{Address as _, Changes, Live, Page, Part as _, instead, view};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Result;

use super::db::{Db, Topic};
use super::list::{Person, Section, Task};
use super::parts::{Progress, Queries, Quote, StepRow, TaskRow};
use super::{Add, AddStep, Details, Edit, LONGEST, List, Remove};

pub struct Layout {
    progress: Live<Progress>,
    queries: Live<Queries>,
}

impl Layout {
    async fn of(db: &Db) -> Result<Self> {
        let (progress, queries) = tokio::join!(Progress::live((), db), Queries::live((), db));
        Ok(Self {
            progress: progress?,
            queries: queries?,
        })
    }
}

#[view("todo/list.html")]
pub struct ListView {
    layout: Layout,
    at: List,
    quote: Live<Quote>,
    sections: [(Section, Vec<Live<TaskRow>>); 3],
}

impl Page for List {
    type Cx = State<Db>;
    type View = ListView;

    async fn load(&self, db: &State<Db>) -> Result<ListView> {
        let (layout, quote, tasks) = tokio::join!(
            Layout::of(db),
            Quote::live((), db),
            db.list(self.left, self.whose),
        );
        let rows_in = |section| {
            let tasks = tasks.iter().filter(|task| task.section == section);
            let rows = tasks.map(|task| TaskRow::of(task.clone(), db).into_live(db));
            (section, rows.collect())
        };
        Ok(ListView {
            layout: layout?,
            at: self.clone(),
            quote: quote?,
            sections: Section::ALL.map(rows_in),
        })
    }

    /// A list of what is left changes as a task is done, and one person's as a task is given to somebody.
    fn changes(&self, db: &State<Db>) -> Changes {
        let left = self.left.then_some(Topic::Done);
        let whose = self.whose.map(|_| Topic::Whose);
        let topics = [Topic::List].into_iter().chain(left).chain(whose);
        db.topics.follow(topics)
    }
}

#[view("todo/details.html")]
pub struct DetailsView {
    layout: Layout,
    task: Task,
    steps: Vec<Live<StepRow>>,
}

/// What there is in place of a task that has been taken off the list.
#[view("todo/gone.html")]
struct Gone {
    layout: Layout,
}

impl Page for Details {
    type Cx = State<Db>;
    type View = DetailsView;

    async fn load(&self, db: &State<Db>) -> Result<DetailsView> {
        let (layout, task) = tokio::join!(Layout::of(db), db.task(self.id));
        let layout = layout?;
        let Some(task) = task else {
            return Err(instead(StatusCode::NOT_FOUND, Gone { layout }).into());
        };
        let steps = StepRow::all_of(&task, db);
        Ok(DetailsView {
            layout,
            task,
            steps,
        })
    }

    fn changes(&self, db: &State<Db>) -> Changes {
        db.topics.follow([Topic::Task(self.id)])
    }
}
