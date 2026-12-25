//! Written by `sdo` from the files in `routes/`. What is changed here is lost.

use ::askamastar::RouterExt as _;

#[path = "routes"]
pub mod __root {
    #[path = "__root.rs"]
    mod __file;
    pub use __file::*;
}

#[path = "routes"]
pub mod albums {
    #[path = "albums"]
    pub mod id {
        #[path = "$id.rs"]
        mod __file;
        pub use __file::*;
    }
}

#[path = "routes"]
pub mod artists {
    #[path = "artists"]
    pub mod artist {
        #[path = "$artist.rs"]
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

#[path = "routes"]
pub mod titles {
    #[path = "titles.rs"]
    mod __file;
    pub use __file::*;
}

#[rustfmt::skip]
pub fn router() -> ::axum::Router<__root::Context> {
    ::axum::Router::new()
        .page::<index::All>()               // GET  /
        .page::<albums::id::Album>()        // GET  /albums/{id}
        .handle(albums::id::remove)         // POST /albums/{id}/remove
        .handle(albums::id::rename)         // POST /albums/{id}/rename
        .handle(albums::id::star)           // POST /albums/{id}/star
        .page::<artists::artist::Albums>()  // GET  /artists/{artist}
        .handle(__root::ban)                // POST /ban
        .handle(__root::sign_out)           // POST /sign-out
        .page::<titles::Titles>()           // GET  /titles
}
