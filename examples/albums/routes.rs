//! Where everything is. A file is named for the address of its page: `index.rs` is `/`, and `albums/id.rs` is
//! `/albums/{id}`. `__root.rs` has what can be done on every page.

mod albums {
    pub mod id;
}
mod artists {
    pub mod artist;
}
mod __root;
mod index;
mod titles;

use axum::Router;

use crate::shelf::App;

pub fn router() -> Router<App> {
    Router::new()
        .merge(index::router())
        .merge(titles::router())
        .merge(artists::artist::router())
        .merge(albums::id::router())
        .merge(__root::router())
}
