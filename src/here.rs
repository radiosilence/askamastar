//! The page being drawn, for what its templates write about it.
//!
//! A link says whether it leads to the page it is on, which may be any that shares the layout. Askama draws in one call
//! on one thread, so the page is kept beside that call for as long as it lasts, rather than handed through every
//! template.
//!
//! Part of a page can be drawn before the page is, as it is loaded, or by a handler that answers with that part alone.
//! It is no different for that, so the page is kept beside each poll of those as well.

use std::cell::RefCell;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::Arc;
use std::thread::LocalKey;

use crate::open::{Loading, Shown};

/// The page being drawn.
#[derive(Clone)]
pub struct Here {
    pub address: Arc<str>,
    pub drawing: Drawing,
    /// What it shows already, if it is open and is loaded again.
    pub shown: Option<Arc<Shown>>,
    /// Which part of that is being loaded, if it is by itself.
    pub loading: Option<Arc<Loading>>,
}

impl Here {
    /// The page at `address`, of which nothing is shown yet.
    pub fn new(address: impl Into<Arc<str>>, drawing: Drawing) -> Self {
        Self {
            address: address.into(),
            drawing,
            shown: None,
            loading: None,
        }
    }
}

/// What is drawn of a page.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Drawing {
    /// The page itself.
    Whole,
    /// Something to put on it, while it is loaded. What it fails with may be drawn in its place.
    Loading,
    /// Something to put on it, by a handler.
    Part,
}

/// Where an address is from the page being drawn.
#[derive(Debug, PartialEq, Eq)]
pub enum Relation {
    Same,
    /// The page is at this path or under it, and searches for all that this does and more.
    Inside,
    Elsewhere,
}

thread_local! {
    static HERE: RefCell<Option<Here>> = const { RefCell::new(None) };
}

/// Runs `draw` with `here` as the page being drawn.
pub fn within<T>(here: Here, draw: impl FnOnce() -> T) -> T {
    holding(&HERE, here, draw)
}

/// Runs `run` with this in a thread's own `place`, and then puts back what was there, after a panic in a template too.
pub fn holding<T: 'static, R>(
    place: &'static LocalKey<RefCell<Option<T>>>,
    this: T,
    run: impl FnOnce() -> R,
) -> R {
    struct Restore<T: 'static>(&'static LocalKey<RefCell<Option<T>>>, Option<T>);
    impl<T> Drop for Restore<T> {
        fn drop(&mut self) {
            self.0.set(self.1.take());
        }
    }
    let _restore = Restore(place, place.replace(Some(this)));
    run()
}

/// Runs `future` with `here` as the page being drawn, whichever thread it is on.
pub async fn during<F: Future>(here: Here, future: F) -> F::Output {
    keeping(&HERE, here, future).await
}

/// [`holding`], for each poll of `future`.
pub async fn keeping<T: Clone + 'static, F: Future>(
    place: &'static LocalKey<RefCell<Option<T>>>,
    this: T,
    future: F,
) -> F::Output {
    let mut future = pin!(future);
    poll_fn(|cx| holding(place, this.clone(), || future.as_mut().poll(cx))).await
}

pub fn here() -> Option<Here> {
    HERE.with_borrow(Clone::clone)
}

pub fn is_drawing() -> bool {
    HERE.with_borrow(Option::is_some)
}

pub fn relation(to: &str) -> Relation {
    HERE.with_borrow(|here| {
        here.as_ref()
            .map_or(Relation::Elsewhere, |here| from(&here.address, to))
    })
}

fn from(address: &str, to: &str) -> Relation {
    if to == address {
        return Relation::Same;
    }
    let (above, asked) = to.split_once('?').unwrap_or((to, ""));
    let (at, asks) = address.split_once('?').unwrap_or((address, ""));
    let under = |rest: &str| rest.is_empty() || rest.starts_with('/');
    let mut asked = asked.split('&').filter(|pair| !pair.is_empty());
    // Both were written by `Display`, so a pair that says the same thing is the same text.
    let asks: Vec<_> = asks.split('&').collect();
    if at.strip_prefix(above).is_some_and(under) && asked.all(|pair| asks.contains(&pair)) {
        Relation::Inside
    } else {
        Relation::Elsewhere
    }
}

#[cfg(test)]
mod tests {
    use super::{Drawing, Here, Relation, relation, within};

    #[test]
    fn a_link_knows_where_the_page_is_from_it() {
        let from =
            |address: &str, to: &str| within(Here::new(address, Drawing::Whole), || relation(to));
        assert_eq!(from("/a?q=1", "/a?q=1"), Relation::Same);
        assert_eq!(from("/a?q=1", "/a"), Relation::Inside);
        assert_eq!(from("/a?q=1&page=2", "/a?q=1"), Relation::Inside);
        assert_eq!(from("/a/b", "/a"), Relation::Inside);
        assert_eq!(from("/a?page=2", "/a?page=3"), Relation::Elsewhere);
        assert_eq!(from("/a", "/a?page=2"), Relation::Elsewhere);
        assert_eq!(from("/ab", "/a"), Relation::Elsewhere);
        assert_eq!(from("/a", "/a/b"), Relation::Elsewhere);
        assert_eq!(from("/a", "/"), Relation::Elsewhere, "/ is above all");
        assert_eq!(relation("/a"), Relation::Elsewhere, "nothing is drawn");
    }
}
