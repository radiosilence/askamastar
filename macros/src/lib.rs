//! The macros of [askamastar](https://docs.rs/askamastar), which re-exports and documents them.

use proc_macro::{Span, TokenStream};
use syn::{ItemStruct, LitStr, parse_macro_input};

mod file;
mod route;
mod view;

use route::Method;

/// A page's address: `#[get("/albums/{id}")]`. Documented in `askamastar`.
#[proc_macro_attribute]
pub fn get(path: TokenStream, item: TokenStream) -> TokenStream {
    let path = parse_macro_input!(path as LitStr);
    route(Method::Get, &path, parse_macro_input!(item as ItemStruct))
}

/// An action and what its form sends: `#[post("/albums/{id}/rename")]`. Documented in `askamastar`.
#[proc_macro_attribute]
pub fn post(path: TokenStream, item: TokenStream) -> TokenStream {
    let path = parse_macro_input!(path as LitStr);
    route(Method::Post, &path, parse_macro_input!(item as ItemStruct))
}

/// A route that is in the wrong file is one all the same, so that this is the only thing said to be wrong.
fn route(method: Method, path: &LitStr, item: ItemStruct) -> TokenStream {
    let mut route =
        route::expand(method, path, item).unwrap_or_else(syn::Error::into_compile_error);
    let elsewhere = Span::call_site()
        .local_file()
        .and_then(|file| file::elsewhere(method, &path.value(), &file));
    if let Some(why) = elsewhere {
        route.extend(syn::Error::new(path.span(), why).into_compile_error());
    }
    route.into()
}

/// What a page draws: `#[view("album.html")]`. Documented in `askamastar`.
#[proc_macro_attribute]
pub fn view(path: TokenStream, item: TokenStream) -> TokenStream {
    let path = parse_macro_input!(path as LitStr);
    let item = parse_macro_input!(item as ItemStruct);
    view::expand(&path, &item).into()
}
