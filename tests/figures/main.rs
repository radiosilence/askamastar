//! The figures of the README and of the docs. They are drawn here, from a run of the kitchen example, and each is a file
//! in `docs/` so that it can be shown where nothing can be run.
//!
//! `mise run figures` writes those files, and what each says to somebody who cannot see it into the pages that show it.

#[path = "../client/mod.rs"]
mod client;
#[path = "../../examples/kitchen/main.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod example;
mod logo;
mod mechanism;
#[path = "../client/kitchen.rs"]
#[expect(dead_code, reason = "`tests/kitchen.rs` asks how long it took")]
mod open;
mod scene;
#[path = "../client/sent.rs"]
mod sent;
mod service;
mod sheet;
mod tickets;

use std::fs::{read_to_string, write};

use scene::{Moment, Press};
use sheet::{Sheet, escaped};

/// The pages that show them.
const PAGES: [&str; 4] = [
    "README.md",
    "docs/how-it-works.md",
    "docs/reference.md",
    "docs/tutorial.md",
];

const AT: &str = "https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/";

/// The logo in a browser's tab.
const ICON: &str = "site/assets/icon.svg";

struct Figure {
    name: &'static str,
    /// What is in it, for somebody who cannot see it.
    says: String,
    file: String,
    /// The same for a window that is too narrow for the letters in it.
    narrow: Option<String>,
}

impl Figure {
    fn new(name: &'static str, sheet: Sheet, says: impl Into<String>) -> Self {
        let says = says.into();
        let file = sheet.file(&says);
        Self {
            name,
            says,
            file,
            narrow: None,
        }
    }

    /// Where each of its files is, and what is in it.
    fn files(&self) -> Vec<(String, &str)> {
        let narrow = self.narrow.as_deref();
        let narrow = narrow.map(|file| (format!("docs/{}-narrow.svg", self.name), file));
        let wide = (format!("docs/{}.svg", self.name), &*self.file);
        [wide].into_iter().chain(narrow).collect()
    }

    /// As it is shown in a page.
    fn shown(&self) -> String {
        let (name, says) = (self.name, escaped(&self.says));
        let wide = format!("<img alt=\"{says}\" src=\"{AT}{name}.svg\">");
        if self.narrow.is_none() {
            return wide;
        }
        let narrow =
            format!("<source media=\"(max-width: 40rem)\" srcset=\"{AT}{name}-narrow.svg\">");
        format!("<picture>\n{narrow}\n{wide}\n</picture>")
    }
}

/// `a`, `b` and `c`.
fn and(all: &[String]) -> String {
    match all {
        [] => "nothing".to_owned(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// `says`, and what is in the margin of the picture.
fn picture(name: &'static str, moment: &Moment, says: &str) -> Figure {
    let (asked, sent) = (and(&moment.asked), and(&moment.sent));
    let says = format!("{says} In the margin, asked: {asked}. Sent: {sent}.");
    let narrow = tickets::picture(moment, &tickets::NARROW).file(&says);
    Figure {
        narrow: Some(narrow),
        ..Figure::new(name, tickets::picture(moment, &tickets::WIDE), says)
    }
}

async fn figures() -> Vec<Figure> {
    let story = service::story().await;
    let story = story.as_slice().try_into().unwrap();
    let mut figures = vec![Figure {
        name: "logo",
        says: logo::SAYS.to_owned(),
        file: logo::logo(),
        narrow: None,
    }];
    figures.extend(of_the_readme(story, &service::orders().await));
    figures.extend(of_the_docs(
        story,
        &service::press().await,
        &service::difference().await,
    ));
    figures
}

fn of_the_readme(
    [up, start, cancel, ready, serve, again]: &[Moment; 6],
    orders: &[(usize, Vec<String>)],
) -> Vec<Figure> {
    vec![
        Figure::new(
            "cover",
            tickets::cover(orders),
            "askamastar, a letter on each of ten kitchen tickets that hang from a steel rail. One of them is printed in \
             red.",
        ),
        picture(
            "table-nine-1",
            up,
            "An empty rail with one ticket on it, all in red: table 9, a ribeye and an apple tart, 0 of 2 ready. Under \
             it the grill has the ribeye on its list and the pastry the tart, and beside them is a spike with nothing \
             on it.",
        ),
        picture(
            "table-nine-2",
            start,
            "Six tickets on the rail. On table nine's, and on the grill's list, the word cooking is in red under the \
             ribeye. All the rest is in black.",
        ),
        picture(
            "table-nine-3",
            cancel,
            "The same rail. The apple tart is struck out in red on table nine's ticket and on the pastry's list, and \
             the ticket says 0 of 1 ready.",
        ),
        picture(
            "table-nine-4",
            ready,
            "The same rail. Table nine's ticket has only the ribeye, and under it, in red, ready, and 1 of 1 ready. It \
             is struck out on the grill's list.",
        ),
        picture(
            "table-nine-5",
            serve,
            "The same rail. Where table nine's ticket hung there is only its shape, in red. The ticket is on the \
             spike. The other five have not moved.",
        ),
        picture(
            "table-nine-6",
            again,
            "The same rail, empty where the first ticket hung. At the other end is a new one in red: table 9, an apple \
             tart, 0 of 1 ready. The old one is still on the spike.",
        ),
    ]
}

fn of_the_docs(
    [_, start, cancel, ready, serve, again]: &[Moment; 6],
    press: &Press,
    difference: &Moment,
) -> Vec<Figure> {
    let presses = [
        ("Start", "dish 2", start),
        ("Cancel", "dish 3", cancel),
        ("Ready", "dish 2", ready),
        ("Serve", "ticket 1", serve),
        ("Take", "an order", again),
    ];
    let costs = presses.map(|(press, on, moment)| format!("{press} {on}: {}.", and(&moment.asked)));
    vec![
        Figure::new(
            "one-drawing",
            mechanism::one_drawing(),
            "A browser asking for an address, a link that is pressed and a change to what the page shows all lead to \
             load, which reads what is shown, and then to the view, which draws it. The first is answered with the \
             page, the second with the page in place of the one shown, and the third with what differs.",
        ),
        Figure::new(
            "tree",
            mechanism::tree(&start.before),
            "The kitchen's pass as papers inside one another. The page is the widest. In it are four stations and six \
             tickets, and in the first ticket are how long it has waited, two dishes and a tally, each with what it \
             follows. Below is the page's markup as one line of text, where dish 2 is a stretch of it, and new markup \
             for that dish takes the stretch's place.",
        ),
        Figure::new(
            "round",
            mechanism::round(press),
            "A window on the pass posts that dish 2 is cooking. The server writes that to the database, says that \
             Dish(2) changed and finds who follows it: two windows, one on the pass and one on the grill. For each it \
             reads dish 2, draws it, compares it with what is on the page and sends the one element.",
        ),
        Figure::new(
            "presses",
            mechanism::presses(&presses),
            format!(
                "Five presses on the pass, each with the parts of the page that it loads, in red, and what it asks of \
                 the database. {} Every other part is as it was.",
                costs.join(" ")
            ),
        ),
        Figure::new(
            "moments",
            mechanism::moments(),
            "Three timelines of a part being read and drawn. A change told before the reading began is in what was \
             read, so there is nothing to do. One told meanwhile may have come too late, so the part is read again. \
             One told since is not in it, so the part is read again.",
        ),
        Figure::new(
            "compare",
            mechanism::compare(difference),
            "Two listings of the tickets, as they are on the page and as they are drawn now. Ticket 1 is gone and is \
             removed. Ticket 4 is the same text and is passed over. In dish 9, on ticket 8, the button differs, which \
             has no id, so dish 9 is sent. Ticket 22 is new and is sent.",
        ),
    ]
}

/// What `page` is with each figure shown as it now says it is.
fn with(page: &str, figures: &[Figure]) -> String {
    let mut page = page.to_owned();
    for figure in figures {
        let src = format!("\" src=\"{AT}{}.svg\">", figure.name);
        if let Some(end) = page.find(&src) {
            let start = page[..end].rfind("<img alt=\"").unwrap();
            let end = end + src.len();
            // All of the `<picture>`, if it is in one.
            let start = page[..start]
                .rfind("\n\n")
                .map_or(start, |blank| blank + 2);
            let end = page[end..]
                .find("\n\n")
                .map_or(end, |blank| end + blank);
            page.replace_range(start..end, &figure.shown());
        }
    }
    page
}

#[tokio::test(start_paused = true)]
async fn the_figures_are_what_is_drawn_now() {
    let figures = figures().await;
    if std::env::var_os("WRITE_FIGURES").is_some() {
        for (path, file) in figures.iter().flat_map(Figure::files) {
            write(path, file).unwrap();
        }
        write(ICON, logo::icon()).unwrap();
        for page in PAGES {
            write(page, with(&read_to_string(page).unwrap(), &figures)).unwrap();
        }
        return;
    }
    for (path, file) in figures.iter().flat_map(Figure::files) {
        let is_same = read_to_string(&path).is_ok_and(|is| is == file);
        assert!(
            is_same,
            "{path} is out of date: `mise run figures` writes it"
        );
    }
    assert_eq!(read_to_string(ICON).unwrap(), logo::icon());
    for page in PAGES {
        let is_same =
            with(&read_to_string(page).unwrap(), &figures) == read_to_string(page).unwrap();
        assert!(
            is_same,
            "{page} says something else of a figure: `mise run figures` writes it"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn each_figure_is_shown_and_there_is_no_other() {
    let pages = PAGES.map(|page| read_to_string(page).unwrap()).concat();
    let figures = figures().await;
    for figure in &figures {
        assert!(
            pages.contains(&figure.shown()),
            "{} is not shown",
            figure.name
        );
    }
    let shown = pages.matches("<img ").count();
    let known = figures
        .iter()
        .map(|figure| pages.matches(&figure.shown()).count());
    assert_eq!(
        shown,
        known.sum::<usize>(),
        "an image that is not drawn here"
    );
    let files = std::fs::read_dir("docs").unwrap();
    let files =
        files.filter(|file| file.as_ref().unwrap().path().extension() == Some("svg".as_ref()));
    assert_eq!(
        files.count(),
        figures.iter().flat_map(Figure::files).count(),
        "a figure that is not drawn here"
    );
}
