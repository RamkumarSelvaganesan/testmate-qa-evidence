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

/// `2026-12-18 14:41:08 +05:30`, used on the report cover.
pub fn full(stamp: &Stamp) -> String {
    format!("{} {}", date(stamp), time_with_offset(stamp))
}

/// How a person's computer shows times: 12- or 24-hour clock and the short
/// zone name. Filled from the OS by the desktop app; the core stays pure.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TimeStyle {
    /// `2:32 PM` instead of `14:32`.
    pub hour12: bool,
    /// The OS short zone name such as `IST`, when it has one.
    pub zone_label: Option<String>,
    /// The OS UTC offset in minutes now. The label is used only for stamps
    /// taken at this offset; others show `UTC±hh:mm`.
    pub offset_min: i16,
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

impl TimeStyle {
    /// `IST`, or `UTC+05:30` when there is no name for the stamp's offset.
    pub fn zone(&self, stamp: &Stamp) -> String {
        match &self.zone_label {
            Some(l) if stamp.utc_offset_min == self.offset_min && !l.is_empty() => l.clone(),
            _ => format!("UTC{}", offset(stamp.utc_offset_min)),
        }
    }

    /// `2:32 PM` / `14:32`, with seconds when asked.
    pub fn clock(&self, stamp: &Stamp, seconds: bool) -> String {
        let c = local(stamp);
        let secs = if seconds {
            format!(":{:02}", c.second)
        } else {
            String::new()
        };
        if self.hour12 {
            let h = match c.hour % 12 {
                0 => 12,
                h => h,
            };
            let ampm = if c.hour < 12 { "AM" } else { "PM" };
            format!("{h}:{:02}{secs} {ampm}", c.minute)
        } else {
            format!("{:02}:{:02}{secs}", c.hour, c.minute)
        }
    }

    /// `2:32 PM IST`: step times, corrections, reopen lines.
    pub fn time(&self, stamp: &Stamp) -> String {
        format!("{} {}", self.clock(stamp, false), self.zone(stamp))
    }

    /// `2:32:08 PM IST`: figure captions.
    pub fn time_s(&self, stamp: &Stamp) -> String {
        format!("{} {}", self.clock(stamp, true), self.zone(stamp))
    }

    /// `18 Dec 2026, 2:32 PM IST`: Recent runs and the report cover.
    pub fn date_time(&self, stamp: &Stamp) -> String {
        let c = local(stamp);
        let month = MONTHS.get((c.month as usize).saturating_sub(1)).copied().unwrap_or("?");
        format!("{} {month} {}, {}", c.day, c.year, self.time(stamp))
    }

    /// `18 Dec 2026, 2:32:08 PM IST`: the stamp on report images.
    pub fn date_time_s(&self, stamp: &Stamp) -> String {
        let c = local(stamp);
        let month = MONTHS.get((c.month as usize).saturating_sub(1)).copied().unwrap_or("?");
        format!("{} {month} {}, {}", c.day, c.year, self.time_s(stamp))
    }

    /// `Time zone: IST (UTC+05:30)` for the report summary.
    pub fn zone_line(&self, stamp: &Stamp) -> String {
        let utc = format!("UTC{}", offset(stamp.utc_offset_min));
        let z = self.zone(stamp);
        if z == utc {
            format!("Time zone: {utc}")
        } else {
            format!("Time zone: {z} ({utc})")
        }
    }
}

/// `IST`, `PST`, `CET`: letters only. `GMT+5:30` and the like are not
/// names, so the formatter shows `UTC+05:30` instead.
pub fn is_zone_abbreviation(label: &str) -> bool {
    (2..=5).contains(&label.len()) && label.chars().all(|c| c.is_ascii_uppercase()) && !matches!(label, "GMT" | "UTC")
}

/// True for a Windows time pattern (`LOCALE_STIMEFORMAT`) with a 12-hour
/// field (`h`), ignoring quoted literals.
pub fn windows_pattern_is_12h(pattern: &str) -> bool {
    let mut quoted = false;
    for c in pattern.chars() {
        match c {
            '\'' => quoted = !quoted,
            'h' if !quoted => return true,
            _ => {}
        }
    }
    false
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

    #[test]
    fn windows_patterns_and_zone_names() {
        assert!(windows_pattern_is_12h("h:mm:ss tt"));
        assert!(!windows_pattern_is_12h("HH:mm:ss"));
        assert!(!windows_pattern_is_12h("HH'h'mm"), "quoted literal");
        assert!(is_zone_abbreviation("IST") && is_zone_abbreviation("CEST"));
        assert!(!is_zone_abbreviation("GMT+5:30") && !is_zone_abbreviation("GMT") && !is_zone_abbreviation(""));
    }

    #[test]
    fn twelve_and_twenty_four_hour_styles_ec_f1() {
        let s = st(1_797_585_068_000, 330); // 14:41:08 +05:30
        let ist12 = TimeStyle {
            hour12: true,
            zone_label: Some("IST".into()),
            offset_min: 330,
        };
        let ist24 = TimeStyle {
            hour12: false,
            ..ist12.clone()
        };
        assert_eq!(ist12.time(&s), "2:41 PM IST");
        assert_eq!(ist24.time(&s), "14:41 IST");
        assert_eq!(ist12.time_s(&s), "2:41:08 PM IST");
        assert_eq!(ist24.date_time(&s), "18 Dec 2026, 14:41 IST");
        assert_eq!(ist12.zone_line(&s), "Time zone: IST (UTC+05:30)");
        // Midnight and noon in 12-hour style.
        let midnight = st(1_797_532_200_000, 330); // 2026-12-18 00:00 +05:30
        assert_eq!(ist12.clock(&midnight, false), "12:00 AM");
        assert_eq!(ist12.clock(&st(1_797_575_400_000, 330), false), "12:00 PM");
        // A stamp from another offset never borrows the current zone name.
        let travel = st(1_797_585_068_000, -300);
        assert_eq!(ist12.time(&travel), "4:11 AM UTC-05:00");
        let plain = TimeStyle::default();
        assert_eq!(plain.time(&s), "14:41 UTC+05:30");
        assert_eq!(plain.zone_line(&s), "Time zone: UTC+05:30");
    }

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
