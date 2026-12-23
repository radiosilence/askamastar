//! What a browser does with the site, in Chrome. These are ignored unless asked for, since they need it:
//! `cargo test -- --ignored`.

#[path = "../../tests/browser/chrome.rs"]
#[expect(dead_code, reason = "the crate's own tests use more of it")]
pub mod chrome;

use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::pass::kitchen::{Kitchen, Stage};
use crate::{app, docs};
use chrome::Chrome;

/// The site, and where it is.
pub async fn serve() -> (Kitchen, String) {
    let kitchen = Kitchen::default();
    kitchen.begin();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    let app = app(kitchen.clone(), watch::channel(()).0);
    tokio::spawn(async { axum::serve(listener, app).await });
    (kitchen, at)
}

/// That the latest thing in the list of what was asked, or sent, is `what`.
fn latest(list: &str, what: &str) -> String {
    format!("document.querySelector('#{list} li')?.textContent == '{what}'")
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_press_says_beside_the_page_what_was_asked_and_sent() {
    let (kitchen, at) = serve().await;
    let mut page = Chrome::open(&format!("{at}/how-it-works")).await;
    let mut other = Chrome::open(&format!("{at}/kitchen/grill")).await;
    let sent = "document.querySelectorAll('#sent li').length";
    assert_eq!(page.read(sent).await, json!(0));
    // In a window as small as this the kitchen is in a drawer.
    page.press("#kitchen summary").await;
    page.press("#step-2 button").await;
    for page in [&mut page, &mut other] {
        let (asked, sent) = (latest("queries", "dish 2"), latest("sent", "dish-2"));
        page.settles(&format!("{asked} && {sent}")).await;
        page.until("document.querySelector('#dish-2').className == 'cooking'")
            .await;
    }
    assert_eq!(page.read(sent).await, json!(1));

    kitchen.step(2, Stage::Ready);
    kitchen.step(3, Stage::Ready);
    page.until("!!document.querySelector('#tally-1 button')")
        .await;
    page.press("#tally-1 button").await;
    let (asked, sent) = (
        latest("queries", "open tickets"),
        latest("sent", "no ticket-1"),
    );
    page.until(&format!("{asked} && {sent}")).await;
    page.close().await;
    other.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_sent_is_listed_once_after_going_from_page_to_page() {
    let (_, at) = serve().await;
    let mut page = Chrome::open(&format!("{at}/reference")).await;
    page.read("window.loaded = 'once'").await;
    for to in ["/kitchen", "/reference", "/kitchen"] {
        page.press(&format!("header a[href='{to}']")).await;
        page.settles(&format!("location.pathname == '{to}'")).await;
    }
    let sent = "[...document.querySelectorAll('#sent li')].map(li => li.textContent).join()";
    let before = page.read(sent).await;
    page.press("#step-5 button").await;
    let before = before.as_str().unwrap();
    let after = ["dish-5", before].join(if before.is_empty() { "" } else { "," });
    page.settles(&format!("{sent} == '{after}' && window.loaded == 'once'"))
        .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn only_what_is_new_is_printed_on_a_page_that_was_gone_to() {
    let (_, at) = serve().await;
    let mut page = Chrome::open(&at).await;
    page.press("header a[href='/kitchen']").await;
    page.settles("location.pathname == '/kitchen'").await;
    page.read(
        "window.printed = [], Element.prototype.animate = (animate => function (frames, how) {
            if (how == 2500 && this.closest('#queries')) printed.push(this.textContent);
            return animate.call(this, frames, how);
        })(Element.prototype.animate)",
    )
    .await;
    page.press("#step-5 button").await;
    page.settles(&latest("queries", "dish 5")).await;
    page.settles("printed.length > 0").await;
    assert_eq!(page.read("printed.join()").await, json!("dish 5"));
    page.close().await;
}

/// Makes the window as large as a phone.
async fn on_a_phone(page: &mut Chrome) {
    let phone = json!({"width": 390, "height": 844, "deviceScaleFactor": 2, "mobile": false});
    page.ask("Emulation.setDeviceMetricsOverride", phone).await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_press_says_what_it_did_over_the_rail_where_the_list_is_out_of_sight() {
    let (_, at) = serve().await;
    let mut page = Chrome::open(&format!("{at}/kitchen")).await;
    on_a_phone(&mut page).await;
    page.press("#step-2 button").await;
    // The two are sent apart, and a busy server may send either first.
    let slip =
        "[...document.querySelectorAll('.slip span')].map(line => line.textContent).sort().join()";
    page.until(&format!("{slip} == 'Asked dish 2,Sent dish-2'"))
        .await;
    let covered = "(slip => [...document.querySelectorAll('.kit button')].filter(button => {
        const is = button.getBoundingClientRect();
        return is.right > slip.left && is.left < slip.right && is.bottom > slip.top && is.top < slip.bottom;
    }).length)(document.querySelector('.slip').getBoundingClientRect())";
    assert_eq!(page.read(covered).await, json!(0));

    // It leads to the list, beside which there is no need of it.
    page.press(".slip").await;
    let in_sight = "(list => list.top >= 0 && list.bottom <= innerHeight)
        (document.querySelector('#sent').getBoundingClientRect())";
    page.until(in_sight).await;
    page.until("!document.querySelector('.slip')").await;
    page.read("document.querySelector('#step-2 button').click()")
        .await;
    page.settles(&format!(
        "document.querySelectorAll('#sent li').length > 1 && {slip} == ''"
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn how_long_a_ticket_has_waited_is_not_on_the_list() {
    let (_, at) = serve().await;
    let mut page = Chrome::open(&format!("{at}/kitchen")).await;
    let sent = |elements: &str| {
        format!(
            "document.dispatchEvent(new CustomEvent('datastar-fetch', {{detail: {{
                type: 'datastar-patch-elements', el: document.body, argsRaw: {{elements: '{elements}'}}
            }}}}))"
        )
    };
    page.read(&sent("<time id=\"waited-1\">9 min</time>")).await;
    page.until("document.querySelector('#waited-1').textContent == '9 min'")
        .await;
    page.read(&sent("<footer id=\"tally-1\"><p>None</p></footer>"))
        .await;
    let list = "[...document.querySelectorAll('#sent li')].map(line => line.textContent).join()";
    page.settles(&format!("{list} == 'tally-1'")).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_picture_of_the_story_fits_a_phone() {
    let (_, at) = serve().await;
    let mut page = Chrome::open(&at).await;
    let drawn = "[...document.querySelectorAll('picture img')].map(img => {
        img.loading = 'eager';
        return img.complete && img.naturalWidth && [
            img.currentSrc.includes('-narrow'),
            img.parentElement.parentElement.scrollWidth <= img.parentElement.parentElement.clientWidth,
        ].join(' ');
    })";
    let all = |is: &str| format!("{drawn}.length == 6 && {drawn}.every(is => is == '{is}')");
    page.until(&all("false true")).await;
    on_a_phone(&mut page).await;
    page.until(&all("true true")).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_typed_is_found_and_leads_to_where_it_is_said() {
    let (_, at) = serve().await;
    let mut page = Chrome::open(&format!("{at}/search")).await;
    page.write("#q", "what it costs").await;
    let first = "document.querySelector('#found a')";
    page.until(&format!(
        "{first}?.textContent == 'What it costs' && location.search == '?q=what+it+costs'"
    ))
    .await;
    let to = page
        .read(&format!("{first}.href.replace(location.origin, '')"))
        .await;
    page.press("#found a").await;
    page.until(&format!("location.pathname + location.hash == {to}"))
        .await;
    page.until("Math.abs(document.querySelector(location.hash).getBoundingClientRect().top) < 100")
        .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn no_page_is_wider_than_a_small_window() {
    let (_, at) = serve().await;
    let mut page = Chrome::open(&at).await;
    let small = json!({"width": 320, "height": 640, "deviceScaleFactor": 1, "mobile": false});
    page.ask("Emulation.setDeviceMetricsOverride", small).await;
    let docs = docs::all().iter().map(docs::Doc::address);
    let others = ["/kitchen", "/kitchen/grill", "/search?q=part", "/nothing"];
    for address in docs.chain(others.map(str::to_owned)) {
        page.ask("Page.navigate", json!({"url": format!("{at}{address}")}))
            .await;
        page.until(&format!(
            "location.pathname + location.search == '{address}' && document.readyState == 'complete'"
        ))
        .await;
        page.read("document.querySelectorAll('details').forEach(details => details.open = true)")
            .await;
        // Its scrollbar takes some of the window on one system, and is drawn over the page on another.
        let beyond = "document.documentElement.scrollWidth - document.documentElement.clientWidth";
        assert_eq!(page.read(beyond).await, json!(0), "beyond {address}");
    }
    page.close().await;
}
