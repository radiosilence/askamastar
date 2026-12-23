//! The kitchen example, end to end: what each thing that is done asks of its database, and sends to a page that is open.

#[path = "../examples/kitchen/main.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod example;

mod client;
#[path = "client/kitchen.rs"]
mod open;
#[path = "client/sent.rs"]
mod sent;

use std::time::Duration;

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

#[tokio::test(start_paused = true)]
async fn the_time_goes_by_without_asking_anything() {
    let mut pass = Open::new("/", 3).await;
    pass.wait(Duration::from_secs(45)).await;
    advance(Duration::from_secs(20)).await;
    let minute = pass.comes().await;
    assert_eq!(minute.asked, [""; 0]);
    assert_eq!(minute.sent, ["waited-1", "waited-4", "waited-8"]);
}
