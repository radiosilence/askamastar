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
    let fields = [".by-path", ".by-field", ".by-button", ".by-form"];
    let typed =
        |text| format!("{fields:?}.every(at => document.querySelector(at).value == '{text}')");
    for at in fields {
        page.write(at, "mine").await;
    }
    page.press("#month").await;
    page.until(&shows("Feed", "/feed?tab=month&shown=60&is_live=true"))
        .await;
    page.until(&typed("")).await;

    // Somebody else takes the first row away, and the second takes its place.
    for at in fields {
        page.write(at, "mine").await;
    }
    page.until(&typed("mine")).await;
    server.app.act("taken");
    page.until("document.querySelector('.by-path').ariaLabel == 'Note on 51'")
        .await;
    page.until(&typed("")).await;
    page.close().await;
}

/// All that is around it is new between the letter and the search.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_search_is_made_wherever_its_form_is_by_then() {
    let (server, mut page) = at("/moved?is_live=true").await;
    page.write("#q", "a").await;
    server.app.act("meanwhile");
    page.until("!!document.querySelector('#after-1') && location.search.includes('q=a')")
        .await;
    page.close().await;
}

/// Datastar moves a field that has an `id` to the form that has one of that `id`, where all that is around them is new.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_typed_goes_with_its_field_to_no_form_for_another() {
    let (server, mut page) = at("/moved?is_live=true").await;
    page.write("#note", "for the first").await;
    page.write("#nameless-name", "mine").await;
    server.app.act("meanwhile");
    page.until("!!document.querySelector('#after-1')").await;
    page.settles("document.querySelector('#note').value == '' && document.querySelector('#nameless-name').value == 'mine'")
        .await;
    page.close().await;
}

/// What is chosen is in a field that is not shown, where one of the hidden type would say what the form is for.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_typed_stays_as_something_is_chosen_beside_it() {
    let (server, mut page) = at("/saving").await;
    page.write("#typed", "mine").await;
    page.press("#third").await;
    page.settles(
        "document.querySelector('#folder input').value == '/third' && document.querySelector('#typed').value == 'mine'",
    )
    .await;
    page.press("#send").await;
    page.until(&shows("Third", "/third")).await;
    assert_eq!(server.app.done(), ["mine"]);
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
