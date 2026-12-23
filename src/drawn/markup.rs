//! A page's text, with what is [kept](crate::keep()) taken out of it. That is the browser's, so it is not compared.

use std::borrow::Cow;
use std::ops::Range;

use memchr::memmem;

use super::html::{self, Inner, elements, inside, tag_around};
use super::nested::{self, Nested, Place, Swap};
use super::written::{Found, Way};
use crate::keep::{KEEP, keep};
use crate::rest::PIECES;

/// A page as it was drawn, or part of one, with what is kept taken out of it.
#[derive(Clone, Debug)]
pub struct Markup {
    /// All that is compared. An element that is kept is here with nothing in it.
    pub html: String,
    kept: Vec<Kept>,
}

/// What was taken out of an element that is kept.
#[derive(Clone, Debug)]
struct Kept {
    /// Where the `>` is that stands for it.
    place: Place,
    html: String,
    /// Every `id` in it. An element with one of these is not the only one on the page.
    ids: Vec<String>,
    /// Whether parts were in it. Nothing is known of them from then on.
    has_parts: bool,
    /// How much shorter this and those before it have made the page.
    shorter: usize,
}

impl Nested for Kept {
    fn place(&self) -> &Place {
        &self.place
    }

    fn place_mut(&mut self) -> &mut Place {
        &mut self.place
    }
}

impl Markup {
    /// What has nothing in it that is kept.
    pub fn plain(html: String) -> Self {
        let kept = Vec::new();
        Self { html, kept }
    }

    /// What was written, and which of the parts that were `found` are in what is left of it.
    pub fn of(html: String, mut found: Vec<Found>) -> (Self, Vec<Found>) {
        let (mut markup, holes) = Self::without(html);
        if holes.is_empty() {
            return (markup, found);
        }
        // `Err` for a place in one of the holes, with which it is.
        let moved = |kept: &[Kept], at: usize| {
            let last = holes.partition_point(|hole| hole.start <= at);
            match last.checked_sub(1) {
                None => Ok(at),
                Some(last) if holes[last].contains(&at) => Err(last),
                Some(last) => Ok(at - kept[last].shorter),
            }
        };
        let mut gone = Vec::new();
        let mut next = 0;
        while let Some(part) = found.get_mut(next) {
            let kept = &mut markup.kept;
            let place = &mut part.place;
            let start = moved(kept, place.at.start);
            if part.way == Way::Gathered {
                // It could be anywhere, and so outside.
                let at = start.unwrap_or_else(|hole| kept[hole].place.at.start);
                place.at = at..at;
                next += 1;
                continue;
            }
            match start.and_then(|start| Ok(start..moved(kept, place.at.end)?)) {
                Ok(at) => {
                    place.at = at;
                    next += 1;
                }
                Err(hole) => {
                    kept[hole].has_parts = true;
                    gone.push(Swap {
                        at: 0..0,
                        len: 0,
                        old: next..place.next,
                        around: place.around,
                        new: Vec::new(),
                    });
                    next = place.next;
                }
            }
        }
        nested::swap(&mut found, gone);
        (markup, found)
    }

    /// `html` without what is kept, and every place in it that was in one of those.
    fn without(mut html: String) -> (Self, Vec<Range<usize>>) {
        let (mut left, mut kept) = (String::new(), Vec::new());
        let mut holes = Vec::new();
        let mut from = 0;
        while let Some(found) = memmem::find(&html.as_bytes()[from..], KEEP.as_bytes()) {
            let start = from + found + KEEP.len();
            let element = tag_around(&html, start).and_then(|tag| inside(&html, tag));
            // A page that has all of a list is told of what changes in it, as of anything else.
            if html[start..].starts_with(PIECES)
                && let Some(Inner::Between(inner)) = &element
                && elements(&html[inner.clone()]).next().is_some()
            {
                html.replace_range(from + found..start, &" ".repeat(KEEP.len()));
                left.push_str(&html[from..start]);
                from = start;
                continue;
            }
            left.push_str(&html[from..start]);
            let (end, ids) = match element {
                // Its end is not written, so there is no saying what is in it.
                None => {
                    from = start;
                    continue;
                }
                // What comes next is beside it.
                Some(Inner::Nothing(end)) => {
                    holes.push(start..end);
                    (end, Vec::new())
                }
                // What comes next is its end tag, so what is there is in it.
                Some(Inner::Between(inner)) => {
                    holes.push(start..inner.end + 1);
                    let ids = html::ids(&html[inner.clone()]);
                    (inner.end, ids.map(str::to_owned).collect())
                }
            };
            kept.push(Kept {
                place: Place {
                    at: left.len()..left.len() + 1,
                    next: kept.len() + 1,
                    around: None,
                },
                html: html[start..end].to_owned(),
                ids,
                has_parts: false,
                shorter: 0,
            });
            left.push('>');
            from = end;
        }
        if kept.is_empty() {
            return (Self::plain(html), holes);
        }
        left.push_str(&html[from..]);
        let mut markup = Self { html: left, kept };
        markup.measure();
        (markup, holes)
    }

    /// Works out how much shorter the page is up to each thing that was taken out.
    fn measure(&mut self) {
        let mut shorter = 0;
        for kept in &mut self.kept {
            shorter += kept.html.len() - 1;
            kept.shorter = shorter;
        }
    }

    /// Those that were taken out of part of it, by where they are among all.
    fn kept_in(&self, at: &Range<usize>) -> Range<usize> {
        let before = |end: usize| self.kept.partition_point(|kept| kept.place.at.start < end);
        before(at.start)..before(at.end)
    }

    /// Every `id` in what was taken out of part of it.
    pub fn ids_kept(&self, at: &Range<usize>) -> impl Iterator<Item = &str> {
        let ids = self.kept[self.kept_in(at)]
            .iter()
            .flat_map(|kept| &kept.ids);
        ids.map(String::as_str)
    }

    /// Whether parts were in what was taken out of part of it.
    pub fn has_parts_kept(&self, at: &Range<usize>) -> bool {
        self.kept[self.kept_in(at)]
            .iter()
            .any(|kept| kept.has_parts)
    }

    /// Where a place in it was as it was drawn.
    pub fn drawn_at(&self, at: usize) -> usize {
        let before = self.kept_in(&(0..at)).end.checked_sub(1);
        at + before.map_or(0, |last| self.kept[last].shorter)
    }

    /// Part of it as it was drawn, for a page that does not have it yet.
    pub fn drawn(&self, at: Range<usize>) -> Cow<'_, str> {
        let kept = &self.kept[self.kept_in(&at)];
        if kept.is_empty() {
            return Cow::Borrowed(&self.html[at]);
        }
        let len = self.drawn_at(at.end) - self.drawn_at(at.start);
        let mut html = String::with_capacity(len);
        let mut from = at.start;
        for Kept {
            place, html: kept, ..
        } in kept
        {
            html.push_str(&self.html[from..place.at.start]);
            html.push_str(kept);
            from = place.at.end;
        }
        html.push_str(&self.html[from..at.end]);
        Cow::Owned(html)
    }

    /// Puts each of `new`, which are in order and apart from one another, where the text at that place is.
    pub fn swap(&mut self, new: &[(Range<usize>, Self)]) {
        if !self.kept.is_empty() || new.iter().any(|(_, new)| !new.kept.is_empty()) {
            let swaps = new.iter().map(|(at, new)| Swap {
                at: at.clone(),
                len: new.html.len(),
                old: self.kept_in(at),
                around: None,
                new: new.kept.clone(),
            });
            let swaps = swaps.collect();
            nested::swap(&mut self.kept, swaps);
            self.measure();
        }
        splice(&mut self.html, new);
    }
}

impl AsRef<str> for Markup {
    fn as_ref(&self) -> &str {
        &self.html
    }
}

/// What is inside the element of `html` that is kept as `id`.
pub fn kept<'a>(html: &'a str, id: &str) -> Option<&'a str> {
    let at = html.find(keep(id).as_str())?;
    match inside(html, tag_around(html, at)?)? {
        Inner::Between(inner) => Some(&html[inner]),
        Inner::Nothing(_) => None,
    }
}

/// Puts each of `new`, which are in order and apart from one another, where the text at that place is.
pub fn splice(html: &mut String, new: &[(Range<usize>, impl AsRef<str>)]) {
    let is_level = new.iter().all(|(at, new)| at.len() == new.as_ref().len());
    if is_level || new.len() == 1 {
        for (at, new) in new {
            html.replace_range(at.clone(), new.as_ref());
        }
        return;
    }
    let room = new.iter().map(|(_, new)| new.as_ref().len()).sum::<usize>();
    let mut spliced = String::with_capacity(html.len() + room);
    let mut from = 0;
    for (at, new) in new {
        spliced.push_str(&html[from..at.start]);
        spliced.push_str(new.as_ref());
        from = at.end;
    }
    spliced.push_str(&html[from..]);
    *html = spliced;
}

#[cfg(test)]
mod tests {
    use super::{KEEP, Markup, keep};
    use crate::rest::rest;

    fn markup(html: String) -> Markup {
        Markup::without(html).0
    }

    fn page(inside: &str) -> String {
        let keep = keep("k");
        format!("<body><p>a</p><div{keep}{inside}</div><p>b</p></body>")
    }

    #[test]
    fn what_is_kept_is_not_compared_and_is_there_when_the_page_is_sent() {
        for inside in [
            ">",
            " data-now=\"12\">",
            "><div>one</div><div><div>two</div></div>",
            "><!-- </div> --><textarea></div></textarea>",
            " title=\"</div>\"><img src=\"a\"><br/>",
            "><i class=\"a\"/><i class=\"b\"/><a href=/x/>c</a>",
        ] {
            let html = page(inside);
            let markup = markup(html.clone());
            assert_eq!(markup.html, page(">"));
            assert_eq!(markup.drawn(0..markup.html.len()), html);
        }
    }

    #[test]
    fn several_are_each_put_back_where_they_were() {
        let html = format!("{}{}", page(">one"), page(">two<i>three</i>"));
        let markup = markup(html.clone());
        assert_eq!(markup.html, page(">").repeat(2));
        assert_eq!(markup.drawn(0..markup.html.len()), html);
        let second = markup.html.len() / 2;
        assert_eq!(
            markup.drawn(second..markup.html.len()),
            page(">two<i>three</i>")
        );
        assert_eq!(markup.drawn(0..10), html[..10]);
    }

    #[test]
    fn one_with_no_end_is_compared_like_anything_else() {
        let html = format!("<p{}>a", keep("k"));
        assert_eq!(markup(html.clone()).html, html);
    }

    /// What comes after such an element would otherwise be taken for part of it, and never be sent again.
    #[test]
    fn one_whose_end_is_implied_is_compared_like_anything_else() {
        let keep = keep("k");
        for html in [
            format!("<ul><li>a<ul><li{keep}>12:00<li>b</li></ul></li></ul>"),
            format!("<svg><g><g{keep}><path/><g/></g></g></svg>"),
        ] {
            assert_eq!(markup(html.clone()).html, html);
        }
    }

    #[test]
    fn a_list_that_the_page_has_all_of_is_not_kept() {
        let of = |inside: &str| {
            let list = rest("a");
            let html = format!("<p{}>1</p><ul{list}>{inside}</ul><p>2</p>", keep("b"));
            Markup::of(html, Vec::new()).0
        };
        let (empty, whole) = (of(" "), of(" <li>1</li>"));
        assert_eq!(empty.html.matches(KEEP).count(), 2);
        assert!(
            whole
                .html
                .ends_with(" data-pieces=\"\"> <li>1</li></ul><p>2</p>")
        );
        assert_eq!(whole.html.matches(KEEP).count(), 1);
    }

    #[test]
    fn one_without_an_end_leaves_the_next_kept() {
        let html = format!("<p{}>a{}", keep("p"), page(">one"));
        let without = format!("<p{}>a{}", keep("p"), page(">"));
        assert_eq!(markup(html).html, without);
    }

    #[test]
    fn a_tag_is_found_whatever_its_attributes_say() {
        for before in [
            "data-show=\"$width < 600\"",
            "data-show=\"$a<b && c>d\"",
            "data-show='$a<b' title=\"it's\"",
            "title=\"<b>\"",
        ] {
            let page = |inside: &str| format!("<p>a</p><div {before}{}{inside}</div>", keep("k"));
            assert_eq!(markup(page(">12:00")).html, page(">"), "{before}");
        }
    }

    #[test]
    fn nobody_can_write_one_in_text() {
        let text = keep("k").to_string();
        let escaped = askama::filters::escape(&text, askama::filters::Html).unwrap();
        let html = format!("<p>{escaped}</p>");
        assert_eq!(markup(html.clone()).html, html);
    }
}
