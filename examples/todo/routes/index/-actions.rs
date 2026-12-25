//! What can be done on the list, but for what is done to one task.

use askamastar::{Back, post};
use axum::extract::State;
use axum::response::Redirect;

use super::List;
use crate::db::Db;
use crate::firm;
use crate::list::Section;
use crate::routes::__root::{Refusal, title};

#[post("/sections/{section}/tasks")]
pub struct Add {
    section: Section,
    title: String,
}

/// What is added to one person's list is theirs.
pub async fn add(State(db): State<Db>, back: Back, form: Add) -> Result<Redirect, Refusal> {
    let whose = back.at::<List>().and_then(|list| list.whose);
    db.add(form.section, title(&form.title)?, whose);
    Ok(back.or(&List::at()))
}

#[post("/steps/{id}/tick")]
pub struct TickStep {
    id: u32,
    done: bool,
}

pub async fn tick_step(
    State(db): State<Db>,
    back: Back,
    TickStep { id, done }: TickStep,
) -> Redirect {
    db.tick_step(id, done);
    back.or(&List::at())
}

/// Asks the removal firm for a price.
#[post("/price")]
pub struct AskPrice {}

pub async fn ask_price(State(db): State<Db>, back: Back, _: AskPrice) -> Redirect {
    firm::ask(&db);
    back.or(&List::at())
}
