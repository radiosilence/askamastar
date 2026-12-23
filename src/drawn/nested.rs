//! Lists of things that are inside one another, in the order they start, each followed by all that is inside it.

use std::iter::successors;
use std::ops::Range;

/// Where one of a list is in it, and in the text it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// All of it.
    pub at: Range<usize>,
    /// The one after this and all those inside it.
    pub next: usize,
    /// The innermost that this is inside.
    pub around: Option<usize>,
}

impl Place {
    /// What is here, before it is worked out which are inside which.
    pub fn new(at: Range<usize>) -> Self {
        Self {
            at,
            next: 0,
            around: None,
        }
    }
}

/// One of such a list.
pub trait Nested {
    fn place(&self) -> &Place;
    fn place_mut(&mut self) -> &mut Place;

    /// It is this much further on.
    fn shift(&mut self, by: isize) {
        shift(&mut self.place_mut().at, by);
    }

    /// Something inside it is this much longer.
    fn stretch(&mut self, by: isize) {
        stretch(&mut self.place_mut().at, by);
    }
}

pub fn shift(at: &mut Range<usize>, by: isize) {
    at.start = at.start.strict_add_signed(by);
    at.end = at.end.strict_add_signed(by);
}

pub fn stretch(at: &mut Range<usize>, by: isize) {
    at.end = at.end.strict_add_signed(by);
}

/// Those that are directly inside of something, which has all of these inside it.
pub fn directly<T: Nested>(all: &[T], within: Range<usize>) -> impl Iterator<Item = usize> {
    let there = move |one: usize| (one < within.end).then_some(one);
    successors(there(within.start), move |one| {
        there(all[*one].place().next)
    })
}

/// How much more there is than there was.
pub fn more(was: usize, is: usize) -> isize {
    is.cast_signed() - was.cast_signed()
}

/// What is in some text that is to take the place of other text.
pub struct Swap<T> {
    /// Where the other text is.
    pub at: Range<usize>,
    /// How long the new one is.
    pub len: usize,
    /// Those that are in the other, by where they are in the list.
    pub old: Range<usize>,
    /// The innermost that both are inside.
    pub around: Option<usize>,
    /// Those that are in the new one, by where they are in that and among themselves.
    pub new: Vec<T>,
}

/// Does `swaps`, which are in order and apart from one another.
pub fn swap<T: Nested>(all: &mut Vec<T>, mut swaps: Vec<Swap<T>>) {
    let is_counted_anew = swaps.iter().any(|swap| swap.old.len() != swap.new.len());
    // How much further on what comes next is, in the text and in the list.
    let (mut by, mut count) = (0, 0);
    for i in 0..swaps.len() {
        let next = swaps.get(i + 1).map_or(all.len(), |next| next.old.start);
        let swap = &mut swaps[i];
        let first = swap.old.start.strict_add_signed(count);
        for new in &mut swap.new {
            new.shift(swap.at.start.cast_signed() + by);
            let place = new.place_mut();
            place.next += first;
            place.around = place.around.map(|around| around + first).or(swap.around);
        }
        let longer = more(swap.at.len(), swap.len);
        let added = more(swap.old.len(), swap.new.len());
        if (longer, added) != (0, 0) {
            let mut around = swap.around;
            while let Some(outer) = around {
                all[outer].stretch(longer);
                let place = all[outer].place_mut();
                place.next = place.next.strict_add_signed(added);
                around = place.around;
            }
        }
        by += longer;
        count += added;
        if (by, count) != (0, 0) {
            for after in &mut all[swap.old.end..next] {
                after.shift(by);
                let place = after.place_mut();
                place.next = place.next.strict_add_signed(count);
            }
        }
    }
    for swap in swaps.into_iter().rev() {
        all.splice(swap.old, swap.new);
    }
    if is_counted_anew {
        surround(all);
    }
}

/// Works out what each of `all` is inside, from where what is inside each ends in the list.
pub fn surround<T: Nested>(all: &mut [T]) {
    let mut around: Vec<usize> = Vec::new();
    for i in 0..all.len() {
        while around
            .pop_if(|outer| all[*outer].place().next <= i)
            .is_some()
        {}
        all[i].place_mut().around = around.last().copied();
        around.push(i);
    }
}

/// Works out which of `all` are inside which, from where each is in the text.
pub fn nest<T: Nested>(all: &mut [T]) {
    let mut around: Vec<usize> = Vec::new();
    for i in 0..all.len() {
        let start = all[i].place().at.start;
        while let Some(outer) = around.pop_if(|outer| all[*outer].place().at.end <= start) {
            all[outer].place_mut().next = i;
        }
        all[i].place_mut().around = around.last().copied();
        around.push(i);
    }
    let end = all.len();
    for outer in around {
        all[outer].place_mut().next = end;
    }
}

#[cfg(test)]
mod tests {
    use super::{Nested, Place, Swap, nest, surround, swap};

    impl Nested for Place {
        fn place(&self) -> &Place {
            self
        }
        fn place_mut(&mut self) -> &mut Place {
            self
        }
    }

    /// The brackets of `text`, each with all that is inside it.
    fn brackets(text: &str) -> Vec<Place> {
        let mut all = Vec::new();
        let mut open = Vec::new();
        for (i, c) in text.char_indices() {
            match c {
                '(' => {
                    open.push(all.len());
                    all.push(Place::new(i..i));
                }
                ')' => all[open.pop().unwrap()].at.end = i + 1,
                _ => {}
            }
        }
        nest(&mut all);
        all
    }

    #[test]
    fn those_in_new_text_take_the_place_of_those_in_the_old() {
        for (text, swaps) in [
            ("a(b)c", &[("(b)", "(bb)")][..]),
            ("((a)(b)(c))", &[("(b)", "(b(d)e)")]),
            ("((a)(b(d))(c))", &[("(b(d))", "")]),
            ("((a)(b)((c)))d(e)", &[("(a)", "(aa)"), ("(c)", "(c)(f)")]),
            ("((a)(b)((c)))d(e)", &[("(b)", "x"), ("(e)", "((e)(g))")]),
            ("(1)(2)(3)(4)", &[("(1)", "(a)"), ("(3)", "(b)")]),
        ] {
            let mut all = brackets(text);
            let of = swaps.iter().map(|(old, new)| {
                let start = text.find(old).unwrap();
                let at = start..start + old.len();
                let first = all.partition_point(|place| place.at.start < at.start);
                let last = all.partition_point(|place| place.at.start < at.end);
                Swap {
                    around: all[first].around,
                    old: first..last,
                    len: new.len(),
                    new: brackets(new),
                    at,
                }
            });
            let of = of.collect();
            swap(&mut all, of);
            let is = swaps.iter().fold(text.to_owned(), |text, (old, new)| {
                text.replacen(old, new, 1)
            });
            assert_eq!(all, brackets(&is), "{text} to {is}");
            let nested = all.clone();
            surround(&mut all);
            assert_eq!(all, nested);
        }
    }
}
