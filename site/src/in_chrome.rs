//! What a browser does with the site, in Chrome. These are ignored unless asked for, since they need it:
//! `cargo test -- --ignored`.

#[path = "../../tests/browser/chrome.rs"]
#[expect(dead_code, reason = "the crate's own tests use more of it")]
pub mod chrome;

use serde_json::json;
use tokio::net::TcpListener;

use crate::{app, docs};
use chrome::Chrome;

/// Where the site is served for a test.
pub async fn serve() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async { axum::serve(listener, app()).await });
    at
}

/// Makes the window as large as a phone.
async fn on_a_phone(page: &mut Chrome) {
    let phone = json!({"width": 390, "height": 844, "deviceScaleFactor": 2, "mobile": false});
    page.ask("Emulation.setDeviceMetricsOverride", phone).await;
}

/// Opens a page in a browser of its own, but as the same visitor each time.
async fn open_as_one(at: &str, path: &str) -> Chrome {
    let mut page = Chrome::open(&format!("{at}/search")).await;
    let cookie = json!({"url": at, "name": "visitor", "value": "1"});
    page.ask("Network.setCookie", cookie).await;
    let to = json!({"url": format!("{at}{path}")});
    page.ask("Page.navigate", to).await;
    let is_there = "document.readyState == 'complete' && !!document.body.visit";
    page.until(&format!("location.pathname == '{path}' && {is_there}"))
        .await;
    page
}

/// What is in the frame that `name` finds, for a script.
pub fn within(name: &str, what: &str) -> String {
    format!("document.querySelector('{name}').contentDocument?.querySelector('{what}')")
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_ticked_in_one_window_of_the_first_page_is_ticked_in_the_other() {
    let at = serve().await;
    let mut page = Chrome::open(&at).await;
    // The price comes by itself, and is not said.
    for name in ["#nell", "#idris"] {
        let price = within(name, "#quote");
        page.until(&format!("{price}?.textContent.includes('£420')"))
            .await;
    }
    page.until("document.querySelector('#told').textContent == 'Tick something.'")
        .await;
    for (from, step) in [("#nell", 2), ("#idris", 3)] {
        let press = within(from, &format!("#step-{step} button"));
        page.read(&format!("{press}.click()")).await;
        let is_ticked = |name| {
            let button = within(name, &format!("#step-{step} button"));
            format!("{button}?.ariaChecked == 'true'")
        };
        // The database may still be asked for what another window opened with.
        let says = format!(
            "/^Queries .*step {step}.*Sent .*step-{step}$/.test(document.querySelector('#told').textContent)"
        );
        let (nell, idris) = (is_ticked("#nell"), is_ticked("#idris"));
        page.until(&format!("{nell} && {idris} && {says}")).await;
    }
    page.close().await;
}

fn edges(of: &str) -> String {
    format!("document.querySelector('{of}').getBoundingClientRect()")
}

/// The windows lie over what is read, in a box as large as the room.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_the_first_page_begins_with_can_be_pressed() {
    let at = serve().await;
    let mut page = Chrome::open(&at).await;
    for width in [1440, 1280, 390] {
        let window =
            json!({"width": width, "height": 900, "deviceScaleFactor": 1, "mobile": false});
        page.ask("Emulation.setDeviceMetricsOverride", window).await;
        for (link, to) in [("first-child", "/list/"), ("last-child", "/tutorial")] {
            page.until(&format!(
                "innerWidth == {width} && !!document.querySelector('.begin')"
            ))
            .await;
            page.press(&format!(".begin a:{link}")).await;
            page.until(&format!("location.pathname == '{to}'")).await;
            page.go(-1).await;
            page.until("location.pathname == '/'").await;
        }
    }
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn there_is_a_way_to_the_search_on_every_page_of_a_phone() {
    let at = serve().await;
    let mut page = Chrome::open(&at).await;
    on_a_phone(&mut page).await;
    for address in ["/", "/tutorial", "/list/"] {
        let to = json!({"url": format!("{at}{address}")});
        page.ask("Page.navigate", to).await;
        page.until(&format!(
            "location.pathname == '{address}' && !!document.querySelector('.find')"
        ))
        .await;
        page.press(".find").await;
        page.until("location.pathname == '/search' && document.activeElement.id == 'q'")
            .await;
    }
    page.close().await;
}

/// The frames are laid out as they were drawn and scaled as the picture is. What is read has a least size, so it has the
/// least room in the narrowest window that has each picture.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_stands_in_the_room_is_where_the_picture_has_it() {
    let at = serve().await;
    let mut page = Chrome::open(&at).await;
    for (width, left, wide) in [
        (1800, 723.0 / 1440.0, 294.0 / 1440.0),
        (1290, 723.0 / 1440.0, 294.0 / 1440.0),
        (1090, 723.0 / 1440.0, 294.0 / 1440.0),
        (800, 47.0 / 768.0, 310.0 / 768.0),
        (710, 47.0 / 768.0, 310.0 / 768.0),
        (390, 25.0 / 390.0, 340.0 / 390.0),
        (320, 25.0 / 390.0, 340.0 / 390.0),
    ] {
        let window =
            json!({"width": width, "height": 900, "deviceScaleFactor": 1, "mobile": false});
        page.ask("Emulation.setDeviceMetricsOverride", window).await;
        page.until(&format!(
            "(({{left, width}}, room) => Math.abs(left / room - {left}) < .002 && Math.abs(width / room - {wide}) < .002)
                (document.querySelector('#nell').getBoundingClientRect(), document.querySelector('.room').clientWidth)"
        ))
        .await;
        // And what is read has room above them, or beside them, with what they stand in around them.
        for read in [".lead", ".lead code"] {
            for stands in ["#nell", "#told"] {
                page.until(&format!(
                    "(edge => {read}.bottom <= {stands}.top - edge || {read}.right <= {stands}.left - edge)
                        (document.querySelector('.room').clientWidth * .02)",
                    read = edges(read),
                    stands = edges(stands),
                ))
                .await;
            }
        }
    }
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_tick_says_beside_the_list_what_was_asked_and_sent() {
    let at = serve().await;
    let mut list = open_as_one(&at, "/list/").await;
    let mut docs = open_as_one(&at, "/how-it-works").await;
    let latest = |list: &str, what: &str| {
        format!("document.querySelector('#{list} li')?.textContent == '{what}'")
    };
    list.until(&latest("sent", "quote")).await;
    // In a window as small as this the list is in a drawer.
    docs.press("#list summary").await;
    docs.until(&format!("!!{}", within(".aside iframe", "#step-2")))
        .await;
    list.press("#step-2 button").await;
    let (asked, sent) = (latest("queries", "step 2"), latest("sent", "step-2"));
    list.until(&format!("{asked} && {sent}")).await;
    let told = within(".aside iframe", "#told");
    docs.until(&format!(
        "/^Queries: .*step 2.* Sent: step-2.$/.test({told}.textContent)"
    ))
    .await;
    list.close().await;
    docs.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn the_minutes_are_not_on_the_list() {
    let at = serve().await;
    let mut page = Chrome::open(&format!("{at}/list/")).await;
    page.until("!!document.querySelector('#ago')").await;
    let sent = |elements: &str| {
        format!(
            "document.dispatchEvent(new CustomEvent('datastar-fetch', {{detail: {{
                type: 'datastar-patch-elements', el: document.body, argsRaw: {{elements: '{elements}'}}
            }}}}))"
        )
    };
    page.read(&sent("<time id=\"ago\">as of 9 min ago</time>"))
        .await;
    page.until("document.querySelector('#ago').textContent == 'as of 9 min ago'")
        .await;
    page.read(&sent("<p id=\"progress\">All done</p>")).await;
    let list = "[...document.querySelectorAll('#sent li')].map(line => line.textContent).join()";
    page.settles(&format!("{list} == 'progress,quote'")).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_figure_of_the_readme_fits_a_phone() {
    let at = serve().await;
    let mut page = Chrome::open(&at).await;
    let drawn = "[...document.querySelectorAll('picture img')].map(img => {
        img.loading = 'eager';
        return img.complete && img.naturalWidth && [
            img.currentSrc.includes('-narrow'),
            img.parentElement.parentElement.scrollWidth <= img.parentElement.parentElement.clientWidth,
        ].join(' ');
    })";
    let all = |is: &str| format!("{drawn}.length == 2 && {drawn}.every(is => is == '{is}')");
    page.until(&all("false true")).await;
    on_a_phone(&mut page).await;
    page.until(&all("true true")).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_typed_is_found_and_leads_to_where_it_is_said() {
    let at = serve().await;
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
    let at = serve().await;
    let mut page = Chrome::open(&at).await;
    let small = json!({"width": 320, "height": 640, "deviceScaleFactor": 1, "mobile": false});
    page.ask("Emulation.setDeviceMetricsOverride", small).await;
    let docs = docs::all().iter().map(docs::Doc::address);
    let others = [
        "/list/",
        "/list/tasks/3",
        "/window/",
        "/search?q=part",
        "/nothing",
    ];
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
