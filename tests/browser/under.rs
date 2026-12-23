//! An application at a path of its site.

use askamastar::RouterExt as _;
use serde_json::json;

use crate::chrome::Chrome;
use crate::{app, example, list};

#[tokio::test]
#[ignore = "needs Chrome"]
async fn an_application_at_a_path_does_there_what_it_does_at_the_root() {
    let any = ([127, 0, 0, 1], 0).into();
    let (at, running) = app::serve(any, |_| example::app(list()).under("/home"));
    let mut page = Chrome::open(&format!("http://{at}/home")).await;
    let shows = |path: &str, is: bool| {
        format!(
            "location.pathname == '/home{path}' && document.querySelector('#step-5 button')?.ariaChecked == '{is}'"
        )
    };
    page.settles(&shows("/", false)).await;
    page.read("window.loaded = 'once'").await;
    page.press("#task-6 a").await;
    page.settles(&shows("/tasks/6", false)).await;
    page.press("#step-5 button").await;
    page.settles(&shows("/tasks/6", true)).await;
    page.go(-1).await;
    page.settles(&shows("/", true)).await;
    assert_eq!(page.read("window.loaded").await, json!("once"));
    page.close().await;
    running.shutdown_background();
}

/// Its page may have scripts and styles that this one has not.
#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_link_to_another_application_of_the_site_loads_its_page() {
    let one = |path| example::app(list()).under(path);
    let any = ([127, 0, 0, 1], 0).into();
    for (here, there) in [("/home/", "/work/"), ("/home/", "/"), ("/", "/home/")] {
        let site = one(here).merge(one(there));
        let (at, running) = app::serve(any, |_| site);
        let mut page = Chrome::open(&format!("http://{at}{here}")).await;
        page.settles("!!document.querySelector('#task-6 a')").await;
        let link = format!(
            "window.loaded = 'once'; document.querySelector('#task-6 a').setAttribute('href', '{there}')"
        );
        page.read(&link).await;
        page.press("#task-6 a").await;
        page.settles(&format!(
            "location.pathname == '{there}' && window.loaded == undefined && document.body.dataset.at == '{there}'"
        ))
        .await;
        page.close().await;
        running.shutdown_background();
    }
}
