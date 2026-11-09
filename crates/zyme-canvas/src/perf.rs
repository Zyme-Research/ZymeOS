//! Frame timings (`core/performance.md`): where a frame's time goes, for the
//! timing log an app writes with `ZYME_PERF=1` and for Z's `--bench`.
//!
//! Off (the default), every call here is one branch on a relaxed atomic and
//! nothing else: no clock is read, nothing is stored. Switched on, the
//! canvas adds what each phase took to a tally on the UI thread:
//! - **stamp**: the pointer's moves (`Canvas::pointer_moved`, which stamps a
//!   brush, moves a layer or pans), and a press's `pointer_down`;
//! - **preview**: a warp's, a resize's, a turn's or Quick's preview, at the
//!   frame (`Canvas::frame`);
//! - **flatten**: the layers flattened where they changed (`Piece::redraw`);
//! - **paint**: the view sampled from the flattened canvas and its
//!   halvings, which it brings up to date first, and the image made of it
//!   (`Piece::redraw`, `view`);
//! - **hand**: the image set on the window (`CanvasState.canvas`) with the
//!   camera it was made for. Slint's Qt backend converts it to a `QPixmap`
//!   only when it paints, so that cost lands in the interval, not here.
//!
//! [`frame`] closes a row: it takes the tally, writes it to the log (if one
//! is open) with the time since the previous row, and keeps it for the
//! benchmark (if it asked, [`keep`]). The glue closes one per drawn frame
//! (a pan's and a wheel's zoom too, since [178]); Z closes one at a press
//! and a release. A redraw
//! outside them (a key's, an undo's) lands in the next row.

use std::cell::{Cell, RefCell};
use std::fs::{self, File};
use std::io::{self, LineWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The log's first line: its columns.
pub const HEADER: &str =
    "time_ms\taction\tevents\tstamp_ms\tpreview_ms\tflatten_ms\tpaint_ms\thand_ms\twork_ms\tinterval_ms";

static ON: AtomicBool = AtomicBool::new(false);

thread_local! {
    static TALLY: Cell<Tally> = const { Cell::new(Tally::ZERO) };
    static LOG: RefCell<Option<Log>> = const { RefCell::new(None) };
    /// The rows kept for the benchmark, while it keeps them.
    static KEPT: RefCell<Option<Vec<Tally>>> = const { RefCell::new(None) };
    /// When the last row closed.
    static LAST: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// The timings are being taken.
#[inline]
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Starts taking them, for the rest of the process.
pub fn switch_on() {
    ON.store(true, Ordering::Relaxed);
}

/// What one row adds up: the pointer events since the last row and the
/// time spent in each phase.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub events: u32,
    pub stamp: Duration,
    pub preview: Duration,
    pub flatten: Duration,
    pub paint: Duration,
    pub hand: Duration,
}

impl Tally {
    const ZERO: Tally = Tally {
        events: 0,
        stamp: Duration::ZERO,
        preview: Duration::ZERO,
        flatten: Duration::ZERO,
        paint: Duration::ZERO,
        hand: Duration::ZERO,
    };

    /// All of the app's own work in the row.
    pub fn work(&self) -> Duration {
        self.stamp + self.preview + self.flatten + self.paint + self.hand
    }

    /// The row as the log writes it, `time` since the log opened and
    /// `interval` since the previous row.
    pub fn row(&self, time: Duration, action: &str, interval: Duration) -> String {
        let ms = |d: Duration| format!("{:.3}", d.as_secs_f64() * 1000.0);
        [
            ms(time),
            action.replace(['\t', '\n'], " "),
            self.events.to_string(),
            ms(self.stamp),
            ms(self.preview),
            ms(self.flatten),
            ms(self.paint),
            ms(self.hand),
            ms(self.work()),
            ms(interval),
        ]
        .join("\t")
    }
}

/// A phase of a frame (the module's doc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Stamp,
    Preview,
    Flatten,
    Paint,
    Hand,
}

/// Now, if the timings are on: hand it to [`add`] when the phase ends.
#[inline]
pub fn start() -> Option<Instant> {
    if on() { Some(Instant::now()) } else { None }
}

/// The time since `started` (from [`start`]) goes to `phase`.
#[inline]
pub fn add(phase: Phase, started: Option<Instant>) {
    if let Some(started) = started {
        let spent = started.elapsed();
        TALLY.with(|tally| {
            let mut t = tally.get();
            match phase {
                Phase::Stamp => t.stamp += spent,
                Phase::Preview => t.preview += spent,
                Phase::Flatten => t.flatten += spent,
                Phase::Paint => t.paint += spent,
                Phase::Hand => t.hand += spent,
            }
            tally.set(t);
        });
    }
}

/// A pointer event came, if the timings are on.
#[inline]
pub fn event() {
    if on() {
        TALLY.with(|tally| {
            let mut t = tally.get();
            t.events += 1;
            tally.set(t);
        });
    }
}

/// Closes a row, if the timings are on: `action` (called only then) names
/// what was under way. The tally starts again from nothing.
#[inline]
pub fn frame(action: impl FnOnce() -> String) {
    if on() {
        close(&action());
    }
}

fn close(action: &str) {
    let tally = TALLY.with(|tally| tally.replace(Tally::ZERO));
    let now = Instant::now();
    let interval = LAST.with(|last| last.replace(Some(now))).map_or(Duration::ZERO, |last| now - last);
    LOG.with(|log| {
        if let Some(log) = log.borrow_mut().as_mut() {
            let row = tally.row(now - log.opened, action, interval);
            // A full disk loses rows, never the frame.
            let _ = writeln!(log.out, "{row}");
        }
    });
    KEPT.with(|kept| {
        if let Some(kept) = kept.borrow_mut().as_mut() {
            kept.push(tally);
        }
    });
}

/// An open timing log.
struct Log {
    /// Line-buffered: a row is on disk as soon as it's written, however
    /// the app ends.
    out: LineWriter<File>,
    opened: Instant,
}

/// Opens the timing log `file` (its folder made if it's missing), writes
/// its header, and switches the timings on.
pub fn open_log(file: &Path) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut out = LineWriter::new(File::create(file)?);
    writeln!(out, "{HEADER}")?;
    LOG.with(|log| *log.borrow_mut() = Some(Log { out, opened: Instant::now() }));
    switch_on();
    Ok(())
}

/// Keeps every row from now on, for [`kept`] (the benchmark's), or stops.
pub fn keep(keeping: bool) {
    KEPT.with(|kept| *kept.borrow_mut() = keeping.then(Vec::new));
}

/// The rows kept since the last call, drained.
pub fn kept() -> Vec<Tally> {
    KEPT.with(|kept| kept.borrow_mut().as_mut().map(std::mem::take).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_has_every_column() {
        let tally = Tally {
            events: 3,
            stamp: Duration::from_micros(1500),
            preview: Duration::ZERO,
            flatten: Duration::from_millis(4),
            paint: Duration::from_millis(2),
            hand: Duration::from_micros(10),
        };
        let row = tally.row(Duration::from_millis(1234), "blur\tstroke", Duration::from_millis(16));
        assert_eq!(row, "1234.000\tblur stroke\t3\t1.500\t0.000\t4.000\t2.000\t0.010\t7.510\t16.000");
        assert_eq!(row.split('\t').count(), HEADER.split('\t').count());
    }

    /// Switched on (for the rest of this test thread's process), the phases
    /// add up in the tally, a row takes it, and the log and the kept rows
    /// both get it.
    #[test]
    fn rows_go_to_the_log_and_the_kept() {
        let dir = std::env::temp_dir().join(format!("zyme-perf-{}", std::process::id()));
        let file = dir.join("nested").join("z-test.tsv");
        open_log(&file).expect("opened");
        assert!(on());
        keep(true);
        event();
        event();
        add(Phase::Flatten, Some(Instant::now()));
        frame(|| "erase".to_owned());
        frame(|| "pan".to_owned());
        let kept = kept();
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].events, 2);
        assert_eq!(kept[1], Tally::ZERO, "a row starts the tally again");
        assert!(super::kept().is_empty(), "drained");
        keep(false);
        let log = fs::read_to_string(&file).expect("written");
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], HEADER);
        assert_eq!(lines[1].split('\t').nth(1), Some("erase"));
        assert_eq!(lines[2].split('\t').nth(1), Some("pan"));
        LOG.with(|log| *log.borrow_mut() = None);
        let _ = fs::remove_dir_all(dir);
    }
}
