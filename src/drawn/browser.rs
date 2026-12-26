//! A browser with a page open, for the tests. It finds an element as a browser does, which need not be as the code that is
//! tested would.

use std::ops::Range;

use super::elements::Elements;
use super::html::{Inner, inside, read_inside, tag, tag_around};
use super::markup::Markup;

/// How many pages to make, where `enough` are for every run of the tests. `PAGES` says how many times as many.
pub fn pages(enough: u64) -> Range<u64> {
    let times = std::env::var("PAGES").map_or(1, |times| times.parse().unwrap());
    0..enough * times
}

/// The elements of a page with nothing taken out of it.
pub fn read(html: &str) -> Elements {
    Elements::of(&Markup::plain(html.to_owned()))
}

/// `html` with one space wherever there is any, since what was removed leaves the space on both sides of it.
pub fn spaced(html: &str) -> String {
    html.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where the element that starts at `start` is, and what is inside it.
fn element(html: &str, start: usize) -> (Range<usize>, Range<usize>) {
    match inside(html, start) {
        Some(Inner::Nothing(end)) => (start..end, end..end),
        Some(Inner::Between(inner)) => {
            let end = inner.end + html[inner.end..].find('>').unwrap() + 1;
            (start..end, inner)
        }
        None => panic!("it does not say where this ends: {}", &html[start..]),
    }
}

/// The same for the first that has this `id`.
fn find(html: &str, id: &str) -> (Range<usize>, Range<usize>) {
    let named = html.find(&format!(" id=\"{id}\""));
    let named = named.unwrap_or_else(|| panic!("no {id} in {html}"));
    element(html, tag_around(html, named).unwrap())
}

/// `html` after an event, by what Datastar does with that.
pub fn apply(html: &str, event: &str) -> String {
    let line = |name: &str| {
        let of = event.lines().filter_map(|line| line.strip_prefix("data: "));
        let of: Vec<_> = of.filter_map(|line| line.strip_prefix(name)).collect();
        (!of.is_empty()).then(|| of.join("\n"))
    };
    let (mode, elements) = (line("mode "), line("elements ").unwrap_or_default());
    if elements.contains("</body>") {
        return elements;
    }
    let mut html = html.to_owned();
    if let Some(order) = line("order ") {
        for line in order.lines() {
            let line: Vec<_> = line.split(' ').collect();
            let (beside, id, by, close) = (line[0], line[1], line[2], line.get(3));
            let at = find(&html, id).0;
            let mut one = html[at.clone()].to_owned();
            let rest = html[..at.start].trim_ascii_end();
            // Space after some text is of that.
            let is_apart = close.is_none() && rest.ends_with('>');
            let from = if is_apart { rest.len() } else { at.start };
            html.replace_range(from..at.end, "");
            let other = find(&html, by).0;
            let space = if close.is_none() { " " } else { "" };
            let to = match beside {
                "before" => {
                    one.push_str(space);
                    other.start
                }
                "after" => {
                    one.insert_str(0, space);
                    other.end
                }
                _ => panic!("{line:?}"),
            };
            html.insert_str(to, &one);
        }
        return html;
    }
    let ids = line("selector ").unwrap_or_default();
    let ids = ids.trim_start_matches("[id=\"").trim_end_matches("\"]");
    let mut ids = ids.split("\"],[id=\"");
    match mode.as_deref() {
        Some("remove") => {
            for id in ids {
                html.replace_range(find(&html, id).0, "");
            }
        }
        Some(mode) => {
            let (at, inner) = find(&html, ids.next().unwrap());
            let at = match mode {
                "before" => at.start,
                "after" => at.end,
                "prepend" => inner.start,
                "append" => inner.end,
                other => panic!("{other}"),
            };
            html.insert_str(at, &elements);
        }
        None => {
            let first = read_inside(&elements);
            let mut from = 0;
            while let Some(start) = elements[from..].find('<') {
                let at = element(&elements, from + start).0;
                let new = &elements[at.clone()];
                assert_eq!(
                    read_inside(new),
                    first,
                    "a browser drops it from {elements}"
                );
                let id = tag(new, 0).unwrap().id.expect("what is sent has an id");
                html.replace_range(find(&html, &new[id]).0, new);
                from = at.end;
            }
        }
    }
    html
}

/// An `id` for the `n`th of a `kind`, in each of the ways that one can be written and be sent alone.
pub fn id(kind: &str, n: usize) -> String {
    match n % 6 {
        0 => format!("{kind}{n}"),
        1 => format!("{n}{kind}"),
        2 => format!("{kind}/é{n}/a.flac"),
        3 => format!("{kind}[{n}](b)"),
        4 => format!("{kind},{n}"),
        _ => format!("{kind}'],[{n}<'>#ø"),
    }
}

/// Numbers in no order, the same each time.
pub struct Numbers(pub u64);

impl Numbers {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        usize::try_from(self.0 >> 33).unwrap() % n
    }
}
