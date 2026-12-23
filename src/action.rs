//! Where a form posts.

use std::fmt;

use askama_datastar::Html;

use crate::here::is_drawing;

/// Where an action is, as the `at` of a [`post`](macro@crate::post) gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    path: String,
}

impl Action {
    /// The attributes of the form that does it: `<form{{ Rename::at(id).form() }}>`.
    ///
    /// It has a `method` and an `action`, so it works before any script has loaded. Datastar posts it in place, once
    /// however the connection fares, and the page then goes where the answer redirects, on this site or another. If the
    /// person has followed a link by then, they stay where it leads.
    ///
    /// What somebody has typed in it stays as the page changes, until it posts something else beside that: another
    /// `action`, hidden field or named button. It is another thing's form then, as where the next row takes the place of
    /// one that has gone, and is as the server wrote it.
    ///
    /// Something inside it may ask for what changes a hidden field, such as a button that chooses a folder for the link
    /// typed beside it. What was typed stays, unless the answer brings the form again. So a button that goes on to the
    /// next thing to edit is answered with the whole form.
    ///
    /// It may be in a part of a page that is drawn as the page is loaded, or by the handler that answers with it. Drawn
    /// where the page is not known, it is an ordinary form, which leaves the page to post: in `spawn_blocking`, in a task
    /// of its own, or in a stream, which goes on being drawn after its handler has returned.
    ///
    /// The form is `aria-busy` until it is answered, which stops a second press. It has `data-failed` after an answer
    /// that is an error, or none, until it is sent again. Both are there for a stylesheet to show.
    ///
    /// Its value is what the handler said, if it answered with a line or two of plain text, as
    /// `(StatusCode::CONFLICT, "That name is taken.")` does: `content: attr(data-failed)` shows it. It is only ever text.
    /// What the route itself says of a form it could not read is left out, as is anything over 4 kB.
    ///
    /// A component that shows messages finds the same in the `datastar-fetch` event that Datastar sends for an error, of
    /// the type `error`, as `evt.detail.argsRaw.text` beside `status`. It is there for whatever posts the action. What an
    /// action that succeeded has to say comes in another, from [`said`](crate::said()).
    #[must_use]
    pub fn form(&self) -> Html {
        let path = &self.path;
        // The `<body>` sends it, and has nothing to send it with where a page is not being drawn.
        let in_place = if is_drawing() {
            concat!(
                r#" data-on:submit="document.body.send(el, how => @post(el.getAttribute('action'), how))""#,
                r#" data-preserve-attr="aria-busy data-failed""#,
            )
        } else {
            ""
        };
        Html::trusted(format!(r#" method="post" action="{path}"{in_place}"#))
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.path)
    }
}

/// The action at `path`, which is percent-encoded already.
#[must_use]
pub fn action(path: String) -> Action {
    Action { path }
}
