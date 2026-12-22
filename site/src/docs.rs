//! The README, the docs and the changelog as pages. They are the files that are in the repository, and what cannot be
//! made sense of here is an error: a link that leads nowhere, a figure that is not there, or code that is in no example.

use std::fmt::Write as _;
use std::sync::LazyLock;

use comrak::nodes::{NodeHtmlBlock, NodeValue};
use comrak::{Anchorizer, Arena, Options, format_html, parse_document};
use syntect::html::{ClassStyle, ClassedHTMLGenerator};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

use crate::assets::{self, FIGURES, SOURCES};

const REPOSITORY: &str = "https://github.com/radiosilence/askamastar/blob/main/";
/// Where this is, as the README says it.
const HERE: &str = "https://askamastar.radiosilence.dev";
/// Where the README and the docs have their figures from.
const RAW: &str = "https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/";
pub const API: &str = "https://docs.rs/askamastar/latest/askamastar/";

/// What a page is made from.
struct Source {
    /// What its address is, with nothing for the README.
    name: &'static str,
    title: &'static str,
    /// Where it is in the repository.
    path: &'static str,
    text: &'static str,
    has_kitchen: bool,
}

const SOURCES_OF_PAGES: [Source; 6] = [
    Source {
        name: "",
        title: "askamastar",
        path: "README.md",
        text: include_str!("../../README.md"),
        has_kitchen: false,
    },
    Source {
        name: "tutorial",
        title: "Tutorial",
        path: "docs/tutorial.md",
        text: include_str!("../../docs/tutorial.md"),
        has_kitchen: true,
    },
    Source {
        name: "how-it-works",
        title: "How it works",
        path: "docs/how-it-works.md",
        text: include_str!("../../docs/how-it-works.md"),
        has_kitchen: true,
    },
    Source {
        name: "reference",
        title: "Reference",
        path: "docs/reference.md",
        text: include_str!("../../docs/reference.md"),
        has_kitchen: false,
    },
    Source {
        name: "guide",
        title: "Guide",
        path: "docs/guide.md",
        text: include_str!("../../docs/guide.md"),
        has_kitchen: false,
    },
    Source {
        name: "changelog",
        title: "Changelog",
        path: "CHANGELOG.md",
        text: include_str!("../../CHANGELOG.md"),
        has_kitchen: false,
    },
];

/// Where docs.rs has what the docs name. `tests::the_api_has_what_the_docs_name` checks each against what `cargo doc`
/// writes.
const ITEMS: [(&str, &str); 12] = [
    ("Back", "struct.Back.html"),
    ("Page::changes", "trait.Page.html#method.changes"),
    ("Page::load", "trait.Page.html#tymethod.load"),
    ("Part", "trait.Part.html"),
    ("Part::changes", "trait.Part.html#tymethod.changes"),
    ("Part::into_live", "trait.Part.html#method.into_live"),
    ("Part::live", "trait.Part.html#method.live"),
    ("Topics", "struct.Topics.html"),
    ("Topics::changed", "struct.Topics.html#method.changed"),
    ("every()", "fn.every.html"),
    ("keep()", "fn.keep.html"),
    ("watch()", "fn.watch.html"),
];

/// A page as it is shown.
pub struct Doc {
    pub name: &'static str,
    pub title: &'static str,
    /// Its first paragraph, for whoever lists it.
    pub says: String,
    pub has_kitchen: bool,
    pub body: String,
    /// What is under each heading, and first what is before any.
    pub sections: Vec<Section>,
    /// The links in it that stay on the site, each with the name of the page and the heading.
    links: Vec<(String, String)>,
}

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

    /// The headings to choose from at the head of the page.
    pub fn contents(&self) -> impl Iterator<Item = (&str, &str)> {
        let named = |section: &'_ Section| section.level == 2;
        let sections = self.sections.iter().filter(move |section| named(section));
        sections.filter_map(|section| Some((section.id.as_deref()?, section.title.as_str())))
    }
}

static DOCS: LazyLock<Vec<Doc>> = LazyLock::new(|| render().unwrap_or_else(|e| panic!("{e}")));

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

fn render() -> Result<Vec<Doc>, String> {
    let syntaxes = two_face::syntax::extra_newlines();
    let docs = SOURCES_OF_PAGES
        .iter()
        .map(|source| page(source, &syntaxes).map_err(|e| format!("{}: {e}", source.path)));
    let docs = docs.collect::<Result<Vec<_>, _>>()?;
    for doc in &docs {
        for (name, heading) in &doc.links {
            let to = docs.iter().find(|to| to.name == name);
            let to = to.ok_or_else(|| format!("{} leads to /{name}", doc.title))?;
            let is_there = |section: &Section| section.id.as_ref() == Some(heading);
            if !heading.is_empty() && !to.sections.iter().any(is_there) {
                return Err(format!("{} leads to /{name}#{heading}", doc.title));
            }
        }
    }
    Ok(docs)
}

fn page(source: &Source, syntaxes: &SyntaxSet) -> Result<Doc, String> {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.header_id_prefix = Some(String::new());
    // The text is the repository's own, and its figures are HTML.
    options.render.r#unsafe = true;

    let arena = Arena::new();
    let root = parse_document(&arena, source.text, &options);

    // The README and the changelog begin with their titles. The docs have theirs from the crate, so their headings are a
    // level higher than they are on a page.
    let is_title = |value: &NodeValue| matches!(value, NodeValue::Heading(h) if h.level == 1);
    let title = root
        .first_child()
        .filter(|first| is_title(&first.data().value));
    let deeper = u8::from(title.is_none());
    if let Some(title) = title {
        title.detach();
    }

    let mut sections = vec![Section {
        id: None,
        level: 1,
        title: source.title.to_owned(),
        text: String::new(),
        code: String::new(),
    }];
    let mut links = Vec::new();
    let mut says = String::new();
    let mut anchors = Anchorizer::new();
    for block in root.children() {
        let text = block.collect_text();
        let mut data = block.data_mut();
        match &mut data.value {
            NodeValue::Heading(heading) => {
                heading.level += deeper;
                sections.push(Section {
                    id: Some(anchors.anchorize(&text)),
                    level: heading.level,
                    title: text,
                    text: String::new(),
                    code: String::new(),
                });
                continue;
            }
            NodeValue::CodeBlock(code) => {
                let section = sections.last_mut().expect("one is there from the start");
                section.code += &code.literal;
                let html = highlighted(syntaxes, &code.info, &code.literal)?;
                data.value = NodeValue::HtmlBlock(NodeHtmlBlock::new(html));
                continue;
            }
            NodeValue::HtmlBlock(html) => {
                html.literal = figure(&html.literal)?;
                continue;
            }
            NodeValue::Paragraph if says.is_empty() => {
                says = text.split_whitespace().collect::<Vec<_>>().join(" ");
            }
            _ => {}
        }
        drop(data);
        let section = sections.last_mut().expect("one is there from the start");
        for inner in block.descendants() {
            match &mut inner.data_mut().value {
                NodeValue::Link(link) => link.url = leads(&link.url, source.name, &mut links)?,
                NodeValue::Text(text) => section.text += text,
                NodeValue::Code(code) => section.text += &code.literal,
                NodeValue::SoftBreak | NodeValue::LineBreak => section.text.push(' '),
                NodeValue::HtmlInline(html) if html.starts_with("<img") => *html = figure(html)?,
                NodeValue::CodeBlock(_) => return Err("there is code in a list".to_owned()),
                NodeValue::Paragraph | NodeValue::TableCell | NodeValue::Item(_)
                    if !section.text.is_empty() && !section.text.ends_with(' ') =>
                {
                    section.text.push(' ');
                }
                _ => {}
            }
        }
    }

    let mut body = String::new();
    format_html(root, &options, &mut body).map_err(|e| e.to_string())?;
    let body = body
        .replace("<table>", "<div class=\"table\"><table>")
        .replace("</table>", "</table></div>");
    Ok(Doc {
        name: source.name,
        title: source.title,
        says,
        has_kitchen: source.has_kitchen,
        body,
        sections,
        links,
    })
}

/// Where a link leads from here. One to another of the pages stays on the site and is added to `links`.
fn leads(url: &str, from: &str, links: &mut Vec<(String, String)>) -> Result<String, String> {
    let (to, heading) = url.split_once('#').unwrap_or((url, ""));
    let name = if to.is_empty() {
        from.to_owned()
    } else if let Some(item) = to.strip_prefix("crate::") {
        let page = item.replace('_', "-");
        if SOURCES_OF_PAGES.iter().any(|source| source.name == page) {
            page
        } else {
            let known = ITEMS.iter().find(|(name, _)| *name == item);
            let (_, at) = known.ok_or_else(|| format!("nothing is known of {url}"))?;
            return Ok(format!("{API}{at}"));
        }
    } else if let Some(file) = to.strip_prefix(REPOSITORY)
        && let Some(source) = SOURCES_OF_PAGES.iter().find(|source| source.path == file)
    {
        source.name.to_owned()
    } else if to.starts_with("https://") {
        return Ok(url.strip_prefix(HERE).unwrap_or(url).to_owned());
    } else {
        return Err(format!("{url} leads nowhere"));
    };
    links.push((name.clone(), heading.to_owned()));
    let heading = url.find('#').map_or("", |at| &url[at..]);
    Ok(if to.is_empty() {
        heading.to_owned()
    } else {
        format!("/{name}{heading}")
    })
}

/// A figure from the site's own files, with its size, so that nothing moves when it comes.
fn figure(html: &str) -> Result<String, String> {
    let Some((before, rest)) = html.split_once(RAW) else {
        return Err(format!("there is HTML that is not a figure: {html}"));
    };
    let (name, after) = rest.split_once('"').ok_or("a figure has no end")?;
    let drawn = FIGURES
        .iter()
        .find(|(path, _)| *path == format!("docs/{name}"));
    let (_, drawn) = drawn.ok_or_else(|| format!("there is no {name}"))?;
    let size = |of: &str| {
        let (_, rest) = drawn.split_once(&format!(" {of}=\""))?;
        rest.split_once('"').map(|(size, _)| size)
    };
    let (Some(width), Some(height)) = (size("width"), size("height")) else {
        return Err(format!("{name} has no size"));
    };
    let url = assets::find(name).ok_or("it is an asset as well")?;
    let sized = |when| {
        format!("{before}{url}\" width=\"{width}\" height=\"{height}\" loading=\"{when}\"{after}")
    };
    // The cover is at the top of the first page. The others are asked for, and begin to move, as they come into sight, and
    // where they do not fit they are moved along and stay large enough to read.
    Ok(match name {
        "cover.svg" => sized("eager"),
        _ => format!("<div class=\"figure\">{}</div>\n", sized("lazy").trim_end()),
    })
}

/// Code with its words marked by what they are, and where in the examples it is from.
fn highlighted(syntaxes: &SyntaxSet, info: &str, code: &str) -> Result<String, String> {
    let language = info.split(',').next().unwrap_or("");
    let syntax = match language {
        "text" => Some(syntaxes.find_syntax_plain_text()),
        language => syntaxes.find_syntax_by_token(language),
    };
    let syntax = syntax.ok_or_else(|| format!("no syntax is known for {language:?}"))?;
    let style = ClassStyle::SpacedPrefixed { prefix: "c-" };
    let mut html = ClassedHTMLGenerator::new_with_class_style(syntax, syntaxes, style);
    // rustdoc compiles these lines and leaves them out.
    let is_shown = |line: &&str| language != "rust" || !(*line == "#\n" || line.starts_with("# "));
    for line in LinesWithEndings::from(code).filter(is_shown) {
        html.parse_html_for_line_which_includes_newline(line)
            .map_err(|e| e.to_string())?;
    }
    let mut block = format!("<pre><code>{}</code></pre>", html.finalize());
    if let Some((path, line)) = whence(code) {
        write!(
            block,
            "<p class=\"whence\"><a href=\"{REPOSITORY}{path}#L{line}\">{path}</a></p>"
        )
        .expect("a string can be written to");
    }
    Ok(format!("<div class=\"code\">{block}</div>\n"))
}

/// The example that has `code`, however far in, and the line it is on.
fn whence(code: &str) -> Option<(&'static str, usize)> {
    if code.lines().count() < 2 {
        return None;
    }
    (0..8).find_map(|steps| {
        let indent = "  ".repeat(steps);
        let lines = code.lines().map(|line| match line {
            "" => "\n".to_owned(),
            line => format!("{indent}{line}\n"),
        });
        let lines: String = lines.collect();
        SOURCES.iter().find_map(|(path, text)| {
            let at = text.find(&lines)?;
            Some((*path, text[..at].matches('\n').count() + 1))
        })
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use super::*;

    #[test]
    fn every_page_can_be_drawn_and_every_link_in_it_leads_somewhere() {
        let docs = render().unwrap();
        assert_eq!(docs.len(), SOURCES_OF_PAGES.len());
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
    fn a_link_that_leads_nowhere_is_an_error() {
        for url in ["crate::Nothing", "docs/guide.md", "crate::Part::lives"] {
            assert!(leads(url, "", &mut Vec::new()).is_err(), "{url}");
        }
        assert!(figure(&format!("<img alt=\"\" src=\"{RAW}nothing.svg\">")).is_err());
        assert!(figure("<script>").is_err());
    }

    #[test]
    fn a_link_to_another_page_stays_on_the_site() {
        let mut links = Vec::new();
        let mut leads = |url: &str| leads(url, "guide", &mut links).unwrap();
        assert_eq!(leads("crate::how_it_works"), "/how-it-works");
        assert_eq!(
            leads("crate::reference#what-it-costs"),
            "/reference#what-it-costs"
        );
        assert_eq!(leads(&format!("{REPOSITORY}docs/tutorial.md")), "/tutorial");
        assert_eq!(leads("#one-page-twice"), "#one-page-twice");
        assert_eq!(leads("https://axum.rs/#a"), "https://axum.rs/#a");
        assert_eq!(leads(&format!("{HERE}/kitchen")), "/kitchen");
        assert_eq!(leads("crate::Part"), format!("{API}trait.Part.html"));
        assert_eq!(links.len(), 4);
    }

    #[test]
    fn code_says_which_example_it_is_from() {
        let (path, line) = whence("#[get(\"/\")]\nstruct Pass {}\n").unwrap();
        let (_, text) = SOURCES.iter().find(|(name, _)| *name == path).unwrap();
        assert_eq!(text.lines().nth(line - 1), Some("#[get(\"/\")]"));
        assert_eq!(whence("nothing\nof the kind\n"), None);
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
