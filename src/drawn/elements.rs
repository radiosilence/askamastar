//! The elements of a page that can be sent alone.
//!
//! Datastar finds what a patch is about by its `id`, so those are the elements that have one and are the only one that does.
//! One that this cannot be sure of, such as one whose end is left to be implied, is sent as part of what is around it.

use std::ops::Range;

use super::html::{TEXT, one_of, tag};
use super::markup::Markup;
use super::nested::{self, Swap, directly};
use super::read::{Element, Ids, Read, WHOLE};
use super::same::Same;

/// The elements of a page that can be sent alone.
#[derive(Clone, Debug)]
pub struct Elements {
    /// In the order they start.
    pub all: Vec<Element>,
    /// Every `id` on the page that is none of theirs: it is of what cannot be sent alone, or several have it. One that has
    /// gone since may still be here.
    taken: Ids<String>,
    /// Whether another could be sent alone if it were the only one with its `id`.
    is_doubled: bool,
}

/// The elements of some of a page as it now is, to take the place of those it had.
pub struct Reread {
    pub swap: Swap<Element>,
    taken: Ids<String>,
    is_doubled: bool,
}

impl Reread {
    /// `read` is to take the place of what is `at` this place in the page, which has the elements `old` in it and is itself
    /// inside `around`.
    fn new(read: Read<'_>, at: Range<usize>, old: Range<usize>, around: Option<usize>) -> Self {
        Self {
            swap: Swap {
                at,
                len: read.html.len(),
                old,
                around,
                new: read.all,
            },
            taken: owned(&read.taken),
            is_doubled: read.is_doubled,
        }
    }
}

fn owned(ids: &Ids<&str>) -> Ids<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

impl Elements {
    pub fn of(page: &Markup) -> Self {
        let read = Read::of(page, &(0..page.html.len()));
        Self {
            all: read.all,
            taken: owned(&read.taken),
            is_doubled: read.is_doubled,
        }
    }

    /// Those of `is`, given that these are those of `was`. Only what is between the ones that are the same is read, so that a
    /// row is not looked for among ten thousand others.
    pub fn next(&self, was: &Markup, is: &Markup, same: Same) -> Self {
        let Some(reread) = self.between(was, is, same) else {
            return Self::of(is);
        };
        let mut next = self.clone();
        next.swap(vec![reread]);
        next
    }

    /// Those between the ones that are the same. `None` if that takes reading what is around them too.
    fn between(&self, was: &Markup, is: &Markup, same: Same) -> Option<Reread> {
        let all = &self.all;
        // The innermost that has all of the change inside it.
        let mut around = all
            .partition_point(|element| element.inner.start <= same.before)
            .checked_sub(1);
        while let Some(Element { place, inner, .. }) = around.map(|around| &all[around])
            && (place.at.end <= same.before || inner.end < same.was_after)
        {
            around = place.around;
        }
        let (within, inner) = match around {
            None => (0..all.len(), 0..was.html.len()),
            Some(around) => {
                let Element { place, inner, .. } = &all[around];
                let name = tag(&was.html, place.at.start)?.name;
                if one_of(&WHOLE, name) || one_of(&TEXT, name) {
                    return None;
                }
                (around + 1..place.next, inner.clone())
            }
        };
        // The nearest directly inside that on either side of the change.
        let is_before = |of: &usize| all[*of].place.at.end <= same.before;
        let is_after = |of: &usize| all[*of].place.at.start >= same.was_after;
        let before = directly(all, within.clone()).take_while(is_before).last();
        let from = before.map_or(within.start, |before| all[before].place.next);
        let after = directly(all, from..within.end).find(is_after);
        let old = from..after.unwrap_or(within.end);
        let start = before.map_or(inner.start, |before| all[before].place.at.end);
        let end = after.map_or(inner.end, |after| all[after].place.at.start);

        let had = Read::of(was, &(start..end));
        let read = Read::of(is, &(start..end - same.was_after + same.is_after)).whole()?;
        self.added(was, &had, &old, &read)?;
        Some(Reread::new(read, start..end, old, around))
    }

    /// Those of `is`, to take the place of those in what is `at` this place in `was`, which these are those of. `None` if
    /// that takes reading what is around them too.
    ///
    /// `added` is each `id` that others which take a place at the same time have added.
    pub fn part(
        &self,
        was: &Markup,
        at: &Range<usize>,
        is: &Markup,
        added: &mut Ids<String>,
    ) -> Option<Reread> {
        let before = |end: usize| {
            self.all
                .partition_point(|element| element.place.at.start < end)
        };
        let old = before(at.start)..before(at.end);
        // If none is here, this could be in the middle of a drawing or a text.
        let around = self.all[old.clone()].first()?.place.around;
        let had = Read::of(was, at).whole()?;
        let read = Read::of(is, &(0..is.html.len())).whole()?;
        let mut ids = self.added(was, &had, &old, &read)?.into_iter();
        let is_alone = ids.all(|id| added.insert(id.to_owned()));
        is_alone.then(|| Reread::new(read, at.clone(), old, around))
    }

    /// Each `id` that comes to the page with `new`, in place of what it `had` there, `old` among that. `None` if that could
    /// make another than those the only one with its `id`, or one that is not.
    fn added<'a>(
        &self,
        was: &Markup,
        had: &Read<'_>,
        old: &Range<usize>,
        new: &Read<'a>,
    ) -> Option<Ids<&'a str>> {
        let is_taken = |id: &str| self.taken.contains(id);
        let mut gone = had.ids.difference(&new.ids);
        let mut alone = new.all.iter().map(|element| element.name(new.html));
        if alone.any(is_taken) || self.is_doubled && gone.any(|id| is_taken(id)) {
            return None;
        }
        let added = new.ids.difference(&had.ids).copied();
        let added: Ids<&str> = added.filter(|id| !is_taken(id)).collect();
        let mut others = self.all[..old.start].iter().chain(&self.all[old.end..]);
        let is_apart =
            added.is_empty() || !others.any(|element| added.contains(element.name(&was.html)));
        is_apart.then_some(added)
    }

    /// Puts those of each part in place of what it had.
    pub fn swap(&mut self, parts: Vec<Reread>) {
        let swaps = parts.into_iter().map(|part| {
            self.taken.extend(part.taken);
            self.is_doubled |= part.is_doubled;
            part.swap
        });
        nested::swap(&mut self.all, swaps.collect());
    }
}
