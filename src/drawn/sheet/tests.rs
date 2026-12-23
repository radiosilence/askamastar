//! Where a part is that something else had before it was on the page.

use std::fmt;
use std::time::Instant;

use askama::Values;

use super::{draw, place};
use crate::View;
use crate::drawn::pages::unloaded;
use crate::drawn::{Loaded, Written};

/// A part that says this. No two are the same, and nothing tells one from another by its hash.
struct Says(&'static str);

impl fmt::Display for Says {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let write = |pen: &mut dyn fmt::Write| Ok(pen.write_str(self.0)?);
        place(f, &unloaded(true), &Loaded::Around, &write).map_err(|_| fmt::Error)
    }
}

/// What is written with some parts in it.
struct Of(fn(&[Says]) -> String, Vec<Says>);

impl View for Of {
    fn draw(&self) -> askama::Result<String> {
        unreachable!("it is written")
    }

    fn write(&self, page: &mut dyn fmt::Write, _: &dyn Values) -> askama::Result<()> {
        Ok(page.write_str(&self.0(&self.1))?)
    }
}

/// What is drawn, and what each part in it says there, which is nothing for one that was gathered.
fn drawn(text: fn(&[Says]) -> String, parts: Vec<Says>) -> (String, Vec<String>) {
    let written = draw(&Of(text, parts), &[], Instant::now(), 0);
    let Written { html, found, .. } = written.unwrap();
    let parts = found.iter().map(|part| {
        assert_eq!(part.is_gathered, part.place.at.is_empty());
        html[part.place.at.clone()].to_owned()
    });
    let parts = parts.collect();
    (html, parts)
}

#[test]
fn one_is_wherever_its_mark_came_to() {
    let twice = |parts: &[Says]| format!("<b>{0}</b> {0}", parts[0].to_string());
    let (html, parts) = drawn(twice, vec![Says("one")]);
    assert_eq!(html, "<b>one</b> one");
    assert_eq!(parts, ["one", "one"]);
}

#[test]
fn what_changes_text_is_given_what_the_part_says() {
    let upper = |parts: &[Says]| parts[0].to_string().to_uppercase();
    assert_eq!(
        drawn(upper, vec![Says("one")]),
        ("ONE".into(), vec![String::new()])
    );
}

/// The one would be taken for the other.
#[test]
fn a_mark_stands_for_one_part() {
    let both = |parts: &[Says]| format!("{}, {}", parts[0], parts[1]);
    let (html, parts) = drawn(both, vec![Says("one"), Says("two")]);
    assert_eq!(html, "one, two");
    assert_eq!(parts, ["", "one"]);
}
