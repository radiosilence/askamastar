//! The page that the tutorial starts from. `tests/todo.rs` has the one that it ends with.

#[path = "../examples/one_page.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod one_page;

mod client;
#[path = "client/sent.rs"]
mod sent;

use client::{Following, ask, send, text};
use one_page::db::QUERY;
use one_page::start;
use tokio::time::Instant;

#[tokio::test(start_paused = true)]
async fn the_page_it_starts_from_reads_the_whole_list_and_sends_what_differs() {
    let app = one_page::App::default();
    start::fill(&app.db);
    let router = one_page::app(app.clone());
    let shown = text(ask(&router, "/", &[]).await).await;
    let mut page = Following::of(&router, "/", &shown).await;
    assert!(page.next().await.is_none());

    for (action, changed) in [
        ("/steps/5/tick", &["step-5"][..]),
        ("/tasks/7/tick", &["progress", "task-7"]),
    ] {
        let (asked, began) = (app.db.log.count(), Instant::now());
        send(&router, action, "done=true", &[]).await;
        let said = page.next().await.unwrap();
        assert_eq!(began.elapsed(), QUERY);
        assert_eq!(app.db.log.last(app.db.log.count() - asked), ["the list"]);
        assert_eq!(sent::sent(&said), changed);
        // One that came sooner than this would wait for its turn.
        assert!(page.next().await.is_none());
    }
}
