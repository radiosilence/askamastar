//! Routes and addresses: a struct read from a request, and written back as the address that would make it.

use std::borrow::Cow;
use std::fmt;

use askama_datastar::Html;
use axum::extract::{FromRequest as _, FromRequestParts as _, RawForm, RawPathParams, Request};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::MethodFilter;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::here::{Relation, relation};
use crate::rest;

/// A path, its method, and what a request to it says. [`get`](macro@crate::get) and [`post`](macro@crate::post)
/// implement it.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a route",
    note = "a route is a struct under `#[askamastar::get(\"/path\")]` or `#[askamastar::post(\"/path\")]`"
)]
pub trait Route: Sized {
    /// The path as axum's router takes it, parameters in braces.
    const PATH: &'static str;
    #[doc(hidden)]
    const METHOD: MethodFilter;
    /// The fields the path does not name.
    #[doc(hidden)]
    const KEYS: &'static [&'static str];
    /// It, from what a query or a form says.
    #[doc(hidden)]
    fn read(text: &str) -> Result<Self, ReadError>;
}

/// Why a query or a form does not make a route.
pub type ReadError = serde_html_form::de::Error;

/// Fields that several addresses share. [`group`](macro@crate::group) implements it.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a group of fields",
    note = "a group is a struct under `#[askamastar::group]`"
)]
pub trait Group: Clone + Default + Serialize + DeserializeOwned {
    /// Its fields' names, in their order.
    const KEYS: &'static [&'static str];
}

/// How many names there are in `groups`.
#[must_use]
pub const fn count(groups: &[&[&str]]) -> usize {
    let (mut n, mut group) = (0, 0);
    while group < groups.len() {
        n += groups[group].len();
        group += 1;
    }
    n
}

/// The names in `groups`, one after another, for an address whose path has a value for each of `params`.
///
/// # Panics
///
/// As an application is compiled, if a name is there twice, or is one of `params`: an address would have two values for it.
#[must_use]
pub const fn keys<const N: usize>(
    params: &[&str],
    groups: &[&[&'static str]],
) -> [&'static str; N] {
    let mut keys = [""; N];
    let (mut n, mut group) = (0, 0);
    while group < groups.len() {
        let mut key = 0;
        while key < groups[group].len() {
            let name = groups[group][key];
            assert!(
                !has(params, params.len(), name),
                "a field of a group has the name of a parameter of the path"
            );
            assert!(
                !has(&keys, n, name),
                "two fields of an address have the same name, one of them in a group"
            );
            keys[n] = name;
            n += 1;
            key += 1;
        }
        group += 1;
    }
    keys
}

/// Whether one of the first `n` of `names` is `name`.
const fn has(names: &[&str], n: usize, name: &str) -> bool {
    let mut at = 0;
    while at < n {
        if is_same(names[at], name) {
            return true;
        }
        at += 1;
    }
    false
}

const fn is_same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut at = 0;
    while at < a.len() && at < b.len() && a[at] == b[at] {
        at += 1;
    }
    at == a.len() && at == b.len()
}

/// The address of a page. [`get`](macro@crate::get) implements it.
pub trait Address: Route + Serialize + Clone + fmt::Display {
    #[doc(hidden)]
    fn path(&self) -> String;
    /// The same path with nothing searched for.
    #[doc(hidden)]
    #[must_use]
    fn plain(&self) -> Self;

    /// The attributes of a link here: `<a{{ Album::at(id).link() }}>`.
    ///
    /// It is a real `href`, followed as [any other](crate::body#links) is.
    ///
    /// A link to the address being drawn has `aria-current="page"`. One to an address it is inside, a path above it or
    /// the same page with less searched for, has `aria-current="true"`.
    #[must_use]
    fn link(&self) -> Html {
        let to = self.to_string();
        let current = match relation(&to) {
            Relation::Same => " aria-current=\"page\"",
            Relation::Inside => " aria-current=\"true\"",
            Relation::Elsewhere => "",
        };
        link_to(&to, current)
    }

    /// [`link`](Self::link)'s attributes, for a link that changes part of the page being read, such as a tab or a row
    /// that opens: `<a{{ at.days(30).stay() }}>`.
    ///
    /// The page stays where it is scrolled to, and what was typed in its forms is left, except in a
    /// [`live_form`](Self::live_form), which shows what the address searches for. Going back undoes it. Only the
    /// one that leads to the address being drawn has `aria-current`, since the others are its alternatives and not what
    /// it is inside.
    ///
    /// It says so with `data-visit="stay"`, which is what to give a component that writes its own `href`, or an element
    /// around several. A [`form`](Self::form) stays as well with that beside its attributes.
    #[must_use]
    fn stay(&self) -> Html {
        let to = self.to_string();
        let current = if relation(&to) == Relation::Same {
            " aria-current=\"page\""
        } else {
            ""
        };
        link_to(&to, &format!(" data-visit=\"stay\"{current}"))
    }

    /// [`link`](Self::link)'s attributes, for a link at the end of a list that leads to the same list with more in it:
    /// `<a{{ at.shown(at.shown + 50).more() }}>More</a>`.
    ///
    /// It is followed by itself as it comes near the window, again for as long as there is another such link there, and
    /// not after one that fails or leads to another path, which waits to be pressed. None is while a form waits for its
    /// answer. It [stays](Self::stay) on the page and takes the place of
    /// the address in the history, so that going back leaves the list. Without scripts it is a link to a longer page.
    /// Write it only while there is more to show.
    ///
    /// Give the link an `id`, and each row, and a step is sent as what is new, for which the page that the browser has is
    /// loaded once more. Without one all of the longer page is sent.
    ///
    /// It says so with `data-visit="more"`, which is what to give a component that writes its own `href`.
    #[must_use]
    fn more(&self) -> Html {
        link_to(&self.to_string(), " data-visit=\"more\"")
    }

    /// [`link`](Self::link)'s attributes, for a link that leads to the same page with all of a long list on it, which has
    /// the first of it now: `<a{{ at.whole(true).rest("rest", version) }}>All {{ total }}</a>`.
    ///
    /// ```html
    /// {% for piece in first %}<ul class="piece">..</ul>{% endfor %}
    /// <div{{ askamastar::rest("rest") }}>{% for piece in others %}<ul class="piece">..</ul>{% endfor %}</div>
    /// {% if !at.whole %}<a{{ at.whole(true).rest("rest", version) }}>All {{ total }}</a>{% endif %}
    /// ```
    ///
    /// Once the page is shown, the page that the link leads to is asked for by itself, and what is in its element `id` is
    /// put in this page's, a piece at a time, so that a press is heard between two. The address stays as it is. A visit
    /// gives it up, and coming back goes on with it. What has come is held as the page is left and is there when somebody
    /// comes back, at the place where they were. Without scripts it is a link to all of the list.
    ///
    /// `version` says what the list is, such as a count of its changes or a hash of its rows. When it is another one the
    /// list is asked for again, and only the pieces that the page does not have are sent. So it has to change with
    /// everything that the list shows, also with what an action answers with a view of one item, and with everything that
    /// it is ordered or narrowed by and that the address does not say. A list that is on its way as it changes comes
    /// first, and the newer one a while later.
    ///
    /// The link is `hidden` once all of it is there, has `aria-busy` while it is on its way, and `data-failed` if it did
    /// not come. A press then asks for it again, or follows the link where that led elsewhere, as to sign in, or was
    /// refused.
    ///
    /// What is slow about a long list is laying it out, so a piece should be an element of its own that has
    /// `content-visibility: auto`, and `contain-intrinsic-block-size` with about the height it has. A few dozen items each
    /// is a good size. In a grid that is a number which every count of columns divides, for no row to end early. Its end tag
    /// has to be written, since what comes after one that is implied is taken to be in it.
    ///
    /// A link that [stays](Self::stay) on the page has another address, so the list is taken off and comes again. Where it
    /// is the same list, as when a row in it opens, the link to the rest says so with a `data-list` beside its attributes:
    /// `<a{{ at.whole(true).rest("rest", version) }} data-list="{{ at.open(vec![]) }}">`. What is there then stays for as
    /// long as that says the same, and only the pieces that differ are sent. They are asked for beside the visit, at its
    /// address, for which that page is loaded once more, whether the list turns out to be the same or not. It is any text that has everything the list
    /// is ordered and narrowed by, and nothing that may differ while the list is the same: the address without what is
    /// open, or how much is shown of another list. The reference has an example.
    ///
    /// A button in a row, of a form that is not in the list, is written with `type="button" data-press="submit"` in the
    /// `others`, for the reason that [`form`](Self::form) gives.
    ///
    /// It is for a list that has an end. One that may be longer than anybody wants has [`more`](Self::more).
    #[must_use]
    fn rest(&self, id: impl fmt::Display, version: impl fmt::Display) -> Html {
        rest::link(&self.to_string(), id, version)
    }

    /// The attributes of a form that searches this page: `<form{{ at.form() }}>`. The address's constants name its
    /// fields: `<input name="{{ Albums::Q }}" value="{{ at.q }}">`.
    ///
    /// It goes to the address its fields describe and no other, so a part of the search that should outlast it is an
    /// `<input type="hidden">`.
    ///
    /// With `data-visit="stay"` beside these it leaves the page as [`stay`](Self::stay) does:
    /// `<form id="opens"{{ at.form() }} data-visit="stay">`. Its buttons can be anywhere on the page, with a
    /// `form="opens"`.
    ///
    /// Where there are thousands of those, as with one in each row of a long list, they are
    /// `<button type="button" data-press="submit" form="opens">`. As a submit is put in the page, Chrome goes over all the
    /// fields of its form, so a list takes longer to put in the more of it there is. One of these is a submit only while it
    /// is pressed, with the mouse or a key, and does all that a submit does then. That is the `<body>`'s doing, so without
    /// scripts it does nothing. A `type="button"` without the `data-press` is left alone.
    ///
    /// It is for rows, and not for the only button of a form. While it is not pressed the form has no such submit, so Enter
    /// in a field does not press it, and `requestSubmit` refuses it.
    #[must_use]
    fn form(&self) -> Html {
        Html::trusted(format!(" action=\"{}\"", self.path()))
    }

    /// [`form`](Self::form)'s attributes, for a form that also searches as its fields change. The address keeps up,
    /// without an entry in the history for every letter.
    #[must_use]
    fn live_form(&self) -> Html {
        Html::trusted(format!(" action=\"{}\" data-visit=\"live\"", self.path()))
    }

    /// The answer to an action that leaves the person here: a 303, which a browser and Datastar both follow to the
    /// page.
    fn redirect(&self) -> Redirect {
        Redirect::to(&self.to_string())
    }
}

/// The attributes of a link to `to`, and what else it has.
fn link_to(to: &str, rest: &str) -> Html {
    // Everything else HTML has a meaning for is percent-encoded in an address.
    Html::trusted(format!(" href=\"{}\"{rest}", to.replace('&', "&#38;")))
}

/// On the answer to a request a route could not be read from. It says what is wrong with the request, which is for
/// whoever wrote the form and not for whoever filled it in.
#[derive(Clone)]
pub struct Unread;

/// A request a route could not be read from.
#[derive(Debug)]
pub struct Refused(StatusCode, Cow<'static, str>);

impl Refused {
    pub(crate) fn nowhere() -> Self {
        Self(StatusCode::NOT_FOUND, "There is nothing here.".into())
    }
}

impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        let mut response = (self.0, self.1).into_response();
        response.extensions_mut().insert(Unread);
        response
    }
}

/// All but RFC 3986's unreserved characters.
const RESERVED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// What stands for a value no segment can hold. A browser resolves `.` and `..` away however they are encoded, and an
/// empty first segment makes `//`, which names another host: each would send the request to some other route.
const NOTHING: &str = "\0";

/// Writes `value` as one segment of a path.
///
/// # Panics
///
/// If `value` is not one value to serde, such as a struct: a path has nowhere to put it.
pub fn segment(path: &mut String, value: &impl Serialize) {
    let written = serde_html_form::to_string([("", value)])
        .expect("a parameter in a path is one value: text, a number or a unit variant");
    // Most are numbers and words, which are written as they are.
    if let Some(plain) = written.strip_prefix('=')
        && !plain.is_empty()
        && plain
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        path.push_str(plain);
        return;
    }
    let pair = form_urlencoded::parse(written.as_bytes()).next();
    let text = match pair.as_ref().map_or("", |(_, value)| value) {
        "" | "." | ".." => NOTHING,
        text => text,
    };
    path.extend(utf8_percent_encode(text, RESERVED));
}

/// Writes `value` as all that is left of a path, with a `/` in it between two segments.
///
/// # Panics
///
/// As [`segment`] does.
pub fn segments(path: &mut String, value: &impl Serialize) {
    let written = serde_html_form::to_string([("", value)])
        .expect("a parameter in a path is one value: text, a number or a unit variant");
    let pair = form_urlencoded::parse(written.as_bytes()).next();
    let text = pair.as_ref().map_or("", |(_, value)| value);
    for (i, part) in text.split('/').enumerate() {
        if i > 0 {
            path.push('/');
        }
        let part = match part {
            // A path that begins with `//` names another host.
            "" if text.is_empty() || i == 0 && path == "/" => NOTHING,
            "." | ".." => NOTHING,
            part => part,
        };
        path.extend(utf8_percent_encode(part, RESERVED));
    }
}

/// Whether `value` is what the path of `T` has for `name` where no path can hold what was written.
fn is_nothing<T: Route>(name: &str, value: &str) -> bool {
    let is_rest = T::PATH.ends_with(&format!("{{*{name}}}"));
    value == NOTHING || is_rest && value.split('/').any(|part| part == NOTHING)
}

type Pairs = Vec<(String, String)>;

fn pairs(query: &[u8]) -> Pairs {
    form_urlencoded::parse(query).into_owned().collect()
}

/// `at` as an address: its path, and what of its search is not the default.
///
/// # Panics
///
/// If a field of the search is not a value, or a list of them, to serde: a query has nowhere to put it.
pub fn address<A: Address>(at: &A) -> String {
    if A::KEYS.is_empty() {
        return at.path();
    }
    let query = |at: &A| {
        let query = serde_html_form::to_string(at);
        pairs(
            query
                .expect("a field of a search is one value or a list of them")
                .as_bytes(),
        )
    };
    let (set, plain) = (query(at), query(&at.plain()));
    let mut written = form_urlencoded::Serializer::new(String::new());
    for key in A::KEYS {
        let values = |pairs: &Pairs| -> Vec<String> {
            let of = pairs.iter().filter(|(k, _)| k == key);
            of.map(|(_, value)| value.clone()).collect()
        };
        let of = values(&set);
        if of != values(&plain) {
            written.extend_pairs(of.iter().map(|value| (key, value)));
        }
    }
    let (path, query) = (at.path(), written.finish());
    if query.is_empty() {
        path
    } else {
        format!("{path}?{query}")
    }
}

/// What serde makes of a query or a form.
///
/// # Errors
///
/// If it does not say what `T` needs, or says it wrongly.
pub fn read<T: DeserializeOwned>(text: &str) -> Result<T, ReadError> {
    serde_html_form::from_str(text)
}

fn written(pairs: &[&(String, String)]) -> String {
    let mut text = form_urlencoded::Serializer::new(String::new());
    text.extend_pairs(pairs.iter().map(|(k, v)| (k, v)));
    text.finish()
}

async fn params<T: Route>(parts: &mut Parts) -> Result<Pairs, Refused> {
    if !T::PATH.contains('{') {
        return Ok(Pairs::new());
    }
    let params = RawPathParams::from_request_parts(parts, &()).await;
    let params: Pairs = params
        .map_err(|_| Refused::nowhere())?
        .iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    if params
        .iter()
        .any(|(name, value)| is_nothing::<T>(name, value))
    {
        return Err(Refused::nowhere());
    }
    Ok(params)
}

/// A route from its path and query. What the query says wrongly is left out, so that its default stands.
///
/// # Errors
///
/// If the path does not parse.
pub async fn from_address<T: Route>(parts: &mut Parts) -> Result<T, Refused> {
    let params = params::<T>(parts).await?;
    from_parts(&params, parts.uri.query().unwrap_or_default()).ok_or_else(Refused::nowhere)
}

/// The route that `path` and `query` are the address of, if they are of `T`'s.
pub fn from_text<T: Route>(path: &str, query: &str) -> Option<T> {
    let mut left = Some(path);
    let mut params = Pairs::new();
    for part in T::PATH.split('/') {
        // A parameter is one whole segment, or all that is left.
        let name = part
            .strip_prefix('{')
            .and_then(|part| part.strip_suffix('}'));
        let rest = name.and_then(|name| name.strip_prefix('*'));
        let name = rest.or(name);
        let path = left?;
        let given = match path.split_once('/') {
            Some((given, after)) if rest.is_none() => {
                left = Some(after);
                given
            }
            _ => {
                left = None;
                path
            }
        };
        let Some(name) = name else {
            if part != given {
                return None;
            }
            continue;
        };
        let value = percent_decode_str(given).decode_utf8().ok()?;
        if value.is_empty() || is_nothing::<T>(name, &value) {
            return None;
        }
        params.push((name.to_owned(), value.into_owned()));
    }
    if left.is_some() {
        return None;
    }
    from_parts(&params, query)
}

fn from_parts<T: Route>(params: &Pairs, query: &str) -> Option<T> {
    let mut query = pairs(query.as_bytes());
    // A parameter is what the path says it is, whatever the query says.
    query.retain(|(key, _)| T::KEYS.contains(&key.as_str()));

    if let Ok(route) = T::read(&written(&params.iter().chain(&query).collect::<Vec<_>>())) {
        return Some(route);
    }
    let mut kept: Vec<_> = params.iter().collect();
    for key in T::KEYS {
        let mut with = kept.clone();
        with.extend(query.iter().filter(|(k, _)| k == key));
        if T::read(&written(&with)).is_ok() {
            kept = with;
        }
    }
    T::read(&written(&kept)).ok()
}

/// A route from its path and the form posted to it, which must say everything. `P` is what the path says by itself. One of
/// the `optional` fields that is empty is as if it was left out, unless an empty text is a value of its type.
///
/// # Errors
///
/// If the path does not parse, the form cannot be read, or the form leaves something out or says it wrongly.
pub async fn from_form<T, P>(request: Request, optional: &[&str]) -> Result<T, Refused>
where
    T: Route,
    P: DeserializeOwned,
{
    let (mut parts, body) = request.into_parts();
    let params = params::<T>(&mut parts).await?;
    read::<P>(&written(&params.iter().collect::<Vec<_>>())).map_err(|_| Refused::nowhere())?;
    let form = RawForm::from_request(Request::from_parts(parts, body), &()).await;
    let RawForm(form) = form.map_err(|e| Refused(e.status(), e.body_text().into()))?;
    let mut form = pairs(&form);
    form.retain(|(key, _)| T::KEYS.contains(&key.as_str()));

    let without_empty = |names: &[&str]| {
        let is_kept =
            |(key, value): &&(String, String)| !value.is_empty() || !names.contains(&key.as_str());
        let kept = params.iter().chain(form.iter().filter(is_kept));
        T::read(&written(&kept.collect::<Vec<_>>()))
    };
    if let Ok(route) = without_empty(&[]) {
        return Ok(route);
    }
    // Once for each field, and not for each time that the form says it, which is for whoever sent it to choose.
    let is_no_value = |name: &&str| {
        let others = optional.iter().copied().filter(|other| other != name);
        without_empty(&others.collect::<Vec<_>>()).is_err()
    };
    let none: Vec<_> = optional.iter().copied().filter(is_no_value).collect();
    without_empty(&none)
        .map_err(|e| Refused(StatusCode::UNPROCESSABLE_ENTITY, e.to_string().into()))
}

#[cfg(test)]
mod tests {
    use super::keys;

    #[test]
    fn the_names_of_an_address_are_in_the_order_of_its_fields() {
        assert_eq!(
            keys(&["id"], &[&["a"], &["q", "at"], &["qq"]]),
            ["a", "q", "at", "qq"]
        );
    }

    #[test]
    #[should_panic(expected = "two fields of an address have the same name")]
    fn a_name_is_there_once() {
        let _: [_; 3] = keys(&[], &[&["q", "page"], &["q"]]);
    }

    /// The parameter would be read into both, and written twice.
    #[test]
    #[should_panic(expected = "the name of a parameter of the path")]
    fn a_name_is_none_of_the_paths() {
        let _: [_; 2] = keys(&["artist"], &[&["page"], &["artist"]]);
    }
}
