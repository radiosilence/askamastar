//! Elements that are the browser's once they are on the page.

use std::fmt::{self, Display};
use std::ops::Range;

use askama_datastar::Html;
use memchr::memmem;

use crate::body::versioned;
use crate::elements::{inside, tag_around, written_ids};
use crate::shown::{Found, Written};

/// What [`keep`] writes. Askama escapes `"` in text, so this is found only where that put it.
const KEEP: &str = " data-keep=\"\" data-ignore-morph=\"\"";

/// The attributes of an element that is left alone while its page is open: `<div{{ askamastar::keep("sheets") }}>`,
/// where `sheets` becomes its `id`, by which it is known from one drawing to the next. No other element has the same.
///
/// Everything else on a page is made what the server last drew, so what the browser alone knows of it is lost when the
/// page is drawn again: that a dialog is open, what was read into it, a message raised by a script. An element with
/// these is as the server drew it when the page is opened, and after that is changed only by what is patched into it by
/// name. Another page has its own, and so has the same page once it is loaded [`afresh`](crate::afresh()), as after signing out.
///
/// A page is its address, the search included, so following a link to `?page=2` leaves it for another. The exceptions are
/// a search that is being typed, and a link written with [`stay`](crate::Address::stay) or
/// [`more`](crate::Address::more): what is kept stays for as long as the path is the same. So nothing in it should be
/// drawn from the address, such as a link that exports what was searched for. An element that moves from one list to
/// another is put there as the server drew it.
///
/// It is not compared, so what is different each time it is drawn, such as the time, belongs in one too. The same goes
/// for the attributes written after these. For that its end tag has to be written, not left to be implied as a `<li>`'s
/// can be.
#[must_use]
pub fn keep(id: impl Display) -> Html {
    let id = id.to_string().replace('&', "&#38;").replace('"', "&#34;");
    Html::trusted(format!(" id=\"{id}\"{KEEP}"))
}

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
    /// Where the `>` that stands for it is.
    at: usize,
    html: String,
    /// Every `id` in it. An element with one of these is not the only one on the page.
    ids: Vec<String>,
}

impl Markup {
    /// `hole` is told where each thing is that is taken out.
    fn without(html: String, mut hole: impl FnMut(Range<usize>)) -> Self {
        let mut from = 0;
        let mut without = String::new();
        let mut kept = Vec::new();
        while let Some(found) = memmem::find(&html.as_bytes()[from..], KEEP.as_bytes()) {
            let at = from + found + KEEP.len();
            without.push_str(&html[from..at]);
            let Some(inside) = tag_around(&html, at).and_then(|tag| inside(&html, tag)) else {
                from = at; // Its end is not written, so there is no saying what is in it.
                continue;
            };
            kept.push(Kept {
                at: without.len(),
                html: html[at..inside.end].to_owned(),
                ids: written_ids(&html[inside.clone()])
                    .map(str::to_owned)
                    .collect(),
            });
            hole(at..inside.end);
            without.push('>');
            from = inside.end;
        }
        if kept.is_empty() {
            return Self { html, kept };
        }
        without.push_str(&html[from..]);
        Self {
            html: without,
            kept,
        }
    }

    /// What was written, and the parts that are in what is left of it. One that is kept is the browser's.
    pub fn of(written: Written) -> (Self, Vec<Found>) {
        let Written { html, mut found } = written;
        let mut holes = Vec::new();
        let markup = Self::without(html, |hole| holes.push(hole));
        if holes.is_empty() || found.is_empty() {
            return (markup, found);
        }
        // `None` in one of the holes. What is at the end of one is before the end tag, so it is in it, with nothing in
        // itself.
        let moved = |at: usize| match holes.partition_point(|hole| hole.start <= at) {
            0 => Some(at),
            after => {
                let into = at.checked_sub(holes[after - 1].end)?;
                (into > 0).then(|| markup.kept[after - 1].at + 1 + into)
            }
        };
        let mut left = vec![0; found.len() + 1];
        let mut gone = 0;
        for (i, part) in found.iter_mut().enumerate() {
            if let Some(at) = part.at.take() {
                match moved(at.start) {
                    Some(start) => part.at = moved(at.end).map(|end| start..end),
                    None => gone = gone.max(part.next),
                }
            }
            left[i + 1] = left[i] + usize::from(i >= gone);
        }
        let mut i = 0;
        found.retain_mut(|part| {
            part.next = left[part.next];
            i += 1;
            left[i] > left[i - 1]
        });
        (markup, found)
    }

    /// Those that were taken out of part of it, by where they are among all.
    fn kept_in(&self, at: &Range<usize>) -> Range<usize> {
        let before = |end: usize| self.kept.partition_point(|kept| kept.at < end);
        before(at.start)..before(at.end)
    }

    /// Every `id` in what was taken out.
    pub fn ids_kept(&self) -> impl Iterator<Item = &str> {
        let ids = self.kept.iter().flat_map(|kept| &kept.ids);
        ids.map(String::as_str)
    }

    /// Whether each `id` in what was taken out of part of it is in what was taken out of `other`, and no more is.
    pub fn keeps_as(&self, at: &Range<usize>, other: &Self) -> bool {
        let kept = self.kept[self.kept_in(at)].iter();
        kept.flat_map(|kept| &kept.ids)
            .eq(other.kept.iter().flat_map(|kept| &kept.ids))
    }

    /// How long part of it was as it was drawn.
    pub fn drawn_len(&self, at: Range<usize>) -> usize {
        let kept = self.kept[self.kept_in(&at)].iter();
        at.len() + kept.map(|kept| kept.html.len() - 1).sum::<usize>()
    }

    /// Writes part of it as it was drawn, for a page that does not have it yet.
    pub fn write(&self, at: Range<usize>, to: &mut dyn fmt::Write) -> fmt::Result {
        let mut from = at.start;
        for kept in &self.kept[self.kept_in(&at)] {
            to.write_str(&self.html[from..kept.at])?;
            to.write_str(&kept.html)?;
            from = kept.at + 1;
        }
        to.write_str(&self.html[from..at.end])
    }

    pub fn drawn(&self, at: Range<usize>) -> String {
        let mut html = String::with_capacity(self.drawn_len(at.clone()));
        self.write(at, &mut html)
            .expect("a string takes all that is written to it");
        html
    }

    /// Puts each of `new`, which are in order and apart from one another, where the text at that place is.
    pub fn swap(&mut self, new: &[(Range<usize>, Self)]) {
        if !self.kept.is_empty() || new.iter().any(|(_, new)| !new.kept.is_empty()) {
            self.swap_kept(new);
        }
        if new.iter().all(|(at, new)| at.len() == new.html.len()) {
            for (at, new) in new {
                self.html.replace_range(at.clone(), &new.html);
            }
            return;
        }
        let room = new.iter().map(|(_, new)| new.html.len()).sum::<usize>();
        let mut html = String::with_capacity(self.html.len() + room);
        let mut from = 0;
        for (at, new) in new {
            html.push_str(&self.html[from..at.start]);
            html.push_str(&new.html);
            from = at.end;
        }
        html.push_str(&self.html[from..]);
        self.html = html;
    }

    fn swap_kept(&mut self, new: &[(Range<usize>, Self)]) {
        let mut old = std::mem::take(&mut self.kept).into_iter().peekable();
        let mut by = 0_usize;
        let moved = |mut kept: Kept, by: usize| {
            kept.at = kept.at.wrapping_add(by);
            kept
        };
        for (at, new) in new {
            while let Some(before) = old.next_if(|kept| kept.at < at.start) {
                self.kept.push(moved(before, by));
            }
            while old.next_if(|kept| kept.at < at.end).is_some() {}
            let inside = new.kept.iter().cloned();
            let start = at.start.wrapping_add(by);
            self.kept.extend(inside.map(|kept| moved(kept, start)));
            by = by.wrapping_add(new.html.len().wrapping_sub(at.len()));
        }
        self.kept.extend(old.map(|kept| moved(kept, by)));
    }

    /// All of it as it was drawn, with its version written in, and that it changes, if it does, at the address given.
    pub fn whole(&self, version: &str, live: Option<&str>) -> Html {
        if self.kept.is_empty() {
            return versioned(&self.html, version, live);
        }
        versioned(&self.drawn(0..self.html.len()), version, live)
    }
}

#[cfg(test)]
mod tests {
    use super::{Markup, keep};

    fn markup(html: String) -> Markup {
        Markup::without(html, |_| {})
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
    fn an_id_stays_in_its_attribute() {
        let html = keep("a\" onclick=\"b&quot;").to_string();
        assert!(html.starts_with(" id=\"a&#34; onclick=&#34;b&#38;quot;\" data-keep"));
    }

    #[test]
    fn nobody_can_write_one_in_text() {
        let text = keep("k").to_string();
        let escaped = askama::filters::escape(&text, askama::filters::Html).unwrap();
        let html = format!("<p>{escaped}</p>");
        assert_eq!(markup(html.clone()).html, html);
    }
}
