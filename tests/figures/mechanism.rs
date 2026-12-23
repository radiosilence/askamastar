//! The figures of `docs/how-it-works.md`: how a page is made, and what a change to it costs.

mod differs;
mod drawing;
mod press;

pub use differs::{compare, moments};
pub use drawing::{one_drawing, tree};
pub use press::{presses, round};

use crate::sheet::{Ink, Sheet};

/// A tenth of how high the letters are.
const DOT: f32 = 2.4;

fn count(of: usize) -> f32 {
    f32::from(u16::try_from(of).unwrap())
}

/// A white card with nothing on it yet.
fn slip(sheet: &mut Sheet, at: (f32, f32), size: (f32, f32)) {
    sheet.rounded(at, size, 5.0, Ink::White);
}
