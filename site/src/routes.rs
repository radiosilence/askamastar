//! Where everything is. A file is named for the address of its page: `index.rs` is `/`, and `name.rs` is `/{name}`.
//! `__root.rs` is what they have around them.

pub mod __root;
pub mod index;
pub mod list;
pub mod name;
mod search;

use axum::Router;

pub fn router() -> Router {
    Router::new()
        .merge(index::router())
        .merge(list::router())
        .merge(name::router())
        .merge(search::router())
        .fallback(__root::missing)
}
