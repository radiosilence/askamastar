//! Which parts are loaded for what has changed.

use std::sync::Arc;
use std::time::Instant;

use super::Shown;
use crate::drawn::pages::Pages;
use crate::drawn::{Drawn, Followed};

/// Which parts of this page are loaded once those of `changed` have, each by how many start before it. `None` for the page.
fn due(page: &str, changed: impl IntoIterator<Item = usize>) -> Option<Vec<usize>> {
    let mut id = 0;
    let drawn = Drawn::of(Pages::of(page), |_| {
        id += 1;
        Followed {
            id,
            can_be_asked: true,
        }
    });
    let changed = changed.into_iter();
    let told = changed.map(|node| (node + 1, Instant::now()));
    Shown::new(Arc::new(drawn), told.collect()).changed(None)
}

fn these(nodes: impl IntoIterator<Item = usize>) -> Option<Vec<usize>> {
    Some(nodes.into_iter().collect())
}

#[test]
fn a_few_are_loaded_by_themselves_and_many_by_what_reads_them() {
    assert_eq!(due(&"{}".repeat(8), 0..8), these(0..8));
    assert_eq!(due(&"{}".repeat(9), 0..9), None);
    let thousand = "{}".repeat(1000);
    assert_eq!(due(&thousand, 500..531), these(500..531));
    assert_eq!(due(&thousand, 500..532), None);
}

#[test]
fn many_that_are_each_read_alone_are_loaded_so() {
    assert_eq!(due(&"[]".repeat(1000), 0..1000), these(0..1000));
}

#[test]
fn many_in_one_list_are_loaded_by_that_and_not_by_what_it_is_in() {
    let list = "{}".repeat(9);
    let page = format!("{{}}{{{list}}}{{}}");
    assert_eq!(due(&page, 2..11), these([1]));
    assert_eq!(due(&page, 0..12), these([0, 1, 11]));
}

#[test]
fn a_few_in_each_of_many_lists_are_loaded_by_what_reads_the_lists() {
    let first_in_each = || (0..9).map(|list| list * 3 + 1);
    assert_eq!(due(&"{{}{}}".repeat(9), first_in_each()), None);
    let alone = due(&"[{}{}]".repeat(9), first_in_each());
    assert_eq!(alone, these(first_in_each()));
}

#[test]
fn many_lists_that_are_each_loaded_whole_are_loaded_by_what_reads_them() {
    let rows = |lists: usize| (0..lists * 10).filter(|node| node % 10 > 0);
    let list = "{}".repeat(9);
    assert_eq!(due(&format!("{{{list}}}").repeat(9), rows(9)), None);
    let few = due(&format!("{{{list}}}").repeat(8), rows(8));
    assert_eq!(few, these((0..8).map(|list| list * 10)));
}
