//! `/tasks/{id}`, one task, and all that is done to it. It is little enough to be in one file.

use askamastar::{
    Address as _, Back, Changes, Live, Page, RouterExt as _, get, instead, post, view,
};
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{Redirect, Result};

use super::super::__root::{LONGEST, Layout, Refusal, title};
use super::super::index::_parts::StepRow;
use super::super::index::List;
use crate::db::{Db, Topic};
use crate::list::{Person, Task};

pub fn router() -> Router<Db> {
    Router::new()
        .page::<Details>()
        .handle(tick)
        .handle(add_step)
        .handle(edit)
        .handle(remove)
}

/// One task, to be changed.
#[get("/tasks/{id}")]
pub struct Details {
    id: u32,
}

#[view("todo/tasks/id/page.html")]
pub struct DetailsView {
    layout: Layout,
    task: Task,
    steps: Vec<Live<StepRow>>,
}

/// What there is in place of a task that has been taken off the list.
#[view("todo/tasks/id/gone.html")]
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

#[post("/tasks/{id}/tick")]
pub struct Tick {
    id: u32,
    done: bool,
}

async fn tick(State(db): State<Db>, back: Back, Tick { id, done }: Tick) -> Redirect {
    db.tick(id, done);
    back.or(&List::at())
}

#[post("/tasks/{id}/steps")]
struct AddStep {
    id: u32,
    title: String,
}

async fn add_step(State(db): State<Db>, form: AddStep) -> Result<Redirect, Refusal> {
    db.add_step(form.id, title(&form.title)?);
    Ok(Details::at(form.id).redirect())
}

#[post("/tasks/{id}")]
struct Edit {
    id: u32,
    title: String,
    who: Option<Person>,
}

async fn edit(State(db): State<Db>, form: Edit) -> Result<Redirect, Refusal> {
    db.edit(form.id, title(&form.title)?, form.who);
    Ok(List::at().redirect())
}

#[post("/tasks/{id}/remove")]
struct Remove {
    id: u32,
}

async fn remove(State(db): State<Db>, Remove { id }: Remove) -> Redirect {
    db.remove(id);
    List::at().redirect()
}
