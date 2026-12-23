//! The name of the crate on the first ten tickets of an evening, a letter on each, as the README's cover has it.

use tokio::sync::OnceCell;

use super::kitchen::{Kitchen, Stage};
use crate::brand::BRAND;

pub struct Slip {
    pub letter: char,
    pub table: usize,
    pub dishes: Vec<&'static str>,
    /// The last that table nine ordered is the one that is red.
    pub is_last: bool,
}

pub async fn slips() -> &'static [Slip] {
    static SLIPS: OnceCell<Vec<Slip>> = OnceCell::const_new();
    SLIPS.get_or_init(read).await
}

async fn read() -> Vec<Slip> {
    let evening = Kitchen::default();
    let mut slips = Vec::new();
    for letter in BRAND.name.chars() {
        evening.order();
        let id = evening.tickets().await.pop().expect("one was ordered");
        let (ticket, dishes) = evening.ticket(id).await.expect("it is on the rail");
        // A name may have more letters than the rail has room for.
        for dish in &dishes {
            evening.step(dish.id, Stage::Ready);
        }
        evening.serve(id);
        slips.push(Slip {
            letter,
            table: ticket.table,
            dishes: dishes.into_iter().map(|dish| dish.name).collect(),
            is_last: false,
        });
    }
    let last = slips.iter_mut().rfind(|slip| slip.table == 9);
    last.expect("table nine ordered").is_last = true;
    slips
}
