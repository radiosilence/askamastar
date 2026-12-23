//! How a page is made: loaded and drawn one way, of parts that are written into one another.

use super::{DOT, count, slip};
use crate::scene::{Dish, Scene, Ticket};
use crate::sheet::{Ink, Paper, STEP, Sheet, Side, n, width};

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
        let ink = if is_change { Ink::Red } else { Ink::White };
        sheet.text(16.0, y - 22.0, DOT, Ink::White, cause[0]);
        sheet.text(16.0, y + 3.0, DOT, Ink::White, cause[1]);
        sheet.line(&[(246.0, y), (306.0, y)], 3.0, ink);
        sheet.arrow((314.0, y), Side::Right, ink);
        sheet.line(&[(526.0, y), (572.0, y)], 3.0, ink);
        sheet.arrow((580.0, y), Side::Right, ink);
        if is_change {
            sheet.rect(594.0, y - 12.0, 78.0, 24.0, Ink::White);
            sheet.rect(604.0, y - 3.0, 49.0, 6.0, Ink::Red);
        } else {
            small_page(&mut sheet, (594.0, y - 50.0));
        }
        let up = if answer[1].is_empty() { 8.0 } else { 22.0 };
        sheet.text(692.0, y - up, DOT, Ink::White, answer[0]);
        sheet.text(692.0, y + 3.0, DOT, Ink::White, answer[1]);
    }
    let paper = Paper {
        at: (322.0, 24.0),
        size: (196.0, 376.0),
        tilt: 0.0,
        ink: Ink::White,
        attributes: "",
    };
    sheet.paper(paper, |sheet| {
        sheet.text_mid(98.0, 70.0, DOT * 2.0, Ink::Black, "load");
        sheet.text_mid(98.0, 116.0, DOT, Ink::Black, "reads what");
        sheet.text_mid(98.0, 140.0, DOT, Ink::Black, "is shown");
        sheet.rule(16.0, 184.0, 164.0, DOT, Ink::Black);
        sheet.text_mid(98.0, 212.0, DOT * 2.0, Ink::Black, "view");
        sheet.text_mid(98.0, 258.0, DOT, Ink::Black, "draws it");
    });
    sheet
}

/// A page whose words are too small to read.
fn small_page(sheet: &mut Sheet, at: (f32, f32)) {
    let paper = Paper {
        at,
        size: (78.0, 100.0),
        tilt: 0.0,
        ink: Ink::White,
        attributes: "",
    };
    sheet.paper(paper, |sheet| {
        sheet.rect(10.0, 12.0, 9.0 * 1.3, 14.0, Ink::Black);
        for (nth, w) in [26.0, 38.0, 30.0, 44.0].into_iter().enumerate() {
            let y = 37.0 + count(nth) * 15.0;
            sheet.rect(10.0, y, w * 1.3, 6.0, Ink::Black);
        }
    });
}

/// The parts of the pass over the text that they were written into.
pub fn tree(scene: &Scene) -> Sheet {
    let mut sheet = Sheet::new(840.0, 470.0);
    let (first, others) = scene.tickets.split_first().unwrap();
    on_top(&mut sheet, (14.0, 14.0), 812.0, "the page", "Tickets");
    let stations = ["grill", "fryer", "larder", "pastry"];
    for (nth, station) in stations.into_iter().enumerate() {
        on_its_side(&mut sheet, 14.0 + count(nth) * 38.0, 34.0, station);
    }
    for (nth, ticket) in others.iter().enumerate() {
        let name = format!("ticket {}", ticket.id);
        on_its_side(&mut sheet, 640.0 + count(nth) * 37.6, 33.6, &name);
    }
    let (name, follows) = (
        format!("ticket {}", first.id),
        format!("Ticket({})", first.id),
    );
    on_top(&mut sheet, (166.0, 66.0), 470.0, &name, &follows);
    in_a_ticket(&mut sheet, first);
    in_the_text(&mut sheet, &first.dishes[0]);
    sheet
}

/// A part with others in it: its name, and what it follows.
fn on_top(sheet: &mut Sheet, (x, y): (f32, f32), w: f32, name: &str, follows: &str) {
    slip(sheet, (x, y), (w, 48.0));
    sheet.text(x + 12.0, y + 16.0, DOT, Ink::Black, name);
    sheet.text_end(x + w - 12.0, y + 16.0, DOT, Ink::Black, follows);
}

/// A part that has no room for its name but on its side.
fn on_its_side(sheet: &mut Sheet, x: f32, w: f32, name: &str) {
    slip(sheet, (x, 66.0), (w, 140.0));
    let turn = format!(
        "transform=\"translate({} 198) rotate(-90)\"",
        n(x + w / 2.0 - 8.4)
    );
    sheet.group(&turn, |sheet| sheet.text(0.0, 0.0, DOT, Ink::Black, name));
}

/// The parts of one ticket, the first of its dishes in red.
fn in_a_ticket(sheet: &mut Sheet, ticket: &Ticket) {
    let (dish, other, id) = (ticket.dishes[0].id, ticket.dishes[1].id, ticket.id);
    let parts = [
        ("waited".to_owned(), "20 s".to_owned(), Ink::Black),
        (format!("dish {dish}"), format!("Dish({dish})"), Ink::Red),
        (
            format!("dish {other}"),
            format!("Dish({other})"),
            Ink::Black,
        ),
        (format!("tally {id}"), format!("Tally({id})"), Ink::Black),
    ];
    for (nth, (name, follows, ink)) in parts.iter().enumerate() {
        let x = 166.0 + count(nth) * 118.0;
        slip(sheet, (x, 118.0), (116.0, 88.0));
        sheet.text_mid(x + 58.0, 136.0, DOT, *ink, name);
        sheet.text_mid(x + 58.0, 172.0, 2.2, *ink, follows);
    }
}

/// Where in the text of the page `dish` was written, and what takes its place.
fn in_the_text(sheet: &mut Sheet, dish: &Dish) {
    let (before, after) = ("…<ul><li>", "</li><li>…");
    let was = format!("<div id=\"dish-{}\" class=\"waiting\">…", dish.id);
    let now = format!("<div id=\"dish-{}\" class=\"cooking\">…", dish.id);
    let from = 34.0 + count(before.chars().count()) * STEP * DOT;
    let long = width(&was, DOT) + 8.0;
    let to = from + long + 4.0;
    for (part, text) in [(286.0, from - 4.0), (398.0, to - 3.0)] {
        let edge = [(part, 210.0), (part, 232.0), (text, 262.0), (text, 286.0)];
        sheet.line(&edge, 3.0, Ink::Red);
    }
    slip(sheet, (0.0, 286.0), (840.0, 52.0));
    sheet.text(24.0, 303.0, DOT, Ink::Black, before);
    sheet.rect(from - 5.5, 286.0, long + 6.0, 52.0, Ink::Red);
    sheet.text(from, 303.0, DOT, Ink::White, &was);
    sheet.text(to + 6.0, 303.0, DOT, Ink::Black, after);

    let middle = f32::midpoint(from, to) - 4.0;
    sheet.line(&[(middle, 390.0), (middle, 356.0)], 3.0, Ink::Red);
    sheet.arrow((middle, 346.0), Side::Up, Ink::Red);
    slip(sheet, (from - 5.5, 396.0), (long + 6.0, 52.0));
    sheet.text(from, 413.0, DOT, Ink::Red, &now);
}
