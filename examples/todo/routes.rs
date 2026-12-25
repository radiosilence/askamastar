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

    #[path = "index/-actions.rs"]
    pub mod _actions;

    #[path = "index/-parts.rs"]
    pub mod _parts;
}

#[path = "routes"]
pub mod tasks {
    #[path = "tasks"]
    pub mod id {
        #[path = "$id.rs"]
        mod __file;
        pub use __file::*;
    }
}

#[rustfmt::skip]
pub fn router() -> ::axum::Router<__root::Context> {
    ::axum::Router::new()
        .page::<index::List>()               // GET  /
        .handle(index::_actions::ask_price)  // POST /price
        .handle(index::_actions::add)        // POST /sections/{section}/tasks
        .handle(index::_actions::tick_step)  // POST /steps/{id}/tick
        .page::<tasks::id::Details>()        // GET  /tasks/{id}
        .handle(tasks::id::edit)             // POST /tasks/{id}
        .handle(tasks::id::remove)           // POST /tasks/{id}/remove
        .handle(tasks::id::add_step)         // POST /tasks/{id}/steps
        .handle(tasks::id::tick)             // POST /tasks/{id}/tick
}
