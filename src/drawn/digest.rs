//! A number for what a page says, the same whenever and by whatever it is drawn.
//!
//! It is of the text that is in no part, added to one for each part of what that says and where it comes. So a part can come
//! to say something else without what is around it being read, and what it is in has the number it would have if it were
//! drawn again. One that something gathered is taken for text, since it is never changed by itself.

use std::hash::{BuildHasher as _, Hash as _, Hasher as _};
use std::mem;
use std::ops::Range;

use foldhash::fast::FixedState;

use super::nested::Place;
use super::{Hold, Node};

/// That of `html`, and of each of `nodes`, which are the parts in it.
pub fn digest(html: &str, nodes: &mut [Node]) -> u64 {
    for node in (0..nodes.len()).rev() {
        if nodes[node].hold == Hold::Gathered {
            continue;
        }
        let Place { at, next, .. } = nodes[node].place.clone();
        nodes[node].digest = one(html, at, nodes, node + 1..next);
    }
    one(html, 0..html.len(), nodes, 0..nodes.len())
}

/// That of what is `at` this place, once those `within` it have theirs.
fn one(html: &str, at: Range<usize>, nodes: &mut [Node], within: Range<usize>) -> u64 {
    let mut text = FixedState::default().build_hasher();
    let (mut from, mut node, mut nth, mut parts) = (at.start, within.start, 0, 0_u64);
    while node < within.end {
        let part = &mut nodes[node];
        if part.hold != Hold::Gathered {
            html[from..part.place.at.start].hash(&mut text);
            from = part.place.at.end;
            part.nth = nth;
            parts = parts.wrapping_add(placed(nth, part.digest));
            nth += 1;
        }
        node = part.place.next;
    }
    html[from..at.end].hash(&mut text);
    text.finish().wrapping_add(parts)
}

fn placed(nth: usize, digest: u64) -> u64 {
    FixedState::default().hash_one((nth, digest))
}

/// Gives a part the number of what it now says, and each that it is inside what that makes theirs. `page` is the page's.
pub fn change(page: &mut u64, nodes: &mut [Node], node: usize, digest: u64) {
    let (mut node, mut digest) = (node, digest);
    loop {
        let Node { nth, place, .. } = &nodes[node];
        let (nth, around) = (*nth, place.around);
        let was = mem::replace(&mut nodes[node].digest, digest);
        let outer = around.map_or(*page, |around| nodes[around].digest);
        digest = outer
            .wrapping_sub(placed(nth, was))
            .wrapping_add(placed(nth, digest));
        let Some(around) = around else {
            *page = digest;
            return;
        };
        node = around;
    }
}
