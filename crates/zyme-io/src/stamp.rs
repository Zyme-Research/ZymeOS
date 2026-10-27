//! The time stamp in the names of the files an app writes into its output
//! folder: `<source>-<stamp>…`, `YYYYMMDD-HHMMSS` in UTC (there's no time
//! zone crate in the workspace). Shotgun's crops and Matte's cut-outs both
//! carry it, so what one run wrote sorts together.

use std::time::{SystemTime, UNIX_EPOCH};

/// Now as a stamp for file names, `YYYYMMDD-HHMMSS`, in UTC.
pub fn stamp_now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    stamp(secs)
}

/// `secs` since the Unix epoch as `YYYYMMDD-HHMMSS`, in UTC.
pub fn stamp(secs: u64) -> String {
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let (year, month, day) = civil(days as i64);
    format!("{year:04}{month:02}{day:02}-{:02}{:02}{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// Days since 1970-01-01 as a proleptic Gregorian date (Howard Hinnant's
/// `civil_from_days`).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::stamp;

    #[test]
    fn stamps_read_as_dates() {
        assert_eq!(stamp(0), "19700101-000000");
        assert_eq!(stamp(951_782_400), "20000229-000000");
        // 2026-10-25 13:45:07 UTC.
        assert_eq!(stamp(1_792_935_907), "20261025-134507");
    }
}
