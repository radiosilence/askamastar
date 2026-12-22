//! The guide, whose code has to be what its example runs, and the example.

#[path = "../examples/wishes.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod wishes;

mod client;

use client::{Following, IN_PLACE, ask, send, text, version};
use wishes::App;

/// The code in the guide that is said to be the example's, a block at a time. What it says after "Before" is not.
fn shown() -> Vec<&'static str> {
    let guide = include_str!("../docs/guide.md");
    let mut is_before = false;
    let mut shown = Vec::new();
    for (n, part) in guide.split("```").enumerate() {
        if n % 2 == 0 {
            let said = |word| part.rfind(&format!("\n\n{word}"));
            if part.contains("\n# ") || said("After, ").is_some() {
                is_before = false;
            }
            if said("Before, ") > said("After, ") {
                is_before = true;
            }
        } else if !is_before {
            shown.push(part.split_once('\n').unwrap().1);
        }
    }
    shown
}

#[test]
fn the_guide_shows_what_the_example_runs() {
    let example = concat!(
        include_str!("../examples/wishes.rs"),
        include_str!("../templates/wishes/page.html")
    );
    let shown = shown();
    assert_eq!(shown.len(), 11);
    for code in shown {
        assert!(example.contains(code), "not in the example:\n{code}");
    }
}

#[tokio::test]
async fn a_wish_is_added_and_an_open_page_is_sent_it() {
    let app = wishes::app(App::default());
    let page = text(ask(&app, "/", &[]).await).await;
    let mut following = Following::of(&app, "/", version(&page)).await;

    let answer = send(&app, "/wishes", "title=Untrue&lossless=true", &[]).await;
    assert_eq!(answer.headers()["location"], "/");
    let said = following.next().await.unwrap();
    assert!(said.contains("Untrue (lossless)"), "{said}");
    send(&app, "/wishes", "title=Kindred", &[]).await;
    let said = following.next().await.unwrap();
    assert!(
        said.contains("wish-1") && !said.contains("Untrue"),
        "{said}"
    );
    send(&app, "/wishes/0/remove", "", &[]).await;
    let page = text(ask(&app, "/", &[]).await).await;
    assert!(
        page.contains("Kindred") && !page.contains("Untrue"),
        "{page}"
    );
}

#[tokio::test]
async fn a_wish_that_is_refused_says_why() {
    let app = wishes::app(App::default());
    let answer = send(&app, "/wishes", "title=+", &[]).await;
    assert_eq!(answer.status(), 400);
    assert_eq!(text(answer).await, "Say what to look for.");
    send(&app, "/wishes", "title=Untrue", &[]).await;
    let answer = send(&app, "/wishes", "title=Untrue", &[IN_PLACE]).await;
    let said = text(answer).await;
    assert!(
        said.contains("data: text Untrue is on the list.\n"),
        "{said}"
    );
}

#[tokio::test]
async fn more_of_the_list_is_the_same_search() {
    let app = wishes::app(App::default());
    for n in 0..45 {
        send(&app, "/wishes", &format!("title=album+{n}"), &[]).await;
    }
    let page = text(ask(&app, "/?q=album", &[]).await).await;
    assert_eq!(page.matches("<li id=").count(), 20);
    assert!(page.contains(r#"href="/?q=album&#38;shown=40""#), "{page}");
    let page = text(ask(&app, "/?q=album&shown=60", &[]).await).await;
    assert_eq!(page.matches("<li id=").count(), 45);
    assert!(!page.contains("Show more"));
}
