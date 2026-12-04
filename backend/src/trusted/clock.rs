//! TRUST CARD TC-CLOCK: wall clock and daily window.
//! Assumption: `now_millis` is the real time in ms since the Unix epoch.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MILLIS_PER_DAY: u64 = 86_400_000;

pub trait Clock: Send + Sync {
    fn now_millis(&self) -> u64;

    /// Day number since the epoch (UTC); defines the daily-limit window.
    fn day(&self) -> u64 {
        self.now_millis() / MILLIS_PER_DAY
    }
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_millis(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

/// Deterministic clock for tests.
pub struct FixedClock(pub AtomicU64);

impl FixedClock {
    pub fn new(ms: u64) -> Self {
        FixedClock(AtomicU64::new(ms))
    }
    pub fn set(&self, ms: u64) {
        self.0.store(ms, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now_millis(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_system_clock_when_read_twice_then_time_does_not_go_backwards() {
        let c = SystemClock;
        let a = c.now_millis();
        let b = c.now_millis();
        assert!(a > 1_700_000_000_000, "clock should be after 2023");
        assert!(b >= a);
    }

    #[test]
    fn given_fixed_clock_when_advanced_past_midnight_then_day_increments() {
        let c = FixedClock::new(MILLIS_PER_DAY * 10 + 5);
        assert_eq!(c.day(), 10);
        c.set(MILLIS_PER_DAY * 11);
        assert_eq!(c.day(), 11);
    }
}
