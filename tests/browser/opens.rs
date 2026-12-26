//! Rows that open in place, in a list whose rest comes by itself.

use serde_json::json;

use crate::rest::{COUNTS, TOP, all_of, down_to, has};
use crate::{IDLE, at, shows};

/// The rows that are open.
const OPEN: &str = "[...document.querySelectorAll('li.open')].map(li => +li.id.slice(4)).join()";

/// How many pieces came with each answer since this was last read.
const CAME: &str = "window.came.splice(0).join()";

/// What is seen: the open rows that are in the window, what is under the header, how long the page is, and how many rows
/// there are, with those that have only their place yet.
const SEEN: &str = "[...document.querySelectorAll('li.open')].filter(li => (at => at.bottom > 80 && at.top < innerHeight)(li.getBoundingClientRect())) \
     .map(li => li.id).join()";
const LONG: &str = "document.documentElement.scrollHeight + ' ' + \
     (document.querySelectorAll('#shelf li').length + 20 * document.querySelectorAll('#rest > ul:empty').length)";

fn seen() -> String {
    format!("({SEEN} + ' | ' + {TOP} + ' | ' + {LONG})")
}

/// Notes what is seen in each frame at an address, once it is drawn.
fn watches() -> String {
    format!(
        "window.saw = {{}}; const drawn = new MessageChannel(); \
         drawn.port1.onmessage = ({{data: at}}) => {{ if (at == location.search) (window.saw[at] ??= []).push({}); }}; \
         const look = () => {{ drawn.port2.postMessage(location.search); requestAnimationFrame(look); }}; look()",
        seen()
    )
}

/// What was seen there, each thing once.
fn saw(search: &str) -> String {
    format!("[...new Set(window.saw['{search}'])]")
}

/// That there are all of the rows, with these open and nothing on its way.
fn has_open(rows: &str) -> String {
    format!("{} && {OPEN} == '{rows}' && {IDLE}", has("600"))
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_opens_leaves_the_list_where_it_is() {
    let (server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    page.read(COUNTS).await;
    page.press("#row-404 [type=checkbox]").await;
    page.read("window.were = [...document.querySelectorAll('#rest > ul')]")
        .await;
    page.read(&watches()).await;
    let loads = server.app.loads();
    page.press("#row-402 .alone").await;
    page.settles(&format!(
        "location.search == '?open=402' && {}",
        has_open("402")
    ))
    .await;
    assert_eq!(page.read(CAME).await, json!("1"), "the piece it is in");
    let of = "the page for each of the two requests, and the rest of it";
    assert_eq!(server.app.loads(), loads + 3, "{of}");
    // It is fifteen rem longer once it is open.
    let saw = page.read(&saw("?open=402")).await;
    let saw = saw.as_array().unwrap();
    // The page may be drawn before what came beside it is there.
    let steps = [
        json!(" | row-400 at 103 | 48176 600"),
        json!("row-402 | row-400 at 103 | 48416 600"),
    ];
    assert!(
        !saw.is_empty() && steps.ends_with(saw),
        "no more and no less in any frame: {saw:?}"
    );
    let same = "document.querySelector('#row-404 [type=checkbox]').checked && [...document.querySelectorAll('#rest > ul')] \
                .every((ul, nth) => ul == window.were[nth])";
    assert_eq!(page.read(same).await, json!(true));
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn going_back_over_rows_has_those_that_were_open() {
    let (server, mut page) = all_of("/shelf").await;
    let mut entries = Vec::new();
    let steps = [(400, "", "402"), (500, "402", "503"), (300, "503", "301")];
    for (to, was, row) in steps {
        down_to(&mut page, to).await;
        entries.push((was, page.read(&seen()).await));
        page.press(&format!("#row-{row} .alone")).await;
        page.settles(&has_open(row)).await;
    }
    entries.push(("301", page.read(&seen()).await));
    page.read(&watches()).await;
    server.app.act("hold");
    let there = [(-1, 2), (-1, 1), (-1, 0), (1, 1), (1, 2), (1, 3), (-3, 0)];
    for (by, nth) in there {
        let (row, was) = &entries[nth];
        let search = if row.is_empty() {
            String::new()
        } else {
            format!("?open={row}")
        };
        server.app.hold();
        let loads = server.app.loads();
        page.read("window.saw = {}").await;
        page.go(by).await;
        page.until(&format!("window.saw['{search}']?.length > 15"))
            .await;
        let seen = page.read(&saw(&search)).await;
        assert_eq!(seen, json!([was]), "{by} to {row}, before the answer");
        server.app.answer();
        page.settles(&has_open(row)).await;
        let seen = page.read(&saw(&search)).await;
        assert_eq!(seen, json!([was]), "{by} to {row}, and after it");
        assert_eq!(server.app.loads(), loads + 1, "the page alone");
    }
    page.close().await;
}

/// The list is left for another page with each of them held.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn going_back_from_elsewhere_has_the_rows_that_were_open() {
    let (server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    for row in ["402", "403"] {
        page.press(&format!("#row-{row} .alone")).await;
        page.settles(&has_open(row)).await;
    }
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    let loads = server.app.loads();
    for (nth, rows) in ["403", "402", ""].into_iter().enumerate() {
        page.go(-1).await;
        page.settles(&has_open(rows)).await;
        assert_eq!(server.app.loads(), loads + 1 + u32::try_from(nth).unwrap());
    }
    page.close().await;
}

/// The list of the page before has the same element, and knows no less of it.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_piece_that_was_patched_on_the_next_page_is_asked_for_on_the_one_before() {
    let (server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    page.read(COUNTS).await;
    page.press("#row-402 .alone").await;
    page.settles(&has_open("402")).await;
    page.read(CAME).await;
    page.read(
        "document.dispatchEvent(new CustomEvent('datastar-fetch', {detail: {type: 'datastar-patch-elements', \
         el: document.querySelector('#light'), argsRaw: {elements: '<li id=\"row-300\">other</li>'}}}))",
    )
    .await;
    page.until("document.querySelector('#row-300').textContent == 'other'")
        .await;
    page.go(-1).await;
    page.settles(&format!(
        "{} && document.querySelector('#row-300').textContent.startsWith('row 300')",
        has_open("")
    ))
    .await;
    assert_eq!(page.read(CAME).await, json!("1"));
    // What changes on the server meanwhile is seen on either.
    server.app.act("mark 200");
    page.go(1).await;
    let marked = "!!document.querySelector('#row-200 b')";
    page.settles(&format!("{} && {marked}", has_open("402")))
        .await;
    page.go(-1).await;
    page.settles(&format!("{} && {marked}", has_open(""))).await;
    page.close().await;
}

/// The rest waits, so what was pressed says that it was, and pressing it again starts nothing anew.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_press_is_marked_until_the_row_is_open() {
    for what in ["alone", "too"] {
        let (server, mut page) = at("/shelf?is_held=true").await;
        server.app.answer();
        page.until(&has_open("")).await;
        down_to(&mut page, 400).await;
        server.app.hold();
        page.read("window.fields = document.querySelector('#opens')")
            .await;
        let loads = server.app.loads();
        for _ in 0..3 {
            page.press(&format!("#row-402 .{what}")).await;
            page.settles(&format!(
                "location.search.endsWith('open=402') && !document.body.ariaBusy && !window.fields.ariaBusy \
                 && document.querySelector('#row-402 .{what}').ariaBusy == 'true' && {OPEN} == ''"
            ))
            .await;
            assert_eq!(server.app.loads(), loads + 3, "{what}");
        }
        // Another is another visit.
        page.press(&format!("#row-404 .{what}")).await;
        page.settles(&format!(
            "document.querySelector('#row-404 .{what}').ariaBusy == 'true' && !document.querySelector('#row-402 [aria-busy]')"
        ))
        .await;
        server.app.answer();
        let both = if what == "too" { "402,404" } else { "404" };
        page.settles(&has_open(both)).await;
        // It was left before it had come, and the one before that was not.
        page.go(-1).await;
        page.settles(&has_open("402")).await;
        let loads = server.app.loads();
        page.go(-1).await;
        page.settles(&has_open("")).await;
        assert_eq!(server.app.loads(), loads + 1, "{what}");
        page.close().await;
    }
}

/// The page shows it, as far as it has come. The link is kept, so nothing else takes the mark off.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_press_for_another_list_is_not_marked_until_all_of_that_is_there() {
    let (server, mut page) = at("/shelf?is_held=true").await;
    server.app.answer();
    page.until(&has_open("")).await;
    server.app.hold();
    page.press("#fives").await;
    page.settles(&format!(
        "{} && document.querySelector('#all').ariaBusy == 'true' && !document.querySelector('#fives').ariaBusy",
        has("40")
    ))
    .await;
    let loads = server.app.loads();
    page.press("#fives").await;
    page.settles("!document.body.ariaBusy").await;
    assert_eq!(server.app.loads(), loads, "it is on its way already");
    server.app.answer();
    page.settles(&format!("{} && {IDLE}", has("195"))).await;
    page.close().await;
}

/// The page is left before the row has opened, and is kept as it is then. It is not in the rest.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_mark_is_not_there_after_going_back() {
    let (server, mut page) = all_of("/shelf").await;
    server.app.act("hold");
    server.app.hold();
    page.press("#row-5 .too").await;
    page.until("document.querySelector('#row-5 .too').ariaBusy == 'true'")
        .await;
    page.press("#to-third").await;
    page.until(&shows("Third", "/third")).await;
    page.go(-1).await;
    page.settles(&format!(
        "location.pathname == '/shelf' && {} && document.body.ariaBusy == 'true' && !document.querySelector('body [aria-busy]')",
        has("600")
    ))
    .await;
    server.app.answer();
    page.settles(&has_open("")).await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_cannot_open_leaves_the_others() {
    let (server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    let top = page.read(TOP).await;
    server.app.act("break");
    page.press("#row-402 .alone").await;
    let failed = "document.querySelector('#all').hasAttribute('data-failed') && !document.querySelector('[aria-busy]')";
    page.settles(&format!(
        "{failed} && {} && {OPEN} == '' && {TOP} == {top}",
        has("600")
    ))
    .await;
    // It is asked for again by the same press.
    server.app.act("mend");
    page.press("#row-402 .alone").await;
    page.settles(&has_open("402")).await;
    page.close().await;
}

/// It is there for as long as the link says that it is the same list.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn another_list_has_nothing_of_the_one_before() {
    for named in [true, false] {
        let (server, mut page) = at("/plain").await;
        if !named {
            server.app.act("unnamed");
        }
        page.read("document.body.visit('/shelf')").await;
        page.until(&format!("{} && {IDLE}", has("600"))).await;
        down_to(&mut page, 400).await;
        server.app.act("break");
        page.press("#fours").await;
        page.settles(&format!(
            "document.querySelector('#all').hasAttribute('data-failed') && {} \
             && [...document.querySelectorAll('#shelf li')].every(li => li.id.includes('4'))",
            has("40")
        ))
        .await;
        page.go(-1).await;
        page.settles(&format!(
            "{} && {TOP}?.startsWith('row-400 ')",
            has_open("")
        ))
        .await;
        page.close().await;
    }
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_search_that_is_typed_leaves_the_rows_for_the_way_back() {
    let (server, mut page) = all_of("/shelf").await;
    page.read("document.querySelector('#row-402').scrollIntoView({block: 'center'})")
        .await;
    page.press("#row-402 .alone").await;
    page.settles(&has_open("402")).await;
    page.write("#find input", "row 59").await;
    page.settles(&format!(
        "location.search == '?q=row+59' && {} && {IDLE}",
        has("11")
    ))
    .await;
    let loads = server.app.loads();
    page.go(-1).await;
    page.settles(&has_open("")).await;
    assert_eq!(server.app.loads(), loads + 1);
    page.close().await;
}

/// The place is noted with the page, and not only as somebody scrolls.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_opened_is_where_it_was_once_the_page_is_loaded_again() {
    let (_server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    let top = page.read(TOP).await;
    page.press("#row-402 .alone").await;
    page.settles(&has_open("402")).await;
    page.ask("Page.reload", json!({})).await;
    page.settles(&format!("{} && {TOP} == {top}", has_open("402")))
        .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_with_all_of_a_list_has_a_row_opened_as_well() {
    let (_server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    page.press("#all-open").await;
    page.settles(&format!(
        "!document.querySelector('#all') && {}",
        has_open("300")
    ))
    .await;
    page.read("document.querySelector('#row-402').scrollIntoView({block: 'center'})")
        .await;
    page.press("#row-402 .alone").await;
    page.settles(&format!(
        "!!document.querySelector('#all') && {}",
        has_open("402")
    ))
    .await;
    page.close().await;
}

/// A button far from its form adds a row to those that are open, and a link in the row takes it away.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_form_can_stay() {
    let (server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    page.read(COUNTS).await;
    let top = page.read(TOP).await;
    let steps = [
        ("#row-402 .too", "?open=402", "402"),
        ("#row-403 .too", "?open=402&open=403", "402,403"),
        ("#row-402 .close", "?open=403", "403"),
    ];
    for (press, search, rows) in steps {
        page.press(press).await;
        page.settles(&format!(
            "location.search == '{search}' && {} && {TOP} == {top}",
            has_open(rows)
        ))
        .await;
        assert_eq!(page.read(CAME).await, json!("1"), "{press}");
    }
    let loads = server.app.loads();
    for (nth, rows) in ["402,403", "402", ""].into_iter().enumerate() {
        page.go(-1).await;
        page.settles(&format!("{} && {TOP} == {top}", has_open(rows)))
            .await;
        assert_eq!(server.app.loads(), loads + 1 + u32::try_from(nth).unwrap());
    }
    // One in an element that says so is a search like any other.
    page.read("document.querySelector('#within input').value = 'row 59'; document.querySelector('#within').requestSubmit()")
        .await;
    page.settles(&format!("scrollY == 0 && {} && {IDLE}", has("11")))
        .await;
    page.close().await;
}

/// It is `type="button"` for the browser to put it in the page sooner, and a submit for as long as a press takes.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_button_that_says_so_sends_its_form_however_it_is_pressed() {
    let (_server, mut page) = all_of("/shelf").await;
    page.read(
        "window.sent = []; addEventListener('submit', ({submitter: by}) => \
         window.sent.push([by.type, by.value, by.localName].join(' ')), true)",
    )
    .await;
    down_to(&mut page, 400).await;
    let mut open = Vec::new();
    for (row, how) in [("402", "mouse"), ("403", "enter"), ("404", "space")] {
        let button = format!("#row-{row} .too");
        if how == "mouse" {
            page.press(&format!("{button} i")).await;
        } else {
            page.read(&format!("document.querySelector('{button}').focus()"))
                .await;
            if how == "enter" {
                page.enter().await;
            } else {
                page.space().await;
            }
        }
        open.push(row);
        page.settles(&format!(
            "{} && document.querySelector('{button}').type == 'button'",
            has_open(&open.join(","))
        ))
        .await;
    }
    let sent = json!([
        "submit 402 button",
        "submit 403 button",
        "submit 404 button"
    ]);
    assert_eq!(page.read("window.sent").await, sent);
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_button_sends_nothing_that_it_should_not() {
    let (server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    let loads = server.app.loads();
    let not = [
        "(_, one) => one.removeAttribute('data-press')",
        "(_, one) => one.disabled = true",
        "(to, one) => to.addEventListener('click', event => event.preventDefault())",
    ];
    for (nth, how) in not.into_iter().enumerate() {
        let button = format!("#row-{} .too", 402 + nth);
        page.read(&format!(
            "(one => ({how})(one.firstElementChild, one))(document.querySelector('{button}'))"
        ))
        .await;
        page.press(&format!("{button} i")).await;
        page.settles(&format!(
            "location.search == '' && {} && document.querySelector('{button}').type == 'button'",
            has_open("")
        ))
        .await;
    }
    assert_eq!(server.app.loads(), loads);
    // One that keeps the press to itself is sent all the same, as a submit is.
    page.read(
        "document.querySelector('#row-405 .too').addEventListener('click', event => event.stopImmediatePropagation())",
    )
    .await;
    page.press("#row-405 .too").await;
    page.settles(&has_open("405")).await;
    page.close().await;
}

/// The page is noted for going back while the button is still a submit.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_button_that_was_pressed_is_one_again_after_going_back() {
    let (server, mut page) = all_of("/shelf").await;
    page.press("#row-5 .too").await;
    page.settles(&has_open("5")).await;
    server.app.act("hold");
    page.go(-1).await;
    page.until(&format!(
        "location.search == '' && {OPEN} == '' && document.body.ariaBusy == 'true'"
    ))
    .await;
    assert_eq!(
        page.read("document.querySelector('#row-5 .too').type")
            .await,
        json!("button"),
        "before the answer"
    );
    server.app.answer();
    page.settles(&has_open("")).await;
    page.close().await;
}

/// It has the place of an ordinary one by the time that the press is over.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_button_that_is_drawn_again_as_it_is_pressed_is_what_was_drawn() {
    let (server, mut page) = all_of("/shelf").await;
    server.app.act("hold");
    page.read(
        "window.one = document.querySelector('#row-5 .too'); addEventListener('submit', () => \
         document.body.put('<li id=\"row-5\"><button class=\"too\" form=\"opens\" name=\"open\" value=\"5\">Open</button></li>'))",
    )
    .await;
    page.press("#row-5 .too").await;
    page.settles(
        "window.one.isConnected && window.one.textContent == 'Open' && window.one.type == 'submit'",
    )
    .await;
    server.app.answer();
    page.settles(&has_open("5")).await;
    page.close().await;
}

/// Each piece of it is another once something comes before all of them.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_held_has_a_limit() {
    let (server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    page.read(
        "window.most = 0; const count = () => { const pieces = [...document.body.rest.held.values()].flatMap(list => list.pieces); \
         window.most = Math.max(window.most, new Set(pieces.map(piece => piece.it)).size); requestAnimationFrame(count); }; count()",
    )
    .await;
    for nth in 0..10 {
        if nth % 3 == 2 {
            server.app.act(&format!("front {nth}"));
        }
        let row = 401 + nth;
        page.press(&format!("#row-{row} .alone")).await;
        page.settles(&format!("{OPEN} == '{row}' && {IDLE}")).await;
    }
    let most = page.read("window.most").await.as_u64().unwrap();
    assert!((40..=81).contains(&most), "{most} pieces");
    page.go(-1).await;
    page.settles(&format!("{OPEN} == '409' && {IDLE}")).await;
    page.go(-8).await;
    page.settles(&format!(
        "{OPEN} == '401' && {IDLE} && document.querySelectorAll('#shelf li').length == 603"
    ))
    .await;
    page.close().await;
}

/// Its mark is on the form, which is kept, whichever of its buttons was pressed.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn another_search_of_a_form_is_another_visit() {
    let (server, mut page) = at("/shelf?is_held=true").await;
    server.app.answer();
    page.until(&has_open("")).await;
    server.app.hold();
    page.press("#jump [value='402']").await;
    page.settles("location.search.endsWith('open=402') && !document.body.ariaBusy && document.querySelector('#jump').ariaBusy == 'true'")
        .await;
    page.press("#jump [value='404']").await;
    page.settles("location.search.endsWith('open=404') && !document.body.ariaBusy")
        .await;
    server.app.answer();
    page.settles(&has_open("404")).await;
    page.close().await;
}

/// The row that it is in is copied for the page before, and what is kept in that is as the server drew it.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_a_script_put_in_a_row_is_not_in_a_copy_of_it() {
    let (_server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    let said = "document.querySelector('#said-400').textContent";
    page.read(&format!("{said} = 'by a script'")).await;
    page.press("#row-402 .alone").await;
    page.settles(&format!("{} && {said} == 'by a script'", has_open("402")))
        .await;
    page.go(-1).await;
    page.settles(&format!("{} && {said} == ''", has_open("")))
        .await;
    page.go(1).await;
    page.settles(&format!("{} && {said} == 'by a script'", has_open("402")))
        .await;
    page.close().await;
}

/// None of these addresses changes anything in the list, so all have the same pieces.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn the_lists_of_the_same_pieces_have_a_limit() {
    let (_server, mut page) = all_of("/shelf").await;
    for nth in 0..12 {
        page.read(&format!(
            "document.body.visit('/shelf?open=90{nth}', 'stay')"
        ))
        .await;
        page.settles(&format!(
            "location.search == '?open=90{nth}' && {}",
            has_open("")
        ))
        .await;
    }
    assert_eq!(page.read("document.body.rest.held.size").await, json!(9));
    page.close().await;
}

/// It is the same list as long as that is what both say.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_can_be_told_by_nothing() {
    let (server, mut page) = at("/plain").await;
    server.app.act("blank");
    page.read("document.body.visit('/shelf')").await;
    page.until(&has_open("")).await;
    down_to(&mut page, 400).await;
    let top = page.read(TOP).await;
    page.read("window.other = document.querySelector('#row-301')")
        .await;
    page.press("#row-402 .alone").await;
    page.settles(&format!(
        "{} && {TOP} == {top} && window.other.isConnected",
        has_open("402")
    ))
    .await;
    page.close().await;
}

/// The page that comes has it with the same `id`, so it is moved there from the list that is still on the page.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_is_moved_out_of_the_list_is_in_it_after_going_back() {
    let (server, mut page) = at("/plain").await;
    server.app.act("lift");
    page.read("document.body.visit('/shelf')").await;
    page.until(&has_open("")).await;
    down_to(&mut page, 400).await;
    page.press("#row-402 .alone").await;
    page.settles(&format!(
        "document.querySelector('#lifted #row-402.open') && document.querySelectorAll('#shelf li').length == 599 && {IDLE}"
    ))
    .await;
    page.go(-1).await;
    page.settles(&has_open("")).await;
    page.close().await;
}

/// What has been asked for of the shelf since what the browser timed was cleared.
const ASKED: &str = "performance.getEntriesByType('resource').map(({name}) => name).filter(name => name.includes('/shelf'))\
     .map(name => name.slice(location.origin.length)).join(' ')";

/// The page and the rest of the list are both asked for as it is pressed.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_row_that_opens_takes_no_second_answer() {
    let (_server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    page.read(COUNTS).await;
    page.read("performance.clearResourceTimings()").await;
    page.press("#row-402 .alone").await;
    page.settles(&format!(
        "document.querySelector('#row-402.open') && {} && {IDLE}",
        has("600")
    ))
    .await;
    assert_eq!(
        page.read(ASKED).await,
        json!("/shelf?open=402 /shelf?open=402")
    );
    assert_eq!(page.read("window.came.join()").await, json!("1"));
    page.close().await;
}

/// What came beside the page may be older than that, which its version says.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_list_that_changes_between_the_two_is_asked_for_again() {
    let (server, mut page) = all_of("/shelf").await;
    down_to(&mut page, 400).await;
    page.read("performance.clearResourceTimings()").await;
    page.read(
        "const ask = fetch; window.fetch = async (to, how) => { const is_rest = how?.headers?.['askamastar-rest']; \
         if (!is_rest) await new Promise(goes => window.goes = goes); const answer = await ask(to, how); \
         if (is_rest) window.is_there = true; return answer; }; null",
    )
    .await;
    page.press("#row-402 .alone").await;
    page.until("window.is_there").await;
    server.app.act("mark 300");
    page.read("window.goes()").await;
    page.settles(&format!(
        "document.querySelector('#row-402.open') && document.querySelector('#row-300 b') && {} && {IDLE}",
        has("600")
    ))
    .await;
    let asked = page.read(ASKED).await;
    assert_eq!(asked.as_str().unwrap().matches("whole=true").count(), 1);
    page.close().await;
}

/// An action that is sent gives a visit up as well, and what that asked for is of no more use then.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_visit_that_is_given_up_does_not_hold_up_the_list() {
    let (server, mut page) = all_of("/shelf?is_live=true").await;
    down_to(&mut page, 400).await;
    page.read(
        "const ask = fetch; window.fetch = (to, how) => String(to).includes('open=402') \
         ? new Promise((_, fails) => how.signal.addEventListener('abort', () => fails(how.signal.reason))) \
         : ask(to, how); null",
    )
    .await;
    page.press("#row-402 .alone").await;
    page.until("document.body.ariaBusy == 'true'").await;
    page.read("document.body.visiting.abort()").await;
    page.until("!document.body.ariaBusy").await;
    server.app.act("mark 300");
    page.settles(&format!(
        "!!document.querySelector('#row-300 b') && location.search == '?is_live=true' && {}",
        has("600")
    ))
    .await;
    page.close().await;
}

/// A server with one thread, or a browser with one connection to spare, has the page first.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn the_page_is_asked_for_first_and_does_not_wait_for_the_rest() {
    let (server, mut page) = at("/shelf?is_held=true").await;
    server.app.answer();
    page.until(&has_open("")).await;
    down_to(&mut page, 400).await;
    server.app.hold();
    page.read(
        "window.asked = []; const ask = fetch; window.fetch = (to, how) => \
         { window.asked.push(how?.headers?.['askamastar-rest'] ? 'rest' : 'page'); return ask(to, how); }; null",
    )
    .await;
    page.press("#row-402 .alone").await;
    page.settles(&format!(
        "location.search.endsWith('open=402') && !document.body.ariaBusy && {OPEN} == ''"
    ))
    .await;
    assert_eq!(page.read("window.asked.join()").await, json!("page,rest"));
    server.app.answer();
    page.settles(&has_open("402")).await;
    assert_eq!(page.read("window.asked.join()").await, json!("page,rest"));
    page.close().await;
}

/// The browser cannot know that the list is another one there, so the server says that it has nothing of this one.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_link_that_changes_the_list_has_the_rest_of_the_new_one() {
    let (_server, mut page) = all_of("/shelf").await;
    page.read("performance.clearResourceTimings()").await;
    page.press("#fours").await;
    page.settles(&format!(
        "location.search == '?q=4' && {} && {IDLE} \
         && [...document.querySelectorAll('#shelf li')].every(li => li.id.includes('4'))",
        has("195")
    ))
    .await;
    assert_eq!(
        page.read(ASKED).await,
        json!("/shelf?q=4 /shelf?q=4 /shelf?whole=true&q=4")
    );
    page.close().await;
}

/// What comes beside the page is of the version before that, and so is what the page's link said as it was asked for.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_change_between_the_two_answers_is_there_in_the_end() {
    let (server, mut page) = at("/shelf?is_held=true&is_live=true").await;
    server.app.answer();
    page.until(&has_open("")).await;
    down_to(&mut page, 400).await;
    server.app.hold();
    page.press("#row-402 .alone").await;
    page.settles(&format!(
        "location.search.endsWith('open=402') && !document.body.ariaBusy && {OPEN} == ''"
    ))
    .await;
    server.app.act("mark 300");
    page.until("document.querySelector('#all').dataset.version == 1")
        .await;
    server.app.answer();
    page.settles(&format!(
        "!!document.querySelector('#row-300 b') && {}",
        has_open("402")
    ))
    .await;
    page.close().await;
}
