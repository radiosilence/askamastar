//! What is kept of a page between one time that a browser asks for it and the next, a moment later.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use axum::http::header::{AUTHORIZATION, COOKIE};
use axum::http::{HeaderMap, HeaderValue};
use tokio::time::Instant;

mod again;
mod opening;

pub use again::{Left, leave, left};
pub use opening::{Ticket, keep, take};

/// How long it is kept. For whoever asks later, there is nothing.
const WAIT: Duration = Duration::from_secs(10);
/// How many are kept of a kind, and how many bytes they may take. The oldest makes room for the next.
const MOST: usize = 1024;
const ROOM: usize = 32 << 20;

/// What is asked for, and what is said of who asks. What was loaded for them is for nobody else.
#[derive(Clone, PartialEq, Eq)]
pub struct Asked {
    pub address: Arc<str>,
    who: [Vec<HeaderValue>; 2],
}

/// What is kept of a kind, the oldest first.
struct Kept<T> {
    all: VecDeque<One<T>>,
    size: usize,
}

struct One<T> {
    it: T,
    asked: Asked,
    size: usize,
    since: Instant,
}

impl Asked {
    pub fn of(headers: &HeaderMap, address: String) -> Self {
        let said = |name| headers.get_all(name).iter().cloned().collect();
        Self {
            address: address.into(),
            who: [COOKIE, AUTHORIZATION].map(said),
        }
    }
}

impl<T> Kept<T> {
    const fn new() -> Self {
        Self {
            all: VecDeque::new(),
            size: 0,
        }
    }

    /// Keeps something that takes about `size` bytes.
    fn add(&mut self, it: T, asked: Asked, size: usize) {
        self.size += size;
        self.all.push_back(One {
            it,
            asked,
            size,
            since: Instant::now(),
        });
        while self.all.len() > MOST || self.size > ROOM {
            self.drop_oldest();
        }
    }

    fn take(&mut self, is_it: impl Fn(&One<T>) -> bool) -> Option<One<T>> {
        let one = self.all.iter().position(is_it)?;
        let one = self.all.remove(one)?;
        self.size -= one.size;
        Some(one)
    }

    /// Drops what has been kept for as long as anything is.
    fn forget(&mut self) {
        let is_old = |one: &One<T>| one.since.elapsed() >= WAIT;
        while self.all.front().is_some_and(is_old) {
            self.drop_oldest();
        }
    }

    fn drop_oldest(&mut self) {
        if let Some(one) = self.all.pop_front() {
            self.size -= one.size;
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderMap;
    use tokio::time::advance;

    use super::{Asked, Kept, MOST, ROOM, WAIT};

    /// Which are left once some of these sizes were kept one after another, and how many bytes those take.
    fn left(kept: &mut Kept<usize>, sizes: &[usize]) -> (Vec<usize>, usize) {
        for (nth, &size) in sizes.iter().enumerate() {
            kept.add(nth, Asked::of(&HeaderMap::new(), "/".to_owned()), size);
        }
        (kept.all.iter().map(|one| one.it).collect(), kept.size)
    }

    #[test]
    fn the_oldest_make_room() {
        let (many, size) = left(&mut Kept::new(), &vec![2; MOST + 2]);
        assert_eq!((many[0], many.len(), size), (2, MOST, MOST * 2));
        let half = ROOM / 2;
        let large = left(&mut Kept::new(), &[half, half, 1, half]);
        assert_eq!(large, (vec![2, 3], half + 1));
        let larger_than_all = left(&mut Kept::new(), &[1, ROOM + 1]);
        assert_eq!(larger_than_all, (vec![], 0));
    }

    #[test]
    fn what_is_kept_is_taken_once() {
        let mut kept = Kept::new();
        left(&mut kept, &[1, 10, 100]);
        assert!(
            kept.take(|one| one.it == 1)
                .is_some_and(|one| one.size == 10)
        );
        assert!(kept.take(|one| one.it == 1).is_none());
        assert_eq!((kept.all.len(), kept.size), (2, 101));
    }

    #[tokio::test(start_paused = true)]
    async fn what_is_old_is_forgotten() {
        let mut kept = Kept::new();
        left(&mut kept, &[1, 10]);
        advance(WAIT / 2).await;
        left(&mut kept, &[100]);
        advance(WAIT / 2).await;
        kept.forget();
        assert_eq!((kept.all.len(), kept.size), (1, 100));
    }
}
