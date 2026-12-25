//! The README, the docs and the changelog as pages. They are the files that are in the repository, and what cannot be
//! made sense of in one is an error: a link that leads nowhere, or a figure that is not there.

mod code;
mod figure;
mod highlight;
mod links;
mod page;

use std::sync::LazyLock;

pub use figure::windows;
use links::Leads;
pub use links::{API, HERE};

/// Where the list is by itself, to be shown in a frame.
pub const WINDOW: &str = "/window";

/// What a page is made from.
struct Source {
    /// What its address is, with nothing for the README.
    name: &'static str,
    title: &'static str,
    /// Where it is in the repository.
    path: &'static str,
    text: &'static str,
    has_list: bool,
}

const SOURCES: [Source; 6] = [
    Source {
        name: "",
        title: "askamastar",
        path: "README.md",
        text: include_str!("../../README.md"),
        has_list: false,
    },
    Source {
        name: "tutorial",
        title: "Tutorial",
        path: "docs/tutorial.md",
        text: include_str!("../../docs/tutorial.md"),
        has_list: true,
    },
    Source {
        name: "how-it-works",
        title: "How it works",
        path: "docs/how-it-works.md",
        text: include_str!("../../docs/how-it-works.md"),
        has_list: true,
    },
    Source {
        name: "reference",
        title: "Reference",
        path: "docs/reference.md",
        text: include_str!("../../docs/reference.md"),
        has_list: false,
    },
    Source {
        name: "guide",
        title: "Guide",
        path: "docs/guide.md",
        text: include_str!("../../docs/guide.md"),
        has_list: false,
    },
    Source {
        name: "changelog",
        title: "Changelog",
        path: "CHANGELOG.md",
        text: include_str!("../../CHANGELOG.md"),
        has_list: false,
    },
];

/// A page as it is shown.
pub struct Doc {
    pub name: &'static str,
    pub title: &'static str,
    /// Its first paragraph, for whoever lists it.
    pub says: String,
    /// Whether what it is about is beside it.
    pub has_list: bool,
    pub body: String,
    /// What is under each heading, and first what is before any.
    pub sections: Vec<Section>,
    links: Vec<Leads>,
}

#[derive(Default)]
pub struct Section {
    /// None for what is before any heading.
    pub id: Option<String>,
    pub level: u8,
    pub title: String,
    pub text: String,
    pub code: String,
}

impl Doc {
    pub fn address(&self) -> String {
        format!("/{}", self.name)
    }

    /// Its first sentence, the rest of that paragraph, and all that is from the first heading on.
    pub fn lead(&self) -> (&str, &str, &str) {
        let (before, _) = self.body.split_once("</p>").unwrap_or_default();
        let first = before.strip_prefix("<p>").unwrap_or(before);
        let end = first.find(". ").map_or(first.len(), |at| at + 1);
        let from = self.body.find("<h2").unwrap_or(self.body.len());
        (&first[..end], &first[end..], &self.body[from..])
    }

    /// The headings to choose from at the head of the page, each with its `id`.
    pub fn contents(&self) -> impl Iterator<Item = (&str, &str)> {
        let sections = self.sections.iter().filter(|section| section.level == 2);
        sections.filter_map(|section| Some((section.id.as_deref()?, section.title.as_str())))
    }

    /// Whether a link to `heading` finds it here. One to the page itself has none.
    fn has(&self, heading: &str) -> bool {
        let mut ids = self
            .sections
            .iter()
            .filter_map(|section| section.id.as_ref());
        heading.is_empty() || ids.any(|id| id == heading)
    }
}

static DOCS: LazyLock<Vec<Doc>> = LazyLock::new(|| draw().unwrap_or_else(|e| panic!("{e}")));

pub fn all() -> &'static [Doc] {
    &DOCS
}

/// All but the README.
pub fn chapters() -> impl Iterator<Item = &'static Doc> {
    all().iter().filter(|doc| !doc.name.is_empty())
}

pub fn named(name: &str) -> Option<&'static Doc> {
    all().iter().find(|doc| doc.name == name)
}

fn draw() -> Result<Vec<Doc>, String> {
    let docs = SOURCES.iter().map(|source| {
        let doc = page::draw(source);
        doc.map_err(|e| format!("{}: {e}", source.path))
    });
    let docs = docs.collect::<Result<Vec<_>, _>>()?;
    for doc in &docs {
        let broken = doc.links.iter().find(|link| !is_there(link, &docs));
        if let Some(link) = broken {
            return Err(format!("{} leads to {}", doc.title, link.address()));
        }
    }
    Ok(docs)
}

/// Whether a link finds what it leads to, as far as can be told from here.
fn is_there(link: &Leads, docs: &[Doc]) -> bool {
    match link {
        Leads::Page { name, heading } => {
            docs.iter().any(|doc| doc.name == *name && doc.has(heading))
        }
        Leads::Elsewhere(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_can_be_drawn_and_every_link_in_it_leads_somewhere() {
        let docs = draw().unwrap();
        assert_eq!(docs.len(), SOURCES.len());
        for doc in docs {
            // The changelog begins with a version.
            let is_said = doc.name == "changelog" || !doc.says.is_empty();
            assert!(is_said, "{} says nothing", doc.title);
            for left in ["crate::", "raw.githubusercontent", "blob/main/docs/"] {
                assert!(!doc.body.contains(left), "{} has {left}", doc.title);
            }
        }
    }

    #[test]
    fn a_link_to_a_heading_that_is_not_there_finds_nothing() {
        let to = |name, heading: &str| Leads::Page {
            name,
            heading: heading.to_owned(),
        };
        assert!(is_there(&to("reference", "what-it-costs"), all()));
        assert!(is_there(&to("reference", ""), all()));
        assert!(!is_there(&to("reference", "what-it-cost"), all()));
        assert!(!is_there(&to("tutorial", "what-it-costs"), all()));
    }
}
