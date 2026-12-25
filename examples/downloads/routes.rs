//! Where everything is. A file is named for the address of its page: `index.rs` is `/`, and `downloads/id.rs` is
//! `/downloads/{id}`. `__root.rs` is what both have around them.

mod downloads {
    pub mod id;
}
mod __root;
mod index;

use axum::Router;

use crate::jobs::Jobs;

pub fn router() -> Router<Jobs> {
    Router::new()
        .merge(index::router())
        .merge(downloads::id::router())
}
