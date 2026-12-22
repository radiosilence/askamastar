//! The figures, the stylesheet and the font, each at an address with what is in it, so a browser asks for one once.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::LazyLock;

use axum::Router;
use axum::extract::Path;
use axum::http::StatusCode;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

struct Asset {
    name: &'static str,
    kind: &'static str,
    body: Vec<u8>,
    version: String,
}

static ASSETS: LazyLock<Vec<Asset>> = LazyLock::new(|| {
    let asset = |name, kind, body: Vec<u8>| {
        let mut hash = DefaultHasher::new();
        body.hash(&mut hash);
        let version = format!("{:016x}", hash.finish());
        Asset {
            name,
            kind,
            body,
            version,
        }
    };
    let font = include_bytes!(concat!(env!("OUT_DIR"), "/dots.ttf"));
    let font = asset("dots.ttf", "font/ttf", font.to_vec());
    let style = include_str!("../assets/style.css");
    let style = style.replace("dots.ttf", &format!("dots.ttf?v={}", font.version));
    let icon = include_bytes!("../assets/icon.svg");
    let mut all = vec![
        asset("style.css", "text/css", style.into_bytes()),
        asset("icon.svg", "image/svg+xml", icon.to_vec()),
        font,
    ];
    all.extend(FIGURES.iter().map(|(path, drawn)| {
        let name = path.trim_start_matches("docs/");
        asset(name, "image/svg+xml", drawn.as_bytes().to_vec())
    }));
    all
});

/// Where a file is, unless there is none of that name.
pub fn find(name: &str) -> Option<String> {
    let asset = ASSETS.iter().find(|asset| asset.name == name)?;
    Some(format!("/assets/{name}?v={}", asset.version))
}

/// Where a file is that a template names.
pub fn url(name: &str) -> String {
    find(name).unwrap_or_else(|| panic!("there is no {name}"))
}

async fn asset(Path(name): Path<String>) -> Response {
    let Some(asset) = ASSETS.iter().find(|asset| asset.name == name) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let headers = [
        (CONTENT_TYPE, asset.kind),
        (CACHE_CONTROL, "public, max-age=31536000, immutable"),
    ];
    (headers, asset.body.as_slice()).into_response()
}

pub fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new().route("/assets/{name}", get(asset))
}
