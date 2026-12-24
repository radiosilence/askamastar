//! What tells the time and waits: `std`'s clock and tokio's timers, or JavaScript's where there is neither, as on
//! Cloudflare Workers.

#[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
pub use std::time::Instant;
/// What timers count by, which a test can pause.
#[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
pub use tokio::time::{Instant as Tick, Sleep, sleep, sleep_until};

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use javascript::{Instant, Instant as Tick, Sleep, sleep, sleep_until};

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod javascript {
    use std::pin::Pin;
    use std::task::{Context, Poll, ready};
    use std::time::Duration;

    use gloo_timers::future::TimeoutFuture;
    use send_wrapper::SendWrapper;
    pub use web_time::Instant;

    /// Each has a `setTimeout` of its own. On Workers one belongs to the request that set it, so a timer that several pages
    /// shared would stop with whichever of them set it.
    pub struct Sleep {
        until: Instant,
        timer: Option<SendWrapper<TimeoutFuture>>,
    }

    pub fn sleep(period: Duration) -> Sleep {
        sleep_until(Instant::now() + period)
    }

    pub const fn sleep_until(until: Instant) -> Sleep {
        Sleep { until, timer: None }
    }

    impl Sleep {
        pub const fn deadline(&self) -> Instant {
            self.until
        }

        pub fn reset(mut self: Pin<&mut Self>, until: Instant) {
            *self = sleep_until(until);
        }
    }

    impl Future for Sleep {
        type Output = ();

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            // A timer may go off a little early, and none can be set for more than 24 days, so the clock has the last word.
            loop {
                let left = self.until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Poll::Ready(());
                }
                let set = || SendWrapper::new(TimeoutFuture::new(milliseconds(left)));
                let timer = self.timer.get_or_insert_with(set);
                ready!(Pin::new(&mut **timer).poll(cx));
                self.timer = None;
            }
        }
    }

    /// `left`, rounded up, or the most that `setTimeout` takes.
    fn milliseconds(left: Duration) -> u32 {
        let most = i32::MAX.unsigned_abs();
        u32::try_from(left.as_nanos().div_ceil(1_000_000)).map_or(most, |left| left.min(most))
    }
}
