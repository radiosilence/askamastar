//! The figures, the pictures of the kitchen, the stylesheet, the script and the font, each at an address with what is in it, so a browser asks for one once.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::LazyLock;

use axum::Router;
use axum::extract::Path;
use axum::http::StatusCode;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

use crate::brand::BRAND;

include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

struct Asset {
    name: &'static str,
    kind: &'static str,
    body: Vec<u8>,
    version: String,
}

impl Asset {
    fn new(name: &'static str, kind: &'static str, body: impl Into<Vec<u8>>) -> Self {
        let body = body.into();
        let mut hash = DefaultHasher::new();
        body.hash(&mut hash);
        Self {
            name,
            kind,
            body,
            version: format!("{:016x}", hash.finish()),
        }
    }
}

static ASSETS: LazyLock<Vec<Asset>> = LazyLock::new(|| {
    let font = include_bytes!(concat!(env!("OUT_DIR"), "/dots.ttf"));
    let mut all = vec![Asset::new("dots.ttf", "font/ttf", *font)];
    let own = |name| BRAND.pictures.iter().any(|(own, _)| *own == name);
    let pictures = SCENE.iter().filter(|(name, _)| !own(*name));
    let pictures = pictures.chain(BRAND.pictures);
    all.extend(pictures.map(|(name, picture)| Asset::new(name, "image/webp", *picture)));
    // The stylesheet has these at the addresses that they are given here.
    let mut style = include_str!("../assets/style.css").to_owned() + BRAND.style;
    for Asset { name, version, .. } in &all {
        style = style.replace(&format!("url({name})"), &format!("url({name}?v={version})"));
    }
    let script = include_str!("../assets/sent.js");
    all.extend([
        Asset::new("style.css", "text/css", style),
        Asset::new("sent.js", "text/javascript", script),
        Asset::new("icon.svg", "image/svg+xml", BRAND.icon),
        Asset::new("card.jpg", "image/jpeg", BRAND.card),
    ]);
    all.extend(FIGURES.iter().map(|(path, svg)| {
        let name = path.trim_start_matches("docs/");
        Asset::new(name, "image/svg+xml", BRAND.colored(svg).as_bytes())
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
