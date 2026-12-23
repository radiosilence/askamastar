//! Draws the pictures in `assets/scene/` with `scene/`, in Chrome, and the one that is shown wherever somebody posts a
//! link to the site. `mise run scene` asks for it, and it takes some minutes.

use std::fs::{read, write};
use std::path::Path;
use std::time::Duration;

use axum::Router;
use axum::extract::Path as Name;
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::time::sleep;

use crate::in_chrome::{chrome::Chrome, serve, within};

async fn source(Name(name): Name<String>) -> Response {
    let kind = match name.rsplit('.').next() {
        Some("html") => "text/html",
        Some("js") => "text/javascript",
        _ => "text/plain",
    };
    match read(Path::new("scene").join(name)) {
        Ok(file) => ([(CONTENT_TYPE, kind)], file).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// `scene/` as it is now, and where it is.
async fn serve_the_scene() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().route("/{name}", get(source));
    tokio::spawn(async { axum::serve(listener, app).await });
    at
}

/// The bytes of what Chrome gives as text.
async fn bytes(page: &mut Chrome, base64: &str) -> Vec<u8> {
    let bytes = format!("Array.from(atob('{base64}'), (letter) => letter.charCodeAt()).join()");
    let bytes = page.read(&bytes).await;
    let bytes = bytes.as_str().unwrap().split(',');
    bytes.map(|byte| byte.parse().unwrap()).collect()
}

#[tokio::test]
#[ignore = "takes some minutes: `mise run scene`"]
async fn the_pictures_are_drawn() {
    // The tests in Chrome are asked for as this is, and do not wait for it.
    let Ok(care) = std::env::var("CARE") else {
        return;
    };
    let site = serve().await;
    let mut page = Chrome::open(&site).await;
    let index = format!("{}/index.html?care={care}", serve_the_scene().await);
    page.ask("Page.navigate", json!({ "url": index })).await;
    loop {
        match page.read("document.title").await.as_str() {
            Some("Drawn") => break,
            Some("Failed") => panic!("{}", page.read("document.body.textContent").await),
            _ => sleep(Duration::from_millis(500)).await,
        }
    }
    let files = page.read("files").await;
    for (name, file) in files.as_object().unwrap() {
        let (_, base64) = file.as_str().and_then(|file| file.split_once(',')).unwrap();
        let picture = bytes(&mut page, base64).await;
        write(format!("assets/scene/{name}.webp"), picture).unwrap();
    }
    page.close().await;
}

/// The first page as something has just been ticked, without its navigation.
#[tokio::test]
#[ignore = "has the pictures in it, once they are built in: `mise run scene`"]
async fn the_card_is_drawn() {
    if std::env::var_os("CARE").is_none() {
        return;
    }
    let site = serve().await;
    let mut page = Chrome::open(&site).await;
    let window = json!({"width": 1200, "height": 900, "deviceScaleFactor": 1, "mobile": false});
    page.ask("Emulation.setDeviceMetricsOverride", window).await;
    let by_day = json!({"features": [
        {"name": "prefers-reduced-motion", "value": "reduce"},
        {"name": "prefers-color-scheme", "value": "light"},
    ]});
    page.ask("Emulation.setEmulatedMedia", by_day).await;
    page.read("document.querySelector('.top').style.visibility = 'hidden'")
        .await;
    for name in ["#nell", "#idris"] {
        let price = within(name, "#quote");
        page.until(&format!("{price}?.textContent.includes('£420')"))
            .await;
    }
    sleep(Duration::from_secs(1)).await;
    page.read(&format!("{}.click()", within("#nell", "#step-2 button")))
        .await;
    page.until("document.querySelector('#told').textContent.includes('Sent')")
        .await;
    // It is red for longer than this, and the light has run along its cord.
    sleep(Duration::from_millis(900)).await;
    let clip = json!({"x": 0, "y": 40, "width": 1200, "height": 630, "scale": 1});
    let card = json!({"format": "jpeg", "quality": 82, "clip": clip});
    let card: Value = page.ask("Page.captureScreenshot", card).await;
    let card = bytes(&mut page, card["data"].as_str().unwrap()).await;
    write("assets/card.jpg", card).unwrap();
    page.close().await;
}
