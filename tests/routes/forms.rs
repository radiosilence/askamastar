//! What an action reads from its form.

use std::sync::atomic::{AtomicUsize, Ordering};

use askamastar::{RouterExt, post};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use serde::{Deserialize, Deserializer, Serialize};
use tower::ServiceExt as _;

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

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Person {
    Nell,
    Idris,
}

#[post("/assign")]
#[derive(Debug, PartialEq)]
#[allow(clippy::option_option)]
struct Assign {
    who: Option<Person>,
    also: Option<Vec<Person>>,
    hours: Option<u32>,
    note: Option<String>,
    twice: Option<Option<Person>>,
}

const NOTHING: Assign = Assign {
    who: None,
    also: None,
    hours: None,
    note: None,
    twice: None,
};

async fn assign(all: Assign) -> String {
    format!("{all:?}")
}

/// `<option value="">` is how a form says that nobody was chosen.
#[tokio::test]
async fn a_field_that_is_left_empty_is_none() {
    let app: Router = Router::new().handle(assign);
    for (form, said) in [
        ("", NOTHING),
        (
            "who=&also=&hours=&note=",
            Assign {
                note: Some(String::new()),
                ..NOTHING
            },
        ),
        (
            "who=nell&also=&also=nell&also=idris&hours=2&note=a&twice=idris",
            Assign {
                who: Some(Person::Nell),
                also: Some(vec![Person::Nell, Person::Idris]),
                hours: Some(2),
                note: Some("a".to_owned()),
                twice: Some(Some(Person::Idris)),
            },
        ),
    ] {
        let answer = send(&app, "/assign", form).await;
        assert_eq!(answer, (StatusCode::OK, format!("{said:?}")), "{form}");
    }
    // Something else is not what was meant, and neither is an empty one that is there to be told from none.
    for form in ["who=bob", "twice="] {
        let (status, said) = send(&app, "/assign", form).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    }
}

/// Whoever sends a form chooses how often it says a field, and that is not how often it is read.
#[tokio::test]
async fn a_form_that_repeats_itself_is_read_no_more_often() {
    static READ: AtomicUsize = AtomicUsize::new(0);
    fn counted<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
        READ.fetch_add(1, Ordering::Relaxed);
        String::deserialize(from)
    }
    #[post("/count")]
    struct Count {
        #[serde(deserialize_with = "counted")]
        name: String,
        who: Option<Person>,
        hours: Option<u32>,
    }
    async fn count(Count { name, who, hours }: Count) -> String {
        format!("{name} {who:?} {hours:?}")
    }
    let app: Router = Router::new().handle(count);
    let form = format!("name=a&{}hours=many", "who=&".repeat(100_000));
    let (status, said) = send(&app, "/count", &form).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    // As it is, for each of the two that may be left empty, and without what is no value.
    assert_eq!(READ.load(Ordering::Relaxed), 4);
}

/// What a form says is no matter to who reads the same struct from something else.
#[test]
fn an_action_is_read_from_json_as_any_struct_is() {
    let read = |json| serde_json::from_str::<Assign>(json).unwrap();
    assert_eq!(read(r#"{"who": null, "hours": null}"#), NOTHING);
    let said = Assign {
        who: Some(Person::Nell),
        hours: Some(2),
        ..NOTHING
    };
    assert_eq!(read(r#"{"who": "nell", "hours": 2}"#), said);
}

/// Of a field, by `#[default(…)]` or by serde, or of all of them.
#[tokio::test]
async fn a_default_is_for_what_is_left_out() {
    #[post("/one")]
    struct One {
        #[default(Some(3))]
        hours: Option<u32>,
        #[serde(default = "first")]
        files: Vec<u32>,
    }
    #[post("/all")]
    #[serde(default)]
    struct All {
        who: Option<Person>,
        files: Vec<u32>,
    }
    impl Default for All {
        fn default() -> Self {
            let who = Some(Person::Nell);
            Self {
                who,
                files: first(),
            }
        }
    }
    fn first() -> Vec<u32> {
        vec![1]
    }
    let app: Router = Router::new()
        .handle(async |One { hours, files }: One| format!("{hours:?} {files:?}"))
        .handle(async |All { who, files }: All| format!("{who:?} {files:?}"));
    for (action, form, said) in [
        ("/one", "", "Some(3) [1]"),
        ("/one", "hours=&files=2", "None [2]"),
        ("/all", "", "Some(Nell) [1]"),
        ("/all", "files=2&who=idris", "Some(Idris) [2]"),
    ] {
        let answer = send(&app, action, form).await;
        assert_eq!(answer, (StatusCode::OK, said.to_owned()), "{form}");
    }
    // Whoever chose nobody did not ask for the default.
    let (status, said) = send(&app, "/all", "who=").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
}

#[tokio::test]
async fn a_box_is_true_as_it_is_ticked_and_false_as_it_is_not() {
    #[post("/settings")]
    struct Settings {
        loud: bool,
        #[default(true)]
        kept: bool,
        name: String,
    }
    async fn set(Settings { loud, kept, name }: Settings) -> String {
        format!("{loud} {kept} {name}")
    }
    let app: Router = Router::new().handle(set);
    for (form, said) in [
        ("name=on", "false true on"),
        ("name=a&loud=on&kept=false", "true false a"),
        ("name=a&loud=true", "true true a"),
    ] {
        let answer = send(&app, "/settings", form).await;
        assert_eq!(answer, (StatusCode::OK, said.to_owned()), "{form}");
    }
    let (status, _) = send(&app, "/settings", "name=a&loud=perhaps").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}
