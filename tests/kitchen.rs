//! The kitchen example, end to end: what each thing that is done asks of its database, and sends to a page that is open.

#[path = "../examples/kitchen/main.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod example;

mod client;
#[path = "client/kitchen.rs"]
mod open;
#[path = "client/sent.rs"]
mod sent;

use std::fs::read_to_string;
use std::time::Duration;

use client::{Following, ask, text, version};
use example::Kitchen;
use example::kitchen::QUERY;
use open::Open;
use tokio::time::advance;

/// To show it, and not again to follow it.
#[tokio::test(start_paused = true)]
async fn a_page_is_asked_for_once_as_it_opens() {
    for (address, expected) in [("/", 8), ("/stations/grill", 5)] {
        let log = Open::new(address, 3).await.kitchen.log;
        assert_eq!(log.count(), expected, "{address}: {:?}", log.last(100));
    }
}

#[tokio::test(start_paused = true)]
async fn whatever_is_done_asks_for_what_it_changed_and_sends_that() {
    let mut pass = Open::new("/", 6).await;

    let start = pass.post("/dishes/2/stage", "stage=cooking").await;
    assert_eq!(start.asked, ["dish 2"]);
    assert_eq!(start.sent, ["dish-2"]);
    assert_eq!(start.after, QUERY);

    let cancel = pass.post("/dishes/3/cancel", "").await;
    assert_eq!(cancel.asked, ["pastry count", "ticket 1"]);
    assert_eq!(cancel.sent, ["station-pastry", "ticket-1"]);

    let ready = pass.post("/dishes/2/stage", "stage=ready").await;
    let asked = ["dish 2", "grill count", "tally 1"];
    assert_eq!(ready.asked, asked);
    assert_eq!(ready.sent, ["dish-2", "station-grill", "tally-1"]);
    // They are asked for at once.
    assert_eq!(ready.after, QUERY);

    let serve = pass.post("/tickets/1/serve", "").await;
    assert_eq!(serve.asked, ["open tickets"]);
    assert_eq!(serve.sent, ["no ticket-1"]);

    let order = pass.post("/tickets", "").await;
    let asked = ["open tickets", "pastry count", "ticket 22"];
    assert_eq!(order.asked, asked);
    assert_eq!(order.sent, ["station-pastry", "ticket-22"]);
    // Which tickets there are, and then the new one.
    assert_eq!(order.after, 2 * QUERY);
}

#[tokio::test(start_paused = true)]
async fn the_same_dish_is_sent_to_the_page_of_its_station_and_to_no_other() {
    let mut grill = Open::new("/stations/grill", 3).await;

    let start = grill.post("/dishes/2/stage", "stage=cooking").await;
    assert_eq!(start.asked, ["dish 2"]);
    assert_eq!(start.sent, ["dish-2"]);

    let ready = grill.post("/dishes/2/stage", "stage=ready").await;
    assert_eq!(ready.asked, ["grill count", "grill dishes"]);
    assert_eq!(ready.sent, ["dishes", "station-grill"]);

    let elsewhere = grill.post("/dishes/3/stage", "stage=cooking").await;
    assert!(elsewhere.asked.is_empty() && elsewhere.sent.is_empty());
}

/// How many queries a list takes as its page is opened, and as it connects again a while after.
async fn to_show(address: &'static str, orders: usize) -> [usize; 2] {
    let kitchen = Kitchen::default();
    for _ in 0..orders {
        kitchen.order();
    }
    let app = example::app(kitchen.clone());
    let page = text(ask(&app, address, &[]).await).await;
    let opened = kitchen.log.count();
    let mut again = Following::again(&app, address, version(&page)).await;
    while again.next().await.is_some() {}
    // The stations in the nav are of every page, and not of the list.
    [opened, kitchen.log.count() - opened].map(|asked| asked - 4)
}

/// The tickets of the pass are made with `live`, and the dishes of a station with `into_live`.
#[tokio::test(start_paused = true)]
async fn a_list_takes_the_queries_that_the_reference_has_for_it() {
    let reference = read_to_string("docs/reference.md").unwrap();
    let says = |row: &str| assert!(reference.contains(&format!("\n| {row} |\n")), "{row}");

    for n in [3, 6] {
        assert_eq!(to_show("/", n).await, [n + 1, n + 1]);
        assert_eq!(to_show("/stations/grill", n).await, [1, 1]);
    }
    says("The page opens, or connects again | n + 1 | 1");

    let of_the_list = |came: open::Came| {
        let asked = came.asked.into_iter();
        asked.filter(|query| !query.ends_with(" count")).count()
    };
    let mut pass = Open::new("/", 6).await;
    let mut grill = Open::new("/stations/grill", 6).await;

    let live = of_the_list(pass.post("/dishes/3/cancel", "").await);
    let into_live = of_the_list(grill.post("/dishes/2/stage", "stage=cooking").await);
    says(&format!("One of them changes | {live} | {into_live}"));

    // The seventh has nothing for the grill, and the eighth two burgers.
    pass.post("/tickets", "").await;
    grill.post("/tickets", "").await;
    let live = of_the_list(pass.post("/tickets", "").await);
    let into_live = of_the_list(grill.post("/tickets", "").await);
    says(&format!("One is added | {live} | {into_live}, for all n"));

    pass.post("/dishes/2/stage", "stage=ready").await;
    let live = of_the_list(pass.post("/tickets/1/serve", "").await);
    let into_live = of_the_list(grill.post("/dishes/2/stage", "stage=ready").await);
    says(&format!(
        "One is taken away | {live} | {into_live}, for all n"
    ));
}

#[tokio::test(start_paused = true)]
async fn the_time_goes_by_without_asking_anything() {
    let mut pass = Open::new("/", 3).await;
    pass.wait(Duration::from_secs(45)).await;
    advance(Duration::from_secs(20)).await;
    let minute = pass.comes().await;
    assert_eq!(minute.asked, [""; 0]);
    assert_eq!(minute.sent, ["waited-1", "waited-4", "waited-8"]);
}
