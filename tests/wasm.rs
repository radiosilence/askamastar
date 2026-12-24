//! A page and its stream where there is no tokio, as on Cloudflare Workers. Without JavaScript's clock and timers it
//! compiles as well, and panics as a page is loaded.
#![cfg(target_family = "wasm")]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Duration;

use askamastar::{Changes, Page, RouterExt as _, Topics, every, get, view};
use axum::Router;
use axum::body::{Body, BodyDataStream, to_bytes};
use axum::extract::State;
use axum::http::Request;
use axum::response::Result;
use futures_util::StreamExt as _;
use tower::ServiceExt as _;
use wasm_bindgen_test::wasm_bindgen_test;
use web_time::Instant;

#[derive(Clone, Default)]
struct App {
    count: Arc<AtomicU32>,
    topics: Topics<&'static str>,
}

/// How often it has been loaded, or was said to be.
#[get("/")]
struct Count {
    /// Whether it is loaded again as time passes, and not as it is told.
    ticks: bool,
}

#[view("wasm.html")]
struct CountView {
    count: u32,
}

const PERIOD: Duration = Duration::from_millis(400);

impl Page for Count {
    type Cx = State<App>;
    type View = CountView;

    async fn load(&self, app: &State<App>) -> Result<CountView> {
        let count = app.count.fetch_add(u32::from(self.ticks), Relaxed);
        Ok(CountView { count })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        if self.ticks {
            every(PERIOD)
        } else {
            app.topics.follow(["count"])
        }
    }
}

async fn ask(app: &App, address: &str, headers: &[(&str, &str)]) -> Body {
    let router = Router::new().page::<Count>().with_state(app.clone());
    let mut request = Request::get(address);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let answer = router.oneshot(request.body(Body::empty()).unwrap()).await;
    let answer = answer.unwrap();
    assert!(answer.status().is_success());
    answer.into_body()
}

/// The page at an address, and its stream as a browser opens it that was just given that.
async fn open(app: &App, address: &str) -> (String, BodyDataStream) {
    let page = to_bytes(ask(app, address, &[]).await, 1 << 20).await;
    let page = String::from_utf8(page.unwrap().to_vec()).unwrap();
    let said = |name: &str| {
        let from = page.find(name).unwrap() + name.len();
        &page[from..][..page[from..].find('"').unwrap()]
    };
    let headers = [
        ("datastar-request", "true"),
        ("last-event-id", said(" data-seen=\"")),
        ("askamastar-ticket", said(" data-ticket=\"")),
    ];
    let stream = ask(app, address, &headers).await.into_data_stream();
    (page, stream)
}

async fn next(stream: &mut BodyDataStream) -> String {
    let said = stream.next().await.unwrap().unwrap();
    String::from_utf8(said.to_vec()).unwrap()
}

#[wasm_bindgen_test]
async fn an_open_page_is_sent_what_it_is_told_of() {
    let app = App::default();
    let (page, mut stream) = open(&app, "/").await;
    assert!(page.contains(r#"<p id="count">0</p>"#), "{page}");
    for count in 1..4 {
        app.count.store(count, Relaxed);
        app.topics.changed(["count"]);
        let said = next(&mut stream).await;
        assert!(said.contains(&format!(">{count}</p>")), "{said}");
    }
}

#[wasm_bindgen_test]
async fn an_open_page_is_loaded_again_as_time_passes() {
    let app = App::default();
    let (_, mut stream) = open(&app, "/?ticks=true").await;
    // Nothing is kept between the page and its stream, which begins with what the page is by now.
    next(&mut stream).await;
    for _ in 0..3 {
        let began = Instant::now();
        let said = next(&mut stream).await;
        assert!(said.contains(r#"id="count""#), "{said}");
        let took = began.elapsed();
        assert!(took > PERIOD / 2 && took < PERIOD * 3, "{took:?}");
    }
}
