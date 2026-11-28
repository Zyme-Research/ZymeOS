//! How many threads a picture runs on, one rule for both engines ([414]).
//!
//! The count is the caller's ([`resolve`]: `--threads`, the app's setting),
//! else `RAYON_NUM_THREADS` (blendbench's `threads`, which holds both
//! engines to one count), else [`default_for`] the machine's physical cores:
//! half of them, at least 1 and at most [`MOST_BY_DEFAULT`].
//!
//! *Why half, not all:* on the author's G15 (8 cores, 16 threads) a picture
//! on ONNX Runtime took the same time at 4 threads as at its default of one
//! per core, with every core at 100% there and a light load at 4; the
//! desktop's measurements (`apps/lite.md` §6) were all taken at 4 of 12.
//! The UNet waits on memory more than on arithmetic, so threads past a few
//! add load and heat, not speed, and fewer loaded cores hold a higher clock.
//! The cap keeps a many-core machine from the same waste; the bench can
//! move both numbers, here alone.

use std::sync::atomic::{AtomicBool, Ordering};

/// The most threads the default ever gives, whatever the machine.
pub const MOST_BY_DEFAULT: usize = 8;

/// The default for a machine with `physical` cores: half, at least 1 and
/// at most [`MOST_BY_DEFAULT`] (4 on an 8-core laptop, 6 on a 12-core
/// desktop).
pub fn default_for(physical: usize) -> usize {
    (physical / 2).clamp(1, MOST_BY_DEFAULT)
}

/// The machine's physical cores, by `num_cpus`, the count candle itself
/// starts from when `RAYON_NUM_THREADS` is unset (it reads the environment
/// first, so its own function can't be asked for the cores alone).
pub fn physical_cores() -> usize {
    num_cpus::get_physical().max(1)
}

/// The thread count to run on: `chosen` when it is 1 or more, else
/// `RAYON_NUM_THREADS` when it holds one, else [`default_for`] the
/// machine's [`physical_cores`].
pub fn resolve(chosen: Option<usize>) -> usize {
    resolve_with(chosen, std::env::var("RAYON_NUM_THREADS").ok().as_deref(), physical_cores)
}

/// [`resolve`] with the environment's value and the core count given.
fn resolve_with(chosen: Option<usize>, from_env: Option<&str>, physical: impl FnOnce() -> usize) -> usize {
    chosen
        .filter(|&threads| threads > 0)
        .or_else(|| from_env.and_then(|text| text.trim().parse().ok()).filter(|&threads| threads > 0))
        .unwrap_or_else(|| default_for(physical()))
}

/// Holds candle to `threads`. candle reads its count from
/// `RAYON_NUM_THREADS` alone, at each matrix product and once for each of
/// its thread pools (made at its first parallel operation), so the count
/// goes into the environment, and only when it isn't there already.
///
/// *Once a process:* candle's pools keep the size they were made with, so
/// only the first call does anything; a later one, from any thread, writes
/// nothing. The ONNX Runtime engine takes each load's count as given.
///
/// [`Engine::load_with`](crate::Engine::load_with) calls it. The app
/// ([404]) calls it itself first thing, on its main thread, before Qt, its
/// workers or an engine exist, so the environment is never written while
/// another thread may read it; a Threads changed later reaches candle at
/// the app's next start.
pub fn hold_candle_to(threads: usize) {
    if HELD.swap(true, Ordering::SeqCst) {
        return;
    }
    let wanted = threads.max(1).to_string();
    if std::env::var("RAYON_NUM_THREADS").ok().as_deref() == Some(wanted.as_str()) {
        return;
    }
    // SAFETY: setting a variable races only with another thread reading or
    // writing the environment at the same moment, and this writes once a
    // process at most. `zyme-lite --run`, `--fetch` and `--bench` load on
    // their main thread before they start any other; the app calls this on
    // its main thread before it starts anything else.
    unsafe { std::env::set_var("RAYON_NUM_THREADS", wanted) };
}

/// Whether [`hold_candle_to`] has run in this process.
static HELD: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_half_the_cores_from_1_to_8() {
        assert_eq!(default_for(0), 1);
        assert_eq!(default_for(1), 1);
        assert_eq!(default_for(2), 1);
        assert_eq!(default_for(4), 2);
        assert_eq!(default_for(8), 4, "the G15");
        assert_eq!(default_for(12), 6, "the Ryzen desktop");
        assert_eq!(default_for(16), 8);
        assert_eq!(default_for(64), MOST_BY_DEFAULT);
    }

    #[test]
    fn a_chosen_count_beats_the_environment_which_beats_the_default() {
        let cores = || 12;
        assert_eq!(resolve_with(Some(2), Some("3"), cores), 2);
        assert_eq!(resolve_with(None, Some("3"), cores), 3);
        assert_eq!(resolve_with(None, Some(" 5\n"), cores), 5);
        assert_eq!(resolve_with(None, None, cores), 6);
        // Nothing usable falls through to the next.
        assert_eq!(resolve_with(Some(0), Some("0"), cores), 6);
        assert_eq!(resolve_with(Some(0), Some("many"), cores), 6);
        assert_eq!(resolve_with(None, Some(""), || 8), 4);
    }

    #[test]
    fn the_core_count_is_never_zero() {
        assert!(physical_cores() >= 1);
        assert!(resolve(None) >= 1);
    }
}
