//! The elements of a page that have an `id`.
//!
//! They are read from the page as it was drawn, not from its template, since a list's rows are only known then.

use std::collections::HashSet;
use std::ops::Range;

use foldhash::fast::FixedState;

use super::html::{Tag, Token, Tokens, one_of};
use super::markup::Markup;
use super::nested::{Nested, Place, nest, shift, stretch};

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
pub const WHOLE: [&str; 4] = ["svg", "math", "template", "pre"];

/// Elements that are not found by their `id`, or do nothing when they are put there afresh.
const FIXED: [&str; 6] = ["html", "head", "body", "script", "style", "noscript"];

/// Whether an `id` says the same in HTML, in a selector, where it is in quotes, and in the document. A `&` may begin a
/// character's name, and a space is between two `id`s where several are told of.
fn is_plain(id: &str) -> bool {
    let plain = |b: u8| b > b' ' && b != 0x7f && !matches!(b, b'"' | b'&' | b'\\');
    !id.is_empty() && id.bytes().all(plain)
}

pub type Ids<T> = HashSet<T, FixedState>;

/// What was read of a page, or of part of one.
pub struct Read<'a> {
    /// What it was read from. All places are in this.
    pub html: &'a str,
    /// The elements that can be sent alone, in the order they start.
    pub all: Vec<Element>,
    /// Every `id`, those in what is kept among them, since an element would be found there too.
    pub ids: Ids<&'a str>,
    /// Those that several have, or something that cannot be sent alone.
    pub taken: Ids<&'a str>,
    /// Whether another could be sent alone if it were the only one with its `id`.
    pub is_doubled: bool,
    /// Whether every element that starts there ends there, and no other does.
    is_whole: bool,
}

/// Where an element ends whose end has not been found.
const UNKNOWN: usize = usize::MAX;

impl<'a> Read<'a> {
    /// What is `at` this place in `page`.
    pub fn of(page: &'a Markup, at: &Range<usize>) -> Self {
        let taken: Ids<&str> = page.ids_kept(at).collect();
        let mut reading = Reading {
            read: Self {
                html: &page.html[at.clone()],
                all: Vec::new(),
                ids: taken.clone(),
                taken,
                is_doubled: false,
                is_whole: true,
            },
            open: Vec::new(),
            whole: 0,
        };
        for token in Tokens::of(reading.read.html, 0) {
            match token {
                Token::Start(tag) => reading.start(tag),
                Token::End { at, name } => reading.end(at, name),
                Token::Broken => reading.read.is_whole = false,
            }
        }
        reading.done()
    }

    /// `None` if something that was read starts or ends in what was not.
    pub fn whole(self) -> Option<Self> {
        self.is_whole.then_some(self)
    }
}

/// What has been read of a page, up to somewhere in it.
struct Reading<'a> {
    read: Read<'a>,
    /// The elements that have not ended.
    open: Vec<Open<'a>>,
    /// How many of those are to be sent [`WHOLE`].
    whole: usize,
}

struct Open<'a> {
    name: &'a str,
    /// Where it is among [`Read::all`], if it is one.
    element: Option<usize>,
}

impl<'a> Reading<'a> {
    fn start(&mut self, tag: Tag<'a>) {
        let (name, is_whole, end) = (tag.name, tag.is_whole, tag.at.end);
        let element = tag.id.and_then(|id| {
            let read = &mut self.read;
            let named = &read.html[id.clone()];
            let is_another = !read.ids.insert(named);
            let is_fixed = self.whole > 0 || one_of(&FIXED, name) || !is_plain(named);
            if is_another || is_fixed {
                read.taken.insert(named);
            }
            if is_fixed {
                return None;
            }
            read.all.push(Element {
                place: Place::new(tag.at.start..if is_whole { end } else { UNKNOWN }),
                inner: end..end,
                id,
            });
            Some(read.all.len() - 1)
        });
        if !is_whole {
            self.whole += usize::from(one_of(&WHOLE, name));
            self.open.push(Open { name, element });
        }
    }

    fn end(&mut self, at: Range<usize>, name: &str) {
        let is = |open: &Open<'_>| open.name.eq_ignore_ascii_case(name);
        let Some(ended) = self.open.iter().rposition(is) else {
            self.read.is_whole = false;
            return;
        };
        self.read.is_whole &= ended + 1 == self.open.len();
        if let Some(element) = self.open[ended].element {
            let element = &mut self.read.all[element];
            (element.inner.end, element.place.at.end) = (at.start, at.end);
        }
        let ended = self.open.drain(ended..);
        self.whole -= ended.filter(|open| one_of(&WHOLE, open.name)).count();
    }

    fn done(self) -> Read<'a> {
        let Self { mut read, open, .. } = self;
        read.is_whole &= open.is_empty();
        let html = read.html;
        if !read.is_whole {
            let is_open = |element: &mut Element| element.place.at.end == UNKNOWN;
            let open = read.all.extract_if(.., is_open);
            read.taken.extend(open.map(|element| element.name(html)));
        }
        let found = read.all.len();
        read.all
            .retain(|element| !read.taken.contains(element.name(html)));
        read.is_doubled = read.all.len() < found;
        nest(&mut read.all);
        read
    }
}

#[cfg(test)]
mod tests {
    use super::{Element, Read};
    use crate::drawn::browser::read;
    use crate::drawn::markup::Markup;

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
        let elements = read(html).all;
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
            (
                "<i id=\"é\"></i><i id=\"a/b,c](d)#\"></i><i id=\"<'>\"></i>",
                "é a/b,c](d)# <'>",
            ),
        ] {
            assert_eq!(tree(html), expected, "{html}");
        }
    }

    /// Outside of one, an element does not end in `/>`, and what comes next is in it.
    #[test]
    fn a_drawing_ends_with_what_it_is_in() {
        for (html, expected) in [
            (
                "<p><svg><g></p><div id=\"a\"/>1</div>",
                "<div id=\"a\"/>1</div>",
            ),
            (
                "<p><svg><svg><g/></svg><g></svg><div id=\"a\"/>1</div>",
                "<div id=\"a\"/>1</div>",
            ),
            (
                "<ul><li id=\"a\"><math></li><li>1</li></ul>",
                "<li id=\"a\"><math></li>",
            ),
        ] {
            assert_eq!(read(html).all[0].html(html), expected);
        }
    }

    #[test]
    fn a_drawing_goes_on_after_what_ends_in_it() {
        let html = "<svg><g><path/></g><path/></svg>";
        let page = Markup::plain(html.to_owned());
        assert!(Read::of(&page, &(0..html.len())).whole().is_some());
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
                "<body id=\"a\"><i id=\"a&amp;b\"></i><i id=\"\"></i><i id=\"a b\"></i><i id=\"a\\b\"></i><i id='\"'></i></body>",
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
