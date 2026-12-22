//! The figures of `docs/how-it-works.md`: how a page is made, and what a change to it costs.

use std::fmt::Write as _;

use crate::scene::{Moment, Press, Scene, Ticket};
use crate::sheet::{Ink, Paper, STEP, Sheet, Side, n, width};

const DOT: f32 = 2.4;

fn count(of: usize) -> f32 {
    f32::from(u16::try_from(of).unwrap())
}

/// A paper with nothing torn off it.
fn slip(sheet: &mut Sheet, (x, y): (f32, f32), (w, h): (f32, f32), ink: Ink) {
    sheet.rect(x, y, w, h, ink);
}

/// A small ticket whose words are too small to read, all of them black but the line that is `red`.
fn small(sheet: &mut Sheet, (x, y): (f32, f32), red: Option<usize>) {
    let lines = [9.0, 26.0, 38.0, 30.0, 44.0];
    let paper = Paper {
        at: (x, y),
        size: (78.0, 100.0),
        tilt: 0.0,
        ink: Ink::White,
        attributes: "",
    };
    sheet.paper(paper, |sheet| {
        for (nth, w) in lines.into_iter().enumerate() {
            let ink = if red == Some(nth) {
                Ink::Red
            } else {
                Ink::Black
            };
            let (y, h) = if nth == 0 {
                (12.0, 14.0)
            } else {
                (22.0 + count(nth) * 15.0, 6.0)
            };
            sheet.rect(10.0, y, w * 1.3, h, ink);
        }
    });
}

/// Whatever asks for a page, it is loaded and drawn one way.
pub fn one_drawing() -> Sheet {
    let mut sheet = Sheet::new(840.0, 420.0);
    let rows = [72.0, 210.0, 348.0];
    let causes = [
        ("a browser asks", "for the address"),
        ("a link to it", "is pressed"),
        ("what it shows", "has changed"),
    ];
    let answers = [
        ("the page", ""),
        ("the page,", "in place"),
        ("what", "differs"),
    ];
    let paper = Paper {
        at: (322.0, 24.0),
        size: (196.0, 376.0),
        tilt: 0.0,
        ink: Ink::White,
        attributes: "",
    };
    for (nth, y) in rows.into_iter().enumerate() {
        let ink = if nth == 2 { Ink::Red } else { Ink::White };
        sheet.text(16.0, y - 22.0, DOT, Ink::White, causes[nth].0);
        sheet.text(16.0, y + 3.0, DOT, Ink::White, causes[nth].1);
        sheet.line(&[(246.0, y), (306.0, y)], 3.0, ink);
        sheet.arrow((314.0, y), Side::Right, ink);
        sheet.line(&[(526.0, y), (572.0, y)], 3.0, ink);
        sheet.arrow((580.0, y), Side::Right, ink);
        if nth < 2 {
            small(&mut sheet, (594.0, y - 50.0), None);
        } else {
            sheet.rect(594.0, y - 12.0, 78.0, 24.0, Ink::White);
            sheet.rect(604.0, y - 3.0, 49.0, 6.0, Ink::Red);
        }
        let second = answers[nth].1;
        let up = if second.is_empty() { 8.0 } else { 22.0 };
        sheet.text(692.0, y - up, DOT, Ink::White, answers[nth].0);
        sheet.text(692.0, y + 3.0, DOT, Ink::White, second);
    }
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

/// The parts of the pass over the text that they were written into.
pub fn tree(scene: &Scene) -> Sheet {
    let mut sheet = Sheet::new(840.0, 470.0);
    let (first, others) = scene.tickets.split_first().unwrap();
    slip(&mut sheet, (14.0, 14.0), (812.0, 48.0), Ink::White);
    sheet.text(26.0, 30.0, DOT, Ink::Black, "the page");
    sheet.text_end(814.0, 30.0, DOT, Ink::Black, "Tickets");
    // Those that have no room for their names lie on their sides.
    let mut side = |x: f32, w: f32, name: &str| {
        slip(&mut sheet, (x, 66.0), (w, 140.0), Ink::White);
        let turn = format!(
            "transform=\"translate({} 198) rotate(-90)\"",
            n(x + w / 2.0 - 8.4)
        );
        sheet.group(&turn, |sheet| sheet.text(0.0, 0.0, DOT, Ink::Black, name));
    };
    for (nth, station) in ["grill", "fryer", "larder", "pastry"]
        .into_iter()
        .enumerate()
    {
        side(14.0 + count(nth) * 38.0, 34.0, station);
    }
    for (nth, ticket) in others.iter().enumerate() {
        side(
            640.0 + count(nth) * 37.6,
            33.6,
            &format!("ticket {}", ticket.id),
        );
    }
    slip(&mut sheet, (166.0, 66.0), (470.0, 48.0), Ink::White);
    sheet.text(
        178.0,
        82.0,
        DOT,
        Ink::Black,
        &format!("ticket {}", first.id),
    );
    sheet.text_end(
        624.0,
        82.0,
        DOT,
        Ink::Black,
        &format!("Ticket({})", first.id),
    );
    let (dish, other) = (&first.dishes[0], &first.dishes[1]);
    let parts = [
        ("waited".to_owned(), "20 s".to_owned()),
        (format!("dish {}", dish.id), format!("Dish({})", dish.id)),
        (format!("dish {}", other.id), format!("Dish({})", other.id)),
        (
            format!("tally {}", first.id),
            format!("Tally({})", first.id),
        ),
    ];
    for (nth, (name, follows)) in parts.iter().enumerate() {
        let x = 166.0 + count(nth) * 118.0;
        slip(&mut sheet, (x, 118.0), (116.0, 88.0), Ink::White);
        let ink = if nth == 1 { Ink::Red } else { Ink::Black };
        sheet.text_mid(x + 58.0, 136.0, DOT, ink, name);
        sheet.text_mid(x + 58.0, 172.0, 2.2, ink, follows);
    }
    // Where it was written, and what takes its place.
    let (before, after) = ("…<ul><li>", "</li><li>…");
    let was = format!("<div id=\"dish-{}\" class=\"waiting\">…", dish.id);
    let now = format!("<div id=\"dish-{}\" class=\"cooking\">…", dish.id);
    let from = 34.0 + count(before.chars().count()) * STEP * DOT;
    let long = width(&was, DOT) + 8.0;
    let to = from + long + 4.0;
    sheet.line(
        &[
            (286.0, 210.0),
            (286.0, 232.0),
            (from - 4.0, 262.0),
            (from - 4.0, 286.0),
        ],
        3.0,
        Ink::Red,
    );
    sheet.line(
        &[
            (398.0, 210.0),
            (398.0, 232.0),
            (to - 3.0, 262.0),
            (to - 3.0, 286.0),
        ],
        3.0,
        Ink::Red,
    );
    slip(&mut sheet, (0.0, 286.0), (840.0, 52.0), Ink::White);
    sheet.text(24.0, 303.0, DOT, Ink::Black, before);
    sheet.rect(from - 5.5, 286.0, long + 6.0, 52.0, Ink::Red);
    sheet.text(from, 303.0, DOT, Ink::White, &was);
    sheet.text(to + 6.0, 303.0, DOT, Ink::Black, after);
    let middle = f32::midpoint(from, to) - 4.0;
    sheet.line(&[(middle, 390.0), (middle, 356.0)], 3.0, Ink::Red);
    sheet.arrow((middle, 346.0), Side::Up, Ink::Red);
    slip(
        &mut sheet,
        (from - 5.5, 396.0),
        (long + 6.0, 52.0),
        Ink::White,
    );
    sheet.text(from, 413.0, DOT, Ink::Red, &now);
    sheet
}

/// From a press to every window that shows what it changed.
pub fn round(press: &Press) -> Sheet {
    let mut sheet = Sheet::new(840.0, 596.0);
    sheet.style(
        "@media (prefers-reduced-motion:no-preference){.go{animation:go .9s steps(18) 1.4s backwards}.go .r{animation:none}.go.b{--from:214px}.go.a{--from:404px}@keyframes go{from{transform:translateX(var(--from))}}}",
    );
    let columns = [100.0, 294.0, 524.0, 746.0];
    let names = ["pass", "grill", "server", "database"];
    for (x, name) in columns.into_iter().zip(names) {
        sheet.line(&[(x, 60.0), (x, 640.0)], 2.0, Ink::White);
        let w = width(name, DOT) + 28.0;
        let paper = Paper {
            at: (x - w / 2.0, 18.0),
            size: (w, 62.0),
            tilt: 0.0,
            ink: Ink::White,
            attributes: "",
        };
        sheet.paper(paper, |sheet| sheet.text(14.0, 26.0, DOT, Ink::Black, name));
    }
    sheet.rail(0.0, 8.0, 840.0);
    let [pass, grill, server, database] = columns;
    let to = |sheet: &mut Sheet, from: f32, to: f32, y: f32, ink: Ink, says: &str| {
        let (side, back) = if to > from {
            (Side::Right, -8.0)
        } else {
            (Side::Left, 8.0)
        };
        sheet.line(&[(from, y), (to + back, y)], 3.0, ink);
        sheet.arrow((to + back / 4.0, y), side, ink);
        let middle = f32::midpoint(from, to);
        let w = width(says, DOT) + 12.0;
        sheet.rect(middle - w / 2.0, y - 32.0, w, 26.0, Ink::Black);
        sheet.text_mid(middle, y - 28.0, DOT, Ink::White, says);
    };
    to(
        &mut sheet,
        pass,
        server,
        134.0,
        Ink::White,
        "POST /dishes/2/stage",
    );
    to(&mut sheet, server, database, 176.0, Ink::White, "write");
    let says = |sheet: &mut Sheet, y: f32, first: (&str, Ink), second: &str| {
        slip(sheet, (server - 142.0, y), (284.0, 66.0), Ink::White);
        sheet.text_mid(server, y + 12.0, DOT, first.1, first.0);
        sheet.text_mid(server, y + 38.0, DOT, Ink::Black, second);
    };
    says(
        &mut sheet,
        200.0,
        ("changed([Dish(2)])", Ink::Red),
        "who follows it?",
    );
    let mut y = 312.0;
    for asked in &press.asked {
        to(&mut sheet, server, database, y, Ink::White, asked);
        y += 42.0;
    }
    y -= 20.0;
    says(
        &mut sheet,
        y,
        ("draw it, compare", Ink::Black),
        "it with each page",
    );
    y += 100.0;
    for (sent, at, class) in [(&press.pass, pass, "a"), (&press.grill, grill, "b")] {
        for sent in sent {
            let says = format!("<div id=\"{sent}\">");
            sheet.line(&[(server, y + 20.0), (at + 10.0, y + 20.0)], 3.0, Ink::Red);
            sheet.group(&format!("class=\"go {class}\""), |sheet| {
                slip(
                    sheet,
                    (at + 14.0, y),
                    (width(&says, 2.0) + 16.0, 40.0),
                    Ink::White,
                );
                sheet.text(at + 22.0, y + 13.0, 2.0, Ink::Red, &says);
            });
            sheet.arrow((at + 2.0, y + 20.0), Side::Left, Ink::Red);
            y += 54.0;
        }
    }
    sheet
}

/// What a part was for a press.
#[derive(Clone, Copy, PartialEq)]
enum Was {
    Kept,
    /// From what was read for what is around it.
    Drawn,
    Loaded,
}

fn bar(sheet: &mut Sheet, (x, y): (f32, f32), w: f32, was: Was) {
    let h = 17.0;
    match was {
        Was::Kept => sheet.rect(x, y, w, h, Ink::White),
        Was::Loaded => sheet.rect(x, y, w, h, Ink::Red),
        Was::Drawn => {
            sheet.rect(x, y, w, h, Ink::Red);
            sheet.rect(x + 2.5, y + 2.5, w - 5.0, h - 5.0, Ink::White);
        }
    }
}

/// How wide the parts of a ticket are together: its dishes, how long it has waited and its tally.
fn parts(ticket: &Ticket) -> f32 {
    (count(ticket.dishes.len()) + 2.0) * 12.0
}

/// What each press loads and asks.
pub fn presses(presses: &[(&str, &str, &Moment)]) -> Sheet {
    let mut sheet = Sheet::new(840.0, 640.0);
    let (left, right) = (166.0, 636.0);
    let mut y = 20.0;
    for (press, on, moment) in presses {
        sheet.text(14.0, y, DOT, Ink::White, press);
        sheet.text(14.0, y + 25.0, DOT, Ink::White, on);
        for (nth, asked) in moment.asked.iter().enumerate() {
            sheet.text(right, y + count(nth) * 25.0, DOT, Ink::White, asked);
        }
        let is_asked = |query: &str| moment.asked.iter().any(|asked| asked == query);
        let loaded = |query: &str| {
            if is_asked(query) {
                Was::Loaded
            } else {
                Was::Kept
            }
        };
        bar(&mut sheet, (left, y), 446.0, loaded("open tickets"));
        let mut x = left;
        for station in ["grill", "fryer", "larder", "pastry"] {
            bar(
                &mut sheet,
                (x, y + 21.0),
                21.0,
                loaded(&format!("{station} count")),
            );
            x += 24.0;
        }
        for ticket in &moment.now.tickets {
            let whole = loaded(&format!("ticket {}", ticket.id));
            bar(&mut sheet, (x, y + 21.0), parts(ticket) - 3.0, whole);
            let inside = |query: String| match loaded(&query) {
                Was::Kept if whole == Was::Loaded => Was::Drawn,
                was => was,
            };
            let mut each = vec![inside(String::new())];
            each.extend(
                ticket
                    .dishes
                    .iter()
                    .map(|dish| inside(format!("dish {}", dish.id))),
            );
            each.push(inside(format!("tally {}", ticket.id)));
            for was in each {
                bar(&mut sheet, (x, y + 42.0), 9.5, was);
                x += 12.0;
            }
        }
        y += 82.0_f32.max(count(moment.asked.len()) * 25.0 + 14.0);
        sheet.rule(14.0, y, 812.0, DOT, Ink::White);
        y += 20.0;
    }
    y += 4.0;
    for (was, says) in [
        (Was::Loaded, "loaded"),
        (Was::Drawn, "drawn from what was read for the ticket"),
        (Was::Kept, "as it was"),
    ] {
        bar(&mut sheet, (14.0, y), 21.0, was);
        sheet.text(48.0, y, DOT, Ink::White, says);
        y += 27.0;
    }
    sheet
}

/// Which changes are in what was read.
pub fn moments() -> Sheet {
    let mut sheet = Sheet::new(840.0, 420.0);
    let (began, drawn) = (250.0, 430.0);
    sheet.text_mid(began, 16.0, DOT, Ink::White, "began");
    sheet.text_mid(drawn, 16.0, DOT, Ink::White, "drawn");
    let rows = [
        ("told", "before", 200.0, "it was read:", "nothing to do"),
        (
            "told",
            "meanwhile",
            392.0,
            "it may be too late:",
            "read again",
        ),
        ("told", "since", 490.0, "it was not read:", "read again"),
    ];
    for (nth, (told, when, at, why, so)) in rows.into_iter().enumerate() {
        let y = 96.0 + count(nth) * 120.0;
        sheet.text(14.0, y - 22.0, DOT, Ink::White, told);
        sheet.text(14.0, y + 3.0, DOT, Ink::White, when);
        sheet.line(&[(162.0, y), (536.0, y)], 3.0, Ink::White);
        sheet.rect(began, y - 24.0, drawn - began, 48.0, Ink::White);
        sheet.text(began + 18.0, y - 8.0, DOT, Ink::Black, "reading");
        sheet.line(&[(at, y - 40.0), (at, y + 36.0)], 4.0, Ink::Red);
        sheet.shape(
            &[
                (at - 2.0, y - 42.0),
                (at + 26.0, y - 31.0),
                (at - 2.0, y - 20.0),
            ],
            Ink::Red,
        );
        sheet.text(560.0, y - 22.0, DOT, Ink::White, why);
        if nth == 0 {
            sheet.text(560.0, y + 3.0, DOT, Ink::White, so);
        } else {
            sheet.rect(554.0, y - 1.0, width(so, DOT) + 12.0, 26.0, Ink::White);
            sheet.text(560.0, y + 3.0, DOT, Ink::Red, so);
        }
    }
    sheet
}

/// What a page is sent for the difference between two drawings of it.
pub fn compare(moment: &Moment) -> Sheet {
    let Moment {
        before, now, sent, ..
    } = moment;
    let mut sheet = Sheet::new(840.0, 500.0);
    let (x, y) = ([14.0, 280.0], 34.0);
    for (at, title) in x.into_iter().zip(["on the page", "drawn now"]) {
        let paper = Paper {
            at: (at, y),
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
    sheet.rect(560.0, y, 280.0, 500.0, Ink::White);
    for hole in 0..24 {
        sheet.raw(&format!(
            "<circle cx=\"572\" cy=\"{}\" r=\"4\"/>",
            n(y + 40.0 + count(hole) * 20.0)
        ));
    }
    sheet.text(592.0, y + 30.0, DOT, Ink::Black, "sent");
    sheet.rule(592.0, y + 58.0, 230.0, DOT, Ink::Black);
    let mut row = y + 76.0;
    let mut line = |indent: f32, was: Option<&str>, is: Option<&str>, sent: &str| {
        for (at, text, other, is_gone) in [(x[0], was, is, is.is_none()), (x[1], is, was, false)] {
            let Some(text) = text else { continue };
            let from = at + 14.0 + indent * 2.0 * STEP * DOT;
            if is_gone {
                sheet.rect(from - 5.0, row - 5.0, at + 242.0 - from, 26.0, Ink::Red);
                sheet.text(from, row, DOT, Ink::White, text);
            } else {
                let ink = if other == Some(text) {
                    Ink::Black
                } else {
                    Ink::Red
                };
                sheet.text(from, row, DOT, ink, text);
            }
        }
        sheet.text(592.0, row, DOT, Ink::Red, sent);
        row += 32.0;
    };
    line(0.0, Some("tickets"), Some("tickets"), "");
    let mut all: Vec<&Ticket> = before.tickets.iter().collect();
    all.extend(
        now.tickets
            .iter()
            .filter(|now| before.tickets.iter().all(|was| was.id != now.id)),
    );
    let said = |id: &str| {
        let mut said = String::new();
        for sent in sent {
            if sent == id || sent.strip_prefix("no ") == Some(id) {
                write!(said, "{sent}").unwrap();
            }
        }
        said
    };
    for ticket in all {
        let name = format!("ticket-{}", ticket.id);
        let was = before.tickets.iter().find(|was| was.id == ticket.id);
        let is = now.tickets.iter().find(|is| is.id == ticket.id);
        line(1.0, was.map(|_| &*name), is.map(|_| &*name), &said(&name));
        let (Some(was), Some(is)) = (was, is) else {
            continue;
        };
        for (was, is) in was.dishes.iter().zip(&is.dishes) {
            if was != is {
                let name = format!("dish-{}", is.id);
                line(2.0, Some(&name), Some(&name), &said(&name));
                let button = |stage: &str| if stage == "waiting" { "Start" } else { "Ready" };
                line(3.0, Some(button(&was.stage)), Some(button(&is.stage)), "");
            }
        }
    }
    sheet.rail(0.0, 24.0, 548.0);
    sheet
}
