//! Elements that are the browser's once they are on the page.

use std::fmt::Display;
use std::ops::Range;

use askama_datastar::Html;
use memchr::memmem;

use crate::body::versioned;
use crate::elements::{inside, tag_around, written_ids};
use crate::view::version;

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

/// A page as it was drawn, with what is kept taken out of it.
#[derive(Clone, Debug)]
pub struct Markup {
    /// All that is compared. An element that is kept is here with nothing in it.
    pub html: String,
    /// What was taken out, and where the `>` that stands for it is.
    kept: Vec<(usize, String)>,
    /// Every `id` in what was taken out. An element with one of these is not the only one on the page.
    pub taken: Vec<String>,
}

impl Markup {
    pub fn new(html: String) -> Self {
        let mut from = 0;
        let mut without = String::new();
        let mut kept = Vec::new();
        let mut taken = Vec::new();
        while let Some(found) = memmem::find(&html.as_bytes()[from..], KEEP.as_bytes()) {
            let at = from + found + KEEP.len();
            without.push_str(&html[from..at]);
            let Some(inside) = tag_around(&html, at).and_then(|tag| inside(&html, tag)) else {
                from = at; // Its end is not written, so there is no saying what is in it.
                continue;
            };
            kept.push((without.len(), html[at..inside.end].to_owned()));
            taken.extend(written_ids(&html[inside.clone()]).map(str::to_owned));
            without.push('>');
            from = inside.end;
        }
        if kept.is_empty() {
            return Self { html, kept, taken };
        }
        without.push_str(&html[from..]);
        Self {
            html: without,
            kept,
            taken,
        }
    }

    /// Part of it as it was drawn, for a page that does not have it yet.
    pub fn drawn(&self, at: Range<usize>) -> String {
        let first = self.kept.partition_point(|(hole, _)| *hole < at.start);
        let mut from = at.start;
        let mut html = String::new();
        for (hole, kept) in &self.kept[first..] {
            if *hole >= at.end {
                break;
            }
            html.push_str(&self.html[from..*hole]);
            html.push_str(kept);
            from = hole + 1;
        }
        html.push_str(&self.html[from..at.end]);
        html
    }

    /// All of it as it was drawn, with its version written in.
    pub fn whole(&self) -> Html {
        let version = self.version();
        if self.kept.is_empty() {
            return versioned(&self.html, &version);
        }
        versioned(&self.drawn(0..self.html.len()), &version)
    }

    pub fn version(&self) -> String {
        version(&self.html)
    }
}

#[cfg(test)]
mod tests {
    use super::{Markup, keep};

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
            let markup = Markup::new(html.clone());
            assert_eq!(markup.html, page(">"));
            assert_eq!(markup.version(), Markup::new(page(">")).version());
            assert_eq!(markup.drawn(0..markup.html.len()), html);
        }
    }

    #[test]
    fn several_are_each_put_back_where_they_were() {
        let html = format!("{}{}", page(">one"), page(">two<i>three</i>"));
        let markup = Markup::new(html.clone());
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
        assert_eq!(Markup::new(html.clone()).html, html);
    }

    /// What comes after such an element would otherwise be taken for part of it, and never be sent again.
    #[test]
    fn one_whose_end_is_implied_is_compared_like_anything_else() {
        let keep = keep("k");
        for html in [
            format!("<ul><li>a<ul><li{keep}>12:00<li>b</li></ul></li></ul>"),
            format!("<svg><g><g{keep}><path/><g/></g></g></svg>"),
        ] {
            assert_eq!(Markup::new(html.clone()).html, html);
        }
    }

    #[test]
    fn one_without_an_end_leaves_the_next_kept() {
        let html = format!("<p{}>a{}", keep("p"), page(">one"));
        let without = format!("<p{}>a{}", keep("p"), page(">"));
        assert_eq!(Markup::new(html).html, without);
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
            assert_eq!(Markup::new(page(">12:00")).html, page(">"), "{before}");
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
        assert_eq!(Markup::new(html.clone()).html, html);
    }
}
