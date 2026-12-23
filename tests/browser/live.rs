//! A page that is open as something changes.

use std::time::Duration;

use serde_json::json;
use tokio::time::sleep;

use crate::chrome::Chrome;
use crate::{IDLE, app, at, did, example, shows};

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_somebody_else_does_is_shown_and_nothing_else_is_touched() {
    let (server, mut page) = at("/").await;
    page.write("#say [name=name]", "half").await;
    server.app.act("elsewhere");
    page.until(&did("elsewhere")).await;
    page.until("document.activeElement.value == 'half'").await;
    page.close().await;
}

/// It is told of what changes in its part and of nothing else, so it is loaded again as one that follows nothing is.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_an_action_did_is_shown_on_a_page_that_only_follows_a_part_of_it() {
    let (_server, mut page) = at("/still").await;
    page.press("#again button").await;
    page.settles(&format!(
        "{} && document.querySelector('#count').textContent == '1' && {IDLE}",
        did("again")
    ))
    .await;
    page.close().await;
}

/// A second after its stream ends, Datastar would open it again.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_with_nothing_left_to_follow_asks_for_nothing_more() {
    let is_over = "!('live' in document.body.dataset)";
    for (address, shown) in [
        ("/ends", "!document.querySelector('#count')"),
        (
            "/first",
            "document.querySelector('#first').textContent == 'over'",
        ),
    ] {
        let (server, mut page) = at(address).await;
        page.until(&format!("!({is_over}) && !({shown})")).await;
        server.app.act("over");
        page.until(&format!("{is_over} && {shown}")).await;
        let loads = server.app.loads();
        sleep(Duration::from_millis(2500)).await;
        assert_eq!(server.app.loads(), loads, "{address}");
        page.close().await;
    }
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_press_asks_for_what_it_changed_and_leaves_the_rest_of_every_page_alone() {
    let kitchen = example::Kitchen::default();
    kitchen.order();
    let any = ([127, 0, 0, 1], 0).into();
    let (at, running) = app::serve(any, |_| example::app(kitchen.clone()));
    let mut pass = Chrome::open(&format!("http://{at}/")).await;
    let mut grill = Chrome::open(&format!("http://{at}/stations/grill")).await;
    let opening = 6 + 5;
    for page in [&mut pass, &mut grill] {
        // What the two asked for as they opened is on both of them.
        page.settles(&format!(
            "document.querySelector('#queries ol').start == {opening}"
        ))
        .await;
        page.read("window.others = [...document.querySelectorAll('main *')].filter(el => !el.closest('#dish-2'))")
            .await;
    }
    pass.press("#step-2 button").await;
    let is_cooking = "document.querySelector('#dish-2').className == 'cooking'";
    grill.until(is_cooking).await;
    pass.settles(&format!(
        "{is_cooking} && document.activeElement == document.querySelector('#step-2 button')"
    ))
    .await;
    assert_eq!(kitchen.log.count(), opening + 2);
    assert_eq!(kitchen.log.last(2), ["dish 2", "dish 2"]);
    for mut page in [pass, grill] {
        let are_left = "window.others.every(el => el.isConnected)";
        assert_eq!(page.read(are_left).await, json!(true));
        page.close().await;
    }
    running.shutdown_background();
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_catches_up_with_a_server_that_went_away() {
    let (mut server, mut page) = at("/").await;
    server.app.act("before");
    page.until(&did("before")).await;
    server.stop();
    server.app.act("while away");
    sleep(Duration::from_millis(300)).await;
    server.start_again();
    page.until(&did("before,while away")).await;
    server.app.act("after");
    page.until(&did("before,while away,after")).await;
    page.close().await;
}

/// As on each release of an application that is one program.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_that_is_answered_as_the_server_stops_leaves_the_page() {
    let (mut server, mut page) = at("/").await;
    page.press("#here button").await;
    page.until("document.querySelector('#here').ariaBusy == 'true'")
        .await;
    server.finish();
    page.settles(&format!("{} && {IDLE}", shows("Home", "/")))
        .await;
    assert_eq!(page.read(&did("here")).await, json!(false));
    server.start_again();
    page.until(&did("here")).await;
    page.close().await;
}

/// The page asks again by itself, so there is nothing for a person to be told. What tells them of a request that failed
/// goes by `data-reopen-url`, as koan-kit-web's `Flash` does.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_restart_behind_a_proxy_is_not_told_of_as_something_that_failed() {
    let (mut server, mut page) = at("/").await;
    page.read(
        "window.failed = [], document.addEventListener('datastar-fetch', ({detail: {type, el, argsRaw}}) =>\
         type == 'error' && failed.push([argsRaw.status, el.id || el.localName, !el.dataset.reopenUrl]))",
    )
    .await;
    server.stop();
    sleep(Duration::from_millis(300)).await;
    server.stand_in();
    page.until("failed.length > 0").await;
    assert_eq!(page.read("failed[0]").await, json!(["503", "body", false]));
    server.stop();
    server.app.act("while away");
    sleep(Duration::from_millis(300)).await;
    server.start_again();
    page.until(&did("while away")).await;

    page.press("#fails button").await;
    page.until("document.querySelector('#fails').hasAttribute('data-failed')")
        .await;
    assert_eq!(page.read("failed.at(-1)[2]").await, json!(true));
    page.close().await;
}
