//! A page as it was drawn, and what turns one drawing into the next.

use std::collections::HashSet;
use std::fmt;
use std::hash::{BuildHasher as _, Hash as _, Hasher as _};
use std::mem;
use std::ops::Range;
use std::sync::Arc;

use askama::Values;
use askama_datastar::{ElementPatchMode, Html, PatchElements};
use foldhash::fast::FixedState;

use crate::elements::{Element, Elements, Same, is_blank};
use crate::keep::Markup;
use crate::nested::{self, Nested, Place, Swap};
use crate::part::AnyPart;
use crate::shown::{Found, Written};

/// What a page draws, or part of one. [`view`](macro@crate::view) implements it.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a view",
    note = "a view is a struct under `#[askamastar::view(\"template.html\")]`"
)]
pub trait View {
    /// Its markup, whole.
    ///
    /// # Errors
    ///
    /// The template's own.
    fn draw(&self) -> askama::Result<String>;

    /// Its markup, into the page that is being drawn, where a [`Part`](crate::Part) inside it can be told where it is.
    #[doc(hidden)]
    fn write(&self, page: &mut dyn fmt::Write, _: &dyn Values) -> askama::Result<()> {
        Ok(page.write_str(&self.draw()?)?)
    }
}

/// A page as it was drawn, or part of one.
#[derive(Clone)]
pub struct Drawn {
    pub markup: Markup,
    /// The parts in it.
    pub nodes: Vec<Node>,
    /// What it says, as a number: the same whenever and by whatever it is drawn.
    name: u64,
    /// Read once they are first needed.
    elements: Option<Elements>,
}

/// A [`Part`](crate::Part) in it.
#[derive(Clone)]
pub struct Node {
    /// The number by which it is told of a change.
    pub id: u64,
    pub part: Arc<dyn AnyPart>,
    pub place: Place,
    /// Whether there is no saying where it is, since it was written into something else first.
    pub is_loose: bool,
    /// Whether it can be asked if it has changed.
    pub is_known: bool,
    /// How many there are before it that are inside the same.
    nth: usize,
    name: u64,
}

impl Nested for Node {
    fn place(&self) -> &Place {
        &self.place
    }

    fn place_mut(&mut self) -> &mut Place {
        &mut self.place
    }
}

/// This many changes at once are told of one by one, however few of a page they are.
const FEW: usize = 128;

impl Drawn {
    /// What was `written`. Each part of it is given its number by `number`, which has to say whether it can be asked if it
    /// has changed too, and is told which the part is inside.
    pub fn of(
        written: Written,
        mut number: impl FnMut(&mut Found, Option<usize>) -> (u64, bool),
    ) -> Self {
        let (markup, found) = Markup::of(written);
        let mut nodes: Vec<Node> = Vec::with_capacity(found.len());
        let mut around: Vec<usize> = Vec::new();
        for (i, mut found) in found.into_iter().enumerate() {
            while around
                .pop_if(|outer| nodes[*outer].place.next <= i)
                .is_some()
            {}
            let around_this = around.last().copied();
            let (id, is_known) = number(&mut found, around_this);
            nodes.push(Node {
                id,
                part: found.part,
                is_loose: found.at.is_none(),
                is_known,
                place: Place {
                    at: found.at.unwrap_or_default(),
                    next: found.next,
                    around: around_this,
                },
                nth: 0,
                name: 0,
            });
            around.push(i);
        }
        let name = name(&markup.html, &mut nodes);
        Self {
            markup,
            nodes,
            name,
            elements: None,
        }
    }

    /// Names the page, the same for the same page whichever process drew it.
    pub fn version(&self) -> String {
        format!("{:016x}", self.name)
    }

    /// The page whole, for a browser. It has the address, if what it shows can change.
    pub fn whole(&self, live: Option<&str>) -> Html {
        self.markup.whole(&self.version(), live)
    }

    /// Makes it `now`, and says what a page showing it as it was is sent to show that, in order. Nothing if it does
    /// already.
    ///
    /// Both are compared from the outside in. Where the only difference between two elements is in the elements with an
    /// `id` inside them, those are what is sent; where there is any other, the element is, and in the end the page.
    /// So whatever is sent, the page it makes is this one, but for the space that is left where something was removed.
    ///
    /// The last event brings the version, so that a page that has only some of them is not taken for one that has all.
    pub fn next(&mut self, now: Self, live: &str) -> Vec<PatchElements> {
        let was = mem::replace(self, now);
        self.after(&was.markup, was.elements, live)
    }

    /// The same, where all that is new is the parts at these places among [`nodes`](Self::nodes), which are apart from one
    /// another and in order. Nothing else of the page is read, if each of them can be sent without what is around it.
    pub fn swap(&mut self, parts: Vec<(usize, Self)>, live: &str) -> Vec<PatchElements> {
        self.read();
        if parts.len() <= FEW
            && let Some((elements, sent)) = self.alone(&parts)
        {
            self.put(parts);
            if let Some(Elements { all, .. }) = &mut self.elements {
                nested::swap(all, elements);
            }
            return sent.events(self.version());
        }
        let (was, elements) = (self.markup.clone(), self.elements.take());
        self.put(parts);
        self.after(&was, elements, live)
    }

    fn read(&mut self) -> &Elements {
        let Markup { html, .. } = &self.markup;
        self.elements
            .get_or_insert_with(|| Elements::of(html, self.markup.ids_kept()))
    }

    /// What a page that showed `was` is sent.
    fn after(&mut self, was: &Markup, read: Option<Elements>, live: &str) -> Vec<PatchElements> {
        let read = read.unwrap_or_else(|| Elements::of(&was.html, was.ids_kept()));
        let is = &self.markup;
        let keeps_the_same = was.ids_kept().eq(is.ids_kept());
        let Some(same) = same(was.html.as_bytes(), is.html.as_bytes()) else {
            self.elements = keeps_the_same.then_some(read);
            return Vec::new();
        };
        let elements = if keeps_the_same {
            read.next(&was.html, is, same)
        } else {
            Elements::of(&is.html, is.ids_kept())
        };
        let (old, new) = (Text::of(was, &read), Text::of(is, &elements));
        let sent = match changes(&Inside::all(old), &Inside::all(new), same) {
            Some(changes) if size(&changes) < is.html.len() => {
                let mut sent = Sent::default();
                sent.add(&was.html, is, &changes);
                sent.events(self.version())
            }
            _ => vec![self.whole(Some(live)).patch().id(self.version())],
        };
        self.elements = Some(elements);
        sent
    }

    /// What is sent for each of `parts` alone, and the elements to take the place of those in it. `None` if one of them
    /// takes looking at what is around it.
    fn alone(&self, parts: &[(usize, Self)]) -> Option<(Vec<Swap<Element>>, Sent)> {
        let elements = self.elements.as_ref()?;
        let mut added = HashSet::default();
        let mut sent = Sent::default();
        let mut swaps = Vec::with_capacity(parts.len());
        for (node, part) in parts {
            let (was, is) = (&self.markup, &part.markup);
            let at = &self.nodes[*node].place.at;
            let Some(same) = same(was.html[at.clone()].as_bytes(), is.html.as_bytes()) else {
                if was.ids_kept_in(at.clone()).eq(is.ids_kept()) {
                    continue;
                }
                return None;
            };
            let same = Same {
                before: same.before + at.start,
                was_after: same.was_after + at.start,
                is_after: same.is_after,
            };
            let swap = elements.part(was, at, is, &mut added)?;
            let old = Text::of(was, elements);
            let new = Text {
                html: &is.html,
                elements: &swap.new,
            };
            let (within, all) = (swap.old.clone(), 0..swap.new.len());
            let changes = changes(
                &Inside::new(old, at.clone(), None, within),
                &Inside::new(new, 0..is.html.len(), None, all),
                same,
            )?;
            sent.add(&was.html, is, &changes);
            swaps.push(swap);
        }
        Some((swaps, sent))
    }

    /// Puts each of `parts` in its place, in the text and among the parts.
    fn put(&mut self, parts: Vec<(usize, Self)>) {
        let mut texts = Vec::with_capacity(parts.len());
        let mut swaps = Vec::with_capacity(parts.len());
        for (node, part) in parts {
            self.rename(node, part.name);
            let Place { at, next, .. } = self.nodes[node].place.clone();
            swaps.push(Swap {
                at: at.clone(),
                len: part.markup.html.len(),
                old: node + 1..next,
                around: Some(node),
                new: part.nodes,
            });
            texts.push((at, part.markup));
        }
        self.markup.swap(&texts);
        nested::swap(&mut self.nodes, swaps);
    }

    /// Gives a part the name of what it now says, and all that it is inside the name that makes theirs.
    fn rename(&mut self, node: usize, name: u64) {
        let (mut at, mut name) = (Some(node), name);
        while let Some(node) = at {
            let Node { nth, place, .. } = &self.nodes[node];
            let (nth, around) = (*nth, place.around);
            let was = mem::replace(&mut self.nodes[node].name, name);
            let outer = around.map_or(self.name, |around| self.nodes[around].name);
            name = outer
                .wrapping_sub(named(nth, was))
                .wrapping_add(named(nth, name));
            at = around;
        }
        self.name = name;
    }
}

/// Names `html`, which `nodes` are in, and each of those.
///
/// A name is of the text that is in no part, added to one of each part by its name and its place. So a part can be given
/// another without reading what is around it, and what it is all in is named as it would be if it were drawn again.
fn name(html: &str, nodes: &mut [Node]) -> u64 {
    for i in (0..nodes.len()).rev() {
        let Place { at, next, .. } = nodes[i].place.clone();
        if !nodes[i].is_loose {
            nodes[i].name = name_of(html, at, nodes, i + 1..next);
        }
    }
    name_of(html, 0..html.len(), nodes, 0..nodes.len())
}

fn name_of(html: &str, at: Range<usize>, nodes: &mut [Node], within: Range<usize>) -> u64 {
    let mut own = FixedState::default().build_hasher();
    let (mut from, mut node, mut nth, mut parts) = (at.start, within.start, 0, 0_u64);
    while node < within.end {
        let part = &mut nodes[node];
        if !part.is_loose {
            html[from..part.place.at.start].hash(&mut own);
            from = part.place.at.end;
            part.nth = nth;
            parts = parts.wrapping_add(named(nth, part.name));
            nth += 1;
        }
        node = part.place.next;
    }
    html[from..at.end].hash(&mut own);
    own.finish().wrapping_add(parts)
}

fn named(nth: usize, name: u64) -> u64 {
    FixedState::default().hash_one((nth, name))
}

/// What a page is sent, as it is gathered.
#[derive(Default)]
struct Sent {
    removed: Vec<String>,
    /// By what the browser has to be reading for each to be an element: it drops a `<tr>` that comes after a `<p>`.
    swapped: Vec<(&'static str, String)>,
    added: Vec<PatchElements>,
}

impl Sent {
    fn add(&mut self, was: &str, is: &Markup, changes: &[Change]) {
        for change in changes {
            match change {
                Change::Removed(id) => self.removed.push(by_id(&was[id.clone()])),
                Change::Added(at, mode, id) => {
                    let added = Html::trusted(is.drawn(at.clone())).patch();
                    let id = by_id(&is.html[id.clone()]);
                    self.added.push(added.selector(id).mode(*mode));
                }
                Change::Changed(at) => {
                    let html = is.drawn(at.clone());
                    let inside = read_inside(&html);
                    let mut swapped = self.swapped.iter_mut();
                    match swapped.find(|(other, _)| *other == inside) {
                        Some((_, together)) => together.push_str(&html),
                        None => self.swapped.push((inside, html)),
                    }
                }
            }
        }
    }

    /// In order: one that moved from one list to another has left the first before it is put in the second.
    fn events(self, version: String) -> Vec<PatchElements> {
        let mut events = Vec::new();
        if !self.removed.is_empty() {
            events.push(PatchElements::new_remove(self.removed.join(",")));
        }
        let swapped = self.swapped.into_iter();
        events.extend(swapped.map(|(_, html)| Html::trusted(html).patch()));
        events.extend(self.added);
        if let Some(last) = events.pop() {
            events.push(last.id(version));
        }
        events
    }
}

/// What an element is only read inside of, if anything, by its name.
fn read_inside(html: &str) -> &'static str {
    let name = html[1..].split(|c: char| !c.is_ascii_alphanumeric());
    match &*name.take(1).collect::<String>().to_ascii_lowercase() {
        "td" | "th" => "tr",
        "tr" => "tbody",
        "tbody" | "thead" | "tfoot" | "caption" | "colgroup" => "table",
        "col" => "colgroup",
        _ => "",
    }
}

/// How much of two pages is the same. `None` if all of both is.
fn same(was: &[u8], is: &[u8]) -> Option<Same> {
    /// Compared this much at a time, which is many times faster than by the byte.
    const CHUNK: usize = 64;
    if was == is {
        return None;
    }
    let chunks = was.as_chunks::<CHUNK>().0.iter().zip(is.as_chunks().0);
    let mut before = chunks.take_while(|(a, b)| a == b).count() * CHUNK;
    let bytes = was[before..].iter().zip(&is[before..]);
    before += bytes.take_while(|(a, b)| a == b).count();

    let (was_left, is_left) = (&was[before..], &is[before..]);
    let chunks =
        (was_left.as_rchunks::<CHUNK>().1.iter().rev()).zip(is_left.as_rchunks().1.iter().rev());
    let mut after = chunks.take_while(|(a, b)| a == b).count() * CHUNK;
    let bytes = (was_left[..was_left.len() - after].iter().rev())
        .zip(is_left[..is_left.len() - after].iter().rev());
    after += bytes.take_while(|(a, b)| a == b).count();
    Some(Same {
        before,
        was_after: was.len() - after,
        is_after: is.len() - after,
    })
}

/// A selector for an `id` that needs no escaping.
fn by_id(id: &str) -> String {
    format!("[id=\"{id}\"]")
}

/// Something to be done to the page as it was.
enum Change {
    /// The element with this `id`, by where that is in the page as it was.
    Removed(Range<usize>),
    /// This is to be put before, after or inside the element with this `id`.
    Added(Range<usize>, ElementPatchMode, Range<usize>),
    /// This is to take the place of the element with its `id`.
    Changed(Range<usize>),
}

/// About as many bytes as it takes to say `changes`.
fn size(changes: &[Change]) -> usize {
    let size = |change: &Change| match change {
        Change::Removed(id) => id.len() + 8,
        Change::Added(at, _, id) => at.len() + id.len() + 120,
        Change::Changed(at) => at.len(),
    };
    changes.iter().map(size).sum()
}

/// Some text, and the elements of it that have an `id`.
#[derive(Clone, Copy)]
struct Text<'a> {
    html: &'a str,
    elements: &'a [Element],
}

impl<'a> Text<'a> {
    fn of(markup: &'a Markup, read: &'a Elements) -> Self {
        Self {
            html: &markup.html,
            elements: &read.all,
        }
    }
}

/// What is inside an element, a part or the page.
struct Inside<'a> {
    page: Text<'a>,
    at: Range<usize>,
    /// The element's `id`, if it is one.
    id: Option<&'a Range<usize>>,
    /// Those with an `id` directly inside.
    elements: Vec<&'a Element>,
    /// How many are inside those as well.
    all: usize,
}

impl<'a> Inside<'a> {
    fn all(page: Text<'a>) -> Self {
        Self::new(page, 0..page.html.len(), None, 0..page.elements.len())
    }

    fn element(page: Text<'a>, element: &'a Element) -> Self {
        let start = element.place.at.start;
        let first = page.elements.partition_point(|e| e.place.at.start <= start);
        let within = first..element.place.next;
        Self::new(page, element.inner.clone(), Some(&element.id), within)
    }

    fn new(
        page: Text<'a>,
        at: Range<usize>,
        id: Option<&'a Range<usize>>,
        within: Range<usize>,
    ) -> Self {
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
            id,
            elements,
            all,
        }
    }

    fn id_of(&self, element: usize) -> Option<&'a str> {
        let element = self.elements.get(element)?;
        Some(&self.page.html[element.id.clone()])
    }

    fn ids(&self) -> HashSet<&'a str, FixedState> {
        (0..self.elements.len())
            .filter_map(|i| self.id_of(i))
            .collect()
    }

    /// The `id` to put an element inside of this by. `None` for a `<tr>` in a `<table>`, which a browser reading the page puts
    /// in a `<tbody>` nobody wrote.
    fn around(&self, element: usize) -> Option<Range<usize>> {
        let id = self.id?;
        let html = self.page.html;
        let tag = &html[html[..id.start].rfind('<')?..];
        let is_table = tag.get(..6)?.eq_ignore_ascii_case("<table");
        let row = read_inside(&html[self.elements[element].place.at.clone()]) == "tbody";
        (!(is_table && row)).then(|| id.clone())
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
fn changes(was: &Inside<'_>, is: &Inside<'_>, same: Same) -> Option<Vec<Change>> {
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
        let (old_html, new_html) = (was.page.html, is.page.html);
        let (old_at, new_at) = (&old.place.at, &new.place.at);
        let untouched = old_at.end <= same.before || old_at.start >= same.was_after;
        if !untouched && old_html[old_at.clone()] != new_html[new_at.clone()] {
            let same_tag =
                old_html[old_at.start..old.inner.start] == new_html[new_at.start..new.inner.start];
            let inside = same_tag
                .then(|| {
                    let was = Inside::element(was.page, old);
                    (was, Inside::element(is.page, new))
                })
                .and_then(|(was, is)| self::changes(&was, &is, same));
            match inside {
                Some(inside) if size(&inside) < new_at.len() => changes.extend(inside),
                _ => changes.push(Change::Changed(new_at.clone())),
            }
        }
        i += 1;
        j += 1;
    }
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

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::{Drawn, read_inside, version};
    use crate::elements::Elements;
    use crate::keep::{Markup, keep};

    /// A browser: `html` after each event, by what Datastar does with it.
    fn apply(html: &str, event: &str) -> String {
        let line = |name: &str| {
            let of = event.lines().filter_map(|line| line.strip_prefix("data: "));
            let of: Vec<_> = of.filter_map(|line| line.strip_prefix(name)).collect();
            (!of.is_empty()).then(|| of.join("\n"))
        };
        let (mode, elements) = (line("mode "), line("elements ").unwrap_or_default());
        if elements.contains("</body>") {
            return elements;
        }
        let find = |html: &str, id: &str| {
            let mut all = Elements::of(html, &[]).all.into_iter();
            let element = all.find(|element| &html[element.id.clone()] == id);
            element.unwrap_or_else(|| panic!("no {id} in {html}"))
        };
        let mut html = html.to_owned();
        let ids = line("selector ").unwrap_or_default();
        let mut ids = ids
            .split(',')
            .map(|id| id.trim_start_matches("[id=\"").trim_end_matches("\"]"));
        match mode.as_deref() {
            Some("remove") => {
                for id in ids {
                    html.replace_range(find(&html, id).at, "");
                }
            }
            Some(mode) => {
                let element = find(&html, ids.next().unwrap());
                let at = match mode {
                    "before" => element.at.start,
                    "after" => element.at.end,
                    "prepend" => element.inner.start,
                    "append" => element.inner.end,
                    other => panic!("{other}"),
                };
                html.insert_str(at, &elements);
            }
            None => {
                let mut next = 0;
                let all = Elements::of(&elements, &[]).all;
                let first = read_inside(&elements);
                while let Some(element) = all.get(next) {
                    let inside = read_inside(&elements[element.at.clone()]);
                    assert_eq!(inside, first, "a browser drops it from {elements}");
                    let was = find(&html, &elements[element.id.clone()]).at;
                    html.replace_range(was, &elements[element.at.clone()]);
                    next = element.next;
                }
            }
        }
        html
    }

    /// The events that take a page from `was` to `is`, checked to do that.
    fn sent(was: &str, is: &str) -> Vec<String> {
        let (now, events) = Drawn::new(Markup::new(was.to_owned()))
            .next(Markup::new(is.to_owned()))
            .unwrap();
        assert_eq!(now.markup.drawn(0..now.markup.html.len()), is);
        assert_eq!(
            now.elements,
            Elements::of(is, &[]),
            "read as if afresh, from {was}"
        );
        let events: Vec<String> = events
            .iter()
            .map(|event| event.as_datastar_event().to_string())
            .collect();
        let shown = events
            .iter()
            .fold(was.to_owned(), |html, event| apply(&html, event));
        // Where something was removed, the space on both sides of it is left.
        let spaced = |html: &str| html.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(spaced(&shown), spaced(is), "from {was}\nby {events:#?}");
        // Not in one of these, where it shows.
        let kept = |html: &str| -> Vec<String> {
            let of = html.split("<pre>").skip(1);
            of.map(|of| of.split("</pre>").next().unwrap().to_owned())
                .collect()
        };
        assert_eq!(kept(&shown), kept(is), "from {was}\nby {events:#?}");
        let id = format!("id: {}", version(is));
        for (i, event) in events.iter().enumerate() {
            assert_eq!(
                event.contains(&id),
                i + 1 == events.len(),
                "only the last has it"
            );
        }
        events
    }

    /// Only what is said of the elements.
    fn said(was: &str, is: &str) -> Vec<String> {
        let events = sent(was, is).into_iter().map(|event| {
            let lines = event.lines().filter_map(|line| line.strip_prefix("data: "));
            let lines: Vec<_> = lines
                .map(|line| line.trim_start_matches("elements "))
                .collect();
            lines.join("|")
        });
        events.collect()
    }

    fn page(count: &str, rows: &[(u32, &str)]) -> String {
        let mut html = format!("<body><b id=\"count\">{count}</b><ul id=\"list\">");
        for (id, text) in rows {
            write!(html, "\n  <li id=\"r{id}\">{text}</li>").unwrap();
        }
        html + "\n</ul><p>foot, which is long enough that a page is more to send than a row is</p></body>"
    }

    #[test]
    fn what_changed_is_sent_and_nothing_around_it() {
        let was = page("1", &[(1, "a"), (2, "b"), (3, "c")]);
        let said = |count, rows: &[(u32, &str)]| said(&was, &page(count, rows));
        assert_eq!(
            said("2", &[(1, "a"), (2, "x"), (3, "c")]),
            ["<b id=\"count\">2</b><li id=\"r2\">x</li>"]
        );
        assert_eq!(
            said("1", &[(1, "a"), (3, "c")]),
            ["selector [id=\"r2\"]|mode remove"]
        );
    }

    #[test]
    fn what_is_kept_is_not_a_change_and_comes_with_what_is_new() {
        let long = "a row that is longer than what is said of where to put another".repeat(3);
        let row = |id: u32, kept: &str| {
            format!(
                "<li id=\"r{id}\"><b{}>{kept}</b>{long}</li>",
                keep(format!("at-{id}"))
            )
        };
        let foot = "foot ".repeat(60);
        let page = |rows: &[String]| {
            let rows = rows.concat();
            Markup::new(format!(
                "<body><ul id=\"list\">{rows}</ul><p>{foot}</p></body>"
            ))
        };
        let was = Drawn::new(page(&[row(1, "12:00")]));
        assert!(was.next(page(&[row(1, "12:01")])).is_none());
        let (_, events) = was.next(page(&[row(1, "12:01"), row(2, "new")])).unwrap();
        let [event] = &events[..] else {
            panic!("{events:?}")
        };
        let said = event.as_datastar_event().to_string();
        assert!(said.contains(&row(2, "new")), "{said}");
        assert!(!said.contains("12:0"), "{said}");
    }

    #[test]
    fn what_was_added_is_put_where_it_goes() {
        let long = "a row that is longer than what is said of where to put another".repeat(3);
        let rows = |ids: &[u32]| page("1", &ids.iter().map(|id| (*id, &*long)).collect::<Vec<_>>());
        for (ids, whereabouts) in [
            (
                &[9, 1, 2, 3][..],
                &["selector [id=\"list\"]|mode prepend"][..],
            ),
            (&[1, 9, 2, 3], &["selector [id=\"r1\"]|mode after"]),
            (&[1, 2, 3, 8, 9], &["selector [id=\"r3\"]|mode after"]),
            (
                &[9, 1, 3],
                &[
                    "selector [id=\"r2\"]|mode remove",
                    "selector [id=\"list\"]|mode prepend",
                ],
            ),
        ] {
            let said = said(&rows(&[1, 2, 3]), &rows(ids));
            assert_eq!(said.len(), whereabouts.len());
            for (said, whereabouts) in said.iter().zip(whereabouts) {
                assert!(said.starts_with(whereabouts), "{said}");
            }
        }
    }

    #[test]
    fn a_change_outside_every_part_sends_what_is_around_it() {
        let was = page("1", &[(1, "a"), (2, "b")]);
        let is = was.replace("foot", "new");
        assert_eq!(said(&was, &is).len(), 1);
        assert!(said(&was, &is)[0].starts_with("<body>"));
        let is = was.replace("<ul id=\"list\">", "<ul id=\"list\" class=\"x\">");
        assert!(said(&was, &is)[0].starts_with("<ul id=\"list\" class=\"x\">"));
        let is = page("1", &[(2, "b"), (1, "a")]);
        assert!(
            said(&was, &is)[0].starts_with("<ul id=\"list\">"),
            "another order"
        );
    }

    #[test]
    fn many_rows_that_changed_are_sent_as_their_list() {
        let rows = |changed: u32| {
            let rows = (0..200).map(|id| (id, if id < changed { "new" } else { "old" }));
            page("1", &rows.collect::<Vec<_>>())
        };
        assert!(said(&rows(0), &rows(128))[0].starts_with("<li id=\"r0\">"));
        assert!(said(&rows(0), &rows(129))[0].starts_with("<ul id=\"list\">"));
        let all = page("1", &(0..200).map(|id| (id, "a")).collect::<Vec<_>>());
        let from = |id| page("1", &(id..200).map(|id| (id, "a")).collect::<Vec<_>>());
        assert!(said(&all, &from(128))[0].ends_with("mode remove"));
        assert!(said(&all, &from(129))[0].starts_with("<ul id=\"list\">"));
    }

    #[test]
    fn a_row_of_a_table_is_not_sent_after_what_is_not_one() {
        let page = |n: u32| {
            let foot = "long ".repeat(60);
            format!(
                "<body><b id=\"count\">{n}</b><table><caption id=\"c\">{n}</caption><tbody><tr id=\"r1\"><td>{n}</td></tr>\
                 <tr id=\"r2\"><td>{n}</td></tr><tr id=\"r3\"><td id=\"cell\">{n}</td></tr></tbody></table><p>{foot}</p></body>"
            )
        };
        assert_eq!(
            said(&page(1), &page(2)),
            [
                "<b id=\"count\">2</b>",
                "<caption id=\"c\">2</caption>",
                "<tr id=\"r1\"><td>2</td></tr><tr id=\"r2\"><td>2</td></tr>",
                "<td id=\"cell\">2</td>",
            ]
        );

        let foot = "long ".repeat(60);
        let table =
            |rows: &str| format!("<body><table id=\"t\">{rows}</table><p>{foot}</p></body>");
        let (one, two) = (
            "<tr id=\"r1\"></tr>",
            "<tr id=\"r2\"></tr><tr id=\"r1\"></tr>",
        );
        assert!(said(&table(one), &table(two))[0].starts_with("<table id=\"t\">"));
    }

    #[test]
    fn space_that_shows_is_not_taken_for_what_a_part_left() {
        let page = |pre: &str, after: &str| {
            let foot = "long ".repeat(60);
            format!(
                "<body><div id=\"all\"><i id=\"a\">a</i> <pre>{pre}</pre> {after}</div>{foot}</body>"
            )
        };
        let row = "<i id=\"b\">b</i> ";
        assert!(said(&page("a b", row), &page("a b", ""))[0].ends_with("mode remove"));
        assert!(said(&page("a b", row), &page("a\nb", ""))[0].starts_with("<div id=\"all\">"));
        assert!(said(&page("a b", ""), &page("a\nb", row))[0].starts_with("<div id=\"all\">"));
    }

    /// The browser would put it in the one that is kept, which is found first.
    #[test]
    fn an_element_whose_id_is_also_in_what_is_kept_is_not_sent_alone() {
        let page = |error: &str| {
            let sheet = keep("sheet");
            Markup::new(format!(
                "<body><div{sheet}><p id=\"error\"></p></div><main id=\"main\"><p id=\"error\">{error}</p>{}</main></body>",
                "a".repeat(500)
            ))
        };
        let (_, events) = Drawn::new(page("")).next(page("no")).unwrap();
        let sent = events[0].as_datastar_event();
        assert!(sent.to_string().contains("<main id=\"main\">"), "{sent}");
    }

    #[test]
    fn a_page_that_is_the_same_is_sent_nothing() {
        let was = page("1", &[(1, "a")]);
        let was = Markup::new(was);
        assert!(Drawn::new(was.clone()).next(was).is_none());
    }

    #[test]
    fn a_part_that_moves_to_another_list_is_in_one_of_them() {
        let of = |a: &str, b: &str| {
            let foot = "long ".repeat(60);
            format!("<body><ul id=\"a\">{a}</ul><ul id=\"b\">{b}</ul><p>{foot}</p></body>")
        };
        let (x, y, z) = (
            "<li id=\"x\">1</li>",
            "<li id=\"y\">2</li>",
            "<li id=\"z\">3</li>",
        );
        sent(&of(&[x, y].concat(), z), &of(y, &[x, z].concat()));
        sent(
            &of(&[x, y].concat(), z),
            &of(&["new", y].concat(), &[z, x].concat()),
        );
        sent(&of(x, z), &of("none", &[x, z].concat()));
    }

    /// Pages that differ in every way at once, from numbers that are the same each time.
    #[test]
    fn whatever_changes_the_page_ends_as_it_is() {
        struct Numbers(u64);
        impl Numbers {
            fn below(&mut self, n: usize) -> usize {
                self.0 = self
                    .0
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                usize::try_from(self.0 >> 33).unwrap() % n
            }
        }
        fn list(numbers: &mut Numbers, ids: &mut Vec<u32>, depth: u32) -> String {
            let mut html = String::new();
            for _ in 0..numbers.below(6) {
                match numbers.below(9) {
                    0 => html += "text",
                    8 => html += ["<pre>a b</pre>", "<pre>a\nb</pre>"][numbers.below(2)],
                    1 => html += "<br>",
                    2 => html += "<hr class=\"a\"> ",
                    _ if ids.is_empty() => {}
                    _ => {
                        // Near the first, so that most stay in order.
                        let id = ids.remove(numbers.below(3).min(ids.len() - 1));
                        let inside = if depth > 0 && numbers.below(2) == 0 {
                            list(numbers, ids, depth - 1)
                        } else {
                            numbers.below(3).to_string()
                        };
                        let tag = ["", " class=\"b\""][usize::from(numbers.below(9) == 0)];
                        write!(html, "\n<div id=\"e{id}\"{tag}>{inside}</div>").unwrap();
                    }
                }
            }
            html
        }
        let mut numbers = Numbers(7);
        let mut pages = (0..4000).map(|_| {
            let inside = list(&mut numbers, &mut (0..12).collect(), 2);
            let foot = "long ".repeat(200);
            format!("<body><div id=\"all\">{inside}</div><p>{foot}</p></body>")
        });
        let mut was = pages.next().unwrap();
        let mut whole = 0;
        for is in pages {
            if is != was {
                whole += usize::from(sent(&was, &is)[0].contains("</body>"));
            }
            was = is;
        }
        assert_eq!(whole, 0, "there is always an element around what changed");
    }
}
