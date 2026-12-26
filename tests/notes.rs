//! The notes example, end to end: one page asked for by a browser, in place, and as a stream of its changes.

#[path = "../examples/notes.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod notes;

mod client;

use std::time::Duration;

use axum::Router;
use axum::http::StatusCode;
use client::{Following, IN_PLACE, ask, send, text, ticket, version};
use futures_util::StreamExt as _;
use notes::Notes;

async fn board(texts: &[&str]) -> (Notes, Router) {
    let notes = Notes::default();
    for text in texts {
        notes.add(text).await;
    }
    (notes.clone(), notes::app(notes))
}

#[tokio::test]
async fn a_page_is_the_same_however_it_is_asked_for() {
    let (_, app) = board(&["moss", "fern"]).await;
    let whole = text(ask(&app, "/?q=moss", &[]).await).await;
    let in_place = text(ask(&app, "/?q=moss&datastar=%7B%7D", &[IN_PLACE]).await).await;
    let same = |page: &str| page.replace(ticket(page).1, "");
    assert_eq!(same(&whole), same(&in_place));
    assert!(whole.contains(">moss</a>") && !whole.contains(">fern</a>"));
    let words: Vec<_> = whole.split_whitespace().collect();
    assert!(
        words.join(" ").contains(r#"name="q" value="moss""#),
        "{whole}"
    );
    assert!(whole.contains(r#"data-at="/?q=moss""#), "{whole}");
}

/// Every page has them, so what they grow by is paid at every load. The reference says how much they are.
#[tokio::test]
async fn the_attributes_of_the_body_are_the_size_that_the_reference_says() {
    let (_, app) = board(&["moss"]).await;
    let page = text(ask(&app, "/", &[]).await).await;
    let (_, body) = page.split_once("<body").unwrap();
    let (attributes, _) = body.split_once('\n').unwrap();
    let size = attributes.len();
    let said = format!("attributes, {} kB", (size + 500) / 1000);
    let reference = include_str!("../docs/reference.md");
    assert!(reference.contains(&said), "{size} bytes, not \"{said}\"");
}

#[tokio::test]
async fn a_note_that_is_not_there_has_a_page_that_says_so() {
    let (_, app) = board(&["moss"]).await;
    for headers in [&[][..], &[IN_PLACE]] {
        let answer = ask(&app, "/notes/7", headers).await;
        assert_eq!(answer.status(), StatusCode::NOT_FOUND);
        assert!(answer.headers().contains_key("askamastar-page"));
        let page = text(answer).await;
        assert!(page.contains("There is no such note."), "{page}");
        assert!(page.contains("<span>1</span>"), "in the layout: {page}");
        assert!(page.contains(r#"data-at="/notes/7""#), "{page}");
    }
}

#[tokio::test]
async fn an_open_page_is_sent_only_what_changed() {
    let (notes, app) = board(&["moss"]).await;
    let page = text(ask(&app, "/", &[]).await).await;
    assert!(page.contains(" data-live=\"page\" "), "{page}");
    let mut following = Following::of(&app, "/", &page).await;
    assert_eq!(following.next().await, None, "it has the page already");

    notes.add("fern").await;
    let sent = following.next().await.unwrap();
    assert!(sent.contains(">fern</a>") && !sent.contains("moss"));
    assert!(sent.contains("id=\"nav\"") && sent.contains("<span>2</span>"));
    assert!(!sent.contains("<form"), "the rest is as it was: {sent}");

    let now = text(ask(&app, "/", &[]).await).await;
    let id = format!("id: {}\n", version(&now));
    assert!(sent.contains(&id), "it now has the page as it is: {sent}");
}

#[tokio::test]
async fn a_change_the_page_does_not_show_is_not_sent() {
    let (notes, app) = board(&["moss"]).await;
    let page = text(ask(&app, "/?q=moss", &[]).await).await;
    let mut following = Following::of(&app, "/?q=moss", &page).await;
    notes.add("fern").await;
    let sent = following.next().await.unwrap();
    assert!(sent.contains("<span>2</span>"), "{sent}");
    assert!(
        !sent.contains("id=\"list\""),
        "the search is the same: {sent}"
    );
}

#[tokio::test]
async fn a_page_that_missed_something_is_brought_up_to_date() {
    let (notes, app) = board(&["moss"]).await;
    let page = text(ask(&app, "/", &[]).await).await;
    notes.add("fern").await;
    let mut following = Following::again(&app, "/", version(&page)).await;
    let sent = following.next().await.unwrap();
    assert!(sent.contains(">fern</a>") && sent.contains("</body>"));
}

/// The stream ends rather than saying so: the page may be open for whoever deleted the note, who is about to be answered
/// with a redirect.
#[tokio::test]
async fn an_open_page_that_is_gone_is_loaded_whole_when_it_asks_again() {
    let (notes, app) = board(&["moss"]).await;
    let page = text(ask(&app, "/notes/0", &[]).await).await;
    let mut following = Following::of(&app, "/notes/0", &page).await;
    notes.delete(0).await;
    let next = tokio::time::timeout(Duration::from_secs(5), following.0.next()).await;
    assert!(next.expect("the stream ends").is_none());

    let mut following = Following::again(&app, "/notes/0", version(&page)).await;
    let sent = following.next().await.unwrap();
    assert!(sent.contains(r#"data-go="/notes/0""#), "{sent}");
}

#[tokio::test]
async fn an_action_leads_to_a_page_with_or_without_scripts() {
    let (_, app) = board(&[]).await;
    for headers in [&[][..], &[IN_PLACE]] {
        let response = send(&app, "/notes", "text=moss", headers).await;
        if headers.is_empty() {
            assert_eq!(response.status(), StatusCode::SEE_OTHER);
            assert_eq!(response.headers()["location"], "/");
        } else {
            // The page is told where to go, since a `fetch` that is redirected cannot tell it.
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(response.headers()["content-type"], "text/event-stream");
            assert_eq!(text(response).await, "event: datastar-go\ndata: to /\n\n");
        }
    }
    let page = text(ask(&app, "/", &[]).await).await;
    assert_eq!(page.matches(">moss</a>").count(), 2);
}

#[tokio::test]
async fn a_link_says_where_it_leads_from_here() {
    let (_, app) = board(&["moss"]).await;
    let nav = |page: &str| page.split_once("<nav id=\"nav\">").unwrap().1[..80].to_owned();
    let board = nav(&text(ask(&app, "/", &[]).await).await);
    assert!(
        board.starts_with(r#"<a href="/" aria-current="page">"#),
        "{board}"
    );
    let searched = nav(&text(ask(&app, "/?q=m", &[]).await).await);
    assert!(searched.contains(r#"aria-current="true""#), "{searched}");
    let note = nav(&text(ask(&app, "/notes/0", &[]).await).await);
    assert!(!note.contains("aria-current"), "{note}");
}

/// Datastar runs its attributes as script, so what a person typed must reach none of them.
#[tokio::test]
async fn no_text_reaches_an_expression() {
    let hostile = r#"');alert(1)//"><b>"#;
    let (_, app) = board(&[hostile]).await;
    let address = "/?q=%27%29%3Balert%281%29%2F%2F%22%3E%3Cb%3E";
    let page = text(ask(&app, address, &[]).await).await;
    assert!(page.contains("alert"), "the note and the search are shown");
    for attribute in page.split(" data-").skip(1) {
        let is_script = ["init", "on:", "on-"]
            .iter()
            .any(|s| attribute.starts_with(s));
        let value = attribute.split('"').nth(1).unwrap_or_default();
        assert!(!(is_script && value.contains("alert")), "{attribute}");
    }
    assert!(!page.contains("<b>"), "{page}");
    // An application's own tests may look for this, as `askama_datastar::escaping` does.
    assert!(!page.contains("&amp;#"), "nothing looks escaped twice");
}
