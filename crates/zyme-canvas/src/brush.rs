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

/// A mask tip ([185]) scaled to one stroke's size: a brush designer's
/// mask (`core/brush-format.md`, white full effect) fitted to the brush's
/// diameter on its longer side, once at the press, and read per pixel
/// where a round dab reads its `Falloff`. Kept at 0–1 in `f32`, so the
/// mask's 16 bits survive to the dab; a pixel's value is read between its
/// four nearest, so a dab between pixels moves smoothly.
pub(crate) struct Scaled {
    /// Its own pixels across and down, without the clear border.
    width: usize,
    height: usize,
    /// The table, a clear pixel round its edge so a read never leaves it.
    table: Vec<f32>,
    /// Its footprint on the layer, in layer pixels, and its own pixels per
    /// layer pixel each way.
    half: (f32, f32),
    scale: (f32, f32),
    /// The size it was scaled to, for the canvas's cache.
    pub(crate) size: f32,
}

impl Scaled {
    /// `stencil` fitted to `size` layer pixels on its longer side, the
    /// shorter in proportion: box-averaged down through its halvings and
    /// sampled from the nearest, as a shape's thumbnail is.
    pub(crate) fn new(stencil: &crate::shapes::Stencil, size: f32) -> Scaled {
        let size = size.max(1.0);
        let aspect = stencil.aspect();
        let (fw, fh) = if aspect >= 1.0 { (size, size / aspect) } else { (size * aspect, size) };
        let (fw, fh) = (fw.max(1.0), fh.max(1.0));
        let (width, height) = (fw.ceil() as usize, fh.ceil() as usize);
        let fitted = stencil.fitted(width as u32, height as u32);
        let stride = width + 2;
        let mut table = vec![0.0; stride * (height + 2)];
        for (row, from) in table.chunks_exact_mut(stride).skip(1).zip(fitted.chunks_exact(width)) {
            row[1..=width].copy_from_slice(from);
        }
        Scaled {
            width,
            height,
            table,
            half: (fw / 2.0, fh / 2.0),
            scale: (width as f32 / fw, height as f32 / fh),
            size,
        }
    }

    /// The tip's alpha (dx, dy) layer pixels from its centre.
    #[inline]
    fn at(&self, dx: f32, dy: f32) -> f32 {
        // In the table's own pixels, its first pixel's centre at 1 (past
        // the border); clear beyond the pixels next to its edge.
        let x = (dx + self.half.0) * self.scale.0 + 0.5;
        let y = (dy + self.half.1) * self.scale.1 + 0.5;
        if !(x >= 0.0 && y >= 0.0 && x < (self.width + 1) as f32 && y < (self.height + 1) as f32) {
            return 0.0;
        }
        let (ix, iy) = (x as usize, y as usize);
        let (tx, ty) = (x - ix as f32, y - iy as f32);
        let stride = self.width + 2;
        let i = iy * stride + ix;
        let (a, b, c, d) = (self.table[i], self.table[i + 1], self.table[i + stride], self.table[i + stride + 1]);
        let top = a + (b - a) * tx;
        let bottom = c + (d - c) * tx;
        top + (bottom - top) * ty
    }

    /// How far from its centre it reaches, each way, in layer pixels.
    fn reach(&self) -> f32 {
        self.half.0.max(self.half.1) + 1.0
    }
}

/// A dab's shape for one stroke ([185]): the round falloff, or a mask tip
/// scaled to the stroke's size.
pub(crate) enum Dab {
    Round(Falloff),
    Mask(std::sync::Arc<Scaled>),
}

impl Dab {
    /// The dab for a stroke of `settings` (its size in layer pixels), with
    /// `tip` as its shape if it has one.
    pub(crate) fn new(settings: &Settings, tip: Option<std::sync::Arc<Scaled>>) -> Dab {
        match tip {
            Some(tip) => Dab::Mask(tip),
            None => Dab::Round(Falloff::new(settings.size / 2.0, settings.softness)),
        }
    }

    /// Its alpha (dx, dy) layer pixels from its centre.
    #[inline]
    pub(crate) fn at(&self, dx: f32, dy: f32) -> f32 {
        match self {
            Dab::Round(falloff) => falloff.at(dx * dx + dy * dy),
            Dab::Mask(tip) => tip.at(dx, dy),
        }
    }

    /// How far from its centre a dab can touch, in layer pixels.
    pub(crate) fn reach(&self) -> f32 {
        match self {
            Dab::Round(falloff) => falloff.r,
            Dab::Mask(tip) => tip.reach(),
        }
    }

    /// Where its dabs fall along a stroke of `settings`: a round dab every
    /// 35% of its radius (Zyme Draw's), a mask tip every `spacing` of its
    /// size.
    pub(crate) fn spacing(&self, settings: &Settings) -> Spacing {
        match self {
            Dab::Round(_) => Spacing::new(settings.size / 2.0 * 0.35),
            Dab::Mask(_) => Spacing::new(settings.size * settings.spacing.clamp(MIN_SPACING, MAX_SPACING)),
        }
    }
}

/// A mask tip's spacing, as a share of the brush's size ([185]): from
/// dabs that run together to dabs stamped twice their size apart, and a
/// quarter of the size to start, as Photoshop's tips open.
pub const MIN_SPACING: f32 = 0.05;
pub const MAX_SPACING: f32 = 2.0;
pub const SPACING: f32 = 0.25;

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
    /// With a mask tip in hand ([185]): how far apart its dabs fall, as a
    /// share of the size (`MIN_SPACING` to `MAX_SPACING`). The round tip
    /// keeps its own.
    pub spacing: f32,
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

    /// A mask tip scaled to a stroke: white inside its footprint, clear
    /// beyond it, its greys kept past 8 bits, a wide mask as wide as the
    /// size and as tall as its aspect says.
    #[test]
    fn a_scaled_tip_is_its_mask_at_the_size() {
        use crate::shapes::Stencil;
        let mask = |width: u32, height: u32, value: u16| zyme_brush::Mask {
            width,
            height,
            data: vec![value; (width * height) as usize],
        };
        let white = Scaled::new(&Stencil::new("white", mask(512, 512, u16::MAX)), 40.0);
        assert!((white.at(0.0, 0.0) - 1.0).abs() < 1e-6);
        assert!((white.at(18.0, -18.0) - 1.0).abs() < 1e-6, "a square mask fills its corners");
        assert_eq!(white.at(22.0, 0.0), 0.0, "clear past its edge");
        assert_eq!(white.reach(), 21.0);
        let grey = Scaled::new(&Stencil::new("grey", mask(64, 64, 1000)), 100.0);
        assert!((grey.at(3.0, 3.0) - 1000.0 / 65535.0).abs() < 1e-6, "the 16 bits survive");
        let wide = Scaled::new(&Stencil::new("wide", mask(400, 100, u16::MAX)), 80.0);
        assert!(wide.at(39.0, 0.0) > 0.99 && wide.at(0.0, 9.0) > 0.99);
        assert_eq!(wide.at(0.0, 12.0), 0.0, "a quarter as tall as it's wide");
        let settings = Settings { size: 80.0, softness: 0.5, strength: 1.0, radius: 0.0, spacing: 0.5 };
        let dab = Dab::new(&settings, Some(std::sync::Arc::new(wide)));
        let mut dabs = Vec::new();
        let mut spacing = dab.spacing(&settings);
        for x in [0.0, 100.0] {
            spacing.to(x, 0.0, |x, _| dabs.push(x));
        }
        assert_eq!(dabs, [0.0, 40.0, 80.0], "half the size apart");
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
