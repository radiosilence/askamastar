//! The elements of a page that can be sent alone.
//!
//! Datastar finds what a patch is about by its `id`, so those are the elements that have one. They are read from the page as
//! it was drawn, not from its template, since a list's rows are only known then. One that this cannot be sure of, such as
//! one whose end is left to be implied, is sent as part of what is around it.

use std::collections::HashSet;
use std::ops::Range;

use foldhash::fast::FixedState;

use super::html::{TEXT, Token, Tokens, one_of, tag};
use super::markup::Markup;
use super::nested::{self, Nested, Place, Swap, nest, shift, stretch};
use super::same::Same;

/// An element with an `id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    /// All of it, its tags included.
    pub place: Place,
    /// What is between its tags.
    pub inner: Range<usize>,
    pub id: Range<usize>,
}

impl Nested for Element {
    fn place(&self) -> &Place {
        &self.place
    }

    fn place_mut(&mut self) -> &mut Place {
        &mut self.place
    }

    fn shift(&mut self, by: isize) {
        for at in [&mut self.place.at, &mut self.inner, &mut self.id] {
            shift(at, by);
        }
    }

    fn stretch(&mut self, by: isize) {
        stretch(&mut self.place.at, by);
        stretch(&mut self.inner, by);
    }
}

impl Element {
    /// All of it, in the page it is of.
    pub fn html<'a>(&self, page: &'a str) -> &'a str {
        &page[self.place.at.clone()]
    }

    pub fn tag<'a>(&self, page: &'a str) -> &'a str {
        &page[self.place.at.start..self.inner.start]
    }

    pub fn name<'a>(&self, page: &'a str) -> &'a str {
        &page[self.id.clone()]
    }
}

/// Elements with nothing inside that can be sent alone. What is in a drawing is not HTML and would be read as if it were,
/// what is in a `<template>` is not in the document, and in a `<pre>` the space around an element shows.
const WHOLE: [&str; 4] = ["svg", "math", "template", "pre"];

/// Elements that are not found by their `id`, or do nothing when they are put there afresh.
const FIXED: [&str; 6] = ["html", "head", "body", "script", "style", "noscript"];

/// Whether an `id` says the same in HTML, in a selector and in the document.
fn is_plain(id: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':');
    !id.is_empty() && id.bytes().all(plain)
}

/// The elements of a page that can be sent alone.
#[derive(Clone, Debug)]
pub struct Elements {
    /// In the order they start.
    pub all: Vec<Element>,
    /// Every `id` on the page that is none of theirs: it is of what cannot be sent alone, or several have it. One that has
    /// gone since may still be here.
    taken: Ids<String>,
    /// Whether another could be sent alone if it were the only one with its `id`.
    is_doubled: bool,
}

pub type Ids<T> = HashSet<T, FixedState>;

/// The elements of a part as it now is, to take the place of those it had.
pub struct Reread {
    pub swap: Swap<Element>,
    taken: Vec<String>,
}

impl Elements {
    /// `kept` is each `id` in what is kept, where one would be found too.
    pub fn of<'a>(html: &'a str, kept: impl Iterator<Item = &'a str>) -> Self {
        let Read {
            mut all, mut taken, ..
        } = read(html, 0);
        taken.extend(kept);
        let mut ids: Ids<&str> = Ids::default();
        ids.reserve(all.len());
        let mut is_doubled = false;
        for element in &all {
            let id = element.name(html);
            if taken.contains(id) || !ids.insert(id) {
                taken.insert(id);
                is_doubled = true;
            }
        }
        all.retain(|element| !taken.contains(element.name(html)));
        nest(&mut all);
        Self {
            all,
            taken: taken.into_iter().map(str::to_owned).collect(),
            is_doubled,
        }
    }

    /// Those of `is`, given that these are those of `was`, and that what is kept of both has the same in it. Only what is
    /// between the ones that are the same is read, so that a row is not looked for among ten thousand others.
    pub fn next(&self, was: &str, is: &Markup, same: Same) -> Self {
        let Some(reread) = self.reread(was, &is.html, same) else {
            return Self::of(&is.html, is.ids_kept());
        };
        let mut next = self.clone();
        next.swap(vec![reread]);
        next
    }

    /// `None` if what changed could not be read without what is around it.
    fn reread(&self, was: &str, is: &str, same: Same) -> Option<Reread> {
        if self.is_doubled {
            return None;
        }
        // The innermost that has all of the change inside it, and those directly inside that which have some.
        let (mut within, mut inner, mut around) = (0..self.all.len(), 0..was.len(), None);
        let (from, to) = loop {
            let mut from = within.start;
            while from < within.end && self.all[from].place.at.end <= same.before {
                (inner.start, from) = (self.all[from].place.at.end, self.all[from].place.next);
            }
            let Some(element) = self.all[..within.end].get(from) else {
                break (from, from);
            };
            if element.inner.start <= same.before && same.was_after <= element.inner.end {
                let name = tag(was, element.place.at.start)?.name;
                if one_of(&WHOLE, name) || one_of(&TEXT, name) {
                    return None;
                }
                around = Some(from);
                (within, inner) = (from + 1..element.place.next, element.inner.clone());
                continue;
            }
            let mut to = from;
            while to < within.end && self.all[to].place.at.start < same.was_after {
                to = self.all[to].place.next;
            }
            if to < within.end {
                inner.end = self.all[to].place.at.start;
            }
            break (from, to);
        };
        let end = inner.end - same.was_after + same.is_after;
        let read = read(&is[..end], inner.start).whole()?;
        self.added(was, from..to, is, &read)?;
        let mut new = read.all;
        for element in &mut new {
            element.shift(-inner.start.cast_signed());
        }
        nest(&mut new);
        Some(Reread {
            taken: read.taken.into_iter().map(str::to_owned).collect(),
            swap: Swap {
                len: end - inner.start,
                at: inner,
                old: from..to,
                around,
                new,
            },
        })
    }

    /// Those of `is`, to take the place of those in what is `at` this place in `was`, which these are those of. `None` if
    /// that takes reading what is around them too.
    ///
    /// `added` is each `id` that others which take a place at the same time have added.
    pub fn part(
        &self,
        was: &Markup,
        at: &Range<usize>,
        is: &Markup,
        added: &mut Ids<String>,
    ) -> Option<Reread> {
        let before = |end: usize| {
            self.all
                .partition_point(|element| element.place.at.start < end)
        };
        let old = before(at.start)..before(at.end);
        // If the page has each element that is read here, this is not in the middle of a tag, a drawing or a text.
        let read_alone = read(&was.html[at.clone()], 0).whole()?.all;
        if old.is_empty() || old.len() != read_alone.len() || !was.keeps_as(at, is) {
            return None;
        }
        let read = read(&is.html, 0).whole()?;
        let ids = self.added(&was.html, old.clone(), &is.html, &read)?;
        if !ids.into_iter().all(|id| added.insert(id.to_owned())) {
            return None;
        }
        let mut new = read.all;
        nest(&mut new);
        Some(Reread {
            taken: read.taken.into_iter().map(str::to_owned).collect(),
            swap: Swap {
                at: at.clone(),
                len: is.html.len(),
                around: self.all[old.start].place.around,
                old,
                new,
            },
        })
    }

    /// Each `id` that comes to the page with `new`, in place of `old`. `None` if one of those that can be sent alone would
    /// not be the only one with its own.
    fn added<'a>(
        &self,
        was: &str,
        old: Range<usize>,
        is: &'a str,
        new: &Read<'a>,
    ) -> Option<Ids<&'a str>> {
        let mut added = ids(is, &new.all);
        let is_taken = |id: &&str| new.taken.contains(id) || self.taken.contains(*id);
        if added.len() < new.all.len() || added.iter().any(is_taken) {
            return None;
        }
        let gone = ids(was, &self.all[old.clone()]);
        added.retain(|id| !gone.contains(id));
        let taken = new.taken.iter().filter(|id| !self.taken.contains(**id));
        added.extend(taken);
        let mut others = self.all[..old.start].iter().chain(&self.all[old.end..]);
        let is_apart = added.is_empty() || !others.any(|element| added.contains(element.name(was)));
        is_apart.then_some(added)
    }

    /// Puts those of each part in place of what it had.
    pub fn swap(&mut self, parts: Vec<Reread>) {
        let swaps = parts.into_iter().map(|part| {
            self.taken.extend(part.taken);
            part.swap
        });
        nested::swap(&mut self.all, swaps.collect());
    }
}

fn ids<'a>(html: &'a str, elements: &[Element]) -> Ids<&'a str> {
    elements.iter().map(|element| element.name(html)).collect()
}

/// The elements of some HTML that have an `id`.
struct Read<'a> {
    /// Those that can be sent alone, if no other has the same.
    all: Vec<Element>,
    /// The `id` of each of the others.
    taken: Ids<&'a str>,
    /// Whether every element that starts there ends there, and no other does.
    is_whole: bool,
}

impl Read<'_> {
    fn whole(self) -> Option<Self> {
        self.is_whole.then_some(self)
    }
}

/// Where an element ends whose end is not found.
const UNKNOWN: usize = usize::MAX;

/// Those of `html` from `start` on.
fn read(html: &str, start: usize) -> Read<'_> {
    /// One that has not ended.
    struct Open<'a> {
        name: &'a str,
        element: Option<usize>,
    }
    let mut all: Vec<Element> = Vec::new();
    let mut taken = Ids::default();
    let mut open: Vec<Open<'_>> = Vec::new();
    let mut is_whole = true;
    // How many of those open are to be sent whole.
    let mut whole = 0;
    for token in Tokens::of(html, start) {
        match token {
            Token::Start(tag) => {
                let element = tag.id.and_then(|id| {
                    let name = &html[id.clone()];
                    if whole > 0 || !is_plain(name) || one_of(&FIXED, tag.name) {
                        taken.insert(name);
                        return None;
                    }
                    let end = tag.at.end;
                    all.push(Element {
                        place: Place::new(tag.at.start..if tag.is_whole { end } else { UNKNOWN }),
                        inner: end..end,
                        id,
                    });
                    Some(all.len() - 1)
                });
                if !tag.is_whole {
                    whole += usize::from(one_of(&WHOLE, tag.name));
                    open.push(Open {
                        name: tag.name,
                        element,
                    });
                }
            }
            Token::End { at, name } => {
                let is = |open: &Open<'_>| open.name.eq_ignore_ascii_case(name);
                let Some(ended) = open.iter().rposition(is) else {
                    is_whole = false;
                    continue;
                };
                is_whole &= ended + 1 == open.len();
                if let Some(element) = open[ended].element {
                    all[element].inner.end = at.start;
                    all[element].place.at.end = at.end;
                }
                let ended = open.drain(ended..);
                whole -= ended.filter(|open| one_of(&WHOLE, open.name)).count();
            }
            Token::Broken => is_whole = false,
        }
    }
    is_whole &= open.is_empty();
    if !is_whole {
        all.retain(|element| {
            let is_known = element.place.at.end != UNKNOWN;
            if !is_known {
                taken.insert(element.name(html));
            }
            is_known
        });
    }
    Read {
        all,
        taken,
        is_whole,
    }
}

#[cfg(test)]
mod tests {
    use std::iter;

    use super::{Element, Elements};

    /// Each element's `id`, and those of the ones directly inside it.
    fn tree(html: &str) -> String {
        fn list(html: &str, elements: &[Element], mut at: usize, end: usize) -> String {
            let mut out = Vec::new();
            while at < end {
                let element = &elements[at];
                let all = element.html(html);
                assert!(all.starts_with('<') && all.ends_with('>'));
                let inside = list(html, elements, at + 1, element.place.next);
                let inside = if inside.is_empty() {
                    inside
                } else {
                    format!("({inside})")
                };
                out.push(element.name(html).to_owned() + &inside);
                at = element.place.next;
            }
            out.join(" ")
        }
        let elements = Elements::of(html, iter::empty()).all;
        list(html, &elements, 0, elements.len())
    }

    #[test]
    fn an_element_with_an_id_is_found() {
        for (html, expected) in [
            ("<ul id=\"a\"><li id='b'>1</li><li\n ID = \"c\">", "b"),
            (
                "<ul id=\"a\"><li id='b'>1</li><li\n id = \"c\"></li></ul>",
                "a(b c)",
            ),
            (
                "<div id=\"a\"><div><div id=\"b\"></div></div></div><p id=\"c\"></p>",
                "a(b) c",
            ),
            ("<DIV id=\"a\"></div>", "a"),
            (
                "<input id=\"a\"><input value=\"/\" id=\"b\"/><p id=\"c\"></p>",
                "a b c",
            ),
            ("<p data-id=\"a\" title=\" id='b'\">it's</p>", ""),
            (
                "<p data-on:click=\"a > b && '</p>'\" id=\"a\">1 < 2</p>",
                "a",
            ),
            ("<p title=it's id=\"a\"></p>", "a"),
            ("<title id=\"a\"><b id=\"b\"></b></title>", "a"),
        ] {
            assert_eq!(tree(html), expected, "{html}");
        }
    }

    /// Datastar would not find these, or would put back something else.
    #[test]
    fn what_cannot_be_sent_alone_is_not() {
        for (html, expected) in [
            ("<ul id=\"a\"><li id=\"b\">1<li id=\"c\">2</ul>", "a"),
            ("<div id=\"a\"><i id=\"b\"></i></div><i id=\"b\"></i>", "a"),
            (
                "<div id=\"a\"><svg id=\"b\"><g id=\"c\"/><g id=\"d\"></g></svg><i id=\"e\"></i></div>",
                "a(b e)",
            ),
            ("<svg/><i id=\"a\"></i>", "a"),
            ("<!-- <i id=\"a\"></i> --><i id=\"b\"></i>", "b"),
            (
                "<script id=\"a\">\"<i id='b'></i>\"</script><i id=\"c\"></i>",
                "c",
            ),
            ("<textarea id=\"a\"><i id=\"b\"></i></textarea>", "a"),
            ("<noscript><i id=\"a\"></i></noscript>", ""),
            ("<template id=\"a\"><i id=\"b\"></i></template>", "a"),
            (
                "<body id=\"a\"><i id=\"a&amp;b\"></i><i id=\"\"></i><i id=\"é\"></i></body>",
                "",
            ),
            ("<i id=\"a\"></i></b></div><i id=\"b\">", "a"),
            ("<i id=\"a", ""),
            ("<", ""),
        ] {
            assert_eq!(tree(html), expected, "{html}");
        }
    }
}
