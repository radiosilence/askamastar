//! Lists of things that are inside one another, in the order they start, each followed by all that is inside it.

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

/// One of such a list. What it is moved by is added to where it is, and goes round for a move back.
pub trait Nested {
    fn place(&self) -> &Place;
    fn place_mut(&mut self) -> &mut Place;

    /// It is this much further on.
    fn shift(&mut self, by: usize) {
        shift(&mut self.place_mut().at, by);
    }

    /// Something inside it is this much longer.
    fn stretch(&mut self, by: usize) {
        stretch(&mut self.place_mut().at, by);
    }
}

pub fn shift(at: &mut Range<usize>, by: usize) {
    *at = at.start.wrapping_add(by)..at.end.wrapping_add(by);
}

pub fn stretch(at: &mut Range<usize>, by: usize) {
    at.end = at.end.wrapping_add(by);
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
    let (mut by, mut more) = (0_usize, 0_usize);
    for i in 0..swaps.len() {
        let next = swaps.get(i + 1).map_or(all.len(), |next| next.old.start);
        let swap = &mut swaps[i];
        for new in &mut swap.new {
            new.shift(swap.at.start.wrapping_add(by));
            let (place, first) = (new.place_mut(), swap.old.start.wrapping_add(more));
            place.next = place.next.wrapping_add(first);
            let around = place.around.map(|around| around.wrapping_add(first));
            place.around = around.or(swap.around);
        }
        let longer = swap.len.wrapping_sub(swap.at.len());
        let added = swap.new.len().wrapping_sub(swap.old.len());
        if longer != 0 || added != 0 {
            let mut around = swap.around;
            while let Some(outer) = around {
                all[outer].stretch(longer);
                let place = all[outer].place_mut();
                place.next = place.next.wrapping_add(added);
                around = place.around;
            }
        }
        by = by.wrapping_add(longer);
        more = more.wrapping_add(added);
        if by != 0 || more != 0 {
            for after in &mut all[swap.old.end..next] {
                after.shift(by);
                let place = after.place_mut();
                place.next = place.next.wrapping_add(more);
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
                    all.push(Place {
                        at: i..i,
                        next: 0,
                        around: None,
                    });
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
