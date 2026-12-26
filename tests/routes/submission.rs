//! Which submission of a form a request is.

use askamastar::{RouterExt as _, Submission, post};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::Request;
use tower::ServiceExt as _;

#[post("/do")]
struct Do;

#[tokio::test]
async fn a_submission_is_what_the_page_says_and_nothing_else_that_is_sent() {
    async fn done(submission: Submission, _: Do) -> String {
        submission.id().unwrap_or("none").to_owned()
    }
    let app: Router = Router::new().handle(done);
    let id = "00112233445566778899aabbccddeeff";
    for (says, is) in [
        (Some(id), id),
        (None, "none"),
        (Some(""), "none"),
        (Some("1"), "none"),
        (Some("00112233445566778899aabbccddeefg"), "none"),
        (Some("00112233445566778899aabbccddeeff00"), "none"),
    ] {
        let mut request = Request::post("/do");
        if let Some(says) = says {
            request = request.header("askamastar-submission", says);
        }
        let request = request.body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let body = to_bytes(response.into_body(), 1 << 10).await.unwrap();
        assert_eq!(body, is, "{says:?}");
    }
}
