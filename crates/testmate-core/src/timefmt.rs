//! Date and time text for names and reports (PRD Configuration: Date and
//! time stamp). Times are local wall-clock time with a numeric UTC offset,
//! for example `2026-12-18 14:41:08 +05:30`; time zone names are never used.
//! Pure arithmetic on a [`Stamp`], so it runs the same on every host.

use crate::model::Stamp;

/// A local calendar date and time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

/// Days since 1970-01-01 to a (year, month, day) in the proleptic Gregorian calendar.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// The local date and time of a stamp, using the offset recorded with it.
pub fn local(stamp: &Stamp) -> Civil {
    let local_ms = stamp.utc_ms + i64::from(stamp.utc_offset_min) * 60_000;
    let secs = local_ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400) as u32;
    let (year, month, day) = civil_from_days(days);
    Civil {
        year,
        month,
        day,
        hour: rem / 3600,
        minute: rem % 3600 / 60,
        second: rem % 60,
    }
}

/// `+05:30`, `-04:00`, `+00:00`.
pub fn offset(min: i16) -> String {
    let sign = if min < 0 { '-' } else { '+' };
    let m = i32::from(min).abs();
    format!("{sign}{:02}:{:02}", m / 60, m % 60)
}

/// `2026-12-18`.
pub fn date(stamp: &Stamp) -> String {
    let c = local(stamp);
    format!("{:04}-{:02}-{:02}", c.year, c.month, c.day)
}

/// `1441`, the `{time}` token of file names.
pub fn hhmm(stamp: &Stamp) -> String {
    let c = local(stamp);
    format!("{:02}{:02}", c.hour, c.minute)
}

/// `14:41 +05:30`, used for Review corrections.
pub fn hm_with_offset(stamp: &Stamp) -> String {
    let c = local(stamp);
    format!("{:02}:{:02} {}", c.hour, c.minute, offset(stamp.utc_offset_min))
}

/// `14:41:08 +05:30`, used in figure captions.
pub fn time_with_offset(stamp: &Stamp) -> String {
    let c = local(stamp);
    format!(
        "{:02}:{:02}:{:02} {}",
        c.hour,
        c.minute,
        c.second,
        offset(stamp.utc_offset_min)
    )
}

/// `18 Dec 2026 14:05 +05:30`, used in Recent runs.
pub fn display(stamp: &Stamp) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let c = local(stamp);
    let month = MONTHS.get((c.month as usize).saturating_sub(1)).copied().unwrap_or("?");
    format!(
        "{} {month} {} {:02}:{:02} {}",
        c.day,
        c.year,
        c.hour,
        c.minute,
        offset(stamp.utc_offset_min)
    )
}

/// `2026-12-18 14:41:08 +05:30`, used on the report cover.
pub fn full(stamp: &Stamp) -> String {
    format!("{} {}", date(stamp), time_with_offset(stamp))
}

/// `1 h 05 min`, `4 min 12 s`, `9 s`.
pub fn duration(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    let (h, m, sec) = (s / 3600, s % 3600 / 60, s % 60);
    if h > 0 {
        format!("{h} h {m:02} min")
    } else if m > 0 {
        format!("{m} min {sec:02} s")
    } else {
        format!("{sec} s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(utc_ms: i64, off: i16) -> Stamp {
        Stamp {
            utc_ms,
            utc_offset_min: off,
            monotonic_ms: 0,
        }
    }

    #[test]
    fn prd_example_with_india_offset() {
        // 2026-12-18 09:11:08 UTC = 14:41:08 +05:30 (Configuration: Date and time stamp).
        let s = st(1_797_585_068_000, 330);
        assert_eq!(full(&s), "2026-12-18 14:41:08 +05:30");
        assert_eq!(hhmm(&s), "1441");
        assert_eq!(time_with_offset(&s), "14:41:08 +05:30");
        assert_eq!(display(&s), "18 Dec 2026 14:41 +05:30");
        assert_eq!(hm_with_offset(&s), "14:41 +05:30");
    }

    #[test]
    fn negative_offset_crosses_midnight_backwards() {
        // 2026-01-01 02:00:00 UTC at -05:00 is still 2025-12-31 21:00.
        let s = st(1_767_232_800_000, -300);
        assert_eq!(full(&s), "2025-12-31 21:00:00 -05:00");
    }

    #[test]
    fn epoch_leap_day_and_offsets() {
        assert_eq!(date(&st(0, 0)), "1970-01-01");
        assert_eq!(date(&st(1_709_164_800_000, 0)), "2024-02-29");
        assert_eq!(offset(0), "+00:00");
        assert_eq!(offset(-570), "-09:30");
        assert_eq!(offset(345), "+05:45");
    }

    #[test]
    fn durations() {
        assert_eq!(duration(9_400), "9 s");
        assert_eq!(duration(252_000), "4 min 12 s");
        assert_eq!(duration(3_900_000), "1 h 05 min");
        assert_eq!(duration(-5), "0 s");
    }
}
