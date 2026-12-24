//! Topics that several processes share: what is said between them, and what is made of it.

use std::collections::BTreeSet;
use std::mem;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tokio::sync::Notify;
use tracing::debug;

use super::Bus;
use crate::open::lock;

/// The other end of [`Topics`](crate::Topics) that several processes [share](crate::Topics::shared): what is to be passed on
/// to the rest of them, and what they passed on.
pub struct Exchange {
    bus: Arc<Bus>,
    outbox: Arc<Outbox>,
    /// Which of them this is. What it says itself comes back to it on most channels, and its pages know of that.
    me: String,
}

/// What is said on the channel. One of another version may say it otherwise, which is as if it was missed.
#[derive(Serialize, Deserialize)]
struct Message {
    from: String,
    /// The names of what changed. Without any, everything may have.
    changed: Option<BTreeSet<String>>,
}

#[derive(Default)]
struct Outbox {
    unsaid: Mutex<Unsaid>,
    wake: Notify,
}

/// What is yet to be passed on.
#[derive(Default)]
struct Unsaid {
    names: BTreeSet<String>,
    /// Whether there were more than are worth a name each.
    is_all: bool,
    /// Whether nobody can say anything more.
    is_over: bool,
}

/// The most topics that are named in one message, or that wait for a channel which cannot be reached.
const MOST: usize = 1024;

/// The end that the topics have. Once they are gone, so is this.
pub struct Teller(Arc<Outbox>);

pub fn exchange(bus: Arc<Bus>) -> (Teller, Exchange) {
    let outbox = Arc::<Outbox>::default();
    let mut me = [0; 16];
    // Without a name of its own it would take what others say for what it said.
    getrandom::fill(&mut me).expect("the system has something random to give");
    let exchange = Exchange {
        bus,
        outbox: Arc::clone(&outbox),
        me: format!("{:032x}", u128::from_ne_bytes(me)),
    };
    (Teller(outbox), exchange)
}

impl Teller {
    pub fn tell(&self, names: Vec<String>) {
        if names.is_empty() {
            return;
        }
        let mut unsaid = lock(&self.0.unsaid);
        if !unsaid.is_all {
            unsaid.names.extend(names);
        }
        if unsaid.names.len() > MOST {
            unsaid.names.clear();
            unsaid.is_all = true;
        }
        drop(unsaid);
        self.0.wake.notify_one();
    }
}

impl Drop for Teller {
    fn drop(&mut self) {
        lock(&self.0.unsaid).is_over = true;
        self.0.wake.notify_one();
    }
}

impl Exchange {
    /// Waits until something has changed here, and gives the message that says so to the others. What changes before the
    /// next is asked for is in one message, however long that takes. `None` once the topics are gone, and all that changed
    /// has been given.
    ///
    /// One that cannot be sent is to be kept and tried again. It can be dropped while it waits, as in `tokio::select!`, and
    /// nothing is lost.
    pub async fn next(&mut self) -> Option<String> {
        loop {
            {
                let mut unsaid = lock(&self.outbox.unsaid);
                let names = mem::take(&mut unsaid.names);
                let is_all = mem::take(&mut unsaid.is_all);
                if is_all || !names.is_empty() {
                    let message = Message {
                        from: self.me.clone(),
                        changed: (!is_all).then_some(names),
                    };
                    return serde_json::to_string(&message).ok();
                }
                if unsaid.is_over {
                    return None;
                }
            }
            self.outbox.wake.notified().await;
        }
    }

    /// Tells the pages that are open here of what a `message` from another process says has changed. One that comes twice, or
    /// late, costs a load and shows nothing wrong, and one from this process is known already.
    pub fn hear(&self, message: &str) {
        match serde_json::from_str(message) {
            Ok(Message { from, .. }) if from == self.me => {}
            Ok(Message {
                changed: Some(names),
                ..
            }) => {
                let names: Vec<String> = names.into_iter().collect();
                self.bus.changed(&self.bus.named(&names));
            }
            Ok(Message { changed: None, .. }) => self.missed(),
            Err(error) => {
                debug!(%error, "a message about topics makes no sense, so everything is loaded again");
                self.missed();
            }
        }
    }

    /// Has every page that is open here load all that follows a topic again, since something may have changed that nobody
    /// heard of. That is so whenever the channel is listened to from here on and was not before: as it is first opened, and
    /// after each time it was lost.
    pub fn missed(&self) {
        self.bus.missed();
    }
}
