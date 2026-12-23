//! A search that is made as it is typed, and what else is typed or ticked.

use std::time::Duration;

use serde_json::json;
use tokio::time::sleep;

use crate::{at, did, shows};

#[tokio::test]
#[ignore = "needs Chrome"]
async fn typing_searches_and_is_one_entry_in_the_history() {
    let (_server, mut page) = at("/").await;
    let before = page.read("history.length").await;
    page.write("#search input", "item 7.").await;
    let found = "document.querySelectorAll('#items li').length == 1";
    page.settles(&format!("{} && {found}", shows("Home", "/?q=item+7.")))
        .await;
    page.until("document.activeElement.value == 'item 7.'")
        .await;
    assert_eq!(page.read("history.length").await, before);
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_link_followed_while_typing_is_where_the_page_ends() {
    let (_server, mut page) = at("/").await;
    page.write("#search input", "item").await;
    page.press("#to-plain").await;
    page.settles(&shows("Plain", "/plain")).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_tab_pressed_while_typing_shows_what_is_searched_for() {
    let (_server, mut page) = at("/feed?shown=60").await;
    // The tab it is on already, and then another.
    page.write("#find [name=q]", "a").await;
    page.press("#week").await;
    page.settles(&format!(
        "{} && document.querySelector('#find [name=q]').value == ''",
        shows("Feed", "/feed?shown=60")
    ))
    .await;
    page.write("#find [name=q]", "a").await;
    page.press("#month").await;
    page.settles(&format!(
        "{} && document.querySelector('#find [name=q]').value == ''",
        shows("Feed", "/feed?tab=month&shown=60")
    ))
    .await;
    // Nor does it matter whether the search had been sent.
    page.read("document.querySelector('#to-slow-feed').click()")
        .await;
    page.until("location.search.includes('ms=500') && !document.body.ariaBusy")
        .await;
    page.write("#find [name=q]", "a").await;
    page.until("document.body.ariaBusy == 'true'").await;
    page.press("#year").await;
    page.settles(&format!(
        "{} && document.querySelector('#find [name=q]').value == ''",
        shows("Feed", "/feed?tab=year&shown=60&ms=500")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_search_typed_as_an_action_is_answered_is_still_made() {
    let (server, mut page) = at("/").await;
    page.press("#here button").await;
    sleep(Duration::from_millis(250)).await;
    page.write("#search input", "item 3.").await;
    let found = "document.querySelectorAll('#items li').length == 1";
    let there = shows("Home", "/?q=item+3.");
    page.settles(&format!("{there} && {found} && {}", did("here")))
        .await;
    assert_eq!(server.app.done(), ["here"]);
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_typed_on_a_row_is_not_sent_for_another() {
    let (server, mut page) = at("/feed?shown=60&is_live=true").await;
    let typed = |text| {
        format!(
            "['.by-path', '.by-field', '.by-button'].every(at => document.querySelector(at).value == '{text}')"
        )
    };
    for at in [".by-path", ".by-field", ".by-button"] {
        page.write(at, "mine").await;
    }
    page.press("#month").await;
    page.until(&shows("Feed", "/feed?tab=month&shown=60&is_live=true"))
        .await;
    page.until(&typed("")).await;

    // Somebody else takes the first row away, and the second takes its place.
    for at in [".by-path", ".by-field", ".by-button"] {
        page.write(at, "mine").await;
    }
    page.until(&typed("mine")).await;
    server.app.act("taken");
    page.until("document.querySelector('.by-path').ariaLabel == 'Note on 51'")
        .await;
    page.until(&typed("")).await;
    page.close().await;
}

const FOLDER: &str = "document.querySelector('#folder [type=hidden]').value";

/// As where a folder is chosen for a link that has been pasted.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_typed_stays_as_something_beside_it_is_chosen() {
    let (server, mut page) = at("/saving").await;
    page.write("#typed", "mine").await;
    page.press("#third").await;
    page.settles(&format!(
        "{FOLDER} == '/third' && document.querySelector('#typed').value == 'mine'"
    ))
    .await;
    page.press("#send").await;
    page.until(&shows("Third", "/third")).await;
    assert_eq!(server.app.done(), ["mine"]);
    page.close().await;
}

/// It has the same `id` and posts to the same address, so only a hidden field says that it is for another thing.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_typed_is_not_in_the_next_form_that_was_asked_for_from_inside_it() {
    let (_server, mut page) = at("/saving").await;
    page.write("#typed", "mine").await;
    page.press("#next").await;
    page.settles(&format!(
        "{FOLDER} == '/third' && document.querySelector('#typed').value == ''"
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_a_form_asked_for_says_why_it_failed_to_what_asked() {
    let (_server, mut page) = at("/saving").await;
    page.read(
        "window.heard = []; document.addEventListener('datastar-fetch', ({detail: {type, el, argsRaw}}) => \
         type == 'error' && window.heard.push([el.id, argsRaw.status, argsRaw.text ?? null]))",
    )
    .await;
    page.write("#typed", "mine").await;
    page.press("#nowhere").await;
    page.until("window.heard.length > 0").await;
    page.settles(&format!(
        "{FOLDER} == '/plain' && document.querySelector('#save:not([data-failed], [aria-busy]) #typed').value == 'mine'"
    ))
    .await;
    let heard = json!([["nowhere", "404", "There is no such folder."]]);
    assert_eq!(page.read("window.heard").await, heard);
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_ticked_stays_so_as_a_row_opens() {
    let (_server, mut page) = at("/feed?shown=60&is_live=true").await;
    page.press("#pick").await;
    page.press("#month").await;
    page.until("document.querySelectorAll('#picks button').length == 2")
        .await;
    page.settles("document.querySelector('#pick').checked")
        .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_typed_on_one_page_is_not_on_the_next() {
    let (_server, mut page) = at("/plain").await;
    page.write("#say [name=name]", "unsent").await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.until("document.querySelector('#say [name=name]').value == ''")
        .await;
    page.close().await;
}

/// Neither what is kept nor what is in no form, where the two pages are drawn the same.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_typed_in_no_form_is_not_on_the_next_page_of_its_kind() {
    let (_server, mut page) = at("/albums/a").await;
    let fields = "[...['kept', 'text', 'line', 'bound', 'volume'].map(id => document.getElementById(id).value),\
        document.querySelector('#tick').checked, document.querySelector('#pick').value,\
        document.querySelector('#word').textContent, document.querySelector('#unnamed').hasAttribute('value'), window.inits]";
    for field in ["#kept", "#text", "#line", "#bound", "#volume"] {
        page.write(field, "for a").await;
    }
    page.read(
        "document.querySelector('#tick').click(), document.querySelector('#pick').value = 'three'",
    )
    .await;
    let typed = json!([
        "for a",
        "as drawnfor a",
        "for a",
        "for a",
        "for a",
        true,
        "three",
        "for a",
        false,
        1
    ]);
    assert_eq!(page.read(fields).await, typed);

    page.press("#to-open").await;
    page.settles(&shows("Album", "/albums/a?is_open=true"))
        .await;
    assert_eq!(page.read(fields).await, typed);

    page.press("#to-b").await;
    page.settles(&format!(
        "{} && window.inits > 1",
        shows("Album", "/albums/b")
    ))
    .await;
    // A signal outlives a page, and its field says what it holds. What is ignored is not the page's.
    assert_eq!(
        page.read(fields).await,
        json!([
            "", "as drawn", "", "for a", "for a", false, "two", "for a", false, 2
        ])
    );
    page.close().await;
}
