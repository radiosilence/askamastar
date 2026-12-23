//! How a page is made: loaded and drawn one way, of parts that are written into one another.

use super::{DOT, count, slip};
use crate::example::list::Task;
use crate::scene::Scene;
use crate::sheet::{Ink, STEP, Sheet, Side, n, width};

/// Whatever asks for a page, it is loaded and drawn one way.
pub fn one_drawing() -> Sheet {
    let mut sheet = Sheet::new(840.0, 420.0);
    let rows = [
        (
            72.0,
            ["a browser asks", "for the address"],
            ["the page", ""],
        ),
        (
            210.0,
            ["a link to it", "is pressed"],
            ["the page,", "in place"],
        ),
        (348.0, ["what it shows", "has changed"], ["what", "differs"]),
    ];
    for (y, cause, answer) in rows {
        let is_change = answer == ["what", "differs"];
        let ink = if is_change { Ink::Changed } else { Ink::Plain };
        sheet.text(16.0, y - 22.0, DOT, Ink::Plain, cause[0]);
        sheet.text(16.0, y + 3.0, DOT, Ink::Plain, cause[1]);
        sheet.line(&[(246.0, y), (306.0, y)], 3.0, ink);
        sheet.arrow((314.0, y), Side::Right, ink);
        sheet.line(&[(526.0, y), (572.0, y)], 3.0, ink);
        sheet.arrow((580.0, y), Side::Right, ink);
        if is_change {
            slip(&mut sheet, (594.0, y - 12.0), (78.0, 24.0));
            sheet.rect(604.0, y - 3.0, 49.0, 6.0, Ink::Changed);
        } else {
            small_page(&mut sheet, (594.0, y - 50.0));
        }
        let up = if answer[1].is_empty() { 8.0 } else { 22.0 };
        sheet.text(692.0, y - up, DOT, Ink::Plain, answer[0]);
        sheet.text(692.0, y + 3.0, DOT, Ink::Plain, answer[1]);
    }
    sheet.card((322.0, 24.0), (196.0, 376.0), |sheet| {
        sheet.text_mid(98.0, 70.0, DOT * 2.0, Ink::Strong, "load");
        sheet.text_mid(98.0, 116.0, DOT, Ink::Plain, "reads what");
        sheet.text_mid(98.0, 140.0, DOT, Ink::Plain, "is shown");
        sheet.rule(16.0, 184.0, 164.0, Ink::Rule);
        sheet.text_mid(98.0, 212.0, DOT * 2.0, Ink::Strong, "view");
        sheet.text_mid(98.0, 258.0, DOT, Ink::Plain, "draws it");
    });
    sheet
}

/// A page whose words are too small to read.
fn small_page(sheet: &mut Sheet, at: (f32, f32)) {
    sheet.card(at, (78.0, 100.0), |sheet| {
        sheet.rect(10.0, 12.0, 9.0 * 1.3, 14.0, Ink::Faint);
        for (nth, w) in [26.0, 38.0, 30.0, 44.0].into_iter().enumerate() {
            let y = 37.0 + count(nth) * 15.0;
            sheet.rect(10.0, y, w * 1.3, 6.0, Ink::Faint);
        }
    });
}

/// The parts of the list over the text that they were written into.
pub fn tree(scene: &Scene) -> Sheet {
    let mut sheet = Sheet::new(840.0, 470.0);
    on_top(&mut sheet, (14.0, 14.0), 812.0, "the page", "List");
    let (before, after) = scene.tasks.split_at(2);
    let (first, others) = after.split_first().unwrap();
    let name = |task: &Task| format!("task {}", task.id);

    let mut x = 14.0;
    for name in ["how many".to_owned()]
        .into_iter()
        .chain(before.iter().map(name))
    {
        x = on_its_side(&mut sheet, x, &name);
    }
    let w = 348.0;
    on_top(
        &mut sheet,
        (x, 66.0),
        w,
        &name(first),
        &format!("Task({})", first.id),
    );
    in_a_task(&mut sheet, x, first);
    in_the_text(&mut sheet, x + 116.0, first.steps[1].id);
    x += w + 4.0;
    for name in others.iter().map(name).chain(["the price".to_owned()]) {
        x = on_its_side(&mut sheet, x, &name);
    }
    sheet
}

/// A part with others in it: its name, and what it follows.
fn on_top(sheet: &mut Sheet, (x, y): (f32, f32), w: f32, name: &str, follows: &str) {
    slip(sheet, (x, y), (w, 48.0));
    sheet.text(x + 12.0, y + 16.0, DOT, Ink::Plain, name);
    sheet.text_end(x + w - 12.0, y + 16.0, DOT, Ink::Plain, follows);
}

/// A part that has no room for its name but on its side, and where the next one goes.
fn on_its_side(sheet: &mut Sheet, x: f32, name: &str) -> f32 {
    let w = 34.0;
    slip(sheet, (x, 66.0), (w, 140.0));
    let turn = format!(
        "transform=\"translate({} 198) rotate(-90)\"",
        n(x + w / 2.0 - 8.4)
    );
    sheet.group(&turn, |sheet| sheet.text(0.0, 0.0, DOT, Ink::Plain, name));
    x + w + 4.0
}

/// The steps of a task, the second of them changed.
fn in_a_task(sheet: &mut Sheet, left: f32, task: &Task) {
    for (nth, step) in task.steps.iter().enumerate() {
        let ink = if nth == 1 { Ink::Changed } else { Ink::Plain };
        let x = left + count(nth) * 116.0;
        slip(
            sheet,
            (x, 118.0),
            (if nth == 2 { 116.0 } else { 112.0 }, 88.0),
        );
        let (name, follows) = (format!("step {}", step.id), format!("Step({})", step.id));
        sheet.text_mid(x + 57.0, 136.0, DOT, ink, &name);
        sheet.text_mid(x + 57.0, 172.0, 2.2, ink, &follows);
    }
}

/// Where in the text of the page the step was written that is `left` above it, and what takes its place.
fn in_the_text(sheet: &mut Sheet, left: f32, step: u32) {
    let before = "…</li>";
    let written = |is: bool| format!("<li id=\"step-{step}\">…=\"{is}\"…</li>");
    let after = format!("<li id=\"step-{}\">…", step + 1);
    let was = written(false);
    let from = 34.0 + count(before.chars().count()) * STEP * DOT;
    let long = width(&was, DOT) + 8.0;
    let to = from + long + 4.0;
    for (part, text) in [(left, from - 4.0), (left + 112.0, to - 3.0)] {
        let edge = [(part, 210.0), (part, 232.0), (text, 262.0), (text, 286.0)];
        sheet.line(&edge, 3.0, Ink::Changed);
    }
    slip(sheet, (14.0, 286.0), (812.0, 52.0));
    sheet.text(24.0, 303.0, DOT, Ink::Plain, before);
    sheet.rect(from - 5.5, 286.0, long + 6.0, 52.0, Ink::Changed);
    sheet.text(from, 303.0, DOT, Ink::Ground, &was);
    sheet.text(to + 6.0, 303.0, DOT, Ink::Plain, &after);

    let middle = f32::midpoint(from, to) - 4.0;
    sheet.line(&[(middle, 390.0), (middle, 356.0)], 3.0, Ink::Changed);
    sheet.arrow((middle, 346.0), Side::Up, Ink::Changed);
    slip(sheet, (from - 5.5, 396.0), (long + 6.0, 52.0));
    sheet.text(from, 413.0, DOT, Ink::Changed, &written(true));
}
