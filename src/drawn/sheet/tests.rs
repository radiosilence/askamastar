//! Where a part is that is written by way of something else.

use std::fmt::{self, Display, Formatter, Write as _};

use askama::filters::{Html, escape, indent, truncate};

use super::{fill, gather, place};
use crate::drawn::Loaded;
use crate::drawn::pages::unloaded;

/// A part that says this.
struct Part<T>(T);

impl<T: Display> Display for Part<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let write = |pen: &mut dyn fmt::Write| Ok(write!(pen, "{}", self.0)?);
        place(f, &unloaded(true), &Loaded::Around, write).map_err(|_| fmt::Error)
    }
}

/// Makes a string of it first.
struct AsString<T>(T);

impl<T: Display> Display for AsString<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.to_string())
    }
}

/// Has a writer of its own, which for now changes nothing.
struct Through<T>(T);

struct Writer<'a, 'b>(&'a mut Formatter<'b>);

impl fmt::Write for Writer<'_, '_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.write_str(text)
    }
}

impl<T: Display> Display for Through<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(Writer(f), "{}", self.0)
    }
}

/// What is written of a template that has `this` in it, and what each part in it says there. That is nothing for one that
/// was gathered.
fn written(this: impl Display) -> (String, Vec<String>) {
    let (html, found) = fill(0, |page| Ok(write!(page, "<p>{this}</p>")?)).unwrap();
    let parts = found.iter().map(|part| {
        assert_eq!(part.is_gathered, part.place.at.is_empty());
        html[part.place.at.clone()].to_owned()
    });
    let parts = parts.collect();
    (html, parts)
}

#[test]
fn it_is_where_its_text_comes_to() {
    let (one, two) = (Part("<b>one</b>"), Part("two"));
    let both = Part(format_args!("<i>{one} and {two}</i>"));
    let (html, parts) = written(format_args!("[{both}] {two}"));
    assert_eq!(html, "<p>[<i><b>one</b> and two</i>] two</p>");
    let both = "<i><b>one</b> and two</i>";
    assert_eq!(parts, [both, "<b>one</b>", "two", "two"]);
}

/// Each of these would do something to other text, or could.
#[test]
fn it_is_gathered_by_what_does_more_than_pass_it_on() {
    fn check(this: impl Display, expected: &str) {
        let (html, parts) = written(this);
        assert_eq!(html, format!("<p>{expected}</p>"));
        assert_eq!(parts, [""], "{html}");
    }
    for says in ["<b>é</b>", "one"] {
        check(AsString(Part(says)), says);
        check(Through(Part(says)), says);
        check(truncate(Part(says), 60).unwrap(), says);
        check(indent(Part(says), 2, false, false).unwrap(), says);
    }
    check(escape(Part("one"), Html).unwrap(), "one");
    check(escape(Part("<b>"), Html).unwrap(), "&#60;b&#62;");
}

/// Nothing comes to the page that could tell if the rest would.
#[test]
fn one_that_says_nothing_is_gathered() {
    let (html, parts) = written(Part(""));
    assert_eq!(html, "<p></p>");
    assert_eq!(parts, [""]);
}

#[tokio::test]
async fn what_is_written_before_and_after_a_wait_is_in_what_was_loaded() {
    let load = async {
        let one = Part("one").to_string();
        tokio::task::yield_now().await;
        one + &Part("two").to_string()
    };
    let (html, found) = gather(load).await;
    assert_eq!(html, "onetwo");
    assert_eq!(found.len(), 2);
}
