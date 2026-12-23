//! Routes and addresses: a struct read from a request, and written back as the address that would make it.

use std::borrow::Cow;
use std::collections::BTreeMap;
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
}

/// The address of a page. [`get`](macro@crate::get) implements it.
pub trait Address: Route + Serialize + DeserializeOwned + Clone + fmt::Display {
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
    /// around several.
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
    /// It says so with `data-visit="more"`, which is what to give a component that writes its own `href`.
    #[must_use]
    fn more(&self) -> Html {
        link_to(&self.to_string(), " data-visit=\"more\"")
    }

    /// The attributes of a form that searches this page: `<form{{ at.form() }}>`. The address's constants name its
    /// fields: `<input name="{{ Albums::Q }}" value="{{ at.q }}">`.
    ///
    /// It goes to the address its fields describe and no other, so a part of the search that should outlast it is an
    /// `<input type="hidden">`.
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
    fn nowhere() -> Self {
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

fn read<T: DeserializeOwned>(pairs: &[&(String, String)]) -> Result<T, serde_html_form::de::Error> {
    let mut text = form_urlencoded::Serializer::new(String::new());
    text.extend_pairs(pairs.iter().map(|(k, v)| (k, v)));
    serde_html_form::from_str(&text.finish())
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
    if params.iter().any(|(_, value)| value == NOTHING) {
        return Err(Refused::nowhere());
    }
    Ok(params)
}

/// A route from its path and query. What the query says wrongly is left out, so that its default stands.
///
/// # Errors
///
/// If the path does not parse.
pub async fn from_address<T: Route + DeserializeOwned>(parts: &mut Parts) -> Result<T, Refused> {
    let params = params::<T>(parts).await?;
    from_parts(&params, parts.uri.query().unwrap_or_default()).ok_or_else(Refused::nowhere)
}

/// The route that `path` and `query` are the address of, if they are of `T`'s.
pub fn from_text<T: Route + DeserializeOwned>(path: &str, query: &str) -> Option<T> {
    let mut given = path.split('/');
    let mut params = Pairs::new();
    for part in T::PATH.split('/') {
        let given = given.next()?;
        // A parameter is one whole segment.
        let name = part
            .strip_prefix('{')
            .and_then(|part| part.strip_suffix('}'));
        let Some(name) = name else {
            if part != given {
                return None;
            }
            continue;
        };
        let value = percent_decode_str(given).decode_utf8().ok()?;
        if value.is_empty() || value == NOTHING {
            return None;
        }
        params.push((name.to_owned(), value.into_owned()));
    }
    if given.next().is_some() {
        return None;
    }
    from_parts(&params, query)
}

fn from_parts<T: Route + DeserializeOwned>(params: &Pairs, query: &str) -> Option<T> {
    let mut query = pairs(query.as_bytes());
    // A parameter is what the path says it is, whatever the query says.
    query.retain(|(key, _)| T::KEYS.contains(&key.as_str()));

    if let Ok(route) = read(&params.iter().chain(&query).collect::<Vec<_>>()) {
        return Some(route);
    }
    let mut kept: Vec<_> = params.iter().collect();
    for key in T::KEYS {
        let mut with = kept.clone();
        with.extend(query.iter().filter(|(k, _)| k == key));
        if read::<T>(&with).is_ok() {
            kept = with;
        }
    }
    read(&kept).ok()
}

/// A field of a form that may be left empty: its name, whether its type can be, and what makes it `None`.
type Optional<T> = (&'static str, fn() -> bool, fn(&mut T));

/// Whether an empty text is a `T`, as it is a `String`.
#[must_use]
pub fn can_be_empty<T: DeserializeOwned>() -> bool {
    serde_html_form::from_str::<BTreeMap<String, T>>("it=").is_ok()
}

/// A route from its path and the form posted to it, which must say everything. `P` is what the path says by itself. One of
/// the `optional` fields that is left empty is `None`, unless its type can be.
///
/// # Errors
///
/// If the path does not parse, the form cannot be read, or the form leaves something out or says it wrongly.
pub async fn from_form<T, P>(request: Request, optional: &[Optional<T>]) -> Result<T, Refused>
where
    T: Route + DeserializeOwned,
    P: DeserializeOwned,
{
    let (mut parts, body) = request.into_parts();
    let params = params::<T>(&mut parts).await?;
    read::<P>(&params.iter().collect::<Vec<_>>()).map_err(|_| Refused::nowhere())?;
    let form = RawForm::from_request(Request::from_parts(parts, body), &()).await;
    let RawForm(form) = form.map_err(|e| Refused(e.status(), e.body_text().into()))?;
    let mut form = pairs(&form);
    form.retain(|(key, _)| T::KEYS.contains(&key.as_str()));
    let is_empty = |(key, can_be, _): &&Optional<T>| {
        let mut said = form.iter().filter(|(k, _)| k == key);
        said.next().is_some_and(|(_, said)| said.is_empty()) && said.next().is_none() && !can_be()
    };
    let empty: Vec<_> = optional.iter().filter(is_empty).collect();
    form.retain(|(key, _)| !empty.iter().any(|(empty, ..)| empty == key));
    let mut route = read(&params.iter().chain(&form).collect::<Vec<_>>())
        .map_err(|e| Refused(StatusCode::UNPROCESSABLE_ENTITY, e.to_string().into()))?;
    for (.., clear) in empty {
        clear(&mut route);
    }
    Ok(route)
}
