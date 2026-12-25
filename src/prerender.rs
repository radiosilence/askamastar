//! Whether a page can be drawn as the site is built and served from then on without asking the application, for a build
//! that asks.
//!
//! What is wrong here is seen by everybody until the next build. So a page is only said to be the same at every time and
//! for everyone if nothing about it says that it may not be, and it is left to the application where that is not known.

use std::any::type_name;

use axum::extract::State;
use axum::http::{HeaderMap, HeaderName};

use crate::Page;
use crate::drawn::tags_have;

/// The header with which sandō's `sdo build` asks. The answer says `true` in it, or why not.
const PRERENDER: HeaderName = HeaderName::from_static("sando-prerender");

/// What is in the tag of a form or a button that posts, or of anything that has Datastar do so.
const POSTS: [&str; 7] = [
    "method=\"post",
    "method='post",
    "method=post",
    "@post(",
    "@put(",
    "@patch(",
    "@delete(",
];

/// What is in the tag of a list whose [`rest`](crate::rest()) the page asks for.
const PIECES: [&str; 1] = ["data-pieces="];

/// What is in the tag of what `askama_datastar::reopen` keeps a stream open for.
const STREAM: [&str; 1] = ["data-reopen-url="];

/// What a build that `asked` for page `P` is told of it: that it was drawn as `html`, and that it `may_change` or not.
pub fn told<P: Page>(
    asked: &HeaderMap,
    html: &str,
    may_change: bool,
) -> Option<[(HeaderName, &'static str); 1]> {
    asked.get(PRERENDER)?;
    let told = if !P::KEYS.is_empty() {
        // What serves a file has the same for every search.
        "its address has a search"
    } else if may_change {
        "it says when it changes, or a part of it does"
    } else if !is_everyones::<P::Cx>() {
        "its Cx may depend on who asks"
    } else if tags_have(html, &POSTS) {
        "something on it posts, and it may show what that does"
    } else if tags_have(html, &PIECES) {
        "a list on it is asked for in pieces"
    } else if tags_have(html, &STREAM) {
        "it has a stream of its own"
    } else {
        "true"
    };
    Some([(PRERENDER, told)])
}

/// Whether a page that needs this of the request is drawn alike whoever asks: it needs nothing, or the application's state.
///
/// That state may be a part of the router's, whose type is not known here, so it is known by the name of the extractor.
fn is_everyones<Cx>() -> bool {
    let extractor = |name: &'static str| name.split('<').next();
    let of = extractor(type_name::<Cx>());
    [type_name::<()>(), type_name::<State<()>>()]
        .map(extractor)
        .contains(&of)
}

#[cfg(test)]
mod tests {
    use axum::extract::{OriginalUri, State};
    use axum::http::HeaderMap;

    use super::{PIECES, POSTS, STREAM, is_everyones};
    use crate::drawn::tags_have;

    /// An extractor of an application's own that happens to be called the same.
    mod own {
        pub struct State<T>(T);
    }

    #[test]
    fn only_the_state_is_the_same_for_everyone() {
        assert!(is_everyones::<()>());
        assert!(is_everyones::<State<()>>());
        assert!(is_everyones::<State<Vec<State<u8>>>>());
        assert!(!is_everyones::<HeaderMap>());
        assert!(!is_everyones::<(State<()>, OriginalUri)>());
        assert!(!is_everyones::<Option<State<()>>>());
        assert!(!is_everyones::<own::State<()>>());
    }

    #[test]
    fn what_posts_is_an_attribute_and_not_what_is_said_of_one() {
        for html in [
            r#"<form method="post" action="/a">"#,
            "<p><FORM action=/a METHOD = 'Post'>",
            "<form method=post>",
            r#"<form><button formmethod="post">"#,
            r#"<a data-on:click="@post('/a')">"#,
            r#"<svg><path data-on:click="$n = 1; @delete('/a')"/></svg>"#,
            r#"<p>a<noscript><p>b<form method="post"></form></noscript>"#,
        ] {
            assert!(tags_have(html, &POSTS), "{html}");
        }
        for html in [
            r#"<form method="get" action="/a">"#,
            r#"<form action="/post">"#,
            r#"<pre>&lt;form method="post"&gt; @post('/a')</pre>"#,
            r#"<!-- <form method="post"> --><script>"<form method='post'>"</script>"#,
            r#"<a data-on:click="@get('/a')">"#,
            r#"<noscript>method="post"</noscript>"#,
        ] {
            assert!(!tags_have(html, &POSTS), "{html}");
        }
    }

    #[test]
    fn what_is_asked_for_later_is_known_by_what_is_written_for_it() {
        assert!(tags_have(&format!("<ul{}>", crate::rest("rest")), &PIECES));
        let stream = format!("<div{}>", askama_datastar::reopen("/stream"));
        assert!(tags_have(&stream, &STREAM));
    }
}
