//! The figures of the README and of the docs. They are drawn here, from a run of the to-do example, and each is a file in
//! `docs/` so that it can be shown where nothing can be run.
//!
//! `mise run figures` writes those files, and what each says to somebody who cannot see it into the pages that show it.

#[path = "../client/mod.rs"]
mod client;
#[path = "../../examples/todo/main.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod example;
mod logo;
mod mechanism;
#[path = "../client/todo.rs"]
#[expect(dead_code, reason = "`tests/todo.rs` asks how long it took")]
mod open;
mod scene;
#[path = "../client/sent.rs"]
mod sent;
mod service;
mod sheet;
mod windows;

use std::fs::{read_to_string, write};

// The example's files name these as an application's do, by `crate`.
use example::{db, firm, list, routes};
use list::Section;
use scene::{Moment, Press};
use service::Done;
use sheet::{Sheet, escaped};
use windows::{NARROW, Picture, WIDE};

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

/// The list in two windows, and what is beside them.
fn picture(name: &'static str, picture: &Picture, says: &str) -> Figure {
    let Moment { asked, sent, .. } = picture.moment;
    let says = format!(
        "{says} Beside them, the queries for each: {}. Sent to each: {}.",
        and(asked),
        and(sent)
    );
    let narrow = windows::picture(picture, &NARROW).file(&says);
    Figure {
        narrow: Some(narrow),
        ..Figure::new(name, windows::picture(picture, &WIDE), says)
    }
}

async fn figures() -> Vec<Figure> {
    let done = service::done().await;
    let mut figures = vec![Figure {
        name: "logo",
        says: logo::SAYS.to_owned(),
        file: logo::logo(),
        narrow: None,
    }];
    figures.extend(of_the_readme(&done));
    figures.extend(of_the_docs(
        &done,
        &service::press().await,
        &service::difference().await,
    ));
    figures
}

fn of_the_readme(done: &Done) -> [Figure; 2] {
    let tick = Picture {
        moment: &done.tick_step,
        section: Section::Before,
        typed: "",
    };
    let add = Picture {
        moment: &done.add,
        section: Section::Kitchen,
        typed: "Measure the so",
    };
    [
        picture(
            "tick",
            &tick,
            "The list, Moving house, open in two windows, Nell's and Idris's. In both of them the doctor has just been \
             ticked, in green, under Give out the new address. All the rest is as it was.",
        ),
        picture(
            "add",
            &add,
            "The same two windows. In both of them Label the boxes is new under The kitchen, in green, and so is that 3 \
             of 12 are done. In Idris's, Measure the so has been typed in the field below it.",
        ),
    ]
}

fn of_the_docs(done: &Done, press: &Press, difference: &Moment) -> [Figure; 6] {
    let presses = [
        ("Tick", "step 2", &done.tick_step),
        ("Tick", "task 7", &done.tick_task),
        ("Rename", "task 7", &done.rename),
        ("Add", "a task", &done.add),
        ("Ask for", "a price", &done.ask_price),
    ];
    let costs = presses.map(|(press, on, moment)| format!("{press} {on}: {}.", and(&moment.asked)));
    [
        Figure::new(
            "one-drawing",
            mechanism::one_drawing(),
            "A browser asking for an address, a link that is pressed and a change to what the page shows all lead to \
             load, which reads what is shown, and then to the view, which draws it. The first is answered with the \
             page, the second with the page in place of the one shown, and the third with what differs.",
        ),
        Figure::new(
            "tree",
            mechanism::tree(&done.tick_step.before),
            "The list as cards inside one another. The page is the widest. In it are how many are done, eleven tasks and \
             the price, and in task 3 are three steps, each with what it follows. Below is the page's markup as one line \
             of text, where step 2 is a stretch of it, and new markup for that step takes the stretch's place.",
        ),
        Figure::new(
            "round",
            mechanism::round(press),
            "A window with the list posts that step 2 is ticked. The server writes that to the database, says that \
             Step(2) changed and finds who follows it: two windows, one with the list and one with the page of task 3. \
             For each it reads step 2, draws it, compares it with what is on the page and sends the one element.",
        ),
        Figure::new(
            "presses",
            mechanism::presses(&presses),
            format!(
                "Five things done to the list, each with the parts of the page that it loads, in green, and what it asks \
                 of the database. {} Every other part is as it was.",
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
            "Two listings of the first section, as it is on the page and as it is drawn now. Task 1 is gone and is \
             removed. Task 2 is the same text and is passed over. In step 2, on task 3, whether it is ticked differs, \
             which has no id, so step 2 is sent. Task 12 is new and is sent. So is how many are done.",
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
            let start = page[..start].rfind("\n\n").map_or(start, |blank| blank + 2);
            let end = page[end..].find("\n\n").map_or(end, |blank| end + blank);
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
