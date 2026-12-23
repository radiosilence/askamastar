//! What stands for a part in the block of a filter, until that is on the page.
//!
//! The filter has its block first, and what it makes of that may depend on all that is there. If it had what a part says,
//! what is around the part could be something else once the part is. So it is given a mark, which is the same whatever the
//! part says, and the part goes where that ends up.

use std::collections::{HashMap, HashSet};
use std::iter::successors;
use std::mem;
use std::ops::Range;

use foldhash::fast::FixedState;
use memchr::memmem;

use super::markup::splice;
use super::nested::{self, Swap, surround};
use super::sheet::Drawing;

/// No text has this by chance, and hardly anything that is done to text changes a number.
const KEY: &str = "7302961485502938";

/// Around its numbers a mark has what is changed with any text: markup, a line, and letters of either case.
const BEFORE: &str = "<!--Part\n";
const AFTER: &str = "-->";

/// As many as any `u64` has.
const DIGITS: usize = 20;

/// The mark of the part with this [hash](crate::part::AnyPart::hash).
fn mark(part: u64) -> String {
    format!("{BEFORE}{KEY}{part:0DIGITS$}{AFTER}")
}

/// Whose each mark in `html` is, in order, and where it is if it is as it was written.
fn find(html: &str) -> impl Iterator<Item = (u64, Option<Range<usize>>)> {
    memmem::find_iter(html.as_bytes(), KEY).filter_map(|key| {
        let digits = key + KEY.len()..key + KEY.len() + DIGITS;
        let part = html.get(digits.clone())?.parse().ok()?;
        let is_whole = html[..key].ends_with(BEFORE) && html[digits.end..].starts_with(AFTER);
        let at = || key - BEFORE.len()..digits.end + AFTER.len();
        Some((part, is_whole.then(at)))
    })
}

/// The parts that are in the blocks of filters, in something that is being written.
#[derive(Default)]
pub struct Marks {
    /// Those with a mark there, each as it was drawn by itself.
    parts: HashMap<u64, Drawing, FixedState>,
    /// Those whose mark did not come out as it went in. Their filter is given what they say.
    lost: HashSet<u64, FixedState>,
}

impl Marks {
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// Takes a part, as it was drawn by itself, for the mark of it. One that can have none is given back.
    pub fn add(&mut self, part: Drawing) -> Result<String, Drawing> {
        let this = &part.1[0].part;
        let name = this.hash();
        let is_another = |(_, found): &Drawing| !found[0].part.is(&**this);
        if self.lost.contains(&name) || self.parts.get(&name).is_some_and(is_another) {
            return Err(part);
        }
        self.parts.insert(name, part);
        Ok(mark(name))
    }

    /// Puts the parts where their marks are in what was written. If one is not there as it was, all is to be written again.
    pub fn put(&mut self, (mut html, mut found): Drawing) -> Option<Drawing> {
        surround(&mut found);
        let parts = mem::take(&mut self.parts);
        let before = |end: usize| found.partition_point(|part| part.place.at.start < end);
        // Where a filter passes on a line at a time, something may have been noted in the middle of a mark.
        let is_apart = |at: &Range<usize>| before(at.start + 1) == before(at.end);

        let mut lost: HashSet<u64, FixedState> = parts.keys().copied().collect();
        let (mut changed, mut texts, mut swaps) = (Vec::new(), Vec::new(), Vec::new());
        for (name, at) in find(&html) {
            let Some((text, new)) = parts.get(&name) else {
                continue;
            };
            let Some(at) = at.filter(is_apart) else {
                changed.push(name);
                continue;
            };
            lost.remove(&name);
            let next = before(at.end);
            swaps.push(Swap {
                at: at.clone(),
                len: text.len(),
                old: next..next,
                around: successors(next.checked_sub(1), |one| found[*one].place.around)
                    .find(|one| found[*one].place.at.end > at.start),
                new: new.clone(),
            });
            texts.push((at, text));
        }
        lost.extend(changed);
        if !lost.is_empty() {
            self.lost.extend(lost);
            return None;
        }
        splice(&mut html, &texts);
        nested::swap(&mut found, swaps);
        Some((html, found))
    }
}

#[cfg(test)]
mod tests {
    use askama::filters::{Html, escape};

    use super::{AFTER, Marks, find, mark};
    use crate::drawn::pages::Pages;

    #[test]
    fn a_mark_is_found_wherever_it_is() {
        for part in [0, 7, u64::MAX] {
            let mark = mark(part);
            let html = format!("é{mark}{mark} {mark}");
            let at = [0, mark.len(), 2 * mark.len() + 1].map(|at| at + "é".len());
            let expected = at.map(|at| (part, Some(at..at + mark.len())));
            assert!(find(&html).eq(expected), "{html}");
        }
    }

    /// As it would what the part says.
    #[test]
    fn what_changes_text_changes_a_mark() {
        let mark = mark(7);
        let changed = [
            escape(&mark, Html).unwrap().to_string(),
            mark.replace('<', ""),
            mark.replace('\n', " "),
            mark.to_lowercase(),
            mark.to_uppercase(),
        ];
        for changed in changed {
            assert!(find(&changed).eq([(7, None)]), "{changed}");
        }
    }

    #[test]
    fn what_only_begins_like_one_is_not_one() {
        let mark = mark(7);
        for end in 0..mark.len() - AFTER.len() {
            assert_eq!(find(&mark[..end]).count(), 0, "{end}");
        }
    }

    /// Anybody can write one, and then it is text.
    #[test]
    fn a_mark_that_was_not_given_stands_for_nothing() {
        let part = Pages::of("{one}");
        let mut marks = Marks::default();
        let given = marks.add((part.html, part.found)).ok().unwrap();
        let other = mark(7);
        let html = format!("{other}{given}{}", other.to_uppercase());
        let (html, found) = marks.put((html, Vec::new())).unwrap();
        assert_eq!(html, format!("{other}one{}", other.to_uppercase()));
        assert_eq!(found.len(), 1);
    }
}
