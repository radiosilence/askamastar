//! The elements of a page that can be sent alone.
//!
//! Datastar finds what a patch is about by its `id`, so those are the elements that have one and are the only one that does.
//! One that this cannot be sure of, such as one whose end is left to be implied, is sent as part of what is around it.

use std::ops::Range;

use super::html::{TEXT, one_of, tag};
use super::markup::Markup;
use super::nested::{self, Nested as _, Swap, directly, nest};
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
}

impl Reread {
    /// `read` is to take the place of what is `at` this place in the page, which has the elements `old` in it and is itself
    /// inside `around`.
    fn new(read: Read<'_>, at: Range<usize>, old: Range<usize>, around: Option<usize>) -> Self {
        let Read {
            html,
            mut all,
            taken,
            ..
        } = read;
        nest(&mut all);
        let len = html.len();
        Self {
            swap: Swap {
                at,
                len,
                old,
                around,
                new: all,
            },
            taken: owned(&taken),
        }
    }
}

fn owned(ids: &Ids<&str>) -> Ids<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

impl Elements {
    pub fn of(page: &Markup) -> Self {
        let Read {
            html,
            mut all,
            mut taken,
            ..
        } = Read::of(page, &(0..page.html.len()));
        let mut ids: Ids<&str> = Ids::default();
        ids.reserve(all.len());
        let mut is_doubled = false;
        for element in &all {
            let id = element.name(html);
            if taken.contains(id) || !ids.insert(id) {
                taken.insert(id);
                is_doubled = true;
            }
        }
        all.retain(|element| !taken.contains(element.name(html)));
        nest(&mut all);
        Self {
            all,
            taken: owned(&taken),
            is_doubled,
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
        if self.is_doubled {
            return None;
        }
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

        let read = Read::of(is, &(start..end - same.was_after + same.is_after)).whole()?;
        self.added(was, old.clone(), &read)?;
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
        // If the page has each element that is read here, this is not in the middle of a tag, a drawing or a text.
        let read_alone = Read::of(was, at).whole()?.all;
        if old.is_empty() || old.len() != read_alone.len() {
            return None;
        }
        let read = Read::of(is, &(0..is.html.len())).whole()?;
        let ids = self.added(was, old.clone(), &read)?;
        if !ids.into_iter().all(|id| added.insert(id.to_owned())) {
            return None;
        }
        let around = self.all[old.start].place.around;
        Some(Reread::new(read, at.clone(), old, around))
    }

    /// Each `id` that comes to the page with `new`, in place of `old`. `None` if one of those that can be sent alone would
    /// not be the only one with its own.
    fn added<'a>(&self, was: &Markup, old: Range<usize>, new: &Read<'a>) -> Option<Ids<&'a str>> {
        let mut added = new.ids();
        let is_taken = |id: &&str| new.taken.contains(id) || self.taken.contains(*id);
        if added.len() < new.all.len() || added.iter().any(is_taken) {
            return None;
        }
        let name = |element: &Element| element.name(&was.html);
        let gone: Ids<&str> = self.all[old.clone()].iter().map(name).collect();
        added.retain(|id| !gone.contains(id));
        let taken = new.taken.iter().filter(|id| !self.taken.contains(**id));
        added.extend(taken);
        let mut others = self.all[..old.start].iter().chain(&self.all[old.end..]);
        let is_apart = added.is_empty() || !others.any(|element| added.contains(name(element)));
        is_apart.then_some(added)
    }

    /// Puts those of each part in place of what it had.
    pub fn swap(&mut self, parts: Vec<Reread>) {
        let swaps = parts.into_iter().map(|part| {
            self.taken.extend(part.taken);
            part.swap
        });
        nested::swap(&mut self.all, swaps.collect());
    }
}
