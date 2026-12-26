//! What is kept for as long as its page is open, and what a sign-out leaves.

use std::time::Duration;

use serde_json::json;
use tokio::time::sleep;

use crate::app::Server;
use crate::chrome::Chrome;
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

const DRAFT: &str = "/draft?is_held=true";

/// What its fields say.
const SAID: &str = "[...document.querySelectorAll('#edit :is(input:not([type=submit]), textarea, select)')]\
     .map(at => at.type == 'checkbox' ? at.checked : at.value).join()";

/// A page whose fields were written in, saved and left, and which is gone back to and not answered yet.
async fn gone_back_to() -> (Server, Chrome) {
    let server = Server::start();
    server.app.answer();
    let mut page = Chrome::open(&server.address(DRAFT)).await;
    page.until(&shows("Draft", DRAFT)).await;
    page.write("#title", " title").await;
    page.write("#note", "\n\"noted\" & ").await;
    page.press("#tick").await;
    page.press("#untick").await;
    // A script that has a field grow with its text says so in its style.
    page.read(
        "document.querySelector('#note').style.height = '80px'; document.querySelector('#pick').value = 'three'",
    )
    .await;
    page.write("#secret", "hunter2").await;
    page.write("[aria-label='Other twin']", "second").await;
    page.until(&format!(
        "document.querySelector('#secret').value == 'hunter2' && {SAID}.endsWith('second')"
    ))
    .await;
    // It is saved as somebody goes on to the next field.
    for _ in 0..500 {
        if !server.app.done().is_empty() {
            break;
        }
        sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(server.app.done(), ["Old title"]);
    leave_and_go_back(&server, &mut page).await;
    (server, page)
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_kept_field_says_what_it_did_until_the_server_answers_and_a_password_does_not() {
    let (server, mut page) = gone_back_to().await;
    let note = "document.querySelector('#note').value";
    page.settles(&format!(
        "{note}.includes('\\n\"noted\" & ') && {SAID} == ['Old title', {note}, true, false, 'three', '', '', 'second'].join()"
    ))
    .await;
    let stored = page.read("[...document.body.pages.values()].join()").await;
    assert!(!stored.as_str().unwrap().contains("hunter2"));
    server.app.answer();
    page.settles(&format!(
        "{IDLE} && {SAID} == 'Old title,as drawn,false,true,two,,,'"
    ))
    .await;
    page.close().await;
}

/// The server had read what it answers with before that was saved.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_typed_in_a_kept_field_before_the_server_answers_stays() {
    for focused in ["title", ""] {
        let (server, mut page) = gone_back_to().await;
        page.read("document.querySelector('#title').value = 'Typed'")
            .await;
        page.write("#title", " again").await;
        if focused.is_empty() {
            page.read("document.activeElement.blur()").await;
        }
        let typed = format!(
            "document.querySelector('#title').value == 'Typed again' && document.activeElement.id == '{focused}' \
             && !!document.querySelector('#edit #within')"
        );
        page.until(&typed).await;
        server.app.answer();
        page.settles(&format!("{IDLE} && {typed}")).await;
        page.close().await;
    }
}

/// Goes to another page and back, and leaves this one waiting for its answer.
async fn leave_and_go_back(server: &Server, page: &mut Chrome) {
    page.press("#to-album").await;
    page.until(&format!("{} && {IDLE}", shows("Album", "/albums/a")))
        .await;
    server.app.hold();
    page.go(-1).await;
    page.until(&shows("Draft", DRAFT)).await;
}

/// What it said as the page was left is not what the server wrote in it, which is what an action leaves there.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_kept_form_that_is_sent_before_the_server_answers_is_empty_then() {
    let server = Server::start();
    server.app.answer();
    let mut page = Chrome::open(&server.address(DRAFT)).await;
    page.write("#words", "hello").await;
    leave_and_go_back(&server, &mut page).await;
    page.until("document.querySelector('#words').value == 'hello'")
        .await;
    page.press("#comment button").await;
    page.until("document.querySelector('#comment').ariaBusy == 'true'")
        .await;
    server.app.answer();
    page.settles(&format!(
        "{IDLE} && document.querySelector('#words').value == ''"
    ))
    .await;
    assert_eq!(server.app.done(), ["hello"]);
    page.close().await;
}

/// Whether something is private is for its field to say, or for its form. One that shows a password is a field of text.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_may_be_private_in_a_kept_field_is_not_stored() {
    let server = Server::start();
    server.app.answer();
    let mut page = Chrome::open(&server.address(DRAFT)).await;
    page.read(
        "document.querySelectorAll('#private input').forEach(field => field.value = 'hunter2'); \
         document.querySelector('#public').value = 'public'; document.querySelector('[name=shown]').type = 'text'; \
         document.querySelectorAll('[name=either]').forEach((field, nth) => field.type = ['text', 'password'][nth])",
    )
    .await;
    leave_and_go_back(&server, &mut page).await;
    let stored = page.read("[...document.body.pages.values()].join()").await;
    assert!(!stored.as_str().unwrap().contains("hunter2"));
    page.settles(
        "Array.from(document.querySelectorAll('#private input'), field => field.value).join() == 'public,,,,,,,'",
    )
    .await;
    page.close().await;
}

/// It would look as if it had not been sent.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_on_its_way_as_the_page_is_left_is_not_in_a_kept_field_again() {
    let server = Server::start();
    server.app.answer();
    let mut page = Chrome::open(&server.address(DRAFT)).await;
    page.write("#words", "hello").await;
    server.app.hold();
    page.press("#comment button").await;
    page.until("document.querySelector('#comment').ariaBusy == 'true'")
        .await;
    leave_and_go_back(&server, &mut page).await;
    let is_empty = "document.querySelector('#words').value == ''";
    page.settles(is_empty).await;
    server.app.answer();
    page.settles(&format!("{IDLE} && {is_empty}")).await;
    assert_eq!(server.app.done(), ["hello"]);
    page.close().await;
}

/// Neither a style nor what a button says of its own state makes a form another one.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_kept_field_says_what_it_did_in_a_form_that_changed_as_it_was_used() {
    let server = Server::start();
    server.app.answer();
    let mut page = Chrome::open(&server.address(DRAFT)).await;
    page.write("#words", "hello").await;
    page.write("#within-form", "there").await;
    page.read(
        "document.querySelector('#around').style.maxWidth = '40em'; \
         document.querySelector('#comment button').disabled = true; \
         document.querySelector('#comment button').ariaExpanded = 'true'",
    )
    .await;
    leave_and_go_back(&server, &mut page).await;
    page.settles(
        "['#words', '#within-form'].map(at => document.querySelector(at).value).join() == 'hello,there' \
         && document.querySelector('#around').style.maxWidth == '40em'",
    )
    .await;
    page.close().await;
}

/// The stored page has the form and the choices that the server drew, which are others than the page had by then.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_said_for_something_else_is_not_in_a_kept_field() {
    let server = Server::start();
    server.app.answer();
    let mut page = Chrome::open(&server.address(DRAFT)).await;
    page.write("#words", "for another").await;
    page.read(
        "document.querySelector('#comment [type=hidden]').value = '/plain'; \
         document.querySelectorAll('#title, #name, #entitled').forEach(field => field.value = 'for another'); \
         document.querySelector('#title').setAttribute('data-on:change', \"@post('/draft/two')\"); \
         document.querySelector('#rename').setAttribute('data-on:submit', \"@post('/draft/two')\"); \
         document.querySelector('#entitled + button').setAttribute('data-on:click', \"@post('/draft/two')\"); \
         document.querySelector('#pick').innerHTML = '<option>four<option>five<option selected>six'",
    )
    .await;
    leave_and_go_back(&server, &mut page).await;
    page.settles(
        "['#words', '#name', '#entitled', '#title', '#pick'].map(at => document.querySelector(at).value).join() == ',,,Old,two'",
    )
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_kept_field_that_somebody_is_in_as_the_server_answers_is_the_one_they_are_in() {
    let (server, mut page) = gone_back_to().await;
    page.press("#note").await;
    server.app.answer();
    page.settles(&format!(
        "{IDLE} && document.activeElement.id == 'note' && !!document.querySelector('#edit #within')"
    ))
    .await;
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
