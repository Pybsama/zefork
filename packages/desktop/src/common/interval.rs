use std::time::{Duration, Instant};

// Provider configuration is in whole milliseconds. Both timers need a
// positive period even when a widget requests a zero refresh interval.
fn refresh_period(interval_ms: u64) -> Duration {
  Duration::from_millis(interval_ms.max(1))
}

/// An interval timer for synchronous contexts using crossbeam.
///
/// For use with crossbeam's `select!` macro.
pub struct SyncInterval {
  interval: Duration,
  next_tick: Instant,
  is_first: bool,
}

impl SyncInterval {
  pub fn new(interval_ms: u64) -> Self {
    Self {
      interval: refresh_period(interval_ms),
      next_tick: Instant::now(),
      is_first: true,
    }
  }

  /// Returns a receiver that will get a message at the next tick time.
  pub fn tick(&mut self) -> crossbeam::channel::Receiver<Instant> {
    let now = Instant::now();
    crossbeam::channel::after(self.next_delay(now))
  }

  fn next_delay(&mut self, now: Instant) -> Duration {
    if self.is_first {
      self.is_first = false;
      return Duration::ZERO;
    }

    // Skip missed ticks without moving the target as we catch up.
    while self.next_tick <= now {
      self.next_tick += self.interval;
    }
    self.next_tick.saturating_duration_since(now)
  }
}

/// An interval timer for asynchronous contexts using tokio.
pub struct AsyncInterval {
  interval: tokio::time::Interval,
}

impl AsyncInterval {
  pub fn new(interval_ms: u64) -> Self {
    let mut interval = tokio::time::interval(refresh_period(interval_ms));

    // Skip missed ticks when the interval runs. This prevents a burst
    // of backlogged ticks after a delay.
    interval
      .set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    Self { interval }
  }

  /// Returns a future that will complete at the next tick time.
  pub async fn tick(&mut self) {
    self.interval.tick().await;
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn zero_sync_interval_still_advances() {
    let mut timer = SyncInterval::new(0);
    // Check the period before asking for a second tick. A zero step
    // would keep the catch-up loop running forever.
    assert_eq!(timer.interval, Duration::from_millis(1));
    timer.tick().try_recv().unwrap();
    timer.tick().recv_timeout(Duration::from_secs(1)).unwrap();
  }

  #[test]
  fn sync_ticks_start_immediately_and_stay_on_schedule() {
    let mut timer = SyncInterval::new(10);
    let start = timer.next_tick;
    let ms = Duration::from_millis;

    assert_eq!(timer.next_delay(start), Duration::ZERO);
    assert_eq!(timer.next_delay(start + ms(2)), ms(8));
    assert_eq!(timer.next_delay(start + ms(10)), ms(10));
    // After missing 20 and 30 ms, wait for 40 instead of replaying them.
    assert_eq!(timer.next_delay(start + ms(36)), ms(4));
    assert_eq!(timer.next_delay(start + ms(40)), ms(10));
  }

  #[tokio::test]
  async fn zero_async_interval_still_ticks() {
    let mut timer = AsyncInterval::new(0);
    assert_eq!(timer.interval.period(), Duration::from_millis(1));
    assert_eq!(
      timer.interval.missed_tick_behavior(),
      tokio::time::MissedTickBehavior::Skip
    );
    timer.tick().await;
    tokio::time::timeout(Duration::from_secs(1), timer.tick())
      .await
      .unwrap();
  }
}
