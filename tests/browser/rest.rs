//! A list whose rest comes by itself.

use std::time::Duration;

use serde_json::json;
use tokio::time::sleep;

use crate::app::Server;
use crate::away::STAYS;
use crate::chrome::Chrome;
use crate::{IDLE, at, shows};

/// Notes how many pieces come with each answer that has the rest of the list.
pub const COUNTS: &str = "window.came = []; const ask = fetch; window.fetch = async (to, how) => { \
     const answer = await ask(to, how); \
     if (how?.headers?.['askamastar-rest'] && answer.ok && !answer.redirected) answer.clone().text() \
     .then(said => window.came.push(said.split('\\f').length - 2)).catch(() => {}); \
     return answer; }; null";

/// Has nothing drawn, and so nothing put in, until the test says `draw(times)`.
const BY_HAND: &str = "window.drawing = []; window.on = 0; window.requestAnimationFrame = draw => \
     (window.on > 0 ? (window.on--, setTimeout(() => draw(performance.now()))) : window.drawing.push(draw), 0); \
     window.draw = times => { window.on = times; window.drawing.splice(0).forEach(draw => requestAnimationFrame(draw)); }; null";

/// Those that are in it, each once and in order.
pub fn has(rows: &str) -> String {
    format!(
        "(rows => rows.length == {rows} && rows.every((n, nth) => !nth || n > rows[nth - 1]))\
         ([...document.querySelectorAll('#shelf li')].map(li => +li.id.slice(4)))"
    )
}

/// What is under the header, and where from the top of the window.
pub const TOP: &str = "(li => li && li.id + ' at ' + Math.round(li.getBoundingClientRect().top))\
     (document.elementsFromPoint(300, 120).find(one => one.localName == 'li'))";

pub async fn all_of(path: &str) -> (Server, Chrome) {
    let (server, mut page) = at(path).await;
    page.until(&format!("{} && {IDLE}", has("600"))).await;
    (server, page)
}

/// Goes down to the row, and waits for that to be in the history. What is above it may turn out higher than was thought.
pub async fn down_to(page: &mut Chrome, row: u32) {
    page.until(&format!(
        "(off => Math.abs(off) > 1 ? (scrollBy(0, off), false) : history.state?.y == scrollY)\
         (document.querySelector('#row-{row}').getBoundingClientRect().top - 103)"
    ))
    .await;
    let top = page.read(TOP).await;
    assert!(
        top.as_str()
            .is_some_and(|top| top.starts_with(&format!("row-{row} "))),
        "{top}"
    );
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn the_rest_of_a_list_comes_by_itself() {
    let (server, mut page) = at("/plain").await;
    let entries = page.read("history.length").await;
    page.read("document.body.visit('/shelf')").await;
    page.settles(&format!(
        "{} && {} && {IDLE} && document.querySelector('#all').hidden",
        has("600"),
        shows("Shelf", "/shelf")
    ))
    .await;
    assert_eq!(
        page.read("history.length").await,
        json!(entries.as_u64().unwrap() + 1)
    );
    assert_eq!(
        server.app.loads(),
        3,
        "the page before, this one, and all of it once"
    );
    page.close().await;
}

/// A page that has no such list is as if there were no such thing.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_without_a_list_is_given_nothing_for_one() {
    let (_server, mut page) = at("/plain").await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.go(-1).await;
    page.settles(&shows("Plain", "/plain")).await;
    assert_eq!(page.read("'rest' in document.body").await, json!(false));
    assert_eq!(page.read("'rest' in history.state").await, json!(false));
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_press_is_followed_while_the_rest_is_on_its_way() {
    let (server, mut page) = at("/shelf?is_held=true").await;
    page.until("document.querySelector('#all').ariaBusy == 'true'")
        .await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    server.app.answer();
    page.settles(&format!("{} && {IDLE}", shows("Third", "/third")))
        .await;
    page.go(-1).await;
    page.settles(&format!("{} && {IDLE}", has("600"))).await;
    page.close().await;
}

/// One that is on its way already is not asked for again by a press, and nor is the page left for it.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn the_link_waits_for_what_is_on_its_way() {
    let (server, mut page) = at("/shelf?is_held=true").await;
    page.until("document.querySelector('#all').ariaBusy == 'true'")
        .await;
    page.press("#all").await;
    sleep(Duration::from_millis(300)).await;
    server.app.answer();
    page.settles(&format!(
        "{} && location.search == '?is_held=true'",
        has("600")
    ))
    .await;
    assert_eq!(server.app.loads(), 2);
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_that_was_left_half_way_goes_on_from_there() {
    let (_server, mut page) = at("/plain").await;
    page.read(COUNTS).await;
    page.read(BY_HAND).await;
    page.read("document.body.visit('/shelf')").await;
    page.until(&shows("Shelf", "/shelf")).await;
    page.until("window.drawing.length > 0").await;
    page.read("window.draw(4)").await;
    page.until("document.querySelectorAll('#rest > ul').length > 5 && window.drawing.length > 0")
        .await;
    let had = page
        .read("document.querySelectorAll('#rest > ul').length")
        .await;
    let had = had.as_u64().unwrap();
    assert!(had < 28);
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.go(-1).await;
    page.read("window.draw(1000)").await;
    page.settles(&format!("{} && {IDLE}", has("600"))).await;
    page.until("window.came.length == 2").await;
    assert_eq!(page.read("window.came").await, json!([28, 28 - had]));
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn going_back_has_the_same_row_in_the_same_place_before_the_answer_and_after_it() {
    let (server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    let was = page.read(TOP).await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    let loads = server.app.loads();
    server.app.act("hold");
    // What is in sight is known to the browser as it draws, so each frame is looked at after that.
    page.read(&format!(
        "window.saw = []; const drawn = new MessageChannel(); \
         drawn.port1.onmessage = ({{data: at}}) => {{ if (at == '/shelf') window.saw.push({TOP}); }}; \
         const look = () => {{ drawn.port2.postMessage(location.pathname); requestAnimationFrame(look); }}; look()"
    ))
    .await;
    page.go(-1).await;
    page.until("window.saw.length > 20").await;
    let saw = "[...new Set(window.saw)]";
    assert_eq!(page.read(saw).await, json!([was]), "before the answer");
    server.app.answer();
    page.settles(&format!("{} && {IDLE} && {TOP} == {was}", has("600")))
        .await;
    assert_eq!(
        server.app.loads(),
        loads + 1,
        "the page alone, since it has the rest"
    );
    assert_eq!(page.read(saw).await, json!([was]), "and as it came");
    page.close().await;
}

/// The browser is told how high what is in a piece is, and adds what is around that.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_piece_with_a_padding_is_as_high_after_going_back() {
    let (server, mut page) = at("/plain").await;
    server.app.act("pad");
    page.read("document.body.visit('/shelf')").await;
    page.until(&format!("{} && {IDLE}", has("600"))).await;
    down_to(&mut page, 400).await;
    let was = page.read(TOP).await;
    // Each of them, and not only those that the browser has seen.
    let high = "[...document.querySelectorAll('#rest > ul')].map(ul => ul.offsetHeight).join()";
    let all = page.read(high).await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.go(-1).await;
    page.settles(&format!("{} && {IDLE} && {TOP} == {was}", has("600")))
        .await;
    assert_eq!(page.read(high).await, all);
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_that_comes_without_its_list_is_where_it_was() {
    for how in ["reload", "forgotten", "elsewhere"] {
        let (_server, mut page) = all_of("/shelf").await;
        down_to(&mut page, 400).await;
        let was = page.read(TOP).await;
        match how {
            "reload" => {
                page.ask("Page.reload", json!({})).await;
            }
            "forgotten" => {
                page.press("#to-third").await;
                page.until(&shows("Third", "/third")).await;
                page.read("document.body.pages.clear(), document.body.rest.clear()")
                    .await;
                page.go(-1).await;
            }
            _ => {
                page.read("location.assign('/file')").await;
                page.until("location.pathname == '/file'").await;
                page.go(-1).await;
            }
        }
        page.until(&format!("{} && {IDLE}", has("600"))).await;
        page.settles(&format!(
            "{TOP} == {was} && !document.querySelector('#rest').style.minHeight"
        ))
        .await;
        page.close().await;
    }
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_search_has_nothing_of_the_list_before_it() {
    let (_server, mut page) = all_of("/shelf").await;
    page.read(
        "window.saw = []; document.addEventListener('datastar-fetch', ({detail}) => \
         detail.type == 'datastar-patch-elements' && window.saw.push(document.querySelectorAll('#shelf li').length))",
    )
    .await;
    // Three rows, and no link to more of them.
    page.write("#find input", "row 59").await;
    page.settles(&format!(
        "location.search == '?q=row+59' && {} && {IDLE}",
        has("11")
    ))
    .await;
    let saw = page.read("window.saw.at(-1)").await;
    assert_eq!(saw, json!(11), "in the task that put it there");
    // Others, which have more to them.
    page.press("#fours").await;
    page.settles(&format!(
        "location.search == '?q=4' && {} && {IDLE}",
        has("195")
    ))
    .await;
    assert_eq!(
        page.read("[...document.querySelectorAll('#shelf li')].every(li => li.id.includes('4'))")
            .await,
        json!(true)
    );
    page.go(-1).await;
    page.settles(&format!("{} && {IDLE}", has("11"))).await;
    page.close().await;
}

/// It has no link, and so nothing that knows of the list.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_with_all_of_a_list_can_be_left_for_part_of_it() {
    let (_server, mut page) = at("/shelf?whole=true").await;
    page.until(&has("600")).await;
    page.press("#fours").await;
    page.settles(&format!(
        "location.search == '?q=4' && {} && {IDLE}",
        has("195")
    ))
    .await;
    page.go(-1).await;
    page.settles(&format!(
        "location.search == '?whole=true' && {}",
        has("600")
    ))
    .await;
    page.close().await;
}

/// All of it is the page's own there.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_with_all_of_a_list_is_told_of_changes_to_it() {
    let (server, mut page) = at("/shelf?whole=true&is_live=true").await;
    page.until(&has("600")).await;
    page.read("window.row = document.querySelector('#row-310')")
        .await;
    server.app.act("mark 300");
    page.settles("document.querySelector('#row-300 b') != null")
        .await;
    server.app.act("drop 500");
    page.settles(&has("599")).await;
    assert_eq!(
        page.read("window.row == document.querySelector('#row-310')")
            .await,
        json!(true)
    );
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_change_to_one_row_brings_one_piece() {
    let (server, mut page) = all_of("/shelf?is_live=true").await;
    page.read(COUNTS).await;
    page.read("window.row = document.querySelector('#row-310')")
        .await;
    // A piece that was out of sight cannot be pressed until it is drawn.
    down_to(&mut page, 304).await;
    page.write("#row-305 input", "half a word").await;
    server.app.act("mark 300");
    page.settles(&format!(
        "document.querySelector('#row-300 b') != null && {}",
        has("600")
    ))
    .await;
    assert_eq!(page.read("window.came").await, json!([1]));
    let same = "[window.row == document.querySelector('#row-310'), document.activeElement.value]";
    assert_eq!(page.read(same).await, json!([true, "half a word"]));

    // One in what the page itself has comes by its stream, and is no change to the rest.
    server.app.act("mark 3");
    page.until("document.querySelector('#row-3 b') != null")
        .await;
    page.until("window.came.length == 2").await;
    assert_eq!(page.read("window.came").await, json!([1, 0]));

    // One that is gone moves each that comes after it.
    server.app.act("drop 300");
    page.settles(&format!(
        "{} && !document.querySelector('#row-300')",
        has("599")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_that_changes_faster_than_it_comes_gets_there() {
    let (server, mut page) = at("/shelf?is_live=true&is_held=true").await;
    page.until("document.querySelector('#all').ariaBusy == 'true'")
        .await;
    for n in 0..10 {
        server.app.act(&format!("mark {}", 100 + n));
        sleep(Duration::from_millis(100)).await;
    }
    let loads = server.app.loads();
    server.app.answer();
    page.until(&format!(
        "{} && document.querySelectorAll('#rest b').length == 10",
        has("600")
    ))
    .await;
    page.settles(IDLE).await;
    assert!(
        server.app.loads() <= loads + 3,
        "asked for once more, not for each"
    );
    page.close().await;
}

/// What was patched is not what was sent, so a row that is again as it was at first is not taken for one that the page has.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_an_action_changed_in_the_rest_can_be_undone_by_somebody_else() {
    let (server, mut page) = all_of("/shelf?is_live=true").await;
    down_to(&mut page, 300).await;
    page.press("#row-301 button").await;
    page.settles("document.querySelector('#row-301 b') != null")
        .await;
    server.app.act("clear 301");
    page.settles(&format!(
        "document.querySelector('#row-301 b') == null && {}",
        has("600")
    ))
    .await;
    page.close().await;
}

/// Datastar writes in a piece by its attributes. That is no change to what was sent.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_a_signal_writes_in_a_piece_does_not_have_it_sent_again() {
    let (server, mut page) = all_of("/shelf?is_live=true").await;
    page.until("document.querySelectorAll('#rest [data-lit]').length == 28")
        .await;
    page.press("#light").await;
    page.until("document.querySelectorAll('#rest [data-lit=yes]').length == 28")
        .await;
    page.read(COUNTS).await;
    server.app.act("mark 300");
    page.until("document.querySelector('#row-300 b') != null")
        .await;
    page.until("window.came.length > 0").await;
    assert_eq!(page.read("window.came").await, json!([1]));
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_rest_that_fails_waits_to_be_pressed() {
    let (server, mut page) = at("/plain").await;
    server.app.act("break");
    page.read("document.body.visit('/shelf')").await;
    let failed = "document.querySelector('#all')?.hasAttribute('data-failed') && !document.querySelector('#all').hidden";
    page.settles(&format!("{failed} && {}", has("40"))).await;
    assert_eq!(server.app.loads(), 3, "one try");
    page.press("#all").await;
    page.settles(failed).await;
    assert_eq!(server.app.loads(), 4, "and one for the press");
    server.app.act("mend");
    page.press("#all").await;
    page.settles(&format!(
        "{} && {IDLE} && location.search == ''",
        has("600")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_rest_that_leads_elsewhere_is_not_put_in_and_a_press_goes_there() {
    let (server, mut page) = at("/plain").await;
    server.app.act("lead");
    page.read("document.body.visit('/shelf')").await;
    page.settles(&format!(
        "document.querySelector('#all')?.hasAttribute('data-failed') && {}",
        has("40")
    ))
    .await;
    page.press("#all").await;
    page.until(&shows("Third", "/third")).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_rest_that_is_refused_has_a_press_follow_the_link() {
    let (server, mut page) = at("/plain").await;
    server.app.act("refuse");
    page.read("document.body.visit('/shelf')").await;
    page.settles(&format!(
        "document.querySelector('#all')?.hasAttribute('data-failed') && {}",
        has("40")
    ))
    .await;
    page.press("#all").await;
    page.until(
        "location.search == '?whole=true' && document.body.textContent.includes('not for you')",
    )
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn nothing_of_a_list_outlives_a_sign_out() {
    let (_server, mut page) = all_of("/shelf").await;
    page.read("window.loaded = 'once'").await;
    page.press("#sign-out button").await;
    page.until(&shows("Home", "/")).await;
    assert_eq!(page.read("window.loaded ?? null").await, json!(null));
    assert_eq!(page.read("'rest' in document.body").await, json!(false));
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_that_leads_back_shows_what_it_did_in_the_rest() {
    for path in ["/shelf", "/shelf?is_live=true"] {
        let (_server, mut page) = all_of(path).await;
        down_to(&mut page, 300).await;
        page.press("#here button").await;
        page.settles(&format!(
            "document.querySelector('#row-300 b') != null && {} && {IDLE} && {TOP}.startsWith('row-300 ')",
            has("600")
        ))
        .await;
        page.close().await;
    }
}

/// The answer has the pieces as they were asked for, and one of them is another by then.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_is_patched_while_a_newer_list_is_on_its_way_moves_nothing() {
    let server = Server::start();
    server.app.answer();
    let mut page = Chrome::open(&server.address("/shelf?is_live=true&is_held=true")).await;
    page.until(&format!("{} && {IDLE}", has("600"))).await;
    down_to(&mut page, 60).await;
    server.app.hold();
    server.app.act("mark 300");
    page.until("document.querySelector('#all').ariaBusy == 'true'")
        .await;
    page.press("#row-61 button").await;
    page.until("document.querySelector('#row-61 b') != null")
        .await;
    page.read(&format!(
        "window.wrong = 0; new MutationObserver(() => {{ window.wrong += !{}; }}) \
         .observe(document.querySelector('#rest'), {{childList: true, subtree: true}})",
        has("600")
    ))
    .await;
    server.app.answer();
    page.settles(&format!(
        "document.querySelector('#row-300 b') != null && document.querySelector('#row-61 b') != null && {} && {IDLE}",
        has("600")
    ))
    .await;
    assert_eq!(page.read("window.wrong").await, json!(0));
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_that_shrinks_while_the_rest_comes_is_not_filled_again() {
    let (server, mut page) = at("/plain").await;
    page.read(BY_HAND).await;
    page.read("document.body.visit('/shelf?is_live=true')")
        .await;
    page.until("window.drawing.length > 0").await;
    page.read("window.draw(4)").await;
    page.until("document.querySelectorAll('#rest > ul').length > 5 && window.drawing.length > 0")
        .await;
    server.app.act("cut");
    page.until(&has("40")).await;
    page.read("window.draw(1000)").await;
    page.settles(&format!(
        "{} && !document.querySelector('#all') && !document.querySelector('#rest').childElementCount",
        has("40")
    ))
    .await;
    page.close().await;
}

/// What is there of it is shorter than where they were.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_that_is_there_in_part_is_where_it_was() {
    let (_server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    let was = page.read(TOP).await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.read("document.body.pages.clear(), document.body.rest.clear()")
        .await;
    page.read(BY_HAND).await;
    page.go(-1).await;
    page.until("window.drawing.length > 0").await;
    page.read("window.draw(4)").await;
    page.until("document.querySelectorAll('#rest > ul').length > 3 && window.drawing.length > 0")
        .await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.go(-1).await;
    page.read("window.draw(1000)").await;
    page.settles(&format!("{} && {IDLE} && {TOP} == {was}", has("600")))
        .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_goes_on_after_a_visit_that_nothing_answered() {
    let (server, mut page) = at("/shelf?is_held=true").await;
    page.read(STAYS).await;
    page.until("document.querySelector('#all').ariaBusy == 'true'")
        .await;
    page.read("document.body.visit('/restarting')").await;
    page.until("window.told.length > 0").await;
    server.app.answer();
    page.settles(&format!(
        "{} && {IDLE} && {}",
        has("600"),
        shows("Shelf", "/shelf?is_held=true")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_rest_that_failed_is_asked_for_as_the_browser_is_connected_again() {
    let (server, mut page) = at("/plain").await;
    server.app.act("break");
    page.read("document.body.visit('/shelf')").await;
    page.settles("document.querySelector('#all')?.hasAttribute('data-failed')")
        .await;
    server.app.act("mend");
    page.read("dispatchEvent(new Event('online'))").await;
    page.settles(&format!("{} && {IDLE}", has("600"))).await;
    page.close().await;
}

/// A phone that was locked says that it is in sight before it says that the connection broke.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_rest_that_breaks_after_the_browser_is_connected_again_is_asked_for_once_more() {
    let (_server, mut page) = at("/plain").await;
    page.read(
        "const ask = fetch; window.asked = 0; window.fetch = (to, how) => \
         how?.headers?.['askamastar-rest'] && !window.asked++ \
         ? new Promise((_, fail) => window.breaks = () => fail(new TypeError('gone'))) : ask(to, how); null",
    )
    .await;
    page.read("document.body.visit('/shelf')").await;
    page.until("window.asked == 1").await;
    page.read("dispatchEvent(new Event('online')), window.breaks()")
        .await;
    page.settles(&format!("{} && {IDLE}", has("600"))).await;
    assert_eq!(page.read("window.asked").await, json!(2));
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_kept_in_a_piece_takes_the_first_thing_that_is_put_in_it() {
    let (_server, mut page) = all_of("/shelf").await;
    page.read("document.body.put('<p id=\"said-300\">yes</p>')")
        .await;
    page.until("document.querySelector('#kept-300 #said-300').textContent == 'yes'")
        .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn pieces_that_are_kept_are_there_after_going_back() {
    let (server, mut page) = at("/plain").await;
    server.app.act("keep");
    page.read("document.body.visit('/shelf')").await;
    page.until(&format!("{} && {IDLE}", has("600"))).await;
    down_to(&mut page, 400).await;
    let was = page.read(TOP).await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.read(BY_HAND).await;
    page.go(-1).await;
    page.until(&format!(
        "{} && !document.body.ariaBusy && window.drawing.length > 0",
        shows("Shelf", "/shelf")
    ))
    .await;
    page.read("window.draw(1000)").await;
    page.settles(&format!("{} && {IDLE} && {TOP} == {was}", has("600")))
        .await;
    page.close().await;
}

/// The list has it where it belongs as it is asked for the next time.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_something_else_put_among_the_pieces_moves_none_of_them() {
    let (server, mut page) = all_of("/shelf?is_live=true").await;
    page.read(
        "document.dispatchEvent(new CustomEvent('datastar-fetch', {detail: {type: 'datastar-patch-elements', \
         el: document.body, argsRaw: {selector: '#rest', mode: 'prepend', \
         elements: '<ul id=\"added\"><li id=\"row-9999\">row 9999.</li></ul>'}}}))",
    )
    .await;
    page.until("document.querySelector('#rest > #added') != null")
        .await;
    server.app.act("mark 300");
    page.settles(&format!(
        "{} && {IDLE} && document.querySelector('#row-300 b') && !document.querySelector('#added') \
         && document.querySelectorAll('#rest b').length == 1",
        has("600")
    ))
    .await;
    page.close().await;
}

/// Ticks a row, and writes in it.
async fn fill(page: &mut Chrome, row: u32) {
    // A piece that was out of sight cannot be pressed until it is drawn.
    page.read(
        "document.head.insertAdjacentHTML('beforeend', '<style>#rest > ul { content-visibility: visible }</style>')",
    )
    .await;
    page.press(&format!("#row-{row} [type=checkbox]")).await;
    page.write(&format!("#row-{row} [name=note]"), "half a word")
        .await;
    page.read(&format!(
        "(window.rows ??= {{}})[{row}] = document.querySelector('#row-{row}')"
    ))
    .await;
}

/// That it is the element it was, with its tick and what was written in it.
fn is_as_filled(row: u32) -> String {
    format!(
        "(row => row == window.rows[{row}] && row.querySelector('[type=checkbox]').checked \
         && row.querySelector('[name=note]').value == 'half a word')(document.querySelector('#row-{row}'))"
    )
}

/// That it is what somebody writes in.
fn is_written_in(row: u32) -> String {
    format!("document.activeElement == window.rows[{row}].querySelector('[name=note]')")
}

/// The pieces are cut by their count, so each has the first row of the next once one is taken out of the first.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_moves_to_the_piece_before_is_the_same_row() {
    for moves in [true, false] {
        let (server, mut page) = all_of("/shelf?is_live=true").await;
        if !moves {
            page.read("delete Element.prototype.moveBefore").await;
        }
        for row in [80, 60] {
            fill(&mut page, row).await;
        }
        // What is kept in one is as a script left it.
        let said = "document.querySelector('#said-300').textContent";
        page.read(&format!("{said} = 'by a script'")).await;
        server.app.act("drop 45");
        page.settles(&format!(
            "{} && {IDLE} && document.querySelector('#rest > :first-child').contains(window.rows[60]) \
             && {said} == 'by a script' && {} && {} && {}",
            has("599"),
            is_as_filled(60),
            is_as_filled(80),
            is_written_in(60)
        ))
        .await;
        page.close().await;
    }
}

/// It is in neither until the piece that it goes to has come, and somebody goes on writing in it meanwhile.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_moves_to_the_piece_after_is_the_same_row() {
    for (moves, is_named) in [(true, false), (false, false), (true, true)] {
        let (server, mut page) = at("/plain").await;
        if is_named {
            server.app.act("named");
        }
        page.read("document.body.visit('/shelf?is_live=true')")
            .await;
        page.until(&format!("{} && {IDLE}", has("600"))).await;
        if !moves {
            page.read("delete Element.prototype.moveBefore").await;
        }
        // The last of them goes to a piece that there was none of.
        for row in [599, 79, 59] {
            fill(&mut page, row).await;
        }
        page.read("document.querySelector('#row-59 [name=note]').value = 'half a '")
            .await;
        page.read(BY_HAND).await;
        server.app.act("front 1");
        page.until("window.drawing.length > 0").await;
        page.read("window.draw(1)").await;
        page.until("!window.rows[59].closest('#rest > ul') && window.drawing.length > 0")
            .await;
        page.ask("Input.insertText", json!({"text": "word"})).await;
        page.read("window.draw(1000)").await;
        page.settles(&format!(
            "document.querySelectorAll('#shelf li').length == 601 && {IDLE} && {} && {} && {} && {} \
             && document.querySelector('#rest > :last-child').contains(window.rows[599]) \
             && document.querySelectorAll('#rest > *').length == 29",
            is_as_filled(59),
            is_as_filled(79),
            is_as_filled(599),
            is_written_in(59)
        ))
        .await;
        page.close().await;
    }
}

/// It is in no piece of the answer that is on its way, and in one of the next.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_is_put_back_is_the_same_row() {
    let (server, mut page) = all_of("/shelf?is_live=true").await;
    fill(&mut page, 59).await;
    page.read(BY_HAND).await;
    server.app.act("drop 59");
    page.until("window.drawing.length > 0").await;
    page.read("window.draw(1)").await;
    page.until("!window.rows[59].closest('#rest > ul') && window.drawing.length > 0")
        .await;
    server.app.act("put 59");
    page.until("document.querySelector('#all').dataset.version == 2")
        .await;
    page.read("window.draw(1000)").await;
    page.until(&format!("{} && {IDLE}", has("600"))).await;
    page.settles(&format!("{} && {}", is_as_filled(59), is_written_in(59)))
        .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_moves_from_the_page_into_the_rest_is_the_same_row() {
    let (server, mut page) = all_of("/shelf?is_live=true").await;
    fill(&mut page, 39).await;
    server.app.act("front 1");
    page.settles(&format!(
        "document.querySelectorAll('#shelf li').length == 601 && {IDLE} \
         && document.querySelector('#rest').contains(window.rows[39]) && {} && {}",
        is_as_filled(39),
        is_written_in(39)
    ))
    .await;
    page.close().await;
}

/// One that is open is above the list here, and in it once it is closed.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_a_visit_puts_back_in_the_rest_is_the_same_row() {
    let (server, mut page) = at("/plain").await;
    server.app.act("lift");
    page.read("document.body.visit('/shelf?open=402')").await;
    page.until(&format!("{} && {IDLE}", has("599"))).await;
    page.read(
        "window.row = document.querySelector('#lifted #row-402'); \
         window.row.querySelector('[type=checkbox]').checked = true; document.body.visit('/shelf', 'stay')",
    )
    .await;
    page.settles(&format!(
        "{} && {IDLE} && document.querySelector('#rest #row-402') == window.row \
         && window.row.querySelector('[type=checkbox]').checked",
        has("600")
    ))
    .await;
    page.close().await;
}

/// The list of the page before has the same elements, and none of its rows is taken out of it.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_moves_is_where_it_was_on_the_page_before() {
    for (change, now) in [("drop 45", 599), ("front 1", 601)] {
        let (server, mut page) = all_of("/shelf?is_live=true").await;
        down_to(&mut page, 400).await;
        let top = page.read(TOP).await;
        page.press("#row-402 .alone").await;
        page.settles(&format!(
            "document.querySelector('#row-402.open') && {} && {IDLE}",
            has("600")
        ))
        .await;
        server.app.act(change);
        page.settles(&format!(
            "document.querySelectorAll('#shelf li').length == {now} && {IDLE}"
        ))
        .await;
        server.app.act("hold");
        server.app.hold();
        page.go(-1).await;
        page.settles(&format!("{} && {TOP} == {top}", has("600")))
            .await;
        server.app.answer();
        page.settles(&format!(
            "document.querySelectorAll('#shelf li').length == {now} && !document.querySelector('.open') && {IDLE} \
             && new Set([...document.querySelectorAll('#shelf li')].map(li => li.id)).size == {now}"
        ))
        .await;
        page.close().await;
    }
}

/// Each row of the rest is a piece of it.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_is_a_piece_is_the_same_row_where_it_moves() {
    let (server, mut page) = at("/plain").await;
    server.app.act("lone");
    page.read("document.body.visit('/shelf?is_live=true')")
        .await;
    page.until(&format!("{} && {IDLE}", has("600"))).await;
    for row in [300, 39] {
        fill(&mut page, row).await;
    }
    // It is another piece by what it says, and in another place.
    server.app.act("mark 300");
    server.app.act("front 1");
    page.until(&format!(
        "document.querySelectorAll('#shelf li').length == 601 && {IDLE} && !!document.querySelector('#row-300 b') \
         && document.querySelector('#rest').firstElementChild.id == 'row-39'"
    ))
    .await;
    page.settles(&format!(
        "{} && {} && {}",
        is_as_filled(39),
        is_as_filled(300),
        is_written_in(39)
    ))
    .await;
    page.close().await;
}

/// Taking one out has all after it move, each as it was sent or patched as well.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_is_a_piece_goes_on_being_written_in_as_it_moves() {
    for (moves, acts) in [
        (true, &["drop 45"][..]),
        (false, &["drop 45"]),
        (true, &["drop 45", "mark 300"]),
        (false, &["drop 45", "mark 300"]),
    ] {
        let (server, mut page) = at("/plain").await;
        server.app.act("lone");
        page.read("document.body.visit('/shelf')").await;
        page.until(&format!("{} && {IDLE}", has("600"))).await;
        if !moves {
            page.read("delete Element.prototype.moveBefore").await;
        }
        fill(&mut page, 300).await;
        // They come in one answer, since the page hears of neither.
        for act in acts {
            server.app.act(act);
        }
        page.read("document.body.visit('/shelf', 'stay')").await;
        page.until(&format!(
            "{} && {IDLE} && !!document.querySelector('#row-300 b') == {}",
            has("599"),
            acts.len() > 1
        ))
        .await;
        page.settles(&format!("{} && {}", is_as_filled(300), is_written_in(300)))
            .await;
        page.close().await;
    }
}

/// It is the first of its piece, which the list of the page before has as well.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_opens_as_a_piece_of_its_own_is_the_same_row() {
    let (server, mut page) = at("/plain").await;
    server.app.act("split");
    page.read("document.body.visit('/shelf')").await;
    page.until(&format!("{} && {IDLE}", has("600"))).await;
    fill(&mut page, 400).await;
    page.press("#row-400 .alone").await;
    page.until(&format!(
        "!!document.querySelector('#rest > #row-400.open') && {} && {IDLE}",
        has("600")
    ))
    .await;
    page.settles(&is_as_filled(400)).await;
    page.go(-1).await;
    page.settles(&format!(
        "!!document.querySelector('#rest > ul > #row-400:not(.open):first-child') && {} && {IDLE}",
        has("600")
    ))
    .await;
    page.close().await;
}

/// They may have closed the keyboard of a phone that way.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn the_focus_is_not_given_back_to_somebody_who_pressed_elsewhere() {
    let (server, mut page) = all_of("/shelf?is_live=true").await;
    fill(&mut page, 39).await;
    page.read(BY_HAND).await;
    server.app.act("front 1");
    page.until("!window.rows[39].isConnected && window.drawing.length > 0")
        .await;
    page.press("#heading").await;
    page.read("window.draw(1000)").await;
    page.until(&format!(
        "document.querySelectorAll('#shelf li').length == 601 && {IDLE}"
    ))
    .await;
    page.settles(&format!(
        "{} && document.activeElement == document.body",
        is_as_filled(39)
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_moves_from_the_rest_into_the_page_is_the_same_row() {
    // A list that has an `id` is sent the row alone, as one that is new.
    for (moves, is_live, is_known) in [
        (true, true, false),
        (false, true, false),
        (true, false, false),
        (false, false, false),
        (true, true, true),
    ] {
        let to = if is_live {
            "/shelf?is_live=true"
        } else {
            "/shelf"
        };
        let (server, mut page) = at("/plain").await;
        if is_known {
            server.app.act("known");
        }
        page.read(&format!("document.body.visit('{to}')")).await;
        page.until(&format!("{} && {IDLE}", has("600"))).await;
        if !moves {
            page.read("delete Element.prototype.moveBefore").await;
        }
        fill(&mut page, 40).await;
        server.app.act("drop 3");
        if !is_live {
            page.read("document.body.visit('/shelf', 'stay')").await;
        }
        page.until(&format!(
            "{} && {IDLE} && !document.querySelector('#rest #row-40')",
            has("599")
        ))
        .await;
        page.settles(&format!("{} && {}", is_as_filled(40), is_written_in(40)))
            .await;
        page.close().await;
    }
}

/// Does `act`, which the list hears of before the page does, and waits for the list to have `heard`. The page is told by
/// [`tell_the_page`].
async fn tell_the_list_first(server: &Server, page: &mut Chrome, act: &str, heard: &str) {
    page.read(
        "((ask, asks) => window.fetch = async (to, how) => { \
             if (how?.headers?.['askamastar-rest'] && !asks++) await new Promise(goes => window.goes = goes); \
             return ask(to, how); })(window.fetch, 0); null",
    )
    .await;
    server.app.act("mark 300");
    page.until("!!window.goes").await;
    page.read(
        "window.told = []; window.holds = evt => { if (evt.detail.el != document.body) return; \
             window.told.push(evt.detail); evt.stopImmediatePropagation(); }; \
         addEventListener('datastar-fetch', window.holds, true)",
    )
    .await;
    server.app.act(act);
    page.until("window.told.some(({type}) => type == 'datastar-patch-elements')")
        .await;
    page.read("window.goes()").await;
    page.until(&format!("{heard} && {IDLE}")).await;
}

async fn tell_the_page(page: &mut Chrome) {
    page.read(
        "removeEventListener('datastar-fetch', window.holds, true); \
         window.told.forEach(detail => document.dispatchEvent(new CustomEvent('datastar-fetch', {detail})))",
    )
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_the_list_hears_of_before_the_page_is_the_same_row() {
    for (act, row, heard, now) in [
        (
            "front 1",
            39,
            "!!document.querySelector('#rest #row-39')",
            601,
        ),
        (
            "drop 3",
            40,
            "!document.querySelector('#rest #row-40')",
            599,
        ),
    ] {
        for done in [&[][..], &["lone"], &["known"], &["lone", "known"]] {
            let (server, mut page) = at("/plain").await;
            for what in done {
                server.app.act(what);
            }
            page.read("document.body.visit('/shelf?is_live=true')")
                .await;
            page.until(&format!("{} && {IDLE}", has("600"))).await;
            fill(&mut page, row).await;
            tell_the_list_first(&server, &mut page, act, heard).await;
            tell_the_page(&mut page).await;
            page.settles(&format!(
                "document.querySelectorAll('#shelf li').length == {now} && {IDLE} \
                 && !!document.querySelector('#rest #row-{row}') == {} && {} && {}",
                row == 39,
                is_as_filled(row),
                is_written_in(row)
            ))
            .await;
            page.close().await;
        }
    }
}

/// One more before all others has the list hear of a row with something kept in it, which is the last of the page's own.
const TO_THE_REST: (&str, &str) = ("front 1", "!!document.querySelector('#rest #row-0')");

/// The page where that is so.
async fn all_before_the_last() -> (Server, Chrome) {
    let (server, mut page) = all_of("/shelf?is_live=true").await;
    for _ in 1..40 {
        server.app.act("front 1");
    }
    page.until(&format!(
        "document.querySelectorAll('#shelf li').length == 639 && {IDLE}"
    ))
    .await;
    (server, page)
}

/// What somebody put in something kept comes with it, and is not what the server says of a row that is new.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_kept_in_a_row_that_the_list_hears_of_first_stays_in_it() {
    let (server, mut page) = all_before_the_last().await;
    page.read(
        "window.row = document.querySelector('#row-0'); window.row.querySelector('#said-0').textContent = 'said'; \
         window.row.querySelector('#title-0').value = 'half a word'",
    )
    .await;
    let (act, heard) = TO_THE_REST;
    tell_the_list_first(&server, &mut page, act, heard).await;
    tell_the_page(&mut page).await;
    page.settles(&format!(
        "document.querySelectorAll('#shelf li').length == 640 && {IDLE} && document.querySelector('#rest #row-0') == window.row \
         && document.querySelector('#said-0').textContent == 'said' && document.querySelector('#title-0').value == 'half a word'"
    ))
    .await;
    page.close().await;
}

/// The page has both for a moment. Datastar's patch is not to have it forgotten that somebody has used the new one, and
/// what is kept in that is of the same row.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_new_row_that_somebody_has_used_stays() {
    for (does, has_done) in [
        (
            "[type=checkbox]",
            "row.querySelector('[type=checkbox]').checked",
        ),
        ("form button", "!!row.querySelector('form[data-failed]')"),
    ] {
        let (server, mut page) = all_before_the_last().await;
        page.read(
            "document.head.insertAdjacentHTML('beforeend', '<style>#rest > ul { content-visibility: visible }</style>'); \
             document.querySelector('#said-0').textContent = 'said'; \
             (ask => window.fetch = async (to, how) => { if (!String(to).endsWith('/shelf/0/mark')) return ask(to, how); \
                 await new Promise(goes => window.fails = goes); return new Response('no', {status: 500}); })(window.fetch); null",
        )
        .await;
        let (act, heard) = TO_THE_REST;
        tell_the_list_first(&server, &mut page, act, heard).await;
        page.read("window.row = document.querySelector('#rest #row-0'); window.kept = window.row.querySelector('#kept-0'); null")
            .await;
        page.press(&format!("#rest #row-0 {does}")).await;
        page.press("#heading").await;
        tell_the_page(&mut page).await;
        page.until("document.querySelectorAll('#row-0').length == 1")
            .await;
        page.read("window.fails?.()").await;
        page.settles(&format!(
            "document.querySelectorAll('#shelf li').length == 640 && !document.querySelector('[aria-busy]') \
             && (row => row == window.row && row.contains(window.kept) && {has_done})(document.querySelector('#row-0'))"
        ))
        .await;
        page.close().await;
    }
}

/// The server has another title for the row by then, which the page is to have once it is shown again.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_kept_in_a_row_that_the_list_hears_of_first_is_the_servers_after_going_back() {
    let (server, mut page) = all_before_the_last().await;
    server.app.act("title 0");
    page.until(&format!(
        "document.querySelector('#all').dataset.version == 40 && {IDLE}"
    ))
    .await;
    page.read("window.row = document.querySelector('#row-0'); null")
        .await;
    let (act, heard) = TO_THE_REST;
    tell_the_list_first(&server, &mut page, act, heard).await;
    tell_the_page(&mut page).await;
    page.settles(&format!(
        "document.querySelectorAll('#shelf li').length == 640 && {IDLE} && document.querySelector('#rest #row-0') == window.row \
         && document.querySelector('#title-0').value == ''"
    ))
    .await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.go(-1).await;
    page.until(&format!(
        "document.querySelectorAll('#shelf li').length == 640 && {IDLE}"
    ))
    .await;
    page.settles("document.querySelector('#title-0').value == 'titled'")
        .await;
    page.close().await;
}

/// The list of the page before has the same elements, and is not to have what the row becomes after that.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_piece_that_the_page_has_now_is_in_the_list_of_the_page_before() {
    let (server, mut page) = at("/plain").await;
    server.app.act("lone");
    page.read("document.body.visit('/shelf?is_live=true')")
        .await;
    page.until(&format!("{} && {IDLE}", has("600"))).await;
    page.press("#row-41 .alone").await;
    page.settles(&format!(
        "!!document.querySelector('#row-41.open') && {} && {IDLE}",
        has("600")
    ))
    .await;
    fill(&mut page, 40).await;
    let heard = "!document.querySelector('#rest #row-40')";
    tell_the_list_first(&server, &mut page, "drop 3", heard).await;
    tell_the_page(&mut page).await;
    page.settles(&format!("{} && {IDLE} && {}", has("599"), is_as_filled(40)))
        .await;
    page.press("#row-40 .alone").await;
    page.settles(&format!(
        "!!document.querySelector('#row-40.open') && {} && {IDLE}",
        has("599")
    ))
    .await;
    server.app.act("hold");
    server.app.hold();
    page.go(-2).await;
    page.settles(&format!(
        "{} && !!document.querySelector('#rest > #row-40') && !document.querySelector('.open')",
        has("600")
    ))
    .await;
    server.app.answer();
    page.settles(&format!(
        "{} && {IDLE} && !document.querySelector('.open')",
        has("599")
    ))
    .await;
    page.close().await;
}

/// The server knows nothing of what a script put there, and that its answer does not have it says nothing.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_somebody_writes_in_something_kept_stays_there() {
    let (server, mut page) = all_of("/shelf?is_live=true").await;
    down_to(&mut page, 300).await;
    page.read(
        "document.querySelector('#said-300').outerHTML = '<div id=\"sheet-300\"><input id=\"in-300\"></div>'; \
         window.field = document.querySelector('#in-300'); window.field.focus()",
    )
    .await;
    server.app.act("mark 301");
    page.until(&format!("!!document.querySelector('#row-301 b') && {IDLE}"))
        .await;
    page.settles(
        "document.activeElement == window.field && document.querySelector('#kept-300').contains(window.field)",
    )
    .await;
    page.close().await;
}

/// The field that somebody wrote in is on the page again, and they are no longer in it.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn the_focus_is_not_taken_back_to_a_page_that_was_left() {
    let (server, mut page) = at("/plain").await;
    page.read("document.body.visit('/shelf')").await;
    page.until(&format!("{} && {IDLE}", has("600"))).await;
    fill(&mut page, 300).await;
    page.go(-1).await;
    page.until(&shows("Plain", "/plain")).await;
    server.app.act("mark 45");
    page.go(1).await;
    page.until(&format!(
        "!!document.querySelector('#row-45 b') && {} && {IDLE}",
        has("600")
    ))
    .await;
    page.settles("document.activeElement == document.body")
        .await;
    page.close().await;
}

/// What is kept in it is the server's as the page is put there again, not that of the page as it was stored.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_left_a_stored_page_has_nothing_kept_from_that() {
    let (server, mut page) = all_of("/shelf").await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    for n in 0..40 {
        server.app.act(&format!("front {n}"));
    }
    server.app.act("hold");
    server.app.hold();
    page.go(-1).await;
    page.until("!!document.querySelector('#kept-0')").await;
    page.read("document.querySelector('#kept-0').className = 'stored'")
        .await;
    server.app.answer();
    page.until(&format!(
        "document.querySelectorAll('#shelf li').length == 640 && {IDLE} && !!document.querySelector('#rest #kept-0')"
    ))
    .await;
    page.settles("document.querySelector('#rest #kept-0').className == ''")
        .await;
    page.close().await;
}

/// Writes in what is kept in a piece, for which the server then has something else, and goes back to the page.
async fn titled(while_open: bool) {
    let (server, mut page) = all_of("/shelf?is_live=true").await;
    down_to(&mut page, 300).await;
    page.write("#title-300", "mine").await;
    if while_open {
        server.app.act("title 300");
        page.until("document.querySelector('#all').dataset.version == 1")
            .await;
        page.settles(&format!(
            "{IDLE} && document.querySelector('#title-300').value == 'mine'"
        ))
        .await;
    }
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    if !while_open {
        server.app.act("title 300");
    }
    page.go(-1).await;
    page.until(&format!("{} && {IDLE}", has("600"))).await;
    page.settles("document.querySelector('#title-300').value == 'titled'")
        .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_kept_in_a_piece_is_the_servers_after_going_back() {
    titled(false).await;
}

/// It is not compared while the page is open, and the piece is not sent again for what it says.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_kept_in_a_piece_that_was_sent_before_is_the_servers_after_going_back() {
    titled(true).await;
}

/// The page is still the stored one as the visit back is given up for what the action leads to.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_kept_in_a_piece_is_the_servers_after_an_action_on_the_way_back() {
    let (server, mut page) = all_of("/shelf").await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    server.app.act("title 300");
    server.app.act("hold");
    server.app.hold();
    page.go(-1).await;
    page.until("!!document.querySelector('#title-300') && document.body.ariaBusy == 'true'")
        .await;
    page.press("#here button").await;
    page.until("!!document.querySelector('#here[aria-busy]') || document.body.moves > 0")
        .await;
    server.app.answer();
    page.until(&format!(
        "{} && {IDLE} && !!document.querySelector('#row-300 b')",
        has("600")
    ))
    .await;
    page.settles("document.querySelector('#title-300').value == 'titled'")
        .await;
    page.close().await;
}

/// A piece that is kept is not brought up to date, so what is in it is not taken out for something newer.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_kept_in_a_piece_that_is_kept_is_there_after_going_back() {
    let (server, mut page) = at("/plain").await;
    server.app.act("keep");
    page.read("document.body.visit('/shelf')").await;
    page.until(&format!("{} && {IDLE}", has("600"))).await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    server.app.act("title 300");
    page.go(-1).await;
    page.until(&format!(
        "{} && {IDLE} && document.querySelector('#all').dataset.version == 1",
        has("600")
    ))
    .await;
    page.settles("!!document.querySelector('#title-300')").await;
    page.close().await;
}

/// The page's own answer takes the row out of the rest, which has it as it was left by the time that comes.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_kept_in_a_row_that_left_the_rest_is_the_servers_after_going_back() {
    let (server, mut page) = all_of("/shelf").await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    for n in 0..61 {
        server.app.act(&format!("drop {n}"));
    }
    server.app.act("title 100");
    server.app.act("hold");
    server.app.hold();
    page.go(-1).await;
    page.until("!!document.querySelector('#rest #title-100')")
        .await;
    server.app.answer();
    page.until(&format!(
        "{} && {IDLE} && !!document.querySelector('#shelf > ul #row-100')",
        has("539")
    ))
    .await;
    page.settles("document.querySelector('#title-100').value == 'titled'")
        .await;
    page.close().await;
}

/// Somebody may write in it before the server has said what is new.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_typed_in_a_piece_after_going_back_stays_in_what_is_kept() {
    let (server, mut page) = all_of("/shelf?is_live=true").await;
    down_to(&mut page, 300).await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    server.app.act("title 300");
    server.app.act("hold");
    server.app.hold();
    page.go(-1).await;
    page.until("!!document.querySelector('#title-300')").await;
    page.write("#title-300", "mine").await;
    page.read("document.activeElement.blur()").await;
    server.app.answer();
    page.until("document.querySelector('#all').dataset.version == 1")
        .await;
    page.settles(&format!(
        "{} && {IDLE} && document.querySelector('#title-300').value == 'mine'",
        has("600")
    ))
    .await;
    page.close().await;
}
