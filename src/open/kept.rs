//! What is kept of a page between one time that a browser asks for it and the next, a moment later. All that is on a page
//! would otherwise be loaded twice as it opens: to show it, and to find what has changed since. And one whose stream has
//! ended, as each does after a minute, would be sent whole for whatever has changed by the next.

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
use tracing::debug;

use super::lock;
use crate::clock::sleep;
use crate::drawn::Drawn;
use crate::until::Until;

/// What a browser asks with for what was kept for it.
const TICKET: HeaderName = HeaderName::from_static("askamastar-ticket");

/// How long a page is kept. Whoever asks for it later is answered as if it was not.
const WAIT: Duration = Duration::from_secs(10);
/// How many are kept, and how many bytes they may take. The oldest makes room for the next.
const MOST: usize = 1024;
const ROOM: usize = 32 << 20;

static KEPT: Mutex<Kept> = Mutex::new(Kept::new());

/// Names a page that somebody has open. Nobody can guess one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Ticket(u128);

/// What is asked for, and what is said of who asks. What was loaded for them is for nobody else.
#[derive(Clone, PartialEq, Eq)]
pub struct Asked {
    pub address: Arc<str>,
    /// Which page they have open, if they have.
    pub ticket: Option<Ticket>,
    who: [Vec<HeaderValue>; 2],
}

/// What is kept of a page.
pub enum Was {
    /// All of it, as it was just loaded: its stream goes on from there.
    Loaded(Follow),
    /// What it showed as its stream ended. It is loaded for the next, since whoever asks may no longer be let in, and
    /// compared with this.
    Shown(Left),
}

/// Answers with what changes on a page from the version that it is given until the application stops.
pub type Follow = Box<dyn FnOnce(&str, Option<Until>) -> Response + Send>;

/// What a page showed, and whether it was said to be followed for all that is on it.
pub struct Left {
    pub drawn: Arc<Drawn>,
    pub is_whole: bool,
}

/// The oldest first.
struct Kept {
    pages: VecDeque<Page>,
    size: usize,
}

/// A page that is kept, by a task that is asked for it: what it was loaded from then goes when its application does, which
/// it would outlast in a static.
struct Page {
    asked: Asked,
    size: usize,
    ask: Sender<Sender<Was>>,
}

/// Keeps what a page `was`, about `size` bytes, for whoever has its ticket and asks as they did for it. Until then it goes
/// on to `hear` of what changes.
///
/// Nothing is kept outside a tokio runtime. On Cloudflare Workers, where there is none, one request may not use what another
/// waits for, and the next may be answered by another process.
pub fn keep(
    asked: Asked,
    size: usize,
    hear: impl Future<Output = Infallible> + Send + 'static,
    was: Was,
) {
    let (Some(ticket), Ok(runtime)) = (asked.ticket, Handle::try_current()) else {
        return;
    };
    let (ask, comes) = oneshot::channel::<Sender<Was>>();
    runtime.spawn(async move {
        let over = pin!(sleep(WAIT));
        let Either::Left((asked, _)) = select(select(comes, over), pin!(hear)).await;
        match asked {
            Either::Left((Ok(to), _)) => drop(to.send(was)),
            // It made room for another.
            Either::Left((Err(_), _)) => {}
            Either::Right(_) => drop(lock(&KEPT).remove(ticket)),
        }
    });
    lock(&KEPT).add(Page { asked, size, ask });
}

/// What was kept of the page that is `asked` for, if it was for whoever asks.
pub async fn take(asked: &Asked) -> Option<Was> {
    let page = lock(&KEPT).remove(asked.ticket?)?;
    if page.asked != *asked {
        debug!(
            address = %asked.address,
            "nothing kept of this page is used: it is for another address, other cookies or another `Authorization`"
        );
        return None;
    }
    let (to, was) = oneshot::channel();
    page.ask.send(to).ok()?;
    was.await.ok()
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
    pub fn of(headers: &HeaderMap, address: String) -> Self {
        let said = |name| headers.get_all(name).iter().cloned().collect();
        Self {
            address: address.into(),
            ticket: headers.get(TICKET).and_then(Ticket::read),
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
        let is_it = |page: &Page| page.asked.ticket == Some(ticket);
        let at = self.pages.iter().position(is_it)?;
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
            let asked = Asked {
                ticket: Some(Ticket(ticket as u128)),
                ..Asked::of(&HeaderMap::new(), "/".to_owned())
            };
            let ask = oneshot::channel().0;
            kept.add(Page { asked, size, ask });
        }
        let tickets = kept.pages.iter();
        let tickets = tickets.filter_map(|page| Some(page.asked.ticket?.0));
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
