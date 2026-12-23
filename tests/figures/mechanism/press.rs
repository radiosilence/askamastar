//! What a press comes to: who is asked and told of it, and which parts are loaded.

use super::{DOT, count, slip};
use crate::example::list::Task;
use crate::scene::{Moment, Press};
use crate::sheet::{Ink, Sheet, Side, width};

/// Where the line of each of those who take part is: a window with the list, one with the page of a task, the server and
/// the database.
const LIST: f32 = 100.0;
const TASK: f32 = 294.0;
const SERVER: f32 = 524.0;
const DATABASE: f32 = 746.0;

/// An element that is sent comes from the server's line.
const COMES: &str = "@media (prefers-reduced-motion:no-preference){.go{animation:go .9s 1s backwards}.go.b{--from:214px}.go.a{--from:404px}@keyframes go{from{transform:translateX(var(--from))}}}";

/// From a press to every window that shows what it changed.
pub fn round(press: &Press) -> Sheet {
    let mut sheet = Sheet::new(840.0, 596.0);
    sheet.style(COMES);
    for (x, name) in [
        (LIST, "list"),
        (TASK, "task 3"),
        (SERVER, "server"),
        (DATABASE, "database"),
    ] {
        takes_part(&mut sheet, x, name);
    }

    asks(&mut sheet, (LIST, SERVER), 134.0, "POST /steps/2/tick");
    asks(&mut sheet, (SERVER, DATABASE), 176.0, "write");
    let changed = ("changed([Step(2)])", Ink::Changed);
    server_does(&mut sheet, 200.0, changed, "who follows it?");
    let mut y = 312.0;
    for asked in &press.asked {
        asks(&mut sheet, (SERVER, DATABASE), y, asked);
        y += 42.0;
    }
    y -= 20.0;
    let compare = ("draw it, compare", Ink::Plain);
    server_does(&mut sheet, y, compare, "it with each page");
    y += 100.0;
    for (sent, to, class) in [(&press.list, LIST, "a"), (&press.task, TASK, "b")] {
        for id in sent {
            sends(&mut sheet, (to, y), class, id);
            y += 54.0;
        }
    }
    sheet
}

/// A name on a card, and the line under it.
fn takes_part(sheet: &mut Sheet, x: f32, name: &str) {
    sheet.line(&[(x, 60.0), (x, 580.0)], 1.0, Ink::Quiet);
    let w = width(name, DOT) + 28.0;
    sheet.card((x - w / 2.0, 18.0), (w, 48.0), |sheet| {
        sheet.text(14.0, 16.0, DOT, Ink::Plain, name);
    });
}

/// An arrow to the right, with what is asked over it.
fn asks(sheet: &mut Sheet, (from, to): (f32, f32), y: f32, what: &str) {
    sheet.line(&[(from, y), (to - 8.0, y)], 3.0, Ink::Plain);
    sheet.arrow((to - 2.0, y), Side::Right, Ink::Plain);
    let middle = f32::midpoint(from, to);
    let w = width(what, DOT) + 12.0;
    sheet.rect(middle - w / 2.0, y - 32.0, w, 26.0, Ink::Ground);
    sheet.text_mid(middle, y - 28.0, DOT, Ink::Plain, what);
}

fn server_does(sheet: &mut Sheet, y: f32, (first, ink): (&str, Ink), second: &str) {
    slip(sheet, (SERVER - 142.0, y), (284.0, 66.0));
    sheet.text_mid(SERVER, y + 12.0, DOT, ink, first);
    sheet.text_mid(SERVER, y + 38.0, DOT, Ink::Plain, second);
}

/// The element `id` on its way from the server to the window at `x`.
fn sends(sheet: &mut Sheet, (x, y): (f32, f32), class: &str, id: &str) {
    let element = format!("<li id=\"{id}\">");
    let middle = y + 20.0;
    sheet.line(&[(SERVER, middle), (x + 10.0, middle)], 3.0, Ink::Changed);
    sheet.group(&format!("class=\"go {class}\""), |sheet| {
        let w = width(&element, 2.0) + 16.0;
        slip(sheet, (x + 14.0, y), (w, 40.0));
        sheet.text(x + 22.0, y + 13.0, 2.0, Ink::Changed, &element);
    });
    sheet.arrow((x + 2.0, middle), Side::Left, Ink::Changed);
}

/// What a part was for a press.
#[derive(Clone, Copy, PartialEq)]
enum Was {
    Kept,
    /// From what was read for what is around it.
    Drawn,
    Loaded,
}

/// What each press loads and asks.
pub fn presses(presses: &[(&str, &str, &Moment)]) -> Sheet {
    let mut sheet = Sheet::new(840.0, 640.0);
    let mut y = 20.0;
    for (press, on, moment) in presses {
        sheet.text(14.0, y, DOT, Ink::Plain, press);
        sheet.text(14.0, y + 25.0, DOT, Ink::Plain, on);
        for (nth, asked) in moment.asked.iter().enumerate() {
            sheet.text(636.0, y + 2.0 + count(nth) * 25.0, 1.8, Ink::Plain, asked);
        }
        page(&mut sheet, (166.0, y), moment);
        y += 82.0_f32.max(count(moment.asked.len()) * 25.0 + 14.0);
        sheet.rule(14.0, y, 812.0, Ink::Rule);
        y += 20.0;
    }
    y += 4.0;
    for (was, says) in [
        (Was::Loaded, "loaded"),
        (
            Was::Drawn,
            "drawn from what was read for the page or the task",
        ),
        (Was::Kept, "as it was"),
    ] {
        bar(&mut sheet, (14.0, y), 21.0, was);
        sheet.text(48.0, y, DOT, Ink::Plain, says);
        y += 27.0;
    }
    sheet
}

/// The parts of the page as bars, each under what it is in: the page, how much is done, the tasks and the price, and the
/// steps of each task.
fn page(sheet: &mut Sheet, (left, y): (f32, f32), moment: &Moment) {
    let loaded = |query: &str| {
        if moment.asked.iter().any(|asked| asked == query) {
            Was::Loaded
        } else {
            Was::Kept
        }
    };
    let page = loaded("the list");
    bar(sheet, (left, y), 446.0, page);
    // What was read for what is around it, unless it was asked for itself.
    let within = |around: Was, query: &str| match loaded(query) {
        Was::Kept if around != Was::Kept => Was::Drawn,
        was => was,
    };
    let mut x = left;
    bar(sheet, (x, y + 21.0), ALONE, loaded("how many are done"));
    x += ALONE + 3.0;
    for Task { id, steps, .. } in &moment.now.tasks {
        let task = within(page, &format!("task {id}"));
        let w = ALONE.max(count(steps.len()) * 13.0 - 3.0);
        bar(sheet, (x, y + 21.0), w, task);
        for (nth, step) in steps.iter().enumerate() {
            let was = within(task, &format!("step {}", step.id));
            bar(sheet, (x + count(nth) * 13.0, y + 42.0), 10.0, was);
        }
        x += w + 3.0;
    }
    bar(sheet, (x, y + 21.0), ALONE, loaded("the price"));
}

/// How wide a part is that has no others in it.
const ALONE: f32 = 27.0;

fn bar(sheet: &mut Sheet, (x, y): (f32, f32), w: f32, was: Was) {
    let h = 17.0;
    match was {
        Was::Kept => sheet.rect(x, y, w, h, Ink::Faint),
        Was::Loaded => sheet.rect(x, y, w, h, Ink::Changed),
        Was::Drawn => {
            sheet.rect(x, y, w, h, Ink::Changed);
            sheet.rect(x + 2.5, y + 2.5, w - 5.0, h - 5.0, Ink::Ground);
        }
    }
}
