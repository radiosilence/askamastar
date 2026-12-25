//! Whether a route is in the file that is named for its address, in an application that has a module `routes`. The names are
//! those of TanStack Router, as far as a module can have them.

use std::fs::read_dir;
use std::path::{Component, Path, PathBuf};

use crate::route::Method;

/// Where the rule is told.
const FILES: &str = "https://docs.rs/askamastar/latest/askamastar/reference/index.html#files";

/// Where a route at `address` goes, if that is not `file`. One in a file that no module `routes` has may be anywhere.
pub fn elsewhere(method: Method, address: &str, file: &Path) -> Option<String> {
    let (routes, file) = around(file, &Path::exists)?;
    let mut files = Vec::new();
    list(&routes, "", &mut files);
    files.sort();
    let home = home(method, address, &file, &files)?;
    Some(format!(
        "`{address}` goes in {home}. A file in `routes` is named for what is in it: {FILES}"
    ))
}

/// The directory of the module `routes` that has `file`, and the way from there to the file.
fn around(file: &Path, is_there: &dyn Fn(&Path) -> bool) -> Option<(PathBuf, String)> {
    let mut at = PathBuf::new();
    let mut rest = file.components();
    while let Some(part) = rest.next() {
        at.push(part);
        if part == Component::Normal("routes.rs".as_ref()) {
            at.set_extension("");
            return is_there(&at).then(|| (at, String::new()));
        }
        // The first that is a module, since a site can have a page at `/routes`.
        if part == Component::Normal("routes".as_ref())
            && (is_there(&at.with_extension("rs")) || is_there(&at.join("mod.rs")))
        {
            let names = rest.map(|part| part.as_os_str().to_string_lossy());
            return Some((at, names.collect::<Vec<_>>().join("/")));
        }
    }
    None
}

/// Every file in `at` and below, by the way from the first of these to it.
fn list(at: &Path, way: &str, files: &mut Vec<String>) {
    for entry in read_dir(at).into_iter().flatten().flatten() {
        let way = format!("{way}{}", entry.file_name().to_string_lossy());
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            list(&entry.path(), &format!("{way}/"), files);
        } else if entry.path().extension().is_some_and(|kind| kind == "rs") {
            files.push(way);
        }
    }
}

/// What a file is for.
#[derive(PartialEq)]
struct Place<'a> {
    /// The names in the address of its page. For `/` that is `index`, and `__root` has what is on every page.
    page: Vec<&'a str>,
    has: Has,
}

#[derive(Clone, Copy, PartialEq)]
enum Has {
    /// The page, and what is done there.
    Page,
    Actions,
    Reads,
    NoRoute,
}

impl<'a> Place<'a> {
    fn of(file: &'a str) -> Self {
        let mut page = Vec::new();
        let mut has = Has::NoRoute;
        let names = file.strip_suffix(".rs").unwrap_or(file).split('/');
        for name in names.filter(|name| *name != "mod") {
            has = match name {
                "_actions" => {
                    let has = Has::Actions;
                    return Self { page, has };
                }
                "_reads" => {
                    let has = Has::Reads;
                    return Self { page, has };
                }
                // `library/index.rs` is `/library`, as `library.rs` is.
                "index" if !page.is_empty() => Has::Page,
                // One at the top can have pages in it, as `_signed_in/library.rs` is.
                name if is_in_no_address(name) && page.is_empty() && name != "_parts" => {
                    Has::NoRoute
                }
                name if is_in_no_address(name) => {
                    let has = Has::NoRoute;
                    return Self { page, has };
                }
                name => {
                    page.push(name);
                    Has::Page
                }
            };
        }
        Self { page, has }
    }
}

/// Whether what has this name is for a page, or for several, and is not one.
fn is_in_no_address(name: &str) -> bool {
    let rest = name.strip_prefix('_');
    rest.is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic()))
}

/// Where a route goes, if that is not the file that it is in.
fn home(method: Method, address: &str, file: &str, files: &[String]) -> Option<String> {
    let index = ["index"];
    let names = address.split('/').filter(|segment| !segment.is_empty());
    let names: Vec<_> = names.map(name).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let own = if names.is_empty() { &index } else { &names[..] };

    let place = Place::of(file);
    let is_in = |page: &[&str], has| place.page == page && place.has == has;
    let all = |page: &[&str], has| {
        let page = page.to_vec();
        let wanted = Place { page, has };
        let mut all: Vec<_> = files.iter().collect();
        all.retain(|file| Place::of(file) == wanted);
        all
    };
    // `library/index.rs` is the page where there is a `library.rs` as well, which then has what several share.
    let page_of = |page: &[&str]| all(page, Has::Page).pop();
    let first_of = |page: &[&str], has| all(page, has).into_iter().next();
    // The nearest page that it is at or under and that has a file for it, but for `/`.
    let nearest = |has| {
        let mut around = (1..=names.len()).rev().map(|n| &names[..n]);
        around.find(|page| page_of(page).is_some() || first_of(page, has).is_some())
    };

    match method {
        Method::Get => {
            if let Some(page) = page_of(own) {
                return (page != file).then(|| format!("`routes/{page}`"));
            }
            let around = nearest(Has::Reads);
            let is_read_here = match around {
                Some(page) => is_in(page, Has::Reads),
                None => is_in(&index, Has::Reads) || is_in(&["__root"], Has::Reads),
            };
            let (own, around) = (own.join("/"), around.unwrap_or(&index).join("/"));
            (!is_read_here).then(|| {
                format!("`routes/{own}.rs`, or in `routes/{around}/_reads.rs` if it is no page")
            })
        }
        Method::Post => {
            let is_done_at = |page: &[&str]| match first_of(page, Has::Actions) {
                Some(_) => is_in(page, Has::Actions),
                None => is_in(page, Has::Page),
            };
            let around = nearest(Has::Actions);
            let is_done_here = match around {
                Some(page) => is_done_at(page),
                // What is at no page's address is on the first of them, or on all.
                None => is_done_at(&index) || is_done_at(&["__root"]),
            };
            let page = around.unwrap_or(&own[..1]);
            let file = first_of(page, Has::Actions).or_else(|| page_of(page));
            let file = file.cloned();
            let file = file.unwrap_or_else(|| format!("{}.rs", page.join("/")));
            (!is_done_here).then(|| format!("`routes/{file}`"))
        }
    }
}

/// The name of the module for a segment of an address: `id` for `{id}`, and `sign_out` for `sign-out`.
fn name(segment: &str) -> String {
    let name = segment.trim_matches(['{', '}']).to_lowercase();
    let name = name.replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    match name.trim_start_matches('_') {
        // These two are the name of something else.
        name @ ("index" | "mod") => format!("{name}_"),
        name if name.starts_with(|c: char| c.is_ascii_digit()) => format!("_{name}"),
        name => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::Method::{self, Get, Post};
    use super::{around, home};

    fn asked(method: Method, address: &str, file: &str) -> Option<String> {
        let mut files = [
            "__root.rs",
            "__root/_reads.rs",
            "_signed_in.rs",
            "_signed_in/chat.rs",
            "_signed_in/chat/_actions.rs",
            "_parts/track.rs",
            "index.rs",
            "jobs/id.rs",
            "library.rs",
            "library/_actions.rs",
            "library/_actions/convert.rs",
            "library/_parts.rs",
            "library/_plan/edit.rs",
            "library/_reads.rs",
            "library/scan/mod.rs",
            "settings.rs",
            "settings/index.rs",
            "sign_out.rs",
            "wishlist.rs",
        ]
        .map(str::to_owned);
        files.sort();
        home(method, address, file, &files).map(|home| home.replace('`', ""))
    }

    #[test]
    fn a_route_is_in_the_file_that_is_named_for_it() {
        for (method, address, file) in [
            (Get, "/", "index.rs"),
            (Get, "/wishlist", "wishlist.rs"),
            (Post, "/wishlist/add", "wishlist.rs"),
            (Post, "/wishlist/{id}/remove", "wishlist.rs"),
            (Get, "/jobs/{id}", "jobs/id.rs"),
            (Post, "/jobs/{id}", "jobs/id.rs"),
            (Post, "/jobs/{id}/{step}", "jobs/id.rs"),
            (Post, "/sign-out", "sign_out.rs"),
            (Get, "/library", "library.rs"),
            (Post, "/library", "library/_actions.rs"),
            (Post, "/library/edit", "library/_actions/convert.rs"),
            (Get, "/library/cover/{album}", "library/_reads.rs"),
            (Get, "/library/scan", "library/scan/mod.rs"),
            (Post, "/library/scan/stop", "library/scan/mod.rs"),
            // `settings.rs` has what the pages under it share.
            (Get, "/settings", "settings/index.rs"),
            (Post, "/settings/limits", "settings/index.rs"),
            (Post, "/settings/limits", "settings.rs"),
            // A group is in no address.
            (Get, "/chat", "_signed_in/chat.rs"),
            (Post, "/chat/{name}/say", "_signed_in/chat/_actions.rs"),
            // What is at no page's address goes with what every page has, or with the first of them.
            (Post, "/reconnect", "__root.rs"),
            (Post, "/import", "index.rs"),
            (Post, "/", "index.rs"),
            (Post, "/track/{id}/love", "index.rs"),
            (Get, "/pulse", "__root/_reads.rs"),
        ] {
            assert_eq!(asked(method, address, file), None, "{address} in {file}");
        }
    }

    #[test]
    fn a_route_in_another_file_is_told_where_it_goes() {
        let new = |own: &str, around: &str| {
            format!("routes/{own}.rs, or in routes/{around}/_reads.rs if it is no page")
        };
        let known = |file: &str| format!("routes/{file}.rs");
        for (method, address, file, there) in [
            // It is in that of another page.
            (Get, "/wishlist", "library.rs", known("wishlist")),
            (Get, "/wishlist", "", known("wishlist")),
            (Get, "/", "__root.rs", known("index")),
            (Get, "/chat", "chat.rs", known("_signed_in/chat")),
            (Get, "/profile", "index.rs", new("profile", "index")),
            (Post, "/library/edit", "index.rs", known("library/_actions")),
            (Post, "/wishlist/add", "library.rs", known("wishlist")),
            (Post, "/profile", "wishlist.rs", known("profile")),
            // Another is named for more of its address.
            (Post, "/wishlist/add", "index.rs", known("wishlist")),
            (
                Post,
                "/library/scan/stop",
                "library/_actions.rs",
                known("library/scan/mod"),
            ),
            (
                Get,
                "/library/scan/log",
                "library/_reads.rs",
                new("library/scan/log", "library/scan"),
            ),
            // Its page has those of its kind elsewhere.
            (Get, "/settings", "settings.rs", known("settings/index")),
            (Get, "/library", "library/_reads.rs", known("library")),
            (
                Get,
                "/library/art",
                "library.rs",
                new("library/art", "library"),
            ),
            (
                Get,
                "/library/art",
                "library/_actions.rs",
                new("library/art", "library"),
            ),
            (
                Post,
                "/library/edit",
                "library.rs",
                known("library/_actions"),
            ),
            (
                Post,
                "/library/edit",
                "library/_reads.rs",
                known("library/_actions"),
            ),
            // These have no routes.
            (
                Post,
                "/library/edit",
                "library/_parts.rs",
                known("library/_actions"),
            ),
            (
                Post,
                "/library/edit",
                "library/_plan/edit.rs",
                known("library/_actions"),
            ),
            (Post, "/track", "_parts/track.rs", known("track")),
            (Get, "/chat", "_signed_in.rs", known("_signed_in/chat")),
        ] {
            let home = asked(method, address, file);
            assert_eq!(home, Some(there), "{address} in {file}");
        }
    }

    #[test]
    fn every_address_has_a_file() {
        for (address, file) in [
            ("/2024", "_2024.rs"),
            ("/index", "index_.rs"),
            ("/mod", "mod_.rs"),
            ("/.well-known/{Name}", "well_known/name.rs"),
        ] {
            let files = [file.to_owned()];
            assert_eq!(home(Get, address, file, &files), None, "{address}");
        }
    }

    #[test]
    fn only_a_module_of_routes_is_checked() {
        let files = [
            "src/web/routes.rs",
            "src/web/routes",
            "src/web/routes/routes.rs",
            "other/routes/mod.rs",
            // A module with no files of its own.
            "src/routes.rs",
        ];
        let is_there = |at: &Path| files.iter().any(|file| Path::new(file) == at);
        for (file, there) in [
            (
                "src/web/routes/jobs/id.rs",
                Some(("src/web/routes", "jobs/id.rs")),
            ),
            ("src/web/routes.rs", Some(("src/web/routes", ""))),
            ("other/routes/mod.rs", Some(("other/routes", "mod.rs"))),
            // The page at `/routes`, and one below it.
            (
                "src/web/routes/routes.rs",
                Some(("src/web/routes", "routes.rs")),
            ),
            (
                "src/web/routes/routes/id.rs",
                Some(("src/web/routes", "routes/id.rs")),
            ),
            ("src/main.rs", None),
            ("src/routes.rs", None),
            ("tests/routes/main.rs", None),
        ] {
            let there = there.map(|(at, file)| (PathBuf::from(at), file.to_owned()));
            assert_eq!(around(Path::new(file), &is_there), there, "{file}");
        }
    }
}
