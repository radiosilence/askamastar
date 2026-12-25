//! What somebody has opened, which the server knows nothing of.

use std::borrow::Cow;
use std::collections::HashSet;

use super::html::{Token, Tokens, names};

/// What has Datastar leave it as it is.
const STAY: &str = " data-preserve-attr=\"open\"";

/// A `<details>`, by its tag.
struct Details<'a> {
    id: Option<&'a str>,
    /// Where the name ends.
    at: usize,
    is_open: bool,
    /// Whether the application says itself what stays.
    is_said: bool,
}

fn all(html: &str) -> impl Iterator<Item = Details<'_>> {
    // Most pages have none, and are not read for it.
    let html = if html.contains("<details") { html } else { "" };
    Tokens::of(html, 0).filter_map(|token| {
        let Token::Start(tag) = token else {
            return None;
        };
        let has = |name| names(&html[tag.at.clone()]).any(|of| of.eq_ignore_ascii_case(name));
        (tag.name == "details").then(|| Details {
            at: tag.at.start + "<details".len(),
            is_open: has("open"),
            is_said: has("data-preserve-attr"),
            id: tag.id.map(|id| &html[id]),
        })
    })
}

/// `html` with each `<details>` that is closed in it left as the page has it, unless the server had it open in what this
/// takes the place of, and so means to close it. That is known by its `id`, or of all that have none together. Nothing
/// is known to have been open if `was` is `None`.
pub fn left_open<'a>(html: Cow<'a, str>, was: Option<&str>) -> Cow<'a, str> {
    let closed = all(&html).filter(|one| !one.is_open && !one.is_said);
    let mut closed = closed.peekable();
    if closed.peek().is_none() {
        drop(closed);
        return html;
    }
    let were_open = all(was.unwrap_or_default()).filter(|one| one.is_open);
    let were_open: HashSet<_> = were_open.map(|one| one.id).collect();
    let mut left = String::with_capacity(html.len() + STAY.len());
    let mut from = 0;
    for Details { at, .. } in closed.filter(|one| !were_open.contains(&one.id)) {
        left.push_str(&html[from..at]);
        left.push_str(STAY);
        from = at;
    }
    left.push_str(&html[from..]);
    Cow::Owned(left)
}

#[cfg(test)]
mod tests {
    use super::{STAY, left_open};

    #[test]
    fn what_the_server_never_opened_is_not_closed() {
        let (closed, open) = ("<details>a</details>", "<details open>b</details>");
        for (html, was, is_left) in [
            (closed, Some("<details>b</details>"), true),
            (closed, None, true),
            (closed, Some(open), false),
            (closed, Some("<details\nOPEN=\"\">b</details>"), false),
            (closed, Some("<details title=\"open\">b</details>"), true),
            (
                closed,
                Some("<details title = \"an open door\">b</details>"),
                true,
            ),
            (closed, Some("<details id=\"b\" open></details>"), true),
            (
                "<details id=\"a\"></details>",
                Some("<details id=\"b\" open></details>"),
                true,
            ),
            (
                "<details id=\"a\"></details>",
                Some("<details id=\"a\" open></details>"),
                false,
            ),
            (open, Some(closed), false),
            (
                "<details data-preserve-attr=\"class\"></details>",
                None,
                false,
            ),
            ("<p>a</p>", None, false),
        ] {
            let left = left_open(html.into(), was);
            assert_eq!(left.contains(STAY), is_left, "{html} after {was:?}");
            assert_eq!(left.replace(STAY, ""), html);
        }
        let two = "<details id=\"a\"></details><!-- <details> --><details id=\"b\" class=\"x\"></details>";
        assert_eq!(
            left_open(two.into(), Some("<details open id=\"a\"></details>")),
            two.replace(
                "<details id=\"b\"",
                "<details data-preserve-attr=\"open\" id=\"b\""
            )
        );
    }
}
