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

/// Its page may have scripts and styles that this one has not.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_link_to_another_application_of_the_site_loads_its_page() {
    let kitchen = |path| example::app(example::Kitchen::default()).under(path);
    let any = ([127, 0, 0, 1], 0).into();
    for (here, there) in [("/lunch/", "/evening/"), ("/lunch/", "/"), ("/", "/lunch/")] {
        let site = kitchen(here).merge(kitchen(there));
        let (at, running) = app::serve(any, |_| site);
        let mut page = Chrome::open(&format!("http://{at}{here}")).await;
        page.settles("!!document.querySelector('nav a')").await;
        let link = format!(
            "window.loaded = 'once'; document.querySelector('nav a').setAttribute('href', '{there}')"
        );
        page.read(&link).await;
        page.press("nav a").await;
        page.settles(&format!(
            "location.pathname == '{there}' && window.loaded == undefined && document.body.dataset.at == '{there}'"
        ))
        .await;
        page.close().await;
        running.shutdown_background();
    }
}
