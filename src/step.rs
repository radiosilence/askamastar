//! A step of a list that grows with [`more`](crate::Address::more), which is sent as what differs from the page before.
//!
//! The browser says at which address and version it is, and the server draws that once more. If that is still what the
//! browser shows, the two are compared as any two drawings of a page are. So nothing is kept for a page between two steps,
//! and one that is not live grows as one that is.

use askama_datastar::events;
use axum::http::{HeaderMap, HeaderName};
use axum::response::sse::Event;
use axum::response::{IntoResponse, Response};

use crate::body::{PAGE, Stream};
use crate::drawn::Patch;
use crate::under::first;

/// The header that says at which address the page is that a step is taken from.
const FROM: HeaderName = HeaderName::from_static("askamastar-from");

/// The header that says which version of it the browser shows.
const SEEN: HeaderName = HeaderName::from_static("askamastar-seen");

/// The page that a step is taken from, as the browser has it.
pub struct From {
    pub address: String,
    pub seen: String,
}

impl From {
    pub fn of(headers: &HeaderMap) -> Option<Self> {
        let said = |name| Some(headers.get(name)?.to_str().ok()?.to_owned());
        let (address, seen) = (said(FROM)?, said(SEEN)?);
        Some(Self { address, seen })
    }
}

/// The answer to a step: `patches`, and then the address and the version that the page is at with them. `stream` is where it
/// asks for what changes on it, if anything can.
pub fn answer(patches: Vec<Patch>, at: &str, version: &str, stream: Option<&Stream>) -> Response {
    let mut said = vec![format!("at {at}"), format!("seen {version}")];
    if let Some(stream) = stream {
        said.push(format!("live {}", stream.live()));
        said.push(format!("reopenUrl {}", stream.asked.address));
        said.extend(stream.asked.ticket.map(|ticket| format!("ticket {ticket}")));
    }
    let at = Event::default().event("datastar-at").data(said.join("\n"));
    let patches = patches.into_iter().map(Event::from);
    ([(PAGE, first())], events(patches.chain([at]))).into_response()
}
