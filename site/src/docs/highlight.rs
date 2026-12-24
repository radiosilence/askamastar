//! What each word of a piece of code is, as a class that `styles/code.css` has a colour for.

use std::fmt::Write as _;
use std::ops::Range;
use std::sync::LazyLock;

use askama::filters::{Html, escape};
use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};
use syntect::util::LinesWithEndings;

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Plain,
    Comment,
    Keyword,
    String,
    /// A number, or `true`.
    Literal,
    Type,
    /// What is called.
    Function,
    /// What a function is given.
    Parameter,
    /// What an element or a table has.
    Attribute,
    /// The name of an element.
    Tag,
}

impl Kind {
    fn class(self) -> Option<&'static str> {
        match self {
            Self::Plain => None,
            Self::Comment => Some("code-comment"),
            Self::Keyword => Some("code-keyword"),
            Self::String => Some("code-string"),
            Self::Literal => Some("code-literal"),
            Self::Type => Some("code-type"),
            Self::Function => Some("code-function"),
            Self::Parameter => Some("code-parameter"),
            Self::Attribute => Some("code-attribute"),
            Self::Tag => Some("code-tag"),
        }
    }
}

/// What the scopes of the syntaxes are here. The innermost that is in it says what a word is, and the first of two that
/// begin alike.
static SCOPES: LazyLock<Vec<(Scope, Kind)>> = LazyLock::new(|| {
    let scopes = [
        ("comment", Kind::Comment),
        ("constant", Kind::Literal),
        ("entity.name.function", Kind::Function),
        ("entity.name.macro", Kind::Function),
        ("entity.name.tag", Kind::Tag),
        ("entity.name", Kind::Type),
        ("entity.other.attribute-name", Kind::Attribute),
        ("keyword", Kind::Keyword),
        ("storage.type.numeric", Kind::Type),
        ("storage", Kind::Keyword),
        ("string", Kind::String),
        ("support.function", Kind::Function),
        ("support.macro", Kind::Function),
        ("support.type.property-name", Kind::Attribute),
        ("support", Kind::Type),
        ("variable.annotation", Kind::Attribute),
        ("variable.function", Kind::Function),
        ("variable.language", Kind::Keyword),
        ("variable.parameter", Kind::Parameter),
    ];
    scopes
        .map(|(scope, kind)| (Scope::new(scope).expect("it is a scope"), kind))
        .to_vec()
});

/// Code with each word that has a colour in a `<span>`. An error if nothing is known of the language.
pub fn highlight(language: &str, code: &str) -> Result<String, String> {
    let kinds = match language {
        "text" => vec![Kind::Plain; code.len()],
        "html" => template(code)?,
        language => kinds(syntax(language)?, code)?,
    };
    let mut html = String::new();
    let mut from = 0;
    for run in kinds.chunk_by(PartialEq::eq) {
        let Ok(text) = escape(&code[from..from + run.len()], Html);
        from += run.len();
        match run[0].class() {
            Some(class) => write!(html, "<span class=\"{class}\">{text}</span>"),
            None => write!(html, "{text}"),
        }
        .map_err(|e| e.to_string())?;
    }
    Ok(html)
}

fn syntax(language: &str) -> Result<&'static SyntaxReference, String> {
    let syntax = SYNTAXES.find_syntax_by_token(language);
    syntax.ok_or_else(|| format!("no syntax is known for {language:?}"))
}

/// What each byte of `code` belongs to.
fn kinds(syntax: &SyntaxReference, code: &str) -> Result<Vec<Kind>, String> {
    let mut parser = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut kinds = Vec::with_capacity(code.len());
    for line in LinesWithEndings::from(code) {
        let begins = kinds.len();
        let changes = parser
            .parse_line(line, &SYNTAXES)
            .map_err(|e| e.to_string())?;
        for (at, change) in changes {
            kinds.resize(begins + at, kind(&stack));
            stack.apply(&change).map_err(|e| e.to_string())?;
        }
        kinds.resize(begins + line.len(), kind(&stack));
    }
    if syntax.name == "Rust" {
        words(code, &mut kinds);
    }
    Ok(kinds)
}

fn kind(stack: &ScopeStack) -> Kind {
    let mut scopes = stack.as_slice().iter().rev();
    let known = scopes.find_map(|scope| {
        let known = SCOPES
            .iter()
            .find(|(prefix, _)| prefix.is_prefix_of(*scope));
        known.map(|(_, kind)| *kind)
    });
    known.unwrap_or_default()
}

/// The types that Rust has by itself, which its syntax takes for keywords.
const TYPES: [&str; 16] = [
    "bool", "char", "f32", "f64", "i8", "i16", "i32", "i64", "isize", "str", "u8", "u16", "u32",
    "u64", "u128", "usize",
];

/// What the syntax for Rust says otherwise or not at all: its own types, and one's own, which begin with a capital.
fn words(code: &str, kinds: &mut [Kind]) {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut from = 0;
    for word in code.split(|c| !is_word(c)) {
        let place = from..from + word.len();
        // Whatever is between two words is one character.
        from = place.end + code[place.end..].chars().next().map_or(0, char::len_utf8);
        let is = |kind| kinds[place.clone()].iter().all(|each| *each == kind);
        let is_type = is(Kind::Plain) && word.starts_with(char::is_uppercase)
            || is(Kind::Keyword) && TYPES.contains(&word);
        if is_type {
            kinds[place].fill(Kind::Type);
        }
    }
}

/// HTML with Askama's tags in it. A tag may be anywhere, within a name or a string as well, so the HTML is read with nothing
/// where they are, and what is in them is read as the Rust that most of it is.
fn template(code: &str) -> Result<Vec<Kind>, String> {
    let tags = tags(code);
    let mut without = code.as_bytes().to_vec();
    for byte in tags.iter().cloned().flatten() {
        if without[byte] != b'\n' {
            without[byte] = b' ';
        }
    }
    let without = String::from_utf8(without).map_err(|e| e.to_string())?;
    let mut all = kinds(syntax("html")?, &without)?;
    for tag in tags {
        let (from, to) = (tag.start + 2, tag.end - 2);
        all[tag.clone()].fill(Kind::Keyword);
        if code[tag].starts_with("{#") {
            all[from - 2..to + 2].fill(Kind::Comment);
            continue;
        }
        all[from..to].copy_from_slice(&kinds(syntax("rust")?, &code[from..to])?);
        // What a `{% %}` does is its first word, of which Rust knows only some.
        if code[..from].ends_with('%') {
            let inside = code[from..to].trim_start_matches(['-', '~', ' ', '\n']);
            let word = inside.split(char::is_whitespace).next().unwrap_or_default();
            let at = to - inside.len();
            all[at..at + word.len()].fill(Kind::Keyword);
        }
    }
    Ok(all)
}

/// Where each `{{ }}`, `{% %}` and `{# #}` is.
fn tags(code: &str) -> Vec<Range<usize>> {
    let mut tags = Vec::new();
    let mut from = 0;
    while let Some(at) = code[from..].find('{').map(|at| from + at) {
        let ends = match code.as_bytes().get(at + 1) {
            Some(b'{') => "}}",
            Some(b'%') => "%}",
            Some(b'#') => "#}",
            _ => "",
        };
        let end = code[at..].find(ends).filter(|_| !ends.is_empty());
        from = end.map_or(at + 1, |end| at + end + ends.len());
        if end.is_some() {
            tags.push(at..from);
        }
    }
    tags
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of `code` that have a colour, each with what it is.
    fn coloured(language: &str, code: &str) -> Vec<(String, String)> {
        let html = highlight(language, code).unwrap();
        let words = html.split("<span class=\"code-").skip(1);
        words
            .map(|word| {
                let (kind, word) = word.split_once("\">").unwrap();
                let (word, _) = word.split_once("</span>").unwrap();
                (word.to_owned(), kind.to_owned())
            })
            .collect()
    }

    fn has(words: &[(String, String)], word: &str, kind: &str) {
        let is = words.iter().find(|(is, _)| is == word);
        assert_eq!(
            is.map(|(_, kind)| kind.as_str()),
            Some(kind),
            "{word} in {words:?}"
        );
    }

    #[test]
    fn the_words_of_each_language_have_their_colours() {
        let rust = coloured(
            "rust",
            "// Once.\nfn tick(id: u32) -> List { db.tick(\"a\", 1 as u64) }",
        );
        has(&rust, "// Once.\n", "comment");
        has(&rust, "fn", "keyword");
        has(&rust, "tick", "function");
        has(&rust, "id", "parameter");
        has(&rust, "->", "keyword");
        has(&rust, "as", "keyword");
        has(&rust, "u32", "type");
        has(&rust, "List", "type");
        has(&rust, "&#34;a&#34;", "string");
        has(&rust, "1", "literal");
        has(
            &coloured("sh", "cargo add tokio # now"),
            "cargo",
            "function",
        );
        has(
            &coloured("toml", "askama = \"0.16\""),
            "&#34;0.16&#34;",
            "string",
        );
        has(&coloured("css", ".a { color: red }"), "color", "attribute");
    }

    #[test]
    fn a_tag_of_askama_is_read_wherever_it_is() {
        let html = "<li id=\"a-{{ a.b() }}\"{{ link }}>{% if let Some(who) = who %}b{% endif %}</li>{# c #}";
        let words = coloured("html", html);
        has(&words, "li", "tag");
        has(&words, "id", "attribute");
        has(&words, "b", "function");
        has(&words, "{%", "keyword");
        has(&words, "if", "keyword");
        has(&words, "let", "keyword");
        has(&words, "Some", "type");
        has(&words, "endif", "keyword");
        has(&words, "{# c #}", "comment");
        // What is around a tag in a string is still that string.
        assert!(
            words.iter().filter(|(_, kind)| kind == "string").count() == 2,
            "{words:?}"
        );
    }

    #[test]
    fn nothing_of_the_code_is_lost() {
        for (path, text) in crate::assets::EXAMPLES {
            let (_, language) = path.rsplit_once('.').unwrap();
            let html = highlight(language, text).unwrap();
            let mut left = html.replace("</span>", "");
            while let Some(at) = left.find("<span class=\"") {
                let end = left[at..].find('>').unwrap();
                left.replace_range(at..=at + end, "");
            }
            assert_eq!(left, escape(text, Html).unwrap().to_string(), "{path}");
        }
    }

    #[test]
    fn a_language_that_nobody_knows_is_an_error() {
        assert!(highlight("klingon", "").is_err());
    }
}
