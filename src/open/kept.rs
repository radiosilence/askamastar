//! Pages that were just loaded, each kept for the stream that a browser opens as soon as it shows it. All that is on a page
//! would otherwise be loaded twice: to show it, and to find what has changed since.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::fmt::{self, Display, Formatter};
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::header::{AUTHORIZATION, COOKIE};
use axum::http::{HeaderMap, HeaderName, HeaderValue};
use axum::response::Response;
use futures_util::future::{Either, select};
use tokio::runtime::Handle;
use tokio::sync::oneshot::{self, Sender};
use tokio::time::timeout;
use tracing::debug;

use super::lock;
use crate::until::Until;

/// What a browser asks with for what was kept for it.
const TICKET: HeaderName = HeaderName::from_static("askamastar-ticket");

/// How long a page is kept. One that is asked for later is loaded again.
const WAIT: Duration = Duration::from_secs(10);
/// How many are kept, and how many bytes they may take. The oldest makes room for the next, and is loaded again.
const MOST: usize = 1024;
const ROOM: usize = 32 << 20;

static KEPT: Mutex<Kept> = Mutex::new(Kept::new());

/// Says which page is asked for. Nobody can guess one, and it is good once.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Ticket(u128);

/// What is asked for, and what is said of who asks. What was loaded for them is for nobody else.
#[derive(PartialEq, Eq)]
pub struct Asked {
    address: Arc<str>,
    who: [Vec<HeaderValue>; 2],
}

/// Answers with what changes on a page from the version that it is given until the application stops.
pub type Follow = Box<dyn FnOnce(&str, Option<Until>) -> Response + Send>;

/// The oldest first.
struct Kept {
    pages: VecDeque<Page>,
    size: usize,
}

/// A page that is kept, by a task that is asked for it: what it was loaded from then goes when its application does, which
/// it would outlast in a static.
struct Page {
    ticket: Ticket,
    asked: Asked,
    size: usize,
    ask: Sender<Sender<Follow>>,
}

/// Keeps a page that takes about `size` bytes for whoever comes with its `ticket` and asks as they did for it. Until then it
/// goes on to `hear` of what changes.
pub fn keep(
    ticket: Ticket,
    asked: Asked,
    size: usize,
    hear: impl Future<Output = Infallible> + Send + 'static,
    follow: Follow,
) {
    let Ok(runtime) = Handle::try_current() else {
        return;
    };
    let (ask, comes) = oneshot::channel::<Sender<Follow>>();
    runtime.spawn(async move {
        let Either::Left((comes, _)) = select(pin!(timeout(WAIT, comes)), pin!(hear)).await;
        match comes {
            Ok(Ok(to)) => drop(to.send(follow)),
            // It made room for another.
            Ok(Err(_)) => {}
            Err(_) => drop(lock(&KEPT).remove(ticket)),
        }
    });
    lock(&KEPT).add(Page {
        ticket,
        asked,
        size,
        ask,
    });
}

/// What answers for the page at `address`, if it was kept for whoever asks for it with these `headers`.
pub async fn take(headers: &HeaderMap, address: &Arc<str>) -> Option<Follow> {
    let ticket = Ticket::read(headers.get(TICKET)?)?;
    let page = lock(&KEPT).remove(ticket)?;
    if page.asked != Asked::of(headers, address) {
        debug!(
            %address,
            "loaded again as it opens: what was kept is for another address, other cookies or another `Authorization`"
        );
        return None;
    }
    let (to, follow) = oneshot::channel();
    page.ask.send(to).ok()?;
    follow.await.ok()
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

impl Asked {
    pub fn of(headers: &HeaderMap, address: &Arc<str>) -> Self {
        let said = |name| headers.get_all(name).iter().cloned().collect();
        Self {
            address: Arc::clone(address),
            who: [COOKIE, AUTHORIZATION].map(said),
        }
    }
}

impl Kept {
    const fn new() -> Self {
        Self {
            pages: VecDeque::new(),
            size: 0,
        }
    }

    fn add(&mut self, page: Page) {
        self.size += page.size;
        self.pages.push_back(page);
        while self.pages.len() > MOST || self.size > ROOM {
            let oldest = self.pages.pop_front();
            self.size -= oldest.map_or(self.size, |page| page.size);
        }
    }

    fn remove(&mut self, ticket: Ticket) -> Option<Page> {
        let at = self.pages.iter().position(|page| page.ticket == ticket)?;
        let page = self.pages.remove(at)?;
        self.size -= page.size;
        Some(page)
    }
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderMap;
    use tokio::sync::oneshot;

    use super::{Asked, Kept, MOST, Page, ROOM, Ticket};

    /// The tickets that are good once pages of these sizes have come one after another, and how many bytes those take.
    fn good(kept: &mut Kept, sizes: &[usize]) -> (Vec<u128>, usize) {
        for (ticket, &size) in sizes.iter().enumerate() {
            kept.add(Page {
                ticket: Ticket(ticket as u128),
                asked: Asked::of(&HeaderMap::new(), &"/".into()),
                size,
                ask: oneshot::channel().0,
            });
        }
        let tickets = kept.pages.iter().map(|page| page.ticket.0);
        (tickets.collect(), kept.size)
    }

    #[test]
    fn the_oldest_make_room() {
        let mut many = Kept::new();
        let (tickets, size) = good(&mut many, &vec![2; MOST + 2]);
        assert_eq!((tickets[0], tickets.len(), size), (2, MOST, MOST * 2));
        let half = ROOM / 2;
        let large = good(&mut Kept::new(), &[half, half, 1, half]);
        assert_eq!(large, (vec![2, 3], half + 1));
        let larger_than_all = good(&mut Kept::new(), &[1, ROOM + 1]);
        assert_eq!(larger_than_all, (vec![], 0));
    }

    #[test]
    fn a_ticket_is_good_once() {
        let mut kept = Kept::new();
        good(&mut kept, &[1, 10, 100]);
        assert!(kept.remove(Ticket(1)).is_some_and(|page| page.size == 10));
        assert!(kept.remove(Ticket(1)).is_none());
        assert_eq!((kept.pages.len(), kept.size), (2, 101));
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
