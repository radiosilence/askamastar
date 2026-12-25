//! Whether a page can be drawn as the site is built and served from then on without asking the application, for a build
//! that asks.
//!
//! What is wrong here is seen by everybody until the next build. So a page is only said to be the same at every time and
//! for everyone if nothing about it says that it may not be, and it is left to the application where that is not known.

use std::any::type_name;

use axum::extract::State;
use axum::http::{HeaderMap, HeaderName};

use crate::Page;
use crate::drawn::posts;

/// The header with which sandō's `sdo build` asks. The answer says `true` in it, or why not.
const PRERENDER: HeaderName = HeaderName::from_static("sando-prerender");

/// What a build that `asked` for page `P` is told of it: that it was drawn as `html`, and `is_live` or not.
pub fn told<P: Page>(
    asked: &HeaderMap,
    html: &str,
    is_live: bool,
) -> Option<[(HeaderName, &'static str); 1]> {
    asked.get(PRERENDER)?;
    let told = if !P::KEYS.is_empty() {
        // What serves a file has the same for every search.
        "its address has a search"
    } else if is_live {
        "it is live"
    } else if !is_everyones::<P::Cx>() {
        "its Cx may depend on who asks"
    } else if posts(html) {
        "something on it posts, and it may show what that does"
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

    use super::is_everyones;

    /// An extractor of an application's own that happens to be called the same.
    mod own {
        #[expect(dead_code, reason = "only its name is read")]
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
}
