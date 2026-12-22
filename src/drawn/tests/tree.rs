//! A page that is changed a little at a time, in every way that one can be, and some of which is parts.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Instant;

use axum::response::Result;
use futures_util::future::BoxFuture;

use super::super::nested::surround;
use super::super::{Found, Hold, Loaded, Place, Written};
use crate::Changes;
use crate::drawn::browser::Numbers;
use crate::keep::keep;
use crate::part::AnyPart;

/// How an item is written, with the others that are inside it after its text.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Element,
    /// With another attribute, too.
    Marked,
    /// With no `id`.
    Bare,
    /// As two elements.
    Two,
    /// With no element of its own.
    Text,
    /// What is in it is the browser's.
    Kept,
    /// Where space shows.
    Pre,
    Drawing,
    /// The end of it is left to be implied.
    Open,
}

const KINDS: [Kind; 13] = [
    Kind::Element,
    Kind::Element,
    Kind::Element,
    Kind::Element,
    Kind::Element,
    Kind::Marked,
    Kind::Bare,
    Kind::Two,
    Kind::Text,
    Kind::Kept,
    Kind::Pre,
    Kind::Drawing,
    Kind::Open,
];

/// How many names there are for elements, which is few enough for two to have the same now and then.
const NAMES: usize = 40;

/// About as many as there are on the page.
const ITEMS: usize = 24;

pub struct Item {
    kind: Kind,
    name: usize,
    text: usize,
    is_part: bool,
    /// Which part of the page it was before what is being done to that, if it was one.
    was: Option<usize>,
    inside: Vec<Self>,
}

/// A part that is never loaded.
struct Unloaded;

impl AnyPart for Unloaded {
    fn hash(&self) -> u64 {
        0
    }

    fn is(&self, _: &dyn AnyPart) -> bool {
        false
    }

    fn changes(&self) -> Changes {
        unreachable!("nobody follows it")
    }

    fn load(self: Arc<Self>, _: usize) -> BoxFuture<'static, Result<Written>> {
        unreachable!("it is drawn already")
    }

    fn name(&self) -> &'static str {
        "a part"
    }
}

impl Item {
    /// Something with nothing in it, which is what the page is made of at first.
    pub fn all() -> Self {
        Self {
            kind: Kind::Element,
            name: NAMES,
            text: 0,
            is_part: false,
            was: None,
            inside: Vec::new(),
        }
    }

    fn new(numbers: &mut Numbers) -> Self {
        Self {
            kind: KINDS[numbers.below(KINDS.len())],
            name: numbers.below(NAMES),
            text: numbers.below(3),
            is_part: numbers.below(2) == 0,
            ..Self::all()
        }
    }

    fn count(&self) -> usize {
        1 + self.inside.iter().map(Self::count).sum::<usize>()
    }

    /// Notes which part of the page each is, `next` being the first here. One in something that is kept is none.
    fn note(&mut self, next: &mut usize, is_kept: bool) {
        self.was = (self.is_part && !is_kept).then_some(*next);
        *next += usize::from(self.was.is_some());
        let is_kept = is_kept || self.kind == Kind::Kept;
        self.inside
            .iter_mut()
            .for_each(|item| item.note(next, is_kept));
    }

    /// Does a few things to it, and says for each which part of the page it was before has all of that in it.
    pub fn change(&mut self, numbers: &mut Numbers) -> Vec<Option<usize>> {
        self.note(&mut 0, false);
        let times = 1 + numbers.below(3);
        let mut change = |_| {
            let (count, nth) = (self.count(), numbers.below(self.count()));
            self.change_one(&mut { nth }, count, None, numbers)
        };
        (0..times).filter_map(&mut change).collect()
    }

    /// Does something to the `nth` of these. `within` is the part around them.
    fn change_one(
        &mut self,
        nth: &mut usize,
        count: usize,
        within: Option<usize>,
        numbers: &mut Numbers,
    ) -> Option<Option<usize>> {
        let within = self.was.or(within);
        if *nth > 0 {
            *nth -= 1;
            let mut inside = self.inside.iter_mut();
            return inside.find_map(|item| item.change_one(nth, count, within, numbers));
        }
        let len = self.inside.len();
        let is_all = self.name == NAMES;
        match numbers.below(12) {
            0..5 if count < ITEMS => {
                let at = numbers.below(len + 1);
                self.inside.insert(at, Self::new(numbers));
            }
            0..3 | 5 if len > 0 => {
                self.inside.remove(numbers.below(len));
            }
            6 if len > 0 => self.inside.rotate_left(numbers.below(len)),
            7 if len > 1 => self.inside.swap(0, 1),
            8 if !is_all => self.kind = KINDS[numbers.below(KINDS.len())],
            9 if !is_all => self.name = numbers.below(NAMES),
            _ => self.text = numbers.below(9),
        }
        Some(within)
    }

    /// The one that was this part of the page.
    pub fn part(&self, was: usize) -> Option<&Self> {
        if self.was == Some(was) {
            return Some(self);
        }
        self.inside.iter().find_map(|item| item.part(was))
    }

    /// It as it is drawn, with the parts that are inside it.
    pub fn written(&self) -> Written {
        let (mut html, mut found) = (String::new(), Vec::new());
        self.write_inner(&mut html, &mut found, false);
        surround(&mut found);
        Written {
            html,
            found,
            began: Instant::now(),
        }
    }

    fn write(&self, html: &mut String, found: &mut Vec<Found>, is_kept: bool) {
        if !self.is_part {
            return self.write_inner(html, found, is_kept);
        }
        let (start, node) = (html.len(), found.len());
        found.push(Found {
            part: Arc::new(Unloaded),
            place: Place::new(start..start),
            hold: Hold::Firm,
            loaded: Loaded::Around,
        });
        self.write_inner(html, found, is_kept);
        let next = found.len();
        let place = &mut found[node].place;
        (place.at.end, place.next) = (html.len(), next);
    }

    /// `is_kept` if it is in something that is. What is there has names of its own.
    fn write_inner(&self, html: &mut String, found: &mut Vec<Found>, is_kept: bool) {
        let (text, name) = (self.text, self.name);
        let name = format!("{}{name}", if is_kept { "k" } else { "e" });
        let (start, end) = match self.kind {
            Kind::Element => (format!("<div id=\"{name}\">{text}"), "</div>"),
            Kind::Marked => (format!("<div class=\"a\" id=\"{name}\">{text}"), "</div>"),
            Kind::Bare => (format!("<div>{text}"), "</div>"),
            Kind::Two => (
                format!("<i id=\"{name}\">{text}</i><b id=\"{name}-b\">"),
                "</b>",
            ),
            Kind::Text => (format!("{text} "), ""),
            Kind::Kept => (format!("<div{}>{text}", keep(&name)), "</div>"),
            Kind::Pre => (format!("<pre id=\"{name}\">{text}  a"), "</pre>"),
            Kind::Drawing => (
                format!("<svg id=\"{name}\"><g id=\"{name}-g\"/>{text}"),
                "</svg>",
            ),
            Kind::Open => (format!("<div><p id=\"{name}\">{text}"), "</div>"),
        };
        html.push_str(&start);
        for (nth, item) in self.inside.iter().enumerate() {
            // Not between all of them, as between tags that are written on one line.
            html.push_str(["", "\n  "][nth % 2]);
            item.write(html, found, is_kept || self.kind == Kind::Kept);
        }
        write!(html, "{end}").unwrap();
    }
}
