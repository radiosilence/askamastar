//! What a page showed as its stream ended. Each stream does after a minute, and the browser opens another a second later.
//! The page is loaded for that one, since whoever has it open may no longer be let in, but is compared with this to be sent
//! only what has changed. Where something always does, all of it would otherwise be sent each minute.

use std::sync::{Arc, Mutex};

use tokio::runtime::Handle;
use tokio::time::sleep;

use super::{Asked, Kept, WAIT};
use crate::body::Stream;
use crate::drawn::{Drawn, Markup};
use crate::open::lock;

static LEFT: Mutex<Kept<Left>> = Mutex::new(Kept::new());

/// A page as it was shown, without its parts: what they hold is the application's.
pub struct Left {
    version: String,
    /// Whether it was said to be followed for all that is on it. That is on its `<body>`, which is sent with all of it only.
    pub is_whole: bool,
    pub markup: Markup,
}

/// Leaves what a page showed for whoever asks for it next as they did.
pub fn leave(asked: Asked, stream: &Stream, drawn: Arc<Drawn>) {
    let Ok(runtime) = Handle::try_current() else {
        return;
    };
    let version = drawn.version();
    let markup = Arc::unwrap_or_clone(drawn).markup;
    let size = markup.size();
    let left = Left {
        version,
        is_whole: stream.is_whole,
        markup,
    };
    lock(&LEFT).add(left, asked, size);
    runtime.spawn(async {
        sleep(WAIT).await;
        lock(&LEFT).forget();
    });
}

/// What was left for whoever asks as this one does, and has this `version` of it.
pub fn left(asked: &Asked, version: &str) -> Option<Left> {
    let left = lock(&LEFT).take(|left| left.it.version == version && left.asked == *asked);
    left.map(|left| left.it)
}
