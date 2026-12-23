//! The removal firm, which is another company's service and takes two seconds to answer. Nothing waits for it: the price is
//! shown wherever the list is open once it is there.

use std::time::Duration;

use tokio::time::{Instant, sleep};

use super::db::Db;
use super::list::Price;

/// How long they take.
pub const ANSWER: Duration = Duration::from_secs(2);

/// Asks for a price, and writes it down when it comes.
pub fn ask(db: &Db) {
    db.set_price(Price::Asked);
    let db = db.clone();
    tokio::spawn(async move {
        sleep(ANSWER).await;
        db.set_price(Price::Pounds(420, Instant::now()));
    });
}
