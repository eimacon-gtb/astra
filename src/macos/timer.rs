//! Precise waits for the click loop, built on `mach_wait_until`.
//!
//! `thread::sleep` lets macOS group wake-ups to save power, which drifts by
//! milliseconds. An absolute mach deadline on a real-time thread does not.

use std::sync::OnceLock;
use std::time::Duration;

extern "C" {
    fn mach_absolute_time() -> u64;
    fn mach_wait_until(deadline: u64) -> i32;
    fn mach_timebase_info(info: *mut [u32; 2]) -> i32;
}

pub fn ticks_per_ms() -> f64 {
    static TICKS: OnceLock<f64> = OnceLock::new();
    *TICKS.get_or_init(|| {
        let mut base = [1u32, 1u32]; // nanoseconds = ticks * numer / denom
        unsafe { mach_timebase_info(&mut base) };
        1_000_000.0 * base[1] as f64 / base[0] as f64
    })
}

pub struct HiResTimer;

impl HiResTimer {
    pub fn new() -> Option<Self> {
        Some(Self)
    }

    /// Block for `duration`. Returns false if there was nothing to wait for.
    pub fn wait(&self, duration: Duration) -> bool {
        if duration.is_zero() {
            return false;
        }
        let ticks = (duration.as_secs_f64() * 1000.0 * ticks_per_ms()) as u64;
        unsafe { mach_wait_until(mach_absolute_time() + ticks) == 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn waits_close_to_the_requested_duration() {
        let start = Instant::now();
        assert!(HiResTimer.wait(Duration::from_millis(20)));
        let elapsed = start.elapsed();
        assert!(elapsed >= Duration::from_micros(19_900), "woke early: {elapsed:?}");
        assert!(elapsed < Duration::from_millis(120), "woke far too late: {elapsed:?}");
    }

    #[test]
    fn zero_duration_is_a_no_op() {
        assert!(!HiResTimer.wait(Duration::ZERO));
    }
}
