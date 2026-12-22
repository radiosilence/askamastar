//! The tutorial, whose code has to be what its examples run, the page that it starts from, and the figures of the docs.

#[path = "../examples/pass.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod pass;

mod client;

use std::fs::read_to_string;
use std::path::Path;

use client::{Following, ask, send, text, version};
use pass::kitchen::QUERY;
use tokio::time::Instant;

#[test]
fn the_tutorial_shows_what_the_examples_run() {
    let examples = [
        "examples/pass.rs",
        "templates/pass.html",
        "examples/kitchen/kitchen.rs",
        "examples/kitchen/pages.rs",
        "examples/kitchen/parts.rs",
        "templates/kitchen/dish.html",
        "templates/kitchen/ticket.html",
    ];
    let examples = examples.map(|path| read_to_string(path).unwrap()).concat();
    let tutorial = include_str!("../docs/tutorial.md");
    let code = tutorial.split("```").skip(1).step_by(2);
    let code = code.filter(|code| code.starts_with("rust") || code.starts_with("html"));
    let mut shown = 0;
    for code in code {
        let (_, code) = code.split_once('\n').unwrap();
        assert!(examples.contains(code), "not in the examples:\n{code}");
        shown += 1;
    }
    assert_eq!(shown, 23);
}

#[test]
fn the_figures_are_there() {
    let at = "https://raw.githubusercontent.com/radiosilence/askamastar/main/";
    let mut figures = 0;
    for page in ["README.md", "docs/tutorial.md", "docs/how-it-works.md"] {
        for figure in read_to_string(page).unwrap().split(at).skip(1) {
            let (path, _) = figure.split_once('"').unwrap();
            assert!(Path::new(path).exists(), "{page} shows {path}");
            figures += 1;
        }
    }
    assert!(figures > 0);
}

#[tokio::test(start_paused = true)]
async fn the_page_it_starts_from_asks_for_everything_and_sends_what_differs() {
    let app = pass::App::default();
    for _ in 0..3 {
        app.kitchen.order();
    }
    let router = pass::app(app.clone());
    let shown = text(ask(&router, "/", &[]).await).await;
    let mut page = Following::of(&router, "/", version(&shown)).await;
    assert!(page.next().await.is_none());

    let (asked, began) = (app.kitchen.queries().len(), Instant::now());
    send(&router, "/dishes/2/stage", "stage=cooking", &[]).await;
    let sent = page.next().await.unwrap();
    assert_eq!(began.elapsed(), 4 * QUERY);
    let asked = app.kitchen.queries().split_off(asked);
    assert_eq!(
        asked,
        ["the open tickets", "ticket 1", "ticket 4", "ticket 10"]
    );
    assert_eq!(sent.matches("<li").count(), 0, "{sent}");
    assert!(
        sent.contains("<div id=\"dish-2\" class=\"cooking\">"),
        "{sent}"
    );
}
