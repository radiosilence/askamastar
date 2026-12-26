//! Which submission of a form a request is, for an action that must not be done twice.

use std::convert::Infallible;
use std::future::{Future, ready};

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderName};

/// Which submission of a form a request is, for an action that must not be done twice.
///
/// A form is sent once, but where the connection is cut before an answer comes, a browser may send the same request again
/// by itself. The second has the same [`id`](Self::id) as the first. A second press of the button has another, and so
/// does the same form in another tab.
///
/// ```
/// use std::collections::HashMap;
/// use std::sync::{Arc, Mutex};
///
/// use askamastar::{Submission, post};
/// use axum::extract::State;
///
/// /// What each was answered with. An application has these in its database, by account.
/// type Answered = Arc<Mutex<HashMap<String, String>>>;
///
/// #[post("/keys")]
/// struct MakeKey {
///     name: String,
/// }
///
/// async fn make_key(
///     State(answered): State<Answered>,
///     submission: Submission,
///     MakeKey { name }: MakeKey,
/// ) -> String {
///     let make = || format!("a new key for {name}");
///     match submission.id() {
///         Some(id) => {
///             let mut answered = answered.lock().unwrap();
///             answered.entry(id.to_owned()).or_insert_with(make).clone()
///         }
///         None => make(),
///     }
/// }
/// ```
///
/// The crate keeps none of them. The application does, for some minutes. It stores one before it does anything else, in the
/// transaction that does what was asked for, so that of two requests that come at once one waits for the other. Where the
/// work is a call to another service, the `id` is that one's idempotency key as well. It is unique only for each account,
/// since whoever sends a request chooses what is in it, and by itself where there is no account yet.
///
/// It knows only the browser's own repeat. A form that failed may have been done all the same, as when its answer was lost
/// for good or a proxy gave up on it, and somebody who presses again makes another submission. So the action also looks
/// for what was made already before it does it again, or shows that and asks.
#[derive(Clone, Debug)]
pub struct Submission(Option<String>);

/// The header in which the `<body>` says it.
const SUBMISSION: HeaderName = HeaderName::from_static("askamastar-submission");

impl Submission {
    /// 32 digits of base 16, drawn at random as the form was sent. `None` without scripts, and where an attribute of the
    /// application's own posts the action, since nothing tells such a request from another then.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.0.as_deref()
    }

    fn of(headers: &HeaderMap) -> Self {
        let id = headers.get(SUBMISSION).and_then(|id| id.to_str().ok());
        let is_one = |id: &&str| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit());
        Self(id.filter(is_one).map(str::to_owned))
    }
}

impl<S: Sync> FromRequestParts<S> for Submission {
    type Rejection = Infallible;

    fn from_request_parts(
        parts: &mut Parts,
        _: &S,
    ) -> impl Future<Output = Result<Self, Infallible>> + Send {
        ready(Ok(Self::of(&parts.headers)))
    }
}
