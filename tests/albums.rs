//! The albums example, which the reference takes its code from, and the same page wired by hand, which the guide sets
//! beside it.

#[path = "../examples/albums/main.rs"]
#[expect(dead_code, reason = "the example's own `main`")]
mod albums;

mod client;

// The example's files name these as an application's do, by `crate`.
use albums::{by_hand, routes, session, shelf};
use askamastar::RouterExt as _;
use axum::Router;
use client::{Following, IN_PLACE, ask, attribute, send, text, version};
use futures_util::StreamExt as _;
use shelf::App;

/// The page of an artist's albums, both ways, over the same shelf.
fn both() -> (App, Router, Router) {
    let shelf = shelf();
    let (by_hand, app) = (by_hand::app(shelf.clone()), albums::app(shelf.clone()));
    (shelf, by_hand, app)
}

/// What the row of the guide's table that begins with `what` says of the page by hand, and of the other.
fn said_of(what: &str) -> (&'static str, &'static str) {
    let guide = include_str!("../docs/guide.md");
    let row = guide
        .lines()
        .find_map(|line| line.strip_prefix(&format!("| {what} | ")));
    let row = row.unwrap_or_else(|| panic!("the guide says nothing of {what}"));
    row.trim_end_matches(" |").split_once(" | ").unwrap()
}

fn kilobytes(said: &str) -> String {
    let tenths = (said.len() + 50) / 100;
    format!("{}.{} kB", tenths / 10, tenths % 10)
}

#[tokio::test]
async fn an_address_that_leads_nowhere_is_a_page_of_the_application() {
    let (_, _, app) = both();
    for at in ["/albums/five", "/nothing/here"] {
        let answer = ask(&app, at, &[IN_PLACE]).await;
        assert_eq!(answer.status(), 404, "{at}");
        assert_eq!(answer.headers()["askamastar-page"], "/");
        assert!(
            text(answer)
                .await
                .contains("<h1>There is nothing here</h1>")
        );
    }
}

#[tokio::test]
async fn an_address_that_is_wrong_in_part_is_the_page() {
    let (_, by_hand, app) = both();
    let (one, other) = said_of("`?page=x`");
    let answer = ask(&by_hand, "/artists/Burial?page=x", &[]).await;
    assert_eq!(answer.status().as_str(), one);
    let answer = text(ask(&app, "/artists/Burial?page=x", &[]).await).await;
    assert!(answer.contains("Untrue"));
    assert_eq!(other, "The first page");
}

#[tokio::test]
async fn both_have_the_scripts_that_their_pages_name() {
    let (_, by_hand, app) = both();
    for app in [by_hand, app] {
        let page = text(ask(&app, "/artists/Burial", &[]).await).await;
        let scripts: Vec<_> = page.split(" src=\"").skip(1).collect();
        assert!(scripts.iter().any(|script| script.contains("datastar")));
        for script in scripts {
            let (at, _) = script.split_once('"').unwrap();
            assert_eq!(ask(&app, at, &[]).await.status(), 200, "{at}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn an_album_that_is_starred_is_sent_without_the_rest() {
    let (_, by_hand, app) = both();
    let answer = ask(&by_hand, "/artists/Burial/stream", &[]).await;
    let mut stream = answer.into_body().into_data_stream();
    let page = text(ask(&app, "/artists/Burial", &[]).await).await;
    assert_eq!(page.matches("<li id=\"album-").count(), 20);
    let mut following = Following::of(&app, "/artists/Burial", &page).await;

    let answer = send(&app, "/albums/5/star", "", &[]).await;
    assert_eq!(answer.status(), 204);
    let list = stream.next().await.unwrap().unwrap();
    let list = String::from_utf8(list.to_vec()).unwrap();
    assert!(list.contains("Untrue") && list.contains("Kindred"));
    let row = following.next().await.unwrap();
    assert!(row.contains("★ 1") && !row.contains("Kindred"), "{row}");

    let sent = said_of("One album of twenty is starred");
    let (list, row) = (kilobytes(&list), kilobytes(&row));
    assert_eq!(sent.0, format!("The list is sent, {list}"));
    assert_eq!(sent.1, format!("Its `<li>` is sent, {row}"));
}

#[tokio::test(start_paused = true)]
async fn a_star_is_sent_to_a_page_that_is_open() {
    let app = albums::app(shelf());
    let page = text(ask(&app, "/artists/Burial", &[]).await).await;
    let seen = attribute(&page, "data-seen").unwrap();
    let ticket = attribute(&page, "data-ticket").unwrap();
    let open = [
        ("datastar-request", "true"),
        ("last-event-id", seen),
        ("askamastar-ticket", ticket),
    ];
    let mut stream = ask(&app, "/artists/Burial", &open)
        .await
        .into_body()
        .into_data_stream();

    send(&app, "/albums/5/star", "", &[]).await;

    let sent = stream.next().await.unwrap().unwrap();
    let sent = str::from_utf8(&sent).unwrap();
    assert!(sent.contains(r#"<li id="album-5""#) && !sent.contains("album-6"));
}

#[tokio::test(start_paused = true)]
async fn what_was_missed_is_sent_when_a_page_connects_again() {
    let (_, by_hand, app) = both();
    let page = text(ask(&app, "/artists/Burial", &[]).await).await;
    send(&app, "/albums/5/star", "", &[]).await;

    let answer = ask(&by_hand, "/artists/Burial/stream", &[]).await;
    let mut stream = answer.into_body().into_data_stream();
    let quiet = std::time::Duration::from_secs(5);
    assert!(tokio::time::timeout(quiet, stream.next()).await.is_err());
    let mut following = Following::of(&app, "/artists/Burial", &page).await;
    assert!(following.next().await.unwrap().contains("★ 1"));
}

#[tokio::test]
async fn another_site_cannot_star_an_album() {
    let (shelf, by_hand, app) = both();
    let (one, other) = said_of("Another site posts to `/albums/3/star`");
    let elsewhere = [("sec-fetch-site", "cross-site")];
    send(&by_hand, "/albums/3/star", "", &elsewhere).await;
    assert_eq!(shelf.album(3).await.unwrap().stars, 1, "{one}");
    let answer = send(&app, "/albums/3/star", "", &elsewhere).await;
    assert_eq!(answer.status().as_str(), other);
    assert_eq!(shelf.album(3).await.unwrap().stars, 1);
}

#[tokio::test]
async fn an_action_leads_back_or_to_what_it_did() {
    let (_, _, app) = both();
    let from = [
        ("referer", "http://here/artists/Burial?q=un"),
        ("host", "here"),
    ];
    let answer = send(&app, "/albums/5/star", "", &from).await;
    assert_eq!(answer.headers()["location"], "/artists/Burial?q=un");
    let answer = send(&app, "/albums/5/rename", "title=Untrue+(2007)", &[]).await;
    assert_eq!(answer.headers()["location"], "/albums/5");
    let answer = send(&app, "/albums/5/rename", "title=+", &[]).await;
    assert_eq!(answer.status(), 400);
    assert_eq!(text(answer).await, "An album has a title.");

    let there = [("referer", "http://here/albums/5"), ("host", "here")];
    let answer = send(&app, "/albums/6/remove", "", &there).await;
    assert_eq!(answer.headers()["location"], "/albums/5");
    let answer = send(&app, "/albums/5/remove", "", &there).await;
    assert_eq!(answer.headers()["location"], "/");
    let answer = ask(&app, "/albums/5", &[]).await;
    assert_eq!(answer.status(), 404);
    assert!(text(answer).await.contains("There is no album 5"));
}

#[tokio::test]
async fn an_action_says_what_it_did_and_signing_out_loads_the_page_afresh() {
    let (_, _, app) = both();
    let answer = text(send(&app, "/ban", "user=Mallory", &[IN_PLACE]).await).await;
    assert!(answer.contains("Banned Mallory"), "{answer}");
    let answer = send(&app, "/sign-out", "", &[]).await;
    assert!(answer.headers().contains_key("set-cookie"));
    assert_eq!(answer.headers()["location"], "/");
    let answer = text(send(&app, "/sign-out", "", &[IN_PLACE]).await).await;
    assert!(answer.contains("afresh"), "{answer}");
}

#[tokio::test(start_paused = true)]
async fn a_card_is_loaded_by_itself() {
    let (_, _, app) = both();
    let page = text(ask(&app, "/?sort=year", &[]).await).await;
    assert!(page.find("South London Boroughs") < page.find("Untrue"));
    let mut following = Following::of(&app, "/?sort=year", &page).await;
    send(&app, "/albums/5/star", "", &[]).await;
    let said = following.next().await.unwrap();
    assert!(
        said.contains("card-5") && !said.contains("card-6"),
        "{said}"
    );
}

#[tokio::test(start_paused = true)]
async fn an_album_that_is_renamed_goes_where_its_title_is() {
    let (_, _, app) = both();
    let page = text(ask(&app, "/", &[]).await).await;
    assert!(page.find("card-5\"") > page.find("card-4\""));
    let mut following = Following::of(&app, "/", &page).await;
    send(&app, "/albums/5/rename", "title=Archangel", &[]).await;
    let said = following.next().await.unwrap();

    let page = text(ask(&app, "/", &[]).await).await;
    assert!(page.find("card-5\"") < page.find("card-4\""));
    let is = format!("\nid: {}\n", version(&page));
    assert!(said.contains(&is), "it is not as it is loaded: {said}");
}

/// The first of a long list, and then what the browser asks for by itself.
#[tokio::test]
async fn the_rest_of_the_titles_is_what_the_page_does_not_have() {
    let (shelf, _, app) = both();
    for n in 0..200 {
        shelf.add("Various", &format!("Volume {n:03}"), 1999);
    }
    let page = text(ask(&app, "/titles", &[]).await).await;
    let titles = |html: &str| html.matches("<li>").count();
    assert_eq!(titles(&page), 72);
    assert!(page.contains(" href=\"/titles?whole=true\" data-visit=\"rest\" data-rest=\"rest\""));

    // Without scripts it is a page like any other.
    let all = text(ask(&app, "/titles?whole=true", &[]).await).await;
    assert_eq!(titles(&all), 223);
    assert!(!all.contains("data-visit=\"rest\""));

    let rest = async |has: &str| {
        let headers = [
            IN_PLACE,
            ("askamastar-rest", "rest"),
            ("askamastar-has", has),
        ];
        text(ask(&app, "/titles?whole=true", &headers).await).await
    };
    let first = rest("").await;
    let (hashes, pieces) = first.split_once('\u{c}').unwrap();
    assert_eq!(hashes.split(' ').count(), 7);
    assert_eq!(pieces.matches('\u{c}').count(), 7);
    assert_eq!(titles(pieces), 223 - 72);
    // The rows that the page opens with have buttons that work without scripts.
    let late = "<button type=\"button\" data-press=\"submit\" form=\"opens\"";
    assert_eq!(pieces.matches(late).count(), 223 - 72);
    assert_eq!(page.matches("<button form=\"opens\"").count(), 72);
    assert_eq!(rest(hashes).await, format!("{hashes}\u{c}"));

    // Those after it in the alphabet are where they were.
    shelf.rename(124, "Volume 100a").await.ok().unwrap();
    let second = rest(hashes).await;
    let (now, pieces) = second.split_once('\u{c}').unwrap();
    assert_eq!(pieces.matches('\u{c}').count(), 1);
    let had: Vec<_> = hashes.split(' ').collect();
    assert_eq!(now.split(' ').filter(|hash| had.contains(hash)).count(), 6);

    // Nor does one that opens change any but its own, and the page says that the list is the same.
    let headers = [
        IN_PLACE,
        ("askamastar-rest", "rest"),
        ("askamastar-has", now),
    ];
    let opened = text(ask(&app, "/titles?whole=true&open=124&open=124", &headers).await).await;
    let (_, pieces) = opened.split_once('\u{c}').unwrap();
    assert_eq!(pieces.matches('\u{c}').count(), 1);
    assert_eq!(
        pieces
            .matches(" href=\"/titles\" data-visit=\"stay\"")
            .count(),
        1
    );
    for at in ["/titles", "/titles?open=124"] {
        let page = text(ask(&app, at, &[]).await).await;
        assert!(page.contains(" data-list=\"/titles\""), "{at}");
    }

    let nowhere = [IN_PLACE, ("askamastar-rest", "other")];
    assert_eq!(
        ask(&app, "/titles?whole=true", &nowhere).await.status(),
        404
    );
}

/// Beside a visit, the browser knows no more than where that goes and which list it has.
#[tokio::test]
async fn the_rest_is_asked_for_at_the_address_of_a_visit() {
    let (shelf, _, app) = both();
    for n in 0..200 {
        shelf.add("Various", &format!("Volume {n:03}"), 1999);
    }
    let within = app.clone().under("/music");
    for (app, first) in [(&app, ""), (&within, "/music")] {
        let headers = [IN_PLACE, ("askamastar-rest", "rest")];
        let whole = format!("{first}/titles?whole=true&open=124");
        let whole = text(ask(app, &whole, &headers).await).await;
        let at = format!("{first}/titles?open=124");
        let beside = async |at: &str, list: &str| {
            let list = list.replace('/', "%2F");
            let of = [("askamastar-has", ""), ("askamastar-beside", &list)];
            ask(app, at, &[&headers[..], &of].concat()).await
        };
        let answer = beside(&at, &format!("{first}/titles")).await;
        let of = percent_encoding::percent_decode(answer.headers()["askamastar-of"].as_bytes());
        let of = of.decode_utf8().unwrap().into_owned();
        assert_eq!(text(answer).await, whole);

        // It is what the link on the page says.
        let page = text(ask(app, &at, &[]).await).await;
        let (to, version) = of.split_once(' ').unwrap();
        let link = format!(
            " href=\"{}\" data-visit=\"rest\" data-rest=\"rest\" data-version=\"{version}\"",
            to.replace('&', "&#38;")
        );
        assert!(page.contains(&link), "{link}");

        // Another list has nothing of this one, and a page with all of it has no link to that.
        for (at, list) in [(&*at, "/other"), (to, &format!("{first}/titles"))] {
            let answer = beside(at, list).await;
            assert_eq!(answer.status(), 204, "{at} {list}");
            assert!(!answer.headers().contains_key("askamastar-of"));
            // It is at the address of a page, which a cache would have it for.
            assert_eq!(answer.headers()["cache-control"], "no-store");
        }

        // So is what is said of an address that cannot be read, though that is a page of the application's own.
        let answer = beside(&format!("{first}/albums/five"), "/titles").await;
        assert_eq!(answer.status(), 404);
        assert_eq!(answer.headers()["cache-control"], "no-store");
    }
}

/// A step of a list that grows is sent as what is new, to a browser that has the page before it as it is now.
#[tokio::test(start_paused = true)]
async fn a_list_that_grows_is_sent_what_is_new() {
    let (shelf, _, app) = both();
    for n in 0..200 {
        shelf.add("Various", &format!("Volume {n:03}"), 1999);
    }
    let within = app.clone().under("/music");
    for (app, first) in [(&app, ""), (&within, "/music")] {
        let was = text(ask(app, &format!("{first}/?shown=100"), &[]).await).await;
        let from = attribute(&was, "data-at").unwrap();
        let to = from.replace("100", "150");
        let step = async |from: &str, seen: &str| {
            let of = [
                IN_PLACE,
                ("askamastar-from", from),
                ("askamastar-seen", seen),
            ];
            let answer = ask(app, &to, &of).await;
            assert!(answer.headers().contains_key("askamastar-page"));
            text(answer).await
        };
        let sent = step(from, version(&was)).await;
        assert!(!sent.contains("</body>"), "{sent}");
        assert_eq!(sent.matches("<li id=\"card-").count(), 50);
        let whole = text(ask(app, &to, &[]).await).await;
        let at = format!(
            "event: datastar-at\ndata: at {to}\ndata: seen {}\n",
            version(&whole)
        );
        assert!(sent.contains(&at), "{sent}");

        // What it has now, or has no more, or is at another path, is no page to go by.
        let titles = format!("{first}/titles");
        for (from, seen) in [(from, "0"), (&titles, version(&was)), (&to, version(&was))] {
            let sent = step(from, seen).await;
            assert!(sent.contains("</body>"), "{from} {seen}");
        }
    }
}
