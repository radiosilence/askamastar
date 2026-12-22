//! What a browser does with the attributes, in Chrome. They are ignored unless asked for, since they need it:
//! `mise run browser`.

mod app;
mod chrome;

use std::time::Duration;

use app::Server;
use chrome::Chrome;
use serde_json::json;
use tokio::time::sleep;

async fn at(path: &str) -> (Server, Chrome) {
    let server = Server::start();
    let page = Chrome::open(&server.address(path)).await;
    (server, page)
}

/// That the page shown is `heading`, at `path`.
fn shows(heading: &str, path: &str) -> String {
    format!(
        "document.querySelector('#heading')?.textContent == '{heading}' && location.pathname + location.search == '{path}'"
    )
}

/// That what has been done, as the page says it, is `names`.
fn did(names: &str) -> String {
    format!(
        "[...document.querySelectorAll('#done li')].map(li => li.textContent).join() == '{names}'"
    )
}

const IDLE: &str = "!document.querySelector('[aria-busy], [data-failed]')";

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_link_is_followed_in_place_and_back_leads_to_where_the_page_was_left() {
    let (_server, mut page) = at("/").await;
    page.read("window.loaded = 'once'; scrollTo(0, 2000)").await;
    page.until("history.state?.y == 2000").await;
    page.press("#to-plain").await;
    page.settles(&format!("{} && scrollY == 0", shows("Plain", "/plain")))
        .await;
    page.go(-1).await;
    page.settles(&format!("{} && scrollY == 2000", shows("Home", "/")))
        .await;
    page.go(1).await;
    page.until(&shows("Plain", "/plain")).await;
    page.until("window.loaded == 'once'").await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn any_plain_link_or_search_is_followed_and_the_browsers_are_left() {
    let (_server, mut page) = at("/plain").await;
    // Nothing leaves the page: what the body would visit is noted, and what is left to the browser is stopped. No history
    // is made, so a script can press.
    page.read(
        "document.body.visit = to => window.to = to.replace(location.origin, ''); \
         ['click', 'submit'].forEach(kind => addEventListener(kind, evt => evt.target.closest('a, form') \
         && (kind == 'submit' || evt.target.closest('a')) && evt.preventDefault()))",
    )
    .await;
    for (pressed, leads) in [
        ("plain b", Some("/third")),
        ("relative", Some("/third?q=1")),
        ("search-plain", Some("/?q=a+b&by=go")),
        ("search-here", Some("/plain")),
        ("named", Some("/third?method=post&matches=")),
        ("other-tab", None),
        ("to-save", None),
        ("external", None),
        ("within", None),
        ("to-part", None),
        ("elsewhere", None),
        ("mail", None),
        ("handled", None),
        ("another-way", None),
        ("another-place", None),
        ("post", None),
        ("search-tab", None),
        ("search-external", None),
        ("search-elsewhere", None),
        ("search-handled", None),
        ("written", None),
        ("button-within", None),
        ("field-within", None),
        ("in-label", Some("/third")),
    ] {
        let to = page
            .read(&format!(
                "(window.to = null, document.querySelector('#{pressed}').click(), window.to)"
            ))
            .await;
        assert_eq!(to.as_str(), leads, "#{pressed}");
    }
    page.read("window.to = null; document.querySelector('#drawn').dispatchEvent(new MouseEvent('click', {bubbles: true, cancelable: true}))")
        .await;
    assert_eq!(page.read("window.to").await.as_str(), None, "#drawn");
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_link_to_part_of_another_page_goes_down_to_it() {
    let (_server, mut page) = at("/plain").await;
    page.read("document.querySelector('#links').hidden = false")
        .await;
    page.press("#to-part").await;
    page.until(&format!(
        "{} && location.hash == '#heading'",
        shows("Third", "/third")
    ))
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

#[tokio::test]
#[ignore = "needs Chrome"]
async fn going_back_and_forward_before_the_page_comes_is_staying() {
    let (_server, mut page) = at("/slow").await;
    page.press("#to-plain").await;
    page.until(&shows("Plain", "/plain")).await;
    page.go(-1).await;
    page.go(1).await;
    page.settles(&shows("Plain", "/plain")).await;
    page.until(IDLE).await;
    page.close().await;
}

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
async fn a_link_followed_during_an_action_is_where_the_page_stays() {
    let (server, mut page) = at("/").await;
    page.press("#here button").await;
    page.press("#to-plain").await;
    page.settles(&format!("{} && {IDLE}", shows("Plain", "/plain")))
        .await;
    assert_eq!(server.app.done(), ["here"]);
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
async fn a_form_does_not_give_up_another_that_posts_to_its_address() {
    let (server, mut page) = at("/").await;
    page.press("#here button").await;
    page.press("#here-too button").await;
    page.settles(&format!("{} && {IDLE}", did("here,here-too")))
        .await;
    assert_eq!(server.app.done(), ["here", "here-too"]);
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
async fn an_action_empties_its_form_and_leaves_the_person_in_it() {
    let (_server, mut page) = at("/").await;
    page.write("#say [name=name]", "said").await;
    page.press("#say button").await;
    page.until(&did("said")).await;
    page.until("document.querySelector('#say [name=name]').value == ''")
        .await;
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

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_link_to_something_that_is_not_a_page_is_left_to_the_browser() {
    let (server, mut page) = at("/").await;
    page.press("#to-file").await;
    server.app.act("meanwhile");
    page.until("location.pathname == '/file' && document.body.innerText == 'a file'")
        .await;
    page.close().await;

    let (_server, mut page) = at("/plain").await;
    page.press("#to-away").await;
    page.until("document.title == 'Away'").await;
    page.close().await;
}

/// That a page led to `kind`, by a link and by an action, leaves it to the browser, which is then where `there` says.
async fn is_not_acted_on(kind: &str, there: &str) {
    let mut wrong = Vec::new();
    for button in [format!("#to-{kind}"), format!("#{kind} button")] {
        let (server, mut page) = at("/plain").await;
        page.press(&button).await;
        sleep(Duration::from_secs(2)).await;
        if server.app.done().contains(&"ran".to_owned()) {
            wrong.push(format!("{button} was acted on"));
        } else if page.read(there).await != true {
            wrong.push(format!("{button} did not lead there"));
        }
        page.close().await;
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn posted_text_is_not_acted_on() {
    is_not_acted_on("txt", "location.pathname == '/post.txt'").await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_posted_script_is_not_acted_on() {
    is_not_acted_on("js", "location.pathname == '/post.js'").await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn posted_json_is_not_acted_on() {
    is_not_acted_on("json", "location.pathname == '/post.json'").await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn posted_html_is_not_acted_on() {
    is_not_acted_on("html", "location.pathname == '/post.html'").await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_of_another_site_that_says_it_is_one_of_this_is_not_acted_on() {
    is_not_acted_on(
        "out",
        "location.pathname == '/pretend' && document.title == 'Away'",
    )
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_large_file_is_not_read_to_find_that_it_is_not_a_page() {
    let (server, mut page) = at("/plain").await;
    page.press("#to-large").await;
    page.until("location.pathname == '/large' && document.body.innerText == 'a large file'")
        .await;
    let read = server.app.read();
    assert!(read < 32 << 10, "{read} kB");
    page.close().await;
}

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

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_modal_dialog_does_not_outlive_its_page() {
    let (_server, mut page) = at("/").await;
    page.press("#to-plain").await;
    page.until(&shows("Plain", "/plain")).await;
    page.read("document.querySelector('dialog').showModal()")
        .await;
    page.go(-1).await;
    page.until(&shows("Home", "/")).await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.read("document.querySelector('dialog').showModal()")
        .await;
    page.press("#leave").await;
    page.until(&shows("Home", "/")).await;
    page.press("#to-plain").await;
    page.until(&shows("Plain", "/plain")).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_a_link_was_pressed_in_does_not_stay_open_over_its_page() {
    for (shown, link) in [
        ("document.querySelector('dialog').showModal()", "#in-dialog"),
        ("document.querySelector('#menu').showPopover()", "#in-menu"),
    ] {
        let (_server, mut page) = at("/").await;
        page.read(shown).await;
        page.press(link).await;
        page.settles(&format!(
            "{} && !document.querySelector(':modal, :popover-open')",
            shows("Third", "/third")
        ))
        .await;
        page.press("#to-plain").await;
        page.until(&shows("Plain", "/plain")).await;
        page.close().await;
    }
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
