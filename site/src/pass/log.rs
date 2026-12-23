//! What the database was asked for each visitor. The pages list it, so it is kept as anything else that they show is: a page
//! that is loaded again has it, and one whose stream connects again is as it was.

#[path = "../../../examples/kitchen/log.rs"]
mod example;

use std::collections::HashMap;
use std::hash::{BuildHasher as _, RandomState};
use std::ops::Deref;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Request, State};
use axum::http::HeaderMap;
use axum::http::header::USER_AGENT;
use axum::middleware::Next;
use axum::response::Response;
use tokio::time::Instant;

/// How many visitors are remembered, and for how long after they last asked for anything. An open page asks each minute.
const MOST: usize = 500;
const LONG: Duration = Duration::from_mins(10);

tokio::task_local! {
    /// Set while a page that somebody has already is loaded for its stream to start from.
    static STARTING: ();
}

/// What the database was asked for one visitor.
#[derive(Clone, Default)]
pub struct Log(example::Log);

impl Log {
    /// Lists a query, unless it is for what the page was loaded with a moment ago.
    pub fn add(&self, query: String) {
        if STARTING.try_with(|()| ()).is_err() {
            self.0.add(query);
        }
    }
}

impl Deref for Log {
    type Target = example::Log;

    fn deref(&self) -> &example::Log {
        &self.0
    }
}

/// The visitors, each by a number made of the address that they come from and the browser that they have. Neither is kept.
/// Two people with the same browser at one address have one list.
#[derive(Clone, Default)]
pub struct Visitors {
    visits: Arc<Mutex<HashMap<u64, Visit>>>,
    numbers: RandomState,
}

struct Visit {
    log: Log,
    last: Instant,
}

impl Visitors {
    fn log_of(&self, headers: &HeaderMap) -> Log {
        // The proxy adds the address that it was asked from after whatever it was sent.
        let from = headers.get_all("x-forwarded-for").iter().next_back();
        let from = from.and_then(|from| from.as_bytes().rsplit(|byte| *byte == b',').next());
        let from = from.map(<[u8]>::trim_ascii);
        let who = self.numbers.hash_one((from, headers.get(USER_AGENT)));

        let last = Instant::now();
        let mut visits = self.visits.lock().expect("nobody panicked holding it");
        visits.retain(|_, visit| last - visit.last < LONG);
        if visits.len() == MOST && !visits.contains_key(&who) {
            let longest_ago = visits.iter().min_by_key(|(_, visit)| visit.last);
            if let Some(gone) = longest_ago.map(|(who, _)| *who) {
                visits.remove(&gone);
            }
        }
        let log = Log::default();
        let visit = visits.entry(who).or_insert(Visit { log, last });
        visit.last = last;
        visit.log.clone()
    }
}

/// Around whatever shows the kitchen: gives each request its visitor's log.
pub async fn recognise(
    State(visitors): State<Visitors>,
    mut request: Request,
    next: Next,
) -> Response {
    let log = visitors.log_of(request.headers());
    let is_starting = request.headers().contains_key("last-event-id");
    request.extensions_mut().insert(log);
    let answer = next.run(request);
    if is_starting {
        STARTING.scope((), answer).await
    } else {
        answer.await
    }
}

#[cfg(test)]
mod tests {
    use tokio::time::advance;

    use super::*;

    fn from(address: &str) -> HeaderMap {
        let address = address.parse().unwrap();
        HeaderMap::from_iter([("x-forwarded-for".parse().unwrap(), address)])
    }

    #[tokio::test(start_paused = true)]
    async fn a_visitor_is_known_by_the_address_that_the_proxy_adds() {
        let visitors = Visitors::default();
        visitors.log_of(&from("10.0.0.1")).add("dish 2".to_owned());
        assert_eq!(visitors.log_of(&from("10.0.0.2, 10.0.0.1")).count(), 1);
        assert_eq!(visitors.log_of(&from("10.0.0.1, 10.0.0.2")).count(), 0);
        advance(LONG / 2).await;
        assert_eq!(visitors.log_of(&from("10.0.0.1")).count(), 1);
        advance(LONG / 2).await;
        assert_eq!(visitors.log_of(&from("10.0.0.1")).count(), 1);
        advance(LONG).await;
        assert_eq!(visitors.log_of(&from("10.0.0.1")).count(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn only_so_many_are_remembered() {
        let visitors = Visitors::default();
        for number in 0..=MOST {
            let address = format!("10.0.{}.{}", number / 256, number % 256);
            visitors.log_of(&from(&address)).add("dish 2".to_owned());
            advance(Duration::from_millis(1)).await;
        }
        assert_eq!(visitors.visits.lock().unwrap().len(), MOST);
        assert_eq!(visitors.log_of(&from("10.0.0.1")).count(), 1);
        assert_eq!(visitors.log_of(&from("10.0.0.0")).count(), 0);
    }
}
