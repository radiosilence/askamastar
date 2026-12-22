//! A browser with a page open, as far as the elements with an `id` go, for the tests.

use super::elements::Elements;
use super::html::read_inside;
use super::markup::Markup;

/// The elements of a page with nothing taken out of it.
pub fn read(html: &str) -> Elements {
    Elements::of(&Markup::plain(html.to_owned()))
}

/// `html` with one space wherever there is any, since what was removed leaves the space on both sides of it.
pub fn spaced(html: &str) -> String {
    html.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

/// A browser: `html` after each event, by what Datastar does with it.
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
    let find = |html: &str, id: &str| {
        let mut all = read(html).all.into_iter();
        let element = all.find(|element| element.name(html) == id);
        element.unwrap_or_else(|| panic!("no {id}, or several, in {html}\nfor {event}"))
    };
    let mut html = html.to_owned();
    let ids = line("selector ").unwrap_or_default();
    let mut ids = ids
        .split(',')
        .map(|id| id.trim_start_matches("[id=\"").trim_end_matches("\"]"));
    match mode.as_deref() {
        Some("remove") => {
            for id in ids {
                html.replace_range(find(&html, id).place.at, "");
            }
        }
        Some(mode) => {
            let element = find(&html, ids.next().unwrap());
            let at = match mode {
                "before" => element.place.at.start,
                "after" => element.place.at.end,
                "prepend" => element.inner.start,
                "append" => element.inner.end,
                other => panic!("{other}"),
            };
            html.insert_str(at, &elements);
        }
        None => {
            let mut next = 0;
            let all = read(&elements).all;
            let first = read_inside(&elements);
            while let Some(element) = all.get(next) {
                let new = element.html(&elements);
                assert_eq!(
                    read_inside(new),
                    first,
                    "a browser drops it from {elements}"
                );
                let was = find(&html, element.name(&elements)).place.at;
                html.replace_range(was, new);
                next = element.place.next;
            }
        }
    }
    html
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
