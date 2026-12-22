//! The example that the guide takes its code from.

#[path = "../examples/wishes.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod wishes;

mod client;

use client::{Following, IN_PLACE, ask, send, text, version};
use wishes::App;

#[tokio::test]
async fn a_wish_is_added_and_an_open_page_is_sent_it() {
    let app = wishes::app(App::default());
    let page = text(ask(&app, "/", &[]).await).await;
    let mut following = Following::of(&app, "/", version(&page)).await;

    let answer = send(&app, "/wishes", "title=Untrue&lossless=true", &[]).await;
    assert_eq!(answer.headers()["location"], "/");
    let said = following.next().await.unwrap();
    assert!(said.contains("Untrue (lossless)"), "{said}");
    send(&app, "/wishes", "title=Kindred", &[]).await;
    let said = following.next().await.unwrap();
    assert!(
        said.contains("wish-1") && !said.contains("Untrue"),
        "{said}"
    );
    send(&app, "/wishes/0/remove", "", &[]).await;
    let page = text(ask(&app, "/", &[]).await).await;
    assert!(
        page.contains("Kindred") && !page.contains("Untrue"),
        "{page}"
    );
}

#[tokio::test]
async fn a_wish_that_is_refused_says_why() {
    let app = wishes::app(App::default());
    let answer = send(&app, "/wishes", "title=+", &[]).await;
    assert_eq!(answer.status(), 400);
    assert_eq!(text(answer).await, "Say what to look for.");
    send(&app, "/wishes", "title=Untrue", &[]).await;
    let answer = send(&app, "/wishes", "title=Untrue", &[IN_PLACE]).await;
    let said = text(answer).await;
    assert!(
        said.contains("data: text Untrue is on the list.\n"),
        "{said}"
    );
}

#[tokio::test]
async fn more_of_the_list_is_the_same_search() {
    let app = wishes::app(App::default());
    for n in 0..45 {
        send(&app, "/wishes", &format!("title=album+{n}"), &[]).await;
    }
    let page = text(ask(&app, "/?q=album", &[]).await).await;
    assert_eq!(page.matches("<li id=").count(), 20);
    assert!(page.contains(r#"href="/?q=album&#38;shown=40""#), "{page}");
    let page = text(ask(&app, "/?q=album&shown=60", &[]).await).await;
    assert_eq!(page.matches("<li id=").count(), 45);
    assert!(!page.contains("Show more"));
}
