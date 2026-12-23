//! What may be done with the block that a row is in.

use std::fmt::{self, Display, Formatter};

use askama::filters::{Html, HtmlSafe, Safe, escape};
use serde::{Deserialize, Serialize};

/// What a filter does with its block.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Filter {
    /// Writes it where it goes, in a box.
    #[default]
    Box,
    /// Makes a string of it, and trims that.
    Trim,
    /// Writes it twice.
    Double,
    /// Puts a `<br>` before each new line in it.
    Lines,
    /// Writes it, and then the markup of it as text.
    Source,
    /// Leaves it out.
    Hide,
}

pub struct Through<T>(T, Filter);

impl<T: Display> Display for Through<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self(block, filter) = self;
        if *filter == Filter::Box {
            return write!(f, "<div class=\"box\">{block}</div>");
        }
        let block = block.to_string();
        match filter {
            Filter::Box | Filter::Hide => Ok(()),
            Filter::Trim => f.write_str(block.trim()),
            Filter::Double => f.write_str(&block.repeat(2)),
            Filter::Lines => f.write_str(&block.replace('\n', "<br>\n")),
            Filter::Source => {
                let Ok(source) = escape(&block, Html);
                write!(f, "{block}<pre>{source}</pre>")
            }
        }
    }
}

impl<T: Display> HtmlSafe for Through<T> {}

#[askama::filter_fn]
pub fn through<T: Display + Copy>(
    block: &Safe<T>,
    _: &dyn askama::Values,
    filter: Filter,
) -> askama::Result<Through<T>> {
    Ok(Through(block.0, filter))
}
