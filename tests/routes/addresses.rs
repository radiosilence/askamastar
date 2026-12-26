//! An address is read back as it was written, and says no more than it has to.

use askamastar::{RouterExt, View as _, get, post, view};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use serde::{Deserialize, Serialize};
use tower::ServiceExt as _;

use crate::{Album, Rename, Tab, at, rename, send};

#[tokio::test]
async fn an_address_is_read_back_as_it_was_written() {
    let hostile = r#"a/b?c=d&e#f"g'h <i> %2F +é"#;
    let album = Album::at(hostile, 7)
        .tab(Tab::Notes)
        .page(3)
        .tags(vec![hostile.to_owned(), String::new()])
        .near(Some(&9));
    let address = album.to_string();
    assert!(
        address
            .bytes()
            .all(|b| b.is_ascii_graphic() && !b"\"'<>#".contains(&b)),
        "nothing in it needs escaping but `&`: {address}"
    );
    assert_eq!(at(&address).await, (StatusCode::OK, format!("{album:?}")));
}

#[tokio::test]
async fn an_address_leaves_out_what_is_already_so() {
    let album = Album::at("a", 7);
    assert_eq!(album.to_string(), "/artists/a/albums/7");
    assert_eq!(album.page(2).page(1).to_string(), "/artists/a/albums/7");
    assert_eq!(
        album.page(2).tab(Tab::Notes).to_string(),
        "/artists/a/albums/7?tab=notes&page=2"
    );
}

#[view("parts/near.html")]
struct Near {
    at: Album,
    ids: Vec<u32>,
}

#[test]
fn an_optional_field_is_set_and_cleared_in_a_template() {
    let at = Album::at("a", 7).near(Some(3));
    let ids = vec![9];
    let drawn = Near { at, ids }.draw().unwrap();
    let addresses: Vec<_> = drawn.split_whitespace().collect();
    let near = |id| format!("/artists/a/albums/7?near={id}");
    assert_eq!(
        addresses,
        [&near(9), &near(7), &near(3), "/artists/a/albums/7"]
    );
}

#[tokio::test]
async fn a_search_that_does_not_parse_costs_only_itself() {
    let (status, read) = at("/artists/a/albums/7?page=two&tab=notes&near=&utm=x&tags=b").await;
    assert_eq!(status, StatusCode::OK);
    let expected = Album::at("a", 7).tab(Tab::Notes).tags(vec!["b".to_owned()]);
    assert_eq!(read, format!("{expected:?}"));
}

#[tokio::test]
async fn the_path_says_what_its_parameters_are() {
    let (_, read) = at("/artists/a/albums/7?id=8&artist=b").await;
    assert_eq!(read, format!("{:?}", Album::at("a", 7)));
    assert_eq!(at("/artists/a/albums/seven").await.0, StatusCode::NOT_FOUND);
}

/// A browser resolves dot segments, encoded or not, and reads `//` as the start of a host, so a name that is one of
/// them would post to another route.
#[tokio::test]
async fn a_name_no_path_can_hold_leads_nowhere() {
    for name in ["", ".", ".."] {
        let address = Album::at(name, 7).to_string();
        assert_eq!(address, "/artists/%00/albums/7");
        assert_eq!(at(&address).await.0, StatusCode::NOT_FOUND);
    }
}

#[tokio::test]
async fn a_form_says_everything_or_is_refused() {
    let action = Rename::at(7, Tab::Notes).to_string();
    assert_eq!(action, "/albums/7/notes");
    let answered = |text: &str| (StatusCode::OK, text.to_owned());
    assert_eq!(
        send(&action, "title=a+b&quiet=true").await,
        answered("7 Notes a b true")
    );
    assert_eq!(
        send(&action, "title=a&id=8").await,
        answered("7 Notes a false")
    );
    for wrong in ["", "quiet=true", "title=a&quiet=perhaps"] {
        let (status, why) = send(&action, wrong).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{wrong}: {why}");
    }
    assert_eq!(
        send("/albums/7/covers", "title=a").await.0,
        StatusCode::NOT_FOUND
    );
}

#[get("/albums/{id}/{tab}")]
struct Shown {
    id: u32,
    tab: Tab,
}

#[tokio::test]
async fn a_page_and_an_action_can_be_at_one_path() {
    async fn shown(Shown { id, tab }: Shown) -> String {
        format!("{id} {tab:?}")
    }
    let app: Router = Router::new().handle(shown).handle(rename);
    let path = Shown::at(7, Tab::Notes).to_string();
    assert_eq!(path, Rename::at(7, Tab::Notes).to_string());
    let get = Request::get(&path).body(Body::empty()).unwrap();
    let post = Request::post(&path)
        .header("content-type", "application/x-www-form-urlencoded")
        .body("title=a".into())
        .unwrap();
    for (request, expected) in [(get, "7 Notes"), (post, "7 Notes a false")] {
        let response = app.clone().oneshot(request).await.unwrap();
        let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
        assert_eq!(body, expected);
    }
}

/// Each of these is a name the generated code might have used for itself.
#[test]
fn a_route_can_have_fields_and_types_of_any_name() {
    #[derive(Serialize, Deserialize)]
    struct Path(String);
    #[derive(Serialize, Deserialize, Clone)]
    struct S(String);

    #[expect(dead_code, reason = "nothing handles it")]
    #[post("/files/{path}/{request}/rename")]
    struct Move {
        path: Path,
        request: S,
        name: String,
    }
    #[get("/files/{path}/{parts}")]
    struct File {
        path: S,
        parts: String,
        f: String,
    }
    let to = Move::at(Path("a b".into()), S("c".into()));
    assert_eq!(to.to_string(), "/files/a%20b/c/rename");
    let file = File::at(S("a".into()), "b").f("c");
    assert_eq!(file.to_string(), "/files/a/b?f=c");
}

#[get("/files/{drive}/{*path}")]
#[derive(Debug, PartialEq)]
struct Stored {
    drive: String,
    path: String,
    #[default(1)]
    page: u32,
}

#[get("/{*path}")]
struct Anything {
    path: String,
}

#[tokio::test]
async fn a_parameter_can_be_all_that_is_left_of_the_path() {
    async fn stored(stored: Stored) -> String {
        format!("{stored:?}")
    }
    let app: Router = Router::new().handle(stored);
    let ask = async |address: &str| {
        let request = Request::get(address).body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    };
    let plain = Stored::at("c", "music/a b/1.flac").page(2);
    assert_eq!(plain.to_string(), "/files/c/music/a%20b/1.flac?page=2");
    for path in [
        "a",
        "/a",
        "//a",
        "a/b/",
        "a//b",
        r#"a?b/c=d&e/#f"g'h/<i> %2F +é"#,
        "...",
    ] {
        let stored = Stored::at("c", path);
        let read = ask(&stored.to_string()).await;
        assert_eq!(read, (StatusCode::OK, format!("{stored:?}")), "{path}");
    }
    for path in ["", "..", "a/../b", "a/."] {
        let address = Stored::at("c", path).to_string();
        assert_eq!(ask(&address).await.0, StatusCode::NOT_FOUND, "{address}");
    }

    let address = Anything::at("/example.org").to_string();
    assert_eq!(address, "/%00/example.org", "`//` would name another host");
}
