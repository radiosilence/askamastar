//! The kitchen example, end to end: what is asked of its database, and sent to a page that is open, for each thing done.

#[path = "../examples/kitchen/main.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod kitchen;

mod client;

use std::time::Duration;

use axum::Router;
use client::{Following, ask, send, text, version};
use kitchen::Kitchen;
use kitchen::kitchen::QUERY;
use tokio::time::{Instant, advance};

/// A page of a kitchen, open in a browser.
struct Open {
    kitchen: Kitchen,
    app: Router,
    page: Following,
}

/// What a change came to.
struct Came {
    /// What the database was asked, in order of what it says.
    asked: Vec<String>,
    /// What the page was sent, without what the database was asked, which is on the page too.
    sent: String,
    /// How long after the change it was sent.
    after: Duration,
}

/// A kitchen with three tickets, `for_a` while already, and its page at `address`.
async fn open(address: &str, for_a: Duration) -> Open {
    let kitchen = Kitchen::default();
    for _ in 0..3 {
        kitchen.order();
    }
    advance(for_a).await;
    let app = kitchen::app(kitchen.clone());
    let shown = text(ask(&app, address, &[]).await).await;
    let page = Following::of(&app, address, version(&shown)).await;
    let mut open = Open { kitchen, app, page };
    open.sent().await;
    open
}

impl Open {
    /// Everything it is sent until it is quiet, and when the first of it came.
    async fn sent(&mut self) -> Came {
        let before = self.kitchen.queries().len();
        let began = Instant::now();
        let (mut sent, mut after) = (String::new(), None);
        while let Some(said) = self.page.next().await {
            if !said.contains("id=\"queries\"") || said.matches("event: ").count() > 1 {
                after.get_or_insert(began.elapsed());
                sent.push_str(&said);
            }
        }
        let mut asked = self.kitchen.queries().split_off(before);
        asked.sort();
        Came {
            asked,
            sent,
            after: after.unwrap_or_default(),
        }
    }

    async fn post(&mut self, action: &str, form: &str) -> Came {
        let answer = send(&self.app, action, form, &[]).await;
        assert_eq!(answer.status(), 303, "{action}");
        self.sent().await
    }
}

#[tokio::test(start_paused = true)]
async fn whatever_is_done_on_the_pass_asks_for_what_it_changed() {
    let mut pass = open("/", Duration::ZERO).await;

    let started = pass.post("/dishes/2/stage", "stage=cooking").await;
    assert_eq!(started.asked, ["dish 2"]);
    assert!(
        started
            .sent
            .contains("<div id=\"dish-2\" class=\"cooking\">"),
        "{}",
        started.sent
    );
    assert!(!started.sent.contains("id=\"ticket-"), "{}", started.sent);
    assert_eq!(started.after, QUERY);

    let ready = pass.post("/dishes/2/stage", "stage=ready").await;
    assert_eq!(
        ready.asked,
        [
            "dish 2",
            "how many are at the fryer",
            "the tally of ticket 1"
        ]
    );
    println!("{}", ready.sent);

    let cancelled = pass.post("/dishes/3/cancel", "").await;
    assert_eq!(cancelled.asked, ["how many are at the grill", "ticket 1"]);
    println!("{}", cancelled.sent);
}
