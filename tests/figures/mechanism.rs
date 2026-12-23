//! The figures of `docs/how-it-works.md`: how a page is made, and what a change to it costs.

mod differs;
mod drawing;
mod press;

pub use differs::{compare, moments};
pub use drawing::{one_drawing, tree};
pub use press::{presses, round};

use crate::sheet::{Ink, Sheet};

/// How far it is from one dot of a letter to the next.
const DOT: f32 = 2.4;

fn count(of: usize) -> f32 {
    f32::from(u16::try_from(of).unwrap())
}

/// A paper with nothing torn off it.
fn slip(sheet: &mut Sheet, (x, y): (f32, f32), (w, h): (f32, f32)) {
    sheet.rect(x, y, w, h, Ink::White);
}
