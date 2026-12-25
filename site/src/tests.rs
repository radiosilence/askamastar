//! The site as a browser finds it.

#[path = "../../tests/client/mod.rs"]
mod client;

use std::collections::BTreeSet;
use std::io::Write as _;
use std::time::Duration;

use flate2::write::GzDecoder;
use futures_util::StreamExt as _;
use tokio::time::timeout;

use askamastar_site::assets::{self, AHEAD_OF, COMMIT};
use askamastar_site::docs;

use crate::app;
use client::{Following, IN_PLACE, ask, seen, send, text, ticket};

fn addresses() -> Vec<String> {
    let docs = docs::all().iter().map(docs::Doc::address);
    let others = [
        "/list/",
        "/list/tasks/3",
        "/window/",
        "/website",
        "/bookshop/",
        "/bookshop/books/the-moonstone",
        "/search",
        "/search?q=part",
    ];
    docs.chain(others.map(str::to_owned)).collect()
}

/// The cookies of somebody who comes back, and of somebody else.
const ONE: (&str, &str) = ("cookie", "visitor=1");
const ANOTHER: (&str, &str) = ("cookie", "visitor=2");

/// What is in every `name="…"` of `page`.
fn attributes<'a>(page: &'a str, name: &str) -> BTreeSet<&'a str> {
    let after = page
        .split(&format!(" {name}=\""))
        .skip(1)
        .collect::<Vec<_>>();
    let values = after.into_iter().filter_map(|rest| rest.split('"').next());
    values.collect()
}

#[tokio::test]
async fn every_page_is_there_with_all_that_it_leads_to() {
    let app = app();
    let mut leads = BTreeSet::new();
    for address in addresses() {
        let answer = ask(&app, &address, &[]).await;
        assert_eq!(answer.status(), 200, "{address}");
        let policy = answer.headers()["content-security-policy"]
            .to_str()
            .unwrap();
        assert!(policy.starts_with("default-src 'self'"), "{policy}");
        let page = text(answer).await;
        assert_eq!(page.matches("<h1").count(), 1, "{address}");
        for name in ["href", "src"] {
            let own = attributes(&page, name)
                .into_iter()
                .filter(|to| to.starts_with('/'));
            leads.extend(own.map(|to| to.split('#').next().unwrap().to_owned()));
        }
        // Whatever is brought to the page is the site's own.
        assert!(
            attributes(&page, "src")
                .iter()
                .all(|src| src.starts_with('/')),
            "{address}"
        );
    }
    assert!(leads.len() > 25, "{leads:?}");
    for to in leads {
        let to = to.replace("&#38;", "&");
        assert_eq!(ask(&app, &to, &[]).await.status(), 200, "{to}");
    }
}

#[tokio::test]
async fn the_first_page_says_what_the_crate_is_and_has_the_list_open_twice() {
    let app = app();
    let page = text(ask(&app, "/", &[]).await).await;
    let (_, after) = page.split_once(">askamastar</h1>").unwrap();
    let (lead, story) = after.split_once("class=\"story ").unwrap();
    assert!(
        lead.contains(">A Rust library for web applications "),
        "{lead}"
    );
    assert!(lead.contains("to-do list"));
    assert!(lead.contains("href=\"/list/\"") && lead.contains("href=\"/tutorial\""));
    assert_eq!(attributes(lead, "src"), BTreeSet::from(["/window/"]));
    assert_eq!(lead.matches("<iframe").count(), 2);
    assert!(!story.contains("A Rust library for "));
    assert!(story.contains("How a tick travels"));
    // The README has pictures of the list. The site has the list.
    assert_eq!(story.matches("<iframe").count(), 2);
    assert!(!story.contains("<img"), "{story}");
}

#[tokio::test]
async fn what_waits_to_be_released_is_had_from_the_repository() {
    let app = app();
    let page = text(ask(&app, "/", &[]).await).await;
    assert!(page.contains("cargo add askamastar"));
    let from = "cargo add askamastar --git https://github.com/radiosilence/askamastar";
    assert_eq!(page.contains(from), AHEAD_OF.is_some());
    if let Some(version) = AHEAD_OF {
        let at = COMMIT.map_or_else(String::new, |commit| {
            let short = &commit[..7];
            format!(" at <a href=\"https://github.com/radiosilence/askamastar/commit/{commit}\">{short}</a>")
        });
        let says =
            format!("This describes main{at}, which is ahead of {version}, the last release.");
        let said: Vec<_> = page.split_whitespace().collect();
        assert!(said.join(" ").contains(&says), "{page}");
    }
}

#[tokio::test]
async fn a_file_is_kept_for_good_only_at_the_address_of_what_is_in_it() {
    let app = app();
    let kept = async |address: &str| {
        let answer = ask(&app, address, &[]).await;
        let kept = answer.headers()["cache-control"].to_str().unwrap();
        kept.contains("immutable")
    };
    assert!(kept(&assets::url("site.css")).await);
    assert!(!kept("/assets/site.css?v=0123456789abcdef").await);
    assert!(!kept("/assets/site.css").await);
}

#[tokio::test]
async fn an_address_that_is_as_long_as_one_can_be_is_searched_for() {
    let app = app();
    let mut address = "/search?q=".to_owned();
    while address.len() < usize::from(u16::MAX) - 1 {
        address.push_str(["a", "+", "b", "+"][address.len() % 4]);
    }
    assert_eq!(ask(&app, &address, &[]).await.status(), 200);
}

#[tokio::test]
async fn what_the_stylesheet_and_a_link_to_the_site_show_is_there() {
    let app = app();
    let page = text(ask(&app, "/how-it-works", &[]).await).await;
    let style = text(ask(&app, &assets::url("site.css"), &[]).await).await;
    let files = style.split("url(").skip(1);
    let files = files.filter_map(|to| to.split([')', '"']).find(|to| !to.is_empty()));
    let files: BTreeSet<_> = files.filter(|to| !to.starts_with("data:")).collect();
    // The typeface, which each page asks for before the stylesheet does.
    let [font] = Vec::from_iter(files)[..] else {
        panic!("{style}")
    };
    let answer = ask(&app, &format!("/assets/{font}"), &[]).await;
    assert_eq!(answer.status(), 200, "{font}");
    let kept = answer.headers()["cache-control"].to_str().unwrap();
    assert!(kept.contains("immutable"), "{kept}");
    assert!(page.contains(&format!("href=\"/assets/{font}\"")), "{page}");
    let contents = attributes(&page, "content");
    let card = contents.iter().find(|to| to.contains("card.jpg")).unwrap();
    let (_, card) = card.split_once(docs::HERE).unwrap();
    assert_eq!(ask(&app, card, &[]).await.status(), 200);
}

#[tokio::test]
async fn an_address_that_leads_nowhere_says_so_on_a_page() {
    let app = app();
    for address in ["/nothing", "/docs/nothing", "/list/nothing"] {
        let answer = ask(&app, address, &[]).await;
        assert_eq!(answer.status(), 404, "{address}");
        let page = text(answer).await;
        assert!(
            page.contains("There is no page at this address."),
            "{address}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_tick_shows_in_every_window_that_its_visitor_has_open() {
    let app = app();
    let mut open = Vec::new();
    for address in ["/list/", "/window/", "/list/tasks/3"] {
        let page = text(ask(&app, address, &[ONE]).await).await;
        let mut page =
            Following::with(&app, address, &[IN_PLACE, seen(&page), ticket(&page), ONE]).await;
        // The firm answers while they are being opened.
        while page.next().await.is_some() {}
        open.push(page);
    }
    let from = [("host", "here"), ("referer", "http://here/window/"), ONE];
    let answer = send(&app, "/window/steps/2/tick", "done=true", &from).await;
    assert_eq!(answer.headers()["location"], "/window/");
    for page in &mut open {
        let mut sent = String::new();
        while let Some(more) = page.next().await {
            sent.push_str(&more);
        }
        assert!(sent.contains("<li id=\"step-2\">"), "{sent}");
        assert!(!sent.contains("<ul"), "{sent}");
    }

    for (visitor, is_ticked) in [(ONE, "true"), (ANOTHER, "false")] {
        let page = text(ask(&app, "/list/", &[visitor]).await).await;
        let (_, step) = page.split_once("<li id=\"step-2\">").unwrap();
        let (_, step) = step.split_once("aria-checked=\"").unwrap();
        assert!(step.starts_with(is_ticked), "{step}");
    }
}

#[tokio::test]
async fn only_an_example_by_itself_is_shown_in_a_frame_and_only_by_the_site() {
    let app = app();
    for (address, by) in [
        ("/", "'none'"),
        ("/list/", "'none'"),
        ("/window/", "'self'"),
        ("/window/tasks/3", "'self'"),
        ("/website", "'none'"),
        ("/bookshop/", "'self'"),
        ("/bookshop/about", "'self'"),
    ] {
        let answer = ask(&app, address, &[]).await;
        let policy = answer.headers()["content-security-policy"]
            .to_str()
            .unwrap();
        assert!(
            policy.contains(&format!("frame-ancestors {by}")),
            "{policy}"
        );
        let page = text(answer).await;
        assert_eq!(page.contains("aria-label=\"Pages\""), by == "'none'");
    }
}

#[tokio::test(start_paused = true)]
async fn whoever_comes_is_given_a_cookie_and_what_is_theirs_goes_on_with_it() {
    let app = app();
    for address in ["/", "/list/", "/window/"] {
        let first = ask(&app, address, &[]).await;
        let cookie = first.headers()["set-cookie"].to_str().unwrap().to_owned();
        assert!(
            cookie.ends_with("; Path=/; HttpOnly; SameSite=Lax"),
            "{cookie}"
        );
        let other = ask(&app, address, &[]).await;
        assert_ne!(other.headers()["set-cookie"], cookie.as_str());

        let (theirs, _) = cookie.split_once(';').unwrap();
        let theirs = ("cookie", theirs);
        let again = ask(&app, address, &[theirs]).await;
        assert!(!again.headers().contains_key("set-cookie"));
        if address == "/" {
            continue;
        }
        // The page is followed from what it was loaded with, though it was asked for without a cookie.
        let page = text(first).await;
        let headers = [IN_PLACE, seen(&page), ticket(&page), theirs];
        let mut open = Following::with(&app, address, &headers).await;
        while open.next().await.is_some() {}
        let page = text(ask(&app, address, &[theirs]).await).await;
        assert_eq!(page.matches("<li>the list</li>").count(), 2, "{page}");
    }
}

#[tokio::test]
async fn a_list_that_is_full_takes_no_more_and_works_as_before() {
    let app = app();
    let post = async |to: &str, form: &str| {
        let answer = send(&app, &format!("/list{to}"), form, &[ONE]).await;
        (answer.status().as_u16(), text(answer).await)
    };
    let add = async |title: &str| post("/sections/day/tasks", &format!("title={title}")).await;
    // What is refused is not on it.
    for _ in 0..100 {
        assert_eq!(add("+").await.0, 400);
    }
    for _ in 0..100 {
        assert_eq!(add("The+cat").await.0, 303);
    }
    assert_eq!(add("The+cat").await, (409, "This list is full.".to_owned()));
    assert_eq!(post("/tasks/3/steps", "title=Aunt+May").await.0, 409);
    assert_eq!(post("/steps/2/tick", "done=true").await.0, 303);
    for address in ["/list/", "/window/"] {
        assert_eq!(ask(&app, address, &[ONE]).await.status(), 200);
    }
    let another = send(
        &app,
        "/list/sections/day/tasks",
        "title=The+cat",
        &[ANOTHER],
    );
    assert_eq!(another.await.status(), 303);
}

#[tokio::test]
async fn a_form_says_no_more_than_the_list_has_room_for() {
    let app = app();
    let long = format!("title={}", "a".repeat(2000));
    let answer = send(&app, "/list/sections/day/tasks", &long, &[ONE]).await;
    assert_eq!(answer.status(), 413);
}

#[tokio::test(start_paused = true)]
async fn what_an_open_page_is_sent_is_compressed_and_comes_at_once() {
    let app = app();
    let page = text(ask(&app, "/window/", &[ONE]).await).await;
    let headers = [
        ONE,
        IN_PLACE,
        seen(&page),
        ticket(&page),
        ("accept-encoding", "gzip, deflate, br, zstd"),
    ];
    let open = ask(&app, "/window/", &headers).await;
    assert_eq!(open.headers()["content-type"], "text/event-stream");
    assert_eq!(open.headers()["content-encoding"], "gzip");
    let mut open = open.into_body().into_data_stream();
    let mut read = GzDecoder::new(Vec::new());
    // Nothing else is said for longer than this, so what comes was not waiting for more to come after it.
    let quiet = Duration::from_secs(3);
    let mut said = async || {
        let from = read.get_ref().len();
        while let Ok(Some(bytes)) = timeout(quiet, open.next()).await {
            read.write_all(&bytes.unwrap()).unwrap();
            read.flush().unwrap();
        }
        String::from_utf8(read.get_ref()[from..].to_vec()).unwrap()
    };
    let price = said().await;
    assert!(price.contains("£420"), "{price}");
    for done in [true, false] {
        send(
            &app,
            "/window/steps/2/tick",
            &format!("done={done}"),
            &[ONE],
        )
        .await;
        let said = said().await;
        // The step, and the list of what the database was asked.
        let events: Vec<_> = said.split_terminator("\n\n").collect();
        let [step, asked] = events[..] else {
            panic!("{said}")
        };
        assert!(step.contains(&format!("aria-checked=\"{done}\"")), "{step}");
        assert!(asked.contains("<section id=\"queries\">"), "{asked}");
    }
}

#[tokio::test]
async fn it_works_without_scripts() {
    let app = app();
    for address in addresses() {
        let page = text(ask(&app, &address, &[]).await).await;
        for form in page.split("<form").skip(1) {
            let form = form.split('>').next().unwrap();
            assert!(form.contains(" action=\""), "{address}: {form}");
        }
    }
}

#[test]
fn every_word_of_the_code_has_its_colour() {
    let style = include_str!("../styles/code.css");
    let mut classes = BTreeSet::new();
    for doc in docs::all() {
        let words = doc.body.split("<span class=\"code-").skip(1);
        classes.extend(words.filter_map(|word| word.split('"').next()));
    }
    assert_eq!(classes.len(), 9, "{classes:?}");
    for class in classes {
        assert!(style.contains(&format!(".code-{class} {{")), "{class}");
    }
}
