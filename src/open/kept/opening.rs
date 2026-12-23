//! A page that was just loaded, for the stream that a browser opens as soon as it shows it. All that is on it would
//! otherwise be loaded twice: to show it, and to find what has changed since.

use std::convert::Infallible;
use std::fmt::{self, Display, Formatter};
use std::pin::pin;
use std::sync::Mutex;

use axum::http::{HeaderMap, HeaderName, HeaderValue};
use axum::response::Response;
use futures_util::future::{Either, select};
use tokio::runtime::Handle;
use tokio::sync::oneshot::{self, Sender};
use tokio::time::timeout;
use tracing::debug;

use super::{Asked, Kept, WAIT};
use crate::open::lock;
use crate::until::Until;

/// What a browser asks with for what was kept for it.
const TICKET: HeaderName = HeaderName::from_static("askamastar-ticket");

static OPENING: Mutex<Kept<Page>> = Mutex::new(Kept::new());

/// Says which page is asked for. Nobody can guess one, and it is good once.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Ticket(u128);

/// Answers with what changes on a page from the version that it is given until the application stops.
pub type Follow = Box<dyn FnOnce(&str, Option<Until>) -> Response + Send>;

/// A page that is kept, by a task that is asked for it: what it was loaded from then goes when its application does, which
/// it would outlast in a static.
struct Page {
    ticket: Ticket,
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
    lock(&OPENING).add(Page { ticket, ask }, asked, size);
    runtime.spawn(async move {
        let Either::Left((comes, _)) = select(pin!(timeout(WAIT, comes)), pin!(hear)).await;
        match comes {
            Ok(Ok(to)) => drop(to.send(follow)),
            // It made room for another.
            Ok(Err(_)) => {}
            Err(_) => lock(&OPENING).forget(),
        }
    });
}

/// What answers for the page that is `asked` for, if it was kept for whoever asks with these `headers`.
pub async fn take(headers: &HeaderMap, asked: &Asked) -> Option<Follow> {
    let ticket = Ticket::read(headers.get(TICKET)?)?;
    let page = lock(&OPENING).take(|page| page.it.ticket == ticket)?;
    if page.asked != *asked {
        debug!(
            address = %asked.address,
            "loaded again as it opens: what was kept is for another address, other cookies or another `Authorization`"
        );
        return None;
    }
    let (to, follow) = oneshot::channel();
    page.it.ask.send(to).ok()?;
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

#[cfg(test)]
mod tests {
    use super::Ticket;

    #[test]
    fn a_ticket_is_read_as_it_is_written() {
        let ticket = Ticket::new().unwrap();
        let written = ticket.to_string().parse().unwrap();
        assert!(Ticket::read(&written) == Some(ticket));
        assert!(Ticket::read(&"".parse().unwrap()).is_none());
        assert!(Ticket::new() != Some(ticket));
    }
}
