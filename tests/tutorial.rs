//! The page that the tutorial starts from. `tests/kitchen.rs` has the one that it ends with.

#[path = "../examples/pass.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod pass;

mod client;

use client::{Following, ask, send, text, version};
use pass::kitchen::QUERY;
use tokio::time::Instant;

#[tokio::test(start_paused = true)]
async fn the_page_it_starts_from_asks_for_everything_and_sends_what_differs() {
    let app = pass::App::default();
    for _ in 0..3 {
        app.kitchen.order();
    }
    let router = pass::app(app.clone());
    let shown = text(ask(&router, "/", &[]).await).await;
    let mut page = Following::of(&router, "/", version(&shown)).await;
    assert!(page.next().await.is_none());

    let (asked, began) = (app.kitchen.log.count(), Instant::now());
    send(&router, "/dishes/2/stage", "stage=cooking", &[]).await;
    let sent = page.next().await.unwrap();
    assert_eq!(began.elapsed(), 4 * QUERY);
    let mut asked = app.kitchen.log.last(app.kitchen.log.count() - asked);
    asked.reverse();
    assert_eq!(asked, ["open tickets", "ticket 1", "ticket 4", "ticket 8"]);
    assert_eq!(sent.matches("<li").count(), 0, "{sent}");
    assert!(
        sent.contains("<div id=\"dish-2\" class=\"cooking\">"),
        "{sent}"
    );
}
