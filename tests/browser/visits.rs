//! Going from page to page, and back.

use std::time::Duration;

use tokio::time::sleep;

use crate::app::Server;
use crate::chrome::Chrome;
use crate::{IDLE, at, did, shows};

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

/// The page that is left would stay in sight until the other came, and a picture that had loaded would be drawn after it.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn going_back_shows_the_page_as_it_was_left_before_the_server_answers() {
    let slow = "/slow?is_held=true";
    let server = Server::start();
    server.app.answer();
    let mut page = Chrome::open(&server.address(slow)).await;
    page.until(&shows("Slow", slow)).await;
    page.press("#read").await;
    let said = |text: &str| format!("document.querySelector('#said').textContent == '{text}'");
    page.until(&said("read since")).await;
    page.read(
        "document.querySelector('#items').insertAdjacentHTML('beforebegin', '<img id=picture style=position:absolute loading=lazy \
         decoding=async src=\"data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7\">'); \
         document.querySelector('dialog').show(); document.querySelector('#here').ariaBusy = true; \
         document.querySelector('#here').dataset.failed = 'before'",
    )
    .await;
    page.until("(at => at.complete && at.naturalWidth == 1)(document.querySelector('#picture'))")
        .await;
    page.read("scrollTo(0, 2000)").await;
    page.until("history.state?.y == 2000").await;
    page.press("#to-third").await;
    page.settles(&shows("Third", "/third")).await;
    server.app.hold();
    page.go(-1).await;
    // The first thing that can be seen of it, and nothing has been answered.
    let left = format!(
        "{} && {} && scrollY == 2000 && document.body.ariaBusy == 'true' \
         && (at => at.decoding == 'sync' && !at.hasAttribute('loading'))(document.querySelector('#picture')) \
         && !document.querySelector('dialog').open && !document.querySelector('#here').ariaBusy \
         && !('failed' in document.querySelector('#here').dataset)",
        shows("Slow", slow),
        said("as drawn")
    );
    page.settles(&left).await;
    server.app.answer();
    page.settles(&format!(
        "{} && {IDLE} && scrollY == 2000 && !document.querySelector('#picture')",
        shows("Slow", slow)
    ))
    .await;
    page.close().await;
}

/// Chrome scrolls to a place of its own in a list that is there by the time that it looks, a little higher each time. It
/// does so in some lists and not in this one, so what is checked is that it was told not to.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_long_list_is_where_it_was_left_each_time_and_once_it_is_loaded_again() {
    let feed = "/feed?shown=450&fails_at=455";
    let (_server, mut page) = at(feed).await;
    page.until(IDLE).await;
    page.read("scrollTo(0, 5000)").await;
    page.until("history.state?.y == 5000").await;
    let there = format!("{} && {IDLE} && scrollY == 5000", shows("Feed", feed));
    for _ in 0..3 {
        page.press("#to-plain").await;
        page.until(&format!("{} && {IDLE}", shows("Plain", "/plain")))
            .await;
        page.go(-1).await;
        page.settles(&format!("{there} && history.scrollRestoration == 'manual'"))
            .await;
    }
    page.read("location.reload()").await;
    page.until(&format!("!!document.body?.visit && {there}"))
        .await;
    page.settles(&there).await;
    page.close().await;
}

/// Only the entry that a document is left at is given back to the browser to scroll. The one before it is not.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_that_another_document_loads_from_an_entry_left_in_place_is_where_it_was() {
    let feed = "/feed?shown=450&fails_at=455";
    let (_server, mut page) = at(feed).await;
    page.until(IDLE).await;
    page.read("window.loaded = 'once'; scrollTo(0, 5000)").await;
    page.until("history.state?.y == 5000").await;
    page.press("#to-plain").await;
    page.until(&format!("{} && {IDLE}", shows("Plain", "/plain")))
        .await;
    page.read("document.querySelector('#links').hidden = false")
        .await;
    page.press("#external").await;
    page.until(&format!(
        "{} && !window.loaded && !!document.body.visit",
        shows("Third", "/third")
    ))
    .await;
    page.go(-2).await;
    page.settles(&format!(
        "!!document.body?.visit && {} && {IDLE} && !window.loaded && scrollY == 5000",
        shows("Feed", feed)
    ))
    .await;
    page.close().await;
}

/// The browser is told not to scroll, so going back from a part of the page is the page's to do as well.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn going_back_from_a_part_of_the_page_is_where_it_was_pressed() {
    let feed = "/feed?shown=450&fails_at=455";
    let (_server, mut page) = at(feed).await;
    page.until(IDLE).await;
    page.read(
        "document.querySelector('header').insertAdjacentHTML('afterend', '<p id=top>Top</p> \
         <a id=part href=#top style=position:fixed;top:0;left:0>Up</a>'); scrollTo(0, 5000)",
    )
    .await;
    page.until("history.state?.y == 5000").await;
    page.press("#part").await;
    let part = "location.hash == '#top' && scrollY < 1000 && history.state?.y == scrollY";
    page.until(part).await;
    page.go(-1).await;
    page.settles("location.hash == '' && scrollY == 5000").await;
    page.go(1).await;
    page.settles(part).await;
    page.close().await;
}

/// A tab that is out of sight may be thrown away, and is then loaded again and scrolled by the browser.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn the_browser_scrolls_a_page_that_was_out_of_sight() {
    let feed = "/feed?shown=450&fails_at=455";
    let (_server, mut page) = at(feed).await;
    page.until(IDLE).await;
    let scrolls = |by: &str| format!("history.scrollRestoration == '{by}'");
    let sight = |hidden: bool| {
        format!(
            "Object.defineProperty(document, 'hidden', {{value: {hidden}, configurable: true}}); \
             document.dispatchEvent(new Event('visibilitychange', {{bubbles: true}}))"
        )
    };
    page.read(&format!("scrollTo(0, 5000); {}", sight(true)))
        .await;
    page.until("history.state?.y == 5000").await;
    page.settles(&scrolls("auto")).await;
    page.read(&sight(false)).await;
    page.settles(&scrolls("manual")).await;
    page.close().await;
}

/// A policy without `'unsafe-inline'` refuses a style in markup, and not one that a script gives an element. What it gives
/// the root is of the window, such as how high the keyboard is, and is not the page's to put back.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_style_that_a_script_gave_is_put_back_where_a_policy_refuses_one_in_markup() {
    let draft = "/draft?is_held=true";
    let server = Server::start();
    server.app.answer();
    let mut page = Chrome::open(&server.address(draft)).await;
    page.until(&shows("Draft", draft)).await;
    page.read(
        "window.refused = []; document.addEventListener('securitypolicyviolation', evt => \
         window.refused.push(evt.violatedDirective)); \
         document.documentElement.style.setProperty('--inset', '1px'); \
         document.querySelector('#to-album').style.cssText = 'position: fixed; top: 0; z-index: 1'; \
         document.querySelector('#tall').style.cssText = 'height: 4000px; opacity: 0.5; transition: opacity 1s'; \
         scrollTo(0, 1500)",
    )
    .await;
    page.until("history.state?.y == 1500").await;
    page.press("#to-album").await;
    page.until(&format!("{} && {IDLE}", shows("Album", "/albums/a")))
        .await;
    server.app.hold();
    page.read(
        "document.documentElement.style.setProperty('--inset', '2px'); \
         window.moved = 0; document.addEventListener('transitionrun', () => window.moved++)",
    )
    .await;
    page.go(-1).await;
    page.until(&shows("Draft", draft)).await;
    page.settles("window.refused.length == 0").await;
    page.settles(&format!(
        "{} && scrollY == 1500 && window.moved == 0 && document.querySelector('#tall').style.height == '4000px' \
         && document.documentElement.style.cssText == '--inset: 2px;'",
        shows("Draft", draft)
    ))
    .await;
    server.app.answer();
    page.settles(&format!(
        "{} && {IDLE} && window.refused.length == 0 && !document.querySelector('[style], [data-left-style]')",
        shows("Draft", draft)
    ))
    .await;
    page.close().await;
}

/// Neither what is kept nor what Datastar is told to ignore is compared, so the answer could not change it.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_not_compared_is_as_the_server_draws_it_once_it_answers() {
    let slow = "/slow?is_held=true";
    let server = Server::start();
    server.app.answer();
    let mut page = Chrome::open(&server.address(slow)).await;
    page.until(&shows("Slow", slow)).await;
    let drawn = "[...document.querySelectorAll('#kept-as-drawn, #ignored')].map(at => at.textContent).join()";
    let before = page.read(drawn).await;
    page.press("#to-feed").await;
    page.until("document.querySelector('#heading').textContent == 'Feed'")
        .await;
    server.app.hold();
    page.go(-1).await;
    page.settles(&format!("{} && {drawn} == {before}", shows("Slow", slow)))
        .await;
    server.app.answer();
    page.settles(&format!(
        "{} && {IDLE} && {drawn}.split(',').length == 2 && {drawn}.split(',').every(at => !{before}.split(',').includes(at))",
        shows("Slow", slow)
    ))
    .await;
    page.close().await;
}

/// The page that it came with was left before the server answered, and this one has it too.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_came_with_a_stored_page_stays_on_the_next_that_has_it() {
    let slow = "/slow?is_held=true";
    let mut server = Server::start();
    server.app.answer();
    let mut page = Chrome::open(&server.address(slow)).await;
    page.until(&shows("Slow", slow)).await;
    page.press("#to-feed").await;
    page.until("document.querySelector('#heading').textContent == 'Feed'")
        .await;
    server.app.hold();
    page.go(-1).await;
    page.until(&shows("Slow", slow)).await;
    page.press("#to-home").await;
    page.settles(&format!("{} && {IDLE}", shows("Home", "/")))
        .await;
    page.read("document.querySelector('#ignored').textContent = 'playing'")
        .await;
    // The whole page is sent to one that has missed something.
    server.stop();
    server.app.act("meanwhile");
    sleep(Duration::from_millis(300)).await;
    server.start_again();
    page.until(&did("meanwhile")).await;
    page.settles("document.querySelector('#ignored').textContent == 'playing'")
        .await;
    page.close().await;
}

/// A list is left as often while more of it is on its way as at any other time.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_that_is_left_while_it_grows_is_shown_at_once_too() {
    let feed = "/feed?ms=60000";
    let (_server, mut page) = at(feed).await;
    page.until("document.body.ariaBusy == 'true'").await;
    page.press("#to-plain").await;
    page.settles(&format!(
        "{} && document.body.pages.has('{feed}') && !document.body.pages.get('{feed}').includes(' aria-busy=\"true\"')",
        shows("Plain", "/plain")
    ))
    .await;
    page.close().await;
}

/// A link that signs somebody out leads elsewhere, and what they had open is not to be seen by going back.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_visit_that_is_redirected_forgets_the_pages_before_it() {
    let (_server, mut page) = at("/").await;
    page.press("#to-plain").await;
    page.settles(&format!(
        "{} && document.body.pages.has('/')",
        shows("Plain", "/plain")
    ))
    .await;
    // Not to the page that is open, which would be loaded whole and have no pages to forget.
    page.read(
        "window.is_same = true, document.querySelector('#to-feed').href = '/feed?leaves_at=5'",
    )
    .await;
    page.press("#to-feed").await;
    page.settles(&format!(
        "window.is_same && {} && document.body.pages.size == 0",
        shows("Third", "/third")
    ))
    .await;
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

/// Such as the width of a column that somebody has dragged, which the application has the page keep.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_style_that_the_page_preserves_is_as_it_was_left_last() {
    let is = |width: &str| {
        format!(
            "{} && {IDLE} && document.querySelector('#side').style.width == '{width}' \
             && !document.querySelector('[data-left-style]')",
            shows("Home", "/")
        )
    };
    let wide = |width: &str| format!("document.querySelector('#side').style.width = '{width}'");
    let (_server, mut page) = at("/").await;
    page.read(&wide("200px")).await;
    page.press("#to-plain").await;
    page.until(&format!("{} && {IDLE}", shows("Plain", "/plain")))
        .await;
    page.read(&wide("300px")).await;
    page.go(-1).await;
    page.settles(&is("300px")).await;
    // A page without that column has nothing to preserve.
    page.read("document.querySelector('#to-third').href = '/albums/a'")
        .await;
    page.press("#to-third").await;
    page.until(&format!("{} && {IDLE}", shows("Album", "/albums/a")))
        .await;
    page.go(-1).await;
    page.settles(&is("300px")).await;
    page.close().await;
}
