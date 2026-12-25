//! The tags of a page, as its templates wrote them.
//!
//! This is not all of an HTML parser: it knows what a tag, a comment and a text are, and nothing of where the end of an
//! element is that is left to be implied.

use std::iter;
use std::ops::Range;

use memchr::{memchr, memchr3, memmem};

/// Elements that have no end tag.
const VOID: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

/// Elements whose content is text, or is not in the document.
pub const TEXT: [&str; 6] = ["script", "style", "textarea", "title", "noscript", "iframe"];

/// Elements that are not HTML, and nor is what is inside them.
const DRAWING: [&str; 2] = ["svg", "math"];

pub fn one_of(names: &[&str], name: &str) -> bool {
    names.iter().any(|of| of.eq_ignore_ascii_case(name))
}

/// The start of an element.
pub struct Tag<'a> {
    pub at: Range<usize>,
    pub name: &'a str,
    pub id: Option<Range<usize>>,
    /// Whether it ends in `/>`, which means something in a drawing alone.
    pub is_closed: bool,
    /// Whether it is all of the element.
    pub is_whole: bool,
}

pub enum Token<'a> {
    Start(Tag<'a>),
    End {
        at: Range<usize>,
        name: &'a str,
    },
    /// The rest is in a tag or a comment that does not end.
    Broken,
}

/// What there is in some HTML, but for its comments and what is only text.
pub struct Tokens<'a> {
    html: &'a str,
    at: usize,
    /// The drawing that this is inside, and what is open in that, by name. Nothing outside of one.
    drawing: Vec<&'a str>,
}

impl<'a> Tokens<'a> {
    /// From `at` on, which is in no drawing.
    pub fn of(html: &'a str, at: usize) -> Self {
        Self {
            html,
            at,
            drawing: Vec::new(),
        }
    }

    fn start(&mut self, start: usize) -> Option<Token<'a>> {
        let mut tag = tag(self.html, start)?;
        let is_drawing = !self.drawing.is_empty() || one_of(&DRAWING, tag.name);
        tag.is_whole = one_of(&VOID, tag.name) || (tag.is_closed && is_drawing);
        self.at = tag.at.end;
        if !tag.is_whole {
            if is_drawing {
                self.drawing.push(tag.name);
            }
            if one_of(&TEXT, tag.name) {
                self.at = text_end(self.html, self.at, tag.name);
            }
        }
        Some(Token::Start(tag))
    }

    fn end(&mut self, start: usize) -> Option<Token<'a>> {
        let end = self.at + memchr(b'>', &self.html.as_bytes()[self.at..])?;
        let name = self.html[self.at + 1..end].trim_ascii();
        self.at = end + 1;
        // The end of something around a drawing is the end of that as well.
        let is = |open: &&str| open.eq_ignore_ascii_case(name);
        let ended = self.drawing.iter().rposition(is);
        self.drawing.truncate(ended.unwrap_or(0));
        let at = start..self.at;
        Some(Token::End { at, name })
    }
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        let bytes = self.html.as_bytes();
        loop {
            let start = self.at + memchr(b'<', &bytes[self.at..])?;
            self.at = start + 1;
            let token = match bytes.get(self.at)? {
                b'!' if bytes[self.at..].starts_with(b"!--") => {
                    if let Some(end) = memmem::find(&bytes[self.at..], b"-->") {
                        self.at += end + 3;
                        continue;
                    }
                    None
                }
                b'/' => self.end(start),
                b if b.is_ascii_alphabetic() => self.start(start),
                _ => continue,
            };
            return Some(token.unwrap_or_else(|| {
                self.at = bytes.len();
                Token::Broken
            }));
        }
    }
}

/// The tag that starts at `start`.
pub fn tag(html: &str, start: usize) -> Option<Tag<'_>> {
    let bytes = html.as_bytes();
    let ends = |b: &u8| b.is_ascii_whitespace() || matches!(b, b'/' | b'>');
    let name = start + 1..start + 1 + bytes[start + 1..].iter().position(ends)?;
    let (mut at, mut from, mut id) = (name.end, name.end, None);
    loop {
        at += memchr3(b'>', b'"', b'\'', &bytes[at..])?;
        let quote = bytes[at];
        if quote == b'>' {
            return Some(Tag {
                at: start..at + 1,
                name: &html[name],
                id,
                is_closed: bytes[at - 1] == b'/',
                is_whole: false,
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

/// What is inside an element.
pub enum Inner {
    /// Nothing can be, since it has no end tag. This is where it ends.
    Nothing(usize),
    Between(Range<usize>),
}

/// What is inside the element that starts at `start`. `None` if where it ends is not written.
pub fn inside(html: &str, start: usize) -> Option<Inner> {
    let mut tokens = Tokens::of(html, start);
    let Some(Token::Start(element)) = tokens.next() else {
        return None;
    };
    if element.is_whole {
        return Some(Inner::Nothing(element.at.end));
    }
    let mut open = vec![element.name];
    for token in tokens {
        match token {
            Token::Start(tag) if tag.is_whole => {}
            // This may be in a drawing, where that ends one, or in HTML, where it does not. It matters only to an element
            // of the same name.
            Token::Start(tag) if tag.is_closed && tag.name.eq_ignore_ascii_case(element.name) => {
                return None;
            }
            Token::Start(tag) => open.push(tag.name),
            Token::End { at, name } => {
                // If none of them is, something around it has ended.
                let ended = open
                    .iter()
                    .rposition(|open| open.eq_ignore_ascii_case(name))?;
                if ended == 0 {
                    return Some(Inner::Between(element.at.end..at.start));
                }
                open.truncate(ended);
            }
            Token::Broken => return None,
        }
    }
    None
}

/// Each element that is directly in `html`, which is what is inside another. Text beside them is left out.
pub fn elements(html: &str) -> impl Iterator<Item = &str> {
    let mut at = 0;
    iter::from_fn(move || {
        let Some(Token::Start(tag)) = Tokens::of(html, at).next() else {
            return None;
        };
        let start = tag.at.start;
        at = match inside(html, start) {
            Some(Inner::Nothing(end)) => end,
            Some(Inner::Between(inner)) => inner.end + html[inner.end..].find('>')? + 1,
            // Where it ends is not written, so what comes next may be in it.
            None => html.len(),
        };
        Some(&html[start..at])
    })
}

/// Every `id` in `html`.
pub fn ids(html: &str) -> impl Iterator<Item = &str> {
    Tokens::of(html, 0).filter_map(|token| match token {
        Token::Start(tag) => Some(&html[tag.id?]),
        _ => None,
    })
}

/// Whether anything in `html` asks the application to do something: a form or a button that posts, or an attribute that has
/// Datastar do so.
pub fn posts(html: &str) -> bool {
    const POSTS: [&str; 7] = [
        "method=\"post",
        "method='post",
        "method=post",
        "@post(",
        "@put(",
        "@patch(",
        "@delete(",
    ];
    Tokens::of(html, 0).any(|token| {
        let Token::Start(tag) = token else {
            return false;
        };
        let mut tag = html[tag.at].to_ascii_lowercase();
        tag.retain(|c| !c.is_ascii_whitespace());
        POSTS.iter().any(|posts| tag.contains(posts))
    })
}

/// What an element is only read inside of, if anything, by its name.
pub fn read_inside(html: &str) -> &'static str {
    let name = html[1..].split(|c: char| !c.is_ascii_alphanumeric());
    match &*name.take(1).collect::<String>().to_ascii_lowercase() {
        "td" | "th" => "tr",
        "tr" => "tbody",
        "tbody" | "thead" | "tfoot" | "caption" | "colgroup" => "table",
        "col" => "colgroup",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::{elements, posts};

    #[test]
    fn what_posts_is_an_attribute_and_not_what_is_said_of_one() {
        for html in [
            r#"<form method="post" action="/a">"#,
            "<p><FORM action=/a METHOD = 'Post'>",
            "<form method=post>",
            r#"<form><button formmethod="post">"#,
            r#"<a data-on:click="@post('/a')">"#,
            r#"<svg><path data-on:click="$n = 1; @delete('/a')"/></svg>"#,
        ] {
            assert!(posts(html), "{html}");
        }
        for html in [
            r#"<form method="get" action="/a">"#,
            r#"<form action="/post">"#,
            r#"<pre>&lt;form method="post"&gt; @post('/a')</pre>"#,
            r#"<!-- <form method="post"> --><script>"<form method='post'>"</script>"#,
            r#"<a data-on:click="@get('/a')">"#,
        ] {
            assert!(!posts(html), "{html}");
        }
    }

    #[test]
    fn each_element_is_whole_whatever_is_in_it() {
        let each = [
            "<li>a<ul><li>b</li></ul></li>",
            "<img alt=\">\">",
            "<li><!-- </li> --><svg><path/></svg></LI >",
            "<li></li>",
        ];
        assert!(elements(&each.join("\n  ")).eq(each));
        assert_eq!(elements(" text &amp; no more ").count(), 0);
    }

    #[test]
    fn one_whose_end_is_implied_has_what_comes_after_it() {
        let html = "<li>a</li><li>b<li>c";
        assert!(elements(html).eq(["<li>a</li>", "<li>b<li>c"]));
    }
}
