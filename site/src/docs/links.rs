//! Where the links in the docs lead. They are written for GitHub and for docs.rs, and one to another of the pages stays
//! here instead.

use super::SOURCES;

pub const API: &str = "https://docs.rs/askamastar/latest/askamastar/";
pub const REPOSITORY: &str = "https://github.com/radiosilence/askamastar/blob/main/";
/// Where this is, as the README says it.
pub const HERE: &str = "https://askamastar.radiosilence.dev";

/// Where docs.rs has each item that the docs name. A test compares them with what `cargo doc` writes.
const ITEMS: [(&str, &str); 17] = [
    ("AskedBy", "enum.AskedBy.html"),
    ("Back", "struct.Back.html"),
    ("Page::changes", "trait.Page.html#method.changes"),
    ("Page::load", "trait.Page.html#tymethod.load"),
    ("Part", "trait.Part.html"),
    ("Part::changes", "trait.Part.html#tymethod.changes"),
    ("Part::into_live", "trait.Part.html#method.into_live"),
    ("Part::live", "trait.Part.html#method.live"),
    ("Submission", "struct.Submission.html"),
    ("Topics", "struct.Topics.html"),
    ("Topics::changed", "struct.Topics.html#method.changed"),
    ("Topics::shared", "struct.Topics.html#method.shared"),
    ("every()", "fn.every.html"),
    ("group", "attr.group.html"),
    ("instead()", "fn.instead.html"),
    ("keep()", "fn.keep.html"),
    ("rest()", "fn.rest.html"),
    ("watch()", "fn.watch.html"),
];

#[derive(Debug, PartialEq)]
pub enum Leads {
    /// To a page of the docs, and to a heading on it unless that is empty.
    Page {
        name: &'static str,
        heading: String,
    },
    Elsewhere(String),
}

impl Leads {
    /// Where `url` leads on the page that is named `from`.
    pub fn of(url: &str, from: &'static str) -> Result<Self, String> {
        let (to, heading) = url.split_once('#').unwrap_or((url, ""));
        let page = |name| Self::Page {
            name,
            heading: heading.to_owned(),
        };
        if to.is_empty() {
            Ok(page(from))
        } else if let Some(name) = page_at(to) {
            Ok(page(name))
        } else if let Some(item) = to.strip_prefix("crate::") {
            let known = ITEMS.iter().find(|(name, _)| *name == item);
            let (_, at) = known.ok_or_else(|| format!("nothing is known of {url}"))?;
            Ok(Self::Elsewhere(format!("{API}{at}")))
        } else if to.starts_with("https://") {
            let url = url.strip_prefix(HERE).unwrap_or(url);
            Ok(Self::Elsewhere(url.to_owned()))
        } else {
            Err(format!("{url} leads nowhere"))
        }
    }

    pub fn address(&self) -> String {
        match self {
            Self::Page { name, heading } if heading.is_empty() => format!("/{name}"),
            Self::Page { name, heading } => format!("/{name}#{heading}"),
            Self::Elsewhere(url) => url.clone(),
        }
    }
}

/// The page that is a module of the crate's on docs.rs, or a file on GitHub.
fn page_at(to: &str) -> Option<&'static str> {
    let source = if let Some(module) = to.strip_prefix("crate::") {
        let name = module.replace('_', "-");
        SOURCES.iter().find(|source| source.name == name)
    } else {
        let path = to.strip_prefix(REPOSITORY)?;
        SOURCES.iter().find(|source| source.path == path)
    };
    source.map(|source| source.name)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use super::*;

    #[test]
    fn a_link_to_another_page_stays_on_the_site() {
        let tutorial = format!("{REPOSITORY}docs/tutorial.md");
        for (url, address) in [
            ("crate::how_it_works", "/how-it-works"),
            ("crate::reference#what-it-costs", "/reference#what-it-costs"),
            ("#one-page-twice", "/guide#one-page-twice"),
            (&tutorial, "/tutorial"),
        ] {
            let link = Leads::of(url, "guide").unwrap();
            assert!(matches!(link, Leads::Page { .. }), "{url}");
            assert_eq!(link.address(), address);
        }
    }

    #[test]
    fn any_other_leads_where_it_did() {
        let list = format!("{HERE}/list");
        let part = format!("{API}trait.Part.html");
        for (url, address) in [
            ("https://axum.rs/#a", "https://axum.rs/#a"),
            ("crate::Part", &part),
            (&list, "/list"),
        ] {
            let link = Leads::of(url, "guide").unwrap();
            assert_eq!(link, Leads::Elsewhere(address.to_owned()));
        }
    }

    #[test]
    fn one_that_leads_nowhere_is_an_error() {
        for url in ["crate::Nothing", "crate::Part::lives", "docs/guide.md"] {
            assert!(Leads::of(url, "guide").is_err(), "{url}");
        }
    }

    #[test]
    fn the_api_has_what_the_docs_name() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let mut doc = Command::new(cargo);
        doc.args([
            "doc",
            "--quiet",
            "--locked",
            "--no-deps",
            "--target-dir",
            "target",
        ]);
        assert!(doc.current_dir(&root).status().unwrap().success());
        for (name, at) in ITEMS {
            let (file, id) = at.split_once('#').unwrap_or((at, ""));
            let page = std::fs::read_to_string(root.join("target/doc/askamastar").join(file));
            let page = page.unwrap_or_else(|e| panic!("{name} is not at {at}: {e}"));
            assert!(
                id.is_empty() || page.contains(&format!("id=\"{id}\"")),
                "{name} is not at {at}"
            );
        }
    }
}
