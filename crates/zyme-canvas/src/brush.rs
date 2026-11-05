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
    fn spacing_is_even_however_the_events_fall() {
        let mut dabs = Vec::new();
        let mut spacing = Spacing::new(10.0);
        for x in [0.0, 3.0, 4.0, 25.0, 31.0] {
            spacing.to(x, 0.0, |x, _| dabs.push(x));
        }
        assert_eq!(dabs, [0.0, 10.0, 20.0, 30.0]);
    }
}
