//! The desktop clock: UTC from the system clock, the local UTC offset in
//! force at that moment, and a monotonic reading since the app started
//! (PRD Configuration: Date and time stamp).

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use testmate_core::host::Clock;
use testmate_core::model::Stamp;

/// Clock backed by `SystemTime`, the OS time zone (via chrono) and `Instant`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SystemClock {
    start: Instant,
}

impl SystemClock {
    /// A clock whose monotonic reading starts at zero now.
    pub(crate) fn new() -> Self {
        SystemClock { start: Instant::now() }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Stamp {
        let utc_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        let offset_s = chrono::Local::now().offset().local_minus_utc();
        Stamp {
            utc_ms,
            utc_offset_min: i16::try_from(offset_s / 60).unwrap_or(0),
            monotonic_ms: u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamp_is_sane_and_monotonic() {
        let c = SystemClock::new();
        let a = c.now();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let b = c.now();
        assert!(a.utc_ms > 1_700_000_000_000, "after 2023");
        assert!(b.monotonic_ms >= a.monotonic_ms + 5);
        assert!((-14 * 60..=14 * 60).contains(&a.utc_offset_min));
    }
}
