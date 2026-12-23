//! The figures, the stylesheet, the scripts and the font. Each is at an address with a number made of what is in it, so that
//! a browser asks for one once.

use std::sync::LazyLock;

use askama_datastar::Asset;
use axum::Router;
use axum::extract::{Path, RawQuery};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;

include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

static ASSETS: LazyLock<Vec<(&str, Asset)>> = LazyLock::new(|| {
    const SCRIPT: &str = "text/javascript; charset=utf-8";
    let style = include_bytes!("../assets/site.css");
    let mut all = vec![
        ("site.css", Asset::new(style, "text/css; charset=utf-8")),
        (
            "sent.js",
            Asset::new(include_bytes!("../assets/sent.js"), SCRIPT),
        ),
        (
            "windows.js",
            Asset::new(include_bytes!("../assets/windows.js"), SCRIPT),
        ),
        (
            "icon.svg",
            Asset::new(include_bytes!("../assets/icon.svg"), "image/svg+xml"),
        ),
        (
            "card.jpg",
            Asset::new(include_bytes!("../assets/card.jpg"), "image/jpeg"),
        ),
    ];
    all.extend(FIGURES.iter().map(|(path, svg)| {
        let name = path.trim_start_matches("docs/");
        (name, Asset::new(svg.as_bytes(), "image/svg+xml"))
    }));
    all
});

/// The star, in the colour of what is around it but for the one slip that has changed.
pub static LOGO: LazyLock<String> = LazyLock::new(|| {
    let logo = FIGURES.iter().find(|(path, _)| *path == "docs/logo.svg");
    let (_, logo) = logo.expect("there is a logo");
    let slips = logo
        .split_inclusive('>')
        .filter(|tag| tag.trim_start().starts_with("<path"));
    let slips = slips.collect::<String>();
    let slips = slips.replace(" class=\"r\"", " class=\"fill-brand\"");
    format!("<svg viewBox=\"0 0 64 64\" fill=\"currentColor\" aria-hidden=\"true\">{slips}</svg>")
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
    // The stylesheet names the font beside itself.
    Router::new()
        .route("/assets/{name}", get(asset))
        .route("/assets/geist-mono.woff2", get(koan_kit_web::font::serve))
}
