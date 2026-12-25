//! `/`, the list. `index/-actions.rs` is what can be done on it, and `index/-parts.rs` what it is made of.

use askamastar::{Address as _, Changes, Live, Page, Part as _, get, view};
use axum::extract::State;
use axum::response::Result;

use super::_actions::Add;
use super::_parts::{Quote, TaskRow};
use crate::db::{Db, Topic};
use crate::list::{Person, Section};
use crate::routes::__root::{LONGEST, Layout};

/// The list, or what of it is asked for.
#[get("/")]
pub struct List {
    /// Only what is not done.
    left: bool,
    /// Only what this one does.
    pub whose: Option<Person>,
}

#[view("todo/index/page.html")]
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
