//! What every brush shares: its settings, the dab's shape and where dabs
//! fall along a stroke. Ported from Zyme Draw's stroke engine (`brushCore.js`).

/// A dab's alpha at distance `d` from its centre, for radius `r`. Soft dabs
/// keep a solid core of `0.25 × (1 − softness)` of the radius and fall off
/// as `(1 − t)^(1 + 2 × softness)` beyond it; a softness of 0 is a hard,
/// antialiased disc.
pub(crate) fn dab_alpha(d: f32, r: f32, softness: f32) -> f32 {
    if softness <= 0.0 {
        return (r - d + 0.5).clamp(0.0, 1.0);
    }
    let t = d / r;
    if t >= 1.0 {
        return 0.0;
    }
    let core = 0.25 * (1.0 - softness);
    if t <= core {
        return 1.0;
    }
    (1.0 - (t - core) / (1.0 - core)).powf(1.0 + 2.0 * softness)
}

/// A dab's falloff for one stroke, looked up instead of worked out per
/// pixel ([180]): `dab_alpha` once per entry of a table over the
/// distance, read between its two nearest entries. A hard dab's edge is
/// a straight ramp and is worked out as it is.
pub(crate) struct Falloff {
    r: f32,
    softness: f32,
    /// `dab_alpha` at `i / STEPS` of the radius, one past the edge.
    table: Vec<f32>,
    /// Entries per pixel of distance.
    scale: f32,
    /// The squared distance past which a dab has no alpha.
    reach: f32,
}

/// The table's entries across the radius. 4096 puts a soft dab's
/// error from reading between them under 10⁻⁵ of full, far below
/// one 8-bit step at any size.
const STEPS: usize = 4096;

impl Falloff {
    pub(crate) fn new(r: f32, softness: f32) -> Falloff {
        let r = r.max(f32::MIN_POSITIVE);
        let (table, reach) = if softness <= 0.0 {
            (Vec::new(), (r + 0.5) * (r + 0.5))
        } else {
            ((0..=STEPS + 1).map(|i| dab_alpha(i as f32 * r / STEPS as f32, r, softness)).collect(), r * r)
        };
        Falloff { r, softness, table, scale: STEPS as f32 / r, reach }
    }

    /// The alpha at squared distance `d2` from the dab's centre.
    #[inline]
    pub(crate) fn at(&self, d2: f32) -> f32 {
        if d2 >= self.reach {
            return 0.0;
        }
        let d = d2.sqrt();
        if self.softness <= 0.0 {
            return (self.r - d + 0.5).clamp(0.0, 1.0);
        }
        let at = d * self.scale;
        let i = (at as usize).min(STEPS);
        let (low, high) = (self.table[i], self.table[i + 1]);
        low + (high - low) * (at - i as f32)
    }
}

/// The most threads a dab's rows split into: `zyme_format`'s flatten's
/// cap, so a dab and a flatten never ask for more of the machine than
/// the other.
const MAX_THREADS: usize = 8;

/// The fewest pixels worth a thread of their own, as the flatten's bands:
/// a smaller dab is drawn on the calling thread.
const BAND_PIXELS: usize = 64 * 1024;

/// Runs `work` on each of `rows` (anything a band is made of: a row of
/// pixels, a row of tiles), split into bands on threads of their own,
/// the way `zyme_format`'s flatten bands a canvas ([180]). `pixels` is
/// how many pixels a row has, so each band has enough to be worth its
/// thread; threads are spawned per call, as the flatten's are.
pub(crate) fn in_bands<R: Send>(mut rows: Vec<R>, pixels: usize, work: impl Fn(R) + Sync) {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(MAX_THREADS));
    let per_band = rows.len().div_ceil(threads).max(BAND_PIXELS.div_ceil(pixels.max(1)));
    if rows.len() <= per_band {
        rows.into_iter().for_each(work);
        return;
    }
    let work = &work;
    std::thread::scope(|scope| {
        while !rows.is_empty() {
            let band: Vec<R> = rows.drain(..per_band.min(rows.len())).collect();
            scope.spawn(move || band.into_iter().for_each(work));
        }
    });
}

/// Places dabs every `interval` pixels along the pointer's path, carrying the
/// distance over between pointer events so spacing doesn't depend on how
/// fast they arrive.
pub(crate) struct Spacing {
    interval: f32,
    last: Option<(f32, f32)>,
    /// Distance travelled since the last dab.
    since: f32,
}

impl Spacing {
    pub(crate) fn new(interval: f32) -> Spacing {
        Spacing { interval: interval.max(1.0), last: None, since: 0.0 }
    }

    /// Moves to (`x`, `y`), calling `dab` at each place a dab falls. The
    /// first point is always a dab.
    pub(crate) fn to(&mut self, x: f32, y: f32, mut dab: impl FnMut(f32, f32)) {
        let Some((lx, ly)) = self.last else {
            self.last = Some((x, y));
            dab(x, y);
            return;
        };
        let (dx, dy) = (x - lx, y - ly);
        let length = dx.hypot(dy);
        if length == 0.0 {
            return;
        }
        let mut at = self.interval - self.since;
        while at <= length {
            dab(lx + dx * at / length, ly + dy * at / length);
            at += self.interval;
        }
        self.since = length - (at - self.interval);
        self.last = Some((x, y));
    }
}

/// The brush sizes, in screen pixels: one range for the slider, the keys and
/// Shift + drag (`core/app-feel.md` §3.3). An app's size slider carries the
/// same two numbers.
pub(crate) const MIN_SIZE: f32 = 6.0;
pub(crate) const MAX_SIZE: f32 = 300.0;

/// A brush's settings, fixed for the length of a stroke.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Diameter: in screen pixels as the panel holds it, in canvas pixels
    /// once a stroke has taken it (`Canvas::stroke_settings`).
    pub size: f32,
    /// 0 is a hard edge, 1 a soft falloff from near the centre.
    pub softness: f32,
    /// How far a stroke goes towards its effect: blur's and noise's
    /// intensity, erase's depth, smudge's pickup.
    pub strength: f32,
    /// Blur only: the blur's radius (its Gaussian sigma) in canvas pixels.
    pub radius: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dabs_are_solid_inside_and_clear_outside() {
        assert_eq!(dab_alpha(0.0, 10.0, 0.5), 1.0);
        assert_eq!(dab_alpha(10.0, 10.0, 0.5), 0.0);
        assert!(dab_alpha(6.0, 10.0, 0.5) < dab_alpha(3.0, 10.0, 0.5));
        assert_eq!(dab_alpha(5.0, 10.0, 0.0), 1.0);
        assert_eq!(dab_alpha(11.0, 10.0, 0.0), 0.0);
    }

    #[test]
    fn the_falloff_table_is_the_falloff() {
        for (r, softness) in [(3.0, 0.5), (12.5, 0.2), (238.0, 0.5), (238.0, 1.0), (40.0, 0.0), (0.7, 0.3)] {
            let falloff = Falloff::new(r, softness);
            let mut most = 0.0f32;
            for i in 0..4000 {
                let d = i as f32 * (r + 2.0) / 4000.0;
                most = most.max((falloff.at(d * d) - dab_alpha(d, r, softness)).abs());
            }
            assert!(most < 2e-4, "radius {r}, softness {softness}: off by {most}");
        }
    }

    #[test]
    fn bands_cover_every_row_once() {
        for rows in [1, 7, 300, 5000] {
            let seen: Vec<std::sync::atomic::AtomicU32> = (0..rows).map(|_| 0.into()).collect();
            in_bands((0..rows).collect(), 100, |row| {
                seen[row].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            });
            assert!(seen.iter().all(|count| count.load(std::sync::atomic::Ordering::Relaxed) == 1));
        }
    }

    #[test]
    fn spacing_is_even_however_the_events_fall() {
        let mut dabs = Vec::new();
        let mut spacing = Spacing::new(10.0);
        for x in [0.0, 3.0, 4.0, 25.0, 31.0] {
            spacing.to(x, 0.0, |x, _| dabs.push(x));
        }
        assert_eq!(dabs, [0.0, 10.0, 20.0, 30.0]);
    }
}
