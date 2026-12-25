//! What a browser does with the site, in Chrome. These are ignored unless asked for, since they need it:
//! `cargo test -- --ignored`.

#[path = "../../tests/browser/chrome.rs"]
#[expect(dead_code, reason = "the crate's own tests use more of it")]
pub mod chrome;

use serde_json::json;
use tokio::net::TcpListener;

use askamastar_site::docs;

use crate::app;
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
    for name in ["#nell", "#idris"] {
        let price = within(name, "#quote");
        page.until(&format!("{price}?.textContent.includes('£420')"))
            .await;
    }
    for (from, step) in [("#nell", 2), ("#idris", 3)] {
        let press = within(from, &format!("#step-{step} button"));
        page.read(&format!("{press}.click()")).await;
        let is_ticked = |name| {
            let button = within(name, &format!("#step-{step} button"));
            format!("{button}?.ariaChecked == 'true'")
        };
        // The database may still be asked for what another window opened with, and what was ticked just before is said with
        // this. The price comes by itself, and is not said.
        let says = |name| {
            let told = within(name, "#told");
            format!(
                "/^Queries: (?!.*price).*step {step}.* Sent: (step-2, )?step-{step}.$/.test({told}.textContent)"
            )
        };
        for name in ["#nell", "#idris"] {
            page.until(&format!("{} && {}", is_ticked(name), says(name)))
                .await;
        }
    }
    page.close().await;
}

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

/// Of the page that is open, the least contrast that a text has with what is behind it, and which text that is.
const LEAST: &str = "(() => {
    const canvas = Object.assign(document.createElement('canvas'), {width: 1, height: 1});
    const paint = canvas.getContext('2d', {willReadFrequently: true});
    const seen = (colours) => {
        paint.clearRect(0, 0, 1, 1);
        for (const colour of colours) { paint.fillStyle = colour; paint.fillRect(0, 0, 1, 1); }
        return paint.getImageData(0, 0, 1, 1).data;
    };
    const light = (colour) => [.2126, .7152, .0722].reduce((sum, part, nth) => {
        const share = colour[nth] / 255;
        return sum + part * (share <= .04045 ? share / 12.92 : ((share + .055) / 1.055) ** 2.4);
    }, 0);
    let least = [21, ''];
    const known = new Map();
    const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (texts.nextNode()) {
        const element = texts.currentNode.parentElement;
        const text = texts.currentNode.textContent.trim();
        if (!text || !element.checkVisibility() || element.closest('script, style, .skip')) continue;
        const colours = [getComputedStyle(element).color];
        for (let around = element; around; around = around.parentElement) {
            colours.unshift(getComputedStyle(around).backgroundColor);
        }
        const key = colours.join();
        if (known.has(key)) continue;
        const [one, other] = [seen(colours.slice(0, -1)), seen(colours)].map(light);
        const contrast = (Math.max(one, other) + .05) / (Math.min(one, other) + .05);
        known.set(key, contrast);
        if (contrast < least[0]) least = [contrast, `${text.slice(0, 40)} in ${element.className || element.tagName}`];
    }
    return least;
})()";

#[tokio::test]
#[ignore = "needs Chrome"]
async fn every_text_can_be_read_in_the_dark_and_in_the_light() {
    let at = serve().await;
    let mut page = Chrome::open(&at).await;
    for scheme in ["dark", "light"] {
        let features = json!({"features": [
            {"name": "prefers-color-scheme", "value": scheme},
            {"name": "prefers-reduced-motion", "value": "reduce"},
        ]});
        page.ask("Emulation.setEmulatedMedia", features).await;
        let docs = docs::all().iter().map(docs::Doc::address);
        let others = ["/list/tasks/3", "/window/", "/search?q=part"];
        for address in docs.chain(others.map(str::to_owned)) {
            page.ask("Page.navigate", json!({"url": format!("{at}{address}")}))
                .await;
            page.until(&format!(
                "location.pathname + location.search == '{address}' && document.readyState == 'complete'"
            ))
            .await;
            let least = page.read(LEAST).await;
            assert!(
                least[0].as_f64().is_some_and(|contrast| contrast >= 4.5),
                "{address} {scheme}: {least}"
            );
        }
    }
    page.close().await;
}

/// What has just changed is on a ground of its own for a moment, which is held here to be measured.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_lit_can_be_read() {
    let mut page = Chrome::open(&format!("{}/list/", serve().await)).await;
    for (scheme, step) in [("dark", 2), ("light", 3)] {
        let features = json!({"features": [{"name": "prefers-color-scheme", "value": scheme}]});
        page.ask("Emulation.setEmulatedMedia", features).await;
        // Not with the mouse, under which a step is in another colour.
        page.read(&format!(
            "document.querySelector('#step-{step} button').click()"
        ))
        .await;
        page.until(&format!(
            "(() => {{
                const [fades, lit] = [true, false].map(is => document.getAnimations().filter(each => each instanceof CSSTransition == is));
                lit.forEach(each => {{ each.pause(); each.currentTime = 0; }});
                const isLit = name => lit.some(each => each.effect.target.matches(name));
                return !fades.length && document.querySelector('#step-{step} button').ariaChecked == 'true' &&
                    ['#step-{step}', '#sent li', '#queries li'].every(isLit);
            }})()"
        ))
        .await;
        let least = page.read(LEAST).await;
        assert!(
            least[0].as_f64().is_some_and(|contrast| contrast >= 4.5),
            "{scheme}: {least}"
        );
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
async fn what_is_ticked_above_is_ticked_in_the_windows_further_down() {
    let at = serve().await;
    let mut page = Chrome::open(&at).await;
    on_a_phone(&mut page).await;
    // They are asked for once they are near.
    page.read("document.querySelector('#later-nell').scrollIntoView()")
        .await;
    page.read("document.querySelector('#later-idris').scrollIntoView()")
        .await;
    for name in ["#nell", "#later-nell", "#later-idris"] {
        page.until(&format!("!!{}", within(name, "#step-2 button")))
            .await;
    }
    page.read(&format!("{}.click()", within("#nell", "#step-2 button")))
        .await;
    for name in ["#later-nell", "#later-idris"] {
        let button = within(name, "#step-2 button");
        page.until(&format!("{button}?.ariaChecked == 'true'"))
            .await;
        let fits = "getBoundingClientRect().right <= innerWidth";
        page.until(&format!("document.querySelector('{name}').{fits}"))
            .await;
    }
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
        "/website",
        "/bookshop/",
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
