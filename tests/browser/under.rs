//! An application at a path of its site.

use askamastar::RouterExt as _;
use serde_json::json;

use crate::chrome::Chrome;
use crate::{app, example};

#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_application_at_a_path_does_there_what_it_does_at_the_root() {
    let kitchen = example::Kitchen::default();
    kitchen.order();
    let any = ([127, 0, 0, 1], 0).into();
    let (at, running) = app::serve(any, |_| example::app(kitchen).under("/evening"));
    let mut page = Chrome::open(&format!("http://{at}/evening")).await;
    let shows = |path: &str, dish: &str| {
        format!(
            "location.pathname == '/evening{path}' && document.querySelector('#dish-2')?.className == '{dish}'"
        )
    };
    page.settles(&shows("/", "waiting")).await;
    page.read("window.loaded = 'once'").await;
    page.press("nav a[href$=grill]").await;
    page.settles(&shows("/stations/grill", "waiting")).await;
    page.press("#step-2 button").await;
    page.settles(&shows("/stations/grill", "cooking")).await;
    page.go(-1).await;
    page.settles(&shows("/", "cooking")).await;
    assert_eq!(page.read("window.loaded").await, json!("once"));
    page.close().await;
    running.shutdown_background();
}
