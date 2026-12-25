//! The to-do example, end to end: what each thing that is done asks of its database, and sends to a page that is open.

#[path = "../examples/todo/main.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod example;

mod client;
#[path = "client/todo.rs"]
mod open;
#[path = "client/sent.rs"]
mod sent;

use std::time::Duration;

use axum::http::StatusCode;
use client::{ask, send, text};
use db::{Db, QUERY};
// The example's files name these as an application's do, by `crate`.
use example::{db, firm, list, routes, start};
use open::Open;
use tokio::time::advance;

/// To show it, and not again to follow it.
#[tokio::test(start_paused = true)]
async fn a_page_is_asked_for_once_as_it_opens() {
    for (address, expected) in [
        ("/", &["how many are done", "the list", "the price"][..]),
        ("/tasks/6", &["how many are done", "task 6"]),
    ] {
        let log = Open::new(address).await.db.log;
        let mut asked = log.last(100);
        asked.sort();
        assert_eq!(asked, expected, "{address}");
    }
}

#[tokio::test(start_paused = true)]
async fn whatever_is_done_asks_for_what_it_changed_and_sends_that() {
    let mut list = Open::new("/").await;

    let step = list.post("/steps/5/tick", "done=true").await;
    assert_eq!(step.asked, ["step 5"]);
    assert_eq!(step.sent, ["step-5"]);
    assert_eq!(step.after, QUERY);

    let task = list.post("/tasks/7/tick", "done=true").await;
    assert_eq!(task.asked, ["how many are done", "task 7"]);
    assert_eq!(task.sent, ["progress", "task-7"]);
    // They are asked for at once.
    assert_eq!(task.after, QUERY);

    let renamed = list
        .post("/tasks/7", "title=Wrap+the+plates&who=Idris")
        .await;
    assert_eq!(renamed.asked, ["task 7"]);
    assert_eq!(renamed.sent, ["task-7"]);

    let added = list
        .post("/sections/kitchen/tasks", "title=Label+the+boxes")
        .await;
    assert_eq!(added.asked, ["how many are done", "the list"]);
    assert_eq!(added.sent, ["progress", "task-12"]);

    let removed = list.post("/tasks/1/remove", "").await;
    assert_eq!(removed.asked, ["how many are done", "the list"]);
    assert_eq!(removed.sent, ["no task-1", "progress"]);
}

#[tokio::test(start_paused = true)]
async fn a_step_is_sent_to_the_page_of_its_task_and_to_no_other() {
    let mut shelves = Open::new("/tasks/6").await;

    let step = shelves.post("/steps/5/tick", "done=true").await;
    assert_eq!(step.asked, ["step 5"]);
    assert_eq!(step.sent, ["step-5"]);

    let elsewhere = shelves.post("/steps/6/tick", "done=true").await;
    assert!(elsewhere.asked.is_empty() && elsewhere.sent.is_empty());

    let added = shelves
        .post("/tasks/6/steps", "title=Paint+over+them")
        .await;
    assert_eq!(added.asked, ["task 6"]);
    assert_eq!(added.sent, ["step-8"]);
}

/// What a page follows depends on its address.
#[tokio::test(start_paused = true)]
async fn a_task_leaves_a_list_that_it_is_not_on_any_more() {
    let mut left = Open::new("/?left=true").await;
    let done = left.post("/tasks/7/tick", "done=true").await;
    assert_eq!(done.asked, ["how many are done", "the list"]);
    assert_eq!(done.sent, ["no task-7", "progress"]);

    let mut nells = Open::new("/?whose=Nell").await;
    let given = nells
        .post("/tasks/7", "title=Wrap+the+glasses&who=Idris")
        .await;
    assert_eq!(given.asked, ["the list"]);
    assert_eq!(given.sent, ["no task-7"]);

    let added = nells
        .post("/sections/day/tasks", "title=Feed+the+cat")
        .await;
    assert_eq!(added.sent, ["progress", "task-12"]);
    let shared = nells.post("/tasks/12", "title=Feed+the+cat&who=").await;
    assert_eq!(shared.sent, ["no task-12"]);
}

/// The page is there before the price is, and is sent it when it comes.
#[tokio::test(start_paused = true)]
async fn nothing_waits_for_the_removal_firm() {
    let db = Db::default();
    start::fill(&db);
    let mut list = Open::of(db, "/").await;

    let asked = list.post("/price", "").await;
    assert_eq!(asked.asked, ["the price"]);
    assert_eq!(asked.sent, ["quote"]);
    assert_eq!(asked.after, QUERY);

    advance(firm::ANSWER).await;
    let answered = list.comes().await;
    assert_eq!(answered.asked, ["the price"]);
    assert_eq!(answered.sent, ["quote"]);

    list.wait(Duration::from_secs(45)).await;
    advance(Duration::from_secs(20)).await;
    let minute = list.comes().await;
    assert_eq!(minute.asked, [""; 0]);
    assert_eq!(minute.sent, ["ago"]);
}

#[tokio::test(start_paused = true)]
async fn what_says_nothing_is_refused_and_what_has_gone_says_so() {
    let db = Db::default();
    start::fill(&db);
    let app = example::app(db.clone());

    let refused = send(&app, "/sections/day/tasks", "title=+", &[]).await;
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    assert_eq!(text(refused).await, "Say what has to be done.");
    let long = format!("title={}", "a".repeat(81));
    let refused = send(&app, "/sections/day/tasks", &long, &[]).await;
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    assert_eq!(text(refused).await, "Say it in 80 letters or fewer.");

    db.remove(6);
    let gone = ask(&app, "/tasks/6", &[]).await;
    assert_eq!(gone.status(), StatusCode::NOT_FOUND);
    assert!(text(gone).await.contains("<h1>Not on the list</h1>"));
}
