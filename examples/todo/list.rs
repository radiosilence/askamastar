//! What is on the list: tasks in three sections, with steps in some of them.

use std::fmt::{self, Display};

use serde::{Deserialize, Serialize};
use tokio::time::Instant;

#[derive(Clone)]
pub struct Task {
    pub id: u32,
    pub section: Section,
    pub title: String,
    pub who: Option<Person>,
    pub done: bool,
    pub steps: Vec<Step>,
}

#[derive(Clone)]
pub struct Step {
    pub id: u32,
    pub title: String,
    pub done: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Section {
    Before,
    Kitchen,
    Day,
}

/// The household.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Person {
    Nell,
    Idris,
}

/// How many tasks are done, of how many.
#[derive(Clone, Copy)]
pub struct Count {
    pub done: usize,
    pub of: usize,
}

/// What the removal firm asks for the move.
#[derive(Clone, Copy, Default)]
pub enum Price {
    #[default]
    Unknown,
    /// They have been asked, and have not said.
    Asked,
    Pounds(u32, Instant),
}

impl Count {
    pub fn of(tasks: &[Task]) -> Self {
        Self {
            done: tasks.iter().filter(|task| task.done).count(),
            of: tasks.len(),
        }
    }
}

impl Price {
    pub fn is_awaited(self) -> bool {
        matches!(self, Self::Asked)
    }
}

impl Section {
    pub const ALL: [Self; 3] = [Self::Before, Self::Kitchen, Self::Day];
}

impl Person {
    pub const ALL: [Self; 2] = [Self::Nell, Self::Idris];
}

impl Display for Section {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Before => "Before the day",
            Self::Kitchen => "The kitchen",
            Self::Day => "On the day",
        })
    }
}

impl Display for Person {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Nell => "Nell",
            Self::Idris => "Idris",
        })
    }
}
