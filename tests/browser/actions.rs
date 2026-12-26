//! An action that is sent in place.

use std::time::Duration;

use serde_json::json;
use tokio::time::sleep;

use crate::app::Server;
use crate::chrome::Chrome;
use crate::{IDLE, app, at, did, shows};

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_link_followed_during_an_action_is_where_the_page_stays() {
    let (server, mut page) = at("/").await;
    page.press("#here button").await;
    page.press("#to-plain").await;
    page.settles(&format!("{} && {IDLE}", shows("Plain", "/plain")))
        .await;
    assert_eq!(server.app.done(), ["here"]);
    page.close().await;
}

/// Its answer leads to the first page where it is not told which one it was sent from.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_leads_back_where_the_browser_sends_no_referer() {
    let (server, mut page) = at("/feed?tab=month").await;
    page.read(
        "document.head.append(Object.assign(document.createElement('meta'), {name: 'referrer', content: 'no-referrer'}))",
    )
    .await;
    page.press("#star button").await;
    page.until("document.querySelector('#star').ariaBusy == 'true'")
        .await;
    // Its list grows by itself, which its address says, and the page is busy for as long as each step takes.
    let is_there = "document.querySelector('#heading')?.textContent == 'Feed' && location.search.startsWith('?tab=month')";
    page.until(&format!("{is_there} && {IDLE}")).await;
    page.settles(is_there).await;
    assert_eq!(server.app.done(), ["star"]);
    page.close().await;
}

/// One that an attribute of the page's own posts, which is no form's.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_link_followed_during_a_post_of_the_pages_own_is_where_the_page_stays() {
    for way in ["late", "late-here"] {
        let (server, mut page) = at("/").await;
        page.press(&format!("#own-{way}")).await;
        page.press("#to-slow").await;
        page.settles(&format!("{} && {IDLE}", shows("Slow", "/slow")))
            .await;
        assert_eq!(server.app.done(), [way]);
        page.close().await;
    }
}

/// The address is already that of the page they went back to when the answer comes, and the page has yet to.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn going_back_during_a_post_of_the_pages_own_is_where_the_page_stays() {
    let slow = "/slow?is_held=true";
    for way in ["late", "late-here"] {
        for is_stored in [true, false] {
            let server = Server::start();
            server.app.answer();
            let mut page = Chrome::open(&server.address(slow)).await;
            page.until(&shows("Slow", slow)).await;
            page.press("#to-third").await;
            page.until(&format!("{} && {IDLE}", shows("Third", "/third")))
                .await;
            server.app.hold();
            if !is_stored {
                page.read("document.body.pages.clear()").await;
            }
            page.press(&format!("#own-{way}")).await;
            page.go(-1).await;
            // Longer than the answer takes.
            sleep(Duration::from_secs(1)).await;
            assert_eq!(server.app.done(), [way]);
            server.app.answer();
            page.settles(&format!("{} && {IDLE}", shows("Slow", slow)))
                .await;
            page.close().await;
        }
    }
}

/// The page's own stream is asked for by the same element, once the page they went to is there.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_link_followed_during_a_post_of_the_body_is_where_the_page_stays() {
    let (_server, mut page) = at("/plain").await;
    page.read("document.body.dispatchEvent(new CustomEvent('tell-in')) && null")
        .await;
    page.press("#to-home").await;
    page.settles(&format!(
        "{} && {} && {IDLE}",
        shows("Home", "/"),
        did("late")
    ))
    .await;
    page.close().await;
}

/// The page that the link leads to comes first, and it was the button that was pressed last.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_post_of_the_pages_own_after_a_link_says_where_the_page_ends() {
    let (server, mut page) = at("/third").await;
    page.read("document.querySelector('#to-home').href = '/slow?is_held=true'")
        .await;
    page.press("#to-home").await;
    page.press("#own-late").await;
    server.app.answer();
    page.settles(&format!("{} && {IDLE}", shows("Plain", "/plain")))
        .await;
    page.close().await;
}

/// A link to the page that they are on brings no other, so the next that comes is one that they went to since.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_read_in_during_a_post_is_where_it_stays_after_a_link_to_the_same_page() {
    let (server, mut page) = at("/plain").await;
    page.read("document.querySelector('#read').setAttribute('data-on:click', \"@get('/')\")")
        .await;
    page.press("#to-plain").await;
    page.until(IDLE).await;
    page.press("#own-late").await;
    page.press("#read").await;
    let is_home = format!("{} && {IDLE}", shows("Home", "/"));
    page.settles(&is_home).await;
    // A page that is read in like this is not followed at once, so it does not say what was done.
    assert_eq!(server.app.done(), ["late"]);
    page.settles(&is_home).await;
    page.close().await;
}

/// The page is still on its way as the answer comes, and the address is that of the one they are leaving.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_slow_link_followed_during_a_sign_out_of_the_pages_own_is_loaded_by_the_browser() {
    let (server, mut page) = at("/plain").await;
    page.read(
        "window.loaded = 'once'; document.querySelector('#to-third').href = '/slow?is_held=true'",
    )
    .await;
    page.press("#own-late-afresh").await;
    page.press("#to-third").await;
    // Longer than the answer takes.
    sleep(Duration::from_secs(1)).await;
    server.app.answer();
    page.settles(&format!(
        "{} && window.loaded == null",
        shows("Slow", "/slow?is_held=true")
    ))
    .await;
    page.close().await;
}

/// Who is signed in has changed, so nothing of the page that they went to is left either.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_link_followed_during_a_sign_out_of_the_pages_own_is_loaded_again() {
    let (_server, mut page) = at("/").await;
    page.read("window.loaded = 'once'").await;
    page.press("#own-late-afresh").await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.settles(&format!(
        "{} && window.loaded == null",
        shows("Third", "/third")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_pressed_twice_is_done_once() {
    let (server, mut page) = at("/").await;
    page.press("#here button").await;
    page.until("document.querySelector('#here').ariaBusy == 'true'")
        .await;
    page.press("#here button").await;
    page.settles(&format!("{} && {IDLE}", did("here"))).await;
    assert_eq!(server.app.done(), ["here"]);
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_that_fails_says_so_on_its_form() {
    let (_server, mut page) = at("/").await;
    page.press("#fails button").await;
    page.settles("document.querySelector('#fails[data-failed]:not([aria-busy])') != null")
        .await;
    page.until(&shows("Home", "/")).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_a_failed_action_says_is_text_on_its_own_form() {
    let (_server, mut page) = at("/").await;
    page.read(
        "window.heard = []; document.addEventListener('datastar-fetch', ({detail: {type, el, argsRaw}}) => \
         type == 'error' && window.heard.push([el.id, argsRaw.status, argsRaw.text ?? null]))",
    )
    .await;
    let says = |form: &str, words: &str| {
        let words = json!(words);
        format!("document.querySelector('#{form}:not([aria-busy])')?.dataset.failed == {words}")
    };
    page.press("#says button").await;
    page.settles(&says("says", app::WORDS)).await;
    page.press("#says-too button").await;
    page.settles(&format!(
        "{} && {}",
        says("says-too", "Say which."),
        says("says", app::WORDS)
    ))
    .await;
    page.press("#fails button").await;
    page.settles(&says("fails", "")).await;
    // As Datastar tells of any other error, for a component that shows them.
    assert_eq!(
        page.read("window.heard").await,
        json!([
            ["says", "409", app::WORDS],
            ["says-too", "400", "Say which."],
            ["fails", "500", null]
        ])
    );
    page.until(&format!("{} && !window.ran", shows("Home", "/")))
        .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_form_does_not_give_up_another_that_posts_to_its_address() {
    let (server, mut page) = at("/").await;
    page.press("#here button").await;
    page.press("#here-too button").await;
    let are_done = "document.querySelectorAll('#done li').length == 2";
    page.settles(&format!("{are_done} && {IDLE}")).await;
    // They take as long as each other, so either may be done first.
    let mut done = server.app.done();
    done.sort();
    assert_eq!(done, ["here", "here-too"]);
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn of_two_actions_the_later_says_where_the_page_ends() {
    for (path, heading) in [("/", "Home"), ("/plain", "Plain")] {
        let (_server, mut page) = at(path).await;
        page.until(&shows(heading, path)).await;
        page.press("#plain button").await;
        page.press("#third button").await;
        page.settles(&format!("{} && {IDLE}", shows("Third", "/third")))
            .await;
        page.close().await;
    }
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_empties_its_form_and_leaves_the_person_in_it() {
    let (_server, mut page) = at("/").await;
    page.write("#say [name=name]", "said").await;
    page.press("#say button").await;
    page.until(&did("said")).await;
    page.until("document.querySelector('#say [name=name]').value == ''")
        .await;
    page.close().await;
}

/// All that is around it is another element once what the action did is shown.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_empties_its_form_wherever_that_is_by_then() {
    let (_server, mut page) = at("/moved").await;
    for (nth, form) in ["named", "nameless"].into_iter().enumerate() {
        page.write(&format!("#{form}-name"), "secret").await;
        page.press(&format!("#{form}-send")).await;
        page.until(&format!(
            "{IDLE} && !!document.querySelector('#after-{}')",
            nth + 1
        ))
        .await;
        page.until(&format!(
            "document.querySelector('#{form}-name').value == ''"
        ))
        .await;
    }
    page.close().await;
}

/// It is still the same action that is under way, which is not to be pressed again.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_that_fails_says_so_wherever_its_form_is_by_then() {
    let (server, mut page) = at("/moved?is_live=true").await;
    let form = "document.querySelector('#failing-name').form";
    page.write("#failing-name", "mine").await;
    page.press("#failing-send").await;
    server.app.act("meanwhile");
    page.until(&format!(
        "!!document.querySelector('#after-1') && {form}.ariaBusy == 'true'"
    ))
    .await;
    page.until(&format!(
        "{form}.ariaBusy == null && {form}.dataset.failed?.includes('Two') && document.querySelector('#failing-name').value == 'mine'"
    ))
    .await;
    server.app.act("later");
    page.until(&format!(
        "!document.querySelector('#after-1') && {form}.dataset.failed?.includes('Two')"
    ))
    .await;
    page.close().await;
}

/// What a press did is shown before it is answered, and the button does something else by then. Its form gives way to one
/// that is not waiting, and somebody who uses a keyboard is still on the button.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_button_that_changes_before_it_is_answered_keeps_the_focus_and_can_be_pressed_again() {
    let (server, mut page) = at("/still").await;
    page.read("document.querySelector('#step').focus()").await;
    for done in 1..4 {
        page.enter().await;
        page.until(&format!(
            "document.querySelector('#count').textContent == '{done}' && document.activeElement.id == 'step'"
        ))
        .await;
    }
    assert_eq!(server.app.done(), ["step 0", "step 1", "step 2"]);
    page.settles("document.activeElement.id == 'step'").await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_can_lead_to_another_site() {
    let (_server, mut page) = at("/").await;
    page.press("#away button").await;
    page.until("document.title == 'Away'").await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_login_that_answers_an_action_is_shown() {
    for path in ["/", "/plain"] {
        let (_server, mut page) = at(path).await;
        page.press("#gate button").await;
        page.until("location.pathname == '/login' && document.body.innerText == 'Log in'")
            .await;
        page.close().await;
    }
}
