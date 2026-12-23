//! A page as it opens: what was loaded for it is what its stream goes on from.

use std::time::Duration;

use axum::Router;
use tokio::runtime::Builder;
use tokio::time::sleep;

use crate::app::{App, Topic};
use crate::client::{Following, IN_PLACE, ask, seen, text, ticket};
use crate::{loaded, sent};

const PAGE: &str = "/?how=plain";

/// A page of two rows that was just given to somebody who said this of who they are, and is not followed yet.
async fn given(who: &[(&str, &str)]) -> (App, Router, String) {
    let app = App::of(2);
    let router = app.router();
    let page = text(ask(&router, PAGE, who).await).await;
    assert_eq!(loaded(&app.did()), ["load all", "load 1", "load 2"]);
    (app, router, page)
}

/// What is loaded as the page connects with these headers.
async fn loads(app: &App, router: &Router, address: &str, headers: &[(&str, &str)]) -> usize {
    let answer = ask(router, address, &[&[IN_PLACE][..], headers].concat()).await;
    assert_eq!(answer.status(), 200);
    loaded(&app.did()).len()
}

#[tokio::test(start_paused = true)]
async fn it_is_loaded_once() {
    let (app, router, page) = given(&[]).await;
    let mut following = Following::of(&router, PAGE, &page).await;
    assert!(following.next().await.is_none(), "nothing has changed");
    assert_eq!(app.did(), [""; 0]);
    app.change(Topic::Row(2), |rows| rows.extend([(2, 7)]));
    let said = following.next().await.unwrap();
    assert_eq!(sent::sent(&said), ["row-2"]);
    assert_eq!(app.did(), ["load 2", "draw 2"]);
}

#[tokio::test(start_paused = true)]
async fn what_changed_before_it_was_followed_is_all_that_is_loaded_and_sent() {
    let (app, router, page) = given(&[]).await;
    app.change(Topic::Row(2), |rows| rows.extend([(2, 7)]));
    let mut following = Following::of(&router, PAGE, &page).await;
    let said = following.next().await.unwrap();
    assert_eq!(sent::sent(&said), ["row-2"]);
    assert_eq!(app.did(), ["load 2", "draw 2"]);
}

#[tokio::test(start_paused = true)]
async fn its_ticket_is_good_once() {
    let (app, router, page) = given(&[]).await;
    let headers = [seen(&page), ticket(&page)];
    assert_eq!(loads(&app, &router, PAGE, &headers).await, 0);
    assert_eq!(loads(&app, &router, PAGE, &headers).await, 3);
}

/// Somebody else is not shown what the first may see, and neither is the first once they have signed out.
#[tokio::test(start_paused = true)]
async fn its_ticket_is_good_for_whoever_was_given_it() {
    for name in ["cookie", "authorization"] {
        for (who, again) in [
            (Some("one"), Some("one")),
            (Some("one"), Some("other")),
            (Some("one"), None),
            (None, Some("one")),
        ] {
            let says = |who: Option<&'static str>| who.map(|who| (name, who));
            let (app, router, page) = given(says(who).as_slice()).await;
            let mut headers = vec![seen(&page), ticket(&page)];
            headers.extend(says(again));
            let expected = if who == again { 0 } else { 3 };
            assert_eq!(loads(&app, &router, PAGE, &headers).await, expected);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn its_ticket_is_good_at_its_address() {
    let (app, router, page) = given(&[]).await;
    let headers = [seen(&page), ticket(&page)];
    assert_eq!(loads(&app, &router, "/?how=read", &headers).await, 1);
}

/// Nor is anything followed for it any more, which an application may count.
#[tokio::test(start_paused = true)]
async fn it_is_kept_for_ten_seconds() {
    let app = App::of(3);
    let router = app.router();
    let address = "/?how=watched";
    let page = text(ask(&router, address, &[]).await).await;
    app.did();
    sleep(Duration::from_secs(9)).await;
    assert_eq!(app.followers(), 3);
    sleep(Duration::from_secs(2)).await;
    assert_eq!(app.followers(), 0);
    let headers = [seen(&page), ticket(&page)];
    assert_eq!(loads(&app, &router, address, &headers).await, 4);
}

/// What a page was loaded from is not kept from closing as the application ends.
#[test]
fn it_goes_with_its_application() {
    let app = App::of(3);
    let runtime = Builder::new_current_thread().enable_time().build().unwrap();
    runtime.block_on(async { ask(&app.router(), "/?how=watched", &[]).await });
    assert_eq!(app.followers(), 3);
    drop(runtime);
    assert_eq!(app.followers(), 0);
}

#[tokio::test(start_paused = true)]
async fn nothing_else_differs_between_one_and_the_next() {
    let (_, router, page) = given(&[]).await;
    let next = text(ask(&router, PAGE, &[]).await).await;
    let [(_, one), (_, other)] = [ticket(&page), ticket(&next)];
    assert_eq!((one.len(), other.len()), (32, 32));
    assert_ne!(one, other);
    assert_eq!(page.replace(one, other), next);
    let still = text(ask(&App::of(0).router(), "/?follows=nothing", &[]).await).await;
    assert_eq!(ticket(&still).1, "", "nothing would ask with it");
}
