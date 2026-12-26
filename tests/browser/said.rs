//! What an action says that it did.

use serde_json::json;

use crate::{IDLE, app, at, shows};

/// Presses `button` and then `link`, if there is one, on the page at `path`. Checks that what the action says is said
/// once, of what posted it, on the page `heading` at `there`, and that the page took it for nothing but text.
async fn is_told(path: &str, button: &str, link: Option<&str>, (heading, there): (&str, &str)) {
    let (_server, mut page) = at(path).await;
    page.read(
        "window.heard = []; document.addEventListener('datastar-fetch', ({detail: {type, el, argsRaw}}) => \
         type == 'datastar-said' && window.heard.push([el.id, argsRaw, document.querySelector('#heading').textContent]))",
    )
    .await;
    page.press(button).await;
    if let Some(link) = link {
        page.press(link).await;
    }
    // Added to at each event, by something on the page that the next one has its own of.
    let words = json!(app::WORDS);
    page.settles(&format!(
        "{} && {IDLE} && !window.ran && document.querySelector('#heard').textContent == {words}",
        shows(heading, there)
    ))
    .await;
    let from = button.trim_start_matches('#').trim_end_matches(" button");
    assert_eq!(
        page.read("window.heard").await,
        json!([[from, {"text": words}, heading]])
    );
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_an_action_did_is_said_on_the_page_it_leads_to() {
    is_told("/", "#tell-plain button", None, ("Plain", "/plain")).await;
}

/// The one is live, and shows what was done by itself. The other is read again.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_an_action_did_is_said_on_the_page_it_stays_on() {
    is_told("/", "#tell-here button", None, ("Home", "/")).await;
    is_told("/plain", "#tell-here button", None, ("Plain", "/plain")).await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_an_action_that_leads_nowhere_did_is_said() {
    is_told("/", "#tell-nowhere button", None, ("Home", "/")).await;
}

/// The words come once the view is on the page, so that what shows them can be in it.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_an_action_did_is_said_beside_the_view_it_answers_with() {
    let (_server, mut page) = at("/plain").await;
    page.read(
        "document.addEventListener('datastar-fetch', ({detail: {type, el}}) => \
         type == 'datastar-said' && (window.told = el.id + document.querySelector('#told').textContent))",
    )
    .await;
    page.press("#tell-view button").await;
    let words = json!(app::WORDS);
    page.settles(&format!(
        "{} && {IDLE} && !window.ran && window.told == 'tell-viewTold' && document.querySelector('#heard').textContent == {words}",
        shows("Plain", "/plain")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_an_action_did_is_said_to_somebody_who_has_gone_elsewhere() {
    let third = ("Third", "/third");
    is_told("/", "#tell-late button", Some("#to-third"), third).await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_an_action_posted_by_the_pages_own_attribute_did_is_said() {
    is_told("/", "#own-plain", None, ("Plain", "/plain")).await;
    is_told("/", "#own-here", None, ("Home", "/")).await;
    is_told("/plain", "#own-here", None, ("Plain", "/plain")).await;
    is_told("/", "#own-nowhere", None, ("Home", "/")).await;
}

/// Not even on the page being left, which may have been somebody's who has signed out.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_an_action_did_is_not_said_where_the_browser_loads_the_page() {
    let (server, mut page) = at("/").await;
    page.read(
        "window.loaded = 'once'; document.addEventListener('datastar-fetch', ({detail: {type}}) => \
         type == 'datastar-said' && (sessionStorage.said = 'something'))",
    )
    .await;
    page.press("#tell-afresh button").await;
    page.settles(&format!(
        "{} && !window.loaded && !sessionStorage.said && document.querySelector('#heard')?.textContent == ''",
        shows("Plain", "/plain")
    ))
    .await;
    assert_eq!(server.app.done(), ["afresh"]);
    page.close().await;
}
