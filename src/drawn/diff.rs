//! What turns one drawing into another, as changes to elements that have an `id`.
//!
//! Both are compared from the outside in. Where the only difference between two elements is in the elements inside them,
//! those are what changed; where there is any other, the element is, and in the end the page.

use std::ops::Range;

use askama_datastar::ElementPatchMode;

use super::elements::{Element, Elements, Ids};
use super::html::read_inside;
use super::markup::Markup;
use super::same::Same;

/// Something to be done to the page as it was.
pub enum Change {
    /// The element with this `id`, by where that is in the page as it was.
    Removed(Range<usize>),
    /// This is to be put before, after or inside the element with this `id`.
    Added(Range<usize>, ElementPatchMode, Range<usize>),
    /// This is to take the place of the element with its `id`.
    Changed(Range<usize>),
}

/// This many changes at once are told of one by one, however few of a page they are.
pub const FEW: usize = 128;

/// About as many bytes as it takes to say `changes`.
pub fn size(changes: &[Change]) -> usize {
    let size = |change: &Change| match change {
        Change::Removed(id) => id.len() + 8,
        Change::Added(at, _, id) => at.len() + id.len() + 120,
        Change::Changed(at) => at.len(),
    };
    changes.iter().map(size).sum()
}

/// Some text, and the elements of it that have an `id`.
#[derive(Clone, Copy)]
pub struct Text<'a> {
    pub html: &'a str,
    pub elements: &'a [Element],
}

impl<'a> Text<'a> {
    pub fn of(markup: &'a Markup, read: &'a Elements) -> Self {
        Self {
            html: &markup.html,
            elements: &read.all,
        }
    }
}

/// What is inside an element, a part or the page.
pub struct Inside<'a> {
    page: Text<'a>,
    at: Range<usize>,
    /// The element, if it is one.
    of: Option<&'a Element>,
    /// Those with an `id` directly inside.
    elements: Vec<&'a Element>,
    /// How many are inside those as well.
    all: usize,
}

impl<'a> Inside<'a> {
    pub fn all(page: Text<'a>) -> Self {
        Self::new(page, 0..page.html.len(), 0..page.elements.len())
    }

    fn element((page, element): (Text<'a>, &'a Element)) -> Self {
        let start = element.place.at.start;
        let first = page.elements.partition_point(|e| e.place.at.start <= start);
        Self {
            of: Some(element),
            ..Self::new(page, element.inner.clone(), first..element.place.next)
        }
    }

    /// What is `at` this place in the page, which these of its elements are in.
    pub fn new(page: Text<'a>, at: Range<usize>, within: Range<usize>) -> Self {
        let all = within.len();
        let mut elements = Vec::new();
        let mut next = within.start;
        while next < within.end {
            elements.push(&page.elements[next]);
            next = page.elements[next].place.next;
        }
        Self {
            page,
            at,
            of: None,
            elements,
            all,
        }
    }

    fn id_of(&self, element: usize) -> Option<&'a str> {
        let element = self.elements.get(element)?;
        Some(&self.page.html[element.id.clone()])
    }

    fn ids(&self) -> Ids<&'a str> {
        (0..self.elements.len())
            .filter_map(|i| self.id_of(i))
            .collect()
    }

    /// The `id` to put an element inside of this by. `None` for a `<tr>` in a `<table>`, which a browser reading the page puts
    /// in a `<tbody>` nobody wrote.
    fn around(&self, element: usize) -> Option<Range<usize>> {
        let of = self.of?;
        let html = self.page.html;
        let tag = html[of.place.at.start..].get(.."<table".len());
        let is_table = tag.is_some_and(|tag| tag.eq_ignore_ascii_case("<table"));
        let is_row = read_inside(&html[self.elements[element].place.at.clone()]) == "tbody";
        (!(is_table && is_row)).then(|| of.id.clone())
    }

    /// Where the space before an element starts: the end of the one before, or of the tag of what they are in.
    fn after(&self, element: usize) -> usize {
        let before = element.checked_sub(1);
        before.map_or(self.at.start, |before| self.elements[before].place.at.end)
    }

    /// Where the space before an element ends, which may be the one after the last.
    fn before(&self, element: usize) -> usize {
        let element = self.elements.get(element);
        element.map_or(self.at.end, |element| element.place.at.start)
    }

    /// What is written before an element, since the one before it.
    fn between(&self, element: usize) -> &'a str {
        &self.page.html[self.after(element)..self.before(element)]
    }
}

/// What makes `was` into `is`. `None` if that takes more than changing the elements inside.
pub fn changes(was: &Inside<'_>, is: &Inside<'_>, same: Same) -> Option<Vec<Change>> {
    let mut changes = Vec::new();
    // Which are on both, once it matters.
    let mut ids = None;
    let (mut i, mut j) = (0, 0);
    loop {
        let (i_from, j_from) = (i, j);
        // To the next that is on both.
        while was.id_of(i) != is.id_of(j) {
            let (were, are) = ids.get_or_insert_with(|| (was.ids(), is.ids()));
            if was.id_of(i).is_some_and(|id| !are.contains(id)) {
                i += 1;
            } else if is.id_of(j).is_some_and(|id| !were.contains(id)) {
                j += 1;
            } else {
                return None; // They are in another order.
            }
        }
        if (i, j) == (i_from, j_from) {
            if was.between(i) != is.between(j) {
                return None;
            }
        } else {
            let removed = was.elements[i_from..i].iter();
            changes.extend(removed.map(|element| Change::Removed(element.id.clone())));
            let mut left = Without::default();
            left.text.push_str(was.between(i_from));
            for element in i_from + 1..=i {
                left.seam();
                left.text.push_str(was.between(element));
            }
            if !left.is_drawn_as(&added(is, j_from..j, &mut changes)?) {
                return None;
            }
        }
        let (Some(old), Some(new)) = (was.elements.get(i), is.elements.get(j)) else {
            // A browser takes about 0.4 ms over an element changed or removed alone, and 0.01 ms over one in a list that
            // is as it was, so many are quicker in what they are in, though it is more to send.
            let many = changes.len() > FEW && changes.len() * 32 > is.all;
            return (!many).then_some(changes);
        };
        let untouched = old.place.at.end <= same.before || old.place.at.start >= same.was_after;
        if !untouched {
            changes.extend(change((was.page, old), (is.page, new), same));
        }
        i += 1;
        j += 1;
    }
}

/// What makes `old` into `new`, which have the same `id`: what is inside it, if that is all that differs and is less to
/// say.
fn change(old: (Text<'_>, &Element), new: (Text<'_>, &Element), same: Same) -> Vec<Change> {
    let whole = |(page, element): (Text<'_>, &Element)| &page.html[element.place.at.clone()];
    let tag = |(page, element): (Text<'_>, &Element)| {
        &page.html[element.place.at.start..element.inner.start]
    };
    if whole(old) == whole(new) {
        return Vec::new();
    }
    let inside = (tag(old) == tag(new))
        .then(|| changes(&Inside::element(old), &Inside::element(new), same))
        .flatten();
    let at = &new.1.place.at;
    let inside = inside.filter(|inside| size(inside) < at.len());
    inside.unwrap_or_else(|| vec![Change::Changed(at.clone())])
}

/// How to put `new` where they are, those with only space between them at once, and what is written around them that
/// does not come with them. `None` if there is nothing with an `id` beside them to put them by.
fn added(is: &Inside<'_>, new: Range<usize>, changes: &mut Vec<Change>) -> Option<Without> {
    let mut written = Without::default();
    let mut from = new.start;
    let mut start = is.after(from);
    while from < new.end {
        let more = (from + 1..new.end).take_while(|&element| is_blank(is.between(element)));
        let to = from + 1 + more.count();
        let (first, last) = (&is.elements[from].place.at, &is.elements[to - 1].place.at);
        if start == is.after(from) && is_blank(is.between(from)) {
            let at = start..last.end;
            changes.push(match from.checked_sub(1) {
                Some(before) => {
                    let id = is.elements[before].id.clone();
                    Change::Added(at, ElementPatchMode::After, id)
                }
                None => Change::Added(at, ElementPatchMode::Prepend, is.around(from)?),
            });
            start = last.end;
        } else if is_blank(is.between(to)) {
            let at = first.start..is.before(to);
            written.text.push_str(&is.page.html[start..first.start]);
            start = at.end;
            changes.push(match is.elements.get(to) {
                Some(after) => Change::Added(at, ElementPatchMode::Before, after.id.clone()),
                None => Change::Added(at, ElementPatchMode::Append, is.around(from)?),
            });
        } else {
            return None;
        }
        written.seam();
        from = to;
    }
    written
        .text
        .push_str(&is.page.html[start..is.before(new.end)]);
    Some(written)
}

/// Whether `text` is nothing but space.
fn is_blank(text: &str) -> bool {
    text.trim_ascii().is_empty()
}

/// The text around some elements that are not in it, and where they are not.
#[derive(Default)]
struct Without {
    text: String,
    seams: Vec<usize>,
}

impl Without {
    fn seam(&mut self) {
        self.seams.push(self.text.len());
    }

    /// The space at `at`, and whether an element was next to it.
    fn space(&self, at: usize) -> (&str, bool) {
        let rest = &self.text[at..];
        let space = &rest[..rest.len() - rest.trim_ascii_start().len()];
        let first = self.seams.partition_point(|&seam| seam < at);
        let seam = self.seams.get(first);
        (space, seam.is_some_and(|&seam| seam <= at + space.len()))
    }

    /// Whether this is drawn as `other` is. Where an element was, one space is as good as several, and not as none.
    /// Anywhere else it is what the page says, and may be in a `<pre>`.
    fn is_drawn_as(&self, other: &Self) -> bool {
        let (mut at, mut other_at) = (0, 0);
        loop {
            let ((space, seam), (other_space, other_seam)) =
                (self.space(at), other.space(other_at));
            let alike = (seam || other_seam) && !space.is_empty() && !other_space.is_empty();
            if space != other_space && !alike {
                return false;
            }
            at += space.len();
            other_at += other_space.len();
            let word = |text: &str| {
                text.find(|c: char| c.is_ascii_whitespace())
                    .unwrap_or(text.len())
            };
            let (rest, other_rest) = (&self.text[at..], &other.text[other_at..]);
            let (len, other_len) = (word(rest), word(other_rest));
            if rest[..len] != other_rest[..other_len] {
                return false;
            }
            if len == 0 {
                return true;
            }
            at += len;
            other_at += len;
        }
    }
}
