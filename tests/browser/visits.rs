//! Going from page to page, and back.

use crate::{IDLE, STAYS, at, shows};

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
async fn a_tab_leaves_the_page_where_it_is_and_back_undoes_it() {
    let (_server, mut page) = at("/feed?shown=60").await;
    page.write("#note input", "unsent").await;
    page.read("window.loaded = 'once'; scrollTo(0, 700)").await;
    page.until("history.state?.y == 700").await;
    page.press("#month").await;
    let typed =
        "document.querySelector('#note input').value == 'unsent' && window.loaded == 'once'";
    let current = |id| format!("document.querySelector('[aria-current]').id == '{id}'");
    let (week, month) = (current("week"), current("month"));
    page.settles(&format!(
        "{} && scrollY == 700 && {typed} && {month}",
        shows("Feed", "/feed?tab=month&shown=60")
    ))
    .await;
    page.press("#year").await;
    page.settles(&format!(
        "{} && scrollY == 700 && {typed}",
        shows("Feed", "/feed?tab=year&shown=60")
    ))
    .await;
    page.go(-1).await;
    page.until(&month).await;
    page.go(-1).await;
    page.settles(&format!(
        "{} && scrollY == 700 && {week}",
        shows("Feed", "/feed?shown=60")
    ))
    .await;
    page.go(1).await;
    page.settles(&format!(
        "{} && scrollY == 700 && {month}",
        shows("Feed", "/feed?tab=month&shown=60")
    ))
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

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_link_to_something_that_is_not_there_shows_the_page_that_says_so() {
    let (server, mut page) = at("/plain").await;
    page.read("window.loaded = 'once'").await;
    page.press("#to-gone").await;
    let gone = format!(
        "{} && {IDLE} && window.loaded == 'once'",
        shows("Gone", "/feed?gone_at=5")
    );
    page.settles(&gone).await;
    assert_eq!(server.app.loads(), 2, "each page was asked for once");
    page.go(-1).await;
    page.settles(&format!(
        "{} && window.loaded == 'once'",
        shows("Plain", "/plain")
    ))
    .await;
    page.go(1).await;
    page.settles(&gone).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_open_page_of_something_deleted_ends_on_the_page_that_says_so() {
    let (server, mut page) = at("/feed?shown=60&is_live=true").await;
    server.app.act("something");
    page.until("document.querySelector('.by-path').ariaLabel == 'Note on 1'")
        .await;
    server.app.act("gone");
    let gone = shows("Gone", "/feed?shown=60&is_live=true");
    page.settles(&gone).await;
    let loads = server.app.loads();
    page.settles(&gone).await;
    assert_eq!(server.app.loads(), loads, "it has nothing to follow");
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

/// As many as Chrome loads at a time from one server without TLS, none of them answered.
const IMAGES: &str = "document.querySelector('#heading').after(...Array.from({length: 6}, (_, nth) => \
     Object.assign(new Image(), {src: '/image?' + nth, className: 'waits'})))";

/// The browser would drop them itself if it were the one to load the next page.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_does_not_wait_for_the_images_of_the_one_that_is_left() {
    let (_server, mut page) = at("/plain").await;
    page.read(IMAGES).await;
    page.press("#to-third").await;
    page.settles(&format!("{} && {IDLE}", shows("Third", "/third")))
        .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_image_of_a_page_that_stays_after_all_is_loaded() {
    let (server, mut page) = at("/plain").await;
    page.read(STAYS).await;
    page.read(IMAGES).await;
    page.press("#to-restarting").await;
    page.until("window.told.length > 0").await;
    server.app.answer();
    page.settles(&format!(
        "{} && {IDLE} && [...document.querySelectorAll('.waits')].filter(image => image.naturalWidth).length == 6",
        shows("Plain", "/plain")
    ))
    .await;
    page.close().await;
}

/// On a slow connection nothing else says that the press was taken.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_pressed_is_busy_until_its_page_comes() {
    let (_server, mut page) = at("/plain").await;
    let busy = "[...document.querySelectorAll('[aria-busy=true]')].map(on => on.id || on.localName).join()";
    page.read("document.querySelector('#to-third').href = '/slow?is_held=true'")
        .await;
    page.press("#to-third").await;
    page.settles(&format!("{busy} == 'body,to-third'")).await;
    page.press("#to-slow").await;
    page.until(&format!("{busy} == 'body,to-slow'")).await;
    page.settles(&format!("{} && {IDLE}", shows("Slow", "/slow")))
        .await;
    page.close().await;
}
