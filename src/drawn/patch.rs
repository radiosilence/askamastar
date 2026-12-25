//! What an open page is sent, for Datastar to do.

use std::fmt::Write as _;
use std::ops::Range;

use askama_datastar::{Html, PatchElements};
use axum::response::sse::Event;

use super::details::left_open;
use super::diff::{Beside, Change};
use super::html::read_inside;
use super::markup::Markup;

/// Something that a page is sent.
pub enum Patch {
    Elements(PatchElements),
    /// Which elements go beside which, for the `order` in `src/body.rs`, and the version if this is the last.
    Order(String, Option<String>),
}

impl Patch {
    fn last(self, version: String) -> Self {
        match self {
            Self::Elements(elements) => Self::Elements(elements.id(version)),
            Self::Order(lines, _) => Self::Order(lines, Some(version)),
        }
    }

    /// The event as it is sent.
    #[cfg(test)]
    pub fn text(self) -> String {
        match self {
            Self::Elements(elements) => elements.as_datastar_event().to_string(),
            Self::Order(lines, version) => {
                let id = version.map(|version| format!("id: {version}\n"));
                let lines: Vec<_> = lines
                    .lines()
                    .map(|line| format!("data: {line}\n"))
                    .collect();
                let id = id.unwrap_or_default();
                format!("event: datastar-order\n{id}{}\n", lines.concat())
            }
        }
    }
}

impl From<Patch> for Event {
    fn from(patch: Patch) -> Self {
        match patch {
            Patch::Elements(elements) => elements.into(),
            Patch::Order(lines, version) => {
                let event = Self::default().event("datastar-order").data(lines);
                match version {
                    Some(version) => event.id(version),
                    None => event,
                }
            }
        }
    }
}

/// What a page is sent for some changes to it, as that is gathered.
#[derive(Default)]
pub struct Patches {
    removed: Vec<String>,
    /// By what the browser has to be reading for each to be an element: it drops a `<tr>` that comes after a `<p>`.
    changed: Vec<(&'static str, String)>,
    /// A line for each that moved.
    order: String,
    added: Vec<PatchElements>,
}

impl Patches {
    /// Adds what makes `was` into `is`.
    pub fn add(&mut self, was: &str, is: &Markup, changes: &[Change]) {
        for change in changes {
            match change {
                Change::Removed(id) => self.removed.push(by_id(was, id)),
                Change::Added(at, mode, id) => {
                    let added = Html::trusted(is.drawn(at.clone())).patch();
                    self.added
                        .push(added.selector(by_id(&is.html, id)).mode(*mode));
                }
                Change::Moved(id, beside, by, is_spaced) => {
                    let beside = match beside {
                        Beside::Before => "before",
                        Beside::After => "after",
                    };
                    let [id, by] = [id, by].map(|id| &is.html[id.clone()]);
                    let start = if self.order.is_empty() { "" } else { "\n" };
                    let close = if *is_spaced { "" } else { " close" };
                    write!(self.order, "{start}order {beside} {id} {by}{close}")
                        .expect("a string takes it");
                }
                Change::Changed(at, from) => {
                    let html = left_open(is.drawn(at.clone()), &was[from.clone()]);
                    let inside = read_inside(&html);
                    let mut others = self.changed.iter_mut();
                    match others.find(|(other, _)| *other == inside) {
                        Some((_, together)) => together.push_str(&html),
                        None => self.changed.push((inside, html.into_owned())),
                    }
                }
            }
        }
    }

    /// In order: one that moved from one list to another has left the first before it is put in the second, and what is put
    /// beside one that moved finds it there.
    ///
    /// The last brings the version, so that a page that has only some of them is not taken for one that has all.
    pub fn events(self, version: String) -> Vec<Patch> {
        let mut events = Vec::new();
        if !self.removed.is_empty() {
            let removed = PatchElements::new_remove(self.removed.join(","));
            events.push(Patch::Elements(removed));
        }
        if !self.order.is_empty() {
            events.push(Patch::Order(self.order, None));
        }
        let changed = self.changed.into_iter();
        let changed = changed.map(|(_, html)| Html::trusted(html).patch());
        events.extend(changed.chain(self.added).map(Patch::Elements));
        if let Some(last) = events.pop() {
            events.push(last.last(version));
        }
        events
    }
}

/// A selector for the `id` at this place, which needs no escaping.
fn by_id(html: &str, id: &Range<usize>) -> String {
    format!("[id=\"{}\"]", &html[id.clone()])
}
