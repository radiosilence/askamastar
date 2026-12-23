//! What a press comes to: who is asked and told of it, and which parts are loaded.

use super::{DOT, count, slip};
use crate::scene::{Moment, Press, Ticket};
use crate::sheet::{Ink, Paper, Sheet, Side, width};

/// Where the line of each of those who take part is: a window on the pass, one on the grill, the server and the
/// database.
const PASS: f32 = 100.0;
const GRILL: f32 = 294.0;
const SERVER: f32 = 524.0;
const DATABASE: f32 = 746.0;

/// An element that is sent comes from the server's line.
const COMES: &str = "@media (prefers-reduced-motion:no-preference){.go{animation:go .9s steps(18) 1.4s backwards}.go .r{animation:none}.go.b{--from:214px}.go.a{--from:404px}@keyframes go{from{transform:translateX(var(--from))}}}";

/// From a press to every window that shows what it changed.
pub fn round(press: &Press) -> Sheet {
    let mut sheet = Sheet::new(840.0, 596.0);
    sheet.style(COMES);
    for (x, name) in [
        (PASS, "pass"),
        (GRILL, "grill"),
        (SERVER, "server"),
        (DATABASE, "database"),
    ] {
        takes_part(&mut sheet, x, name);
    }
    sheet.rail(0.0, 8.0, 840.0);

    asks(&mut sheet, (PASS, SERVER), 134.0, "POST /dishes/2/stage");
    asks(&mut sheet, (SERVER, DATABASE), 176.0, "write");
    let changed = ("changed([Dish(2)])", Ink::Red);
    server_does(&mut sheet, 200.0, changed, "who follows it?");
    let mut y = 312.0;
    for asked in &press.asked {
        asks(&mut sheet, (SERVER, DATABASE), y, asked);
        y += 42.0;
    }
    y -= 20.0;
    let compare = ("draw it, compare", Ink::Black);
    server_does(&mut sheet, y, compare, "it with each page");
    y += 100.0;
    for (sent, to, class) in [(&press.pass, PASS, "a"), (&press.grill, GRILL, "b")] {
        for id in sent {
            sends(&mut sheet, (to, y), class, id);
            y += 54.0;
        }
    }
    sheet
}

/// A name on a ticket, and the line that hangs from it.
fn takes_part(sheet: &mut Sheet, x: f32, name: &str) {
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

/// An arrow to the right, with what is asked over it.
fn asks(sheet: &mut Sheet, (from, to): (f32, f32), y: f32, what: &str) {
    sheet.line(&[(from, y), (to - 8.0, y)], 3.0, Ink::White);
    sheet.arrow((to - 2.0, y), Side::Right, Ink::White);
    let middle = f32::midpoint(from, to);
    let w = width(what, DOT) + 12.0;
    sheet.rect(middle - w / 2.0, y - 32.0, w, 26.0, Ink::Black);
    sheet.text_mid(middle, y - 28.0, DOT, Ink::White, what);
}

fn server_does(sheet: &mut Sheet, y: f32, (first, ink): (&str, Ink), second: &str) {
    slip(sheet, (SERVER - 142.0, y), (284.0, 66.0));
    sheet.text_mid(SERVER, y + 12.0, DOT, ink, first);
    sheet.text_mid(SERVER, y + 38.0, DOT, Ink::Black, second);
}

/// The element `id` on its way from the server to the window at `x`.
fn sends(sheet: &mut Sheet, (x, y): (f32, f32), class: &str, id: &str) {
    let element = format!("<div id=\"{id}\">");
    let middle = y + 20.0;
    sheet.line(&[(SERVER, middle), (x + 10.0, middle)], 3.0, Ink::Red);
    sheet.group(&format!("class=\"go {class}\""), |sheet| {
        let w = width(&element, 2.0) + 16.0;
        slip(sheet, (x + 14.0, y), (w, 40.0));
        sheet.text(x + 22.0, y + 13.0, 2.0, Ink::Red, &element);
    });
    sheet.arrow((x + 2.0, middle), Side::Left, Ink::Red);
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
        sheet.text(14.0, y, DOT, Ink::White, press);
        sheet.text(14.0, y + 25.0, DOT, Ink::White, on);
        for (nth, asked) in moment.asked.iter().enumerate() {
            sheet.text(636.0, y + count(nth) * 25.0, DOT, Ink::White, asked);
        }
        page(&mut sheet, (166.0, y), moment);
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

/// The parts of the page as bars, each under what it is in: the page, its stations and tickets, and what is on those.
fn page(sheet: &mut Sheet, (left, y): (f32, f32), moment: &Moment) {
    let loaded = |query: &str| {
        if moment.asked.iter().any(|asked| asked == query) {
            Was::Loaded
        } else {
            Was::Kept
        }
    };
    bar(sheet, (left, y), 446.0, loaded("open tickets"));
    let mut x = left;
    for station in ["grill", "fryer", "larder", "pastry"] {
        let was = loaded(&format!("{station} count"));
        bar(sheet, (x, y + 21.0), 21.0, was);
        x += 24.0;
    }
    for ticket in &moment.now.tickets {
        let whole = loaded(&format!("ticket {}", ticket.id));
        let queries = queries(ticket);
        let w = count(queries.len()) * 12.0;
        bar(sheet, (x, y + 21.0), w - 3.0, whole);
        for query in &queries {
            let was = match loaded(query) {
                Was::Kept if whole == Was::Loaded => Was::Drawn,
                was => was,
            };
            bar(sheet, (x, y + 42.0), 9.5, was);
            x += 12.0;
        }
    }
}

/// What each part of a ticket asks when it is loaded alone. How long it has waited is in none of the presses.
fn queries(ticket: &Ticket) -> Vec<String> {
    let mut queries = vec!["waited".to_owned()];
    queries.extend(ticket.dishes.iter().map(|dish| format!("dish {}", dish.id)));
    queries.push(format!("tally {}", ticket.id));
    queries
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
