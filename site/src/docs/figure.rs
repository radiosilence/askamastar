//! The figures in the docs, from the site's own files.

use crate::assets::{self, FIGURES};

/// Where the README and the docs have them from.
const RAW: &str = "https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/";

/// An `<img>` of the docs as it is shown here. It has its size, so that nothing moves when it comes.
pub fn figure(html: &str) -> Result<String, String> {
    let Some((before, rest)) = html.split_once(RAW) else {
        return Err(format!("there is HTML that is not a figure: {html}"));
    };
    let (name, after) = rest.split_once('"').ok_or("a figure has no end")?;
    let (width, height) = size(name)?;
    let url = assets::find(name).ok_or_else(|| format!("there is no {name}"))?;
    let image = |loading| {
        format!(
            r#"{before}{url}" width="{width}" height="{height}" loading="{loading}"{}"#,
            after.trim_end()
        )
    };
    // The cover is at the top of the first page. The others are asked for, and begin to move, as they come into sight.
    // Where one does not fit it can be moved along, and stays large enough to read.
    Ok(match name {
        "cover.svg" => image("eager"),
        _ => format!("<div class=\"figure\">{}</div>\n", image("lazy")),
    })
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
        let html = figure(&format!(r#"<img alt="a rail" src="{RAW}cover.svg">"#)).unwrap();
        assert!(
            html.starts_with(r#"<img alt="a rail" src="/assets/cover.svg?v="#),
            "{html}"
        );
        assert!(
            html.ends_with(r#"" width="840" height="300" loading="eager">"#),
            "{html}"
        );
    }

    #[test]
    fn what_is_not_a_figure_or_not_there_is_an_error() {
        assert!(figure(&format!(r#"<img alt="" src="{RAW}nothing.svg">"#)).is_err());
        assert!(figure("<script>").is_err());
    }
}
