//! What is loaded, drawn and sent of a page for each way that a part can be on it.

mod app;
#[path = "../client/mod.rs"]
#[expect(dead_code, reason = "nothing is posted here")]
mod client;
#[path = "../client/sent.rs"]
mod sent;

use std::collections::BTreeMap;

use app::{App, Topic};
use axum::http::StatusCode;
use client::{Following, ask, text, version};

/// An open page of rows.
struct Open {
    app: App,
    page: Following,
}

async fn open(rows: u32, how: &str) -> Open {
    open_at(rows, &format!("/?how={how}")).await
}

async fn open_at(rows: u32, address: &str) -> Open {
    let app = App::of(rows);
    let router = app.router();
    let shown = text(ask(&router, address, &[]).await).await;
    let page = Following::of(&router, address, version(&shown)).await;
    let mut open = Open { app, page };
    assert_eq!(open.comes().await.1, [""; 0], "nothing has changed");
    open
}

impl Open {
    /// What has been done since this was last asked, and what the page was sent for it.
    async fn comes(&mut self) -> (Vec<String>, Vec<String>) {
        let mut sent = Vec::new();
        while let Some(said) = self.page.next().await {
            sent.extend(sent::sent(&said));
        }
        (self.app.did(), sent)
    }

    /// The same, once a row has another value and that has been told.
    async fn changes(&mut self, id: u32) -> (Vec<String>, Vec<String>) {
        let change = |rows: &mut BTreeMap<_, _>| *rows.get_mut(&id).unwrap() += 1;
        self.app.change(Topic::Row(id), change);
        self.comes().await
    }

    /// The same, once these have been told of and one after another.
    async fn change_all(
        &mut self,
        ids: impl IntoIterator<Item = u32>,
    ) -> (Vec<String>, Vec<String>) {
        for id in ids {
            self.app
                .change(Topic::Row(id), |rows| *rows.get_mut(&id).unwrap() += 1);
        }
        self.comes().await
    }

    /// The same, once there is one more.
    async fn grows(&mut self) -> (Vec<String>, Vec<String>) {
        self.app.change(Topic::Rows, |rows| {
            let next = rows.keys().max().unwrap() + 1;
            rows.insert(next, 0);
        });
        self.comes().await
    }

    /// The same, once there is one less and only that has been told of it.
    async fn loses(&mut self, id: u32) -> (Vec<String>, Vec<String>) {
        self.app.change(Topic::Row(id), |rows| {
            rows.remove(&id);
        });
        self.comes().await
    }
}

/// Those of what was `did` that were loading something.
fn loaded(did: &[String]) -> Vec<&String> {
    did.iter().filter(|did| did.starts_with("load")).collect()
}

#[tokio::test(start_paused = true)]
async fn one_of_many_is_loaded_drawn_and_sent_by_itself() {
    for how in ["read", "plain"] {
        let mut page = open(1000, how).await;
        let (did, sent) = page.changes(700).await;
        assert_eq!(did, ["load 700", "draw 700"]);
        assert_eq!(sent, ["row-700"]);
    }
}

#[tokio::test(start_paused = true)]
async fn what_was_read_already_is_drawn_and_the_rest_is_as_it_was_unless_it_changed() {
    let mut page = open(3, "read").await;
    let (did, sent) = page.grows().await;
    let drawn = ["draw 1", "draw 2", "draw 3", "draw 4"];
    assert_eq!(did, [&["load all"], &drawn[..], &["follow 4"]].concat());
    assert_eq!(sent, ["heading", "rows"]);

    let mut page = open(3, "plain").await;
    let (did, sent) = page.grows().await;
    assert_eq!(did, ["load all", "follow 4", "load 4", "draw 4"]);
    assert_eq!(sent, ["heading", "rows"]);
}

#[tokio::test(start_paused = true)]
async fn many_that_change_at_once_are_loaded_once_if_they_were_read_so() {
    for (address, all) in [("/", "load all"), ("/grouped", "load group")] {
        let mut page = open_at(1000, address).await;
        let (did, sent) = page.change_all(1..=1000).await;
        assert_eq!(loaded(&did), [all]);
        assert_eq!(sent.len(), 1, "{sent:?}");
        let (did, sent) = page.change_all(1..=3).await;
        assert_eq!(loaded(&did), ["load 1", "load 2", "load 3"]);
        assert_eq!(sent, ["row-1", "row-2", "row-3"]);
    }
    let mut page = open(20, "plain").await;
    let (did, _) = page.change_all(1..=20).await;
    assert_eq!(loaded(&did).len(), 20, "each is read by itself");
}

/// Two rows are due, and the second changes once more as the first is loaded. It is loaded after that, so the next that is told
/// of it has nothing to do. The same goes for one inside a part that is taken as the page has it.
#[tokio::test(start_paused = true)]
async fn what_was_told_of_before_one_was_loaded_is_in_it() {
    for (address, first) in [("/?how=plain", None), ("/grouped", Some(Topic::Group))] {
        let mut page = open_at(3, address).await;
        page.app.change_meanwhile(2);
        let bump = |rows: &mut BTreeMap<u32, u32>| rows.values_mut().for_each(|value| *value += 1);
        page.app.change(Topic::Row(1), bump);
        page.app.change(Topic::Row(2), |_| {});
        let is_whole = first.is_some();
        if let Some(topic) = first {
            page.app.change(topic, |_| {});
        }
        let (did, sent) = page.comes().await;
        let loaded = loaded(&did);
        assert_eq!(
            loaded,
            ["load all", "load 1", "load 2"][usize::from(!is_whole)..],
            "{address}"
        );
        assert_eq!(sent, ["row-1", "row-2"], "{address}");
    }
}

/// So is what was told of before the part was that read it, though what that is in began earlier.
#[tokio::test(start_paused = true)]
async fn what_was_told_of_before_its_group_was_loaded_is_in_it() {
    let app = App::of(3);
    let router = app.router();
    let shown = text(ask(&router, "/grouped", &[]).await).await;
    app.did();
    app.change_meanwhile(2);
    let mut page = Following::of(&router, "/grouped", version(&shown)).await;
    while page.next().await.is_some() {}
    assert_eq!(loaded(&app.did()), ["load all", "load group"]);
}

/// The one that is now around the other is told first, and finds that on the page as it was, with itself inside.
#[tokio::test(start_paused = true)]
async fn two_that_change_places_are_each_loaded_once_told() {
    let app = App::of(0);
    app.change(Topic::Rows, |rows| rows.extend([(0, 1), (1, 2), (2, 0)]));
    let router = app.router();
    let shown = text(ask(&router, "/nested", &[]).await).await;
    let mut page = Following::of(&router, "/nested", version(&shown)).await;
    while page.next().await.is_some() {}
    app.did();
    app.change(Topic::Row(2), |rows| rows.extend([(0, 2), (1, 0), (2, 1)]));
    while page.next().await.is_some() {}
    assert_eq!(loaded(&app.did()), ["load 2", "load 1"]);
    app.change(Topic::Row(0), |_| {});
    let sent = page.next().await.unwrap();
    assert!(
        sent.contains("<div id=\"nest-2\">2 <div id=\"nest-1\">1</div></div>"),
        "{sent}"
    );
}

#[tokio::test(start_paused = true)]
async fn one_that_has_gone_is_not_followed_any_more() {
    let mut page = open(3, "watched").await;
    assert_eq!(page.app.followers(), 3);
    page.app
        .change(Topic::Rows, |rows| rows.retain(|id, _| *id == 1));
    page.comes().await;
    assert_eq!(page.app.followers(), 1);
}

#[tokio::test(start_paused = true)]
async fn one_that_is_gone_is_left_to_what_it_is_in() {
    let mut page = open(3, "plain").await;
    let (did, sent) = page.loses(3).await;
    assert_eq!(did, ["load 3", "load all"]);
    assert_eq!(sent, ["heading", "no row-3"]);
}

/// One element with an `id` that no other has is how it would be found on the page.
#[tokio::test(start_paused = true)]
async fn one_that_cannot_be_found_by_itself_is_sent_with_what_it_is_in() {
    let mut page = open(3, "bare").await;
    let (did, sent) = page.changes(2).await;
    assert_eq!(did, ["load 2", "draw 2"]);
    assert_eq!(sent, ["rows"]);

    let mut page = open(3, "twice").await;
    let (did, sent) = page.changes(1).await;
    assert_eq!(did, ["load 1", "draw 1", "load 1", "draw 1"]);
    assert_eq!(sent, ["page"]);
    assert_eq!(page.changes(2).await.1, ["row-2"]);
}

#[tokio::test(start_paused = true)]
async fn one_in_the_block_of_a_filter_is_loaded_by_itself_if_that_passes_it_on() {
    let mut page = open(3, "passed").await;
    for _ in 0..2 {
        let (did, sent) = page.changes(2).await;
        assert_eq!(did, ["load 2", "draw 2"]);
        assert_eq!(sent, ["row-2"]);
    }
    let (did, sent) = page.grows().await;
    assert_eq!(did, ["load all", "follow 4", "load 4", "draw 4"]);
    assert_eq!(sent, ["heading", "rows"]);
    assert_eq!(page.changes(4).await.0, ["load 4", "draw 4"]);

    let mut page = open(2, "gathered").await;
    let (did, sent) = page.changes(2).await;
    assert_eq!(did, ["load all", "load 1", "draw 1", "load 2", "draw 2"]);
    assert_eq!(sent, ["row-2"]);
}

#[tokio::test(start_paused = true)]
async fn one_that_is_written_as_the_page_loads_is_loaded_with_it() {
    let mut page = open(2, "early").await;
    for _ in 0..2 {
        let (did, sent) = page.changes(2).await;
        assert_eq!(did, ["load all", "load 1", "draw 1", "load 2", "draw 2"]);
        assert_eq!(sent, ["row-2"]);
    }
}

#[tokio::test(start_paused = true)]
async fn one_that_is_kept_is_the_browsers() {
    let mut page = open(3, "kept").await;
    let (did, sent) = page.changes(2).await;
    assert!(did.is_empty() && sent.is_empty(), "{did:?}, {sent:?}");
    assert_eq!(page.grows().await.1, ["heading"]);
}

/// A field has no end tag, so what comes next is not in it.
#[tokio::test(start_paused = true)]
async fn one_beside_what_is_kept_is_the_pages() {
    let mut page = open(3, "beside").await;
    for id in [1, 3] {
        let (did, sent) = page.changes(id).await;
        assert_eq!(did, [format!("load {id}"), format!("draw {id}")]);
        assert_eq!(sent, [format!("row-{id}")]);
    }
    assert_eq!(page.grows().await.1, ["heading", "4", "row-4"]);
}

/// What it follows cannot be asked if it has changed.
#[tokio::test(start_paused = true)]
async fn one_that_follows_a_stream_is_loaded_whenever_what_it_is_in_is() {
    let mut page = open(2, "watched").await;
    let (did, _) = page.grows().await;
    assert_eq!(loaded(&did).len(), 4, "{did:?}");
}

/// A stream cannot say if any has changed between when they were read and when it was asked for.
#[tokio::test(start_paused = true)]
async fn many_that_were_read_together_and_follow_a_stream_are_read_together_again() {
    let app = App::of(300);
    let router = app.router();
    let shown = text(ask(&router, "/?how=readwatched", &[]).await).await;
    app.did();
    let mut page = Following::of(&router, "/?how=readwatched", version(&shown)).await;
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

/// An action on such a page shows what it did by loading it, which one that is told of all that changes has no need of.
#[tokio::test]
async fn a_page_says_if_it_follows_more_than_its_parts() {
    let router = App::of(1).router();
    for (address, expected) in [
        ("/?how=plain", " data-live=\"page\" "),
        ("/?how=plain&still=true", " data-live=\"parts\" "),
    ] {
        let page = text(ask(&router, address, &[]).await).await;
        assert!(page.contains(expected), "{page}");
    }
    let page = text(ask(&App::of(0).router(), "/?still=true", &[]).await).await;
    assert!(!page.contains("data-live"), "{page}");
}

#[tokio::test(start_paused = true)]
async fn a_page_whose_last_part_has_gone_is_sent_without_it_before_it_is_over() {
    let app = App::of(1);
    let router = app.router();
    let address = "/?how=plain&still=true";
    let shown = text(ask(&router, address, &[]).await).await;
    app.change(Topic::Rows, BTreeMap::clear);
    let follow = async |version: &str| {
        let headers = [client::IN_PLACE, ("last-event-id", version)];
        ask(&router, address, &headers).await
    };
    let sent = text(follow(version(&shown)).await).await;
    assert!(sent.contains("<!doctype") && !sent.contains("row-1"));
    assert!(!sent.contains("data-live"), "{sent}");
    let answer = follow(version(&sent)).await;
    assert_eq!(answer.status(), StatusCode::NO_CONTENT);
}

#[tokio::test(start_paused = true)]
async fn a_page_that_connects_again_loads_everything() {
    let app = App::of(2);
    let router = app.router();
    let shown = text(ask(&router, "/?how=plain", &[]).await).await;
    for _ in 0..2 {
        app.did();
        let mut page = Following::of(&router, "/?how=plain", version(&shown)).await;
        assert!(page.next().await.is_none());
        assert_eq!(loaded(&app.did()).len(), 3);
    }
}

#[tokio::test(start_paused = true)]
async fn one_in_the_answer_of_a_handler_is_the_view_it_is() {
    let app = App::of(1);
    let answer = ask(&app.router(), "/answer", &[]).await;
    assert_eq!(answer.status(), StatusCode::OK);
    assert!(text(answer).await.contains("<li id=\"row-1\">0</li>"));
}
