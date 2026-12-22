//! What a page draws, or part of one.

use std::fmt;

use askama::Values;

/// What a page draws, or part of one. [`view`](macro@crate::view) implements it.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a view",
    note = "a view is a struct under `#[askamastar::view(\"template.html\")]`"
)]
pub trait View {
    /// Its markup, whole.
    ///
    /// # Errors
    ///
    /// The template's own.
    fn draw(&self) -> askama::Result<String>;

    /// Its markup, into the page that is being drawn, where a [`Part`](crate::Part) inside it can be told where it is.
    #[doc(hidden)]
    fn write(&self, page: &mut dyn fmt::Write, _: &dyn Values) -> askama::Result<()> {
        Ok(page.write_str(&self.draw()?)?)
    }
}
