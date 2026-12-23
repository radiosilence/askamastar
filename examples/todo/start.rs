//! What is on the list to begin with.

use super::db::Db;
use super::list::Person::{self, Idris, Nell};
use super::list::Section::{self, Before, Day, Kitchen};

/// A task, who does it, whether it is done, and its steps with whether each of those is.
type Row = (
    Section,
    &'static str,
    Option<Person>,
    bool,
    &'static [(&'static str, bool)],
);

const LIST: [Row; 11] = [
    (Before, "Book the van", Some(Idris), true, &[]),
    (Before, "Have the post sent on", Some(Nell), true, &[]),
    (
        Before,
        "Give out the new address",
        Some(Nell),
        false,
        ADDRESS,
    ),
    (Before, "Give the ladder back", None, false, &[]),
    (Kitchen, "Eat what is in the freezer", None, true, &[]),
    (
        Kitchen,
        "Take the shelves down",
        Some(Idris),
        false,
        SHELVES,
    ),
    (Kitchen, "Wrap the glasses", Some(Nell), false, &[]),
    (Kitchen, "Defrost the freezer", Some(Idris), false, &[]),
    (Day, "Keep the kettle out", None, false, &[]),
    (Day, "Read the meters", Some(Idris), false, METERS),
    (Day, "Hand in the keys", Some(Nell), false, &[]),
];

const ADDRESS: &[(&str, bool)] = &[("The bank", true), ("The doctor", false), ("Work", false)];
const SHELVES: &[(&str, bool)] = &[("Unscrew them", true), ("Fill the holes", false)];
const METERS: &[(&str, bool)] = &[("Gas", false), ("Electricity", false)];

pub fn fill(db: &Db) {
    for (section, title, who, done, steps) in LIST {
        let task = db.add(section, title, who);
        db.tick(task, done);
        for &(title, done) in steps {
            let step = db.add_step(task, title);
            db.tick_step(step, done);
        }
    }
}
