//! Written by `sdo` from the files in `routes/`. What is changed here is lost.

use ::askamastar::RouterExt as _;

#[path = "routes"]
pub mod __root {
    #[path = "__root.rs"]
    mod __file;
    pub use __file::*;
}

#[path = "routes"]
pub mod downloads {
    #[path = "downloads"]
    pub mod id {
        #[path = "$id.rs"]
        mod __file;
        pub use __file::*;
    }
}

#[path = "routes"]
pub mod index {
    #[path = "index.rs"]
    mod __file;
    pub use __file::*;
}

#[rustfmt::skip]
pub fn router() -> ::axum::Router<__root::Context> {
    ::axum::Router::new()
        .page::<index::Downloads>()         // GET  /
        .handle(index::add)                 // POST /downloads
        .page::<downloads::id::Download>()  // GET  /downloads/{id}
        .handle(downloads::id::choose)      // POST /downloads/{id}/format
        .handle(downloads::id::remove)      // POST /downloads/{id}/remove
        .handle(downloads::id::act)         // POST /downloads/{id}/{what}
}
