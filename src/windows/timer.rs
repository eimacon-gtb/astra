//! High-resolution waitable timer.
//!
//! The click loop has to hit deadlines as short as 2.5 ms (400 CPS) and release
//! holds as short as 0.5 ms. `std::thread::sleep` cannot do that — Windows
//! rounds it to the current timer tick (15.6 ms by default), which is why the
//! original scheduler resorted to a spin loop and burned most of a core.
//!
//! `CreateWaitableTimerExW` with `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`
//! (Windows 10 1803+) waits on the kernel's high-resolution clock instead, so
//! the scheduler can sleep almost the entire interval and still land on time.
//! On older builds the flag is refused and we fall back to a normal waitable
//! timer, which still beats `sleep` while the 1 ms multimedia timer is held.

use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateWaitableTimerExW, SetWaitableTimer, WaitForSingleObject,
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE, TIMER_ALL_ACCESS,
};

pub struct HiResTimer {
    handle: HANDLE,
    /// Only the tests assert on this; the wait path behaves the same either
    /// way, it just loses precision when Windows refused the flag.
    #[cfg(test)]
    high_resolution: bool,
}

impl HiResTimer {
    pub fn new() -> Option<Self> {
        unsafe {
            let mut handle = CreateWaitableTimerExW(
                std::ptr::null(),
                std::ptr::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            );
            #[cfg(test)]
            let high_resolution = !handle.is_null();

            if handle.is_null() {
                handle = CreateWaitableTimerExW(
                    std::ptr::null(),
                    std::ptr::null(),
                    0,
                    TIMER_ALL_ACCESS,
                );
            }

            if handle.is_null() {
                return None;
            }

            Some(Self {
                handle,
                #[cfg(test)]
                high_resolution,
            })
        }
    }

    /// True when the kernel accepted the high-resolution flag.
    #[cfg(test)]
    pub fn high_resolution(&self) -> bool {
        self.high_resolution
    }

    /// Block for `duration`. Returns false if the timer could not be armed, so
    /// the caller can fall back to a plain sleep.
    pub fn wait(&self, duration: Duration) -> bool {
        if duration.is_zero() {
            return false;
        }

        // Negative due time means "relative", measured in 100 ns units.
        let ticks = (duration.as_nanos() / 100).max(1) as i64;
        let due = -ticks;

        unsafe {
            if SetWaitableTimer(self.handle, &due, 0, None, std::ptr::null(), 0) == 0 {
                return false;
            }
            WaitForSingleObject(self.handle, INFINITE) == WAIT_OBJECT_0
        }
    }
}

impl Drop for HiResTimer {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn creates_a_timer() {
        let timer = HiResTimer::new().expect("waitable timer should be creatable");
        assert!(timer.high_resolution(), "Windows 10+ should accept the flag");
    }

    #[test]
    fn waits_close_to_the_requested_duration() {
        let timer = HiResTimer::new().expect("timer");
        let start = Instant::now();
        assert!(timer.wait(Duration::from_millis(20)));
        let elapsed = start.elapsed();

        // Never early, and not wildly late.
        assert!(elapsed >= Duration::from_millis(19), "woke early: {elapsed:?}");
        assert!(
            elapsed < Duration::from_millis(120),
            "woke far too late: {elapsed:?}"
        );
    }

    #[test]
    fn zero_duration_is_a_no_op() {
        let timer = HiResTimer::new().expect("timer");
        assert!(!timer.wait(Duration::ZERO));
    }
}
