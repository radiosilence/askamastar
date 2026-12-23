//! What the site is called and what it is set in. There are two of them, and `BRAND` in the environment says which of them a
//! server shows. Whatever differs is here, in `assets/ring.css` and in `assets/ring/`.

use std::borrow::Cow;
use std::sync::LazyLock;

use crate::assets::{FIGURES, RING};
use crate::docs::Doc;

/// What the crate is called in the text of the docs.
const CRATE: &str = "askamastar";
/// What has just changed is in this colour in the figures, and here if a brand has no other.
const RED: &str = "#e8001c";

pub struct Brand {
    pub name: &'static str,
    /// The colour of what has just changed.
    new: &'static str,
    /// What is laid over `assets/style/`.
    pub style: &'static str,
    /// Pictures that are shown in place of the kitchen's of the same names, and others.
    pub pictures: &'static [(&'static str, &'static [u8])],
    pub icon: &'static str,
    pub card: &'static [u8],
    /// Who is on the first page: a picture, and what is in it.
    pub her: Option<(&'static str, &'static str)>,
    /// What is told before the story in the README, and what after it.
    around: [&'static str; 2],
}

const ASKAMASTAR: Brand = Brand {
    name: CRATE,
    new: RED,
    style: "",
    pictures: &[],
    icon: include_str!("../assets/icon.svg"),
    card: include_bytes!("../assets/card.jpg"),
    her: None,
    around: [""; 2],
};

const LITACANRANA: Brand = Brand {
    name: "litacanrana",
    new: "#00875a",
    style: include_str!("../assets/ring.css"),
    pictures: RING,
    icon: include_str!("../assets/ring/icon.svg"),
    card: include_bytes!("../assets/ring/card.jpg"),
    her: Some((
        "her.webp",
        "A masked wrestler in a long coat, crouched on the top rope. Kitchen tickets fly up around her.",
    )),
    around: [
        include_str!("../assets/ring/before.html"),
        include_str!("../assets/ring/after.html"),
    ],
};

/// The one that this server shows.
pub static BRAND: LazyLock<Brand> = LazyLock::new(|| match std::env::var("BRAND").as_deref() {
    Err(_) | Ok("" | "askamastar") => ASKAMASTAR,
    Ok("litacanrana") => LITACANRANA,
    Ok(other) => panic!("there is no brand {other:?}"),
});

/// Its logo, as every page has it.
pub static LOGO: LazyLock<String> = LazyLock::new(|| BRAND.logo());

impl Brand {
    /// A drawing with what has just changed in this brand's colour.
    pub fn colored<'a>(&self, svg: &'a str) -> Cow<'a, str> {
        if self.new == RED {
            svg.into()
        } else {
            svg.replace(RED, self.new).into()
        }
    }

    /// In the colour of what is around it but for the part that has changed.
    fn logo(&self) -> String {
        let of_the_crate = FIGURES.iter().find(|(path, _)| *path == "docs/logo.svg");
        let svg = match of_the_crate {
            Some((_, svg)) if self.name == CRATE => svg,
            _ => self.icon,
        };
        let parts = svg.split_inclusive('>');
        let parts = parts.filter(|tag| tag.trim_start().starts_with("<path"));
        let parts = parts.collect::<String>();
        format!(
            "<svg viewBox=\"0 0 64 64\" fill=\"currentColor\" aria-hidden=\"true\">{parts}</svg>"
        )
    }

    /// The README as the first page has it. Its story ends at the first line across it.
    pub fn told(&self, readme: &str) -> String {
        let (story, rest) = readme.split_at(readme.find("<hr").unwrap_or(readme.len()));
        let [before, after] = self.around;
        [before, story, after, rest].concat()
    }

    /// Has a page say this name wherever it says the crate's.
    pub fn rename(&self, doc: &mut Doc) {
        if self.name == CRATE {
            return;
        }
        doc.body = self.named(&doc.body);
        doc.says = doc.says.replace(CRATE, self.name);
        for section in &mut doc.sections {
            for text in [&mut section.title, &mut section.text, &mut section.code] {
                *text = text.replace(CRATE, self.name);
            }
        }
    }

    /// HTML with this name in its text. What is in a tag stays as it is, so that a link leads where it did.
    fn named(&self, html: &str) -> String {
        let pieces = html.split_inclusive('>').map(|piece| {
            let (text, tag) = piece.split_at(piece.find('<').unwrap_or(piece.len()));
            text.replace(CRATE, self.name) + tag
        });
        pieces.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docs;

    #[test]
    fn a_name_is_changed_where_it_is_read_and_not_where_a_link_leads() {
        let html = r#"askamastar <a href="https://docs.rs/askamastar">askamastar's</a> <code>askamastar::Page</code>"#;
        assert_eq!(
            LITACANRANA.named(html),
            r#"litacanrana <a href="https://docs.rs/askamastar">litacanrana's</a> <code>litacanrana::Page</code>"#
        );
        assert_eq!(ASKAMASTAR.named(html), html);
    }

    #[test]
    fn the_match_is_told_around_the_evening_in_the_kitchen() {
        let readme = &docs::named("").unwrap().body;
        assert_eq!(ASKAMASTAR.told(readme), *readme);
        let page = LITACANRANA.told(readme);
        let at = |words| {
            page.find(words)
                .unwrap_or_else(|| panic!("nothing says {words}"))
        };
        let told = [
            "there is a ring",
            "Pauline had worked the pass",
            "Table nine, one apple tart",
            "cutting a tart",
            "Using it",
        ];
        assert!(told.map(at).is_sorted());
    }

    #[test]
    fn each_has_a_logo_with_one_part_that_has_changed() {
        for brand in [ASKAMASTAR, LITACANRANA] {
            let logo = brand.logo();
            assert!(logo.matches("<path").count() > 1, "{logo}");
            assert_eq!(logo.matches("class=\"r\"").count(), 1, "{logo}");
        }
    }
}
