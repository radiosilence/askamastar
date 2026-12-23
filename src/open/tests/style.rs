//! How a block is written. No two write the same, as no two templates do.

use std::fmt::{self, Write as _};

use askama::filters::{Html, escape};
use askama::{FastWritable as _, NO_VALUES, Values};

use super::blocks::Block;
use crate::{View, keep};

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Plain,
    /// With no `id`.
    Bare,
    /// As two elements.
    Two,
    /// With nothing of its own.
    Nothing,
    /// With text beside its element.
    Beside,
    /// What is inside is the browser's.
    Kept,
    /// Each of those inside is right after a field that is the browser's, and right before another.
    Fields,
    /// What is inside is written through something that passes it on.
    Passed,
    /// The same, a line at a time once each has ended, and with something before the last.
    Lines,
    /// The same, with something before the end of each element in it.
    Altered,
    /// What is inside is gathered by something else first.
    Gathered,
    /// The same, and that is written here twice.
    Echoed,
    /// The same, and that is written here once more as text.
    Sourced,
    /// Each of those inside is gathered, and they are here from the last to the first.
    Turned,
    /// The first of those inside is gathered, and is here after the others.
    Later,
    /// What is inside is gathered in an element that is the browser's and is written after that, half the time changed.
    Hoisted,
    /// What is inside is written as this is loaded.
    Early,
    /// What is inside is in an element where space shows, and nothing is sent alone.
    Pre,
    /// The end of its element is left to be implied.
    Open,
}

pub const STYLES: [Style; 22] = [
    Style::Plain,
    Style::Plain,
    Style::Plain,
    Style::Passed,
    Style::Passed,
    Style::Lines,
    Style::Bare,
    Style::Two,
    Style::Nothing,
    Style::Beside,
    Style::Kept,
    Style::Fields,
    Style::Gathered,
    Style::Altered,
    Style::Echoed,
    Style::Sourced,
    Style::Turned,
    Style::Later,
    Style::Hoisted,
    Style::Early,
    Style::Pre,
    Style::Open,
];

/// Passes on each line once it has ended.
struct Lines<'a> {
    page: &'a mut dyn fmt::Write,
    line: String,
}

impl fmt::Write for Lines<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.line += text;
        if let Some((ended, line)) = self.line.rsplit_once('\n') {
            writeln!(self.page, "{ended}")?;
            self.line = line.to_owned();
        }
        Ok(())
    }
}

/// Passes on what it is given, with something before the end of each element.
struct Ends<'a>(&'a mut dyn fmt::Write);

impl fmt::Write for Ends<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.write_str(&text.replace("</", "!</"))
    }
}

impl Block {
    /// The start and the end of it.
    fn tags(&self) -> (String, &'static str) {
        let (id, text) = (&self.name, self.item.text);
        let tag = |name: &str| format!("<{name} id=\"{id}\">{text}");
        match self.item.style {
            Style::Plain => (tag("div"), "</div>"),
            Style::Fields => (tag("form"), "</form>"),
            Style::Passed => (tag("ul"), "</ul>"),
            Style::Lines => (tag("dl"), "</dl>"),
            Style::Gathered => (tag("ol"), "</ol>"),
            Style::Altered => (tag("menu"), "</menu>"),
            Style::Echoed => (tag("nav"), "</nav>"),
            Style::Sourced => (tag("section"), "</section>"),
            Style::Turned => (tag("aside"), "</aside>"),
            Style::Later => (tag("figure"), "</figure>"),
            Style::Hoisted => (tag("article"), "</article>"),
            Style::Early => (tag("main"), "</main>"),
            Style::Pre => (tag("pre"), "</pre>"),
            Style::Nothing => (String::new(), ""),
            Style::Bare => (format!("<div>{text}"), "</div>"),
            Style::Two => (
                format!("<i id=\"{id}\">{text}</i><b id=\"{id}-2\">"),
                "</b>",
            ),
            Style::Beside => (format!("{text} <div id=\"{id}\">"), "</div> after"),
            Style::Kept => (format!("<div{}>{text}", keep(id)), "</div>"),
            Style::Open => (format!("<div><p id=\"{id}\">{text}"), "</div>"),
        }
    }

    fn write_inside(&self, page: &mut dyn fmt::Write, values: &dyn Values) -> askama::Result<()> {
        let id = &self.name;
        let inside = || self.inside.iter().map(|part| format!("\n {part}"));
        match self.item.style {
            Style::Nothing => {
                for part in &self.inside {
                    part.write_into(page, values)?;
                }
            }
            Style::Passed => {
                for part in &self.inside {
                    write!(page, "\n {part}")?;
                }
            }
            Style::Lines => {
                let line = String::new();
                let mut lines = Lines { page, line };
                for part in &self.inside {
                    write!(lines, "{part}")?;
                }
                write!(lines.page, "!{}", lines.line)?;
            }
            Style::Gathered => page.write_str(&inside().collect::<String>())?,
            Style::Altered => {
                for part in &self.inside {
                    write!(Ends(page), "\n {part}")?;
                }
            }
            Style::Echoed => page.write_str(&inside().collect::<String>().repeat(2))?,
            Style::Sourced => {
                let inside: String = inside().collect();
                let Ok(source) = escape(&inside, Html);
                write!(page, "{inside}<pre>{source}</pre>")?;
            }
            Style::Turned => {
                let inside: Vec<String> = inside().collect();
                page.write_str(&inside.into_iter().rev().collect::<String>())?;
            }
            Style::Later => {
                let first = inside().next();
                for part in self.inside.iter().skip(1) {
                    page.write_str("\n ")?;
                    part.write_into(page, values)?;
                }
                page.write_str(&first.unwrap_or_default())?;
            }
            Style::Hoisted => {
                write!(page, "<p{}>", keep(format!("{id}-kept")))?;
                let mut inside: String = inside().collect();
                if self.item.text.is_multiple_of(2) {
                    inside = inside.replace('\n', "\n!");
                }
                write!(page, "</p>{inside}")?;
            }
            Style::Early => page.write_str(&self.early)?,
            Style::Fields => {
                let field = |nth: usize| format!("<input{}>", keep(format!("{id}-field-{nth}")));
                for (nth, part) in self.inside.iter().enumerate() {
                    page.write_str(&field(nth))?;
                    part.write_into(page, values)?;
                }
                page.write_str(&field(self.inside.len()))?;
            }
            _ => {
                for part in &self.inside {
                    page.write_str("\n ")?;
                    part.write_into(page, values)?;
                }
            }
        }
        Ok(())
    }
}

impl View for Block {
    fn draw(&self) -> askama::Result<String> {
        let mut html = String::new();
        self.write(&mut html, NO_VALUES)?;
        Ok(html)
    }

    fn write(&self, page: &mut dyn fmt::Write, values: &dyn Values) -> askama::Result<()> {
        let (start, end) = self.tags();
        page.write_str(&start)?;
        self.write_inside(page, values)?;
        Ok(page.write_str(end)?)
    }
}
