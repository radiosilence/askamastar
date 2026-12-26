//! A page that is open while the application is deployed.

use serde_json::json;

use crate::app::Server;
use crate::chrome::Chrome;
use crate::{IDLE, at, did, shows};

/// Notes on the document that it is this one, and what it is told of.
const NOTED: &str = "window.loaded = 'once'; window.told = []; document.addEventListener('datastar-fetch', evt => \
     evt.detail.type == 'datastar-outdated' && window.told.push(new URL(evt.detail.argsRaw.to).pathname))";

/// Has the page be shown in place all the same.
const PUT_OFF: &str = "document.addEventListener('datastar-fetch', evt => \
     evt.detail.type == 'datastar-outdated' && evt.preventDefault())";

async fn opened() -> (Server, Chrome) {
    let (server, mut page) = at("/released/one").await;
    page.until("window.ran?.length == 2").await;
    page.read(NOTED).await;
    (server, page)
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_with_a_newer_script_is_loaded_whole() {
    let (server, mut page) = opened().await;
    page.press("#to-two").await;
    page.settles(&format!(
        "{} && {IDLE} && window.loaded == 'once'",
        shows("two", "/released/two")
    ))
    .await;
    server.app.deploy();
    page.press("#to-one").await;
    page.settles(&format!(
        "{} && {IDLE} && !window.loaded && window.ran?.includes('v1')",
        shows("one", "/released/one")
    ))
    .await;
    // This document has the new script, so the next visit is in place again.
    page.read(NOTED).await;
    page.press("#to-two").await;
    page.settles(&format!(
        "{} && {IDLE} && window.loaded == 'once'",
        shows("two", "/released/two")
    ))
    .await;
    page.close().await;
}

/// The `<head>` names the new script from the first visit on, and the old one is still what runs.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_that_puts_a_new_release_off_is_told_of_it_at_each_visit() {
    let (server, mut page) = opened().await;
    page.read(PUT_OFF).await;
    server.app.deploy();
    for (link, name) in [("#to-two", "two"), ("#to-one", "one")] {
        page.press(link).await;
        page.settles(&format!(
            "{} && {IDLE} && window.loaded && document.querySelector('head script[src=\"/release.js?v1\"]') != null",
            shows(name, &format!("/released/{name}"))
        ))
        .await;
    }
    assert_eq!(
        page.read("window.told").await,
        json!(["/released/two", "/released/one"])
    );
    page.close().await;
}

/// So it needs no page to be loaded for it.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_stylesheet_applies_as_it_arrives() {
    let (server, mut page) = opened().await;
    let release = |n: u32| {
        format!(
            "getComputedStyle(document.querySelector('#heading')).getPropertyValue('--release').trim() == 'v{n}'"
        )
    };
    page.until(&release(0)).await;
    page.read(PUT_OFF).await;
    server.app.deploy();
    page.press("#to-two").await;
    page.settles(&format!("window.loaded && {}", release(1)))
        .await;
    server.app.deploy();
    server.app.act("something");
    page.settles(&format!("window.loaded && {}", release(2)))
        .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn nothing_typed_is_lost_to_a_new_release_before_the_page_is_left() {
    let (server, mut page) = opened().await;
    server.app.deploy();
    page.write("#say input", "half a word").await;
    server.app.act("something");
    page.until(&did("something")).await;
    page.write("#search input", "a").await;
    page.until(&shows("one", "/released/one?q=a")).await;
    page.press("#stay").await;
    page.until(&shows("one", "/released/one?q=stays")).await;
    page.settles(&format!(
        "{IDLE} && window.loaded && !window.told.length && document.querySelector('#say input').value == 'half a word'"
    ))
    .await;
    page.press("#to-two").await;
    page.settles(&format!(
        "{} && !window.loaded",
        shows("two", "/released/two")
    ))
    .await;
    page.close().await;
}

/// Its own scripts are for that page to have, and are of no newer release.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_with_one_more_script_is_shown_in_place() {
    let (_server, mut page) = opened().await;
    page.press("#to-more").await;
    page.settles(&format!(
        "{} && {IDLE} && window.loaded && !window.told.length",
        shows("more", "/released/more")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_version_is_a_query_or_a_hash_in_the_name() {
    let (_server, mut page) = opened().await;
    for (old, new, is_newer) in [
        ("/a.js?v=1", "/a.js?v=2", true),
        ("/a.js?x=1&v=1", "/a.js?x=1&v=2", true),
        ("/a.js?1a2b", "/a.js?3c4d", true),
        ("/a.1a2b3c4d.js", "/a.5e6f7a8b.js", true),
        ("/my-app-DkWbQxzA.js", "/my-app-B-x3k_2a.js", true),
        ("/a.js", "/a.js", false),
        ("/a.js", "/b.js", false),
        ("/a.js?v=1", "/b.js?v=2", false),
        ("/js?id=A", "/js?id=B", false),
        ("/page-settings1.js", "/page-settings2.js", false),
        ("/page-setting1.js", "/page-setting2.js", false),
        ("/page-Settings.js", "/page-MyPlayer.js", false),
        ("/jquery-datepicker.js", "/jquery-validation.js", false),
        ("/a.1a2b3c4d.js", "/b.5e6f7a8b.js", false),
    ] {
        let script =
            format!("<html><head><script src='{new}'></script></head><body></body></html>");
        let newer = page
            .read(&format!(
                "document.body.loaded = [{}], document.body.renews({})",
                json!(old),
                json!(script)
            ))
            .await;
        assert_eq!(newer, json!(is_newer), "{old} {new}");
    }
    page.close().await;
}

/// Going back shows the page as it was left before the server is asked, so it has that address by then.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn going_back_to_a_page_with_a_newer_script_loads_it_whole_where_it_was_scrolled_to() {
    for is_stored in [true, false] {
        let (server, mut page) = opened().await;
        page.press("#to-long").await;
        page.until(&shows("long", "/released/long")).await;
        page.read("scrollTo(0, 900)").await;
        page.press("#to-two").await;
        page.settles(&format!("{} && {IDLE}", shows("two", "/released/two")))
            .await;
        if !is_stored {
            page.read("document.body.pages.clear()").await;
        }
        // What is written on the page that is left is nothing to the one gone back to.
        page.write("#note", "half a word").await;
        server.app.deploy();
        page.go(-1).await;
        page.settles(&format!(
            "{} && {IDLE} && !window.loaded && window.ran?.includes('v1') && scrollY == 900",
            shows("long", "/released/long")
        ))
        .await;
        page.go(-1).await;
        page.until(&shows("one", "/released/one")).await;
        page.close().await;
    }
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn going_back_to_text_that_was_typed_leaves_it_there() {
    let (server, mut page) = opened().await;
    page.write("#note", "half a word").await;
    page.press("#to-two").await;
    page.until(&shows("two", "/released/two")).await;
    server.app.deploy();
    page.go(-1).await;
    page.settles(&format!(
        "{} && {IDLE} && window.loaded == 'once' && !window.told.length && document.querySelector('#note').value == 'half a word'",
        shows("one", "/released/one")
    ))
    .await;
    page.press("#to-two").await;
    page.settles(&format!(
        "{} && !window.loaded",
        shows("two", "/released/two")
    ))
    .await;
    page.close().await;
}

/// It answers with the page that it was asked for on, which has moved. A page that is followed only in part is asked for
/// again then, and its stream would lead there as well, by a second visit.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_that_leads_to_a_page_with_a_newer_script_has_it_loaded_whole() {
    let (server, mut page) = opened().await;
    page.press("#to-draft").await;
    page.settles(&format!(
        "{} && {IDLE} && window.loaded == 'once' && document.body.dataset.live != 'page' && 'live' in document.body.dataset",
        shows("draft", "/released/draft")
    ))
    .await;
    page.read("document.addEventListener('datastar-fetch', evt => evt.detail.type == 'datastar-outdated' && (sessionStorage.told = (sessionStorage.told ?? '') + new URL(evt.detail.argsRaw.to).pathname))")
        .await;
    server.app.deploy();
    page.press("#leave button").await;
    page.settles(&format!(
        "{} && {IDLE} && !window.loaded && window.ran?.includes('v1')",
        shows("two", "/released/two")
    ))
    .await;
    assert_eq!(server.app.done(), ["left"]);
    assert_eq!(
        page.read("sessionStorage.told").await,
        json!("/released/two")
    );
    page.close().await;
}

/// As the reference has it, with the element that this page has from there.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_that_plays_something_stays_and_says_that_there_is_a_new_version() {
    let (server, mut page) = opened().await;
    page.read("Object.defineProperty(document.querySelector('audio'), 'paused', {value: false})")
        .await;
    server.app.deploy();
    for (link, name) in [("#to-two", "two"), ("#to-one", "one")] {
        page.press(link).await;
        page.settles(&format!(
            "{} && {IDLE} && window.loaded == 'once' && document.querySelector('output').textContent.startsWith('There is a new version')",
            shows(name, &format!("/released/{name}"))
        ))
        .await;
    }
    page.close().await;
}
