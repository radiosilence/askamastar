//! What can be done on the pages.

use std::sync::atomic::Ordering;
use std::time::Duration;

use askamastar::{Address as _, Back, Said, Submission, afresh, post, said, view};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response, Result};
use tokio::time::sleep;

use super::App;
use super::pages::{Feed, Home, Plain};

/// Does something more, which is another thing each time, and answers once that has been shown.
#[post("/steps/{done}")]
pub struct Step {
    done: usize,
}

/// Writes on a row.
#[post("/rows/{id}/note")]
pub struct Note {
    id: usize,
    text: String,
}

/// Writes on a row that the form names.
#[post("/note")]
pub struct NoteOn {
    id: usize,
    text: String,
}

/// Does `name` after `ms`, and leads to `to`, or fails. If it is `held` it fails when the test has it answered, and if it is
/// `held back` it is done then.
#[post("/do")]
pub struct Do {
    name: String,
    #[default(0)]
    ms: u64,
    to: String,
}

/// Says that it did something, and leads `way`, or nowhere.
#[post("/tell/{way}")]
pub struct Tell {
    way: String,
}

/// What it did, on the page that asked for it.
#[view("browser/told.html")]
struct Told {}

/// What an action has to say, whether it fails or not, which would be markup, an event and an expression to anything that read it so.
pub const WORDS: &str = "\"Two\" <img src=x onerror=\"window.ran = 1\"> & one\n\nevent: datastar-go\ndata: to /plain ${window.ran = 1}";

/// Leads to the page it is on, with a cookie.
#[post("/sign-out")]
pub struct SignOut {}

#[post("/sign-out-layered")]
pub struct SignOutLayered {}

/// Answered by a login in place of what was asked for, as every page is from then on.
#[post("/gate")]
pub struct Gate {}

pub async fn step(State(app): State<App>, Step { done }: Step) -> StatusCode {
    app.act(&format!("step {done}"));
    sleep(Duration::from_millis(400)).await;
    StatusCode::NO_CONTENT
}

pub async fn note(State(app): State<App>, back: Back, Note { id, text }: Note) -> Redirect {
    app.act(&format!("{text} on {id}"));
    back.or(&Feed::at())
}

pub async fn note_on(State(app): State<App>, back: Back, NoteOn { id, text }: NoteOn) -> Redirect {
    app.act(&format!("{text} on {id}"));
    back.or(&Feed::at())
}

pub async fn act(
    State(app): State<App>,
    back: Back,
    submission: Submission,
    Do { name, ms, to }: Do,
) -> Result<Response> {
    app.asked.fetch_add(1, Ordering::Relaxed);
    app.submissions.lock().unwrap().push(submission);
    sleep(Duration::from_millis(ms)).await;
    if to == "fail" {
        return Err(StatusCode::INTERNAL_SERVER_ERROR.into());
    }
    if to == "held" || to == "held back" {
        app.is_answered().await;
    }
    if to == "words" || to == "held" {
        return Err((StatusCode::CONFLICT, WORDS).into());
    }
    if to == "other words" {
        return Err((StatusCode::BAD_REQUEST, "Say which.").into());
    }
    app.act(&name);
    if to == "back" || to == "held back" {
        return Ok(back.or(&Home::at()).into_response());
    }
    let answer = Redirect::to(&to);
    Ok(if name == "afresh" {
        afresh(answer)
    } else {
        answer.into_response()
    })
}

pub async fn tell(State(app): State<App>, back: Back, Tell { way }: Tell) -> (Said, Response) {
    if way.starts_with("late") {
        sleep(Duration::from_millis(400)).await;
    }
    app.act(&way);
    if way == "shown first" {
        sleep(Duration::from_millis(400)).await;
    }
    let answer = match way.as_str() {
        "plain" | "late" => Plain::at().redirect().into_response(),
        "here" | "late-here" => back.into_response(),
        "view" => Told {}.into_response(),
        "afresh" | "late-afresh" => afresh(Plain::at().redirect()),
        _ => StatusCode::NO_CONTENT.into_response(),
    };
    (said(WORDS), answer)
}

pub const LOGIN: &str = "<!doctype html><html><body><p>Log in</p></body></html>";

pub async fn sign_out(SignOut {}: SignOut) -> impl IntoResponse {
    sleep(Duration::from_millis(500)).await;
    ([("set-cookie", "session=; Max-Age=0")], Redirect::to("/"))
}

/// Where a layer around the router would set the cookie.
pub async fn sign_out_layered(SignOutLayered {}: SignOutLayered) -> impl IntoResponse {
    afresh(Redirect::to("/"))
}

pub async fn gate(State(app): State<App>, Gate {}: Gate) -> Response {
    *app.is_locked.lock().unwrap() = true;
    axum::response::Html(LOGIN).into_response()
}
