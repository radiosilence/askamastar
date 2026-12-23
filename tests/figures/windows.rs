//! The pictures of the README: the list in two windows, with what has just changed in the accent.

use crate::example::list::{Section, Step, Task};
use crate::scene::{Moment, Scene};
use crate::sheet::{Ink, Sheet};

/// Where things are in a picture, by the room that there is for it.
pub struct Layout {
    size: (f32, f32),
    windows: [(f32, f32); 2],
    /// Where what was asked and sent begins, and how far it is from the one to the other.
    said: (f32, f32),
    apart: (f32, f32),
}

pub const WIDE: Layout = Layout {
    size: (840.0, 446.0),
    windows: [(20.0, 20.0), (334.0, 20.0)],
    said: (658.0, 58.0),
    apart: (0.0, 116.0),
};

/// For a phone, where one window is over the other.
pub const NARROW: Layout = Layout {
    size: (340.0, 950.0),
    windows: [(21.0, 20.0), (21.0, 440.0)],
    said: (30.0, 876.0),
    apart: (150.0, 0.0),
};

const WINDOW: (f32, f32) = (298.0, 372.0);
/// From the edge of a window to what is in it.
const EDGE: f32 = 22.0;

/// What is in a picture besides the list.
pub struct Picture<'a> {
    pub moment: &'a Moment,
    pub section: Section,
    /// What has been typed so far in the second window, and not sent.
    pub typed: &'a str,
}

pub fn picture(picture: &Picture, layout: &Layout) -> Sheet {
    let (width, height) = layout.size;
    let mut sheet = Sheet::new(width, height);
    let names = ["Nell", "Idris"];
    for ((at, name), typed) in layout
        .windows
        .into_iter()
        .zip(names)
        .zip(["", picture.typed])
    {
        window(&mut sheet, at, picture, typed);
        let under = (at.0 + WINDOW.0 / 2.0, at.1 + WINDOW.1 + 26.0);
        sheet.words(under, 13.0, Ink::Quiet, " text-anchor=\"middle\"", name);
    }
    let (mut x, mut y) = layout.said;
    let Moment { asked, sent, .. } = picture.moment;
    for (title, lines) in [("Queries for each", asked), ("Sent to each", sent)] {
        sheet.words((x, y), 13.0, Ink::Quiet, "", title);
        for (nth, line) in (1_u8..).zip(lines) {
            let y = y + f32::from(nth) * 24.0 - 11.0;
            let ink = if title.starts_with("Sent") {
                Ink::Changed
            } else {
                Ink::Plain
            };
            sheet.text(x, y, 1.4, ink, line);
        }
        x += layout.apart.0;
        y += layout.apart.1;
    }
    sheet
}

/// Plain, unless it is not as it was.
fn ink(is_same: bool) -> Ink {
    if is_same { Ink::Plain } else { Ink::Changed }
}

fn window(sheet: &mut Sheet, at: (f32, f32), picture: &Picture, typed: &str) {
    let (w, h) = WINDOW;
    let Moment { before, now, .. } = picture.moment;
    sheet.framed(at, (w, h), Ink::Ground, Ink::Rule);
    let (x, end) = (at.0 + EDGE, at.0 + w - EDGE);
    top(sheet, (x, end), at.1 + 40.0, before, now);

    let title = picture.section.to_string();
    sheet.words((x, at.1 + 82.0), 13.0, Ink::Strong, "", &title);
    let mut y = at.1 + 94.0;
    for task in now
        .tasks
        .iter()
        .filter(|task| task.section == picture.section)
    {
        let was = before.task(task.id);
        row(sheet, (x, end), y, task, was);
        y += 32.0;
        for step in &task.steps {
            let was = was.and_then(|was| was.steps.iter().find(|was| was.id == step.id));
            self::step(sheet, x + 26.0, y - 3.0, step, was);
            y += 27.0;
        }
    }
    field(sheet, (x, end), y + 10.0, typed);
}

/// The name of the page and how much of it is done.
fn top(sheet: &mut Sheet, (x, end): (f32, f32), y: f32, before: &Scene, now: &Scene) {
    sheet.words((x, y), 14.0, Ink::Strong, "", "Moving house");
    let says = |scene: &Scene| {
        let count = scene.count();
        format!("{} of {} done", count.done, count.of)
    };
    let ink = ink(says(before) == says(now));
    let at_end = " text-anchor=\"end\"";
    sheet.words((end, y), 12.0, ink, at_end, &says(now));
    sheet.rule(x, y + 14.0, end - x, Ink::Rule);
}

/// A box, ticked or not, with its corner at `x`, `y`.
fn tick(sheet: &mut Sheet, (x, y): (f32, f32), done: bool, ink: Ink) {
    if done {
        sheet.rect(x, y, 16.0, 16.0, ink);
        let tick = [(x + 4.0, y + 8.4), (x + 7.0, y + 11.4), (x + 12.2, y + 5.0)];
        sheet.line(&tick, 1.8, Ink::Ground);
    } else {
        sheet.framed((x, y), (16.0, 16.0), Ink::Ground, ink);
    }
}

fn row(sheet: &mut Sheet, (x, end): (f32, f32), y: f32, now: &Task, was: Option<&Task>) {
    let is_same = was.is_some_and(|was| was.done == now.done && was.title == now.title);
    let ink = ink(is_same);
    tick(sheet, (x, y + 8.0), now.done, ink);
    let through = if now.done {
        " text-decoration=\"line-through\""
    } else {
        ""
    };
    sheet.words((x + 26.0, y + 21.0), 13.0, ink, through, &now.title);
    if let Some(who) = now.who {
        let at_end = " text-anchor=\"end\"";
        sheet.words((end, y + 21.0), 12.0, Ink::Quiet, at_end, &who.to_string());
    }
}

fn step(sheet: &mut Sheet, x: f32, y: f32, now: &Step, was: Option<&Step>) {
    let ink = ink(was.is_some_and(|was| was.done == now.done));
    tick(sheet, (x, y + 4.0), now.done, ink);
    sheet.words((x + 26.0, y + 17.0), 13.0, ink, "", &now.title);
}

/// Where another task is typed, with what is there so far.
fn field(sheet: &mut Sheet, (x, end): (f32, f32), y: f32, typed: &str) {
    let w = end - x - 58.0;
    sheet.rect(x, y, w, 30.0, Ink::Card);
    sheet.framed((end - 50.0, y), (50.0, 30.0), Ink::Ground, Ink::Quiet);
    let middle = " text-anchor=\"middle\"";
    sheet.words((end - 25.0, y + 19.5), 12.0, Ink::Plain, middle, "Add");
    let at = (x + 10.0, y + 20.0);
    if typed.is_empty() {
        sheet.words(at, 13.0, Ink::Quiet, "", "What else?");
    } else {
        // The bar goes with the text, however wide that is.
        sheet.words(at, 13.0, Ink::Plain, "", &format!("{typed}|"));
    }
}
