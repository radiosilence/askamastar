//! `#[view]`: a template, and what it draws: a page, or part of one.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, ItemStruct, LitStr};

/// Whether askama escapes what the template at `path` is given. A view is written into another as it is, so text that
/// came from anyone has to have been escaped by then.
fn is_escaped(path: &str) -> bool {
    let suffixes = [".askama", ".j2", ".jinja", ".jinja2", ".rinja"];
    let path = suffixes
        .iter()
        .find_map(|suffix| path.strip_suffix(suffix))
        .unwrap_or(path);
    [".html", ".htm", ".svg", ".xml"]
        .iter()
        .any(|markup| path.ends_with(markup))
}

pub fn expand(path: &LitStr, item: &ItemStruct) -> TokenStream {
    if !is_escaped(&path.value()) {
        let refused = "a view is markup, so its template is `.html`: askama escapes nothing in one that is not";
        return Error::new(path.span(), refused).into_compile_error();
    }
    let name = &item.ident;
    let (generics, types, bounds) = item.generics.split_for_impl();
    quote! {
        #[derive(::askamastar::__private::askama::Template)]
        #[template(path = #path, askama = ::askamastar::__private::askama)]
        #item

        impl #generics ::askamastar::View for #name #types #bounds {
            fn draw(&self) -> ::askamastar::__private::askama::Result<::std::string::String> {
                ::askamastar::__private::askama::Template::render(self)
            }

            fn write(
                &self,
                page: &mut dyn ::std::fmt::Write,
                values: &dyn ::askamastar::__private::askama::Values,
            ) -> ::askamastar::__private::askama::Result<()> {
                ::askamastar::__private::askama::Template::render_into_with_values(self, page, values)
            }
        }

        impl #generics ::askamastar::__private::askama::filters::HtmlSafe for #name #types #bounds {}

        impl #generics ::askamastar::__private::axum::response::IntoResponse for #name #types #bounds {
            fn into_response(self) -> ::askamastar::__private::axum::response::Response {
                ::askamastar::__private::part(&self)
            }
        }
    }
}
