//! What there is to see on the list at one moment, and what a change to it came to.

use crate::example::list::{Count, Task};

#[derive(Clone)]
pub struct Scene {
    pub tasks: Vec<Task>,
}

impl Scene {
    pub fn count(&self) -> Count {
        Count::of(&self.tasks)
    }

    pub fn task(&self, id: u32) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }
}

/// One thing that is done: what there was, what there is, and for a window that has the list open, what was asked of the
/// database for it and what it was sent.
#[derive(Clone)]
pub struct Moment {
    pub before: Scene,
    pub now: Scene,
    pub asked: Vec<String>,
    pub sent: Vec<String>,
}

/// One tick that two windows were sent something for.
pub struct Press {
    /// Of the database, for both of them.
    pub asked: Vec<String>,
    /// To the window that has the list.
    pub list: Vec<String>,
    /// To the one that has the page of the task.
    pub task: Vec<String>,
}
