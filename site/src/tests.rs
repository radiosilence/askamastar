//! The site as a browser finds it.

#[path = "../../tests/client/mod.rs"]
mod client;

use std::collections::BTreeSet;
use std::io::Write as _;
use std::time::Duration;

use axum::Router;
use flate2::write::GzDecoder;
use futures_util::StreamExt as _;
use tokio::sync::watch;
use tokio::time::{sleep, timeout};

use crate::assets::{self, AHEAD_OF, COMMIT};
use crate::brand::BRAND;
use crate::pass::kitchen::Kitchen;
use crate::{QUIET, app, begin_when_quiet, docs};
use client::{Following, IN_PLACE, ask, seen, send, text, ticket};

fn site() -> (Kitchen, Router) {
    let kitchen = Kitchen::default();
    kitchen.begin();
    (kitchen.clone(), app(kitchen, watch::channel(()).0))
}

fn addresses() -> Vec<String> {
    let docs = docs::all().iter().map(docs::Doc::address);
    let others = ["/kitchen", "/kitchen/grill", "/search", "/search?q=part"];
    docs.chain(others.map(str::to_owned)).collect()
}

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
    let (_, app) = site();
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
async fn the_first_page_has_the_name_on_tickets_and_one_of_them_is_new() {
    let (_, app) = site();
    let page = text(ask(&app, "/", &[]).await).await;
    let (_, name) = page.split_once("<h1").unwrap();
    let (name, _) = name.split_once("</h1>").unwrap();
    let letters = name.split("<b>").skip(1).map(|rest| &rest[..1]);
    assert_eq!(letters.collect::<String>(), BRAND.name);
    assert_eq!(name.matches("class=\"new\"").count(), 1);
    assert!(name.contains(&format!("aria-label=\"{}\"", BRAND.name)));
}

#[tokio::test]
async fn what_the_crate_is_comes_right_after_its_name() {
    let (_, app) = site();
    let page = text(ask(&app, "/", &[]).await).await;
    let says = "<p>A typed router for ";
    assert_eq!(page.matches(says).count(), 1);
    let (_, after) = page.split_once("</h1>").unwrap();
    let (lead, story) = after.split_once("class=\"story\"").unwrap();
    assert!(lead.contains(says));
    assert!(lead.contains("href=\"/tutorial\""));
    assert!(lead.contains(&format!("cargo add {}", BRAND.name)));
    assert!(story.contains("<p>Pauline had"));

    // What waits to be released is only in the repository.
    let name = BRAND.name;
    let from = format!("cargo add {name} --git https://github.com/radiosilence/askamastar");
    assert_eq!(lead.contains(&from), AHEAD_OF.is_some());
    if let Some(version) = AHEAD_OF {
        let at = COMMIT.map_or_else(String::new, |commit| {
            let short = &commit[..7];
            format!(" at <a href=\"https://github.com/radiosilence/askamastar/commit/{commit}\">{short}</a>")
        });
        let says =
            format!("This describes main{at}, which is ahead of {version}, the last release.");
        assert!(lead.contains(&says), "{lead}");
    }
}

#[tokio::test]
async fn a_file_is_kept_for_good_only_at_the_address_of_what_is_in_it() {
    let (_, app) = site();
    let kept = async |address: &str| {
        let answer = ask(&app, address, &[]).await;
        let kept = answer.headers()["cache-control"].to_str().unwrap();
        kept.contains("immutable")
    };
    assert!(kept(&assets::url("style.css")).await);
    assert!(!kept("/assets/style.css?v=0123456789abcdef").await);
    assert!(!kept("/assets/style.css").await);
}

#[tokio::test]
async fn an_address_that_is_as_long_as_one_can_be_is_searched_for() {
    let (_, app) = site();
    let mut address = "/search?q=".to_owned();
    while address.len() < usize::from(u16::MAX) - 1 {
        address.push_str(["a", "+", "b", "+"][address.len() % 4]);
    }
    assert_eq!(ask(&app, &address, &[]).await.status(), 200);
}

#[tokio::test]
async fn what_the_stylesheet_and_a_link_to_the_site_show_is_there() {
    let (_, app) = site();
    let page = text(ask(&app, "/how-it-works", &[]).await).await;
    let style = attributes(&page, "href");
    let style = style.iter().find(|to| to.contains("style.css")).unwrap();
    let style = text(ask(&app, style, &[]).await).await;
    let pictures: BTreeSet<_> = style.split("url(").skip(1).collect();
    assert!(pictures.len() > 5);
    for picture in pictures {
        let (to, _) = picture.split_once(')').unwrap();
        assert!(to.contains("?v="), "{to} has no version");
        let answer = ask(&app, &format!("/assets/{to}"), &[]).await;
        assert_eq!(answer.status(), 200, "{to}");
    }
    let contents = attributes(&page, "content");
    let card = contents.iter().find(|to| to.contains("card.jpg")).unwrap();
    let (_, card) = card.split_once(docs::HERE).unwrap();
    assert_eq!(ask(&app, card, &[]).await.status(), 200);
}

#[tokio::test]
async fn an_address_that_leads_nowhere_says_so_on_a_page() {
    let (_, app) = site();
    for address in ["/nothing", "/docs/nothing", "/kitchen/bar/1"] {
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
async fn a_press_shows_on_every_page_that_has_the_kitchen() {
    let (_, app) = site();
    for (address, id) in [("/tutorial", 2), ("/how-it-works", 5), ("/kitchen", 9)] {
        let page = text(ask(&app, address, &[]).await).await;
        let mut open = Following::of(&app, address, &page).await;
        assert_eq!(open.next().await, None, "{address} was sent again");
        let from = [
            ("host", "here"),
            ("referer", &*format!("http://here{address}")),
        ];
        let step = format!("/kitchen/dishes/{id}/stage");
        let answer = send(&app, &step, "stage=cooking", &from).await;
        assert_eq!(answer.headers()["location"], address);
        let sent = open.next().await.unwrap();
        assert!(
            sent.contains(&format!("<div id=\"dish-{id}\" class=\"cooking\">")),
            "{sent}"
        );
        assert!(!sent.contains("<article"), "{sent}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_page_that_connects_again_lists_what_it_did_and_is_sent_nothing() {
    let (_, app) = site();
    let page = text(ask(&app, "/kitchen", &[]).await).await;
    let mut open = Following::of(&app, "/kitchen", &page).await;
    send(&app, "/kitchen/dishes/2/stage", "stage=cooking", &[]).await;
    let mut sent = String::new();
    while let Some(more) = open.next().await {
        sent.push_str(&more);
    }
    assert!(sent.contains("<li>dish 2</li>"), "{sent}");
    let (_, seen) = sent.rsplit_once("\nid: ").unwrap();
    let seen = seen.lines().next().unwrap();
    for _ in 0..3 {
        let mut again = Following::again(&app, "/kitchen", seen).await;
        assert_eq!(again.next().await, None);
    }

    // It is there as well for the same visitor's next page, and for nobody else's.
    let other = [("user-agent", "another")];
    for (visitor, lists) in [(&[][..], true), (&other, false)] {
        let page = text(ask(&app, "/kitchen/grill", visitor).await).await;
        assert_eq!(page.contains("<li>dish 2</li>"), lists);
    }
}

#[tokio::test(start_paused = true)]
async fn what_an_open_page_is_sent_is_compressed_and_comes_at_once() {
    let (_, app) = site();
    let page = text(ask(&app, "/tutorial", &[]).await).await;
    let headers = [
        IN_PLACE,
        seen(&page),
        ticket(&page),
        ("accept-encoding", "gzip, deflate, br, zstd"),
    ];
    let open = ask(&app, "/tutorial", &headers).await;
    assert_eq!(open.headers()["content-type"], "text/event-stream");
    assert_eq!(open.headers()["content-encoding"], "gzip");
    let mut open = open.into_body().into_data_stream();
    let mut read = GzDecoder::new(Vec::new());
    for stage in ["cooking", "ready"] {
        let from = read.get_ref().len();
        let form = format!("stage={stage}");
        send(&app, "/kitchen/dishes/2/stage", &form, &[]).await;
        // Nothing else is said for longer than this, so what comes was not waiting for more to come after it.
        while let Ok(Some(bytes)) = timeout(Duration::from_secs(1), open.next()).await {
            read.write_all(&bytes.unwrap()).unwrap();
            read.flush().unwrap();
        }
        let said = std::str::from_utf8(&read.get_ref()[from..]).unwrap();
        // The dish, and the list of what the database was asked.
        let events: Vec<_> = said.split_terminator("\n\n").collect();
        let [dish, asked] = events[..] else {
            panic!("{said}")
        };
        let now = format!("<div id=\"dish-2\" class=\"{stage}\">");
        assert!(dish.contains(&now), "{dish}");
        assert!(asked.contains("<section id=\"queries\">"), "{asked}");
    }
}

#[tokio::test]
async fn it_works_without_scripts() {
    let (_, app) = site();
    for address in addresses() {
        let page = text(ask(&app, &address, &[]).await).await;
        for form in page.split("<form").skip(1) {
            let form = form.split('>').next().unwrap();
            assert!(form.contains(" action=\""), "{address}: {form}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn the_evening_begins_again_once_nothing_is_pressed() {
    let kitchen = Kitchen::default();
    let (pressed, heard) = watch::channel(());
    tokio::spawn(begin_when_quiet(kitchen.clone(), heard));
    sleep(Duration::from_secs(1)).await;
    assert_eq!(kitchen.tickets().await.len(), 6);
    kitchen.order();
    pressed.send_replace(());
    sleep(QUIET / 2).await;
    pressed.send_replace(());
    sleep(QUIET / 2 + Duration::from_secs(5)).await;
    assert_eq!(kitchen.tickets().await.len(), 7);
    sleep(QUIET).await;
    assert_eq!(kitchen.tickets().await.len(), 6);
}

#[tokio::test(start_paused = true)]
async fn there_is_no_other_evening_once_nobody_can_press_anything() {
    let (pressed, heard) = watch::channel(());
    let evening = tokio::spawn(begin_when_quiet(Kitchen::default(), heard));
    sleep(QUIET * 2).await;
    assert!(!evening.is_finished());
    drop(pressed);
    evening.await.unwrap();
}

#[test]
fn the_font_has_every_letter_of_the_headings_and_the_kitchen() {
    let letters = include_str!("../../tests/figures/letters.txt");
    let names = letters
        .split("\n\n")
        .filter_map(|block| block.lines().next());
    let known: BTreeSet<char> = names.flat_map(str::chars).collect();
    let headings = docs::all().iter().flat_map(|doc| &doc.sections);
    let headings = headings.map(|section| section.title.as_str());
    let kitchen = include_str!("../../examples/kitchen/kitchen.rs");
    for text in headings.chain(kitchen.split('"').skip(1).step_by(2)) {
        for letter in text.chars() {
            assert!(known.contains(&letter), "{letter:?} of {text:?}");
        }
    }
}
