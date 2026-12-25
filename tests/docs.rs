//! The README and the pages of `docs/`: the code in them is what the examples run, and what they lead to is there.

use std::fs::{read_dir, read_to_string};
use std::path::Path;

const PAGES: [&str; 5] = [
    "README.md",
    "docs/guide.md",
    "docs/how-it-works.md",
    "docs/reference.md",
    "docs/tutorial.md",
];

const REPOSITORY: &str = "https://github.com/radiosilence/askamastar/";

/// Its blocks of code, each with the language it is said to be in and the text since the one before it.
fn blocks(page: &str) -> Vec<(&str, &str, &str)> {
    let parts: Vec<_> = page.split("```").collect();
    let (blocks, _) = parts.as_chunks::<2>();
    blocks
        .iter()
        .map(|[text, block]| {
            let (language, code) = block.split_once('\n').unwrap();
            (*text, language, code)
        })
        .collect()
}

/// Everything in the examples, their templates, the site, which is an application as they are, and the tests of the
/// example that the reference is about.
fn examples() -> String {
    fn add(folder: &Path, all: &mut String) {
        for entry in read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                add(&path, all);
            } else {
                all.push_str(&read_to_string(path).unwrap());
            }
        }
    }
    let mut all = String::new();
    add(Path::new("examples"), &mut all);
    add(Path::new("templates"), &mut all);
    add(Path::new("site/src"), &mut all);
    all.push_str(&read_to_string("tests/albums.rs").unwrap());
    all
}

/// Whether `code` is in `examples`, however far in it is there.
fn is_in(examples: &str, code: &str) -> bool {
    (0..8).any(|steps| {
        let indent = "  ".repeat(steps);
        let lines = code.lines().map(|line| match line {
            "" => "\n".to_owned(),
            line => format!("{indent}{line}\n"),
        });
        examples.contains(&lines.collect::<String>())
    })
}

/// What `rustdoc` does not compile has to be in an example, which is compiled and has tests.
#[test]
fn the_code_shown_is_what_the_examples_run() {
    let examples = examples();
    for path in PAGES {
        let page = read_to_string(path).unwrap();
        // The guide has the code that somebody moves from beside the code that they move to.
        let mut is_before = false;
        for (since, language, code) in blocks(&page) {
            let last = |word: &str| since.rfind(&format!("\n\n{word}"));
            is_before = match (last("Before, "), last("After, ")) {
                (before, after) if before > after => true,
                (_, Some(_)) => false,
                _ => is_before && !since.contains("\n# "),
            };
            if !is_before && ["rust,ignore", "html", "css"].contains(&language) {
                assert!(
                    is_in(&examples, code),
                    "{path} has code that no example does:\n{code}"
                );
            }
        }
    }
}

#[test]
fn what_is_to_be_typed_can_be() {
    let manifest = read_to_string("Cargo.toml").unwrap();
    let (_, version) = manifest.split_once("\nversion = \"").unwrap();
    let (minor, _) = version.split_once('"').unwrap().0.rsplit_once('.').unwrap();
    for path in PAGES {
        for (_, language, code) in blocks(&read_to_string(path).unwrap()) {
            for line in code.lines() {
                if let Some(example) = line.strip_prefix("cargo run --example ") {
                    let at = [
                        format!("examples/{example}.rs"),
                        format!("examples/{example}/main.rs"),
                    ];
                    assert!(at.iter().any(|at| Path::new(at).exists()), "{path}: {line}");
                }
                if language == "toml" && line.starts_with("askamastar = ") {
                    assert_eq!(line, format!("askamastar = \"{minor}\""), "{path}");
                }
            }
        }
    }
}

/// The names of its headings, as GitHub and rustdoc make them.
fn headings(page: &str) -> Vec<String> {
    let text = blocks(page).into_iter().map(|(text, ..)| text);
    let rest = page.rsplit("```").next();
    let lines = text
        .chain(rest)
        .flat_map(str::lines)
        .filter(|line| line.starts_with('#'));
    lines
        .map(|line| {
            let name = line.trim_start_matches('#').trim().to_lowercase();
            let name = name.replace(' ', "-");
            name.chars()
                .filter(|c| c.is_alphanumeric() || *c == '-')
                .collect()
        })
        .collect()
}

#[test]
fn every_link_to_the_repository_leads_somewhere() {
    for path in PAGES {
        let page = read_to_string(path).unwrap();
        for link in page.split("](").skip(1) {
            let (link, _) = link.split_once(')').unwrap();
            let (to, heading) = link.split_once('#').unwrap_or((link, ""));
            let to = if to.is_empty() {
                path
            } else if let Some(file) = to
                .strip_prefix(REPOSITORY)
                .and_then(|to| to.split_once("/main/"))
            {
                file.1
            } else {
                // `cargo doc` checks those to the crate's own items, and `mise run links` those that leave.
                let is_known = link.starts_with("crate::") || link.starts_with("https://");
                assert!(is_known, "{path} leads to {link}");
                continue;
            };
            assert!(Path::new(to).exists(), "{path} leads to {link}");
            if !heading.is_empty() {
                let headings = headings(&read_to_string(to).unwrap());
                assert!(
                    headings.iter().any(|known| known == heading),
                    "{path} leads to {link}"
                );
            }
        }
    }
}

/// A route in the wrong file is an error that leads to the rule.
#[test]
fn the_compiler_leads_to_a_part_of_the_reference() {
    let check = read_to_string("macros/src/file.rs").unwrap();
    let (_, heading) = check.split_once("/reference/index.html#").unwrap();
    let (heading, _) = heading.split_once('"').unwrap();
    let headings = headings(&read_to_string("docs/reference.md").unwrap());
    assert!(headings.iter().any(|known| known == heading), "{heading}");
}

/// The README has a few of the costs, and the reference all of them.
#[test]
fn the_costs_are_the_same_everywhere() {
    let reference = read_to_string("docs/reference.md").unwrap();
    let readme = read_to_string("README.md").unwrap();
    let costs: Vec<_> = readme
        .lines()
        .filter(|line| line.starts_with("| "))
        .collect();
    assert_ne!(costs, [] as [&str; 0]);
    for line in costs {
        assert!(
            reference.contains(line),
            "the reference does not have\n{line}"
        );
    }
}
