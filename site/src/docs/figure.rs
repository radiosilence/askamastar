//! The figures in the docs, from the site's own files.

use std::fmt::Write as _;

use super::WINDOW;
use crate::assets::{self, FIGURES};

/// Where the README and the docs have them from.
const RAW: &str = "https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/";

/// The star at the head of the README. Every page has it in its navigation.
const LOGO: &str = "logo.svg";

/// What is shown in place of a picture that the README has of the list, open in two windows. It has pictures since nothing
/// runs where it is read, and here the list does. The first page begins with two windows, just above the first picture.
fn live(name: &str) -> Option<String> {
    match name {
        "tick.svg" | "tick-narrow.svg" => Some(String::new()),
        "add.svg" | "add-narrow.svg" => Some(windows("later-")),
        _ => None,
    }
}

/// The list as each of the two who share it has it, in a frame whose `id` is their name after `before`.
pub fn windows(before: &str) -> String {
    let window = |name: &str| {
        let id = name.to_lowercase();
        format!(
            r#"<figure class="m-0">
<figcaption class="mb-2 text-meta text-muted">{name}’s window</figcaption>
<iframe class="block h-[21rem] w-full border border-rule md:h-[31rem]" loading="lazy" id="{before}{id}" src="{WINDOW}/" title="The list, as {name} has it"></iframe>
</figure>
"#
        )
    };
    let both = ["Nell", "Idris"].map(window).concat();
    format!(
        "<div class=\"windows my-8 grid max-w-[70rem] gap-x-8 gap-y-5 md:grid-cols-2\">\n{both}</div>\n"
    )
}

/// An `<img>` of the docs as it is shown here, or a `<picture>` of one that is drawn for a narrow window as well. Each has
/// its size, so that nothing moves when it comes.
pub fn figure(html: &str) -> Result<String, String> {
    let mut parts = html.trim_end().split(RAW);
    let mut shown = parts.next().unwrap_or_default().to_owned();
    let mut is_figure = false;
    for part in parts {
        let (name, after) = part.split_once('"').ok_or("a figure has no end")?;
        if name == LOGO {
            return Ok(String::new());
        }
        if let Some(live) = live(name) {
            return Ok(live);
        }
        let (width, height) = size(name)?;
        let url = assets::find(name).ok_or_else(|| format!("there is no {name}"))?;
        write!(
            shown,
            "{url}\" width=\"{width}\" height=\"{height}\"{after}"
        )
        .map_err(|e| e.to_string())?;
        is_figure = true;
    }
    if !is_figure {
        return Err(format!("there is HTML that is not a figure: {html}"));
    }
    // It is asked for, and begins to move, as it comes into sight.
    let shown = shown.replace("<img ", "<img loading=\"lazy\" ");
    Ok(format!("<div class=\"figure\">{shown}</div>\n"))
}

/// How wide and how high a figure says that it is.
fn size(name: &str) -> Result<(&'static str, &'static str), String> {
    let path = format!("docs/{name}");
    let figure = FIGURES.iter().find(|(at, _)| *at == path);
    let (_, svg) = figure.ok_or_else(|| format!("there is no {name}"))?;
    let attribute = |name| {
        let (_, rest) = svg.split_once(&format!(" {name}=\""))?;
        rest.split_once('"').map(|(value, _)| value)
    };
    let size = attribute("width").zip(attribute("height"));
    size.ok_or_else(|| format!("{name} does not say its size"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_figure_is_the_sites_own_and_has_its_size() {
        let html = figure(&format!(r#"<img alt="parts" src="{RAW}tree.svg">"#)).unwrap();
        assert!(
            html.contains(r#"<img loading="lazy" alt="parts" src="/assets/tree.svg?v="#),
            "{html}"
        );
        assert!(html.contains(r#"" width="840" height="470">"#), "{html}");
    }

    #[test]
    fn a_picture_of_the_two_windows_is_the_two_windows() {
        let picture = |name| {
            figure(&format!(
                r#"<picture>
<source media="(max-width: 40rem)" srcset="{RAW}{name}-narrow.svg">
<img alt="two windows" src="{RAW}{name}.svg">
</picture>"#
            ))
        };
        assert_eq!(picture("tick").unwrap(), "");
        let live = picture("add").unwrap();
        assert_eq!(live.matches("<iframe").count(), 2, "{live}");
        assert!(
            live.contains(r#" id="later-nell" src="/window/""#),
            "{live}"
        );
        assert!(!live.contains("<img"), "{live}");
    }

    #[test]
    fn the_head_of_the_readme_is_left_to_the_first_page() {
        let html = figure(&format!(r#"<img alt="a star" src="{RAW}logo.svg">"#)).unwrap();
        assert_eq!(html, "");
    }

    #[test]
    fn what_is_not_a_figure_or_not_there_is_an_error() {
        assert!(figure(&format!(r#"<img alt="" src="{RAW}nothing.svg">"#)).is_err());
        assert!(figure("<script>").is_err());
    }
}
