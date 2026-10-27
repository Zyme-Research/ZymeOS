//! The time stamp in the names of the files an app writes into its output
//! folder: `<source>-<stamp>…`, `YYYYMMDD-HHMMSS` in UTC (there's no time
//! zone crate in the workspace). Shotgun's crops and Matte's cut-outs both
//! carry it, so what one run wrote sorts together. Z's Export as PNG too,
//! which also takes the rest of the convention from here: a stamp already
//! taken moves on to `-2`, `-3`… (`unclaimed`), and a file is written whole
//! beside its place and renamed in (`write_whole`).

use std::fs;
use std::io;
use std::path::Path;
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

/// `stamp` as it is if `taken` says it's free, else the first of
/// `<stamp>-2`, `<stamp>-3`… that is: two writes in one second never
/// overwrite.
pub fn unclaimed(stamp: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(stamp) {
        return stamp.to_owned();
    }
    (2u32..).map(|n| format!("{stamp}-{n}")).find(|stamp| !taken(stamp)).unwrap_or_default()
}

/// Writes `bytes` as `file`, whole: into a hidden file beside it named for
/// this process, then renamed in (as `io.json` is written), so a folder
/// watcher never sees half a file.
pub fn write_whole(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = file.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let beside = file.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    fs::write(&beside, bytes)?;
    fs::rename(&beside, file).inspect_err(|_| {
        let _ = fs::remove_file(&beside);
    })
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
    use super::*;

    #[test]
    fn stamps_read_as_dates() {
        assert_eq!(stamp(0), "19700101-000000");
        assert_eq!(stamp(951_782_400), "20000229-000000");
        // 2026-10-25 13:45:07 UTC.
        assert_eq!(stamp(1_792_935_907), "20261025-134507");
    }

    #[test]
    fn a_taken_stamp_moves_on() {
        assert_eq!(unclaimed("s", |_| false), "s");
        assert_eq!(unclaimed("s", |s| s == "s"), "s-2");
        assert_eq!(unclaimed("s", |s| s == "s" || s == "s-2"), "s-3");
    }

    #[test]
    fn a_whole_write_leaves_nothing_beside() {
        let dir = std::env::temp_dir().join(format!("zyme-io-stamp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("a.png");
        write_whole(&file, b"bytes").expect("write");
        assert_eq!(fs::read(&file).expect("read"), b"bytes");
        assert_eq!(fs::read_dir(&dir).expect("list").count(), 1, "no temp file left");
        let _ = fs::remove_dir_all(&dir);
    }
}
