//! The same through a server, which `mise run redis` starts for this.

use std::env;
use std::time::{Duration, Instant};

use askamastar::Topics;
use futures_util::FutureExt as _;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::time::{sleep, timeout};

use crate::app::{Data, Process};
use crate::client::Following;

fn url() -> String {
    env::var("REDIS_URL").expect("the address of a server, as `mise run redis` gives")
}

fn two(channel: &str) -> [Process; 2] {
    let data = Data::default();
    [(); 2].map(|()| Process::new(&data, Topics::redis(&url(), channel).unwrap()))
}

/// Waits for the page to be sent this. It may be loaded again before, as each connection is made.
async fn shows(page: &mut Following, text: &str) -> Duration {
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(20) {
        if page.next().await.is_some_and(|sent| sent.contains(text)) {
            return began.elapsed();
        }
    }
    panic!("it was not sent {text}");
}

#[tokio::test]
#[ignore = "it takes a server: `mise run redis`"]
async fn a_page_is_told_of_what_changes_in_another_process() {
    let [here, there] = two("told");
    let mut page = there.open(0).await;
    sleep(Duration::from_secs(1)).await;
    for done in 1..4 {
        here.work(0);
        let took = shows(&mut page, &format!(">{done}</p>")).await;
        assert!(took < Duration::from_secs(1), "{took:?}");
    }
}

#[tokio::test]
#[ignore = "it takes a server: `mise run redis`"]
async fn a_page_is_told_of_what_was_missed_once_the_channel_is_back() {
    let [here, there] = two("missed");
    let mut page = there.open(0).await;
    sleep(Duration::from_secs(1)).await;
    here.work(0);
    shows(&mut page, ">1</p>").await;

    let client = redis::Client::open(url()).unwrap();
    let mut server = client.get_multiplexed_async_connection().await.unwrap();
    let mut kill = redis::cmd("CLIENT");
    kill.arg(&["KILL", "TYPE", "pubsub"]);
    let killed: u32 = kill.query_async(&mut server).await.unwrap();
    assert_eq!(killed, 2);
    // Nobody listens to what this says.
    here.work(0);
    shows(&mut page, ">2</p>").await;
    here.work(0);
    let took = shows(&mut page, ">3</p>").await;
    assert!(took < Duration::from_secs(1), "{took:?}");
}

#[tokio::test]
async fn it_starts_without_a_server_and_refuses_what_is_no_address() {
    assert!(Topics::<u32>::redis("queue", "queue").is_err());
    // Nothing answers there, and its own pages are told all the same.
    let topics = Topics::redis("redis://127.0.0.1:1", "queue").unwrap();
    let here = Process::new(&Data::default(), topics);
    let mut page = here.open(0).await;
    assert_eq!(page.next().now_or_never().flatten(), None);
    here.work(0);
    shows(&mut page, ">1</p>").await;
}

#[tokio::test]
async fn a_server_that_stops_answering_is_tried_again() {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("redis://{}", server.local_addr().unwrap());
    let _topics = Topics::<u32>::redis(&url, "queue").unwrap();

    let (mut says, _) = server.accept().await.unwrap();
    tokio::spawn(async move {
        let mut asked = [0; 1024];
        while let Ok(1..) = says.read(&mut asked).await {
            let commands = String::from_utf8_lossy(&asked).matches('*').count();
            says.write_all("+OK\r\n".repeat(commands).as_bytes())
                .await
                .unwrap();
            asked.fill(0);
        }
    });
    // It is let in to listen, and told nothing.
    let _listens = server.accept().await.unwrap();
    let again = timeout(Duration::from_secs(10), server.accept()).await;
    assert!(again.is_ok(), "it still waits for the first");
}
