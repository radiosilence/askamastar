//! What is sent to turn one page into another, and that it does.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Instant;

use askama_datastar::PatchElements;
use axum::response::Result;
use futures_util::future::BoxFuture;

use super::browser::{Numbers, apply, read, spaced};
use super::elements::Elements;
use super::markup::Markup;
use super::nested::{nest, surround};
use super::{Drawn, Found, Hold, Loaded, Node, Place, Written};
use crate::Changes;
use crate::body::Stream;
use crate::keep::keep;
use crate::part::AnyPart;

mod tree;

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

/// A page as it is written, with parts.
#[derive(Default)]
struct Pages {
    html: String,
    found: Vec<Found>,
    /// Those that have not ended.
    open: Vec<usize>,
}

impl Pages {
    /// One with a part between every `{` and its `}`.
    fn of(text: &str) -> Written {
        let mut page = Self::default();
        for c in text.chars() {
            match c {
                '{' => page.start_part(),
                '}' => page.end_part(),
                _ => page.html.push(c),
            }
        }
        page.written()
    }

    fn start_part(&mut self) {
        self.open.push(self.found.len());
        self.found.push(Found {
            part: Arc::new(Unloaded),
            place: Place::new(self.html.len()..self.html.len()),
            hold: Hold::Firm,
            loaded: Loaded::Around,
        });
    }

    fn end_part(&mut self) {
        let next = self.found.len();
        let place = &mut self.found[self.open.pop().unwrap()].place;
        (place.at.end, place.next) = (self.html.len(), next);
    }

    fn written(mut self) -> Written {
        surround(&mut self.found);
        Written {
            html: self.html,
            found: self.found,
            began: Instant::now(),
        }
    }
}

/// A page with no parts.
fn drawn(html: &str) -> Drawn {
    Drawn::once(Written {
        html: html.to_owned(),
        found: Vec::new(),
        began: Instant::now(),
    })
}

fn stream() -> Stream {
    Stream {
        address: "/".into(),
        is_whole: true,
    }
}

fn texts(events: Vec<PatchElements>) -> Vec<String> {
    let events = events.into_iter();
    let texts = events.map(|event| event.as_datastar_event().to_string());
    texts.collect()
}

/// What is sent for these parts of it being drawn again.
fn swap(page: &mut Drawn, parts: &[(usize, &str)]) -> Vec<String> {
    let parts = parts.iter().map(|(node, html)| (*node, drawn(html)));
    texts(page.swap(parts.collect(), &stream()))
}

/// What takes a page to `now`.
fn next(page: &mut Drawn, now: Drawn) -> Vec<String> {
    texts(page.next(now, &stream()))
}

/// The events that take a page from `was` to `is`, checked to do that.
fn sent(was: &str, is: &str) -> Vec<String> {
    let mut page = drawn(was);
    let events = next(&mut page, drawn(is));
    assert_eq!(page.markup.drawn(0..page.markup.html.len()), is);
    let elements = &page.elements.as_ref().unwrap().all;
    assert_eq!(*elements, read(is).all, "read as if afresh, from {was}");
    let shown = events
        .iter()
        .fold(was.to_owned(), |html, event| apply(&html, event));
    assert_eq!(spaced(&shown), spaced(is), "from {was}\nby {events:#?}");
    // Not in one of these, where it shows.
    let kept = |html: &str| -> Vec<String> {
        let of = html.split("<pre>").skip(1);
        of.map(|of| of.split("</pre>").next().unwrap().to_owned())
            .collect()
    };
    assert_eq!(kept(&shown), kept(is), "from {was}\nby {events:#?}");
    let id = format!("id: {}", drawn(is).version());
    for (i, event) in events.iter().enumerate() {
        assert_eq!(
            event.contains(&id),
            i + 1 == events.len(),
            "only the last has it"
        );
    }
    events
}

/// Only what is said of the elements.
fn said(was: &str, is: &str) -> Vec<String> {
    let events = sent(was, is).into_iter().map(|event| {
        let lines = event.lines().filter_map(|line| line.strip_prefix("data: "));
        let lines: Vec<_> = lines
            .map(|line| line.trim_start_matches("elements "))
            .collect();
        lines.join("|")
    });
    events.collect()
}

fn page(count: &str, rows: &[(u32, &str)]) -> String {
    let mut html = format!("<body><b id=\"count\">{count}</b><ul id=\"list\">");
    for (id, text) in rows {
        write!(html, "\n  <li id=\"r{id}\">{text}</li>").unwrap();
    }
    html + "\n</ul><p>foot, which is long enough that a page is more to send than a row is</p></body>"
}

#[test]
fn what_changed_is_sent_and_nothing_around_it() {
    let was = page("1", &[(1, "a"), (2, "b"), (3, "c")]);
    let said = |count, rows: &[(u32, &str)]| said(&was, &page(count, rows));
    assert_eq!(
        said("2", &[(1, "a"), (2, "x"), (3, "c")]),
        ["<b id=\"count\">2</b><li id=\"r2\">x</li>"]
    );
    assert_eq!(
        said("1", &[(1, "a"), (3, "c")]),
        ["selector [id=\"r2\"]|mode remove"]
    );
}

#[test]
fn what_is_kept_is_not_a_change_and_comes_with_what_is_new() {
    let long = "a row that is longer than what is said of where to put another".repeat(3);
    let row = |id: u32, kept: &str| {
        format!(
            "<li id=\"r{id}\"><b{}>{kept}</b>{long}</li>",
            keep(format!("at-{id}"))
        )
    };
    let foot = "foot ".repeat(60);
    let page = |rows: &[String]| {
        let rows = rows.concat();
        drawn(&format!(
            "<body><ul id=\"list\">{rows}</ul><p>{foot}</p></body>"
        ))
    };
    let mut was = page(&[row(1, "12:00")]);
    assert_eq!(next(&mut was, page(&[row(1, "12:01")])), [""; 0]);
    let events = next(&mut was, page(&[row(1, "12:01"), row(2, "new")]));
    let [said] = &events[..] else {
        panic!("{events:?}")
    };
    assert!(said.contains(&row(2, "new")), "{said}");
    assert!(!said.contains("12:0"), "{said}");
}

#[test]
fn what_was_added_is_put_where_it_goes() {
    let long = "a row that is longer than what is said of where to put another".repeat(3);
    let rows = |ids: &[u32]| page("1", &ids.iter().map(|id| (*id, &*long)).collect::<Vec<_>>());
    for (ids, whereabouts) in [
        (
            &[9, 1, 2, 3][..],
            &["selector [id=\"list\"]|mode prepend"][..],
        ),
        (&[1, 9, 2, 3], &["selector [id=\"r1\"]|mode after"]),
        (&[1, 2, 3, 8, 9], &["selector [id=\"r3\"]|mode after"]),
        (
            &[9, 1, 3],
            &[
                "selector [id=\"r2\"]|mode remove",
                "selector [id=\"list\"]|mode prepend",
            ],
        ),
    ] {
        let said = said(&rows(&[1, 2, 3]), &rows(ids));
        assert_eq!(said.len(), whereabouts.len());
        for (said, whereabouts) in said.iter().zip(whereabouts) {
            assert!(said.starts_with(whereabouts), "{said}");
        }
    }
}

#[test]
fn a_change_outside_every_part_sends_what_is_around_it() {
    let was = page("1", &[(1, "a"), (2, "b")]);
    let is = was.replace("foot", "new");
    assert_eq!(said(&was, &is).len(), 1);
    assert!(said(&was, &is)[0].starts_with("<body>"));
    let is = was.replace("<ul id=\"list\">", "<ul id=\"list\" class=\"x\">");
    assert!(said(&was, &is)[0].starts_with("<ul id=\"list\" class=\"x\">"));
    let is = page("1", &[(2, "b"), (1, "a")]);
    assert!(
        said(&was, &is)[0].starts_with("<ul id=\"list\">"),
        "another order"
    );
}

#[test]
fn many_rows_that_changed_are_sent_as_their_list() {
    let rows = |changed: u32| {
        let rows = (0..200).map(|id| (id, if id < changed { "new" } else { "old" }));
        page("1", &rows.collect::<Vec<_>>())
    };
    assert!(said(&rows(0), &rows(128))[0].starts_with("<li id=\"r0\">"));
    assert!(said(&rows(0), &rows(129))[0].starts_with("<ul id=\"list\">"));
    let all = page("1", &(0..200).map(|id| (id, "a")).collect::<Vec<_>>());
    let from = |id| page("1", &(id..200).map(|id| (id, "a")).collect::<Vec<_>>());
    assert!(said(&all, &from(128))[0].ends_with("mode remove"));
    assert!(said(&all, &from(129))[0].starts_with("<ul id=\"list\">"));
}

#[test]
fn a_row_of_a_table_is_not_sent_after_what_is_not_one() {
    let page = |n: u32| {
        let foot = "long ".repeat(60);
        format!(
            "<body><b id=\"count\">{n}</b><table><caption id=\"c\">{n}</caption><tbody><tr id=\"r1\"><td>{n}</td></tr>\
             <tr id=\"r2\"><td>{n}</td></tr><tr id=\"r3\"><td id=\"cell\">{n}</td></tr></tbody></table><p>{foot}</p></body>"
        )
    };
    assert_eq!(
        said(&page(1), &page(2)),
        [
            "<b id=\"count\">2</b>",
            "<caption id=\"c\">2</caption>",
            "<tr id=\"r1\"><td>2</td></tr><tr id=\"r2\"><td>2</td></tr>",
            "<td id=\"cell\">2</td>",
        ]
    );

    let foot = "long ".repeat(60);
    let table = |rows: &str| format!("<body><table id=\"t\">{rows}</table><p>{foot}</p></body>");
    let (one, two) = (
        "<tr id=\"r1\"></tr>",
        "<tr id=\"r2\"></tr><tr id=\"r1\"></tr>",
    );
    assert!(said(&table(one), &table(two))[0].starts_with("<table id=\"t\">"));
}

#[test]
fn space_that_shows_is_not_taken_for_what_a_part_left() {
    let page = |pre: &str, after: &str| {
        let foot = "long ".repeat(60);
        format!(
            "<body><div id=\"all\"><i id=\"a\">a</i> <pre>{pre}</pre> {after}</div>{foot}</body>"
        )
    };
    let row = "<i id=\"b\">b</i> ";
    assert!(said(&page("a b", row), &page("a b", ""))[0].ends_with("mode remove"));
    assert!(said(&page("a b", row), &page("a\nb", ""))[0].starts_with("<div id=\"all\">"));
    assert!(said(&page("a b", ""), &page("a\nb", row))[0].starts_with("<div id=\"all\">"));
}

/// The browser would put it in the one that is kept, which is found first.
#[test]
fn an_element_whose_id_is_also_in_what_is_kept_is_not_sent_alone() {
    let page = |error: &str| {
        let sheet = keep("sheet");
        drawn(&format!(
            "<body><div{sheet}><p id=\"error\"></p></div><main id=\"main\"><p id=\"error\">{error}</p>{}</main></body>",
            "a".repeat(500)
        ))
    };
    let sent = &next(&mut page(""), page("no"))[0];
    assert!(sent.contains("<main id=\"main\">"), "{sent}");
}

#[test]
fn a_page_that_is_the_same_is_sent_nothing() {
    let was = page("1", &[(1, "a")]);
    assert_eq!(next(&mut drawn(&was), drawn(&was)), [""; 0]);
}

#[test]
fn a_part_that_moves_to_another_list_is_in_one_of_them() {
    let of = |a: &str, b: &str| {
        let foot = "long ".repeat(60);
        format!("<body><ul id=\"a\">{a}</ul><ul id=\"b\">{b}</ul><p>{foot}</p></body>")
    };
    let (x, y, z) = (
        "<li id=\"x\">1</li>",
        "<li id=\"y\">2</li>",
        "<li id=\"z\">3</li>",
    );
    sent(&of(&[x, y].concat(), z), &of(y, &[x, z].concat()));
    sent(
        &of(&[x, y].concat(), z),
        &of(&["new", y].concat(), &[z, x].concat()),
    );
    sent(&of(x, z), &of("none", &[x, z].concat()));
}

/// Taking one out and putting it back would lose what the browser knows of it, such as where the focus is.
#[test]
fn rows_that_changed_places_are_sent_in_their_list() {
    let mut rows: Vec<_> = (0..40).map(|id| (id, "a")).collect();
    let was = page("1", &rows);
    rows.swap(3, 4);
    let said = said(&was, &page("1", &rows));
    assert!(said[0].starts_with("<ul id=\"list\">"), "{said:?}");
}

/// A page with two lists that are parts.
fn lists(a: &str, b: &str) -> Drawn {
    let foot = "long ".repeat(60);
    Drawn::once(Pages::of(&format!(
        "<body><div id=\"all\">{{<ul id=\"a\">{a}</ul>}}{{<ul id=\"b\">{b}</ul>}}</div><p>{foot}</p></body>"
    )))
}

/// It is in both of them for as long as only the one that it has come to has been loaded again.
#[test]
fn a_row_that_was_in_two_lists_for_a_moment_is_sent_alone_afterwards() {
    let mut page = lists("<li id=\"x\">1</li>", "");
    swap(&mut page, &[(1, "<ul id=\"b\"><li id=\"x\">1</li></ul>")]);
    swap(&mut page, &[(0, "<ul id=\"a\"></ul>")]);
    let said = swap(&mut page, &[(1, "<ul id=\"b\"><li id=\"x\">2</li></ul>")]);
    let alone = "elements <li id=\"x\">2</li>\n";
    assert!(said[0].contains(alone), "{said:?}");
}

/// What is sent for the second would be done to the first.
#[test]
fn a_row_that_comes_to_two_lists_at_once_is_sent_with_what_is_around_them() {
    let mut page = lists("", "");
    let said = swap(
        &mut page,
        &[
            (0, "<ul id=\"a\"><li id=\"x\">1</li></ul>"),
            (1, "<ul id=\"b\"><li id=\"x\">1</li></ul>"),
        ],
    );
    assert!(said[0].contains("elements <div id=\"all\">"), "{said:?}");
}

/// Pages that differ in every way at once, from numbers that are the same each time.
#[test]
fn whatever_changes_the_page_ends_as_it_is() {
    fn list(numbers: &mut Numbers, ids: &mut Vec<u32>, depth: u32) -> String {
        let mut html = String::new();
        for _ in 0..numbers.below(6) {
            match numbers.below(60) {
                0..=5 => html += "text",
                6..=11 => html += ["<pre>a b</pre>", "<pre>a\nb</pre>"][numbers.below(2)],
                12..=17 => html += "<br>",
                18..=23 => html += "<hr class=\"a\"> ",
                // What cannot be sent alone, and may have the same `id` as something that could.
                24 => write!(html, "<p id=\"e{}\">open", numbers.below(12)).unwrap(),
                25 => write!(html, "<svg><g id=\"e{}\"/></svg>", numbers.below(12)).unwrap(),
                26 => write!(html, "<i id=\"e{}\">again</i>", numbers.below(12)).unwrap(),
                _ if ids.is_empty() => {}
                _ => {
                    // Near the first, so that most stay in order.
                    let id = ids.remove(numbers.below(3).min(ids.len() - 1));
                    let inside = if depth > 0 && numbers.below(2) == 0 {
                        list(numbers, ids, depth - 1)
                    } else {
                        numbers.below(3).to_string()
                    };
                    let tag = ["", " class=\"b\""][usize::from(numbers.below(9) == 0)];
                    write!(html, "\n<div id=\"e{id}\"{tag}>{inside}</div>").unwrap();
                }
            }
        }
        html
    }
    let mut numbers = Numbers(7);
    let mut pages = (0..4000).map(|_| {
        let inside = list(&mut numbers, &mut (0..12).collect(), 2);
        let foot = "long ".repeat(200);
        format!("<body><div id=\"all\">{inside}</div><p>{foot}</p></body>")
    });
    let mut was = pages.next().unwrap();
    let mut whole = 0;
    for is in pages {
        if is != was {
            whole += usize::from(sent(&was, &is)[0].contains("</body>"));
        }
        was = is;
    }
    assert_eq!(whole, 0, "there is always an element around what changed");
}

/// It is changed a little at a time, and only the parts with something new in them are drawn. All that is known of it is what
/// would be if it were drawn afresh.
#[test]
fn a_page_is_what_it_would_be_if_it_were_drawn_afresh() {
    // What is kept is the browser's.
    let compared = |html: &str| spaced(&Markup::of(html.to_owned(), Vec::new()).0.html);
    let known = |node: &Node| (node.place.clone(), node.nth, node.digest);
    let mut numbers = Numbers(11);
    let mut all = tree::Item::all();
    let mut page = Drawn::once(all.page());
    let mut shown = all.page().html;
    let mut alone = 0;
    for step in 0..6000 {
        let was = page.markup.html.split("<p>foot").next().unwrap().to_owned();
        let changed = all.change(&mut numbers);
        let parts: Option<Vec<usize>> = changed.into_iter().collect();
        let is_whole = parts.is_none();
        let events = if let Some(mut parts) = parts {
            parts.sort_unstable();
            let mut next = 0;
            parts.retain(|part| {
                let is_outside = *part >= next;
                if is_outside {
                    next = page.nodes[*part].place.next;
                }
                is_outside
            });
            let part = |part| (part, Drawn::once(all.part(part).unwrap().written()));
            texts(page.swap(parts.into_iter().map(part).collect(), &stream()))
        } else {
            next(&mut page, Drawn::once(all.page()))
        };
        let is = Drawn::once(all.page());
        let of = || {
            let is = is.markup.html.split("<p>foot").next().unwrap();
            format!("after {step}, from {was}\nto {is}\nby {events:#?}")
        };
        shown = events.iter().fold(shown, |html, event| apply(&html, event));
        assert_eq!(compared(&shown), spaced(&is.markup.html), "{}", of());
        assert_eq!(page.markup.html, is.markup.html, "{}", of());
        assert_eq!(page.version(), is.version(), "{}", of());
        assert!(
            page.nodes.iter().map(known).eq(is.nodes.iter().map(known)),
            "{}",
            of()
        );
        let elements = page.elements.as_ref().unwrap();
        let mut expected = Elements::of(&is.markup).all;
        if !is_whole {
            // One whose name something else had that is gone may not be known to be alone yet.
            expected.retain(|element| !elements.taken.contains(element.name(&is.markup.html)));
            nest(&mut expected);
        }
        assert_eq!(elements.all, expected, "{}", of());
        alone += usize::from(events.iter().any(|event| !event.contains("id=\"e40\"")));
    }
    assert!(alone > 2000, "{alone}");
}
