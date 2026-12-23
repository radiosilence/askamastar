//! Pages that were just loaded, each kept for the stream that a browser opens as soon as it shows it. All that is on a page
//! would otherwise be loaded twice: to show it, and to find what has changed since.

use std::collections::VecDeque;
use std::fmt::{self, Display, Formatter};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::header::{AUTHORIZATION, COOKIE};
use axum::http::{HeaderMap, HeaderName, HeaderValue};
use axum::response::Response;
use tokio::runtime::Handle;
use tokio::time::sleep;

use super::lock;

/// What a browser asks with for what was kept for it.
const TICKET: HeaderName = HeaderName::from_static("askamastar-ticket");

/// How long a page is kept. One that is asked for later is loaded again.
const WAIT: Duration = Duration::from_secs(10);
/// How many are kept, and how many bytes they may take. The oldest makes room for the next, and is loaded again.
const MOST: usize = 1024;
const ROOM: usize = 32 << 20;

static KEPT: Mutex<Kept> = Mutex::new(Kept {
    pages: VecDeque::new(),
    size: 0,
});

/// Says which page is asked for. Nobody can guess one, and it is good once.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Ticket(u128);

/// What a request says of who makes it.
#[derive(PartialEq, Eq)]
pub struct Who([Vec<HeaderValue>; 2]);

/// Answers with what has changed on a page since the version that it is given.
pub type Follow = Box<dyn FnOnce(&str) -> Response + Send>;

pub struct Page {
    pub ticket: Ticket,
    /// Whoever it was loaded for. What they may see was asked as it was loaded, and is not asked again.
    pub who: Who,
    pub address: Arc<str>,
    /// How many bytes it takes, about.
    pub size: usize,
    pub follow: Follow,
}

struct Kept {
    /// The oldest first.
    pages: VecDeque<Page>,
    size: usize,
}

/// Keeps `page` for a while.
pub fn keep(page: Page) {
    // Nothing would tell when the time is over.
    let Ok(runtime) = Handle::try_current() else {
        return;
    };
    let ticket = page.ticket;
    // What goes is the application's in part, and is dropped once nothing is locked.
    let _gone = lock(&KEPT).add(page);
    runtime.spawn(async move {
        sleep(WAIT).await;
        let _gone = lock(&KEPT).remove(ticket);
    });
}

/// What answers for the page at `address` that was kept for whoever asks for it with these headers.
pub fn take(headers: &HeaderMap, address: &str) -> Option<Follow> {
    let ticket = Ticket::read(headers.get(TICKET)?)?;
    let page = lock(&KEPT).remove(ticket)?;
    let is_theirs = page.who == Who::of(headers) && *page.address == *address;
    is_theirs.then_some(page.follow)
}

impl Ticket {
    pub fn new() -> Option<Self> {
        let mut random = [0; 16];
        getrandom::fill(&mut random).ok()?;
        Some(Self(u128::from_ne_bytes(random)))
    }

    fn read(value: &HeaderValue) -> Option<Self> {
        let ticket = u128::from_str_radix(value.to_str().ok()?, 16);
        ticket.ok().map(Self)
    }
}

impl Display for Ticket {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

impl Who {
    pub fn of(headers: &HeaderMap) -> Self {
        let said = |name| headers.get_all(name).iter().cloned().collect();
        Self([COOKIE, AUTHORIZATION].map(said))
    }
}

impl Kept {
    /// Adds one, and gives back those that there is no more room for.
    fn add(&mut self, page: Page) -> Vec<Page> {
        self.size += page.size;
        self.pages.push_back(page);
        let mut gone = Vec::new();
        while self.pages.len() > MOST || self.size > ROOM {
            let oldest = self.pages.pop_front();
            gone.extend(oldest.inspect(|page| self.size -= page.size));
        }
        gone
    }

    fn remove(&mut self, ticket: Ticket) -> Option<Page> {
        let at = self.pages.iter().position(|page| page.ticket == ticket)?;
        let page = self.pages.remove(at);
        page.inspect(|page| self.size -= page.size)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use axum::http::{HeaderMap, StatusCode};
    use axum::response::IntoResponse as _;

    use super::{Kept, MOST, Page, ROOM, Ticket, Who};

    fn page(ticket: usize, size: usize) -> Page {
        Page {
            ticket: Ticket(ticket as u128),
            who: Who::of(&HeaderMap::new()),
            address: "/".into(),
            size,
            follow: Box::new(|_| StatusCode::OK.into_response()),
        }
    }

    /// The tickets of those that made room, as each of these sizes came in turn.
    fn gone(kept: &mut Kept, sizes: impl IntoIterator<Item = usize>) -> Vec<u128> {
        let pages = sizes.into_iter().enumerate();
        let gone = pages.flat_map(|(ticket, size)| kept.add(page(ticket, size)));
        gone.map(|page| page.ticket.0).collect()
    }

    #[test]
    fn the_oldest_make_room() {
        let mut kept = Kept {
            pages: VecDeque::new(),
            size: 0,
        };
        assert_eq!(gone(&mut kept, vec![1; MOST + 2]), [0, 1]);
        assert_eq!(kept.size, MOST);
        assert_eq!(kept.remove(Ticket(2)).unwrap().ticket.0, 2);
        assert!(kept.remove(Ticket(2)).is_none(), "it is good once");
        assert_eq!((kept.pages.len(), kept.size), (MOST - 1, MOST - 1));

        kept.pages.clear();
        kept.size = 0;
        let half = ROOM / 2;
        assert_eq!(gone(&mut kept, [half, half, 1, half]), [0, 1]);
        assert_eq!(kept.size, half + 1);
    }

    #[test]
    fn one_that_there_is_no_room_for_is_not_kept() {
        let mut kept = Kept {
            pages: VecDeque::new(),
            size: 0,
        };
        assert_eq!(gone(&mut kept, [1, ROOM + 1]), [0, 1]);
        assert_eq!((kept.pages.len(), kept.size), (0, 0));
    }

    #[test]
    fn a_ticket_is_read_as_it_is_written() {
        let ticket = Ticket::new().unwrap();
        let written = ticket.to_string().parse().unwrap();
        assert!(Ticket::read(&written) == Some(ticket));
        assert!(Ticket::read(&"".parse().unwrap()).is_none());
        assert!(Ticket::new() != Some(ticket));
    }
}
