//! Written by `sdo` from the files in `routes/`. What is changed here is lost.

use ::askamastar::RouterExt as _;

#[path = "routes"]
pub mod __root {
    #[path = "__root.rs"]
    mod __file;
    pub use __file::*;
}

#[path = "routes"]
pub mod index {
    #[path = "index.rs"]
    mod __file;
    pub use __file::*;
}

#[path = "routes"]
pub mod name {
    #[path = "$name.rs"]
    mod __file;
    pub use __file::*;
}

#[path = "routes"]
pub mod search {
    #[path = "search.rs"]
    mod __file;
    pub use __file::*;
}

#[path = "routes"]
pub mod website {
    #[path = "website.rs"]
    mod __file;
    pub use __file::*;
}

#[rustfmt::skip]
pub fn router() -> ::axum::Router<__root::Context> {
    ::axum::Router::new()
        .page::<search::Search>()    // GET  /search
        .page::<website::Website>()  // GET  /website
        .page::<name::Chapter>()     // GET  /{name}
        .merge(index::layer(::axum::Router::new()
            .page::<index::Story>()  // GET  /
        ))
        .fallback(__root::not_found)
}
