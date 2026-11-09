//! Frame pacing ([178], `core/performance.md` rule 5): at most one frame per
//! displayed frame, and never one Qt hasn't had the chance to paint.
//!
//! Slint's Qt backend has no rendering notifier, so the pace is derived
//! from how it paints. Setting an image asks Qt for an update
//! (`QWindow::requestUpdate`), which Qt delivers on its own clock: after
//! `QT_QPA_UPDATE_IDLE_TIME` (5 ms by default) on X11 and offscreen, at the
//! compositor's next frame callback on Wayland. Qt's timers fire in the
//! order they fall due, and its paint runs on the same thread as the
//! canvas. So a frame waits for both:
//!
//! - **`INTERVAL`** (16.7 ms, 60 frames a second, rule 1) since the last
//!   frame began, so frames come no faster than the screen shows them;
//! - **`ROOM`** (6 ms) since the last image was handed over, so Qt's
//!   update falls due, and paints, before the next frame starts.
//!
//! Moves keep arriving meanwhile and are stamped as they come (rule 5: none
//! dropped); the frame draws them all. One canvas per window and one window
//! a thread, so the pace is the thread's.

use std::cell::Cell;
use std::time::{Duration, Instant};

/// A displayed frame at 60 frames a second.
pub const INTERVAL: Duration = Duration::from_micros(16_667);

/// Room for Qt's update after a handoff: its default update interval
/// (`QT_QPA_UPDATE_IDLE_TIME`, 5 ms) and a millisecond, Slint's timers'
/// grain.
pub const ROOM: Duration = Duration::from_millis(6);

#[derive(Clone, Copy, Default)]
struct Pace {
    /// A frame is asked for and not yet begun.
    pending: bool,
    /// When the last frame began.
    began: Option<Instant>,
    /// When the last image was handed over.
    handed: Option<Instant>,
}

thread_local! {
    static PACE: Cell<Pace> = const { Cell::new(Pace { pending: false, began: None, handed: None }) };
}

/// How long a frame asked for at `now` waits: `INTERVAL` after the last
/// one began and `ROOM` after the last handoff, whichever is later.
pub fn delay(now: Instant, began: Option<Instant>, handed: Option<Instant>) -> Duration {
    let after =
        |at: Option<Instant>, by: Duration| at.map_or(Duration::ZERO, |at| (at + by).saturating_duration_since(now));
    after(began, INTERVAL).max(after(handed, ROOM))
}

/// A frame is wanted: how long to wait before drawing it, or `None` if one
/// is already on its way (it will draw this one's changes too).
pub fn ask() -> Option<Duration> {
    PACE.with(|pace| {
        let mut p = pace.get();
        if p.pending {
            return None;
        }
        p.pending = true;
        pace.set(p);
        Some(delay(Instant::now(), p.began, p.handed))
    })
}

/// The frame asked for is beginning (or was called off: `ask` may ask
/// again).
pub fn begin() {
    PACE.with(|pace| pace.set(Pace { pending: false, began: Some(Instant::now()), ..pace.get() }));
}

/// The frame asked for won't be drawn this time (the canvas was busy), so
/// another may be asked for.
pub fn cancel() {
    PACE.with(|pace| pace.set(Pace { pending: false, ..pace.get() }));
}

/// An image was handed to the window: by a frame, or by a redraw outside
/// one (a key's, an undo's).
pub fn handed() {
    PACE.with(|pace| pace.set(Pace { handed: Some(Instant::now()), ..pace.get() }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_waits_for_the_interval_and_for_qt_s_paint() {
        let now = Instant::now();
        assert_eq!(delay(now, None, None), Duration::ZERO, "the first frame goes at once");
        let ms = Duration::from_millis;
        // A quick frame: the interval since it began holds the next back.
        let wait = delay(now + ms(4), Some(now), Some(now + ms(3)));
        assert_eq!(wait, INTERVAL - ms(4));
        // A slow one: Qt's room after its handoff does.
        assert_eq!(delay(now + ms(20), Some(now), Some(now + ms(20))), ROOM);
        assert_eq!(delay(now + ms(40), Some(now), Some(now + ms(20))), Duration::ZERO, "long since");
    }

    #[test]
    fn one_frame_is_asked_for_at_a_time() {
        assert!(ask().is_some());
        assert!(ask().is_none(), "one on its way");
        begin();
        handed();
        let wait = ask().expect("asked again");
        assert!(wait > Duration::ZERO && wait <= INTERVAL, "{wait:?}");
        cancel();
        assert!(ask().is_some(), "called off, asked again");
        cancel();
    }
}
