//! A part in the block of a filter, which has that before it is on the page.

use crate::{loaded, open_at};

#[tokio::test(start_paused = true)]
async fn it_is_loaded_and_sent_by_itself() {
    for filter in ["box", "trim"] {
        let mut page = open_at(3, &format!("/?how=plain&through={filter}")).await;
        for _ in 0..2 {
            let (did, sent) = page.changes(2).await;
            assert_eq!(did, ["load 2", "draw 2"], "{filter}");
            assert_eq!(sent, ["row-2"], "{filter}");
        }
        let (did, sent) = page.grows().await;
        assert_eq!(did, ["load all", "follow 4", "load 4", "draw 4"]);
        assert_eq!(sent, ["heading", "rows"]);
        assert_eq!(page.changes(4).await.0, ["load 4", "draw 4"]);
    }
}

#[tokio::test(start_paused = true)]
async fn one_that_is_written_twice_is_in_both_places() {
    let mut page = open_at(3, "/?how=plain&through=double").await;
    let (did, sent) = page.changes(2).await;
    assert_eq!(loaded(&did), ["load 2"; 2]);
    assert_eq!(sent, ["rows"]);
}

/// The first of these does nothing to a row as it is, and would to one with a new line in it.
#[tokio::test(start_paused = true)]
async fn one_that_the_filter_may_change_is_loaded_with_what_it_is_in() {
    for (filter, expected) in [
        ("lines", &["row-2"][..]),
        ("source", &["rows"]),
        ("hide", &[]),
    ] {
        let mut page = open_at(2, &format!("/?how=plain&through={filter}")).await;
        for _ in 0..2 {
            let (did, sent) = page.changes(2).await;
            assert_eq!(loaded(&did), ["load all", "load 1", "load 2"], "{filter}");
            assert_eq!(sent, expected, "{filter}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn the_others_are_still_loaded_by_themselves() {
    let mut page = open_at(3, "/?how=plain&through=box&first=lines").await;
    let (did, sent) = page.changes(2).await;
    assert_eq!(did, ["load 2", "draw 2"]);
    assert_eq!(sent, ["row-2"]);
    let (did, sent) = page.changes(1).await;
    assert_eq!(loaded(&did), ["load all", "load 1"]);
    assert_eq!(sent, ["row-1"]);
}
