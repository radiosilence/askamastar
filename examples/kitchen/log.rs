//! What the database was asked, for a page to list.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};

use askamastar::{Changes, Topics};

/// How many of the last queries are remembered.
const REMEMBERED: usize = 1000;

/// What the database was asked, by whoever shares this.
#[derive(Clone, Default)]
pub struct Log {
    asked: Arc<Mutex<Asked>>,
    topics: Topics<()>,
}

#[derive(Default)]
struct Asked {
    /// The latest first.
    last: VecDeque<String>,
    /// How much in all.
    count: usize,
}

impl Log {
    pub fn add(&self, query: String) {
        {
            let mut asked = self.asked();
            asked.last.truncate(REMEMBERED - 1);
            asked.last.push_front(query);
            asked.count += 1;
        }
        self.topics.changed([()]);
    }

    /// How much has been asked.
    pub fn count(&self) -> usize {
        self.asked().count
    }

    /// The last `count` things that were, the latest first.
    pub fn last(&self, count: usize) -> Vec<String> {
        self.asked().last.iter().take(count).cloned().collect()
    }

    /// Says when something is asked.
    pub fn changes(&self) -> Changes {
        self.topics.follow([()])
    }

    fn asked(&self) -> MutexGuard<'_, Asked> {
        self.asked.lock().expect("nobody panicked holding it")
    }
}
