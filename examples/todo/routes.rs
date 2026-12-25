//! Where everything is. A file is named for the address of its page: `index.rs` is `/`, and `tasks/id.rs` is
//! `/tasks/{id}`. `__root.rs` is what both have around them.

mod __root;
mod index;
mod tasks {
    pub mod id;
}

use axum::Router;

use crate::db::Db;

pub fn router() -> Router<Db> {
    Router::new()
        .merge(index::router())
        .merge(tasks::id::router())
}
