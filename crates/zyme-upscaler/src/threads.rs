//! How many threads a picture runs on: Zyme Lite's rule ([414]), the same
//! for both engines.
//!
//! The count is the caller's ([`resolve`]: `--threads`, later the window's
//! setting), else `RAYON_NUM_THREADS` (the one variable Zyme Lite's bench
//! holds every engine to), else [`default_for`] the machine's physical
//! cores: half of them, at least 1 and at most [`MOST_BY_DEFAULT`].
//!
//! *Why half, not every core:* ONNX Runtime on this model gains little
//! past a few threads (`apps/upscaler.md` §6), as on Zyme Lite's UNet, and
//! the rest is load and heat. *Why a copy of Zyme Lite's and not a
//! dependency on it:* the rule is three lines, and `zyme-lite` brings
//! candle, Slint and a downloader the Upscaler has no use for.

/// The most threads the default ever gives, whatever the machine.
pub const MOST_BY_DEFAULT: usize = 8;

/// The default for a machine with `physical` cores: half, at least 1 and
/// at most [`MOST_BY_DEFAULT`] (4 on an 8-core laptop, 6 on a 12-core
/// desktop).
pub fn default_for(physical: usize) -> usize {
    (physical / 2).clamp(1, MOST_BY_DEFAULT)
}

/// The machine's physical cores, by `num_cpus`, as Zyme Lite counts them.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_half_the_cores_from_1_to_8() {
        assert_eq!(default_for(0), 1);
        assert_eq!(default_for(1), 1);
        assert_eq!(default_for(4), 2);
        assert_eq!(default_for(8), 4);
        assert_eq!(default_for(12), 6);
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
        assert_eq!(resolve_with(Some(0), Some("0"), cores), 6);
        assert_eq!(resolve_with(Some(0), Some("many"), cores), 6);
        assert!(resolve(None) >= 1);
    }
}
