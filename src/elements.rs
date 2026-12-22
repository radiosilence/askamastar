//! Finding the elements of a page that can be sent alone.
//!
//! Datastar finds what a patch is about by its `id`, so those are the elements that have one. They are read from the
//! page as it was drawn, not from its template, since a list's rows are only known then.
//!
//! This is not all of an HTML parser. It gives up on an element that it cannot be sure of, such as one whose end is left
//! to be implied, which is then sent as part of what is around it.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use foldhash::fast::FixedState;
use memchr::{memchr, memchr3, memmem};

/// An element with an `id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    /// All of it, its tags included.
    pub at: Range<usize>,
    /// What is between its tags.
    pub inner: Range<usize>,
    pub id: Range<usize>,
    /// The one after this and all those inside it.
    pub next: usize,
}

/// Elements that have no end tag.
const VOID: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

/// Elements whose content is text, or is not in the document.
const TEXT: [&str; 6] = ["script", "style", "textarea", "title", "noscript", "iframe"];

/// Elements with nothing inside that can be sent alone. What is in a drawing is not HTML and would be read as if it were,
/// what is in a `<template>` is not in the document, and in a `<pre>` the space around an element shows.
const WHOLE: [&str; 4] = ["svg", "math", "template", "pre"];

/// Elements that are not found by their `id`, or do nothing when they are put there afresh.
const FIXED: [&str; 6] = ["html", "head", "body", "script", "style", "noscript"];

fn one_of(names: &[&str], name: &str) -> bool {
    names.iter().any(|of| of.eq_ignore_ascii_case(name))
}

struct Tag<'a> {
    name: &'a str,
    id: Option<Range<usize>>,
    /// Just after its `>`.
    end: usize,
    closed: bool,
}

/// The tag whose name starts at `start`.
fn tag(html: &str, start: usize) -> Option<Tag<'_>> {
    let bytes = html.as_bytes();
    let ends = |b: &u8| b.is_ascii_whitespace() || matches!(b, b'/' | b'>');
    let name = start..start + bytes[start..].iter().position(ends)?;
    let (mut at, mut from, mut id) = (name.end, name.end, None);
    loop {
        at += memchr3(b'>', b'"', b'\'', &bytes[at..])?;
        let quote = bytes[at];
        if quote == b'>' {
            return Some(Tag {
                name: &html[name],
                id,
                end: at + 1,
                closed: bytes[at - 1] == b'/',
            });
        }
        let before = bytes[from..at].trim_ascii_end();
        at += 1;
        // One anywhere else is part of a name or of a value without quotes.
        let Some(before) = before.strip_suffix(b"=") else {
            continue;
        };
        let value = at..at + memchr(quote, &bytes[at..])?;
        at = value.end + 1;
        from = at;
        let before = before.trim_ascii_end();
        let named = before.iter().rposition(u8::is_ascii_whitespace);
        let is_id = before[named.map_or(0, |space| space + 1)..].eq_ignore_ascii_case(b"id");
        if is_id && id.is_none() {
            id = Some(value);
        }
    }
}

/// Whether an `id` says the same in HTML, in a selector and in the document.
fn is_plain(id: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':');
    !id.is_empty() && id.bytes().all(plain)
}

/// An element whose end has not been found.
struct Open<'a> {
    name: &'a str,
    element: Option<usize>,
}

/// The elements of a page that can be sent alone, in the order they start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Elements {
    pub all: Vec<Element>,
    /// Whether some element was left out for having an `id` that another has.
    doubled: bool,
}

/// What of two pages is the same: this much of the start, and what is after this in each.
#[derive(Clone, Copy, Debug)]
pub struct Same {
    pub before: usize,
    pub was_after: usize,
    pub is_after: usize,
}

impl Elements {
    /// None that has an `id` in `taken`.
    pub fn of(html: &str, taken: &[String]) -> Self {
        let (mut all, _) = read(html, 0);
        let mut times: HashMap<&str, u32, FixedState> = HashMap::default();
        times.reserve(all.len());
        for element in &all {
            *times.entry(&html[element.id.clone()]).or_default() += 1;
        }
        for id in taken {
            if let Some(times) = times.get_mut(&**id) {
                *times += 1;
            }
        }
        let doubled = times.values().any(|&times| times > 1);
        all.retain(|element| element.at.end != usize::MAX && times[&html[element.id.clone()]] == 1);
        nest(&mut all);
        Self { all, doubled }
    }

    /// Those of `is`, given that these are those of `was`. Only what is between the ones that are the same is read, so that
    /// a row is not looked for among ten thousand others.
    pub fn next(&self, was: &str, is: &str, same: Same, taken: &[String]) -> Self {
        self.reread(was, is, same, taken)
            .unwrap_or_else(|| Self::of(is, taken))
    }

    /// `None` if what changed could not be read without what is around it.
    fn reread(&self, was: &str, is: &str, same: Same, taken: &[String]) -> Option<Self> {
        if self.doubled {
            return None;
        }
        let moved = |at: usize| at - same.was_after + same.is_after;
        // The innermost that has all of the change inside it, and those directly inside that which have some.
        let (mut within, mut inner) = (0..self.all.len(), 0..was.len());
        let (from, to) = loop {
            let mut from = within.start;
            while from < within.end && self.all[from].at.end <= same.before {
                (inner.start, from) = (self.all[from].at.end, self.all[from].next);
            }
            let Some(element) = self.all[..within.end].get(from) else {
                break (from, from);
            };
            if element.inner.start <= same.before && same.was_after <= element.inner.end {
                let name = tag(was, element.at.start + 1)?.name;
                if one_of(&WHOLE, name) || one_of(&TEXT, name) {
                    return None;
                }
                (within, inner) = (from + 1..element.next, element.inner.clone());
                continue;
            }
            let mut to = from;
            while to < within.end && self.all[to].at.start < same.was_after {
                to = self.all[to].next;
            }
            if to < within.end {
                inner.end = self.all[to].at.start;
            }
            break (from, to);
        };
        let (read, closed) = read(&is[..moved(inner.end)], inner.start);
        if !closed {
            return None;
        }
        let gone = ids(was, &self.all[from..to]);
        let mut new = ids(is, &read);
        if new.len() < read.len() || taken.iter().any(|id| new.contains(&**id)) {
            return None;
        }
        new.retain(|id| !gone.contains(id));
        let (before, after) = (&self.all[..from], &self.all[to..]);
        if !new.is_empty()
            && (before.iter().chain(after)).any(|element| new.contains(&was[element.id.clone()]))
        {
            return None;
        }
        let before = before.iter().cloned().map(|mut element| {
            // One around the change ends after it.
            if element.at.end > inner.start {
                element.at.end = moved(element.at.end);
                element.inner.end = moved(element.inner.end);
            }
            element
        });
        let after = after.iter().map(|element| Element {
            at: moved(element.at.start)..moved(element.at.end),
            inner: moved(element.inner.start)..moved(element.inner.end),
            id: moved(element.id.start)..moved(element.id.end),
            next: 0,
        });
        let mut all = Vec::with_capacity(self.all.len() + read.len());
        all.extend(before);
        all.extend(read);
        all.extend(after);
        nest(&mut all);
        Some(Self {
            all,
            doubled: false,
        })
    }
}

/// The elements of `html` from `start` on that have an `id`, the end of one that has none being the largest number, and
/// whether every element that starts there ends there and no other does.
fn read(html: &str, start: usize) -> (Vec<Element>, bool) {
    let bytes = html.as_bytes();
    let mut elements: Vec<Element> = Vec::new();
    let mut open: Vec<Open<'_>> = Vec::new();
    let mut closed = true;
    // How many of those open are to be sent whole.
    let mut whole = 0_usize;
    let mut at = start;
    while let Some(found) = memchr(b'<', &bytes[at..]) {
        let start = at + found;
        at = start + 1;
        match bytes.get(at) {
            Some(b'!') if bytes[at..].starts_with(b"!--") => {
                let Some(end) = memmem::find(&bytes[at..], b"-->") else {
                    return (elements, false);
                };
                at += end + 3;
            }
            Some(b'/') => {
                let Some(end) = memchr(b'>', &bytes[at..]) else {
                    return (elements, false);
                };
                let name = html[at + 1..at + end].trim_ascii();
                at += end + 1;
                let opened = open
                    .iter()
                    .rposition(|open| open.name.eq_ignore_ascii_case(name));
                closed &= opened.is_some_and(|opened| opened + 1 == open.len());
                let Some(opened) = opened else {
                    continue;
                };
                for (i, open) in open.drain(opened..).enumerate() {
                    whole -= usize::from(one_of(&WHOLE, open.name));
                    if let (0, Some(element)) = (i, open.element) {
                        elements[element].inner.end = start;
                        elements[element].at.end = at;
                    }
                }
            }
            Some(b) if b.is_ascii_alphabetic() => {
                let Some(tag) = tag(html, at) else {
                    return (elements, false);
                };
                at = tag.end;
                let id = tag.id.filter(|id| {
                    whole == 0 && is_plain(&html[id.clone()]) && !one_of(&FIXED, tag.name)
                });
                let element = id.map(|id| {
                    elements.push(Element {
                        at: start..at,
                        inner: at..at,
                        id,
                        next: 0,
                    });
                    elements.len() - 1
                });
                let in_drawing = whole > 0 || one_of(&["svg", "math"], tag.name);
                if one_of(&VOID, tag.name) || (tag.closed && in_drawing) {
                    continue;
                }
                if let Some(element) = element {
                    // Until its end is found.
                    elements[element].at.end = usize::MAX;
                }
                if one_of(&TEXT, tag.name) {
                    at = text_end(html, at, tag.name);
                }
                whole += usize::from(one_of(&WHOLE, tag.name));
                open.push(Open {
                    name: tag.name,
                    element,
                });
            }
            _ => {}
        }
    }
    (elements, closed && open.is_empty())
}

/// Where the text of an element that holds only text ends.
fn text_end(html: &str, start: usize, name: &str) -> usize {
    let bytes = html.as_bytes();
    let mut at = start;
    while let Some(found) = memmem::find(&bytes[at..], b"</") {
        at += found;
        let rest = &bytes[at + 2..];
        if rest.len() >= name.len() && rest[..name.len()].eq_ignore_ascii_case(name.as_bytes()) {
            return at;
        }
        at += 2;
    }
    bytes.len()
}

/// Where the tag starts whose attributes `at` is among.
pub fn tag_around(html: &str, at: usize) -> Option<usize> {
    // A `<` in a value is followed by an odd number of quotes, the last of which ends it.
    let is_tag = |start: usize| {
        let mut quote = None;
        for &b in &html.as_bytes()[start..at] {
            match quote {
                Some(open) if b == open => quote = None,
                None if matches!(b, b'"' | b'\'') => quote = Some(b),
                None if b == b'>' => return false,
                _ => {}
            }
        }
        quote.is_none() && html.as_bytes()[start + 1].is_ascii_alphabetic()
    };
    let starts = html[..at].rmatch_indices('<').map(|(start, _)| start);
    starts
        .filter(|start| start + 1 < at)
        .find(|&start| is_tag(start))
}

/// What is between the tags of the element whose own starts at `start`. `None` if where it ends is not written.
pub fn inside(html: &str, start: usize) -> Option<Range<usize>> {
    let bytes = html.as_bytes();
    let element = tag(html, start + 1)?;
    if one_of(&VOID, element.name) {
        return Some(element.end..element.end);
    }
    let after = |tag: &Tag<'_>| {
        if one_of(&TEXT, tag.name) {
            text_end(html, tag.end, tag.name)
        } else {
            tag.end
        }
    };
    let is_drawing = |name: &str| one_of(&["svg", "math"], name);
    let mut at = after(&element);
    let mut open = vec![element.name];
    loop {
        let start = at + memchr(b'<', &bytes[at..])?;
        at = start + 1;
        match bytes.get(at)? {
            b'!' if bytes[at..].starts_with(b"!--") => {
                at += memmem::find(&bytes[at..], b"-->")? + 3;
            }
            b'/' => {
                let end = at + memchr(b'>', &bytes[at..])?;
                let name = html[at + 1..end].trim_ascii();
                match open
                    .iter()
                    .rposition(|open| open.eq_ignore_ascii_case(name))
                {
                    Some(0) => return Some(element.end..start),
                    Some(ended) => open.truncate(ended),
                    // Something around it has ended.
                    None => return None,
                }
                at = end + 1;
            }
            b if b.is_ascii_alphabetic() => {
                let tag = tag(html, at)?;
                at = after(&tag);
                if one_of(&VOID, tag.name) {
                    continue;
                }
                if tag.closed {
                    if is_drawing(tag.name) || open.iter().any(|open| is_drawing(open)) {
                        continue;
                    }
                    // That is an end in a drawing and not in HTML, and this may be either. It matters only to an
                    // element of the same name.
                    if tag.name.eq_ignore_ascii_case(element.name) {
                        return None;
                    }
                }
                open.push(tag.name);
            }
            _ => {}
        }
    }
}

/// Every `id` in `html`.
pub fn written_ids(html: &str) -> impl Iterator<Item = &str> {
    let tags = html.match_indices('<').filter_map(|(start, _)| {
        let is_tag = html.as_bytes().get(start + 1)?.is_ascii_alphabetic();
        is_tag.then(|| tag(html, start + 1))?
    });
    tags.filter_map(|tag| Some(&html[tag.id?]))
}

fn ids<'a>(html: &'a str, elements: &[Element]) -> HashSet<&'a str, FixedState> {
    let ids = elements.iter().map(|element| &html[element.id.clone()]);
    ids.collect()
}

/// Works out which of `elements` are inside which.
fn nest(elements: &mut [Element]) {
    let mut around: Vec<usize> = Vec::new();
    for i in 0..elements.len() {
        while let Some(&last) = around.last() {
            if elements[last].at.end > elements[i].at.start {
                break;
            }
            elements[last].next = i;
            around.pop();
        }
        around.push(i);
    }
    let end = elements.len();
    for last in around {
        elements[last].next = end;
    }
}

/// Whether `text` is nothing but space.
pub fn is_blank(text: &str) -> bool {
    text.trim_ascii().is_empty()
}

#[cfg(test)]
mod tests {
    use super::{Element, Elements};

    /// Each element's `id`, and those of the ones directly inside it.
    fn tree(html: &str) -> String {
        fn list(html: &str, elements: &[Element], mut at: usize, end: usize) -> String {
            let mut out = Vec::new();
            while at < end {
                let element = &elements[at];
                assert!(
                    html[element.at.clone()].starts_with('<')
                        && html[element.at.clone()].ends_with('>')
                );
                let inside = list(html, elements, at + 1, element.next);
                let inside = if inside.is_empty() {
                    inside
                } else {
                    format!("({inside})")
                };
                out.push(html[element.id.clone()].to_owned() + &inside);
                at = element.next;
            }
            out.join(" ")
        }
        let elements = Elements::of(html, &[]).all;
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
