//! What was typed in a form and what it was sent for, as the page around it changes.

use crate::at;

/// The form that `field` is in, in the page's script.
fn form_of(field: &str) -> String {
    format!("document.querySelector('#{field}').form")
}

fn holds(field: &str, text: &str) -> String {
    format!("document.querySelector('#{field}').value == '{text}'")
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
    page.until(&format!(
        "{form}.ariaBusy == null && {form}.dataset.failed?.includes('Two') && !('failed' in {next}.dataset) && {}",
        holds("note", "mine")
    ))
    .await;
    // Another form has the field now, and nothing was typed for that.
    server.app.act("later");
    page.until(&format!(
        "{form}.querySelector('[name=ms]').value == '1203' && !('failed' in {form}.dataset) && {}",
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
