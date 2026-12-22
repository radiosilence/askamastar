//! What is drawn for a page, with where in it each part is, and what an open page shows, for a load that takes parts of it
//! as they are.
//!
//! A part writes itself into the middle of whatever template it is in, and only the text as a whole knows how far along
//! that is. So what a page is drawn into counts what is written, beside the call that draws it, as the page is in
//! [`here`](crate::here).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ops::Range;
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use askama::NO_VALUES;
use foldhash::fast::FixedState;
use smallvec::SmallVec;

use crate::changes::{Told, lock};
use crate::here::{Here, within};
use crate::part::{AnyPart, Of, key, same};
use crate::view::Drawn;
use crate::{Changes, Part, View};

/// A view as it was drawn.
pub struct Written {
    pub html: String,
    pub found: Vec<Found>,
}

/// A part in it, in the order they start, each followed by those inside it.
pub struct Found {
    pub part: Arc<dyn AnyPart>,
    /// `None` if it was written into something else that was then written here, which may have changed it.
    pub at: Option<Range<usize>>,
    /// The one after this and all those inside it.
    pub next: usize,
    /// How it was loaded, unless that was with what is around it.
    pub loaded: Option<Loaded>,
    /// Which part of the open page it is, if it is as that has it.
    pub same: Option<usize>,
}

impl Found {
    /// What it follows. This takes it, if it was asked for as the part was loaded.
    pub fn changes(&mut self) -> Option<Changes> {
        let asked = self.loaded.as_mut();
        asked
            .and_then(|loaded| loaded.changes.take())
            .or_else(|| self.part.changes())
    }
}

/// How a part was loaded by itself.
pub struct Loaded {
    pub began: Instant,
    /// What it follows, asked for before it was loaded. `None` if the page has it, and follows that already.
    pub changes: Option<Changes>,
}

/// Something to be drawn into.
struct Out {
    html: String,
    noted: Rc<Noted>,
}

/// What is noted of a drawing as it is made.
#[derive(Default)]
struct Noted {
    /// Where in memory the [`Out`] is. What is handed that to write to writes straight into the page.
    out: Cell<usize>,
    written: Cell<usize>,
    found: RefCell<Vec<Found>>,
}

impl fmt::Write for Out {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.html.push_str(text);
        self.noted.written.set(self.html.len());
        Ok(())
    }
}

thread_local! {
    static NOTED: RefCell<Option<Rc<Noted>>> = const { RefCell::new(None) };
}

/// Draws `view`, which is about `room` long, on the page that is `here`.
pub fn draw(here: Here, view: &dyn View, room: usize) -> askama::Result<Written> {
    /// Puts back what was there, a panic in a template included.
    struct Restore(Option<Rc<Noted>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            NOTED.set(self.0.take());
        }
    }
    let noted = Rc::new(Noted::default());
    let mut out = Out {
        html: String::with_capacity(room + room / 8),
        noted: Rc::clone(&noted),
    };
    noted.out.set(address(&out));
    let _restore = Restore(NOTED.replace(Some(Rc::clone(&noted))));
    within(here, || view.write(&mut out, NO_VALUES))?;
    Ok(Written {
        html: out.html,
        found: noted.found.take(),
    })
}

fn address(of: &dyn fmt::Write) -> usize {
    std::ptr::from_ref(of).addr()
}

impl Noted {
    /// How much is written, if it is straight into the page that `dest` writes.
    fn start(&self, dest: &dyn fmt::Write) -> Option<usize> {
        (address(dest) == self.out.get()).then(|| self.written.get())
    }
}

/// Writes a part, by `write`, noting where it is.
pub fn place(
    dest: &mut dyn fmt::Write,
    part: Arc<dyn AnyPart>,
    loaded: Option<Loaded>,
    write: impl FnOnce(&mut dyn fmt::Write) -> askama::Result<()>,
) -> askama::Result<()> {
    let Some(noted) = NOTED.with_borrow(Clone::clone) else {
        return write(dest);
    };
    let start = noted.start(dest);
    let first = noted.found.borrow().len();
    noted.found.borrow_mut().push(Found {
        part,
        at: None,
        next: 0,
        loaded,
        same: None,
    });
    write(dest)?;
    let mut found = noted.found.borrow_mut();
    let next = found.len();
    found[first].next = next;
    found[first].at = start.map(|start| start..noted.written.get());
    Ok(())
}

/// What an open page shows while it, or some of it, is loaded again.
pub struct Shown {
    pub drawn: Arc<Drawn>,
    /// Those that this is the load for, or that have been told of a change since it began and are loaded in it.
    due: Mutex<HashSet<u64, FixedState>>,
    told: Arc<Told>,
    by_key: OnceLock<HashMap<u64, SmallVec<[usize; 1]>, FixedState>>,
}

impl Shown {
    pub fn new(drawn: Arc<Drawn>, due: HashSet<u64, FixedState>, told: Arc<Told>) -> Self {
        Self {
            drawn,
            due: Mutex::new(due),
            told,
            by_key: OnceLock::new(),
        }
    }

    /// The parts of the page that are likely to be the one with this key.
    fn with_key(&self, key: u64) -> &[usize] {
        let by_key = self.by_key.get_or_init(|| {
            let mut by_key: HashMap<u64, SmallVec<[usize; 1]>, FixedState> = HashMap::default();
            by_key.reserve(self.drawn.nodes.len());
            for (i, node) in self.drawn.nodes.iter().enumerate() {
                by_key.entry(node.part.key()).or_default().push(i);
            }
            by_key
        });
        by_key.get(&key).map_or(&[], SmallVec::as_slice)
    }

    /// Which part of the page `part` is, with that one.
    pub fn find_same<P: Part>(&self, part: &P) -> Option<(Arc<Of<P>>, usize)> {
        let mut nodes = self.with_key(key(part)).iter();
        nodes.find_map(|&node| Some((same(&self.drawn.nodes[node].part, part)?, node)))
    }

    /// Which part of the page `part` is, the one at `likely` if it is that.
    pub fn find(&self, part: &dyn AnyPart, likely: usize) -> Option<usize> {
        let is = |node: usize| part.is(&*self.drawn.nodes[node].part);
        if likely < self.drawn.nodes.len() && is(likely) {
            return Some(likely);
        }
        let mut nodes = self.with_key(part.key()).iter();
        nodes.find(|&&node| is(node)).copied()
    }

    /// Whether the page has this part as it would be loaded now, by all that it follows.
    pub fn is_unchanged(&self, node: usize) -> bool {
        let node = &self.drawn.nodes[node];
        let mut due = lock(&self.due);
        if self.told.take_one(node.id) {
            due.insert(node.id);
        }
        node.is_known && !node.is_loose && !due.contains(&node.id)
    }

    pub fn is_due(&self, id: u64) -> bool {
        lock(&self.due).contains(&id)
    }

    /// The parts that are due, or what a part that is due is written into where it cannot be found by itself. `None` if
    /// that is the page.
    pub fn due(&self) -> Option<Vec<usize>> {
        let (nodes, due) = (&self.drawn.nodes, lock(&self.due));
        let all = nodes.iter().enumerate();
        let are_due = all.filter(|(_, node)| due.contains(&node.id));
        are_due
            .map(|(mut i, _)| {
                while nodes[i].is_loose {
                    i = nodes[i].place.around?;
                }
                Some(i)
            })
            .collect()
    }

    pub fn has(&self, node: usize, part: &Arc<dyn AnyPart>) -> bool {
        let node = self.drawn.nodes.get(node);
        node.is_some_and(|node| Arc::ptr_eq(&node.part, part))
    }

    /// Writes a part as the page has it, with all that is inside it.
    pub fn write(&self, node: usize, dest: &mut dyn fmt::Write) -> askama::Result<()> {
        let (markup, nodes) = (&self.drawn.markup, &self.drawn.nodes);
        let at = &nodes[node].place.at;
        let noted = NOTED.with_borrow(Clone::clone);
        let start = noted.as_ref().and_then(|noted| noted.start(dest));
        markup.write(at.clone(), dest)?;
        let Some(noted) = noted else {
            return Ok(());
        };
        let mut found = noted.found.borrow_mut();
        let first = found.len();
        found.extend((node..nodes[node].place.next).map(|i| {
            let place = &nodes[i].place;
            let start = start.filter(|_| !nodes[i].is_loose);
            Found {
                part: Arc::clone(&nodes[i].part),
                at: start.map(|start| {
                    let from = start + markup.drawn_len(at.start..place.at.start);
                    from..from + markup.drawn_len(place.at.clone())
                }),
                next: place.next - node + first,
                loaded: None,
                same: Some(i),
            }
        }));
        Ok(())
    }
}
