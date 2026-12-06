//! Timestamps are stored as Unix milliseconds (i64). These helpers avoid a
//! date library dependency for the few places that need a calendar date.

use std::time::{SystemTime, UNIX_EPOCH};

pub type Millis = i64;

pub const MINUTE: Millis = 60_000;
pub const HOUR: Millis = 60 * MINUTE;
pub const DAY: Millis = 24 * HOUR;

pub fn now_ms() -> Millis {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as Millis)
        .unwrap_or(0)
}

/// UTC calendar date (year, month, day) for a timestamp.
/// Algorithm from Howard Hinnant's `civil_from_days`.
pub fn utc_date(ms: Millis) -> (i64, u32, u32) {
    let z = ms.div_euclid(DAY) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `YYYY-MM-DD` for file names.
pub fn date_stamp(ms: Millis) -> String {
    let (y, m, d) = utc_date(ms);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_dates() {
        assert_eq!(utc_date(0), (1970, 1, 1));
        // 2026-12-07T00:00:00Z
        assert_eq!(utc_date(1_796_601_600_000), (2026, 12, 7));
        assert_eq!(date_stamp(951_782_400_000), "2000-02-29");
    }
}
