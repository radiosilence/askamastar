//! The pictures of the README: the cover, and one for each thing that happens to table nine.

use crate::scene::{Dish, Moment, Station, Ticket};
use crate::sheet::{Ink, Paper, Sheet, width};

/// From one dot to the next, in what is there to be read.
const DOT: f32 = 2.6;
const LINE: f32 = 24.0;
/// From one dish to the next.
const DISH: f32 = 54.0;

const TICKET: f32 = 210.0;
const MARGIN: f32 = 13.0;

/// As they were put up, each by hand.
const TILTS: [f32; 10] = [-0.8, 1.1, -0.5, 0.7, -1.2, 0.4, 0.9, -0.7, 1.3, -0.4];

/// Black, unless it is not as it was.
fn ink(is_same: bool) -> Ink {
    if is_same { Ink::Black } else { Ink::Red }
}

fn count(of: usize) -> f32 {
    f32::from(u16::try_from(of).unwrap())
}

/// A dish as it is printed, over two lines, the second of which is empty until somebody starts it.
fn dish(
    sheet: &mut Sheet,
    (x, y): (f32, f32),
    name: &str,
    dish: &Dish,
    was: Option<&Dish>,
    indent: f32,
) {
    sheet.text(x, y, DOT, ink(was.is_some()), name);
    if dish.stage != "waiting" {
        let is_same = was.is_some_and(|was| was.stage == dish.stage);
        let stage = dish.stage.to_uppercase();
        sheet.text(x + indent, y + 22.0, DOT, ink(is_same), &stage);
    }
}

/// Where something was that has gone.
fn gone(sheet: &mut Sheet, (x, y): (f32, f32), w: f32, name: &str) {
    sheet.rect(x - 5.0, y - 5.0, w + 10.0, 28.0, Ink::Red);
    sheet.text(x, y, DOT, Ink::White, name);
}

const HEAD: f32 = 118.0;

fn height(dishes: usize) -> f32 {
    HEAD + count(dishes) * DISH + 42.0
}

/// A ticket on the rail, and what of it is not as it was.
fn ticket(sheet: &mut Sheet, x: f32, now: &Ticket, was: Option<&Ticket>) {
    let dishes = was.map_or(&now.dishes, |was| &was.dishes);
    let paper = Paper {
        at: (x, 34.0),
        size: (TICKET, height(dishes.len())),
        tilt: TILTS[now.nth],
        ink: Ink::White,
        attributes: "",
    };
    let is_same = ink(was.is_some());
    sheet.paper(paper, |sheet| {
        let end = TICKET - MARGIN;
        sheet.text(MARGIN, 32.0, DOT, is_same, "TABLE");
        sheet.text(MARGIN, 56.0, DOT * 2.0, is_same, &now.table.to_string());
        sheet.text_end(end, 74.0, DOT, is_same, &format!("{} MIN", now.minutes));
        sheet.rule(MARGIN, 104.0, end - MARGIN, DOT, is_same);
        let mut y = HEAD;
        for was_dish in dishes {
            let name = was_dish.name.to_uppercase();
            match now.dishes.iter().find(|dish| dish.id == was_dish.id) {
                Some(now) => dish(sheet, (MARGIN, y), &name, now, was.map(|_| was_dish), 0.0),
                None => gone(sheet, (MARGIN, y), end - MARGIN, &name),
            }
            y += DISH;
        }
        sheet.rule(MARGIN, y - 6.0, end - MARGIN, DOT, is_same);
        let tally = |ticket: &Ticket| format!("{} OF {} READY", ticket.ready, ticket.dishes.len());
        let is_same = was.is_some_and(|was| tally(was) == tally(now));
        sheet.text(MARGIN, y + 7.0, DOT, ink(is_same), &tally(now));
    });
}

/// Where a ticket was that has been taken down.
fn space(sheet: &mut Sheet, x: f32, was: &Ticket) {
    let paper = Paper {
        at: (x, 34.0),
        size: (TICKET, height(was.dishes.len())),
        tilt: TILTS[was.nth],
        ink: Ink::Red,
        attributes: "",
    };
    sheet.paper(paper, |_| {});
}

const SLIP: f32 = 227.0;

/// What a station has to cook, as it is on its own page.
fn station(sheet: &mut Sheet, (x, h): (f32, f32), tilt: f32, now: &Station, was: Option<&Station>) {
    let paper = Paper {
        at: (x, 394.0),
        size: (SLIP, h),
        tilt,
        ink: Ink::White,
        attributes: "",
    };
    sheet.paper(paper, |sheet| {
        let end = SLIP - MARGIN;
        let is_same = was.is_some_and(|was| was.dishes.len() == now.dishes.len());
        sheet.text(MARGIN, 28.0, DOT, Ink::Black, &now.name.to_uppercase());
        let on = now.dishes.len().to_string();
        sheet.text_end(end, 28.0, DOT, ink(is_same), &on);
        sheet.rule(MARGIN, 54.0, end - MARGIN, DOT, Ink::Black);
        let mut dishes = was.map_or_else(Vec::new, |was| was.dishes.clone());
        let new = now
            .dishes
            .iter()
            .filter(|now| dishes.iter().all(|was| was.id != now.id));
        let new: Vec<_> = new.cloned().collect();
        dishes.extend(new);
        let mut y = 68.0;
        for each in dishes {
            let name = format!("{} {}", each.table, each.name.to_uppercase());
            let was = was.and_then(|was| was.dishes.iter().find(|dish| dish.id == each.id));
            match now.dishes.iter().find(|dish| dish.id == each.id) {
                Some(now) => dish(sheet, (MARGIN, y), &name, now, was, 2.0 * 6.0 * DOT),
                None => gone(sheet, (MARGIN, y), end - MARGIN, &name),
            }
            y += DISH;
        }
    });
}

/// The spike from its point down, and what is on it.
fn spike(sheet: &mut Sheet, (x, y): (f32, f32), served: &[Ticket], was: &[Ticket]) {
    let needle = |sheet: &mut Sheet, to: f32| {
        sheet.shape(
            &[
                (x - 2.0, to),
                (x - 2.0, y + 16.0),
                (x, y),
                (x + 2.0, y + 16.0),
                (x + 2.0, to),
            ],
            Ink::White,
        );
    };
    needle(sheet, y + 216.0);
    for ticket in served {
        let is_same = ink(was.contains(ticket));
        let paper = Paper {
            at: (x - 34.0, y + 66.0),
            size: (68.0, 112.0),
            tilt: 5.0,
            ink: Ink::White,
            attributes: "",
        };
        sheet.paper(paper, |sheet| {
            sheet.text(8.0, 32.0, 1.8, is_same, "TABLE");
            sheet.text(8.0, 50.0, 4.4, is_same, &ticket.table.to_string());
            sheet.rule(8.0, 90.0, 52.0, 1.8, is_same);
        });
        sheet.rect(x - 3.5, y + 64.0, 7.0, 22.0, Ink::Black);
        needle(sheet, y + 84.0);
    }
    sheet.rect(x - 32.0, y + 214.0, 64.0, 7.0, Ink::White);
}

/// What the machine says of it, on paper that has no end, from a corner to the edge of the picture.
fn printout(sheet: &mut Sheet, (x, y): (f32, f32), edge: f32, moment: &Moment) {
    sheet.rect(x, y, edge - x + 28.0, 300.0, Ink::White);
    for hole in 0..12 {
        let at = y + 14.0 + count(hole) * 20.0;
        sheet.raw(&format!(
            "<circle cx=\"{}\" cy=\"{at}\" r=\"4\"/>",
            x + 11.0
        ));
    }
    let (x, mut y) = (x + 30.0, y + 14.0);
    for (title, lines, ink) in [
        ("ASKED", &moment.asked, Ink::Black),
        ("SENT", &moment.sent, Ink::Red),
    ] {
        sheet.text(x, y, DOT, Ink::Black, title);
        let from = x + width(title, DOT) + 12.0;
        sheet.rule(from, y + 7.8, edge - 18.0 - from, DOT, Ink::Black);
        y += LINE + 2.0;
        for line in lines {
            sheet.text(x, y, DOT, ink, line);
            y += LINE;
        }
        y += 6.0;
    }
}

/// Where things are in a picture, by the room that there is for it.
pub struct Layout {
    size: (f32, f32),
    first: f32,
    /// The others hang over one another, each this much further along than the one before it.
    second: f32,
    step: f32,
    stations: [f32; 2],
    station_height: f32,
    /// To the end of the rail that the stations are on.
    rail: f32,
    spike: (f32, f32),
    printout: (f32, f32),
}

/// As the README has it, with all that is under the tickets side by side.
pub const WIDE: Layout = Layout {
    size: (840.0, 632.0),
    first: 18.0,
    second: 252.0,
    step: 66.0,
    stations: [14.0, 252.0],
    station_height: 260.0,
    rail: 490.0,
    spike: (528.0, 386.0),
    printout: (568.0, 384.0),
};

/// For a phone, where the spike and the printout stand under the stations.
pub const NARROW: Layout = Layout {
    size: (480.0, 952.0),
    first: 14.0,
    second: 236.0,
    step: 36.0,
    stations: [10.0, 244.0],
    station_height: 290.0,
    rail: 480.0,
    spike: (50.0, 708.0),
    printout: (100.0, 700.0),
};

impl Layout {
    /// Where the `nth` ticket of the evening hangs.
    fn place(&self, nth: usize) -> f32 {
        match nth {
            0 => self.first,
            nth => self.second + count(nth - 1) * self.step,
        }
    }

    /// How far the rail is moved along for a ticket that is new to be seen whole.
    fn along(&self, moment: &Moment) -> f32 {
        let before = &moment.before.tickets;
        let is_new = |now: &&Ticket| before.iter().all(|was| was.id != now.id);
        let new = moment.now.tickets.iter().filter(is_new);
        let ends = new.map(|new| self.place(new.nth) + TICKET + 8.0 - self.size.0);
        ends.fold(0.0, f32::max)
    }
}

/// The kitchen as somebody at the pass sees it, with what has just changed in red, and with it what the change asked of
/// the database and what was sent.
pub fn picture(moment: &Moment, layout: &Layout) -> Sheet {
    let (width, height) = layout.size;
    let mut sheet = Sheet::new(width, height);
    let Moment { before, now, .. } = moment;
    let along = layout.along(moment);
    for was in &before.tickets {
        if now.tickets.iter().all(|ticket| ticket.id != was.id) {
            space(&mut sheet, layout.place(was.nth) - along, was);
        }
    }
    for each in &now.tickets {
        let was = before.tickets.iter().find(|ticket| ticket.id == each.id);
        ticket(&mut sheet, layout.place(each.nth) - along, each, was);
    }
    sheet.rail(0.0, 24.0, width);
    for ((x, tilt), each) in layout
        .stations
        .into_iter()
        .zip([0.4, -0.5])
        .zip(&now.stations)
    {
        let was = before.stations.iter().find(|was| was.name == each.name);
        station(&mut sheet, (x, layout.station_height), tilt, each, was);
    }
    sheet.rail(0.0, 384.0, layout.rail);
    spike(&mut sheet, layout.spike, &now.served, &before.served);
    printout(&mut sheet, layout.printout, width, moment);
    sheet
}

/// Ten tickets put up through an evening, with a letter of the name on each. The orders on them are the example's, and
/// the last of table nine's is the one that is red.
pub fn cover(orders: &[(usize, Vec<String>)]) -> Sheet {
    // How far each is from the one before it, how it hangs, and how much paper was left at the end of it.
    const HANGS: [(f32, f32, f32); 10] = [
        (0.0, -1.6, 34.0),
        (-3.0, 1.2, 8.0),
        (2.0, 2.4, 52.0),
        (3.0, -0.8, 18.0),
        (-2.0, -2.6, 40.0),
        (1.0, 1.5, 4.0),
        (4.0, -1.1, 62.0),
        (-3.0, 0.7, 22.0),
        (1.0, 2.8, 44.0),
        (2.0, -1.9, 12.0),
    ];
    let last = orders.iter().rposition(|(table, _)| *table == 9);
    let mut sheet = Sheet::new(840.0, 300.0);
    for (nth, ((letter, (table, dishes)), (off, tilt, more))) in
        "ASKAMASTAR".chars().zip(orders).zip(HANGS).enumerate()
    {
        let ink = ink(Some(nth) != last);
        let paper = Paper {
            at: (16.0 + count(nth) * 80.9 + off, 34.0),
            size: (79.0, 150.0 + count(dishes.len()) * 12.0 + more),
            tilt,
            ink: Ink::White,
            attributes: "",
        };
        sheet.paper(paper, |sheet| {
            sheet.text(11.0, 34.0, 11.6, ink, &letter.to_string());
            sheet.rule(5.0, 126.0, 69.0, 1.0, ink);
            sheet.text(5.0, 134.0, 1.0, ink, &format!("TABLE {table}"));
            for (row, dish) in dishes.iter().enumerate() {
                sheet.text(
                    5.0,
                    146.0 + count(row) * 11.0,
                    1.0,
                    ink,
                    &dish.to_uppercase(),
                );
            }
        });
    }
    sheet.rail(0.0, 24.0, 840.0);
    sheet
}
