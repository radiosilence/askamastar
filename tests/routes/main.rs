//! Addresses, forms and views, written and read back through axum's router.

mod actions;
mod addresses;
mod asked_by;
mod back;
mod forms;
mod groups;
mod instead;
mod prerender;
mod submission;
mod under;
mod views;

use askamastar::{RouterExt, get, post};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use axum::response::Response;
use serde::{Deserialize, Serialize};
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

async fn text(response: Response) -> String {
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    String::from_utf8(body.to_vec()).unwrap()
}
