//! What an action that is sent in place is answered with, and whose it may be.

use askamastar::{RouterExt, afresh, post, said};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use axum::response::{IntoResponse, Redirect};
use tower::ServiceExt as _;

use crate::answer;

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

async fn send(app: &Router, action: &str, form: &str) -> (StatusCode, String) {
    let request = Request::post(action)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(form.to_owned()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

/// A form sends nothing for a box that is not ticked, so nothing at all is what it says when none of them is.
#[tokio::test]
async fn a_form_with_nothing_ticked_has_an_empty_list() {
    #[post("/download")]
    struct Download {
        from: String,
        files: Vec<u32>,
    }
    async fn download(Download { from, files }: Download) -> String {
        format!("{from} {files:?}")
    }
    let app: Router = Router::new().handle(download);
    for (form, status, said) in [
        ("from=a&files=1&files=2", StatusCode::OK, "a [1, 2]"),
        ("from=a", StatusCode::OK, "a []"),
        (
            "files=1",
            StatusCode::UNPROCESSABLE_ENTITY,
            "missing field `from`",
        ),
    ] {
        let answer = send(&app, "/download", form).await;
        assert_eq!(answer, (status, said.to_owned()), "{form}");
    }
}

#[tokio::test]
async fn a_field_may_have_a_default_of_its_own() {
    fn first() -> Vec<u32> {
        vec![1]
    }
    #[post("/download")]
    struct Download {
        #[serde(default = "first")]
        files: Vec<u32>,
        #[serde(default)]
        after: Option<u32>,
    }
    async fn download(Download { files, after }: Download) -> String {
        format!("{files:?} {after:?}")
    }
    let app: Router = Router::new().handle(download);
    for (form, said) in [("", "[1] None"), ("files=2&after=", "[2] None")] {
        let answer = send(&app, "/download", form).await;
        assert_eq!(answer, (StatusCode::OK, said.to_owned()), "{form}");
    }
}

/// `<option value="">` is how a form says that nobody was chosen, and a number that was not filled in is empty too.
#[tokio::test]
async fn a_field_that_is_left_empty_is_none() {
    #[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum Person {
        Nell,
    }
    #[post("/assign")]
    struct Assign {
        who: Option<Person>,
        hours: Option<u32>,
        note: Option<String>,
        #[default(Some(3))]
        after: Option<u32>,
        title: String,
    }
    async fn assign(all: Assign) -> String {
        let Assign {
            who,
            hours,
            note,
            after,
            title,
        } = all;
        format!("{who:?} {hours:?} {note:?} {after:?} {title:?}")
    }
    let app: Router = Router::new().handle(assign);
    for (form, said) in [
        (
            "who=nell&hours=2&note=a&after=1&title=b",
            r#"Some(Nell) Some(2) Some("a") Some(1) "b""#,
        ),
        (
            "who=&hours=&note=&after=&title=",
            r#"None None Some("") None """#,
        ),
        ("title=b", r#"None None None Some(3) "b""#),
    ] {
        let answer = send(&app, "/assign", form).await;
        assert_eq!(answer, (StatusCode::OK, said.to_owned()), "{form}");
    }
    let (status, said) = send(&app, "/assign", "who=bob&title=b").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(said.contains("bob"), "{said}");
}
