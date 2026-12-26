//! What is sent to turn one page into another, and that it does.

use std::fmt::Write as _;

use axum::http::HeaderMap;

use super::browser::{apply, read, spaced};
use super::pages::Pages;
use super::{Drawn, Patch, Written};
use crate::body::Stream;
use crate::clock::Instant;
use crate::keep::keep;
use crate::open::Asked;

mod generated;
mod tree;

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
        asked: Asked::of(&HeaderMap::new(), "/".to_owned()),
        is_whole: true,
    }
}

fn texts(events: Vec<Patch>) -> Vec<String> {
    let events = events.into_iter();
    let texts = events.map(Patch::text);
    texts.collect()
}

/// What is sent for these parts of it being drawn again, each with a part between every `{` and its `}`.
fn swap(page: &mut Drawn, parts: &[(usize, &str)]) -> Vec<String> {
    let parts = parts.iter();
    let parts = parts.map(|(node, html)| (*node, Drawn::once(Pages::of(html))));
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
fn a_row_is_found_by_whatever_its_id_is() {
    let foot = "foot ".repeat(60);
    let page = |rows: &[(&str, &str)]| {
        let row = |(id, text): &(&str, &str)| format!(" <li id=\"{id}/é,b](c)#\">{text}</li>");
        let rows: String = rows.iter().map(row).collect();
        format!("<body><ul id=\"list\">{rows} </ul><p>{foot}</p></body>")
    };
    let was = page(&[("a", "1"), ("b", "2"), ("c", "3"), ("d", "4")]);
    for (rows, expected) in [
        (
            &[("a", "1"), ("b", "x"), ("c", "3"), ("d", "4")][..],
            "<li id=\"b/é,b](c)#\">x</li>",
        ),
        (
            &[("a", "1"), ("d", "4")],
            "selector [id=\"b/é,b](c)#\"],[id=\"c/é,b](c)#\"]|mode remove",
        ),
        (
            &[("a", "1"), ("b", "2"), ("n", "5"), ("c", "3"), ("d", "4")],
            "selector [id=\"b/é,b](c)#\"]|mode after",
        ),
        (
            &[("d", "4"), ("a", "1"), ("b", "2"), ("c", "3")],
            "order before d/é,b](c)# a/é,b](c)#",
        ),
    ] {
        let said = said(&was, &page(rows));
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with(expected), "{said:?}");
    }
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

/// They are moved by name, as few of them as can be, so that the browser keeps what it knows of each.
#[test]
fn rows_that_changed_places_are_moved_and_not_sent() {
    let row = "a row that is longer than what is said of where it goes";
    let rows = |ids: &[u32]| page("1", &ids.iter().map(|id| (*id, row)).collect::<Vec<_>>());
    for (ids, order) in [
        (&[2, 1, 3, 4, 5][..], "order before r2 r1"),
        (&[5, 1, 2, 3, 4], "order before r5 r1"),
        (&[2, 3, 4, 5, 1], "order after r1 r5"),
        (&[1, 4, 2, 3, 5], "order after r4 r1"),
        (&[4, 5, 1, 2, 3], "order before r4 r1|order after r5 r4"),
    ] {
        assert_eq!(
            said(&rows(&[1, 2, 3, 4, 5]), &rows(ids)),
            [order],
            "{ids:?}"
        );
    }
    let all: Vec<u32> = (0..500).collect();
    let turned: Vec<u32> = (0..500).rev().collect();
    let said = said(&rows(&all), &rows(&turned));
    assert_eq!(said[0].split('|').count(), 499, "however many there are");
}

#[test]
fn a_row_moves_as_others_come_go_and_change() {
    let row = &"a row that is longer than what is said of where it goes ".repeat(4);
    let new = &"another row, which is as long as the others that are here ".repeat(4);
    let was = page("1", &[(1, row), (2, row), (3, row), (4, row), (5, row)]);
    let is = page(
        "1",
        &[(9, new), (4, new), (8, new), (1, row), (3, row), (5, row)],
    );
    let said = said(&was, &is);
    let starts = [
        "selector [id=\"r2\"]",
        "order before r4 r1",
        "<li id=\"r4\">",
        "selector [id=\"list\"]|mode prepend",
        "selector [id=\"r4\"]|mode after",
    ];
    assert_eq!(said.len(), starts.len(), "{said:?}");
    for (said, start) in said.iter().zip(starts) {
        assert!(said.starts_with(start), "{said}");
    }
}

/// A browser puts a `<tr>` in a `<tbody>` that nobody wrote, and the `<thead>` beside that.
#[test]
fn rows_beside_what_is_not_one_are_sent_in_their_table() {
    let of = |rows: [&str; 2]| {
        let rows = rows.map(|id| format!("<tr id=\"{id}\"><td>{id}</td></tr>"));
        let foot = "long ".repeat(60);
        let head = "<thead id=\"h\"><tr><th>all</th></tr></thead>";
        format!(
            "<body><table id=\"t\">{head}{}</table><p>{foot}</p></body>",
            rows.concat()
        )
    };
    assert!(said(&of(["a", "b"]), &of(["b", "a"]))[0].starts_with("<table id=\"t\">"));
}

/// What is between them would have to be moved as well.
#[test]
fn rows_with_something_between_them_are_sent_in_their_list() {
    let of = |rows: &[&str]| {
        let foot = "long ".repeat(60);
        format!("<body><p id=\"all\">{}</p>{foot}</body>", rows.join(", "))
    };
    let (a, b) = ("<b id=\"a\">a</b>", "<b id=\"b\">b</b>");
    assert!(said(&of(&[a, b]), &of(&[b, a]))[0].starts_with("<p id=\"all\">"));
}

#[test]
fn what_somebody_opened_is_left_open_by_an_update() {
    let page = |text: &str, open: &str| {
        let foot = "long ".repeat(60);
        format!(
            "<body><div id=\"a\"><details{open}><summary>{text}</summary></details></div><p>{foot}</p></body>"
        )
    };
    let sent = |was: &str, is: &str| next(&mut drawn(was), drawn(is)).concat();
    let stays = "<details data-preserve-attr=\"open\">";
    let is = page("2", "");
    assert!(sent(&page("1", ""), &is).contains(stays));
    let whole = sent(
        &page("1", ""),
        &is.replace("foot", "new").replace("long", "new"),
    );
    assert!(
        whole.contains("</body>") && whole.contains(stays),
        "{whole}"
    );
    assert!(sent(&page("1", " open"), &is).contains("<details><summary>2"));
    assert!(sent(&page("1", ""), &page("2", " open")).contains("<details open>"));
}

/// The list around it goes on to where the next one ended.
#[test]
fn a_part_that_ended_what_it_did_not_start_can_stop_doing_so() {
    let foot = "long ".repeat(60);
    let mut page = Drawn::once(Pages::of(&format!(
        "<body><div id=\"all\"><ul id=\"a\">1{{</ul><ul id=\"b\">}}2</ul></div><p>{foot}</p></body>"
    )));
    let was = page.markup.html.clone();
    let said = swap(&mut page, &[(0, "")]);
    let shown = said.iter().fold(was, |html, event| apply(&html, event));
    assert_eq!(shown, page.markup.html, "{said:?}");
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

/// Both came with the list, and one is gone with a part of that.
#[test]
fn a_row_that_was_twice_in_one_list_is_sent_alone_afterwards() {
    let mut page = lists("", "");
    let twice = "<ul id=\"a\">{<li id=\"y\"><i id=\"x\">1</i></li>}<li id=\"x\">1</li></ul>";
    swap(&mut page, &[(0, twice)]);
    swap(&mut page, &[(1, "<li id=\"y\"></li>")]);
    let once = "<ul id=\"a\">{<li id=\"y\"></li>}<li id=\"x\">2</li></ul>";
    let said = swap(&mut page, &[(0, once)]);
    let alone = "elements <li id=\"x\">2</li>\n";
    assert!(said[0].contains(alone), "{said:?}");
}

/// What was sent for the second alone would be done to the first.
#[test]
fn a_row_with_the_id_of_one_whose_end_is_implied_is_not_sent_alone() {
    let mut page = lists("<li id=\"x\">1", "");
    swap(&mut page, &[(1, "<ul id=\"b\"><li id=\"x\">1</li></ul>")]);
    let said = swap(&mut page, &[(1, "<ul id=\"b\"><li id=\"x\">2</li></ul>")]);
    assert!(said[0].contains("elements <ul id=\"b\">"), "{said:?}");
}

/// The same goes for these.
#[test]
fn a_row_that_came_to_two_lists_at_once_is_not_sent_alone_afterwards() {
    let mut page = lists("", "");
    let both = [
        (0, "<ul id=\"a\"><li id=\"x\">1</li></ul>"),
        (1, "<ul id=\"b\"><li id=\"x\">1</li></ul>"),
    ];
    swap(&mut page, &both);
    let said = swap(&mut page, &[(1, "<ul id=\"b\"><li id=\"x\">2</li></ul>")]);
    assert!(said[0].contains("elements <ul id=\"b\">"), "{said:?}");
}

#[test]
fn what_is_kept_counts_for_how_much_it_takes() {
    let of = |inside: &str| drawn(&format!("<div{}>{inside}</div>", keep("map"))).size();
    assert_eq!(of(&"x".repeat(1000)), of("") + 1000);
}
