//! The kitchen example, end to end: what each thing that is done asks of its database, and sends to a page that is open.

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
    /// What the database was asked, in alphabetical order.
    asked: Vec<String>,
    /// What the page was sent: the ids of the elements, but for those inside another, and what was removed. What the
    /// database was asked is on the page too, and is not among them.
    sent: Vec<String>,
    /// How long after the change the first of them came.
    after: Duration,
}

/// The page at `address` of a kitchen that was given three orders `ago`.
async fn open(address: &str, ago: Duration) -> Open {
    let kitchen = Kitchen::default();
    for _ in 0..3 {
        kitchen.order();
    }
    advance(ago).await;
    let app = kitchen::app(kitchen.clone());
    let shown = text(ask(&app, address, &[]).await).await;
    let mut page = Following::of(&app, address, version(&shown)).await;
    while page.next().await.is_some() {}
    Open { kitchen, app, page }
}

/// The ids of the outermost elements of what is `said`, and what it says to remove.
fn ids(said: &str) -> Vec<String> {
    let (mut ids, mut depth) = (Vec::new(), 0_i32);
    for event in said
        .split("\n\n")
        .filter(|event| event.contains("mode remove"))
    {
        let (_, id) = event.split_once("selector [id=\"").unwrap();
        ids.push(format!("no {}", id.split_once('"').unwrap().0));
    }
    for tag in said.split('<').skip(1) {
        if tag.starts_with('/') {
            depth -= 1;
        } else {
            let id = tag.split_once('>').unwrap().0.split_once("id=\"");
            if depth == 0 {
                let (_, id) = id.unwrap_or_else(|| panic!("no id: {tag}"));
                ids.push(id.split_once('"').unwrap().0.to_owned());
            }
            depth += 1;
        }
    }
    ids
}

impl Open {
    /// What comes of whatever has just been done, until nothing more does for a second.
    async fn comes(&mut self) -> Came {
        let before = self.kitchen.queries().len();
        let (began, mut after) = (Instant::now(), None);
        let mut sent = Vec::new();
        while let Some(said) = self.page.next().await {
            let ids = ids(&said).into_iter().filter(|id| id != "queries");
            let was = sent.len();
            sent.extend(ids);
            if sent.len() > was {
                after.get_or_insert(began.elapsed());
            }
        }
        let mut asked = self.kitchen.queries().split_off(before);
        asked.sort();
        sent.sort();
        Came {
            asked,
            sent,
            after: after.unwrap_or_default(),
        }
    }

    async fn post(&mut self, action: &str, form: &str) -> Came {
        let answer = send(&self.app, action, form, &[]).await;
        assert_eq!(answer.status(), 303, "{action}");
        self.comes().await
    }
}

#[tokio::test(start_paused = true)]
async fn whatever_is_done_asks_for_what_it_changed_and_sends_that() {
    let mut pass = open("/", Duration::ZERO).await;

    let start = pass.post("/dishes/2/stage", "stage=cooking").await;
    assert_eq!(start.asked, ["dish 2"]);
    assert_eq!(start.sent, ["dish-2"]);

    let ready = pass.post("/dishes/2/stage", "stage=ready").await;
    let grill = "how many are at the grill";
    assert_eq!(ready.asked, ["dish 2", grill, "the tally of ticket 1"]);
    assert_eq!(ready.sent, ["dish-2", "station-grill", "tally-1"]);
    // They are asked for at once.
    assert_eq!(ready.after, QUERY);

    let cancel = pass.post("/dishes/3/cancel", "").await;
    assert_eq!(cancel.asked, ["how many are at the pastry", "ticket 1"]);
    assert_eq!(cancel.sent, ["station-pastry", "ticket-1"]);

    let serve = pass.post("/tickets/1/serve", "").await;
    assert_eq!(serve.asked, ["the open tickets"]);
    assert_eq!(serve.sent, ["no ticket-1"]);

    let order = pass.post("/tickets", "").await;
    let (fryer, larder) = ("how many are at the fryer", "how many are at the larder");
    let pastry = "how many are at the pastry";
    let new = "ticket 15";
    assert_eq!(
        order.asked,
        [fryer, larder, pastry, "the open tickets", new]
    );
    let stations = ["station-fryer", "station-larder", "station-pastry"];
    assert_eq!(order.sent, [&stations[..], &["ticket-15"]].concat());
    // Which tickets there are, and then the new one.
    assert_eq!(order.after, 2 * QUERY);
}

#[tokio::test(start_paused = true)]
async fn the_same_dish_is_sent_to_the_page_of_its_station_and_to_no_other() {
    let mut grill = open("/stations/grill", Duration::ZERO).await;

    let start = grill.post("/dishes/6/stage", "stage=cooking").await;
    assert_eq!(start.asked, ["dish 6"]);
    assert_eq!(start.sent, ["dish-6"]);

    let ready = grill.post("/dishes/6/stage", "stage=ready").await;
    let count = "how many are at the grill";
    assert_eq!(ready.asked, [count, "the dishes at the grill"]);
    assert_eq!(ready.sent, ["dishes", "station-grill"]);

    let elsewhere = grill.post("/dishes/5/stage", "stage=cooking").await;
    assert!(elsewhere.asked.is_empty() && elsewhere.sent.is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_time_goes_by_without_asking_anything() {
    let mut pass = open("/", Duration::from_secs(45)).await;
    advance(Duration::from_secs(20)).await;
    let minute = pass.comes().await;
    assert_eq!(minute.asked, [""; 0]);
    assert_eq!(minute.sent, ["waited-1", "waited-10", "waited-4"]);
}
