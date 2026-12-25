//! The code in the docs: its words marked by what they are, and which example it is cut from.

use super::highlight::highlight;
use super::links::REPOSITORY;
use crate::assets::EXAMPLES;

/// How far in a piece of an example may have been before it was cut out, in steps of two spaces.
const DEEPEST: usize = 8;

/// A block of code as it is shown. `info` is what is after its first three backticks.
pub fn block(info: &str, code: &str) -> Result<String, String> {
    let language = info.split(',').next().unwrap_or_default();
    let words = highlight(language, &shown(language, code))?;
    let from = whence(code).map_or_else(String::new, |(path, line)| {
        format!(r#"<p class="whence"><a href="{REPOSITORY}{path}#L{line}">{path}</a></p>"#)
    });
    Ok(format!(
        "<div class=\"listing\"><pre tabindex=\"0\"><code>{words}</code></pre>{from}</div>\n"
    ))
}

/// Code as rustdoc would show it: it compiles a line that begins like this, and leaves it out.
fn shown(language: &str, code: &str) -> String {
    let is_hidden = |line: &&str| language == "rust" && (*line == "#\n" || line.starts_with("# "));
    let lines = code.split_inclusive('\n');
    lines.filter(|line| !is_hidden(line)).collect()
}

/// The example that `code` is cut from, and the line that it begins on. A single line may be in many.
fn whence(code: &str) -> Option<(&'static str, usize)> {
    if code.lines().count() < 2 {
        return None;
    }
    (0..DEEPEST).find_map(|steps| {
        let code = indented(code, steps);
        EXAMPLES.iter().find_map(|(path, text)| {
            let at = text.find(&code)?;
            Some((*path, text[..at].matches('\n').count() + 1))
        })
    })
}

fn indented(code: &str, steps: usize) -> String {
    let indent = "  ".repeat(steps);
    let lines = code.lines().map(|line| match line {
        "" => "\n".to_owned(),
        line => format!("{indent}{line}\n"),
    });
    lines.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_says_which_example_it_is_from() {
        let (path, line) = whence("#[get(\"/\")]\npub struct List {\n").unwrap();
        let (_, text) = EXAMPLES.iter().find(|(name, _)| *name == path).unwrap();
        assert_eq!(text.lines().nth(line - 1), Some("#[get(\"/\")]"));
        assert_eq!(whence("nothing\nof the kind\n"), None);
    }

    #[test]
    fn code_is_found_however_far_in_it_was() {
        let (path, line) = whence("db.tick_step(id, done);\nback.or(&List::at())\n").unwrap();
        assert!(path.starts_with("examples/") && line > 1, "{path}:{line}");
    }

    #[test]
    fn a_line_that_rustdoc_hides_is_not_shown() {
        let code = "# use hidden;\n#\n#[derive(Clone)]\nstruct Shown;\n";
        assert_eq!(shown("rust", code), "#[derive(Clone)]\nstruct Shown;\n");
        assert_eq!(shown("toml", "# a comment\n"), "# a comment\n");
    }
}
