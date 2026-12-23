//! A server that is away, as it is for a moment on each release and for as long as a phone has no signal.

use std::time::Duration;

use serde_json::json;
use tokio::time::sleep;

use crate::app::Server;
use crate::{IDLE, at, shows};

/// Has the page stay, and notes what it was told of: what asked, and for what.
const STAYS: &str = "window.told = []; document.addEventListener('datastar-fetch', evt => \
     evt.detail.type == 'datastar-unreached' && (evt.preventDefault(), \
     window.told.push([evt.detail.el.id || evt.detail.el.localName, new URL(evt.detail.argsRaw.to).pathname])))";

/// Stops it, or has a proxy say that it is away.
async fn take_away(server: &mut Server, is_behind_a_proxy: bool) {
    server.stop();
    if is_behind_a_proxy {
        sleep(Duration::from_millis(300)).await;
        server.stand_in();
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
    for (is_behind_a_proxy, shown) in [
        (false, "location.protocol == 'chrome-error:'"),
        (
            true,
            "location.pathname == '/third' && !document.querySelector('#heading')",
        ),
    ] {
        let (mut server, mut page) = at("/plain").await;
        take_away(&mut server, is_behind_a_proxy).await;
        page.press("#to-third").await;
        page.until(shown).await;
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

/// The address and the place in the history are the other page's by the time that it is asked for.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_that_stays_as_somebody_goes_back_has_its_place_in_the_history() {
    let (mut server, mut page) = at("/plain").await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.press("#to-feed").await;
    page.until(&shows("Feed", "/feed")).await;
    page.go(-1).await;
    page.until(&shows("Third", "/third")).await;
    page.read(STAYS).await;
    take_away(&mut server, false).await;
    let before = page.ask("Page.getNavigationHistory", json!({})).await;
    let index = usize::try_from(before["currentIndex"].as_u64().unwrap()).unwrap();
    for to in [index - 1, index + 1] {
        page.read("window.told = []").await;
        let entry = json!({"entryId": before["entries"][to]["id"]});
        page.ask("Page.navigateToHistoryEntry", entry).await;
        page.until("window.told.length > 0").await;
        page.settles(&format!("{} && {IDLE}", shows("Third", "/third")))
            .await;
        let now = page.ask("Page.getNavigationHistory", json!({})).await;
        assert_eq!(now["currentIndex"], before["currentIndex"]);
        assert_eq!(now["entries"], before["entries"]);
    }
    bring_back(&mut server).await;
    page.go(-1).await;
    page.until(&shows("Plain", "/plain")).await;
    page.go(2).await;
    page.until(&shows("Feed", "/feed")).await;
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

/// To a visit, a redirect to another site fails as a server that is away does.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_address_that_leads_to_another_site_is_not_taken_for_one_that_nothing_answers() {
    let (_server, mut page) = at("/plain").await;
    page.read(STAYS).await;
    page.press("#to-away").await;
    page.until("document.title == 'Away'").await;
    page.close().await;
}
