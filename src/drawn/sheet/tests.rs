//! Where a part is that something else had before it was on the page.

use std::fmt;

use super::{fill, gather, place};
use crate::drawn::Loaded;
use crate::drawn::pages::unloaded;

/// Writes a part. It is like no other, though all of them have the same hash and so the same mark.
fn part(pen: &mut dyn fmt::Write, says: &str) -> askama::Result<()> {
    let write = |pen: &mut dyn fmt::Write| Ok(pen.write_str(says)?);
    place(pen, &unloaded(true), &Loaded::Around, &write)
}

/// What a filter is given of such a part in its block.
fn given(says: &str) -> String {
    let mut block = String::new();
    part(&mut block, says).unwrap();
    block
}

/// What `write` writes, and what each part in it says there. That is nothing for one that was gathered.
fn written(write: impl Fn(&mut dyn fmt::Write) -> askama::Result<()>) -> (String, Vec<String>) {
    let (html, found) = fill(0, &write).unwrap();
    let parts = found.iter().map(|part| {
        assert_eq!(part.is_gathered, part.place.at.is_empty());
        html[part.place.at.clone()].to_owned()
    });
    let parts = parts.collect();
    (html, parts)
}

#[test]
fn it_is_wherever_its_mark_came_to() {
    let (html, parts) = written(|page| {
        let one = given("one");
        Ok(write!(page, "<b>{one}</b> {one}")?)
    });
    assert_eq!(html, "<b>one</b> one");
    assert_eq!(parts, ["one", "one"]);
}

#[test]
fn it_may_come_after_what_was_written_since() {
    let (html, parts) = written(|page| {
        let one = given("one");
        part(page, "two")?;
        Ok(page.write_str(&one)?)
    });
    assert_eq!(html, "twoone");
    assert_eq!(parts, ["two", "one"]);
}

#[test]
fn it_may_have_come_to_be_in_another() {
    let (html, parts) = written(|page| {
        part(page, &format!("[{}]", given("one")))?;
        part(page, "two")
    });
    assert_eq!(html, "[one]two");
    assert_eq!(parts, ["[one]", "one", "two"]);
}

#[test]
fn what_changes_text_is_given_what_it_says() {
    let (html, parts) = written(|page| {
        let one = given("one");
        Ok(write!(page, "{one}, {}", one.to_uppercase())?)
    });
    assert_eq!(html, "one, ONE");
    assert_eq!(parts, [""]);
}

/// The one would be taken for the other.
#[test]
fn a_mark_stands_for_one_part() {
    let (html, parts) = written(|page| Ok(write!(page, "{}, {}", given("one"), given("two"))?));
    assert_eq!(html, "one, two");
    assert_eq!(parts, ["", "one"]);
}

/// The second would have its place in the middle of the first, as where a filter passes on a line once it has ended.
#[test]
fn a_mark_that_something_came_in_the_middle_of_stands_for_nothing() {
    let (html, parts) = written(|page| {
        let one = given("one");
        let (line, rest) = one.split_at(one.find('\n').unwrap_or_default());
        page.write_str(line)?;
        Ok(write!(page, "{1}, {0}", given("two"), rest)?)
    });
    assert_eq!(html, "one, two");
    assert_eq!(parts, ["", ""]);
}

#[tokio::test]
async fn what_is_written_before_and_after_a_wait_is_in_what_was_loaded() {
    let load = async {
        let one = given("one");
        tokio::task::yield_now().await;
        one + &given("two")
    };
    let (html, found) = gather(load).await;
    assert_eq!(html, "onetwo");
    assert_eq!(found.len(), 2);
}
