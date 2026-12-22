//! That a page which is open ends as it would be if it were opened then, whatever changes on it and whenever.

use std::time::Duration;

use axum::Router;
use axum::body::{Body, BodyDataStream, to_bytes};
use axum::http::{Request, StatusCode};
use axum::response::Response;
use futures_util::StreamExt as _;
use tower::ServiceExt as _;

use crate::RouterExt as _;
use crate::drawn::Markup;
use crate::drawn::browser::{apply, spaced};

mod blocks;

use blocks::{App, BLOCKS, Blocks};

async fn ask(router: &Router, headers: &[(&str, &str)]) -> Response {
    let mut request = Request::get("/");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(Body::empty()).unwrap();
    router.clone().oneshot(request).await.unwrap()
}

async fn page(router: &Router) -> String {
    let body = ask(router, &[]).await.into_body();
    let body = to_bytes(body, 1 << 20).await.unwrap();
    String::from_utf8(body.to_vec()).unwrap()
}

async fn follow(router: &Router, version: &str) -> BodyDataStream {
    let headers = [("datastar-request", "true"), ("last-event-id", version)];
    let response = ask(router, &headers).await;
    assert_eq!(response.status(), StatusCode::OK);
    response.into_body().into_data_stream()
}

/// What is on a page, without what is the browser's, and its version.
fn compared(html: &str) -> (String, String) {
    let (_, rest) = html.split_once("data-seen=\"").unwrap();
    let (version, rest) = rest.split_once('"').unwrap();
    let (_, inside) = rest.rsplit_once("el.follow()\">").unwrap();
    let (markup, _) = Markup::of(inside.to_owned(), Vec::new());
    (spaced(&markup.html), version.to_owned())
}

/// Tries what a `seed` makes of it, and what has been said by the time that something is wrong.
async fn ends_as_it_is(seed: u64, is_slow: bool, names: usize) {
    const STEPS: usize = 60;
    let app = App::new(seed, is_slow, names);
    let router = Router::new().page::<Blocks>().with_state(app.clone());
    let mut html = page(&router).await;
    let mut version = compared(&html).1;
    let mut open = follow(&router, &version).await;
    let mut changes = 0;
    for step in 0..STEPS {
        let mut said = compared(&html).0.replace("foot ", "") + "\n";
        let (changing, count) = (app.clone(), 1 + app.below(6));
        changes += count;
        let changing = tokio::spawn(async move {
            for _ in 0..count {
                changing.change();
                tokio::time::sleep(Duration::from_millis(changing.below(70) as u64)).await;
            }
        });
        let mut is_quiet = false;
        while !is_quiet {
            match tokio::time::timeout(Duration::from_secs(3), open.next()).await {
                Ok(Some(sent)) => {
                    let sent = sent.unwrap();
                    for event in std::str::from_utf8(&sent).unwrap().split("\n\n") {
                        if event.contains("data: ") {
                            html = apply(&html, event);
                            let short = event.split("</body>").next().unwrap();
                            let short = short.rsplit("el.follow()\">").next().unwrap();
                            said += &(short.replace("foot ", "") + "\n");
                        }
                        if let Some((_, id)) = event.split_once("id: ") {
                            version = id.lines().next().unwrap().to_owned();
                        }
                    }
                }
                // It has been open for a minute, and is to be opened again.
                Ok(None) => open = follow(&router, &version).await,
                Err(_) => is_quiet = true,
            }
        }
        changing.await.unwrap();
        let (is, is_version) = compared(&page(&router).await);
        let shown = compared(&html).0;
        assert_eq!(shown, is, "after {step} of {seed}: {said}");
        assert_eq!(version, is_version, "after {step} of {seed}: {said}{is}");
    }
    assert!(changes > STEPS);
}

#[tokio::test(start_paused = true)]
async fn a_page_ends_as_it_is_whatever_changes_in_it() {
    for seed in 0..60 {
        ends_as_it_is(seed, false, BLOCKS).await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_page_ends_as_it_is_whatever_changes_while_it_loads() {
    for seed in 100..160 {
        ends_as_it_is(seed, true, BLOCKS).await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_page_ends_as_it_is_where_an_id_is_on_it_more_than_once() {
    for seed in 200..260 {
        ends_as_it_is(seed, false, 5).await;
    }
}
