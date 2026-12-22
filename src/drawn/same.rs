//! How much of two texts is the same.

use std::iter::zip;

/// What of two pages is the same: this much of the start, and what is after this in each.
#[derive(Clone, Copy, Debug)]
pub struct Same {
    pub before: usize,
    pub was_after: usize,
    pub is_after: usize,
}

/// Compared this much at a time, which is many times faster than by the byte.
const CHUNK: usize = 64;

impl Same {
    /// `None` if all of both is.
    pub fn of(was: &str, is: &str) -> Option<Self> {
        let (was, is) = (was.as_bytes(), is.as_bytes());
        if was == is {
            return None;
        }
        let chunks = zip(was.as_chunks::<CHUNK>().0, is.as_chunks().0);
        let before = chunks.take_while(|(a, b)| a == b).count() * CHUNK;
        let bytes = zip(&was[before..], &is[before..]);
        let before = before + bytes.take_while(|(a, b)| a == b).count();

        let (was_left, is_left) = (&was[before..], &is[before..]);
        let chunks = zip(
            was_left.as_rchunks::<CHUNK>().1.iter().rev(),
            is_left.as_rchunks().1.iter().rev(),
        );
        let after = chunks.take_while(|(a, b)| a == b).count() * CHUNK;
        let bytes = zip(
            was_left[..was_left.len() - after].iter().rev(),
            is_left[..is_left.len() - after].iter().rev(),
        );
        let after = after + bytes.take_while(|(a, b)| a == b).count();
        Some(Self {
            before,
            was_after: was.len() - after,
            is_after: is.len() - after,
        })
    }

    /// The same, of a text that has this much before what the old one was of.
    pub fn further(self, by: usize) -> Self {
        Self {
            before: self.before + by,
            was_after: self.was_after + by,
            ..self
        }
    }
}
