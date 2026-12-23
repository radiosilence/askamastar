//! What a view is drawn for, and what becomes of one that cannot be.

use std::fmt::{self, Display};
use std::sync::Arc;

use askamastar::{Address, DrawError, Page, RouterExt, View, get, post, view};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::State;
use axum::http::{Request, StatusCode};
use tokio::sync::Barrier;
use tower::ServiceExt as _;

use crate::{Rename, Tab};

#[view("parts/row.html")]
struct Row<T: Display> {
    id: u32,
    text: T,
}

#[view("parts/list.html")]
struct Rows {
    rows: Vec<Row<&'static str>>,
}

/// Something that cannot be written.
struct Unwritten;

impl Display for Unwritten {
    fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
        Err(fmt::Error)
    }
}

#[tokio::test]
async fn a_view_is_markup_in_another_and_as_an_answer() {
    #[get("/rows")]
    struct List;
    #[get("/rows/{id}")]
    struct One {
        id: u32,
    }
    async fn list(_: List) -> Rows {
        let row = |id| Row {
            id,
            text: "<b>&amp;",
        };
        Rows {
            rows: vec![row(1), row(2)],
        }
    }
    async fn one(One { id }: One) -> Result<Row<Unwritten>, StatusCode> {
        let text = Unwritten;
        (id == 1)
            .then_some(Row { id, text })
            .ok_or(StatusCode::NOT_FOUND)
    }
    let app: Router = Router::new().handle(list).handle(one);
    let ask = async |at: &str| {
        let request = Request::get(at).header("datastar-request", "true");
        let request = request.body(Body::empty()).unwrap();
        app.clone().oneshot(request).await.unwrap()
    };
    let response = ask("/rows").await;
    assert_eq!(
        response.headers()["content-type"],
        "text/html; charset=utf-8"
    );
    assert!(!response.headers().contains_key("askamastar-page"));
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    let body = String::from_utf8(body.to_vec()).unwrap();
    let texts: Vec<_> = body.split("<li id=\"row-").skip(1).collect();
    let [first, second] = texts[..] else {
        panic!("{body}");
    };
    for (row, id) in [(first, 1), (second, 2)] {
        assert!(
            row.starts_with(&format!("{id}\">&#60;b&#62;&#38;amp;<form method=\"post\"")),
            "escaped once: {row}"
        );
        assert!(row.contains("data-on:submit"), "in place: {row}");
    }

    assert_eq!(ask("/rows/2").await.status(), StatusCode::NOT_FOUND);
    let failed = ask("/rows/1").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(failed.extensions().get::<DrawError>().is_some());
}

/// Why it could not is for the application, and that it could not is no answer to whoever pressed the button.
#[tokio::test]
async fn an_action_whose_answer_cannot_be_drawn_says_nothing_to_whoever_sent_it() {
    #[post("/rows")]
    struct Add;
    async fn add(_: Add) -> Row<Unwritten> {
        let text = Unwritten;
        Row { id: 1, text }
    }
    let app: Router = Router::new().handle(add);
    let request = Request::post("/rows").header("datastar-request", "true");
    let request = request.body(Body::empty()).unwrap();
    let failed = app.oneshot(request).await.unwrap();
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(failed.extensions().get::<DrawError>().is_some());
}

/// A view whose template fails.
pub struct Broken;

impl View for Broken {
    fn draw(&self) -> askama::Result<String> {
        Err(askama::Error::custom("the password is moss"))
    }
}

#[tokio::test]
async fn why_a_page_could_not_be_drawn_is_for_the_application() {
    #[get("/broken")]
    struct Whatever;
    impl Page for Whatever {
        type Cx = ();
        type View = Broken;
        async fn load(&self, (): &()) -> axum::response::Result<Broken> {
            Ok(Broken)
        }
    }
    let app: Router = Router::new().page::<Whatever>();
    let request = Request::get("/broken").body(Body::empty()).unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let DrawError(why) = response.extensions().get().cloned().unwrap();
    assert!(why.to_string().contains("moss"));
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    assert_eq!(body, "This page could not be drawn.");
}

/// What a `<body>` that is not there would have to send.
#[test]
fn a_form_drawn_outside_a_page_is_an_ordinary_one() {
    let form = Rename::at(7, Tab::Notes).form();
    assert_eq!(form.as_str(), r#" method="post" action="/albums/7/notes""#);
}

/// A page with a part drawn as it is loaded, once each side of a wait that another page's load is polled in.
#[get("/parts/{name}")]
struct Parts {
    name: String,
}

pub struct Drawn(pub String);

impl View for Drawn {
    fn draw(&self) -> askama::Result<String> {
        Ok(self.0.clone())
    }
}

/// What a part would have in it: a link to each of two pages, and a form.
fn drawn() -> String {
    let form = Rename::at(7, Tab::Notes).form();
    format!(
        "<a{}><a{}><form{form}><body{}>",
        Parts::at("a").link(),
        Parts::at("b").link(),
        askamastar::body()
    )
}

/// The same as it is on page `name`, or on none.
fn drawn_on(name: Option<&str>) -> String {
    let link = |to: &str| {
        let current = if name == Some(to) {
            r#" aria-current="page""#
        } else {
            ""
        };
        format!(r#"<a href="/parts/{to}"{current}>"#)
    };
    let in_place = if name.is_some() {
        r#" data-on:submit="document.body.send(el, how => @post(el.getAttribute('action'), how))" data-preserve-attr="aria-busy data-failed""#
    } else {
        ""
    };
    let (a, b) = (link("a"), link("b"));
    format!(r#"{a}{b}<form method="post" action="/albums/7/notes"{in_place}><body>"#)
}

impl Page for Parts {
    type Cx = State<Arc<Barrier>>;
    type View = Drawn;

    async fn load(&self, State(both): &Self::Cx) -> axum::response::Result<Drawn> {
        let before = drawn();
        both.wait().await;
        Ok(Drawn([before, drawn()].join("\n")))
    }
}

#[tokio::test]
async fn a_part_drawn_as_its_page_is_loaded_is_drawn_for_that_page() {
    let app = Router::new().page::<Parts>();
    let app: Router = app.with_state(Arc::new(Barrier::new(2)));
    let load = async |name: &str| {
        let request = Request::get(format!("/parts/{name}")).body(Body::empty());
        let response = app.clone().oneshot(request.unwrap()).await.unwrap();
        let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
        String::from_utf8(body.to_vec()).unwrap()
    };
    // On one thread, so each is waiting while the other draws.
    let pages = tokio::join!(load("a"), load("b"));
    for (page, name) in [(pages.0, "a"), (pages.1, "b")] {
        let part = drawn_on(Some(name));
        assert_eq!(page, format!("{part}\n{part}"), "{name}");
    }
    assert_eq!(drawn(), drawn_on(None), "nothing is left of either");
}

#[tokio::test]
async fn a_part_a_handler_draws_is_drawn_for_the_page_that_asked() {
    #[get("/part")]
    struct Part;
    #[post("/part")]
    struct Act;
    async fn part(_: Part) -> String {
        tokio::task::yield_now().await;
        drawn()
    }
    async fn act(_: Act) -> String {
        drawn()
    }
    let app: Router = Router::new().handle(part).handle(act);
    for method in ["GET", "POST"] {
        for (in_place, from, on) in [
            (true, Some("/parts/b"), drawn_on(Some("b"))),
            (true, Some("/parts/c"), drawn_on(Some("c"))),
            (true, None, drawn_on(Some(""))),
            (false, Some("/parts/b"), drawn_on(None)),
        ] {
            let mut request = Request::builder().method(method).uri("/part");
            if in_place {
                request = request.header("datastar-request", "true");
            }
            if let Some(from) = from {
                request = request.header("referer", format!("https://example.org{from}"));
            }
            let request = request.body(Body::empty()).unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
            assert_eq!(body, on, "{method} from {from:?}, in place: {in_place}");
        }
    }
}
