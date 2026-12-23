//! What is open as its application stops.

use std::time::Duration;

use askamastar::RouterExt as _;
use futures_util::{FutureExt as _, StreamExt as _};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::time::timeout;

use crate::app::App;
use crate::client::{Following, ask, text, version};

const PAGE: &str = "/?how=plain";

/// A browser that is given nothing opens it again, by which time another may answer.
#[tokio::test(start_paused = true)]
async fn a_page_is_not_followed_any_longer() {
    let (stop, stopping) = oneshot::channel::<()>();
    let router = App::of(2).router().open_until(stopping.map(drop));
    let page = text(ask(&router, PAGE, &[]).await).await;
    let kept = text(ask(&router, PAGE, &[]).await).await;
    let mut open = Following::of(&router, PAGE, &page).await;
    assert!(open.next().await.is_none(), "nothing has changed");
    drop(stop);
    assert!(open.0.next().await.is_none());
    let mut opened = Following::of(&router, PAGE, &kept).await;
    assert!(opened.0.next().await.is_none());
    let mut again = Following::again(&router, PAGE, version(&page)).await;
    assert!(again.0.next().await.is_none());
}

#[tokio::test]
async fn a_server_stops_gracefully_while_a_page_is_open() {
    let (stop, stopping) = oneshot::channel::<()>();
    let stopping = stopping.map(drop).shared();
    let router = App::of(2).router().open_until(stopping.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut browser = TcpStream::connect(listener.local_addr().unwrap())
        .await
        .unwrap();
    let server = axum::serve(listener, router).with_graceful_shutdown(stopping);
    let server = tokio::spawn(server.into_future());
    let asks = format!(
        "GET {PAGE} HTTP/1.1\r\nhost: here\r\ndatastar-request: true\r\nlast-event-id: none\r\n\r\n"
    );
    browser.write_all(asks.as_bytes()).await.unwrap();
    let mut said = String::new();
    while !said.contains("\nid: ") {
        let mut some = [0; 4096];
        let read = browser.read(&mut some).await.unwrap();
        assert_ne!(read, 0, "it is open");
        said.push_str(&String::from_utf8_lossy(&some[..read]));
    }
    drop(stop);
    let stopped = timeout(Duration::from_secs(5), server).await;
    stopped.expect("it waits for nobody").unwrap().unwrap();
}
