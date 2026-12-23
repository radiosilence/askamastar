//! Addresses and forms, written and read back through axum's router.

use std::fmt::{self, Display};
use std::sync::Arc;

use askamastar::{
    Address, Back, Changes, DrawError, Page, RouterExt, View, afresh, get, instead, post, said,
    view,
};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::State;
use axum::http::{Request, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use serde::{Deserialize, Serialize};
use tokio::sync::Barrier;
use tower::ServiceExt as _;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Tab {
    #[default]
    Tracks,
    Notes,
}

#[get("/artists/{artist}/albums/{id}")]
#[derive(Debug, PartialEq)]
struct Album {
    // In another order than the path's, which is the one `at` goes by.
    id: u32,
    tab: Tab,
    #[default(1)]
    page: u32,
    tags: Vec<String>,
    near: Option<u32>,
    artist: String,
}

async fn album(album: Album) -> String {
    format!("{album:?}")
}

#[post("/albums/{id}/{tab}")]
struct Rename {
    id: u32,
    tab: Tab,
    title: String,
    #[default(false)]
    quiet: bool,
}

async fn rename(
    Rename {
        id,
        tab,
        title,
        quiet,
    }: Rename,
) -> String {
    format!("{id} {tab:?} {title} {quiet}")
}

async fn answer(request: Request<Body>) -> (StatusCode, String) {
    let app: Router = Router::new().handle(album).handle(rename);
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

async fn at(address: &str) -> (StatusCode, String) {
    answer(Request::get(address).body(Body::empty()).unwrap()).await
}

async fn send(address: &str, form: &'static str) -> (StatusCode, String) {
    let request =
        Request::post(address).header("content-type", "application/x-www-form-urlencoded");
    answer(request.body(form.into()).unwrap()).await
}

#[tokio::test]
async fn an_address_is_read_back_as_it_was_written() {
    let hostile = r#"a/b?c=d&e#f"g'h <i> %2F +é"#;
    let album = Album::at(hostile, 7)
        .tab(Tab::Notes)
        .page(3)
        .tags(vec![hostile.to_owned(), String::new()])
        .near(Some(&9));
    let address = album.to_string();
    assert!(
        address
            .bytes()
            .all(|b| b.is_ascii_graphic() && !b"\"'<>#".contains(&b)),
        "nothing in it needs escaping but `&`: {address}"
    );
    assert_eq!(at(&address).await, (StatusCode::OK, format!("{album:?}")));
}

#[tokio::test]
async fn an_address_leaves_out_what_is_already_so() {
    let album = Album::at("a", 7);
    assert_eq!(album.to_string(), "/artists/a/albums/7");
    assert_eq!(album.page(2).page(1).to_string(), "/artists/a/albums/7");
    assert_eq!(
        album.page(2).tab(Tab::Notes).to_string(),
        "/artists/a/albums/7?tab=notes&page=2"
    );
}

#[tokio::test]
async fn a_search_that_does_not_parse_costs_only_itself() {
    let (status, read) = at("/artists/a/albums/7?page=two&tab=notes&near=&utm=x&tags=b").await;
    assert_eq!(status, StatusCode::OK);
    let expected = Album::at("a", 7).tab(Tab::Notes).tags(vec!["b".to_owned()]);
    assert_eq!(read, format!("{expected:?}"));
}

#[tokio::test]
async fn the_path_says_what_its_parameters_are() {
    let (_, read) = at("/artists/a/albums/7?id=8&artist=b").await;
    assert_eq!(read, format!("{:?}", Album::at("a", 7)));
    assert_eq!(at("/artists/a/albums/seven").await.0, StatusCode::NOT_FOUND);
}

/// A browser resolves dot segments, encoded or not, and reads `//` as the start of a host, so a name that is one of
/// them would post to another route.
#[tokio::test]
async fn a_name_no_path_can_hold_leads_nowhere() {
    for name in ["", ".", ".."] {
        let address = Album::at(name, 7).to_string();
        assert_eq!(address, "/artists/%00/albums/7");
        assert_eq!(at(&address).await.0, StatusCode::NOT_FOUND);
    }
}

#[tokio::test]
async fn a_form_says_everything_or_is_refused() {
    let action = Rename::at(7, Tab::Notes).to_string();
    assert_eq!(action, "/albums/7/notes");
    let answered = |text: &str| (StatusCode::OK, text.to_owned());
    assert_eq!(
        send(&action, "title=a+b&quiet=true").await,
        answered("7 Notes a b true")
    );
    assert_eq!(
        send(&action, "title=a&id=8").await,
        answered("7 Notes a false")
    );
    for wrong in ["", "quiet=true", "title=a&quiet=perhaps"] {
        let (status, why) = send(&action, wrong).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{wrong}: {why}");
    }
    assert_eq!(
        send("/albums/7/covers", "title=a").await.0,
        StatusCode::NOT_FOUND
    );
}

#[get("/albums/{id}/{tab}")]
struct Shown {
    id: u32,
    tab: Tab,
}

#[tokio::test]
async fn a_page_and_an_action_can_be_at_one_path() {
    async fn shown(Shown { id, tab }: Shown) -> String {
        format!("{id} {tab:?}")
    }
    let app: Router = Router::new().handle(shown).handle(rename);
    let path = Shown::at(7, Tab::Notes).to_string();
    assert_eq!(path, Rename::at(7, Tab::Notes).to_string());
    let get = Request::get(&path).body(Body::empty()).unwrap();
    let post = Request::post(&path)
        .header("content-type", "application/x-www-form-urlencoded")
        .body("title=a".into())
        .unwrap();
    for (request, expected) in [(get, "7 Notes"), (post, "7 Notes a false")] {
        let response = app.clone().oneshot(request).await.unwrap();
        let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
        assert_eq!(body, expected);
    }
}

#[tokio::test]
async fn back_is_to_a_page_of_this_site_or_to_the_other() {
    #[get("/albums")]
    struct List {
        q: String,
    }
    #[post("/star")]
    struct Star;
    async fn star(back: Back, _: Star) -> Redirect {
        back.or(&List::at().q("other"))
    }
    let app: Router = Router::new().handle(star);
    for (from, to) in [
        (Some("https://example.org/albums?q=a+b"), "/albums?q=a+b"),
        (Some("https://example.org"), "/"),
        (
            Some("https://example.org//evil.example/"),
            "/albums?q=other",
        ),
        (
            Some("https://example.org/\\evil.example/"),
            "/albums?q=other",
        ),
        (Some("about:blank"), "/albums?q=other"),
        (None, "/albums?q=other"),
    ] {
        let mut request = Request::post("/star");
        if let Some(from) = from {
            request = request.header("referer", from);
        }
        let request = request.body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.headers()["location"], to, "{from:?}");
    }
}

#[tokio::test]
async fn back_by_itself_leaves_the_person_where_they_are() {
    #[post("/star")]
    struct Star;
    async fn star(back: Back, _: Star) -> Back {
        back
    }
    let app: Router = Router::new().handle(star);
    let ask = async |from: Option<&str>, in_place: bool| {
        let mut request = Request::post("/star");
        if let Some(from) = from {
            request = request.header("referer", from);
        }
        if in_place {
            request = request.header("datastar-request", "true");
        }
        let request = request.body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let to = parts.headers.get("location").cloned();
        let body = to_bytes(body, 1 << 20).await.unwrap();
        (parts.status.as_u16(), to, body)
    };
    let from = Some("https://example.org/albums?q=a+b");
    let (status, to, _) = ask(from, false).await;
    assert_eq!(
        (status, to.unwrap()),
        (303, "/albums?q=a+b".parse().unwrap())
    );
    let (status, _, body) = ask(from, true).await;
    assert_eq!(status, 200);
    assert_eq!(body, "event: datastar-go\ndata: to /albums?q=a+b\n\n");
    for in_place in [false, true] {
        for unknown in [None, Some("https://example.org//evil.example/")] {
            let (status, to, body) = ask(unknown, in_place).await;
            assert_eq!((status, to), (204, None), "{unknown:?} {in_place}");
            assert!(body.is_empty());
        }
    }
}

#[tokio::test]
async fn an_action_reads_the_page_it_was_asked_for_on() {
    #[post("/delete")]
    struct Delete;
    async fn delete(back: Back, _: Delete) -> String {
        format!("{:?}", back.at::<Album>())
    }
    let app: Router = Router::new().handle(delete);
    let from = |at: &str| {
        let request =
            Request::post("/delete").header("referer", format!("https://example.org{at}"));
        let app = app.clone();
        async move {
            let response = app.oneshot(request.body(Body::empty()).unwrap()).await;
            let body = to_bytes(response.unwrap().into_body(), 1 << 20).await;
            String::from_utf8(body.unwrap().to_vec()).unwrap()
        }
    };
    // Each page says the same of itself.
    let album = Album::at("AC/DC & co", 7).tab(Tab::Notes).near(Some(3));
    for address in [
        album.to_string(),
        "/artists/a%20b/albums/7?page=nonsense&tags=x&tags=y&other=1".into(),
    ] {
        let (status, page) = at(&address).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(from(&address).await, format!("Some({page})"), "{address}");
    }
    for elsewhere in [
        "/",
        "/artists/a/albums",
        "/artists/a/albums/7/edit",
        "/artists/a/albums/seven",
        "/artists//albums/7",
        "/artists/a/records/7",
    ] {
        assert_eq!(from(elsewhere).await, "None", "{elsewhere}");
    }
}

#[tokio::test]
async fn an_answer_in_place_keeps_its_cookies_and_can_lead_off_the_site() {
    #[post("/checkout")]
    struct Checkout;
    async fn checkout(_: Checkout) -> impl IntoResponse {
        let to = Redirect::to("https://pay.example/7?a=b");
        ([("set-cookie", "order=7")], to)
    }
    let app: Router = Router::new().handle(checkout);
    let request = Request::post("/checkout").header("datastar-request", "true");
    let request = request.body(Body::empty()).unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.headers()["set-cookie"], "order=7");
    assert!(!response.headers().contains_key("location"));
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    assert_eq!(
        body,
        "event: datastar-go\ndata: to https://pay.example/7?a=b\ndata: afresh true\n\n"
    );
}

#[tokio::test]
async fn an_answer_in_place_leads_wherever_a_browser_would_go() {
    #[post("/tag/{status}")]
    struct Tag {
        status: u16,
    }
    async fn tag(Tag { status }: Tag) -> impl IntoResponse {
        let status = StatusCode::from_u16(status).unwrap();
        let to = axum::http::HeaderValue::from_bytes("/tags/café".as_bytes());
        (status, [("location", to.unwrap())])
    }
    let app: Router = Router::new().handle(tag);
    for (status, answered) in [(301, 200), (302, 200), (303, 200), (307, 307), (308, 308)] {
        let request = Request::post(format!("/tag/{status}")).header("datastar-request", "true");
        let request = request.body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status().as_u16(), answered);
        if answered == 200 {
            let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
            assert_eq!(
                body,
                "event: datastar-go\ndata: to /tags/café\n\n".as_bytes()
            );
        }
    }
}

#[tokio::test]
async fn an_error_in_place_says_what_the_handler_said() {
    #[post("/fail/{how}")]
    struct Fail {
        how: String,
        n: u8,
    }
    async fn fail(Fail { how, n }: Fail) -> axum::response::Response {
        assert_eq!(n, 1);
        let long = "a".repeat(5000);
        match how.as_str() {
            "words" => (
                StatusCode::CONFLICT,
                [("set-cookie", "a=b")],
                "One.\r\n\nTwo.",
            )
                .into_response(),
            "server" => (StatusCode::INTERNAL_SERVER_ERROR, "Try later.").into_response(),
            "html" => (StatusCode::CONFLICT, axum::response::Html("<p>No.")).into_response(),
            "blank" => (StatusCode::CONFLICT, " \n").into_response(),
            "long" => (StatusCode::CONFLICT, long).into_response(),
            "fine" => "Done.".into_response(),
            _ => StatusCode::CONFLICT.into_response(),
        }
    }
    let app: Router = Router::new().handle(fail);
    let ask = async |how: &str, form: &'static str, in_place: bool| {
        let mut request = Request::post(format!("/fail/{how}"))
            .header("content-type", "application/x-www-form-urlencoded");
        if in_place {
            request = request.header("datastar-request", "true");
        }
        let request = request.body(Body::from(form)).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let body = to_bytes(body, 1 << 20).await.unwrap();
        let body = String::from_utf8(body.to_vec()).unwrap();
        (parts.status.as_u16(), parts.headers, body)
    };
    let (status, headers, body) = ask("words", "n=1", true).await;
    assert_eq!(
        (status, &headers["set-cookie"]),
        (200, &"a=b".parse().unwrap())
    );
    assert_eq!(headers["content-type"], "text/event-stream");
    assert_eq!(
        body,
        "event: datastar-failed\ndata: status 409\ndata: text One.\ndata: text \ndata: text Two.\n\n"
    );
    let (_, _, body) = ask("server", "n=1", true).await;
    assert_eq!(
        body,
        "event: datastar-failed\ndata: status 500\ndata: text Try later.\n\n"
    );
    for how in ["html", "blank", "long", "none"] {
        assert_eq!(ask(how, "n=1", true).await.0, 409, "{how}");
    }
    assert_eq!(ask("fine", "n=1", true).await.2, "Done.");
    // What the route says of a form it cannot read is for whoever wrote the form.
    assert_eq!(ask("words", "n=many", true).await.0, 422);
    let (status, _, body) = ask("words", "n=1", false).await;
    assert_eq!((status, body.as_str()), (409, "One.\r\n\nTwo."));
}

#[tokio::test]
async fn an_action_in_place_says_what_it_did_with_its_answer() {
    #[post("/ban/{how}")]
    struct Ban {
        how: String,
    }
    async fn ban(Ban { how }: Ban) -> impl IntoResponse {
        let to = || Redirect::to("/users");
        let words = match how.as_str() {
            "lines" => "One.\r\n\nTwo.\rdata: to /".to_owned(),
            "blank" | "blank-to" => " \r\n".to_owned(),
            "most" => "a".repeat(4096),
            "over" | "over-to" => "a".repeat(4097),
            _ => "Banned <b>".to_owned(),
        };
        let answer = match how.as_str() {
            "to" | "over-to" | "blank-to" => to().into_response(),
            "afresh" => afresh(to()),
            "again" => Redirect::temporary("/users").into_response(),
            "empty" => ().into_response(),
            "body" => "Done.".into_response(),
            "error" => StatusCode::CONFLICT.into_response(),
            "words" => (StatusCode::CONFLICT, "No.").into_response(),
            _ => (StatusCode::NO_CONTENT, [("set-cookie", "a=b")]).into_response(),
        };
        (said(words), answer)
    }
    let app: Router = Router::new().handle(ban);
    let ask = async |how: &str, in_place: bool| {
        let mut request = Request::post(format!("/ban/{how}"));
        if in_place {
            request = request.header("datastar-request", "true");
        }
        let request = request.body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let body = to_bytes(body, 1 << 20).await.unwrap();
        let body = String::from_utf8(body.to_vec()).unwrap();
        (parts.status.as_u16(), parts.headers, body)
    };

    let most = format!("event: datastar-said\ndata: text {}\n\n", "a".repeat(4096));
    for (how, event) in [
        (
            "to",
            "event: datastar-go\ndata: to /users\ndata: text Banned <b>\n\n",
        ),
        (
            "afresh",
            "event: datastar-go\ndata: to /users\ndata: afresh true\ndata: text Banned <b>\n\n",
        ),
        ("over-to", "event: datastar-go\ndata: to /users\n\n"),
        ("blank-to", "event: datastar-go\ndata: to /users\n\n"),
        ("nowhere", "event: datastar-said\ndata: text Banned <b>\n\n"),
        ("empty", "event: datastar-said\ndata: text Banned <b>\n\n"),
        (
            "lines",
            "event: datastar-said\ndata: text One.\ndata: text \ndata: text Two.\ndata: text data: to /\n\n",
        ),
        ("most", &most),
        (
            "words",
            "event: datastar-failed\ndata: status 409\ndata: text No.\n\n",
        ),
    ] {
        let (status, headers, body) = ask(how, true).await;
        assert_eq!((status, body.as_str()), (200, event), "{how}");
        assert_eq!(headers["content-type"], "text/event-stream", "{how}");
        assert!(!headers.contains_key("location"), "{how}");
    }
    let (_, headers, _) = ask("nowhere", true).await;
    assert_eq!(headers["set-cookie"], "a=b");

    // Any other answer is as it was.
    for (how, answered, said) in [
        ("over", 204, ""),
        ("blank", 204, ""),
        ("again", 307, ""),
        ("body", 200, "Done."),
        ("error", 409, ""),
    ] {
        let (status, headers, body) = ask(how, true).await;
        assert_eq!((status, body.as_str()), (answered, said), "{how}");
        assert_eq!(headers.contains_key("location"), how == "again", "{how}");
    }

    // So is one the browser asked for itself, and nothing in it has the words.
    for (how, answered) in [("to", 303), ("nowhere", 204)] {
        let (status, headers, body) = ask(how, false).await;
        assert_eq!((status, body.as_str()), (answered, ""), "{how}");
        let mut values = headers.values().map(|value| value.to_str().unwrap());
        assert!(!values.any(|value| value.contains("Banned")), "{how}");
    }
}

/// Each of these is a name the generated code might have used for itself.
#[test]
fn a_route_can_have_fields_and_types_of_any_name() {
    #[derive(Serialize, Deserialize)]
    struct Path(String);
    #[derive(Serialize, Deserialize, Clone)]
    struct S(String);

    #[expect(dead_code, reason = "nothing handles it")]
    #[post("/files/{path}/{request}/rename")]
    struct Move {
        path: Path,
        request: S,
        name: String,
    }
    #[get("/files/{path}/{parts}")]
    struct File {
        path: S,
        parts: String,
        f: String,
    }
    let to = Move::at(Path("a b".into()), S("c".into()));
    assert_eq!(to.to_string(), "/files/a%20b/c/rename");
    let file = File::at(S("a".into()), "b").f("c");
    assert_eq!(file.to_string(), "/files/a/b?f=c");
}

/// A view whose template fails.
struct Broken;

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
            std::future::ready(Ok(Broken)).await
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

struct Drawn(String);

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

/// A live page of a job, for some of which there is something else to draw.
#[get("/jobs/{name}")]
struct Job {
    name: String,
}

/// What is said of a job that is not there, with a link to it and a form.
struct NoJob;

impl View for NoJob {
    fn draw(&self) -> askama::Result<String> {
        let body = askamastar::body();
        let form = Rename::at(7, Tab::Notes).form();
        let link = Job::at("gone").link();
        Ok(format!(
            "<body{body}><a{link}></a><form{form}></form></body>"
        ))
    }
}

/// An error of the application's own.
struct Forgotten;

impl IntoResponse for Forgotten {
    fn into_response(self) -> Response {
        instead(StatusCode::GONE, NoJob).into_response()
    }
}

impl Page for Job {
    type Cx = ();
    type View = Drawn;

    async fn load(&self, (): &()) -> axum::response::Result<Drawn> {
        tokio::task::yield_now().await;
        match self.name.as_str() {
            "gone" => Err(instead(StatusCode::NOT_FOUND, NoJob).into()),
            "forgotten" => Err(Forgotten.into()),
            "broken" => Err(instead(StatusCode::NOT_FOUND, Broken).into()),
            "bare" => Err(StatusCode::NOT_FOUND.into()),
            _ => Ok(Drawn("a job".into())),
        }
    }

    fn changes(&self, (): &()) -> Option<Changes> {
        Some(Box::pin(futures_util::stream::pending()))
    }
}

/// Asks for `at` in place from the page of the job that is gone, or as a browser does.
async fn ask(app: &Router, at: &str, in_place: bool) -> Response {
    let mut request = Request::get(at);
    if in_place {
        request = request
            .header("datastar-request", "true")
            .header("referer", "https://example.org/jobs/gone");
    }
    let request = request.body(Body::empty()).unwrap();
    app.clone().oneshot(request).await.unwrap()
}

async fn text(response: Response) -> String {
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    String::from_utf8(body.to_vec()).unwrap()
}

#[tokio::test]
async fn a_page_drawn_instead_is_a_page_at_the_address_that_was_asked_for() {
    let app: Router = Router::new().page::<Job>();
    for in_place in [false, true] {
        for (name, status) in [("gone", 404), ("forgotten", 410)] {
            let response = ask(&app, &format!("/jobs/{name}"), in_place).await;
            assert_eq!(response.status(), status);
            assert_eq!(response.headers()["askamastar-page"], "");
            let kind = &response.headers()["content-type"];
            assert_eq!(kind, "text/html; charset=utf-8");

            let page = text(response).await;
            let at = format!(r#"<body data-at="/jobs/{name}" data-seen=""#);
            let seen = page.strip_prefix(&at).expect(&page);
            assert!(!seen.starts_with('"'), "it has its version: {page}");
            for live in ["data-live", "data-reopen-url"] {
                assert!(!page.contains(live), "there is nothing to follow: {page}");
            }
            let is_here = page.contains(r#"<a href="/jobs/gone" aria-current="page">"#);
            assert_eq!(is_here, name == "gone", "{page}");
            assert!(
                page.contains("<form method=\"post\" action=\"/albums/7/notes\" data-on:submit")
            );
        }
        let bare = ask(&app, "/jobs/bare", in_place).await;
        assert_eq!(bare.status(), StatusCode::NOT_FOUND);
        assert!(!bare.headers().contains_key("askamastar-page"));
    }
}

/// A stream is of changes to the page that asked, so the page drawn instead is not sent in one: the browser is sent to it.
#[tokio::test]
async fn what_follows_a_page_that_is_gone_is_sent_to_its_address() {
    let app: Router = Router::new().page::<Job>();
    for name in ["gone", "forgotten"] {
        let request = Request::get(format!("/jobs/{name}"))
            .header("datastar-request", "true")
            .header("last-event-id", "an earlier version");
        let request = request.body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "text/event-stream");
        assert!(!response.headers().contains_key("askamastar-page"));
        let sent = text(response).await;
        assert!(
            sent.contains(&format!(r#"data-go="/jobs/{name}""#)),
            "{sent}"
        );
        assert!(!sent.contains("<body"), "{sent}");
    }
}

#[tokio::test]
async fn a_view_is_only_a_page_instead_of_one() {
    #[get("/part")]
    struct Part;
    async fn part(_: Part) -> impl IntoResponse {
        instead(StatusCode::NOT_FOUND, NoJob)
    }
    let app: Router = Router::new()
        .handle(part)
        .fallback(async || instead(StatusCode::NOT_FOUND, NoJob));
    for (at, in_place, is_on_the_page) in [
        ("/part", false, false),
        ("/part", true, true),
        ("/nowhere", false, false),
        ("/nowhere", true, false),
    ] {
        let response = ask(&app, at, in_place).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert!(!response.headers().contains_key("askamastar-page"));
        let part = text(response).await;
        assert!(part.starts_with("<body>"), "{part}");
        for mark in ["aria-current", "data-on:submit"] {
            assert_eq!(part.contains(mark), is_on_the_page, "{at}: {part}");
        }
    }
}

#[tokio::test]
async fn a_page_instead_of_another_that_cannot_be_drawn_is_an_error_like_any() {
    let app: Router = Router::new()
        .page::<Job>()
        .fallback(async || instead(StatusCode::NOT_FOUND, Broken));
    for at in ["/jobs/broken", "/nowhere"] {
        let response = ask(&app, at, false).await;
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR, "{at}");
        assert!(!response.headers().contains_key("askamastar-page"));
        assert!(response.extensions().get::<DrawError>().is_some());
        assert_eq!(text(response).await, "This page could not be drawn.");
    }
}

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

#[tokio::test]
async fn another_sites_form_is_refused() {
    let post = |headers: &[(&str, &str)]| {
        let mut request = Request::post("/albums/7/notes")
            .header("content-type", "application/x-www-form-urlencoded")
            .header("host", "here.example");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        answer(request.body("title=a".into()).unwrap())
    };
    for own in [
        &[][..],
        &[("sec-fetch-site", "same-origin")],
        &[("sec-fetch-site", "none")],
        &[("origin", "https://here.example")],
    ] {
        assert_eq!(post(own).await.0, StatusCode::OK, "{own:?}");
    }
    // As HTTP/2 has it, with no `Host`.
    let http2 = Request::post("https://here.example/albums/7/notes")
        .header("content-type", "application/x-www-form-urlencoded")
        .header("origin", "https://here.example");
    assert_eq!(
        answer(http2.body("title=a".into()).unwrap()).await.0,
        StatusCode::OK
    );
    for other in [
        &[("sec-fetch-site", "cross-site")][..],
        &[("sec-fetch-site", "same-site")],
        &[
            ("sec-fetch-site", "cross-site"),
            ("origin", "https://here.example"),
        ],
        &[("origin", "https://there.example")],
        &[("origin", "null")],
    ] {
        assert_eq!(post(other).await.0, StatusCode::FORBIDDEN, "{other:?}");
    }
}
