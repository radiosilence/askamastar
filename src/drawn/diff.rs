//! What turns one drawing into another, as changes to elements that have an `id`.
//!
//! Both are compared from the outside in. Where the only difference between two elements is in the elements inside them,
//! those are what changed; where there is any other, the element is, and in the end the page.

use std::collections::HashMap;
use std::ops::Range;

use askama_datastar::ElementPatchMode;

use super::elements::Elements;
use super::html::read_inside;
use super::markup::Markup;
use super::nested::directly;
use super::read::{Element, Ids};
use super::same::Same;

/// Something to be done to the page as it was.
pub enum Change {
    /// The element with this `id`, by where that is in the page as it was.
    Removed(Range<usize>),
    /// This is to be put before, after or inside the element with this `id`.
    Added(Range<usize>, ElementPatchMode, Range<usize>),
    /// This is to take the place of the element with its `id`, which was at the second place.
    Changed(Range<usize>, Range<usize>),
    /// The element with the first `id` is to go beside the one with the second, both being on the page, and with space
    /// between them if so.
    Moved(Range<usize>, Beside, Range<usize>, bool),
}

#[derive(Clone, Copy, Debug)]
pub enum Beside {
    Before,
    After,
}

/// This many changes at once are told of one by one, however few of a page they are. Those that only moved are all told
/// of together, and do not count.
pub const FEW: usize = 128;

/// About as many bytes as it takes to say `changes`.
pub fn size(changes: &[Change]) -> usize {
    let size = |change: &Change| match change {
        Change::Removed(id) => id.len() + 8,
        Change::Added(at, _, id) => at.len() + id.len() + 120,
        Change::Changed(at, _) => at.len(),
        Change::Moved(id, _, by, _) => id.len() + by.len() + 20,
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

    fn element(page: Text<'a>, element: &'a Element) -> Self {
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
        let elements = directly(page.elements, within).map(|element| &page.elements[element]);
        Self {
            page,
            at,
            of: None,
            elements: elements.collect(),
            all,
        }
    }

    fn id_of(&self, element: usize) -> Option<&'a str> {
        let element = self.elements.get(element)?;
        Some(element.name(self.page.html))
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
        let tag = of.tag(html).get(.."<table".len());
        let is_table = tag.is_some_and(|tag| tag.eq_ignore_ascii_case("<table"));
        let is_row = read_inside(self.elements[element].html(html)) == "tbody";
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
                return reordered(was, is, same);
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
            return (!is_many(&changes, is)).then_some(changes);
        };
        let untouched = old.place.at.end <= same.before || old.place.at.start >= same.was_after;
        if !untouched {
            changes.extend(change(was.page, old, is.page, new, same));
        }
        i += 1;
        j += 1;
    }
}

/// Whether so many changes are better made by sending all of what they are in. A browser takes about 0.4 ms over an element
/// changed or removed alone, and 0.01 ms over one in a list that is as it was, though that is more to send.
fn is_many(changes: &[Change], is: &Inside<'_>) -> bool {
    let moved = |change: &&Change| matches!(change, Change::Moved(..));
    let changes = changes.len() - changes.iter().filter(moved).count();
    changes > FEW && changes * 32 > is.all
}

/// The same, where some that are on both are in another order. `None` if there is more than space between them, since that
/// would have to move as well.
///
/// Each takes the space before it along, so there is some before all of them or before none. What is removed leaves its own,
/// so there is some after the last as well if anything is. All are read inside the same, or a browser would have put a
/// `<tr>` in a `<tbody>` nobody wrote, and what is beside it not.
fn reordered(was: &Inside<'_>, is: &Inside<'_>, same: Same) -> Option<Vec<Change>> {
    let is_spaced = !was.between(0).is_empty();
    let is_even = |of: &Inside<'_>| {
        (0..of.elements.len()).all(|element| {
            let space = of.between(element);
            is_blank(space) && space.is_empty() != is_spaced
        })
    };
    let (after, now_after) = (
        was.between(was.elements.len()),
        is.between(is.elements.len()),
    );
    let ends_alike = after == now_after
        || (is_blank(after) && is_blank(now_after) && !after.is_empty() && !now_after.is_empty());
    let context = |of: &Inside<'_>, element: &Element| read_inside(element.html(of.page.html));
    let first_context = context(is, is.elements.first()?);
    let is_alike = |of: &Inside<'_>| {
        let mut all = of.elements.iter();
        all.all(|element| context(of, element) == first_context)
    };
    if !(is_even(was) && is_even(is) && ends_alike && is_alike(was) && is_alike(is)) {
        return None;
    }

    let places: HashMap<&str, usize> = (0..was.elements.len())
        .filter_map(|i| Some((was.id_of(i)?, i)))
        .collect();
    let are = is.ids();
    let removed = (0..was.elements.len())
        .filter(|&i| was.id_of(i).is_some_and(|id| !are.contains(id)))
        .map(|i| Change::Removed(was.elements[i].id.clone()));
    let mut changes: Vec<_> = removed.collect();
    if !changes.is_empty() && is_spaced && now_after.is_empty() {
        return None;
    }

    // Those on both, by where each is and was.
    let both: Vec<(usize, usize)> = (0..is.elements.len())
        .filter_map(|j| Some((j, *places.get(is.id_of(j)?)?)))
        .collect();
    let stays = longest_in_order(&both);
    let first = both[stays.iter().position(|&stays| stays)?].0;
    let id = |j: usize| is.elements[j].id.clone();
    let mut before = None;
    let mut moved = Vec::new();
    for (&(j, i), stays) in both.iter().zip(stays) {
        if !stays {
            let (beside, by) = before.map_or((Beside::Before, first), |j| (Beside::After, j));
            moved.push(Change::Moved(id(j), beside, id(by), is_spaced));
        }
        before = Some(j);
        changes.extend(change(
            was.page,
            was.elements[i],
            is.page,
            is.elements[j],
            same,
        ));
    }

    let mut j = 0;
    while j < is.elements.len() {
        let is_new = |&j: &usize| is.id_of(j).is_some_and(|id| !places.contains_key(id));
        let to = j + (j..is.elements.len()).take_while(is_new).count();
        if to > j {
            added(is, j..to, &mut changes)?;
        }
        j = to + 1;
    }
    if is_many(&changes, is) {
        return None;
    }
    changes.extend(moved);
    Some(changes)
}

/// Which of these to leave where they are, for as few as can be to move: the most whose second numbers go up.
fn longest_in_order(both: &[(usize, usize)]) -> Vec<bool> {
    // The last of the best run of each length so far, and what is before each in its run.
    let mut ends: Vec<usize> = Vec::new();
    let mut before = vec![None; both.len()];
    for (n, &(_, place)) in both.iter().enumerate() {
        let len = ends.partition_point(|&end| both[end].1 < place);
        before[n] = len.checked_sub(1).map(|len| ends[len]);
        if len == ends.len() {
            ends.push(n);
        } else {
            ends[len] = n;
        }
    }
    let mut stays = vec![false; both.len()];
    let mut at = ends.last().copied();
    while let Some(n) = at {
        stays[n] = true;
        at = before[n];
    }
    stays
}

/// What makes an element of one into that of the other which has the same `id`: what is inside it, if that is all that
/// differs and is less to say.
fn change(was: Text<'_>, old: &Element, is: Text<'_>, new: &Element, same: Same) -> Vec<Change> {
    if old.html(was.html) == new.html(is.html) {
        return Vec::new();
    }
    let inside = (old.tag(was.html) == new.tag(is.html))
        .then(|| changes(&Inside::element(was, old), &Inside::element(is, new), same))
        .flatten();
    let at = &new.place.at;
    let inside = inside.filter(|inside| size(inside) < at.len());
    inside.unwrap_or_else(|| vec![Change::Changed(at.clone(), old.place.at.clone())])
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
