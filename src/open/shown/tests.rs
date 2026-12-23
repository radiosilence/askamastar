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

#[test]
fn a_few_are_loaded_by_themselves_and_many_by_what_reads_them() {
    assert_eq!(due(&"{}".repeat(200), 0..32), Some((0..32).collect()));
    assert_eq!(due(&"{}".repeat(200), 0..33), None);
    let thousands = "{}".repeat(3200);
    assert_eq!(due(&thousands, 500..600), Some((500..600).collect()));
    assert_eq!(due(&thousands, 500..601), None);
}

#[test]
fn one_in_a_block_that_said_nothing_is_loaded_by_what_the_block_is_in() {
    assert_eq!(due("{?}{}", [1]), Some(vec![0]));
    assert_eq!(due("?{}", [0]), None);
}

#[test]
fn many_that_are_each_read_alone_are_loaded_so() {
    assert_eq!(due(&"[]".repeat(1000), 0..1000), Some((0..1000).collect()));
}

#[test]
fn many_in_one_list_are_loaded_by_that_and_not_by_what_it_is_in() {
    let list = "{}".repeat(33);
    let page = format!("{{}}{{{list}}}{{}}");
    assert_eq!(due(&page, 2..35), Some(vec![1]));
    assert_eq!(due(&page, 0..36), Some(vec![0, 1, 35]));
}

#[test]
fn a_few_in_each_of_many_lists_are_loaded_by_what_reads_the_lists() {
    let first_in_each = || (0..33).map(|list| list * 3 + 1);
    assert_eq!(due(&"{{}{}}".repeat(33), first_in_each()), None);
    let alone = due(&"[{}{}]".repeat(33), first_in_each());
    assert_eq!(alone, Some(first_in_each().collect()));
}

#[test]
fn many_lists_that_are_each_loaded_whole_are_loaded_by_what_reads_them() {
    let rows = |lists: usize| (0..lists * 40).filter(|node| node % 40 > 0);
    let list = format!("{{{}}}", "{}".repeat(39));
    // Each of 40 lists is one load, and more than 32 of those are many. They are not one in 32 of 1600.
    assert_eq!(due(&list.repeat(40), rows(40)).unwrap().len(), 40);
    assert_eq!(due(&list.repeat(33), rows(33)).unwrap().len(), 33);
}
