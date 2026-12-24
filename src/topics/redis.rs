//! Topics that several processes share through Redis, or through whatever else speaks its protocol.

use std::error::Error;
use std::hash::Hash;
use std::time::Duration;

use futures_util::StreamExt as _;
use redis::{AsyncCommands as _, Client, RedisError};
use serde::Serialize;
use tokio::time::{Instant, interval, sleep, timeout};
use tracing::{debug, warn};

use super::{Exchange, Topics};

type Failed = Box<dyn Error + Send + Sync>;

/// How often something is said for no other reason than to hear it, and after how long without anything the channel is taken
/// for lost. A connection can be gone without either end being told.
const BEAT: Duration = Duration::from_secs(15);
const LOST: Duration = Duration::from_secs(40);

/// How long connecting may take. The crate has no limit of its own for a connection that listens.
const ANSWERS: Duration = Duration::from_secs(5);

/// How long it is before the first try to connect again, and the most it comes to as those fail.
const AGAIN: Duration = Duration::from_millis(250);
const AT_MOST: Duration = Duration::from_secs(10);

impl<T: Hash + Serialize> Topics<T> {
    /// Topics that every process with the same `channel` shares, through the Redis or Valkey at `url`:
    ///
    /// ```no_run
    /// use std::env;
    ///
    /// use askamastar::Topics;
    /// use serde::Serialize;
    ///
    /// #[derive(Hash, Serialize)]
    /// enum Topic {
    ///     Queue,
    ///     Job(u32),
    /// }
    ///
    /// # fn topics() -> Result<Topics<Topic>, Box<dyn std::error::Error + Send + Sync>> {
    /// let topics = match env::var("REDIS_URL") {
    ///     Ok(url) => Topics::redis(&url, "queue")?,
    ///     Err(_) => Topics::default(),
    /// };
    /// # Ok(topics)
    /// # }
    /// ```
    ///
    /// Only the names of topics go through it, and nothing is stored there. It connects by itself, and does so again
    /// whenever the connection is lost. Until then each process tells its own pages, and what it could not say to the others
    /// is said then. Each page is loaded again as well, since something may have been missed.
    ///
    /// A `url` that begins with `rediss://` is encrypted. That takes a feature of the `redis` crate, which an application
    /// turns on by naming the crate itself, such as `tokio-rustls-comp`.
    ///
    /// # Errors
    ///
    /// If `url` is not the address of one. That nothing answers there is logged, and tried again.
    ///
    /// # Panics
    ///
    /// If it is called outside a tokio runtime.
    pub fn redis(url: &str, channel: &str) -> Result<Self, Failed> {
        let client = Client::open(url)?;
        let (topics, exchange) = Self::shared();
        tokio::spawn(carry(client, channel.to_owned(), exchange));
        Ok(topics)
    }
}

/// Carries what is said between this process and the others until its topics are gone.
async fn carry(client: Client, channel: String, mut exchange: Exchange) {
    let mut unsaid = None;
    let mut wait = AGAIN;
    loop {
        let began = Instant::now();
        let Err(error) = connected(&client, &channel, &mut exchange, &mut unsaid).await else {
            return;
        };
        if began.elapsed() > AT_MOST {
            wait = AGAIN;
        }
        warn!(%error, channel, "pages are not told of what changes in other processes, until this is connected again");
        sleep(wait).await;
        wait = AT_MOST.min(wait * 2);
    }
}

/// The same for as long as one connection lasts. What it could not say is left in `unsaid`.
async fn connected(
    client: &Client,
    channel: &str,
    exchange: &mut Exchange,
    unsaid: &mut Option<String>,
) -> Result<(), Failed> {
    let connecting = async {
        let says = client.get_multiplexed_async_connection().await?;
        let mut listens = client.get_async_pubsub().await?;
        listens.subscribe(channel).await?;
        Ok::<_, RedisError>((says, listens))
    };
    let (mut says, listens) = timeout(ANSWERS, connecting).await??;
    exchange.missed();
    debug!(channel, "connected");
    let mut heard = listens.into_on_message();
    let mut beat = interval(BEAT);
    let mut last = Instant::now();
    loop {
        if let Some(message) = &unsaid {
            let () = says.publish(channel, message).await?;
            *unsaid = None;
        }
        tokio::select! {
            message = heard.next() => {
                let message = message.ok_or("the connection was closed")?;
                last = Instant::now();
                match message.get_payload_bytes() {
                    b"" => {}
                    message => exchange.hear(&String::from_utf8_lossy(message)),
                }
            }
            message = exchange.next() => match message {
                Some(message) => *unsaid = Some(message),
                None => return Ok(()),
            },
            _ = beat.tick() => {
                if last.elapsed() > LOST {
                    return Err("nothing was heard of it for a while".into());
                }
                let () = says.publish(channel, "").await?;
            }
        }
    }
}
