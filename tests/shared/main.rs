//! Topics that several processes share: a change in one is shown on the pages that are open in another.

mod app;
#[expect(dead_code, reason = "nothing is posted here")]
#[path = "../client/mod.rs"]
mod client;
#[cfg(feature = "redis")]
mod redis;

use app::{Data, Process, Topic};
use askamastar::{Exchange, Topics};
use futures_util::FutureExt as _;

/// Two processes, and the ends by which one is told of the other.
fn two() -> [(Process, Exchange); 2] {
    let data = Data::default();
    [(); 2].map(|()| {
        let (topics, exchange) = Topics::shared();
        (Process::new(&data, topics), exchange)
    })
}

/// What it has to say to the others by now.
fn said(exchange: &mut Exchange) -> Option<String> {
    exchange.next().now_or_never().flatten()
}

/// What was changed, as a message says it.
fn changed(message: &str) -> serde_json::Value {
    let mut message: serde_json::Value = serde_json::from_str(message).unwrap();
    message["changed"].take()
}

#[tokio::test(start_paused = true)]
async fn a_page_is_told_of_what_changes_in_another_process() {
    let [(here, mut from_here), (there, to_there)] = two();
    let mut first = there.open(0).await;
    let mut second = there.open(1).await;
    assert_eq!(first.next().await, None);
    assert_eq!(second.next().await, None);

    here.work(0);
    assert_eq!(first.next().await, None, "nobody told it yet");
    to_there.hear(&said(&mut from_here).unwrap());
    let sent = first.next().await.unwrap();
    assert!(sent.contains(">1</p>"), "{sent}");
    assert_eq!(second.next().await, None, "it shows another job");
    assert_eq!(said(&mut from_here), None, "it was all said");
}

#[tokio::test(start_paused = true)]
async fn a_page_is_told_at_once_where_it_changes_and_not_again() {
    let [(here, mut from_here), _] = two();
    let mut page = here.open(0).await;
    assert_eq!(page.next().await, None);
    here.work(0);
    assert!(page.next().await.unwrap().contains(">1</p>"));
    // Most channels give it back to whoever said it. A page that is told loads again, and may find what was not said.
    let message = said(&mut from_here).unwrap();
    from_here.hear(&message);
    here.topics.changed([]);
    assert_eq!(page.next().await, None);
}

#[tokio::test(start_paused = true)]
async fn every_page_is_loaded_again_where_something_may_have_been_missed() {
    // What another version of the application or of this crate says may make no sense to this one.
    for message in [None, Some(""), Some("{}"), Some(r#"{"from":"a"}"#)] {
        let [(here, _), (there, to_there)] = two();
        let mut page = there.open(0).await;
        assert_eq!(page.next().await, None);
        here.work(0);
        match message {
            None => to_there.missed(),
            Some(message) => to_there.hear(message),
        }
        let sent = page.next().await;
        assert!(sent.unwrap().contains(">1</p>"), "{message:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_page_shown_before_something_was_missed_is_loaded_again_as_it_is_followed() {
    let [(here, _), (there, to_there)] = two();
    let shown = there.show(0).await;
    here.work(0);
    to_there.missed();
    let sent = shown.follow().await.next().await;
    assert!(sent.unwrap().contains(">1</p>"));
}

#[test]
fn what_changes_is_said_once_and_by_name() {
    let [(here, mut said_here), _] = two();
    for _ in 0..3 {
        here.topics.changed([Topic::Job(7), Topic::Queue]);
    }
    // Versions of an application that run at once have to agree on this.
    let message = said(&mut said_here).unwrap();
    assert_eq!(
        changed(&message),
        serde_json::json!([r#""Queue""#, r#"{"Job":7}"#])
    );
    assert_eq!(said(&mut said_here), None);
}

#[test]
fn what_is_too_much_to_name_is_everything() {
    let [(here, mut said_here), _] = two();
    here.topics.changed((0..5000).map(Topic::Job));
    here.topics.changed([Topic::Queue]);
    let message = said(&mut said_here).unwrap();
    assert_eq!(changed(&message), serde_json::Value::Null);
    here.topics.changed([Topic::Queue]);
    let message = said(&mut said_here).unwrap();
    assert_eq!(changed(&message), serde_json::json!([r#""Queue""#]));
}

#[tokio::test]
async fn it_is_over_once_the_topics_are_gone_and_all_was_said() {
    let (topics, mut exchange) = Topics::shared();
    let another = topics.clone();
    topics.changed([Topic::Queue]);
    drop(topics);
    assert!(exchange.next().await.is_some());
    assert!(exchange.next().now_or_never().is_none(), "one is left");
    another.changed([Topic::Queue]);
    drop(another);
    assert!(exchange.next().await.is_some());
    assert_eq!(exchange.next().await, None);
}
