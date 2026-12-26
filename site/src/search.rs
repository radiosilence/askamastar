//! Finding words in the pages, a section at a time.

use crate::docs::{self, Doc, Section};

/// How many different words are looked for, and in how much of what was typed.
const WORDS: usize = 10;
const TYPED: usize = 300;
/// How many sections are shown.
const MOST: usize = 24;
/// How much is shown before and after the first word that was found.
const AROUND: usize = 90;

pub struct Found {
    pub doc: &'static Doc,
    pub section: &'static Section,
    /// Some of what it says, in pieces, and whether each is what was looked for.
    pub extract: Vec<(&'static str, bool)>,
}

/// The sections that have every word of `q` in them, those that have them all in their headings first.
pub fn find(q: &str) -> Vec<Found> {
    let words = words(q);
    if words.is_empty() {
        return Vec::new();
    }
    let sections = docs::all().iter().flat_map(|doc| {
        let sections = doc.sections.iter();
        sections.map(move |section| (doc, section))
    });
    let mut found: Vec<_> = sections
        .filter_map(|(doc, section)| {
            let [title, text, code] = [&section.title, &section.text, &section.code]
                .map(|text| text.to_ascii_lowercase());
            let score = words.iter().map(|word| {
                let [title, text, code] = [&title, &text, &code].map(|of| of.matches(word).count());
                (title + text + code > 0).then_some(title * 20 + text * 2 + code)
            });
            let score = score.sum::<Option<usize>>()?;
            // A long section has the more of any word, and a short word is in many a heading.
            let is_named = words.iter().all(|word| title.contains(word));
            Some(((is_named, score), doc, section))
        })
        .collect();
    found.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
    found.truncate(MOST);
    found
        .into_iter()
        .map(|(_, doc, section)| Found {
            doc,
            section,
            extract: extract(&section.text, &words),
        })
        .collect()
}

/// What is looked for. An address may be 64 kB long, and each word is counted through all of the docs.
fn words(q: &str) -> Vec<String> {
    let typed = &q[..q.floor_char_boundary(TYPED)];
    let mut words = Vec::new();
    for word in typed.split_whitespace().map(str::to_ascii_lowercase) {
        if words.len() < WORDS && !words.contains(&word) {
            words.push(word);
        }
    }
    words
}

/// What is around the first of `words` in `text`, or how it begins if none is there.
fn extract<'a>(text: &'a str, words: &[String]) -> Vec<(&'a str, bool)> {
    let lower = text.to_ascii_lowercase();
    let first = words.iter().filter_map(|word| lower.find(word)).min();
    let first = first.unwrap_or(0);
    let start = text.floor_char_boundary(first.saturating_sub(AROUND));
    let start = if start == 0 {
        0
    } else {
        text[start..first]
            .find(' ')
            .map_or(start, |at| start + at + 1)
    };
    let end = text.ceil_char_boundary((first + AROUND * 2).min(text.len()));
    let end = if end == text.len() {
        end
    } else {
        text[first..end].rfind(' ').map_or(end, |at| first + at)
    };

    let mut pieces = Vec::new();
    let mut at = start;
    while at < end {
        let next = words.iter().filter_map(|word| {
            let found = at + lower[at..end].find(word)?;
            Some((found, found + word.len()))
        });
        let Some((from, to)) = next.min_by_key(|(from, to)| (*from, std::cmp::Reverse(*to))) else {
            break;
        };
        pieces.push((&text[at..from], false));
        pieces.push((&text[from..to], true));
        at = to;
    }
    pieces.push((&text[at..end], false));
    pieces.retain(|(piece, _)| !piece.is_empty());
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extract_is_around_what_was_found() {
        let text = format!(
            "{}the ladder went back. {}",
            "before ".repeat(40),
            "after ".repeat(60)
        );
        let pieces = extract(&text, &["ladder".to_owned(), "back".to_owned()]);
        let marked: Vec<_> = pieces.iter().filter(|(_, is)| *is).collect();
        assert_eq!(marked, [&("ladder", true), &("back", true)]);
        let whole: String = pieces.iter().map(|(piece, _)| *piece).collect();
        assert!(text.contains(&whole) && whole.len() < 300);
        assert!(whole.starts_with("before ") && whole.ends_with("after"));
    }

    #[test]
    fn a_section_is_found_by_its_heading_first() {
        let found = find("what it costs");
        assert_eq!(found[0].section.title, "What it costs");
        // Two of these are in other headings, as letters of other words.
        assert_eq!(find("what is a part")[0].section.title, "Parts");
        assert!(
            find("ladder cellar")
                .iter()
                .any(|found| found.doc.name.is_empty())
        );
        assert!(
            find("INTO_LIVE")
                .iter()
                .any(|found| found.doc.name == "tutorial")
        );
        assert!(find("  ").is_empty() && find("zeppelin").is_empty());
    }

    #[test]
    fn only_so_many_different_words_are_looked_for() {
        assert_eq!(words("Task task  step TASK"), ["task", "step"]);
        let many: Vec<_> = (0..30_000).map(|word| word.to_string()).collect();
        assert_eq!(words(&many.join(" ")).len(), WORDS);
        assert_eq!(words(&"é".repeat(30_000))[0].len(), TYPED);
    }

    #[test]
    fn whatever_is_typed_can_be_looked_for() {
        for q in ["…", "é", "<b>", "\"", "%", "ß ✓", "→"] {
            for found in find(q) {
                assert!(!found.extract.is_empty() || found.section.text.is_empty());
            }
        }
    }
}
