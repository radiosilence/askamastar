//! A part that follows a stream, which only says that something changed as it does.

use crate::app::{App, Topic};
use crate::client::{Following, ask, text, version};
use crate::{loaded, open, open_at};

#[tokio::test(start_paused = true)]
async fn one_that_has_gone_is_not_followed_any_more() {
    let mut page = open(3, "watched").await;
    assert_eq!(page.app.followers(), 3);
    page.app
        .change(Topic::Rows, |rows| rows.retain(|id, _| *id == 1));
    page.comes().await;
    assert_eq!(page.app.followers(), 1);
}

/// What it follows cannot be asked if it has changed.
#[tokio::test(start_paused = true)]
async fn one_that_follows_a_stream_is_loaded_whenever_what_it_is_in_is() {
    let mut page = open(2, "watched").await;
    let (did, _) = page.grows().await;
    assert_eq!(loaded(&did).len(), 4, "{did:?}");
}

/// As one made with `stream!` does.
#[tokio::test(start_paused = true)]
async fn one_may_begin_to_listen_as_it_is_first_polled() {
    let app = App::of(2);
    let router = app.router();
    app.change_as_it_loads("1", 1);
    let shown = text(ask(&router, "/?how=watched", &[]).await).await;
    app.did();
    let mut page = Following::of(&router, "/?how=watched", &shown).await;
    assert!(page.next().await.is_some(), "it changed as it was loaded");
    // The other was loaded after that.
    assert_eq!(loaded(&app.did()), ["load 1"]);
}

/// A stream cannot say if any has changed between when they were read and when it was asked for.
#[tokio::test(start_paused = true)]
async fn many_that_were_read_together_and_follow_a_stream_are_read_together_again() {
    let app = App::of(300);
    let router = app.router();
    let shown = text(ask(&router, "/?how=readwatched", &[]).await).await;
    app.did();
    let mut page = Following::again(&router, "/?how=readwatched", version(&shown)).await;
    assert!(page.next().await.is_none());
    assert_eq!(loaded(&app.did()), ["load all"; 2]);
}

/// What they were read with is what is loaded again for them, which need not be the page.
#[tokio::test(start_paused = true)]
async fn one_that_follows_a_stream_has_what_it_is_in_loaded_again_and_no_more() {
    let mut page = open_at(2, "/grouped?how=readwatched").await;
    let (did, sent) = page.grows().await;
    assert_eq!(loaded(&did), ["load group"; 2]);
    assert_eq!(sent, ["group"]);
}

/// Loading that again for what it has read would bring others again, and so on.
#[tokio::test(start_paused = true)]
async fn a_page_with_other_rows_each_time_is_loaded_once_more_and_not_for_ever() {
    let app = App::of(3);
    let router = app.router();
    let shown = text(ask(&router, "/?how=others", &[]).await).await;
    app.did();
    let mut page = Following::again(&router, "/?how=others", version(&shown)).await;
    for _ in 0..10 {
        page.next().await;
    }
    assert_eq!(loaded(&app.did()), ["load all"; 2]);
    app.change(Topic::Rows, |_| {});
    for _ in 0..10 {
        page.next().await;
    }
    assert_eq!(loaded(&app.did()), ["load all"; 2]);
}
