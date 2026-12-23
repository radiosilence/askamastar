//! Draws the picture that is shown wherever somebody posts a link to the site, `assets/card.jpg`: `mise run card`.

use std::fs::write;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::sleep;

use crate::in_chrome::{chrome::Chrome, serve, within};

/// The first page as something has just been ticked, with its name and first sentence over the two windows.
#[tokio::test]
#[ignore = "writes a file: `mise run card`"]
async fn the_card_is_drawn() {
    // The tests in Chrome are asked for as this is, and do not wait for it.
    if std::env::var_os("WRITE_CARD").is_none() {
        return;
    }
    let site = serve().await;
    let mut page = Chrome::open(&site).await;
    let window = json!({"width": 1200, "height": 630, "deviceScaleFactor": 1, "mobile": false});
    page.ask("Emulation.setDeviceMetricsOverride", window).await;
    let dark = json!({"features": [{"name": "prefers-color-scheme", "value": "dark"}]});
    page.ask("Emulation.setEmulatedMedia", dark).await;
    page.read(
        "document.querySelector('header').remove();
        document.querySelector('#main').parentElement.className = '';
        document.querySelectorAll('.lead p + p, .lead div:has(> .begin)').forEach(each => each.remove())",
    )
    .await;
    for name in ["#nell", "#idris"] {
        let price = within(name, "#quote");
        page.until(&format!("{price}?.textContent.includes('£420')"))
            .await;
    }
    sleep(Duration::from_secs(1)).await;
    page.read(&format!("{}.click()", within("#nell", "#step-2 button")))
        .await;
    page.until(&format!(
        "{}?.textContent.includes('step-2')",
        within("#idris", "#told")
    ))
    .await;
    let card = json!({"format": "jpeg", "quality": 88});
    let card: Value = page.ask("Page.captureScreenshot", card).await;
    let card = card["data"].as_str().unwrap();
    let bytes = format!("Array.from(atob('{card}'), (letter) => letter.charCodeAt()).join()");
    let bytes = page.read(&bytes).await;
    let bytes = bytes.as_str().unwrap().split(',');
    let bytes: Vec<u8> = bytes.map(|byte| byte.parse().unwrap()).collect();
    write("assets/card.jpg", bytes).unwrap();
    page.close().await;
}
