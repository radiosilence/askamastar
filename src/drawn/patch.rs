//! What an open page is sent, for Datastar to do.

use std::ops::Range;

use askama_datastar::{Html, PatchElements};

use super::diff::Change;
use super::html::read_inside;
use super::markup::Markup;

/// What a page is sent for some changes to it, as that is gathered.
#[derive(Default)]
pub struct Patches {
    removed: Vec<String>,
    /// By what the browser has to be reading for each to be an element: it drops a `<tr>` that comes after a `<p>`.
    changed: Vec<(&'static str, String)>,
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
                Change::Changed(at) => {
                    let html = is.drawn(at.clone());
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

    /// In order: one that moved from one list to another has left the first before it is put in the second.
    ///
    /// The last brings the version, so that a page that has only some of them is not taken for one that has all.
    pub fn events(self, version: String) -> Vec<PatchElements> {
        let mut events = Vec::new();
        if !self.removed.is_empty() {
            events.push(PatchElements::new_remove(self.removed.join(",")));
        }
        let changed = self.changed.into_iter();
        events.extend(changed.map(|(_, html)| Html::trusted(html).patch()));
        events.extend(self.added);
        if let Some(last) = events.pop() {
            events.push(last.id(version));
        }
        events
    }
}

/// A selector for the `id` at this place, which needs no escaping.
fn by_id(html: &str, id: &Range<usize>) -> String {
    format!("[id=\"{}\"]", &html[id.clone()])
}
