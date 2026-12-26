//! What a template can give where an address takes a value.

/// A value for a field of type `T`: a `T`, or a reference to one, which is what a template passes for a field of its
/// own. A `String` may be given as a `&str`.
///
/// An `Option` is given as `Some(value)` or `Some(&value)`, and as a `None` that says which of the two it is:
///
/// ```
/// #[askamastar::get("/albums")]
/// struct Albums {
///     near: Option<u32>,
/// }
///
/// let near = Albums::at().near(Some(7));
/// assert_eq!(near.to_string(), "/albums?near=7");
/// assert_eq!(near.near(None::<u32>).to_string(), "/albums");
/// ```
///
/// Nothing would tell the compiler that for a bare one:
///
/// ```compile_fail,E0283
/// # #[askamastar::get("/albums")]
/// # struct Albums {
/// #     near: Option<u32>,
/// # }
/// Albums::at().near(None);
/// ```
pub trait Arg<T> {
    /// The value, cloned from behind a reference.
    fn arg(self) -> T;
}

impl<T> Arg<T> for T {
    fn arg(self) -> T {
        self
    }
}

impl<T: Clone> Arg<T> for &T {
    fn arg(self) -> T {
        self.clone()
    }
}

/// What a loop in a template runs over.
impl<T: Clone> Arg<T> for &&T {
    fn arg(self) -> T {
        (**self).clone()
    }
}

impl Arg<String> for &str {
    fn arg(self) -> String {
        self.to_owned()
    }
}

impl Arg<String> for &&str {
    fn arg(self) -> String {
        (*self).to_owned()
    }
}

/// `Some(id)` in a template is `Some` of a reference.
impl<T: Clone> Arg<Option<T>> for Option<&T> {
    fn arg(self) -> Option<T> {
        self.cloned()
    }
}

/// And of a reference to one, where `id` is what a loop runs over.
impl<T: Clone> Arg<Option<T>> for Option<&&T> {
    fn arg(self) -> Option<T> {
        self.map(|value| (**value).clone())
    }
}
