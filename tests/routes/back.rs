//! The page that something was asked for on.

use askamastar::{Back, RouterExt, get, post};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use axum::response::Redirect;
use tower::ServiceExt as _;

use crate::{Album, Tab, at};

#[tokio::test]
async fn back_is_to_a_page_of_this_site_or_to_the_other() {
    #[get("/albums")]
    struct List {
        q: String,
    }
    #[post("/star")]
    struct Star;
    async fn star(back: Back, _: Star) -> Redirect {
        back.or(&List::at().q("other"))
    }
    let app: Router = Router::new().handle(star);
    for (from, to) in [
        (Some("https://example.org/albums?q=a+b"), "/albums?q=a+b"),
        (Some("https://example.org"), "/"),
        (
            Some("https://example.org//evil.example/"),
            "/albums?q=other",
        ),
        (
            Some("https://example.org/\\evil.example/"),
            "/albums?q=other",
        ),
        (Some("about:blank"), "/albums?q=other"),
        (None, "/albums?q=other"),
    ] {
        let mut request = Request::post("/star");
        if let Some(from) = from {
            request = request.header("referer", from);
        }
        let request = request.body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.headers()["location"], to, "{from:?}");
    }
}

#[tokio::test]
async fn back_by_itself_leaves_the_person_where_they_are() {
    #[post("/star")]
    struct Star;
    async fn star(back: Back, _: Star) -> Back {
        back
    }
    let app: Router = Router::new().handle(star);
    let ask = async |from: Option<&str>, in_place: bool| {
        let mut request = Request::post("/star");
        if let Some(from) = from {
            request = request.header("referer", from);
        }
        if in_place {
            request = request.header("datastar-request", "true");
        }
        let request = request.body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let to = parts.headers.get("location").cloned();
        let body = to_bytes(body, 1 << 20).await.unwrap();
        (parts.status.as_u16(), to, body)
    };
    let from = Some("https://example.org/albums?q=a+b");
    let (status, to, _) = ask(from, false).await;
    assert_eq!(
        (status, to.unwrap()),
        (303, "/albums?q=a+b".parse().unwrap())
    );
    let (status, _, body) = ask(from, true).await;
    assert_eq!(status, 200);
    assert_eq!(body, "event: datastar-go\ndata: to /albums?q=a+b\n\n");
    for in_place in [false, true] {
        for unknown in [None, Some("https://example.org//evil.example/")] {
            let (status, to, body) = ask(unknown, in_place).await;
            assert_eq!((status, to), (204, None), "{unknown:?} {in_place}");
            assert!(body.is_empty());
        }
    }
}

/// As a browser leaves out the `Referer` under a policy of `no-referrer`.
#[tokio::test]
async fn back_is_to_the_page_that_a_form_says_it_is_on() {
    #[post("/star")]
    struct Star;
    async fn star(back: Back, _: Star) -> Back {
        back
    }
    let app: Router = Router::new().handle(star);
    let own = "/albums?q=a+b";
    for (says, referer, to) in [
        (own, None, Some(own)),
        (own, Some("https://example.org/other"), Some(own)),
        ("//evil.example/", None, None),
        ("/\\evil.example/", None, None),
        ("https://evil.example/a", None, Some("/a")),
    ] {
        let mut request = Request::post("/star").header("askamastar-from", says);
        if let Some(referer) = referer {
            request = request.header("referer", referer);
        }
        let request = request.body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let there = response.headers().get("location");
        assert_eq!(there.map(|to| to.to_str().unwrap()), to, "{says}");
    }
}

#[tokio::test]
async fn an_action_reads_the_page_it_was_asked_for_on() {
    #[post("/delete")]
    struct Delete;
    async fn delete(back: Back, _: Delete) -> String {
        format!("{:?}", back.at::<Album>())
    }
    let app: Router = Router::new().handle(delete);
    let from = |at: &str| {
        let request =
            Request::post("/delete").header("referer", format!("https://example.org{at}"));
        let app = app.clone();
        async move {
            let response = app.oneshot(request.body(Body::empty()).unwrap()).await;
            let body = to_bytes(response.unwrap().into_body(), 1 << 20).await;
            String::from_utf8(body.unwrap().to_vec()).unwrap()
        }
    };
    // Each page says the same of itself.
    let album = Album::at("AC/DC & co", 7).tab(Tab::Notes).near(Some(3));
    for address in [
        album.to_string(),
        "/artists/a%20b/albums/7?page=nonsense&tags=x&tags=y&other=1".into(),
    ] {
        let (status, page) = at(&address).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(from(&address).await, format!("Some({page})"), "{address}");
    }
    for elsewhere in [
        "/",
        "/artists/a/albums",
        "/artists/a/albums/7/edit",
        "/artists/a/albums/seven",
        "/artists//albums/7",
        "/artists/a/records/7",
    ] {
        assert_eq!(from(elsewhere).await, "None", "{elsewhere}");
    }
}
