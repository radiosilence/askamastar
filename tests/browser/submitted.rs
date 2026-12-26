//! An action whose connection is cut before its answer comes, which Chrome asks for again by itself.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

use crate::IDLE;
use crate::app::Server;
use crate::chrome::Chrome;

/// The address of a proxy that passes the first action on, and drops its answer and the connection.
async fn cutting_once(behind: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap();
    let is_cut = Arc::new(AtomicBool::new(false));
    tokio::spawn(async move {
        loop {
            let (browser, _) = listener.accept().await.unwrap();
            tokio::spawn(pass(browser, behind.clone(), is_cut.clone()));
        }
    });
    format!("http://{at}")
}

async fn pass(mut browser: TcpStream, behind: String, is_cut: Arc<AtomicBool>) {
    let mut server = TcpStream::connect(behind).await.unwrap();
    let (mut asked, mut answered) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    let mut is_last = false;
    loop {
        let is_passed = tokio::select! {
            read = browser.read(&mut asked) => match read {
                Ok(n) if n > 0 => {
                    is_last |= asked[..n].starts_with(b"POST ") && !is_cut.swap(true, Ordering::Relaxed);
                    server.write_all(&asked[..n]).await
                }
                _ => return,
            },
            read = server.read(&mut answered) => match read {
                Ok(n) if n > 0 && !is_last => browser.write_all(&answered[..n]).await,
                _ => return,
            },
        };
        if is_passed.is_err() {
            return;
        }
    }
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_action_that_the_browser_asks_for_again_is_the_same_submission() {
    let server = Server::start();
    let behind = server.address("").replace("http://", "");
    let proxy = cutting_once(behind).await;
    let mut page = Chrome::open(&format!("{proxy}/plain")).await;
    page.until(IDLE).await;
    page.press("#star button").await;
    while server.app.asked() < 2 {
        page.until(IDLE).await;
    }
    page.settles(IDLE).await;
    let submissions = server.app.submissions();
    assert_eq!(submissions.len(), 2, "one press");
    assert!(submissions[0].id().is_some());
    assert_eq!(submissions[0], submissions[1]);

    page.press("#star button").await;
    while server.app.asked() < 3 {
        page.until(IDLE).await;
    }
    assert_ne!(server.app.submissions()[2], submissions[0]);
    page.close().await;
}
