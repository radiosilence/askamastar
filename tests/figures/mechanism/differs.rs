//! What differs: which changes are in what was read, and what a page is sent.

use super::{DOT, count};
use crate::scene::{Moment, Ticket};
use crate::sheet::{Ink, Paper, STEP, Sheet, n, width};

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
    sheet.line(&[(x, y - 40.0), (x, y + 36.0)], 4.0, Ink::Red);
    let cloth = [
        (x - 2.0, y - 42.0),
        (x + 26.0, y - 31.0),
        (x - 2.0, y - 20.0),
    ];
    sheet.shape(&cloth, Ink::Red);
}

/// What a page is sent for the difference between two drawings of it.
pub fn compare(moment: &Moment) -> Sheet {
    let mut sheet = Sheet::new(840.0, 500.0);
    let mut listing = Listing::new(&mut sheet);
    listing.line(0, Some("tickets"), Some("tickets"), "");

    let (before, now) = (&moment.before.tickets, &moment.now.tickets);
    let in_before = |id| before.iter().find(|ticket| ticket.id == id);
    let in_now = |id| now.iter().find(|ticket| ticket.id == id);
    let new = now.iter().filter(|now| in_before(now.id).is_none());
    for Ticket { id, .. } in before.iter().chain(new) {
        let (was, is) = (in_before(*id), in_now(*id));
        let name = format!("ticket-{id}");
        let named = |ticket: Option<&Ticket>| ticket.map(|_| name.as_str());
        listing.line(1, named(was), named(is), &sent(moment, &name));
        if let (Some(was), Some(is)) = (was, is) {
            listing.dishes(moment, was, is);
        }
    }
    sheet.rail(0.0, 24.0, 548.0);
    sheet
}

/// What the page was sent for the element `id`, if it was.
fn sent(moment: &Moment, id: &str) -> String {
    let is_for = |sent: &&String| sent.strip_prefix("no ").unwrap_or(sent) == id;
    moment.sent.iter().find(is_for).cloned().unwrap_or_default()
}

/// Where each of the two drawings is.
const DRAWINGS: [f32; 2] = [14.0, 280.0];
const TOP: f32 = 34.0;

/// Two drawings of a page a line at a time, and beside them what is sent.
struct Listing<'a> {
    sheet: &'a mut Sheet,
    /// Where the next line goes.
    y: f32,
}

impl<'a> Listing<'a> {
    fn new(sheet: &'a mut Sheet) -> Self {
        for (x, title) in DRAWINGS.into_iter().zip(["on the page", "drawn now"]) {
            let paper = Paper {
                at: (x, TOP),
                size: (254.0, 440.0),
                tilt: 0.0,
                ink: Ink::White,
                attributes: "",
            };
            sheet.paper(paper, |sheet| {
                sheet.text(14.0, 30.0, DOT, Ink::Black, title);
                sheet.rule(14.0, 58.0, 226.0, DOT, Ink::Black);
            });
        }
        sheet.rect(560.0, TOP, 280.0, 500.0, Ink::White);
        for hole in 0..24 {
            let y = n(TOP + 40.0 + count(hole) * 20.0);
            sheet.raw(&format!("<circle cx=\"572\" cy=\"{y}\" r=\"4\"/>"));
        }
        sheet.text(592.0, TOP + 30.0, DOT, Ink::Black, "sent");
        sheet.rule(592.0, TOP + 58.0, 230.0, DOT, Ink::Black);
        Self {
            sheet,
            y: TOP + 76.0,
        }
    }

    /// The dishes of a ticket that differ, each with the button that does.
    fn dishes(&mut self, moment: &Moment, was: &Ticket, is: &Ticket) {
        let button = |stage: &str| if stage == "waiting" { "Start" } else { "Ready" };
        let dishes = was.dishes.iter().zip(&is.dishes);
        for (was, is) in dishes.filter(|(was, is)| was != is) {
            let name = format!("dish-{}", is.id);
            self.line(2, Some(&name), Some(&name), &sent(moment, &name));
            self.line(3, Some(button(&was.stage)), Some(button(&is.stage)), "");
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
        self.sheet.text(592.0, y, DOT, Ink::Red, sent);
        self.y += 32.0;
    }
}
