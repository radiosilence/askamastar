//! The site as a browser finds it.

#[path = "../../tests/client/mod.rs"]
#[expect(dead_code, reason = "the crate's own tests use more of it")]
mod client;

use std::collections::BTreeSet;
use std::time::Duration;

use axum::Router;
use tokio::sync::watch;
use tokio::time::sleep;

use crate::pass::kitchen::Kitchen;
use crate::{QUIET, app, begin_when_quiet, docs};
use client::{Following, ask, send, text, version};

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
        let mut open = Following::of(&app, address, version(&page)).await;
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
    let (pressed, presses) = watch::channel(());
    tokio::spawn(begin_when_quiet(kitchen.clone(), presses));
    sleep(Duration::from_secs(1)).await;
    assert_eq!(kitchen.tickets().await.len(), 6);
    kitchen.order();
    pressed.send_replace(());
    sleep(QUIET - Duration::from_secs(5)).await;
    pressed.send_replace(());
    sleep(QUIET - Duration::from_secs(5)).await;
    assert_eq!(kitchen.tickets().await.len(), 7);
    sleep(Duration::from_secs(10)).await;
    assert_eq!(kitchen.tickets().await.len(), 6);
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
