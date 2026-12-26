//! A page that is open as something changes.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::json;
use tokio::time::sleep;

use crate::chrome::Chrome;
use crate::{IDLE, app, at, did, example, list, shows};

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

/// The rows are the elements that they were, with what the browser alone knows of them, whichever of them moved.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_moves_keeps_its_focus_and_what_is_typed_and_open_in_it() {
    let (server, mut page) = at("/order").await;
    page.press("#row-b summary").await;
    page.press("#row-d summary").await;
    page.write("#row-d input", "half").await;
    page.read(
        "window.orders = 0, window.rows = [...document.querySelectorAll('#rows li')],\
         document.addEventListener('datastar-fetch', ({detail}) => orders += detail.type == 'datastar-order')",
    )
    .await;
    let acts = [
        ("d", "dabc"),
        ("c", "cdab"),
        ("b", "bcda"),
        ("e", "ebcda"),
        ("a", "aebcd"),
    ];
    for (nth, (name, order)) in acts.into_iter().enumerate() {
        server.app.act(name);
        page.until(&format!(
            "[...document.querySelectorAll('#rows li')].map(li => li.id.slice(-1)).join('') == '{order}'\
             && document.querySelector('#row-b summary').textContent == '{} done'",
            nth + 1
        ))
        .await;
        let same = "document.activeElement == document.querySelector('#row-d input') && document.activeElement.value == 'half'\
             && rows.every(row => row.isConnected)\
             && [...document.querySelectorAll('#rows [open]')].map(open => open.closest('li').id).sort().join() == 'row-b,row-d'\
             && [...document.querySelectorAll('#rows li')].every(row => row.previousSibling.nodeType == 3)";
        assert_eq!(page.read(same).await, json!(true), "after {name}");
    }
    assert_eq!(page.read("orders").await, json!(4), "the rows are not sent");
    // As while one is dragged about.
    page.read("document.querySelector('#rows').setAttribute('data-ignore-morph', '')")
        .await;
    server.app.act("c");
    page.until("orders == 5").await;
    let is_left = "document.querySelector('#rows li').id == 'row-a'";
    assert_eq!(page.read(is_left).await, json!(true));
    page.close().await;
}

/// One that has more in it than letters and digits is found by it all the same.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_is_put_moved_and_taken_out_by_whatever_its_id_is() {
    let (server, mut page) = at("/named").await;
    page.read(
        "window.sent = [], document.addEventListener('datastar-fetch', ({detail}) => \
         detail.type.startsWith('datastar-') && sent.push(detail.argsRaw.elements ?? ''))",
    )
    .await;
    for (nth, (name, rows)) in [
        ("a", "a"),
        ("b", "ba"),
        ("c", "cba"),
        ("a", "acb"),
        ("-c", "ab"),
        ("b", "ba"),
    ]
    .into_iter()
    .enumerate()
    {
        if nth == 2 {
            // The first of them are shorter with the list around them.
            page.read("sent = []").await;
        }
        server.app.act(name);
        page.until(&format!(
            "[...document.querySelectorAll('#rows li')].map(li => li.textContent).join('') == '{rows}'"
        ))
        .await;
    }
    let is_alone = "sent.length >= 4 && !sent.some(elements => elements.includes('id=\"rows\"'))";
    assert_eq!(page.read(is_alone).await, json!(true));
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
    let db = list();
    let any = ([127, 0, 0, 1], 0).into();
    let (at, running) = app::serve(any, |_| example::app(db.clone()));
    let mut list = Chrome::open(&format!("http://{at}/")).await;
    let mut task = Chrome::open(&format!("http://{at}/tasks/6")).await;
    let opening = 3 + 2;
    for page in [&mut list, &mut task] {
        // What the two asked for as they opened is on both of them.
        page.settles(&format!(
            "document.querySelector('#queries ol').start == {opening}"
        ))
        .await;
        page.read("window.others = [...document.querySelectorAll('main *')].filter(el => !el.closest('#step-5'))")
            .await;
    }
    list.press("#step-5 button").await;
    let is_ticked = "document.querySelector('#step-5 button').ariaChecked == 'true'";
    task.until(is_ticked).await;
    list.settles(&format!(
        "{is_ticked} && document.activeElement == document.querySelector('#step-5 button')"
    ))
    .await;
    assert_eq!(db.log.count(), opening + 2);
    assert_eq!(db.log.last(2), ["step 5", "step 5"]);
    for mut page in [list, task] {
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
    // The form is busy before the server has heard of it.
    while server.app.asked() == 0 {
        sleep(Duration::from_millis(5)).await;
    }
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
    server.stand_in(StatusCode::SERVICE_UNAVAILABLE);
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
