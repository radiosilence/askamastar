//! The figures, the pictures of the kitchen, the stylesheet, the script and the font. Each is at an address with a number
//! made of what is in it, so that a browser asks for one once.

use std::sync::LazyLock;

use askama_datastar::Asset;
use axum::Router;
use axum::extract::{Path, RawQuery};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;

include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

/// Sent as one file. Of two rules that weigh the same, the later has the last word.
const STYLE: &str = concat!(
    include_str!("../assets/style/base.css"),
    include_str!("../assets/style/hang.css"),
    include_str!("../assets/style/top.css"),
    include_str!("../assets/style/cover.css"),
    include_str!("../assets/style/read.css"),
    include_str!("../assets/style/kitchen.css"),
    include_str!("../assets/style/printer.css"),
    include_str!("../assets/style/search.css"),
);

static ASSETS: LazyLock<Vec<(&str, Asset)>> = LazyLock::new(|| {
    let font = include_bytes!(concat!(env!("OUT_DIR"), "/dots.ttf"));
    let mut all = vec![("dots.ttf", Asset::new(font, "font/ttf"))];
    let pictures = SCENE.iter();
    all.extend(pictures.map(|(name, picture)| (*name, Asset::new(picture, "image/webp"))));
    // The stylesheet has these at the addresses that they are given here.
    let mut style = STYLE.to_owned();
    for (name, asset) in &all {
        style = style.replace(
            &format!("url({name})"),
            &format!("url({})", asset.url(name)),
        );
    }
    let script = include_bytes!("../assets/sent.js");
    let icon = include_bytes!("../assets/icon.svg");
    let card = include_bytes!("../assets/card.jpg");
    all.extend([
        (
            "style.css",
            Asset::new(style.leak().as_bytes(), "text/css; charset=utf-8"),
        ),
        (
            "sent.js",
            Asset::new(script, "text/javascript; charset=utf-8"),
        ),
        ("icon.svg", Asset::new(icon, "image/svg+xml")),
        ("card.jpg", Asset::new(card, "image/jpeg")),
    ]);
    all.extend(FIGURES.iter().map(|(path, svg)| {
        let name = path.trim_start_matches("docs/");
        (name, Asset::new(svg.as_bytes(), "image/svg+xml"))
    }));
    all
});

/// The star, in the colour of what is around it but for the one slip that is red.
pub static LOGO: LazyLock<String> = LazyLock::new(|| {
    let logo = FIGURES.iter().find(|(path, _)| *path == "docs/logo.svg");
    let (_, logo) = logo.expect("there is a logo");
    let slips = logo
        .split_inclusive('>')
        .filter(|tag| tag.trim_start().starts_with("<path"));
    format!(
        "<svg viewBox=\"0 0 64 64\" fill=\"currentColor\" aria-hidden=\"true\">{}</svg>",
        slips
            .collect::<String>()
            .replace(" class=\"r\"", " fill=\"#e8001c\"")
    )
});

fn named(name: &str) -> Option<&'static Asset> {
    let (_, asset) = ASSETS.iter().find(|(is, _)| *is == name)?;
    Some(asset)
}

/// Where a file is, unless there is none of that name.
pub fn find(name: &str) -> Option<String> {
    Some(named(name)?.url(&format!("/assets/{name}")))
}

/// Where a file is that a template names.
pub fn url(name: &str) -> String {
    find(name).unwrap_or_else(|| panic!("there is no {name}"))
}

async fn asset(Path(name): Path<String>, RawQuery(query): RawQuery) -> Response {
    match named(&name) {
        Some(asset) => asset.response(query.as_deref()),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

pub fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new().route("/assets/{name}", get(asset))
}
