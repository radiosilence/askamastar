//! A list that grows as its end comes near.

use std::time::Duration;

use tokio::time::sleep;

use crate::{IDLE, at, shows};

/// How many rows there are, beside what the address says.
const ROWS: &str = "document.querySelectorAll('#rows li').length";

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_grows_as_its_end_comes_near_and_is_one_entry_in_the_history() {
    let (server, mut page) = at("/plain").await;
    page.press("#to-feed").await;
    // Five rows do not fill the window, so it goes on by itself until they do, and then waits.
    page.until(&format!("{ROWS} >= 15")).await;
    sleep(Duration::from_secs(1)).await;
    let filled = page.read(ROWS).await.as_u64().unwrap();
    assert!(filled <= 25, "{filled} rows, with nobody going down");
    page.settles(&format!(
        "{ROWS} == {filled} && scrollY == 0 && location.search == '?shown={filled}'"
    ))
    .await;
    let loads = u64::from(server.app.loads());
    assert_eq!(
        loads,
        filled / 5 * 2,
        "each length once, the one before it for each step, and the page before"
    );

    page.read("scrollTo(0, document.body.scrollHeight)").await;
    page.until(&format!("{ROWS} > {filled}")).await;
    page.go(-1).await;
    page.settles(&shows("Plain", "/plain")).await;
    page.close().await;
}

/// That the page is the one that is loaded at its address.
const AS_LOADED: &str = "(() => { const ask = new XMLHttpRequest(); ask.open('GET', location, false); ask.send(); \
     const is = new DOMParser().parseFromString(ask.responseText, 'text/html'); \
     const said = page => ['rows', 'more', 'find'].map(id => page.getElementById(id).outerHTML.replace(/\\s+/g, ' ')) \
     .concat(page.body.dataset.at, page.body.dataset.seen).join(); return said(is) == said(document); })()";

/// A step brings the rows that are new and what else is not as it was, and nothing that was there is drawn again.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_step_brings_what_is_new() {
    for first in ["/feed?shown=60", "/feed?shown=60&is_live=true"] {
        let (server, mut page) = at(first).await;
        page.until(IDLE).await;
        page.read(
            "window.row = document.querySelector('#row-3'); performance.clearResourceTimings()",
        )
        .await;
        for _ in 0..3 {
            let shown = page.read(ROWS).await;
            page.read("scrollTo(0, document.body.scrollHeight)").await;
            page.until(&format!("{ROWS} > {shown} && {IDLE}")).await;
        }
        let sent = "performance.getEntriesByType('resource').filter(({name}) => name.includes('shown=')) \
                    .map(({decodedBodySize}) => decodedBodySize)";
        page.settles(&format!(
            "window.row == document.querySelector('#row-3') && Math.max(...{sent}) < 4000"
        ))
        .await;
        page.settles(AS_LOADED).await;
        // A page that is live is followed from there.
        if first.contains("is_live") {
            server.app.act("star");
            page.settles(
                "document.querySelector('.by-path').getAttribute('aria-label') == 'Note on 1'",
            )
            .await;
        }
        page.close().await;
    }
}

/// Has the next answer wait in the browser for `window.goes()`.
const HOLDS: &str = "const ask = fetch; window.goes = null; window.fetch = async (to, how) => { window.fetch = ask; \
     const answer = await ask(to, how); await new Promise(goes => window.goes = goes); return answer; }; null";

/// What a step says is of the page as it was when it was asked for.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_step_is_asked_for_again_if_the_page_has_changed_meanwhile() {
    let (_server, mut page) = at("/feed?shown=60").await;
    page.until(IDLE).await;
    page.read(HOLDS).await;
    page.read("scrollTo(0, document.body.scrollHeight)").await;
    page.until("!!window.goes").await;
    // As an action's own answer does, to the row that those which are new come after.
    page.read(
        "document.dispatchEvent(new CustomEvent('datastar-fetch', {detail: {type: 'datastar-patch-elements', \
         el: document.body, argsRaw: {selector: '#row-59', mode: 'remove'}}})); window.goes()",
    )
    .await;
    page.settles(&format!("{ROWS} >= 65 && {IDLE} && {AS_LOADED}"))
        .await;
    page.close().await;
}

/// What is kept is not in the version, and is the server's own once it has answered.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_step_from_a_page_gone_back_to_has_what_is_kept_as_well() {
    const NTH: &str = "+document.querySelector('[data-keep]').textContent";
    let (server, mut page) = at("/feed?shown=60").await;
    page.until(&format!("{IDLE} && {NTH} == {}", server.app.loads()))
        .await;
    let first = server.app.loads();
    page.press("#to-plain").await;
    page.settles(&shows("Plain", "/plain")).await;
    page.read(HOLDS).await;
    page.go(-1).await;
    page.until(&format!("!!window.goes && {ROWS} == 60")).await;
    page.press("#more").await;
    page.settles(&format!(
        "{ROWS} >= 65 && {IDLE} && {NTH} > {first} && {AS_LOADED}"
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_that_fails_to_grow_waits_to_be_pressed() {
    let (server, mut page) = at("/feed?fails_at=10").await;
    page.until("!document.body.ariaBusy").await;
    sleep(Duration::from_secs(1)).await;
    let of = "the page, and one try, beside the page once more";
    assert_eq!(server.app.loads(), 3, "{of}");
    page.settles(&format!("{ROWS} == 5 && location.search == '?fails_at=10'"))
        .await;
    page.press("#more").await;
    page.until(
        "location.search == '?shown=10&fails_at=10' && document.body.innerText == 'no more'",
    )
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_that_grows_does_not_become_the_page_that_says_it_is_gone() {
    let (server, mut page) = at("/feed?gone_at=10").await;
    page.read("window.loaded = 'once'").await;
    page.until("!document.body.ariaBusy").await;
    sleep(Duration::from_secs(1)).await;
    let of = "the page, and one try, beside the page once more";
    assert_eq!(server.app.loads(), 3, "{of}");
    page.settles(&format!(
        "{} && {ROWS} == 5",
        shows("Feed", "/feed?gone_at=10")
    ))
    .await;
    // Whoever asks for more is told.
    page.press("#more").await;
    page.settles(&format!(
        "{} && window.loaded == 'once'",
        shows("Gone", "/feed?shown=10&gone_at=10")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn two_lists_that_fail_to_grow_are_each_tried_once() {
    let (server, mut page) = at("/feed?fails_at=10&is_double=true").await;
    page.until("!document.body.ariaBusy").await;
    sleep(Duration::from_secs(1)).await;
    let of = "the page, and one try of each, beside the page once more";
    assert_eq!(server.app.loads(), 5, "{of}");
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_goes_on_growing_after_an_action_stopped_it() {
    let (server, mut page) = at("/feed?ms=500&is_live=true").await;
    page.until("document.body.ariaBusy == 'true'").await;
    page.press("#star button").await;
    page.until(&format!("{ROWS} >= 15 && !document.body.ariaBusy"))
        .await;
    assert_eq!(server.app.done(), ["star"]);
    page.until(IDLE).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_answered_after_the_list_grew_leaves_it_as_long() {
    let (server, mut page) = at("/feed?shown=60&is_live=true").await;
    page.press("#star button").await;
    page.read("scrollTo(0, document.body.scrollHeight)").await;
    page.until(&format!("{ROWS} > 60 && {IDLE}")).await;
    page.settles(&format!("{ROWS} > 60 && scrollY > 3000"))
        .await;
    assert_eq!(server.app.done(), ["star"]);
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_post_that_leads_back_to_the_list_before_it_grew_leaves_it_as_long() {
    for is_live in [true, false] {
        let (server, mut page) = at(&format!("/feed?shown=60&is_live={is_live}")).await;
        page.until(IDLE).await;
        let entries = page.read("history.length").await;
        page.read(
            "document.addEventListener('datastar-fetch', ({detail}) => detail.type == 'datastar-go' && (window.led = true))",
        )
        .await;
        page.press("#plainly button").await;
        page.read("scrollTo(0, document.body.scrollHeight)").await;
        page.until(&format!("{ROWS} > 60 && {IDLE}")).await;
        assert!(server.app.done().is_empty(), "it grew before the answer");
        let loads = server.app.loads();
        page.until("window.led").await;
        page.settles(&format!(
            "{ROWS} > 60 && scrollY > 3000 && history.length == {entries}"
        ))
        .await;
        assert_eq!(server.app.done(), ["star"]);
        assert!(server.app.loads() > loads, "what it did is shown");
        page.close().await;
    }
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_that_leads_elsewhere_waits_to_be_pressed() {
    let (_server, mut page) = at("/feed?leaves_at=10").await;
    page.settles(&format!(
        "{} && {ROWS} == 5",
        shows("Feed", "/feed?leaves_at=10")
    ))
    .await;
    page.press("#more").await;
    page.settles(&shows("Third", "/third")).await;
    page.close().await;
}
