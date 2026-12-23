//! The example, `examples/todo`, as it is. What a stranger types is on it, so there is one for each visitor, which every
//! window that they have open shares.

#[path = "../../examples/todo/main.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod todo;

use std::collections::HashMap;
use std::hash::{BuildHasher as _, RandomState};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use askamastar::{Address as _, RouterExt as _};
use axum::Router;
use axum::extract::{Request, State};
use axum::http::header::{CONTENT_SECURITY_POLICY, USER_AGENT};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse as _, Response};
use axum::routing::any;
use tokio::time::Instant;
use tower::ServiceExt as _;
use tower_http::limit::RequestBodyLimitLayer;

use crate::pages::{Story, missing};
use crate::policy;

/// Where a list is with the site around it, and where the same one is by itself, for a frame in another page.
pub const WHOLE: &str = "/list";
pub const WINDOW: &str = "/window";

/// How many lists there are at once, and for how long one is kept after its visitor last asked for anything. A page that is
/// open asks each minute.
const MOST: usize = 500;
const LONG: Duration = Duration::from_mins(10);

/// How much can be put on one, and how much a form may say.
const ROOM: usize = 100;
const FORM: usize = 1024;

/// Whether the page being drawn is for a frame.
pub fn is_in_a_window() -> bool {
    // Every address begins with where the application is.
    Story::at().to_string().starts_with(WINDOW)
}

/// Each list, by a number made of the address that its visitor comes from and the browser that they have. Neither is kept.
/// Two people with the same browser at one address have one list.
#[derive(Clone, Default)]
struct Lists {
    visits: Arc<Mutex<HashMap<u64, Visit>>>,
    numbers: RandomState,
}

struct Visit {
    app: Router,
    added: usize,
    last: Instant,
}

impl Visit {
    fn new() -> Self {
        let db = todo::db::Db::default();
        todo::start::fill(&db);
        todo::firm::ask(&db);
        let whole = todo::app(db.clone()).under(WHOLE);
        let window = todo::app(db).under(WINDOW);
        Self {
            app: whole.merge(window).fallback(missing),
            added: 0,
            last: Instant::now(),
        }
    }
}

impl Lists {
    /// The application over the list of whoever sends this, unless it `adds` to one that is full.
    fn of(&self, headers: &HeaderMap, adds: bool) -> Option<Router> {
        // The proxy adds the address that it was asked from after whatever it was sent.
        let from = headers.get_all("x-forwarded-for").iter().next_back();
        let from = from.and_then(|from| from.as_bytes().rsplit(|byte| *byte == b',').next());
        let from = from.map(<[u8]>::trim_ascii);
        let who = self.numbers.hash_one((from, headers.get(USER_AGENT)));

        let now = Instant::now();
        let mut visits = self.visits.lock().expect("nobody panicked holding it");
        visits.retain(|_, visit| now - visit.last < LONG);
        if visits.len() == MOST && !visits.contains_key(&who) {
            let longest_ago = visits.iter().min_by_key(|(_, visit)| visit.last);
            if let Some(gone) = longest_ago.map(|(who, _)| *who) {
                visits.remove(&gone);
            }
        }
        let visit = visits.entry(who).or_insert_with(Visit::new);
        visit.last = now;
        visit.added += usize::from(adds);
        (visit.added <= ROOM).then(|| visit.app.clone())
    }
}

async fn theirs(State(lists): State<Lists>, request: Request) -> Response {
    let path = request.uri().path();
    let is_in_a_window = path.starts_with(WINDOW);
    let is_to = |list| path.ends_with(list);
    let adds = request.method() == Method::POST && ["/tasks", "/steps"].into_iter().any(is_to);
    let Some(app) = lists.of(request.headers(), adds) else {
        return (StatusCode::CONFLICT, "This list is full.").into_response();
    };
    let Ok(mut answer) = app.oneshot(request).await;
    if is_in_a_window {
        let policy = policy().allow("frame-ancestors", "'self'").header_value();
        answer.headers_mut().insert(CONTENT_SECURITY_POLICY, policy);
    }
    answer
}

pub fn router() -> Router {
    let theirs = any(theirs).layer(RequestBodyLimitLayer::new(FORM));
    let at = |path: &str| {
        Router::new()
            .route(path, theirs.clone())
            .route(&format!("{path}/"), theirs.clone())
            .route(&format!("{path}/{{*rest}}"), theirs.clone())
    };
    at(WHOLE).merge(at(WINDOW)).with_state(Lists::default())
}

#[cfg(test)]
mod tests {
    use tokio::time::advance;

    use super::*;

    fn from(address: &str) -> HeaderMap {
        let address = address.parse().unwrap();
        HeaderMap::from_iter([("x-forwarded-for".parse().unwrap(), address)])
    }

    impl Lists {
        /// How much was added to the list of whoever asks from `address`.
        fn added(&self, address: &str) -> usize {
            self.of(&from(address), false);
            let visits = self.visits.lock().unwrap();
            let last = visits.values().max_by_key(|visit| visit.last);
            last.unwrap().added
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_visitor_is_known_by_the_address_that_the_proxy_adds() {
        let lists = Lists::default();
        lists.of(&from("10.0.0.1"), true);
        for (address, added) in [
            ("10.0.0.2, 10.0.0.1", 1),
            ("10.0.0.1, 10.0.0.2", 0),
            ("10.0.0.1", 1),
        ] {
            advance(LONG / 3).await;
            assert_eq!(lists.added(address), added, "{address}");
        }
        advance(LONG).await;
        assert_eq!(lists.added("10.0.0.1"), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn only_so_many_lists_are_kept() {
        let lists = Lists::default();
        for number in 0..=MOST {
            let address = format!("10.0.{}.{}", number / 256, number % 256);
            lists.of(&from(&address), true);
            advance(Duration::from_millis(1)).await;
        }
        assert_eq!(lists.visits.lock().unwrap().len(), MOST);
        assert_eq!(lists.added("10.0.0.1"), 1);
        advance(Duration::from_millis(1)).await;
        assert_eq!(lists.added("10.0.0.0"), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn only_so_much_is_put_on_one() {
        let lists = Lists::default();
        let one = from("10.0.0.1");
        assert!((0..ROOM).all(|_| lists.of(&one, true).is_some()));
        assert!(lists.of(&one, true).is_none());
        assert!(lists.of(&from("10.0.0.2"), true).is_some());
    }
}
