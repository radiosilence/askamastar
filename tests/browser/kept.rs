//! What is kept for as long as its page is open, and what a sign-out leaves.

use std::time::Duration;

use serde_json::json;
use tokio::time::sleep;

use crate::{IDLE, at, did, shows};

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_kept_outlives_the_page_being_drawn_again_and_not_the_page() {
    let (mut server, mut page) = at("/").await;
    page.read("document.querySelector('dialog').show()").await;
    page.press("#read").await;
    let kept = "document.querySelector('dialog').open && document.querySelector('#said').textContent == 'read since'";
    page.until(kept).await;

    server.app.act("one");
    page.until(&did("one")).await;
    page.until(kept).await;

    // The whole page is sent to one that has missed something.
    server.stop();
    server.app.act("two");
    sleep(Duration::from_millis(300)).await;
    server.start_again();
    page.until(&did("one,two")).await;
    page.settles(kept).await;

    // It can still be patched.
    page.read("document.querySelector('#said').textContent = 'changed'")
        .await;
    page.press("#read").await;
    page.until(kept).await;

    page.write("#search input", "item").await;
    page.until(&shows("Home", "/?q=item")).await;
    page.until(kept).await;

    page.press("#to-plain").await;
    page.until(&shows("Plain", "/plain")).await;
    let dialog =
        "[document.querySelector('dialog').open, document.querySelector('#said').textContent]";
    assert_eq!(page.read(dialog).await, json!([false, "as drawn"]));
    assert_eq!(page.read("document.title").await, json!("Plain"));
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_kept_does_not_follow_a_search_to_another_page() {
    let (_server, mut page) = at("/plain").await;
    page.press("#read").await;
    let said = |text: &str| format!("document.querySelector('#said').textContent == '{text}'");
    page.until(&said("read since")).await;
    page.write("#search input", "item").await;
    page.until(&shows("Home", "/?q=item")).await;
    page.settles(&said("as drawn")).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_kept_can_be_patched_with_something_that_is_kept() {
    let (_server, mut page) = at("/").await;
    page.press("#nest").await;
    page.settles("document.querySelector('#said #inner') != null")
        .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_attribute_of_the_body_can_patch_what_is_kept() {
    let (_server, mut page) = at("/").await;
    page.read("document.body.dispatchEvent(new CustomEvent('read-in')) && null")
        .await;
    page.settles("document.querySelector('#said').textContent == 'read since'")
        .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_kept_does_not_outlive_a_sign_out() {
    let (_server, mut page) = at("/").await;
    page.press("#read").await;
    let said = |text: &str| format!("document.querySelector('#said').textContent == '{text}'");
    page.until(&said("read since")).await;
    page.press("#sign-out button").await;
    page.settles(&said("as drawn")).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_typed_does_not_outlive_a_sign_out() {
    let gone = "document.querySelector('#note').value == '' && document.querySelector('#said').textContent == 'as drawn'";
    for sign_out in [
        "#sign-out button",
        "#sign-out-layered button",
        "#to-sign-out",
    ] {
        let (_server, mut page) = at("/").await;
        page.press("#read").await;
        page.write("#note", "private").await;
        page.press(sign_out).await;
        page.settles(gone).await;
        page.close().await;
    }
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn going_elsewhere_during_a_sign_out_leaves_nothing_behind() {
    let gone = "document.querySelector('#note').value == ''";
    let (_server, mut page) = at("/").await;
    page.write("#note", "private").await;
    page.press("#sign-out button").await;
    page.write("#search input", "item").await;
    page.until(gone).await;
    page.settles(gone).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_the_browser_did_not_leave_after_all_can_still_be_left() {
    let (server, mut page) = at("/third").await;
    page.read("window.loaded = 'once'").await;
    page.press("#afresh button").await;
    page.until(IDLE).await;
    sleep(Duration::from_millis(300)).await;
    assert_eq!(server.app.done(), ["afresh"]);
    page.until(&shows("Third", "/third")).await;
    page.press("#to-plain").await;
    page.until(&shows("Plain", "/plain")).await;
    // Nothing is read into a page that somebody may have signed out of.
    assert_eq!(page.read("window.loaded ?? null").await, json!(null));
    page.close().await;
}
