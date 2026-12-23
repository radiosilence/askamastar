//! A page that is changed a little at a time, in every way that one can be, and some of which is parts.

use crate::drawn::Written;
use crate::drawn::browser::Numbers;
use crate::drawn::pages::Pages;
use crate::keep::keep;

/// How an item is written, with the others that are inside it after its text.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Element,
    /// With another attribute, too.
    Marked,
    /// With no `id`.
    Bare,
    /// As two elements.
    Two,
    /// With no element of its own.
    Text,
    /// What is in it is the browser's.
    Kept,
    /// Where space shows.
    Pre,
    Drawing,
    /// The end of it is left to be implied.
    Open,
}

const KINDS: [Kind; 13] = [
    Kind::Element,
    Kind::Element,
    Kind::Element,
    Kind::Element,
    Kind::Element,
    Kind::Marked,
    Kind::Bare,
    Kind::Two,
    Kind::Text,
    Kind::Kept,
    Kind::Pre,
    Kind::Drawing,
    Kind::Open,
];

/// How many names there are for elements, which is few enough for two to have the same now and then.
const NAMES: usize = 40;

/// About as many as there are on the page.
const ITEMS: usize = 24;

/// Of the six in twelve times that something is put there or taken away, how many it is something that is there already.
const COPIED: usize = 2;

#[derive(Clone)]
pub struct Item {
    kind: Kind,
    name: usize,
    text: usize,
    is_part: bool,
    /// Which part of the page it was before what is being done to that, if it was one.
    was: Option<usize>,
    inside: Vec<Self>,
}

impl Item {
    /// Something with nothing in it, which is what the page is made of at first.
    pub fn all() -> Self {
        Self {
            kind: Kind::Element,
            name: NAMES,
            text: 0,
            is_part: false,
            was: None,
            inside: Vec::new(),
        }
    }

    fn new(numbers: &mut Numbers) -> Self {
        Self {
            kind: KINDS[numbers.below(KINDS.len())],
            name: numbers.below(NAMES),
            text: numbers.below(3),
            is_part: numbers.below(2) == 0,
            ..Self::all()
        }
    }

    fn count(&self) -> usize {
        1 + self.inside.iter().map(Self::count).sum::<usize>()
    }

    /// Notes which part of the page each is, `next` being the first here. One in something that is kept is none.
    fn note(&mut self, next: &mut usize, is_kept: bool) {
        self.was = (self.is_part && !is_kept).then_some(*next);
        *next += usize::from(self.was.is_some());
        let is_kept = is_kept || self.kind == Kind::Kept;
        self.inside
            .iter_mut()
            .for_each(|item| item.note(next, is_kept));
    }

    /// Any of these, and which part of the page it was before is around that, or is it.
    fn any(&mut self, numbers: &mut Numbers) -> (&mut Self, Option<usize>) {
        fn nth<'a>(
            of: &'a mut Item,
            n: &mut usize,
            within: Option<usize>,
        ) -> Option<(&'a mut Item, Option<usize>)> {
            let within = of.was.or(within);
            if *n == 0 {
                return Some((of, within));
            }
            *n -= 1;
            of.inside.iter_mut().find_map(|item| nth(item, n, within))
        }
        let mut n = numbers.below(self.count());
        nth(self, &mut n, None).unwrap()
    }

    fn put(&mut self, new: Self, numbers: &mut Numbers) -> Option<usize> {
        let (item, within) = self.any(numbers);
        item.inside
            .insert(numbers.below(item.inside.len() + 1), new);
        within
    }

    /// Does a few things to it, and says for each which part of the page it was before has all of that in it.
    pub fn change(&mut self, numbers: &mut Numbers) -> Vec<Option<usize>> {
        self.note(&mut 0, false);
        let mut within = Vec::new();
        for _ in 0..=numbers.below(3) {
            let what = numbers.below(12);
            if what < 6 && self.count() < ITEMS {
                // Some are in two places at once.
                let mut new = Self::new(numbers);
                if what < COPIED {
                    let other = self.any(numbers).0;
                    if !other.is_all() {
                        new = other.clone();
                        new.forget();
                    }
                    within.push(self.put(new.clone(), numbers));
                }
                within.push(self.put(new, numbers));
                continue;
            }
            let (item, of) = self.any(numbers);
            within.push(of);
            let len = item.inside.len();
            match what {
                0..6 if len > 0 => {
                    let mut gone = item.inside.remove(numbers.below(len));
                    if what < COPIED {
                        // It is somewhere else from now on.
                        gone.forget();
                        within.push(self.put(gone, numbers));
                    }
                }
                6 if len > 0 => item.inside.rotate_left(numbers.below(len)),
                7 if len > 1 => item.inside.swap(0, 1),
                8 if !item.is_all() => item.kind = KINDS[numbers.below(KINDS.len())],
                9 if !item.is_all() => item.name = numbers.below(NAMES),
                _ => item.text = numbers.below(9),
            }
        }
        within
    }

    fn is_all(&self) -> bool {
        self.name == NAMES
    }

    /// It is new where it now is.
    fn forget(&mut self) {
        self.was = None;
        self.inside.iter_mut().for_each(Self::forget);
    }

    /// The one that was this part of the page.
    pub fn part(&self, was: usize) -> Option<&Self> {
        if self.was == Some(was) {
            return Some(self);
        }
        self.inside.iter().find_map(|item| item.part(was))
    }

    /// It as a part is drawn, with the others that are inside it.
    pub fn written(&self) -> Written {
        let mut pages = Pages::default();
        self.write_inner(&mut pages, false);
        pages.written()
    }

    /// The page with this on it.
    pub fn page(&self) -> Written {
        let mut pages = Pages::default();
        pages.html += "<body>";
        self.write_inner(&mut pages, false);
        pages.html += "<p>";
        pages.html += &"foot ".repeat(400);
        pages.html += "</p></body>";
        pages.written()
    }

    fn write(&self, to: &mut Pages, is_kept: bool) {
        if self.is_part {
            to.start_part(true);
        }
        self.write_inner(to, is_kept);
        if self.is_part {
            to.end_part();
        }
    }

    /// `is_kept` if it is in something that is. What is there has names of its own.
    fn write_inner(&self, to: &mut Pages, is_kept: bool) {
        let (text, name) = (self.text, self.name);
        let name = format!("{}{name}", if is_kept { "k" } else { "e" });
        let (start, end) = match self.kind {
            Kind::Element => (format!("<div id=\"{name}\">{text}"), "</div>"),
            Kind::Marked => (format!("<div class=\"a\" id=\"{name}\">{text}"), "</div>"),
            Kind::Bare => (format!("<div>{text}"), "</div>"),
            Kind::Two => (
                format!("<i id=\"{name}\">{text}</i><b id=\"{name}-b\">"),
                "</b>",
            ),
            Kind::Text => (format!("{text} "), ""),
            Kind::Kept => (format!("<div{}>{text}", keep(&name)), "</div>"),
            Kind::Pre => (format!("<pre id=\"{name}\">{text}  a"), "</pre>"),
            Kind::Drawing => (
                format!("<svg id=\"{name}\"><g id=\"{name}-g\"/>{text}"),
                "</svg>",
            ),
            Kind::Open => (format!("<div><p id=\"{name}\">{text}"), "</div>"),
        };
        to.html += &start;
        for (nth, item) in self.inside.iter().enumerate() {
            // Not between all of them, as between tags that are written on one line.
            to.html += ["", "\n  "][nth % 2];
            item.write(to, is_kept || self.kind == Kind::Kept);
        }
        to.html += end;
    }
}
