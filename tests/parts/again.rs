//! A page whose stream has ended, as each does after a minute, and which is followed by another.

use std::collections::BTreeMap;
use std::time::Duration;

use axum::Router;
use tokio::time::sleep;

use crate::app::{App, Topic};
use crate::client::{Following, IN_PLACE, ask, text, ticket, version};
use crate::{loaded, sent};

/// The version that a page is at once it has been sent this.
fn brought(said: &str) -> Option<&str> {
    said.rsplit_once("\nid: ")?.1.lines().next()
}

/// A page that somebody has open.
struct Page {
    app: App,
    router: Router,
    address: &'static str,
    html: String,
    version: String,
    stream: Following,
}

impl Page {
    async fn open(address: &'static str) -> Self {
        let app = App::of(2);
        let router = app.router();
        let html = text(ask(&router, address, &[]).await).await;
        let mut page = Self {
            version: version(&html).to_owned(),
            stream: Following::of(&router, address, &html).await,
            app,
            router,
            address,
            html,
        };
        page.ends().await;
        page
    }

    /// Has it open for as long as its stream is.
    async fn ends(&mut self) {
        if let Some(version) = brought(&self.stream.rest().await) {
            version.clone_into(&mut self.version);
        }
        self.app.did();
    }

    fn change(&self) {
        let change = |rows: &mut BTreeMap<_, _>| *rows.get_mut(&2).unwrap() += 1;
        self.app.change(Topic::Row(2), change);
    }

    /// What it is sent as the next stream of it is opened, by somebody who says this of who they are.
    async fn again(&mut self, who: &[(&str, &str)]) -> Vec<String> {
        let seen = ("last-event-id", self.version.as_str());
        let headers = [&[IN_PLACE, seen, ticket(&self.html)][..], who].concat();
        let stream = ask(&self.router, self.address, &headers).await;
        self.stream = Following(stream.into_body().into_data_stream());
        let said = self.stream.next().await.unwrap_or_default();
        if let Some(version) = brought(&said) {
            version.clone_into(&mut self.version);
        }
        sent::sent(&said)
    }
}

/// All of it is loaded, since whoever has it open may no longer be let in.
#[tokio::test(start_paused = true)]
async fn it_is_sent_what_has_changed_since() {
    let mut page = Page::open("/?how=plain").await;
    for _ in 0..2 {
        page.change();
        assert_eq!(page.again(&[]).await, ["row-2"]);
        assert_eq!(loaded(&page.app.did()), ["load all", "load 1", "load 2"]);
        page.ends().await;
        assert_eq!(page.again(&[]).await, [""; 0]);
        page.ends().await;
    }
}

/// What it showed is kept for whoever had it open, for a moment, and once.
#[tokio::test(start_paused = true)]
async fn it_is_sent_whole_if_it_is_not_known_to_show_what_was_kept() {
    for case in [
        "",
        "somebody else",
        "later",
        "missed the last",
        "twice",
        "cut",
    ] {
        let mut page = Page::open("/?how=plain").await;
        page.change();
        let (mut who, mut expected) = (&[][..], "page");
        match case {
            "somebody else" => who = &[("cookie", "session=theirs")],
            "later" => sleep(Duration::from_secs(11)).await,
            "missed the last" => page.version = "0123456789abcdef".to_owned(),
            // As when its tab is hidden.
            "cut" => {
                page.again(&[]).await;
                page.change();
            }
            "twice" => {
                let version = page.version.clone();
                page.again(&[]).await;
                page.version = version;
            }
            _ => expected = "row-2",
        }
        assert_eq!(page.again(who).await, [expected], "{case}");
    }
}

/// Whether it is followed for all that is on it is said on its `<body>`, which is sent with all of it only.
#[tokio::test(start_paused = true)]
async fn it_is_sent_whole_once_it_is_followed_otherwise() {
    let mut page = Page::open("/?how=plain&follows=two").await;
    assert!(page.html.contains(" data-live=\"page\" "));
    page.app.change(Topic::Rows, |rows| {
        rows.insert(3, 0);
    });
    assert_eq!(page.again(&[]).await, ["page"]);
}

#[tokio::test(start_paused = true)]
async fn nothing_is_followed_for_it_meanwhile() {
    let page = Page::open("/?how=watched").await;
    assert_eq!(page.app.followers(), 0);
}
