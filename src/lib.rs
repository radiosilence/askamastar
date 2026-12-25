#![doc = include_str!("../README.md")]

// The macros name this crate as its users do, and its own tests use them.
extern crate self as askamastar;

mod action;
mod answer;
mod arg;
mod back;
mod body;
mod changes;
mod clock;
mod drawn;
pub mod guide;
mod here;
pub mod how_it_works;
mod instead;
mod keep;
mod open;
mod page;
mod part;
mod prerender;
pub mod reference;
mod rest;
mod route;
mod router;
mod topics;
pub mod tutorial;
mod under;
mod until;
mod view;

pub use action::Action;
pub use answer::{Said, afresh, said};
pub use arg::Arg;
pub use back::Back;
pub use body::{body, head};
pub use changes::{Changes, every, watch};
pub use instead::instead;
pub use keep::keep;
pub use page::{DrawError, Page};
pub use part::{Live, Part};
pub use rest::rest;
pub use route::{Address, Refused, Route};
pub use router::{Handles, RouterExt};
pub use topics::{Exchange, Topics};
pub use view::View;

/// The address of a page.
///
/// ```
/// use askamastar::{Address, get};
///
/// #[get("/artists/{artist}/albums")]
/// struct Albums {
///     artist: String,
///     q: String,
///     #[default(1)]
///     page: u32,
/// }
///
/// let albums = Albums::at("Burial");
/// assert_eq!(albums.to_string(), "/artists/Burial/albums");
/// assert_eq!(
///     albums.q("true love").page(2).to_string(),
///     "/artists/Burial/albums?q=true+love&page=2",
/// );
/// ```
///
/// A field the path names in braces is read from it. The others are the page's search, each its type's default, or its
/// `#[default(…)]`, when the address leaves it out. One set to its default is left out of the address, so a page has
/// one address however it was reached. One that does not parse is its default too, and the rest stand.
///
/// The struct is what a handler or a [`Page`] is given, and what writes the address. It has:
///
/// - `at`, taking the path's parameters in the path's order: the address with nothing searched for.
/// - a method for each field of the search, giving the same address with that field changed.
/// - a constant for each, `Albums::PAGE`, holding the name a form sends it under.
/// - [`link`](Address::link) and [`form`](Address::form), which write it into a template.
///
/// Every field is read and written with serde. `Clone`, `Serialize` and `Deserialize` are derived. A path parameter
/// that does not parse names a page that is not there, and answers 404.
///
/// An application with a module `routes` has each page in the file that is named for it: `/artists/{artist}/albums` is in
/// `routes/artists/artist/albums.rs`. One in another file there fails to compile, as the
/// [reference](crate::reference#files) says.
///
/// A path naming something the struct does not have fails to compile:
///
/// ```compile_fail
/// #[askamastar::get("/albums/{id}")]
/// struct Album {
///     album: u32,
/// }
/// ```
pub use askamastar_macros::get;

/// An action: where a form posts, and what it says.
///
/// ```
/// use askamastar::post;
///
/// #[post("/albums/{id}/rename")]
/// struct Rename {
///     id: u32,
///     title: String,
/// }
///
/// assert_eq!(Rename::at(7).to_string(), "/albums/7/rename");
/// assert_eq!(Rename::TITLE, "title");
/// ```
///
/// The path's parameters are read from it and the other fields from the form. A form that leaves one out, unless the
/// field has a `#[default(…)]`, or sends one that does not parse, is answered with 422. An `Option` without one is
/// `None` if it is left out, or sent empty where an empty text is no value of its type, as for `<option value="">`. A
/// `Vec`, a `VecDeque`, a `BTreeSet` or a `HashSet` that is left out is empty, since a form sends nothing for boxes
/// that are not ticked. They are known by those names, so an alias of one is not. A handler takes the struct, and
/// [`RouterExt::handle`] puts it at the path. A struct with fields for a form is its handler's last argument, as axum
/// has it for anything that reads a body.
///
/// `at` gives the [`Action`] a template writes on a `<form>`.
///
/// In a module `routes` it is in the file of the page that its address is under, or in `_actions.rs` beside that, and in
/// another it fails to compile, as the [reference](crate::reference#files) says.
pub use askamastar_macros::post;

/// What a page draws, or part of one: a struct and its Askama template, named by its path under `templates/`.
///
/// ```ignore
/// #[view("album.html")]
/// struct AlbumView {
///     layout: Layout, // for the `layout.html` the template extends
///     at: Album,
///     tracks: Vec<Track>,
/// }
/// ```
///
/// It derives [`askama::Template`](https://docs.rs/askama). Give an `id` to what changes by itself, such as each item of a
/// list: that is how Datastar finds what to change on an open page, so an element that has one is sent without what is
/// around it.
///
/// # Parts
///
/// A part of a page with a template of its own is a view as well. Another view has it as a field and writes it as
/// markup, `{{ player }}` or `{% for track in tracks %}{{ track }}{% endfor %}`, with what it was given escaped once. It is
/// drawn as the page is, so a link in it knows where it leads from, and a form in it posts in place.
///
/// ```ignore
/// #[view("track.html")]
/// struct TrackView {
///     track: Track,
///     is_playing: bool,
/// }
///
/// #[view("album.html")]
/// struct AlbumView {
///     layout: Layout,
///     tracks: Vec<TrackView>,
/// }
/// ```
///
/// A handler can answer with one, for what is loaded once the page is up, such as a preview. Datastar puts it in place of
/// the element with the same `id`:
///
/// ```ignore
/// #[get("/albums/{id}/preview")]
/// struct Preview {
///     id: u32,
/// }
///
/// async fn preview(State(app): State<App>, Preview { id }: Preview) -> Result<PreviewView, StatusCode> {
///     app.preview(id).await.map(PreviewView::of).ok_or(StatusCode::NOT_FOUND)
/// }
/// ```
///
/// The template has to be one that Askama escapes, by its extension, since what is written as markup had better be:
///
/// ```compile_fail
/// #[askamastar::view("note.txt")]
/// struct Note {
///     text: String,
/// }
/// ```
pub use askamastar_macros::view;

/// The compiler tells the macros which file a route is in. The same route, in the file that is named for it and in another:
///
/// ```
/// mod library {
///     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/files/routes/library.rs"));
/// }
/// ```
///
/// ```compile_fail
/// mod wishlist {
///     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/files/routes/wishlist.rs"));
/// }
/// ```
#[cfg(doctest)]
struct Files;

#[doc(hidden)]
pub mod __private {
    pub use crate::action::action;
    pub use crate::page::part;
    pub use crate::route::{address, from_address, from_form, segment};
    pub use crate::under::start;
    pub use {askama, axum, serde};
}
