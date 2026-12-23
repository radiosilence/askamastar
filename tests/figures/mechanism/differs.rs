//! What differs: which changes are in what was read, and what a page is sent.

use super::{DOT, count};
use crate::example::list::{Count, Section, Task};
use crate::scene::Moment;
use crate::sheet::{Ink, STEP, Sheet, n, width};

/// Which changes are in what was read.
pub fn moments() -> Sheet {
    let mut sheet = Sheet::new(840.0, 420.0);
    let (began, drawn) = (250.0, 430.0);
    sheet.text_mid(began, 16.0, DOT, Ink::White, "began");
    sheet.text_mid(drawn, 16.0, DOT, Ink::White, "drawn");
    let rows = [
        ("before", 200.0, "it was read:", "nothing to do"),
        ("meanwhile", 392.0, "it may be too late:", "read again"),
        ("since", 490.0, "it was not read:", "read again"),
    ];
    for (nth, (when, at, why, so)) in rows.into_iter().enumerate() {
        let y = 96.0 + count(nth) * 120.0;
        sheet.text(14.0, y - 22.0, DOT, Ink::White, "told");
        sheet.text(14.0, y + 3.0, DOT, Ink::White, when);
        sheet.line(&[(162.0, y), (536.0, y)], 3.0, Ink::White);
        sheet.rect(began, y - 24.0, drawn - began, 48.0, Ink::White);
        sheet.text(began + 18.0, y - 8.0, DOT, Ink::Black, "reading");
        flag(&mut sheet, (at, y));
        sheet.text(560.0, y - 22.0, DOT, Ink::White, why);
        if so == "read again" {
            sheet.rect(554.0, y - 1.0, width(so, DOT) + 12.0, 26.0, Ink::White);
            sheet.text(560.0, y + 3.0, DOT, Ink::Red, so);
        } else {
            sheet.text(560.0, y + 3.0, DOT, Ink::White, so);
        }
    }
    sheet
}

/// When a change was told.
fn flag(sheet: &mut Sheet, (x, y): (f32, f32)) {
    sheet.line(&[(x, y - 40.0), (x, y + 36.0)], 4.0, Ink::Bright);
    let cloth = [
        (x - 2.0, y - 42.0),
        (x + 26.0, y - 31.0),
        (x - 2.0, y - 20.0),
    ];
    sheet.shape(&cloth, Ink::Bright);
}

/// What a page is sent for the difference between two drawings of it.
pub fn compare(moment: &Moment) -> Sheet {
    let mut sheet = Sheet::new(840.0, 440.0);
    let mut listing = Listing::new(&mut sheet);
    let Moment { before, now, .. } = moment;
    let count = |count: Count| format!("{} of {}", count.done, count.of);
    listing.line(
        0,
        Some("progress"),
        Some("progress"),
        &sent(moment, "progress"),
    );
    listing.line(
        1,
        Some(&count(before.count())),
        Some(&count(now.count())),
        "",
    );
    listing.line(0, Some("section-1"), Some("section-1"), "");

    let in_section = |task: &&Task| task.section == Section::Before;
    let new = now.tasks.iter().filter(|now| before.task(now.id).is_none());
    for Task { id, .. } in before.tasks.iter().chain(new).filter(in_section) {
        let (was, is) = (before.task(*id), now.task(*id));
        let name = format!("task-{id}");
        let named = |task: Option<&Task>| task.map(|_| name.as_str());
        listing.line(1, named(was), named(is), &sent(moment, &name));
        if let (Some(was), Some(is)) = (was, is) {
            listing.steps(moment, was, is);
        }
    }
    sheet
}

/// What the page was sent for the element `id`, if it was.
fn sent(moment: &Moment, id: &str) -> String {
    let is_for = |sent: &&String| sent.strip_prefix("no ").unwrap_or(sent) == id;
    moment.sent.iter().find(is_for).cloned().unwrap_or_default()
}

/// Where each of the two drawings is.
const DRAWINGS: [f32; 2] = [14.0, 280.0];
const TOP: f32 = 24.0;

/// Two drawings of a page a line at a time, and beside them what is sent.
struct Listing<'a> {
    sheet: &'a mut Sheet,
    /// Where the next line goes.
    y: f32,
}

impl<'a> Listing<'a> {
    fn new(sheet: &'a mut Sheet) -> Self {
        for (x, title) in DRAWINGS.into_iter().zip(["on the page", "drawn now"]) {
            sheet.card((x, TOP), (254.0, 388.0), |sheet| {
                sheet.text(14.0, 30.0, DOT, Ink::Black, title);
                sheet.rule(14.0, 58.0, 226.0, Ink::Black);
            });
        }
        super::slip(sheet, (560.0, TOP), (266.0, 388.0));
        sheet.text(580.0, TOP + 30.0, DOT, Ink::Black, "sent");
        sheet.rule(580.0, TOP + 58.0, 226.0, Ink::Black);
        Self {
            sheet,
            y: TOP + 74.0,
        }
    }

    /// The steps of a task that differ, each with whether it is ticked.
    fn steps(&mut self, moment: &Moment, was: &Task, is: &Task) {
        let steps = was.steps.iter().zip(&is.steps);
        for (was, is) in steps.filter(|(was, is)| was.done != is.done) {
            let name = format!("step-{}", is.id);
            self.line(2, Some(&name), Some(&name), &sent(moment, &name));
            let ticked = |done: bool| format!("\"{done}\"");
            self.line(3, Some(&ticked(was.done)), Some(&ticked(is.done)), "");
        }
    }

    /// What is `deep` in the page, as it `was` and as it `is`: in red where it is new, and on red where it is gone.
    fn line(&mut self, deep: usize, was: Option<&str>, is: Option<&str>, sent: &str) {
        let y = self.y;
        let [before, now] = DRAWINGS.map(|x| x + 14.0 + count(deep) * 2.0 * STEP * DOT);
        match (was, is) {
            (Some(was), None) => {
                let w = DRAWINGS[0] + 242.0 - before;
                self.sheet.rect(before - 5.0, y - 5.0, w, 26.0, Ink::Red);
                self.sheet.text(before, y, DOT, Ink::White, was);
            }
            (was, is) => {
                let ink = if was == is { Ink::Black } else { Ink::Red };
                for (x, text) in [(before, was), (now, is)] {
                    if let Some(text) = text {
                        self.sheet.text(x, y, DOT, ink, text);
                    }
                }
            }
        }
        self.sheet.text(580.0, y, DOT, Ink::Red, sent);
        self.y += 32.0;
    }
}
