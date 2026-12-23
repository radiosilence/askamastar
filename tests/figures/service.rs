//! What is done to the to-do list for the figures to be of: every task, question and answer in them is from here.

use crate::example::list::Section;
use crate::open::{Came, Open};
use crate::scene::{Moment, Press, Scene};

/// What somebody does to the list that the example begins with.
pub struct Done {
    pub tick_step: Moment,
    pub tick_task: Moment,
    pub rename: Moment,
    pub add: Moment,
    pub ask_price: Moment,
}

async fn scene(list: &Open) -> Scene {
    let tasks = list.db.list(false, None).await;
    Scene { tasks }
}

async fn moment(list: &mut Open, action: &str, form: &str) -> Moment {
    let before = scene(list).await;
    let came = list.post(action, form).await;
    since(list, before, came).await
}

async fn since(list: &Open, before: Scene, Came { asked, sent, .. }: Came) -> Moment {
    let now = scene(list).await;
    Moment {
        before,
        now,
        asked,
        sent,
    }
}

/// Each to the list as it was at first.
pub async fn done() -> Done {
    let alone = async |action, form| moment(&mut Open::new("/").await, action, form).await;
    Done {
        tick_step: alone("/steps/2/tick", "done=true").await,
        tick_task: alone("/tasks/7/tick", "done=true").await,
        rename: alone("/tasks/7", "title=Wrap+the+plates&who=Nell").await,
        add: alone("/sections/kitchen/tasks", "title=Label+the+boxes").await,
        ask_price: alone("/price", "").await,
    }
}

/// A step is ticked while one window has the list and another the page of its task.
pub async fn press() -> Press {
    let mut list = Open::new("/").await;
    let mut task = Open::of(list.db.clone(), "/tasks/3").await;
    list.db.tick_step(2, true);
    let (list, task) = tokio::join!(list.comes(), task.comes());
    Press {
        asked: list.asked,
        list: list.sent,
        task: task.sent,
    }
}

/// A task is taken off the list, a step of another is ticked and a third is added, all at once.
pub async fn difference() -> Moment {
    let mut list = Open::new("/").await;
    let before = scene(&list).await;
    list.db.remove(1);
    list.db.tick_step(2, true);
    list.db.add(Section::Before, "Label the boxes", None);
    let came = list.comes().await;
    since(&list, before, came).await
}
