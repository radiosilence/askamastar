//! A page from its Markdown.

use comrak::nodes::{AstNode, NodeHtmlBlock, NodeValue};
use comrak::{Anchorizer, Arena, Options, format_html, parse_document};

use super::code;
use super::figure::figure;
use super::links::Leads;
use super::{Doc, Section, Source};

pub fn draw(source: &Source) -> Result<Doc, String> {
    let options = options();
    let arena = Arena::new();
    let root = parse_document(&arena, source.text, &options);
    let had_title = take_title(root);

    let mut reader = Reader::new(source, had_title);
    for block in root.children() {
        reader.block(block)?;
    }

    let mut doc = reader.doc;
    format_html(root, &options, &mut doc.body).map_err(|e| e.to_string())?;
    // A table that does not fit is moved along by itself.
    doc.body = doc
        .body
        .replace("<table>", "<div class=\"table\"><table>")
        .replace("</table>", "</table></div>");
    Ok(doc)
}

fn options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.header_id_prefix = Some(String::new());
    // The text is the repository's own, and its figures are HTML.
    options.render.r#unsafe = true;
    options
}

/// Takes the title off a file that begins with one, or with a picture over one, since the page has it from the site.
/// Whether there was one.
fn take_title<'a>(root: &'a AstNode<'a>) -> bool {
    let is_picture = |node: &&AstNode| matches!(&node.data().value, NodeValue::HtmlBlock(_));
    let is_title =
        |node: &&AstNode| matches!(&node.data().value, NodeValue::Heading(h) if h.level == 1);
    let title = root.children().find(|node| !is_picture(node));
    let title = title.filter(is_title);
    title.inspect(|title| title.detach()).is_some()
}

/// Reads a page a block at a time, and leaves in each what the page is to show.
struct Reader {
    doc: Doc,
    anchors: Anchorizer,
    /// How many levels a heading is lowered by. A file without a title has its chapters at the level of one.
    lowered: u8,
}

impl Reader {
    fn new(source: &Source, had_title: bool) -> Self {
        let before_any_heading = Section {
            level: 1,
            title: source.title.to_owned(),
            ..Section::default()
        };
        Self {
            doc: Doc {
                name: source.name,
                title: source.title,
                has_kitchen: source.has_kitchen,
                says: String::new(),
                body: String::new(),
                sections: vec![before_any_heading],
                links: Vec::new(),
            },
            anchors: Anchorizer::new(),
            lowered: u8::from(!had_title),
        }
    }

    fn section(&mut self) -> &mut Section {
        let last = self.doc.sections.last_mut();
        last.expect("there is one from the start")
    }

    fn block<'a>(&mut self, block: &'a AstNode<'a>) -> Result<(), String> {
        let text = block.collect_text();
        let mut data = block.data_mut();
        match &mut data.value {
            NodeValue::Heading(heading) => {
                heading.level += self.lowered;
                self.doc.sections.push(Section {
                    id: Some(self.anchors.anchorize(&text)),
                    level: heading.level,
                    title: text,
                    ..Section::default()
                });
            }
            NodeValue::CodeBlock(code) => {
                self.section().code += &code.literal;
                let html = code::block(&code.info, &code.literal)?;
                data.value = NodeValue::HtmlBlock(NodeHtmlBlock::new(html));
            }
            NodeValue::HtmlBlock(html) => html.literal = figure(&html.literal)?,
            value => {
                if self.doc.says.is_empty() && matches!(value, NodeValue::Paragraph) {
                    let words: Vec<_> = text.split_whitespace().collect();
                    self.doc.says = words.join(" ");
                }
                drop(data);
                self.words(block)?;
            }
        }
        Ok(())
    }

    /// Reads what a paragraph, a list or a table says, and has its links lead where they do from here.
    fn words<'a>(&mut self, block: &'a AstNode<'a>) -> Result<(), String> {
        for node in block.descendants() {
            match &mut node.data_mut().value {
                NodeValue::Link(link) => {
                    let leads = Leads::of(&link.url, self.doc.name)?;
                    link.url = leads.address();
                    self.doc.links.push(leads);
                }
                NodeValue::Text(text) => self.section().text += text,
                NodeValue::Code(code) => self.section().text += &code.literal,
                NodeValue::HtmlInline(html) if html.starts_with("<img") => *html = figure(html)?,
                NodeValue::CodeBlock(_) => return Err("there is code in a list".to_owned()),
                // Whatever ends a line or begins something parts the words on either side.
                NodeValue::SoftBreak
                | NodeValue::LineBreak
                | NodeValue::Paragraph
                | NodeValue::TableCell
                | NodeValue::Item(_) => {
                    let text = &mut self.section().text;
                    if !text.is_empty() && !text.ends_with(' ') {
                        text.push(' ');
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(text: &'static str) -> Result<Doc, String> {
        draw(&Source {
            name: "",
            title: "The page",
            path: "page.md",
            text,
            has_kitchen: false,
        })
    }

    #[test]
    fn a_page_is_read_a_section_at_a_time() {
        let doc =
            drawn("What it\nis.\n\n# One\n\n- a `b`\n- c\n\n```text\nd\n```\n\n## Two\n\ne\n")
                .unwrap();
        assert_eq!(doc.says, "What it is.");
        let sections = doc.sections.iter().map(|section| {
            let Section {
                level,
                title,
                text,
                code,
                ..
            } = section;
            (*level, title.as_str(), text.as_str(), code.as_str())
        });
        let sections: Vec<_> = sections.collect();
        assert_eq!(
            sections,
            [
                (1, "The page", "What it is.", ""),
                (2, "One", "a b c", "d\n"),
                (3, "Two", "e", ""),
            ]
        );
        assert_eq!(doc.contents().collect::<Vec<_>>(), [("one", "One")]);
    }

    #[test]
    fn a_title_is_taken_off_and_the_rest_stays_at_its_level() {
        let doc = drawn("# Changelog\n\n## 0.1.0\n").unwrap();
        assert!(doc.body.starts_with("<h2 id="), "{}", doc.body);
        assert!(!doc.body.contains("Changelog"));

        let under_a_picture = drawn(
            "<img src=\"https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/logo.svg\">\n\n# A\n\nb\n",
        );
        assert_eq!(under_a_picture.unwrap().body.trim(), "<p>b</p>");
    }

    #[test]
    fn what_cannot_be_made_sense_of_is_an_error() {
        for text in [
            "[a](b.md)",
            "<script></script>",
            "- a\n\n  ```rust\n  b\n  ```\n",
        ] {
            assert!(drawn(text).is_err(), "{text}");
        }
    }
}
