//! `#[view]`: a template, and what it draws: a page, or part of one.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, ItemStruct, LitStr};

/// What a template's name can have after the kind of text that it is.
const SUFFIXES: [&str; 5] = [".askama", ".j2", ".jinja", ".jinja2", ".rinja"];

/// Whether askama escapes what the template at `path` is given. A view is written into another as it is, so text that
/// came from anyone has to have been escaped by then.
fn is_escaped(path: &str) -> bool {
    let path = SUFFIXES
        .iter()
        .find_map(|suffix| path.strip_suffix(suffix))
        .unwrap_or(path);
    [".html", ".htm", ".svg", ".xml"]
        .iter()
        .any(|markup| path.ends_with(markup))
}

/// What of an `askama.toml` can have markup written without being escaped.
#[derive(serde::Deserialize)]
struct Config {
    #[serde(default)]
    escaper: Vec<Escaper>,
}

#[derive(serde::Deserialize)]
struct Escaper {
    extensions: Vec<String>,
}

/// Whether `config` has an escaper of its own for a template that a view can have. askama takes that before its own. One
/// that cannot be read is askama's to refuse.
fn replaces_escaper(config: &str) -> bool {
    let config = basic_toml::from_str::<Config>(config);
    let escapers = config.map_or_else(|_| Vec::new(), |config| config.escaper);
    let mut extensions = escapers.iter().flat_map(|escaper| &escaper.extensions);
    extensions.any(|extension| {
        is_escaped(&format!("view.{extension}")) || SUFFIXES.contains(&&*format!(".{extension}"))
    })
}

pub fn expand(path: &LitStr, item: &ItemStruct) -> TokenStream {
    let root = std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default();
    let config = std::fs::read_to_string(std::path::Path::new(&root).join("askama.toml"));
    if config.is_ok_and(|config| replaces_escaper(&config)) {
        let refused =
            "a view is markup, which askama's own escaper is for: `askama.toml` has another for it";
        return Error::new(path.span(), refused).into_compile_error();
    }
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

#[cfg(test)]
mod tests {
    use super::replaces_escaper;

    #[test]
    fn an_escaper_for_markup_is_known_from_one_for_something_else() {
        let with = |extensions: &str| {
            replaces_escaper(&format!(
                "[general]\ndirs = [\"views\"]\n[[escaper]]\npath = \"::askama::filters::Text\"\nextensions = [{extensions}]"
            ))
        };
        for markup in [r#""html""#, r#""tex", "svg""#, r#""html.j2""#, r#""j2""#] {
            assert!(with(markup), "{markup}");
        }
        assert!(!with(r#""tex", "md""#));
        assert!(!replaces_escaper("[general]\ndirs = [\"views\"]"));
    }
}
