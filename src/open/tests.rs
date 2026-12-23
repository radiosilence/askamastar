//! That a page which is open ends as it would be if it were opened then, whatever changes on it and whenever.

use std::time::Duration;

use axum::Router;
use axum::body::{Body, BodyDataStream, Bytes, to_bytes};
use axum::http::{Request, StatusCode};
use axum::response::Response;
use futures_util::StreamExt as _;
use tokio::time::{sleep, timeout};
use tower::ServiceExt as _;

use crate::RouterExt as _;
use crate::drawn::Markup;
use crate::drawn::browser::{apply, pages, spaced};

mod blocks;
mod style;

use blocks::{App, BLOCKS, Blocks};
use style::Style;

async fn ask(router: &Router, headers: &[(&str, &str)]) -> Response {
    let mut request = Request::get("/");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(Body::empty()).unwrap();
    router.clone().oneshot(request).await.unwrap()
}

/// The page as it is loaded. It cannot be if something on it is gone by the time that is read.
async fn page(router: &Router) -> String {
    let mut response = ask(router, &[]).await;
    while response.status() != StatusCode::OK {
        response = ask(router, &[]).await;
    }
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    String::from_utf8(body.to_vec()).unwrap()
}

async fn follow(router: &Router, version: &str, ticket: &str) -> BodyDataStream {
    let headers = [
        ("datastar-request", "true"),
        ("last-event-id", version),
        ("askamastar-ticket", ticket),
    ];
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

/// A page that somebody has open.
struct Browser {
    router: Router,
    html: String,
    version: String,
    /// What it names itself by, unless nothing that is kept of it is to be found.
    ticket: String,
    stream: BodyDataStream,
}

impl Browser {
    async fn of(app: &App, has_ticket: bool) -> Self {
        Self::open(
            &Router::new().page::<Blocks>().with_state(app.clone()),
            has_ticket,
        )
        .await
    }

    async fn open(router: &Router, has_ticket: bool) -> Self {
        let html = page(router).await;
        let version = compared(&html).1;
        let ticket = html.split_once("data-ticket=\"").filter(|_| has_ticket);
        let ticket = ticket.map_or("", |(_, rest)| rest.split_once('"').unwrap().0);
        Self {
            stream: follow(router, &version, ticket).await,
            router: router.clone(),
            ticket: ticket.to_owned(),
            html,
            version,
        }
    }

    /// Opens the next stream, once one has ended.
    async fn again(&mut self) {
        self.stream = follow(&self.router, &self.version, &self.ticket).await;
    }

    /// Does what it is told until that has been nothing for a while, and says what it was.
    async fn settle(&mut self) -> String {
        let mut said = String::new();
        while let Ok(sent) = timeout(Duration::from_secs(3), self.stream.next()).await {
            let Some(sent) = sent else {
                // It has been open for a minute.
                self.again().await;
                continue;
            };
            said += &self.take(sent.unwrap()).await;
        }
        said
    }

    /// Does what it is told until its stream ends.
    async fn ends(&mut self) {
        while let Some(sent) = self.stream.next().await {
            self.take(sent.unwrap()).await;
        }
    }

    /// Does what it is told, and says what that was.
    async fn take(&mut self, sent: Bytes) -> String {
        let mut said = String::new();
        let sent = String::from_utf8(sent.to_vec()).unwrap();
        if sent.contains("location.assign") {
            *self = Self::open(&self.router, !self.ticket.is_empty()).await;
            return said;
        }
        for event in sent.split("\n\n") {
            if event.contains("data: ") {
                self.html = apply(&self.html, event);
                let short = event.split("</body>").next().unwrap();
                let short = short.rsplit("el.follow()\">").next().unwrap();
                said += &(short.replace("foot ", "") + "\n");
            }
            if let Some((_, id)) = event.split_once("id: ") {
                id.lines().next().unwrap().clone_into(&mut self.version);
            }
        }
        said
    }

    /// Whether it shows the page as it would be if it were opened now.
    async fn is_right(&self, about: &str) {
        let is = compared(&page(&self.router).await);
        let shown = (compared(&self.html).0, self.version.clone());
        assert_eq!(shown, is, "{about}");
    }
}

/// Tries what a `seed` makes of it.
async fn ends_as_it_is(seed: u64, is_slow: bool, names: usize) {
    let app = App::new(seed, is_slow, names);
    let mut browser = Browser::of(&app, seed.is_multiple_of(2)).await;
    for step in 0..60 {
        let was = compared(&browser.html).0.replace("foot ", "");
        let changing = app.clone();
        let changing = tokio::spawn(async move {
            for _ in 0..=changing.below(6) {
                changing.change();
                sleep(Duration::from_millis(changing.below(70) as u64)).await;
            }
        });
        let said = browser.settle().await;
        changing.await.unwrap();
        let about = format!("after {step} of {seed}: {was}\n{said}");
        browser.is_right(&about).await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_page_ends_as_it_is_whatever_changes_in_it() {
    for page in pages(60) {
        ends_as_it_is(3 * page, false, BLOCKS).await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_page_ends_as_it_is_whatever_changes_while_it_loads() {
    for page in pages(60) {
        ends_as_it_is(3 * page + 1, true, BLOCKS).await;
    }
}

/// What it showed is what it is then compared with.
#[tokio::test(start_paused = true)]
async fn a_page_ends_as_it_is_whatever_changes_between_its_streams() {
    for page in pages(60) {
        let names = if page.is_multiple_of(2) { BLOCKS } else { 5 };
        let app = App::new(page, page.is_multiple_of(3), names);
        let mut browser = Browser::of(&app, true).await;
        for step in 0..30 {
            browser.ends().await;
            let was = compared(&browser.html).0;
            for _ in 0..app.below(4) {
                app.change();
            }
            browser.again().await;
            let said = browser.settle().await;
            let about = format!("after {step} of {page}: {was}\n{said}");
            browser.is_right(&about).await;
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_page_ends_as_it_is_where_an_id_is_on_it_more_than_once() {
    for page in pages(60) {
        ends_as_it_is(3 * page + 2, false, 5).await;
    }
}

/// Opens a page of these blocks, and then has some be something else, one after another.
async fn ends_right(blocks: &[(usize, Style, &[usize])], changes: &[(usize, Style, &[usize])]) {
    let app = App::new(0, false, BLOCKS);
    for (id, style, inside) in blocks {
        app.put(*id, *style, inside);
    }
    let mut browser = Browser::of(&app, true).await;
    for (id, style, inside) in changes {
        app.put(*id, *style, inside);
        let said = browser.settle().await;
        browser.is_right(&said).await;
    }
}

/// Nobody followed it while it was only in there.
#[tokio::test(start_paused = true)]
async fn a_part_in_what_is_kept_is_followed_once_that_is_written_elsewhere() {
    let blocks: [(_, _, &[_]); 4] = [
        (0, Style::Plain, &[1]),
        (1, Style::Plain, &[2]),
        (2, Style::Kept, &[4]),
        (4, Style::Plain, &[]),
    ];
    ends_right(&blocks, &[(1, Style::Sourced, &[2]), (4, Style::Bare, &[])]).await;
}

/// Nothing is sent for it but the version that this makes.
#[tokio::test(start_paused = true)]
async fn a_page_that_says_the_same_in_other_parts_is_known_by_what_it_is_now() {
    let blocks: [(_, _, &[_]); 3] = [
        (0, Style::Plain, &[1]),
        (1, Style::Nothing, &[]),
        (2, Style::Nothing, &[]),
    ];
    ends_right(&blocks, &[(1, Style::Nothing, &[2])]).await;
}

/// Neither says anything until the last, which the block does something to.
#[tokio::test(start_paused = true)]
async fn a_part_in_one_that_said_nothing_in_a_block_comes_to_what_the_block_makes_of_it() {
    let blocks: [(_, _, &[_]); 4] = [
        (0, Style::Plain, &[1]),
        (1, Style::Altered, &[2]),
        (2, Style::Nothing, &[4]),
        (4, Style::Nothing, &[]),
    ];
    ends_right(
        &blocks,
        &[(2, Style::Nothing, &[4]), (4, Style::Plain, &[])],
    )
    .await;
}
