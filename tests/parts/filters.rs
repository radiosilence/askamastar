//! A part in the block of a filter.

use crate::{loaded, open_at};

/// What the filter writes around it is the same whatever it says.
#[tokio::test(start_paused = true)]
async fn one_that_is_written_where_it_goes_is_loaded_and_sent_by_itself() {
    let mut page = open_at(3, "/?how=plain&through=box").await;
    for _ in 0..2 {
        let (did, sent) = page.changes(2).await;
        assert_eq!(did, ["load 2", "draw 2"]);
        assert_eq!(sent, ["row-2"]);
    }
    let (did, sent) = page.grows().await;
    assert_eq!(did, ["load all", "follow 4", "load 4", "draw 4"]);
    assert_eq!(sent, ["heading", "rows"]);
    assert_eq!(page.changes(4).await.0, ["load 4", "draw 4"]);
}

/// The filter may make anything of what it says, though the second does nothing to a row as it is.
#[tokio::test(start_paused = true)]
async fn one_that_the_filter_has_first_is_loaded_with_what_it_is_in() {
    for (filter, expected) in [
        ("trim", &["row-2"][..]),
        ("lines", &["row-2"]),
        ("double", &["rows"]),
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

/// There is no telling where it would go until it says something.
#[tokio::test(start_paused = true)]
async fn one_that_says_nothing_is_loaded_by_itself_until_it_does() {
    let mut page = open_at(2, "/?how=late&through=box").await;
    let (did, sent) = page.changes(2).await;
    assert_eq!((loaded(&did), sent), (vec!["load 2"], vec![]));
    let (did, sent) = page.changes(2).await;
    assert_eq!(loaded(&did), ["load 2", "load all", "load 2"]);
    assert_eq!(sent, ["rows"]);
    let (did, sent) = page.changes(2).await;
    assert_eq!((loaded(&did), sent), (vec!["load 2"], vec!["row-2".into()]));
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
