//! What a browser does with the attributes, in Chrome. They are ignored unless asked for, since they need it:
//! `mise run browser`.

mod app;
mod chrome;
#[path = "../../examples/kitchen/main.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod example;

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

/// How many rows there are, beside what the address says.
const ROWS: &str = "document.querySelectorAll('#rows li').length";

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_grows_as_its_end_comes_near_and_is_one_entry_in_the_history() {
    let (server, mut page) = at("/plain").await;
    page.press("#to-feed").await;
    // Five rows do not fill the window, so it goes on by itself until they do, and then waits.
    page.until(&format!("{ROWS} >= 15")).await;
    sleep(Duration::from_secs(1)).await;
    let filled = page.read(ROWS).await.as_u64().unwrap();
    assert!(filled <= 25, "{filled} rows, with nobody going down");
    page.settles(&format!(
        "{ROWS} == {filled} && scrollY == 0 && location.search == '?shown={filled}'"
    ))
    .await;
    let loads = u64::from(server.app.loads());
    assert_eq!(
        loads,
        filled / 5 + 1,
        "each length once, and the page before"
    );

    page.read("scrollTo(0, document.body.scrollHeight)").await;
    page.until(&format!("{ROWS} > {filled}")).await;
    page.go(-1).await;
    page.settles(&shows("Plain", "/plain")).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_that_fails_to_grow_waits_to_be_pressed() {
    let (server, mut page) = at("/feed?fails_at=10").await;
    page.until("!document.body.ariaBusy").await;
    sleep(Duration::from_secs(1)).await;
    assert_eq!(server.app.loads(), 2, "the page, and one try");
    page.settles(&format!("{ROWS} == 5 && location.search == '?fails_at=10'"))
        .await;
    page.press("#more").await;
    page.until(
        "location.search == '?shown=10&fails_at=10' && document.body.innerText == 'no more'",
    )
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_that_grows_does_not_become_the_page_that_says_it_is_gone() {
    let (server, mut page) = at("/feed?gone_at=10").await;
    page.read("window.loaded = 'once'").await;
    page.until("!document.body.ariaBusy").await;
    sleep(Duration::from_secs(1)).await;
    assert_eq!(server.app.loads(), 2, "the page, and one try");
    page.settles(&format!(
        "{} && {ROWS} == 5",
        shows("Feed", "/feed?gone_at=10")
    ))
    .await;
    // Whoever asks for more is told.
    page.press("#more").await;
    page.settles(&format!(
        "{} && window.loaded == 'once'",
        shows("Gone", "/feed?shown=10&gone_at=10")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn two_lists_that_fail_to_grow_are_each_tried_once() {
    let (server, mut page) = at("/feed?fails_at=10&is_double=true").await;
    page.until("!document.body.ariaBusy").await;
    sleep(Duration::from_secs(1)).await;
    assert_eq!(server.app.loads(), 3, "the page, and one try of each");
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_goes_on_growing_after_an_action_stopped_it() {
    let (server, mut page) = at("/feed?ms=500&is_live=true").await;
    page.until("document.body.ariaBusy == 'true'").await;
    page.press("#star button").await;
    page.until(&format!("{ROWS} >= 15 && !document.body.ariaBusy"))
        .await;
    assert_eq!(server.app.done(), ["star"]);
    page.until(IDLE).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_answered_after_the_list_grew_leaves_it_as_long() {
    let (server, mut page) = at("/feed?shown=60&is_live=true").await;
    page.press("#star button").await;
    page.read("scrollTo(0, document.body.scrollHeight)").await;
    page.until(&format!("{ROWS} > 60 && {IDLE}")).await;
    page.settles(&format!("{ROWS} > 60 && scrollY > 3000"))
        .await;
    assert_eq!(server.app.done(), ["star"]);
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
async fn a_list_that_leads_elsewhere_waits_to_be_pressed() {
    let (_server, mut page) = at("/feed?leaves_at=10").await;
    page.settles(&format!(
        "{} && {ROWS} == 5",
        shows("Feed", "/feed?leaves_at=10")
    ))
    .await;
    page.press("#more").await;
    page.settles(&shows("Third", "/third")).await;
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

/// It is told of what changes in its part and of nothing else, so it is loaded again as one that follows nothing is.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_an_action_did_is_shown_on_a_page_that_only_follows_a_part_of_it() {
    let (_server, mut page) = at("/still").await;
    page.press("#again button").await;
    page.settles(&format!(
        "{} && document.querySelector('#count').textContent == '1' && {IDLE}",
        did("again")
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

/// The page asks again by itself, so there is nothing for a person to be told. What tells them of a request that failed
/// goes by `data-reopen-url`, as koan-kit-web's `Flash` does.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_restart_behind_a_proxy_is_not_told_of_as_something_that_failed() {
    let (mut server, mut page) = at("/").await;
    page.read(
        "window.failed = [], document.addEventListener('datastar-fetch', ({detail: {type, el, argsRaw}}) =>\
         type == 'error' && failed.push([argsRaw.status, el.id || el.localName, !el.dataset.reopenUrl]))",
    )
    .await;
    server.stop();
    sleep(Duration::from_millis(300)).await;
    server.stand_in();
    page.until("failed.length > 0").await;
    assert_eq!(page.read("failed[0]").await, json!(["503", "body", false]));
    server.stop();
    server.app.act("while away");
    sleep(Duration::from_millis(300)).await;
    server.start_again();
    page.until(&did("while away")).await;

    page.press("#fails button").await;
    page.until("document.querySelector('#fails').hasAttribute('data-failed')")
        .await;
    assert_eq!(page.read("failed.at(-1)[2]").await, json!(true));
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

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_press_asks_for_what_it_changed_and_leaves_the_rest_of_every_page_alone() {
    let kitchen = example::Kitchen::default();
    kitchen.order();
    let any = ([127, 0, 0, 1], 0).into();
    let (at, running) = app::serve(any, |_| example::app(kitchen.clone()));
    let mut pass = Chrome::open(&format!("http://{at}/")).await;
    let mut grill = Chrome::open(&format!("http://{at}/stations/grill")).await;
    let opening = 2 * (6 + 5);
    for page in [&mut pass, &mut grill] {
        // What the two asked for as they opened is on both of them.
        page.settles(&format!(
            "document.querySelector('#queries ol').start == {opening}"
        ))
        .await;
        page.read("window.others = [...document.querySelectorAll('main *')].filter(el => !el.closest('#dish-2'))")
            .await;
    }
    pass.press("#step-2 button").await;
    let is_cooking = "document.querySelector('#dish-2').className == 'cooking'";
    grill.until(is_cooking).await;
    pass.settles(&format!(
        "{is_cooking} && document.activeElement == document.querySelector('#step-2 button')"
    ))
    .await;
    assert_eq!(kitchen.queries()[opening..], ["dish 2", "dish 2"]);
    for mut page in [pass, grill] {
        let are_left = "window.others.every(el => el.isConnected)";
        assert_eq!(page.read(are_left).await, json!(true));
        page.close().await;
    }
    running.shutdown_background();
}
