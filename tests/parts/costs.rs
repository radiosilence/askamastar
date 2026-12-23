//! What a list of parts loads, made with `live` and with `into_live`, as the reference has it.

use std::fs::read_to_string;

use crate::app::{App, Topic};
use crate::client::{Following, ask, text, version};

/// How often something was loaded since this was last asked, once the page is still.
async fn loads(app: &App, page: &mut Following) -> usize {
    while page.next().await.is_some() {}
    let did = app.did();
    did.iter().filter(|did| did.starts_with("load ")).count()
}

/// For a list of `n`: as the page opens, as it connects again, and as a row changes, is added and is taken away.
async fn of_a_list(n: u32, how: &str) -> [usize; 5] {
    let app = App::of(n);
    let (router, address) = (app.router(), format!("/?how={how}"));
    let shown = text(ask(&router, &address, &[]).await).await;
    let mut page = Following::of(&router, &address, &shown).await;
    let opens = loads(&app, &mut page).await;
    let mut page = Following::again(&router, &address, version(&shown)).await;
    let again = loads(&app, &mut page).await;
    app.change(Topic::Row(2), |rows| *rows.get_mut(&2).unwrap() += 1);
    let changes = loads(&app, &mut page).await;
    app.change(Topic::Rows, |rows| {
        rows.insert(n + 1, 0);
    });
    let added = loads(&app, &mut page).await;
    app.change(Topic::Rows, |rows| {
        rows.remove(&1);
    });
    [opens, again, changes, added, loads(&app, &mut page).await]
}

#[tokio::test(start_paused = true)]
async fn a_list_takes_the_queries_that_the_reference_has_for_it() {
    let reference = read_to_string("docs/reference.md").unwrap();
    for n in [3, 6] {
        let all = n as usize + 1;
        assert_eq!(of_a_list(n, "plain").await, [all, all, 1, 2, 1]);
        assert_eq!(of_a_list(n, "read").await, [1; 5]);
    }
    for row in [
        "The page opens, or connects again | n + 1 | 1",
        "One of them changes | 1 | 1",
        "One is added | 2 | 1, for all n",
        "One is taken away | 1 | 1, for all n",
    ] {
        assert!(reference.contains(&format!("\n| {row} |\n")), "{row}");
    }
}
