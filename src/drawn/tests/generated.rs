//! Pages made at random, from numbers that are the same each time.

use std::fmt::Write as _;

use super::{next, sent, stream, texts, tree};
use crate::drawn::browser::{Numbers, apply, spaced};
use crate::drawn::elements::Elements;
use crate::drawn::markup::Markup;
use crate::drawn::nested::nest;
use crate::drawn::{Drawn, Node};

/// They differ in every way at once.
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
