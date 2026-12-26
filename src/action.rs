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
    /// What somebody has typed in it stays as the page changes, until what it posts beside that is something else: its
    /// `action`, a field of `type="hidden"`, or a button with a name. It is another thing's form then, as where the next
    /// row takes the place of one that has gone, and is as the server wrote it.
    ///
    /// Text stays where somebody else changes the very same thing meanwhile, too, and what is sent then replaces theirs. A
    /// field that shares its name with others of the form, or whose form gains or loses a name, needs an `id` for that.
    /// Once the form is answered, and has not failed, its fields say what the server does again, but for text that was
    /// typed since it was sent. They also do as soon as a `@post` or `@get` of your own is made from inside the form, and
    /// where the server draws something else in one that it makes `readonly` or `disabled`. A box that is ticked or an option that is chosen always does, and so does an
    /// element of your own.
    ///
    /// Give the form an `id`, or its fields, where what is around it may be another element the next time, such as one
    /// whose own `id` has changed. It is found again by those as the page is shown. Without them what was typed goes with
    /// the old element. It goes with it on a page that is open, too, which is told to take the one element away and then
    /// to put the other there, so what is around a form on a live page keeps its `id`.
    ///
    /// What they choose in it by pressing something is theirs as well, such as a folder for the link typed beside it. That
    /// goes in an ordinary field which is not shown, `<input name="folder" value="/films" hidden>`, and the link stays
    /// as another folder is chosen. What may have a line break in it goes in a `<textarea hidden>`, since such an
    /// `<input>` leaves those out.
    ///
    /// An action that redirects empties its form. Where that leads to the page that the form is on, text that was typed
    /// since it was sent stays, such as the next line of a chat. Where that was typed behind what was sent, what becomes of the two is for the server to say. If it has nothing
    /// in the field by then, the field is for one thing after another, and what was sent is taken out. If it has something,
    /// as in a title that was saved, both stay. They do if the action fails, too.
    ///
    /// One that answers with a view leaves its form as it is, since the view may be there to say what is wrong with what
    /// was typed. Where the form in that view is for the next thing, as where a key
    /// was made and is shown this once, it says so in a hidden field, such as how many there are now.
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
    /// What this crate says itself is left out, of a form that could not be read or a view that could not be drawn, as is
    /// anything over 4 kB.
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
