//! A server that is away, as it is for a moment on each release and for as long as a phone has no signal.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{Value, json};
use tokio::time::sleep;

use crate::app::Server;
use crate::chrome::Chrome;
use crate::{IDLE, at, did, shows};

/// Has the page stay, and notes what it was told of: what asked, and for what.
pub const STAYS: &str = "window.told = []; document.addEventListener('datastar-fetch', evt => \
     evt.detail.type == 'datastar-unreached' && (evt.preventDefault(), \
     window.told.push([evt.detail.el.id || evt.detail.el.localName, new URL(evt.detail.argsRaw.to).pathname])))";

/// Its list grows by itself, which its address says.
const FEED: &str =
    "document.querySelector('#heading')?.textContent == 'Feed' && location.pathname == '/feed'";

/// Stops it, or has a proxy say that it is away.
async fn take_away(server: &mut Server, is_behind_a_proxy: bool) {
    server.stop();
    if is_behind_a_proxy {
        sleep(Duration::from_millis(300)).await;
        server.stand_in(StatusCode::SERVICE_UNAVAILABLE);
    }
}

async fn bring_back(server: &mut Server) {
    server.stop();
    sleep(Duration::from_millis(300)).await;
    server.start_again();
}

/// A page that stayed and said nothing would look as if nothing had been pressed.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_visit_that_nothing_answers_is_left_to_the_browser() {
    for is_behind_a_proxy in [false, true] {
        let (mut server, mut page) = at("/plain").await;
        take_away(&mut server, is_behind_a_proxy).await;
        page.press("#to-third").await;
        page.until("location.protocol == 'chrome-error:'").await;
        page.close().await;
    }
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_that_says_so_stays_where_nothing_answers_a_visit() {
    for is_behind_a_proxy in [false, true] {
        let (mut server, mut page) = at("/plain").await;
        page.read(STAYS).await;
        page.write("#say input[aria-label]", "half a word").await;
        take_away(&mut server, is_behind_a_proxy).await;
        page.press("#to-third").await;
        page.until("window.told.length > 0").await;
        page.settles(&format!(
            "{} && {IDLE} && document.querySelector('#say input[aria-label]').value == 'half a word'",
            shows("Plain", "/plain")
        ))
        .await;
        assert_eq!(page.read("window.told").await, json!([["body", "/third"]]));
        bring_back(&mut server).await;
        page.press("#to-third").await;
        page.until(&shows("Third", "/third")).await;
        page.close().await;
    }
}

/// Cloudflare has statuses of its own for it. Another error is an answer, and is the browser's to show.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_stays_whichever_way_a_proxy_says_that_the_server_is_away() {
    let (mut server, mut page) = at("/plain").await;
    page.read(STAYS).await;
    for status in [502, 503, 504, 520, 521, 522, 523, 524, 530] {
        server.stop();
        sleep(Duration::from_millis(300)).await;
        server.stand_in(StatusCode::from_u16(status).unwrap());
        page.read("window.told = []").await;
        page.press("#to-third").await;
        page.until("window.told?.length > 0").await;
        page.settles(&format!("{} && {IDLE}", shows("Plain", "/plain")))
            .await;
    }
    server.stop();
    sleep(Duration::from_millis(300)).await;
    server.stand_in(StatusCode::from_u16(525).unwrap());
    page.press("#to-third").await;
    page.until("!window.told").await;
    page.close().await;
}

/// The page that they went back to is on the screen by then, so that is the one that stays.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_that_is_gone_back_to_stays_where_nothing_answers() {
    let (mut server, mut page) = at("/plain").await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.read(STAYS).await;
    take_away(&mut server, false).await;
    page.go(-1).await;
    page.until("window.told.length > 0").await;
    page.settles(&format!("{} && {IDLE}", shows("Plain", "/plain")))
        .await;
    assert_eq!(page.read("window.told").await, json!([["body", "/plain"]]));
    bring_back(&mut server).await;
    page.go(1).await;
    page.settles(&format!("{} && {IDLE}", shows("Third", "/third")))
        .await;
    page.close().await;
}

/// One that is no longer in the page's memory is not. The address and the place in the history are its own by the time
/// that it is asked for.
/// Each place in the history, without its title, which Chrome puts there some time after the page has it.
fn places(history: &Value) -> Vec<(&Value, &Value)> {
    let entries = history["entries"].as_array().unwrap().iter();
    entries.map(|each| (&each["id"], &each["url"])).collect()
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_that_stays_as_somebody_goes_back_has_its_place_in_the_history() {
    let (mut server, mut page) = at("/plain").await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.press("#to-feed").await;
    page.until(FEED).await;
    page.go(-1).await;
    page.until(&shows("Third", "/third")).await;
    page.read(STAYS).await;
    take_away(&mut server, false).await;
    let before = page.ask("Page.getNavigationHistory", json!({})).await;
    let index = usize::try_from(before["currentIndex"].as_u64().unwrap()).unwrap();
    for to in [index - 1, index + 1] {
        page.read("window.told = []; document.body.pages.clear()")
            .await;
        let entry = json!({"entryId": before["entries"][to]["id"]});
        page.ask("Page.navigateToHistoryEntry", entry).await;
        page.until("window.told.length > 0").await;
        page.settles(&format!("{} && {IDLE}", shows("Third", "/third")))
            .await;
        let now = page.ask("Page.getNavigationHistory", json!({})).await;
        assert_eq!(now["currentIndex"], before["currentIndex"]);
        assert_eq!(places(&now), places(&before));
    }
    bring_back(&mut server).await;
    page.go(-1).await;
    page.until(&shows("Plain", "/plain")).await;
    page.go(2).await;
    page.until(FEED).await;
    page.close().await;
}

/// The address is still that of the page they were going back to, which has not come.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_that_stays_as_a_link_is_pressed_on_the_way_back_has_its_address() {
    let slow = "/slow?is_held=true";
    let server = Server::start();
    server.app.answer();
    let mut page = Chrome::open(&server.address(slow)).await;
    page.until(&shows("Slow", slow)).await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.read(STAYS).await;
    server.app.hold();
    page.read("document.body.pages.clear()").await;
    page.go(-1).await;
    page.press("#to-restarting").await;
    page.until("window.told.length > 0").await;
    page.settles(&format!("{} && {IDLE}", shows("Third", "/third")))
        .await;
    page.close().await;
}

/// Its own entry goes with those after it, as somebody goes to a part of it on the way back.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_that_stays_without_its_place_in_the_history_has_another() {
    let slow = "/slow?is_held=true";
    let mut server = Server::start();
    server.app.answer();
    let mut page = Chrome::open(&server.address(slow)).await;
    page.until(&shows("Slow", slow)).await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.read(STAYS).await;
    server.app.hold();
    page.read("document.body.pages.clear()").await;
    page.go(-1).await;
    page.read("location.hash = 'heading'").await;
    take_away(&mut server, false).await;
    page.until("window.told.length > 0").await;
    page.settles(&format!(
        "{} && {IDLE} && history.state?.y === scrollY",
        shows("Third", "/third")
    ))
    .await;
    page.close().await;
}

/// The page is sent whole then, and it is not one that a link led to.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_typed_stays_as_the_server_is_back() {
    let (mut server, mut page) = at("/").await;
    page.read(STAYS).await;
    take_away(&mut server, false).await;
    page.write("#search input", "item 1").await;
    page.until("window.told.length > 0").await;
    page.press("#to-third").await;
    page.until("window.told.at(-1)[1] == '/third'").await;
    server.app.act("while away");
    bring_back(&mut server).await;
    page.until(&did("while away")).await;
    page.settles("document.querySelector('#search input').value == 'item 1'")
        .await;
    page.close().await;
}

/// What it did is done, whatever becomes of the page that it leads to.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_that_leads_where_nothing_answers_is_known_from_a_visit() {
    let (server, mut page) = at("/plain").await;
    page.read(STAYS).await;
    page.press("#restarts button").await;
    page.until("window.told.length > 0").await;
    page.settles(&format!("{} && {IDLE}", shows("Plain", "/plain")))
        .await;
    assert_eq!(
        page.read("window.told").await,
        json!([["restarts", "/restarting"]])
    );
    assert_eq!(server.app.done(), ["restarts"]);
    page.close().await;
}

/// What was typed stays, whatever is said.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_search_that_nothing_answers_is_told_of() {
    let (mut server, mut page) = at("/").await;
    page.read(STAYS).await;
    take_away(&mut server, false).await;
    page.write("#search input", "item 1").await;
    page.until("window.told.length > 0").await;
    page.settles(&format!(
        "{} && document.querySelector('#search input').value == 'item 1'",
        shows("Home", "/")
    ))
    .await;
    assert_eq!(page.read("window.told[0]").await, json!(["body", "/"]));
    page.close().await;
}

/// It has the status of a proxy's answer, and words that are the application's own.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_error_of_the_applications_own_is_shown() {
    let (_server, mut page) = at("/plain").await;
    page.read(STAYS).await;
    page.press("#to-closed").await;
    page.until("document.body.innerText == 'Closed on Sundays.'")
        .await;
    page.close().await;
}

/// It is given up while the page asks whether the server is there.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_visit_that_is_given_up_has_the_page_followed_again() {
    let (_server, mut page) = at("/").await;
    page.read(
        "const ask = fetch; window.fetch = (to, how) => how?.method != 'HEAD' ? ask(to, how) \
         : new Promise((_, fail) => (window.asked = true, how.signal.onabort = fail)); null",
    )
    .await;
    page.press("#to-away").await;
    page.until("window.asked").await;
    page.press("#fails button").await;
    page.until(
        "document.querySelector('#fails').dataset.failed != null && !document.body.ariaBusy",
    )
    .await;
    page.close().await;
}

/// To a visit, a redirect to another site fails as a server that is away does. An older browser cannot join two signals.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_address_that_leads_to_another_site_is_not_taken_for_one_that_nothing_answers() {
    for browser in ["null", "delete AbortSignal.any"] {
        let (_server, mut page) = at("/plain").await;
        page.read(browser).await;
        page.read(STAYS).await;
        page.press("#to-away").await;
        page.until("document.title == 'Away'").await;
        page.close().await;
    }
}
