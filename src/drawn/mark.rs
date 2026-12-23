//! What stands for a part in the block of a filter, until that is on the page.

use std::ops::Range;

use memchr::memmem;

/// No text has this by chance, and hardly anything that is done to text changes a number.
const KEY: &str = "7302961485502938";

/// Around its numbers a mark has what is changed with any text: markup, a line, and letters of either case.
const BEFORE: &str = "<!--Part\n";
const AFTER: &str = "-->";

/// As many as any `u64` has.
const DIGITS: usize = 20;

/// The mark of the part with this [hash](crate::part::AnyPart::hash). It is the same wherever the part is and whatever it says,
/// and so is what a filter makes of it.
pub fn mark(part: u64) -> String {
    format!("{BEFORE}{KEY}{part:0DIGITS$}{AFTER}")
}

/// Whose each mark in `html` is, in order, and where it is if it is as it was written.
pub fn marks(html: &str) -> impl Iterator<Item = (u64, Option<Range<usize>>)> {
    memmem::find_iter(html.as_bytes(), KEY).filter_map(|key| {
        let digits = key + KEY.len()..key + KEY.len() + DIGITS;
        let part = html.get(digits.clone())?.parse().ok()?;
        let is_whole = html[..key].ends_with(BEFORE) && html[digits.end..].starts_with(AFTER);
        let at = || key - BEFORE.len()..digits.end + AFTER.len();
        Some((part, is_whole.then(at)))
    })
}

#[cfg(test)]
mod tests {
    use askama::filters::{Html, escape};

    use super::{mark, marks};

    #[test]
    fn a_mark_is_found_and_so_is_one_that_was_changed() {
        for part in [0, 7, u64::MAX] {
            let mark = mark(part);
            let escaped = escape(&mark, Html).unwrap().to_string();
            let html = format!("é{mark}{escaped}{mark}{}", mark.to_uppercase());
            let whole = |start: usize| Some(start..start + mark.len());
            let second = "é".len() + mark.len() + escaped.len();
            let expected = [whole("é".len()), None, whole(second), None];
            assert!(marks(&html).eq(expected.map(|at| (part, at))), "{html}");
        }
    }

    #[test]
    fn what_only_begins_like_one_is_not_one() {
        let mark = mark(7);
        for end in 0..mark.len() - 3 {
            assert_eq!(marks(&mark[..end]).count(), 0, "{end}");
        }
    }
}
