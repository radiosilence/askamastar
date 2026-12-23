//! What comes back that is not a page of this site.

use std::time::Duration;

use tokio::time::sleep;

use crate::at;

/// That a page led to `kind`, by a link and by an action, leaves it to the browser, which is then where `there` says.
async fn is_not_acted_on(kind: &str, there: &str) {
    let mut wrong = Vec::new();
    for button in [format!("#to-{kind}"), format!("#{kind} button")] {
        let (server, mut page) = at("/plain").await;
        page.press(&button).await;
        sleep(Duration::from_secs(2)).await;
        if server.app.done().contains(&"ran".to_owned()) {
            wrong.push(format!("{button} was acted on"));
        } else if page.read(there).await != true {
            wrong.push(format!("{button} did not lead there"));
        }
        page.close().await;
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn posted_text_is_not_acted_on() {
    is_not_acted_on("txt", "location.pathname == '/post.txt'").await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_posted_script_is_not_acted_on() {
    is_not_acted_on("js", "location.pathname == '/post.js'").await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn posted_json_is_not_acted_on() {
    is_not_acted_on("json", "location.pathname == '/post.json'").await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn posted_html_is_not_acted_on() {
    is_not_acted_on("html", "location.pathname == '/post.html'").await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_page_of_another_site_that_says_it_is_one_of_this_is_not_acted_on() {
    is_not_acted_on(
        "out",
        "location.pathname == '/pretend' && document.title == 'Away'",
    )
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome"]
async fn a_large_file_is_not_read_to_find_that_it_is_not_a_page() {
    let (server, mut page) = at("/plain").await;
    page.press("#to-large").await;
    page.until("location.pathname == '/large' && document.body.innerText == 'a large file'")
        .await;
    let read = server.app.read();
    assert!(read < 32 << 10, "{read} kB");
    page.close().await;
}
