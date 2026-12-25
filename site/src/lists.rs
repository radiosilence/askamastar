//! The lists that there are. What a stranger types is on one, so there is one for each visitor, which every window that they
//! have open shares.

#[path = "../../examples/todo/main.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
pub mod todo;

use std::collections::HashMap;
use std::hash::{BuildHasher as _, RandomState};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use askamastar::RouterExt as _;
use axum::Router;
use axum::http::HeaderMap;
use tokio::time::Instant;

use crate::routes::__root::missing;
use crate::routes::list::{WHOLE, WINDOW};
use crate::visitor::Visitor;

/// How many lists there are at once, and how many of them for one address, which may be a whole office's.
const MOST: usize = 500;
const EACH: usize = 50;

/// For how long a list is kept after its visitor last looked at it. A page that is open asks each minute, but not in a tab
/// that is behind another.
const LONG: Duration = Duration::from_hours(1);

/// How much can be put on one.
const ROOM: usize = 100;

#[derive(Clone, Default)]
pub struct Lists {
    visits: Arc<Mutex<HashMap<Visitor, Visit>>>,
    numbers: RandomState,
}

struct Visit {
    app: Router,
    /// A number made of the address that its visitor comes from, which is not kept.
    from: u64,
    added: usize,
    last: Instant,
}

impl Visit {
    fn new(from: u64) -> Self {
        let db = todo::db::Db::default();
        todo::start::fill(&db);
        todo::firm::ask(&db);
        let whole = todo::app(db.clone()).under(WHOLE);
        let window = todo::app(db).under(WINDOW);
        Self {
            app: whole.merge(window).fallback(missing),
            from,
            added: 0,
            last: Instant::now(),
        }
    }
}

impl Lists {
    /// The application over the list of `who`, and whether that is full.
    pub fn of(&self, who: Visitor, headers: &HeaderMap) -> (Router, bool) {
        // The proxy adds the address that it was asked from after whatever it was sent.
        let from = headers.get_all("x-forwarded-for").iter().next_back();
        let from = from.and_then(|from| from.as_bytes().rsplit(|byte| *byte == b',').next());
        let from = self.numbers.hash_one(from.map(<[u8]>::trim_ascii));

        let now = Instant::now();
        let mut visits = self.visits();
        visits.retain(|_, visit| now - visit.last < LONG);
        if !visits.contains_key(&who) {
            make_room(&mut visits, from);
        }
        let visit = visits.entry(who).or_insert_with(|| Visit::new(from));
        visit.last = now;
        (visit.app.clone(), visit.added >= ROOM)
    }

    /// Something was put on the list of `who`.
    pub fn grew(&self, who: Visitor) {
        if let Some(visit) = self.visits().get_mut(&who) {
            visit.added += 1;
        }
    }

    fn visits(&self) -> MutexGuard<'_, HashMap<Visitor, Visit>> {
        self.visits.lock().expect("nobody panicked holding it")
    }
}

/// Lets the list go that was looked at longest ago, if there is no room for one more. An address that has as many as it may
/// loses one of its own.
fn make_room(visits: &mut HashMap<Visitor, Visit>, from: u64) {
    let has_its_share = visits.values().filter(|visit| visit.from == from).count() >= EACH;
    if !has_its_share && visits.len() < MOST {
        return;
    }
    let may_go = |visit: &Visit| !has_its_share || visit.from == from;
    let longest_ago = visits.iter().filter(|(_, visit)| may_go(visit));
    let longest_ago = longest_ago.min_by_key(|(_, visit)| visit.last);
    if let Some(who) = longest_ago.map(|(who, _)| *who) {
        visits.remove(&who);
    }
}

#[cfg(test)]
mod tests {
    use tokio::time::advance;

    use super::*;

    /// The lists of so many visitors, each from an address that `address` gives them, who come one after another.
    async fn visited(by: usize, address: impl Fn(usize) -> String) -> Lists {
        let lists = Lists::default();
        for number in 0..by {
            lists.shown_to(number, &address(number));
            advance(Duration::from_millis(1)).await;
        }
        lists
    }

    impl Lists {
        fn shown_to(&self, number: usize, address: &str) {
            let from = ("x-forwarded-for".parse().unwrap(), address.parse().unwrap());
            let (_, is_full) = self.of(
                Visitor::number(number as u64),
                &HeaderMap::from_iter([from]),
            );
            assert!(!is_full);
        }

        fn has(&self, number: usize) -> bool {
            let who = Visitor::number(number as u64);
            self.visits().contains_key(&who)
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_list_is_kept_for_a_while_after_it_was_last_looked_at() {
        let lists = visited(2, |_| "10.0.0.1".to_owned()).await;
        advance(LONG / 2).await;
        lists.shown_to(1, "10.0.0.1");
        advance(LONG / 2).await;
        lists.shown_to(2, "10.0.0.1");
        assert!(!lists.has(0) && lists.has(1));
    }

    #[tokio::test(start_paused = true)]
    async fn the_list_looked_at_longest_ago_goes_first() {
        let lists = visited(MOST + 1, |number| {
            format!("10.0.{}.{}", number / 256, number % 256)
        });
        let lists = lists.await;
        assert_eq!(lists.visits().len(), MOST);
        assert!(!lists.has(0) && lists.has(1));
    }

    #[tokio::test(start_paused = true)]
    async fn an_address_with_many_visitors_loses_a_list_of_its_own() {
        // The first is somebody else, and what an address says of itself before the proxy does is not believed.
        let address = |number| match number {
            0 => "10.0.0.2".to_owned(),
            _ => format!("10.0.1.{number}, 10.0.0.1"),
        };
        let lists = visited(EACH + 2, address).await;
        assert_eq!(lists.visits().len(), EACH + 1);
        assert!(lists.has(0) && !lists.has(1) && lists.has(2));
    }
}
