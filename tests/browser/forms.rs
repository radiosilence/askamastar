//! What was typed in a form and what it was sent for, as the page around it changes.

use serde_json::json;

use crate::chrome::Chrome;
use crate::{IDLE, at, did};

/// The form that `field` is in, in the page's script.
fn form_of(field: &str) -> String {
    format!("document.querySelector('#{field}').form")
}

fn holds(field: &str, text: &str) -> String {
    format!("document.querySelector('#{field}').value == '{text}'")
}

/// The signal that a field is bound to does.
fn says(text: &str) -> String {
    format!("document.querySelector('#says').textContent == '{text}'")
}

/// Defines a field of the page's own, which has a value and no other word of the form that it is in.
const PICK: &str = "customElements.define('x-pick', class extends HTMLElement {
    static formAssociated = true;
    options = [{}];
    internals = this.attachInternals();
    formResetCallback() { this.value = ''; }
    choose(value) { this.value = value; this.dispatchEvent(new Event('change', {bubbles: true})); }
})";

/// Has one of its options chosen, counted from 0.
fn choose(field: &str, nth: usize) -> String {
    format!(
        "(select => (select.selectedIndex = {nth}, select.dispatchEvent(new Event('change', {{bubbles: true}}))))(document.querySelector('#{field}'))"
    )
}

fn shown(done: usize) -> String {
    format!("document.querySelector('#all > p').textContent == '{done} done'")
}

/// The next form has its element by then.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_form_that_goes_to_another_list_is_still_the_one_that_was_sent() {
    let (server, mut page) = at("/mixed").await;
    let (form, next) = (form_of("note"), "document.querySelector('#waiting form')");
    page.write("#note", "mine").await;
    page.press("#waiting button").await;
    server.app.act("meanwhile");
    page.until(&format!(
        "{form}.closest('#ready') && {form}.ariaBusy == 'true' && {next}.ariaBusy == null && {}",
        holds("note", "mine")
    ))
    .await;
    server.app.answer();
    page.until(&format!(
        "{form}.ariaBusy == null && {form}.dataset.failed?.includes('Two') && !('failed' in {next}.dataset) && {}",
        holds("note", "mine")
    ))
    .await;
    // Another form has the field now, and nothing was typed for that.
    server.app.act("later");
    page.until(&format!(
        "{form}.querySelector('[name=ms]').value == '3' && !('failed' in {form}.dataset) && {}",
        holds("note", "")
    ))
    .await;
    page.close().await;
}

/// The one has the element of the other by then, and an answer comes to each.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn two_forms_that_were_sent_are_each_told_of_their_own() {
    let (server, mut page) = at("/mixed").await;
    let (note, draft) = (form_of("note"), form_of("draft"));
    let texts = format!(
        "{} && {}",
        holds("note", "mine"),
        holds("draft", "mine too")
    );
    page.write("#note", "mine").await;
    page.write("#draft", "mine too").await;
    page.press("#waiting button").await;
    page.press("#later button").await;
    server.app.act("meanwhile");
    page.until(&format!(
        "{note}.closest('#ready') && {draft}.closest('#waiting') && {note}.ariaBusy == 'true' && {draft}.ariaBusy == 'true' && {texts}"
    ))
    .await;
    server.app.answer();
    page.until(&format!(
        "[{note}, {draft}].every(form => form.ariaBusy == null && form.dataset.failed?.includes('Two')) && {texts}"
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_typed_stays_only_in_the_form_it_was_typed_for() {
    let (server, mut page) = at("/mixed").await;
    page.write("#first", "mine").await;
    page.write("#second", "mine too").await;
    server.app.act("meanwhile");
    page.until(&format!(
        "{} != {} && {} && {}",
        form_of("first"),
        form_of("second"),
        holds("first", "mine"),
        holds("second", "")
    ))
    .await;
    page.close().await;
}

/// It is in the element of the form that has gone, or in its own, which has an `id`.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_field_that_joins_another_form_takes_nothing_from_it() {
    for (own, guest) in [("own", "guest"), ("resident", "visitor")] {
        let (server, mut page) = at("/mixed").await;
        let form = form_of(own);
        page.write(&format!("#{own}"), "mine").await;
        page.press(&format!("#{own} + button")).await;
        page.write(&format!("#{guest}"), "theirs").await;
        server.app.act("meanwhile");
        page.until(&format!(
            "{form} == {} && {form}.ariaBusy == 'true' && {} && {}",
            form_of(guest),
            holds(own, "mine"),
            holds(guest, "")
        ))
        .await;
        server.app.answer();
        page.until(&format!(
            "{form}.ariaBusy == null && {form}.dataset.failed?.includes('Two') && {}",
            holds(own, "mine")
        ))
        .await;
        page.close().await;
    }
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_the_server_says_of_a_form_is_not_taken_along() {
    let (server, mut page) = at("/mixed").await;
    page.write("#find", "typed").await;
    server.app.act("meanwhile");
    page.until(&format!(
        "{}.closest('#search-1') && {}.ariaBusy == null && {}",
        form_of("find"),
        form_of("find"),
        holds("find", "typed")
    ))
    .await;
    page.close().await;
}

/// The element that the form of the draft takes is still waiting for the answer to the other.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn somebody_goes_on_typing_where_they_were() {
    let (server, mut page) = at("/mixed").await;
    page.write("#note", "mine").await;
    page.press("#waiting button").await;
    page.read(&choose("choice", 1)).await;
    page.write("#draft", "mine too").await;
    page.read("document.querySelector('#draft').setSelectionRange(4, 4)")
        .await;
    server.app.act("meanwhile");
    page.until(&format!("!!{}.closest('#waiting')", form_of("draft")))
        .await;
    page.ask("Input.insertText", json!({"text": ","})).await;
    page.until(&format!(
        "{} && {}",
        holds("draft", "mine, too"),
        holds("choice", "b")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_field_of_any_kind_joins_another_form_empty() {
    let (server, mut page) = at("/mixed").await;
    page.read(PICK).await;
    page.write("#kept", "mine").await;
    page.write("#number", "1e").await;
    page.until("document.querySelector('#number').validity.badInput")
        .await;
    page.press("#box").await;
    page.read(&choose("select", 1)).await;
    page.read("document.querySelector('#pick').choose('mine')")
        .await;
    server.app.act("meanwhile");
    page.until(&format!(
        "[...document.querySelectorAll('#number, #box, #select, #pick')].every(field => field.closest('form') == {})",
        form_of("kept")
    ))
    .await;
    page.until(&format!(
        "{} && {} && !document.querySelector('#number').validity.badInput && !document.querySelector('#box').checked && {} && {}",
        holds("kept", "mine"),
        holds("number", ""),
        holds("select", "a"),
        holds("pick", "")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_form_that_becomes_another_ones_is_reset() {
    let (server, mut page) = at("/mixed").await;
    page.read(PICK).await;
    page.read("document.querySelector('#other').choose('mine')")
        .await;
    page.read(&format!(
        "{}.addEventListener('reset', () => window.told = true)",
        form_of("beside")
    ))
    .await;
    server.app.act("meanwhile");
    page.until(&format!(
        "{} && {} && !window.told",
        shown(1),
        holds("other", "mine")
    ))
    .await;
    server.app.act("later");
    page.until(&format!(
        "{} && {} && window.told",
        shown(2),
        holds("other", "")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_typed_does_not_wait_outside_a_form() {
    let (server, mut page) = at("/mixed").await;
    page.write("#stray", "mine").await;
    server.app.act("meanwhile");
    page.until(&format!("{} == null", form_of("stray"))).await;
    server.app.act("later");
    page.until(&format!(
        "{}?.querySelector('[name=ms]').value == '15' && {}",
        form_of("stray"),
        holds("stray", "")
    ))
    .await;
    page.close().await;
}

/// The browser takes the choice from what the form had as the other joins it.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_choice_that_joins_a_form_leaves_what_was_chosen_there() {
    let (server, mut page) = at("/mixed").await;
    page.press("#one").await;
    server.app.act("meanwhile");
    page.until(&format!(
        "{} == {} && !document.querySelector('#one').checked && document.querySelector('#two').checked",
        form_of("one"),
        form_of("two")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_failed_is_still_said_where_a_search_took_its_place() {
    let (server, mut page) = at("/mixed").await;
    let form = form_of("late");
    page.write("#late", "mine").await;
    page.press("#lost button").await;
    server.app.answer();
    page.until(&format!("!!{form}.dataset.failed")).await;
    server.app.act("meanwhile");
    page.until(&format!(
        "{form}.closest('#found') && {form}.dataset.failed?.includes('Two') && {}",
        holds("late", "mine")
    ))
    .await;
    page.close().await;
}

/// The one that they become has the element of the one that was typed in, and the other was sent.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn two_forms_that_become_one_are_both_told_of() {
    let (server, mut page) = at("/mixed").await;
    let form = form_of("sent");
    let texts = format!(
        "{form} == {} && {} && {}",
        form_of("typed"),
        holds("sent", "mine"),
        holds("typed", "mine too")
    );
    page.write("#sent", "mine").await;
    page.press("#sent + button").await;
    page.write("#typed", "mine too").await;
    server.app.act("meanwhile");
    page.until(&format!("{form}.ariaBusy == 'true' && {texts}"))
        .await;
    server.app.answer();
    page.until(&format!(
        "{form}.ariaBusy == null && {form}.dataset.failed?.includes('Two') && {texts}"
    ))
    .await;
    page.close().await;
}

/// Another form has its element by the time that the search would be made, and leads to another page.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_search_that_has_gone_is_not_made() {
    let (server, mut page) = at("/mixed").await;
    page.write("#seek", "typed").await;
    server.app.act("meanwhile");
    page.settles(&format!("{} && location.pathname == '/mixed'", shown(1)))
        .await;
    page.close().await;
}

/// Somebody else saves the same thing while it is being typed, with the caret in the middle.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_typed_stays_where_the_server_says_something_else() {
    let (server, mut page) = at("/shared").await;
    page.write("#about", ", mine").await;
    // Which is no number yet.
    page.write("#amount", "-").await;
    page.write("#bound", ", mine").await;
    page.write("#title", ", mine").await;
    page.read("document.querySelector('#title').setSelectionRange(5, 5)")
        .await;
    server.app.act("meanwhile");
    page.until(&format!(
        "{} && document.querySelector('#title').defaultValue == 'title 1'",
        shown(1)
    ))
    .await;
    page.ask("Input.insertText", json!({"text": "!"})).await;
    page.settles(&format!(
        "{} && {} && {} && {} && {} && document.querySelector('#amount').validity.badInput",
        holds("title", "title! 0, mine"),
        holds("about", "about 0, mine"),
        holds("bound", " 0, mine"),
        holds("bound-too", " 0, mine"),
        says(" 0, mine"),
    ))
    .await;
    page.close().await;
}

/// The form is one that was typed in.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_nobody_has_typed_says_what_the_server_does() {
    let (server, mut page) = at("/shared").await;
    page.write("#about", ", mine").await;
    // One that says what it did before.
    page.write("#title", "?").await;
    page.read(
        "(title => (title.value = 'title 0', title.dispatchEvent(new Event('input', {bubbles: true}))))(document.querySelector('#title'))",
    )
    .await;
    page.read(&choose("size", 2)).await;
    page.press("#blue").await;
    server.app.act("meanwhile");
    page.until(&format!(
        "{} && {} && {} && document.querySelector('#green').checked",
        shown(1),
        holds("title", "title 1"),
        holds("size", "medium"),
    ))
    .await;
    page.close().await;
}

/// The one cannot be typed in any more. The other is the page's own element, which knows by itself what it holds.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_can_no_longer_be_typed_says_what_the_server_does() {
    let (server, mut page) = at("/shared").await;
    page.read(PICK).await;
    page.write("#closed", ", mine").await;
    page.read(
        "(pick => (pick.defaultValue = '', pick.value = 'mine', pick.dispatchEvent(new Event('input', {bubbles: true}))))(document.querySelector('#picked'))",
    )
    .await;
    server.app.act("meanwhile");
    page.until(&format!(
        "{} && {} && {}",
        shown(1),
        holds("closed", "title 1"),
        holds("picked", "mine")
    ))
    .await;
    page.close().await;
}

/// It is found by its name, and the server says nothing new of it.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_typed_stays_in_a_form_that_grows() {
    let (server, mut page) = at("/shared").await;
    page.write("[name=note]", ", mine").await;
    server.app.act("meanwhile");
    page.until("!!document.querySelector('[name=more-0]')")
        .await;
    page.settles("document.querySelector('[name=note]').value == 'note, mine'")
        .await;
    page.close().await;
}

/// The other page has the same field in the same place, for something else.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_bound_to_a_field_goes_with_what_was_typed() {
    let (_server, mut page) = at("/shared?q=one").await;
    page.write("#bound", ", mine").await;
    page.until(&says("one 0, mine")).await;
    page.press("#to-two").await;
    page.settles(&format!(
        "location.search == '?q=two' && {IDLE} && {} && {}",
        holds("bound", "two 0"),
        says("two 0")
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_a_press_asks_for_is_put_in_the_field() {
    let (_server, mut page) = at("/shared").await;
    page.write("#title", ", mine").await;
    page.press("#suggest").await;
    page.settles(&holds("title", "suggested")).await;
    page.close().await;
}

/// Whether the page shows it before the action is answered or after, and also where the form is sent as the field is left,
/// or by an attribute of the page's own.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_the_server_took_is_its_to_say() {
    let (_server, mut page) = at("/shared").await;
    let forms = [
        ("taken", "#take button"),
        ("taken-late", "#take-late button"),
        ("saved", "#heading"),
        ("posted", "#own button"),
    ];
    for (done, (field, press)) in (1..).zip(forms) {
        page.write(&format!("#{field}"), ", mine").await;
        page.press(press).await;
        page.settles(&format!(
            "{} && {IDLE} && {}",
            shown(done),
            holds(field, &format!("title {done}"))
        ))
        .await;
    }
    page.close().await;
}

/// Somebody else saves theirs before it does, and once more after.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_failed_is_there_to_be_sent_again() {
    let (server, mut page) = at("/shared").await;
    page.write("#title", ", mine").await;
    page.press("#edit button").await;
    server.app.act("meanwhile");
    page.until(&shown(1)).await;
    server.app.answer();
    page.until("!!document.querySelector('#edit').dataset.failed")
        .await;
    server.app.act("again");
    page.until(&format!(
        "{} && {}",
        shown(2),
        holds("title", "title 0, mine")
    ))
    .await;
    page.close().await;
}

/// Somebody else takes the row away before its answer comes, and the next one has its element by then.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_failed_is_not_given_to_the_row_that_took_its_place() {
    let (server, mut page) = at("/shared").await;
    page.write(".row", "for the first").await;
    page.press(".row + button").await;
    server.app.act("meanwhile");
    page.until("document.querySelector('.row').ariaLabel == 'Row 1'")
        .await;
    server.app.answer();
    page.settles("document.querySelector('.row').value == '' && !document.querySelector('form[data-failed]')")
        .await;
    page.close().await;
}

/// Of the amounts of three things, the second is another thing's as the first goes.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_amount_is_not_given_to_the_next_thing() {
    let (server, mut page) = at("/shared").await;
    page.write("[aria-label='Amount of 1']", "0").await;
    page.write("[aria-label='Amount by place of 1']", "0").await;
    server.app.act("meanwhile");
    page.until(&format!(
        "{} && [...document.querySelectorAll('#amounts input')].map(field => field.value).join() == '1,1,2,2'",
        shown(1)
    ))
    .await;
    page.close().await;
}

/// It is in the same form, and has the place of the one that was typed in. One with an `id` is the same whatever its name.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_field_that_becomes_another_one_is_empty() {
    let (server, mut page) = at("/shared").await;
    page.write("#names [name=a]", "mine").await;
    page.write("#row", ", mine").await;
    server.app.act("meanwhile");
    page.until(&format!(
        "{} && [...document.querySelectorAll('#names input')].map(field => field.name + field.value).join() == 'b,c,b-rowrow 0, mine'",
        shown(1)
    ))
    .await;
    page.close().await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_searched_for_is_the_addresss_to_say() {
    let (_server, mut page) = at("/shared?q=old").await;
    page.write("#q", " and more").await;
    page.press("#to-none").await;
    page.until(&format!(
        "location.search == '' && {IDLE} && {}",
        holds("q", "")
    ))
    .await;
    page.close().await;
}

/// A page that is not live, one that is, and one that is told of what an action did only after its answer.
const AHEAD: [&str; 3] = [
    "/ahead",
    "/ahead?is_live=true",
    "/ahead?is_live=true&ms=300",
];

/// Writes `text` in `field`, sends it with Enter, and has the action wait for its answer.
async fn send(page: &mut Chrome, field: &str, text: &str) {
    page.write(&format!("#{field}"), text).await;
    page.enter().await;
    page.until(&format!("{}.ariaBusy == 'true'", form_of(field)))
        .await;
}

/// Writes `text` where the caret is.
async fn go_on(page: &mut Chrome, text: &str) {
    for letter in text.chars() {
        page.ask("Input.insertText", json!({"text": letter.to_string()}))
            .await;
    }
}

/// The caret is in the middle of it. What was not typed since is as the server wrote it.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_typed_behind_what_was_sent_is_for_the_next() {
    for path in AHEAD {
        let (server, mut page) = at(path).await;
        page.read(&choose("tone", 1)).await;
        page.write("#beside", "gone").await;
        send(&mut page, "line", "one").await;
        go_on(&mut page, "two").await;
        page.read("document.querySelector('#line').setSelectionRange(4, 4)")
            .await;
        server.app.answer();
        page.until(&format!(
            "{IDLE} && {} && {} && {} && {} && {} && {}",
            did("one"),
            holds("line", "two"),
            holds("line-too", "two"),
            says("two"),
            holds("beside", ""),
            holds("tone", "a"),
        ))
        .await;
        go_on(&mut page, "-").await;
        page.settles(&format!("{} && {}", holds("line", "t-wo"), says("t-wo")))
            .await;
        // It is sent as any other.
        page.enter().await;
        page.settles(&format!(
            "{IDLE} && {} && {}",
            did("one,t-wo"),
            holds("line", "")
        ))
        .await;
        page.close().await;
    }
}

/// The one has no caret that a script could ask for. The other is in another element by then, which a live page would
/// have begun anew.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_typed_behind_what_was_sent_is_for_the_next_in_any_field() {
    for (field, first, second, paths) in [
        ("guest", "a@b.c", "x@y.z", &AHEAD[..]),
        ("moved", "one", "two", &AHEAD[..1]),
    ] {
        for path in paths {
            let (server, mut page) = at(path).await;
            send(&mut page, field, first).await;
            go_on(&mut page, second).await;
            server.app.answer();
            page.settles(&format!(
                "{IDLE} && {} && {}",
                did(first),
                holds(field, second)
            ))
            .await;
            page.close().await;
        }
    }
}

/// It begins as what was sent did, and nothing of that is left in it. The other had nothing in it as it was sent.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_typed_in_place_of_what_was_sent_stays() {
    for path in AHEAD {
        let (server, mut page) = at(path).await;
        send(&mut page, "line", "one").await;
        page.read("document.querySelector('#line').select()").await;
        go_on(&mut page, "one more").await;
        page.write("#beside", "new").await;
        server.app.answer();
        page.settles(&format!(
            "{IDLE} && {} && {} && {}",
            did("one"),
            holds("line", "one more"),
            holds("beside", "new")
        ))
        .await;
        page.close().await;
    }
}

/// The field had nothing in it before the first, and the server says what was sent from then on.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_typed_behind_what_was_saved_is_more_of_it() {
    for path in AHEAD {
        let (server, mut page) = at(path).await;
        send(&mut page, "title", "one").await;
        go_on(&mut page, " two").await;
        server.app.answer();
        page.settles(&format!(
            "{IDLE} && {} && {}",
            did("one"),
            holds("title", "one two")
        ))
        .await;
        server.app.hold();
        page.enter().await;
        page.until(&format!("{}.ariaBusy == 'true'", form_of("title")))
            .await;
        go_on(&mut page, "!").await;
        server.app.answer();
        page.settles(&format!(
            "{IDLE} && {} && {}",
            did("one,one two"),
            holds("title", "one two!")
        ))
        .await;
        page.close().await;
    }
}

/// Another form is sent while the page that would say so is on its way, and leads nowhere.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_was_saved_is_not_taken_out_before_the_page_has_said_whether_it_was() {
    for path in ["/ahead?ms=1000", "/ahead?is_live=true&ms=1000"] {
        let (server, mut page) = at(path).await;
        send(&mut page, "title", "one").await;
        go_on(&mut page, " two").await;
        server.app.answer();
        page.until("document.body.ariaBusy == 'true'").await;
        page.press("#fails button").await;
        page.settles(&format!(
            "!!{}.dataset.failed && {}.ariaBusy == null && {}",
            form_of("lost"),
            form_of("title"),
            holds("title", "one two")
        ))
        .await;
        assert_eq!(server.app.done(), ["one"]);
        page.close().await;
    }
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn what_is_typed_behind_what_failed_stays_with_it() {
    let (server, mut page) = at("/ahead").await;
    send(&mut page, "lost", "one").await;
    go_on(&mut page, "two").await;
    server.app.answer();
    page.settles(&format!(
        "!!{}.dataset.failed && {}",
        form_of("lost"),
        holds("lost", "onetwo")
    ))
    .await;
    page.close().await;
}
