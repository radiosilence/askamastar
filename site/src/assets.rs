//! The figures, the pictures of the room, the stylesheets, the scripts and the font. Each is at an address with a number made
//! of what is in it, so that a browser asks for one once.

use std::sync::LazyLock;

use askama_datastar::Asset;
use axum::Router;
use axum::extract::{Path, RawQuery};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;

include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

/// The stylesheet of the site's own pages, and that of the list. Each is sent as one file, in which the later of two rules
/// that weigh the same has the last word.
const SITE: &str = concat!(
    include_str!("../assets/style/base.css"),
    include_str!("../assets/style/top.css"),
    include_str!("../assets/style/room.css"),
    include_str!("../assets/style/read.css"),
    include_str!("../assets/style/search.css"),
);
const LIST: &str = concat!(
    include_str!("../assets/style/base.css"),
    include_str!("../assets/style/top.css"),
    include_str!("../assets/style/list.css"),
);

static ASSETS: LazyLock<Vec<(&str, Asset)>> = LazyLock::new(|| {
    let font = include_bytes!(concat!(env!("OUT_DIR"), "/dots.ttf"));
    let mut all = vec![("dots.ttf", Asset::new(font, "font/ttf"))];
    let pictures = SCENE.iter();
    all.extend(pictures.map(|(name, picture)| (*name, Asset::new(picture, "image/webp"))));
    // A stylesheet has these at the addresses that they are given here.
    let styles = [("site.css", SITE), ("list.css", LIST)].map(|(name, style)| {
        let named = all.iter().fold(style.to_owned(), |style, (name, asset)| {
            style.replace(
                &format!("url({name})"),
                &format!("url({})", asset.url(name)),
            )
        });
        let style = Asset::new(named.leak().as_bytes(), "text/css; charset=utf-8");
        (name, style)
    });
    all.extend(styles);
    let scripts = [
        ("sent.js", include_bytes!("../assets/sent.js").as_slice()),
        ("room.js", include_bytes!("../assets/room.js").as_slice()),
    ];
    all.extend(
        scripts.map(|(name, script)| (name, Asset::new(script, "text/javascript; charset=utf-8"))),
    );
    let icon = include_bytes!("../assets/icon.svg");
    let card = include_bytes!("../assets/card.jpg");
    all.extend([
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
