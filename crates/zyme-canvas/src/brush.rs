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

    /// The alpha at squared distance `d2` from the centre of a dab `scale`
    /// times the stroke's size, `shrink` its inverse ([286], Size jitter).
    /// A hard dab's edge stays one pixel wide at any scale; a soft one's
    /// falloff is read as far in as the distance is of the smaller radius.
    #[inline]
    pub(crate) fn at(&self, d2: f32, scale: f32, shrink: f32) -> f32 {
        if self.softness <= 0.0 {
            let r = self.r * scale;
            if d2 >= (r + 0.5) * (r + 0.5) {
                return 0.0;
            }
            return (r - d2.sqrt() + 0.5).clamp(0.0, 1.0);
        }
        if d2 >= self.reach * scale * scale {
            return 0.0;
        }
        let at = d2.sqrt() * self.scale * shrink;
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

    /// How far from its centre it reaches, each way, in layer pixels:
    /// its longer half as it lies, its corner once it's turned.
    fn reach(&self, turned: bool) -> f32 {
        if turned { self.half.0.hypot(self.half.1) } else { self.half.0.max(self.half.1) }
    }
}

/// One dab as it lands ([286]): where, and what the stroke's dynamics made
/// of it. A plain stroke's are all `scale` 1, unturned, at the stroke's
/// flow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Placed {
    pub(crate) x: f32,
    pub(crate) y: f32,
    /// Its size as a share of the stroke's (Size jitter), and one over
    /// it: a pixel is read by multiplying, never by a divide of its own.
    pub(crate) scale: f32,
    pub(crate) shrink: f32,
    /// The cosine and sine of a mask tip's turn, clockwise on the layer
    /// (its y runs down).
    pub(crate) turn: (f32, f32),
    /// How much of its alpha it adds (Flow and Flow jitter).
    pub(crate) flow: f32,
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

    /// The alpha of the dab `placed`, (dx, dy) layer pixels from its
    /// centre, before its flow. The tip itself is made once a stroke, at
    /// the stroke's size: a dab's turn and scale are how it's read, the
    /// pixel taken back into the tip's own frame ([286]). A round dab has
    /// no angle to turn.
    #[inline]
    pub(crate) fn at(&self, dx: f32, dy: f32, placed: &Placed) -> f32 {
        match self {
            Dab::Round(falloff) => falloff.at(dx * dx + dy * dy, placed.scale, placed.shrink),
            Dab::Mask(tip) => {
                let (cos, sin) = placed.turn;
                tip.at((dx * cos + dy * sin) * placed.shrink, (dy * cos - dx * sin) * placed.shrink)
            }
        }
    }

    /// How far from its centre the dab `placed` can touch, in layer pixels.
    pub(crate) fn reach(&self, placed: &Placed) -> f32 {
        match self {
            Dab::Round(falloff) => falloff.r * placed.scale,
            Dab::Mask(tip) => tip.reach(placed.turn.1 != 0.0) * placed.scale + 1.0,
        }
    }
}

/// Spacing, as a share of the brush's size, for every tip ([286]; a mask
/// tip's since [185]): from 1%, where a stroke is one unbroken mark, to
/// dabs stamped twice their size apart, and a tenth of the size to start.
/// Round's was fixed at 17.5% (Zyme Draw's 35% of the radius), which
/// scalloped a large hard brush's edge.
pub const MIN_SPACING: f32 = 0.01;
pub const MAX_SPACING: f32 = 2.0;
pub const SPACING: f32 = 0.10;

/// Flow ([286]): the least a dab adds, and the most Scatter moves one, as
/// a share of the size.
pub const MIN_FLOW: f32 = 0.01;
pub const MAX_SCATTER: f32 = 5.0;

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
        self.along(x, y, |x, y, _| dab(x, y));
    }

    /// As `to`, with the way the path is heading at each dab (a unit
    /// vector; rightwards at the first, which has no heading yet).
    pub(crate) fn along(&mut self, x: f32, y: f32, mut dab: impl FnMut(f32, f32, (f32, f32))) {
        let Some((lx, ly)) = self.last else {
            self.last = Some((x, y));
            dab(x, y, (1.0, 0.0));
            return;
        };
        let (dx, dy) = (x - lx, y - ly);
        let length = dx.hypot(dy);
        if length == 0.0 {
            return;
        }
        let mut at = self.interval - self.since;
        while at <= length {
            dab(lx + dx * at / length, ly + dy * at / length, (dx / length, dy / length));
            at += self.interval;
        }
        self.since = length - (at - self.interval);
        self.last = Some((x, y));
    }
}

/// The pointer's path as a curve ([286]): a centripetal Catmull-Rom spline
/// through the samples, so a fast curve has no corners where the events
/// fell. Each stretch between two samples needs the one after to know its
/// bend, so the curve runs one sample behind the pointer and `finish`
/// draws the last stretch at the release. Centripetal, not uniform: it
/// never loops or overshoots when the samples are unevenly apart, as a
/// pointer's are when it speeds up.
///
/// It gives the curve as short straight steps (`STEP` pixels of chord or
/// less), which `Spacing` then walks as it walked the pointer's lines.
#[derive(Default)]
pub(crate) struct Curve {
    /// The last three samples, oldest first; `from`–`to` is the stretch
    /// still to draw.
    before: Option<(f32, f32)>,
    from: Option<(f32, f32)>,
    to: Option<(f32, f32)>,
}

/// The longest a step of the curve is, in pixels along its chord: short
/// enough that the steps' corners are far under a pixel.
const STEP: f32 = 2.0;

impl Curve {
    /// The pointer is at `p`: `step` gets each point along what's now
    /// known of the curve, ending on a sample. The first sample is given
    /// at once.
    pub(crate) fn to(&mut self, p: (f32, f32), mut step: impl FnMut(f32, f32)) {
        let Some(from) = self.from else {
            self.from = Some(p);
            return step(p.0, p.1);
        };
        let Some(to) = self.to else {
            if p != from {
                self.to = Some(p);
            }
            return;
        };
        if p == to {
            return;
        }
        stretch([self.before.unwrap_or(beyond(to, from)), from, to, p], &mut step);
        (self.before, self.from, self.to) = (Some(from), Some(to), Some(p));
    }

    /// The release: the last stretch, up to the last sample.
    pub(crate) fn finish(&mut self, mut step: impl FnMut(f32, f32)) {
        if let (Some(from), Some(to)) = (self.from, self.to.take()) {
            stretch([self.before.unwrap_or(beyond(to, from)), from, to, beyond(from, to)], &mut step);
            (self.before, self.from) = (Some(from), Some(to));
        }
    }
}

/// The point as far past `b` as `a` is before it: what stands in for the
/// sample before the first and after the last, so the curve leaves and
/// arrives straight.
fn beyond(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    (2.0 * b.0 - a.0, 2.0 * b.1 - a.1)
}

/// The curve from the second to the third of four samples, bent by the
/// ones either side, as steps: a Hermite curve whose tangents are the
/// centripetal Catmull-Rom's (knots the square root of each chord apart).
fn stretch([p0, p1, p2, p3]: [(f32, f32); 4], step: &mut impl FnMut(f32, f32)) {
    let gap = |a: (f32, f32), b: (f32, f32)| (b.0 - a.0).hypot(b.1 - a.1).sqrt().max(1e-3);
    let (d0, d1, d2) = (gap(p0, p1), gap(p1, p2), gap(p2, p3));
    let tangent = |a: f32, b: f32, c: f32, da: f32, db: f32| ((b - a) / da - (c - a) / (da + db) + (c - b) / db) * d1;
    let m1 = (tangent(p0.0, p1.0, p2.0, d0, d1), tangent(p0.1, p1.1, p2.1, d0, d1));
    let m2 = (tangent(p1.0, p2.0, p3.0, d1, d2), tangent(p1.1, p2.1, p3.1, d1, d2));
    let steps = ((d1 * d1) / STEP).ceil().max(1.0) as usize;
    for i in 1..steps {
        let s = i as f32 / steps as f32;
        let (s2, s3) = (s * s, s * s * s);
        let (h00, h10, h01, h11) = (2.0 * s3 - 3.0 * s2 + 1.0, s3 - 2.0 * s2 + s, 3.0 * s2 - 2.0 * s3, s3 - s2);
        step(h00 * p1.0 + h10 * m1.0 + h01 * p2.0 + h11 * m2.0, h00 * p1.1 + h10 * m1.1 + h01 * p2.1 + h11 * m2.1);
    }
    step(p2.0, p2.1);
}

/// Where a stroke's dabs land ([286]): the pointer's samples go in, and
/// out come the dabs, evenly spaced along the curve through them, each
/// with what the stroke's dynamics make of it. The randomness is one
/// generator a stroke, seeded at the press and drawn four times a dab in
/// a fixed order (size, angle, scatter, flow) whether or not a dynamic is
/// on, so the same seed and samples give the same dabs.
pub(crate) struct Trail {
    curve: Curve,
    spacing: Spacing,
    rng: fastrand::Rng,
    /// The stroke's size in layer pixels, its flow and its dynamics.
    size: f32,
    flow: f32,
    dynamics: Dynamics,
}

impl Trail {
    /// A stroke of `settings` (its size in layer pixels).
    pub(crate) fn new(settings: &Settings, seed: u64) -> Trail {
        Trail {
            curve: Curve::default(),
            spacing: Spacing::new(settings.size * settings.spacing.clamp(MIN_SPACING, MAX_SPACING)),
            rng: fastrand::Rng::with_seed(seed),
            size: settings.size,
            flow: settings.flow.clamp(MIN_FLOW, 1.0),
            dynamics: settings.dynamics,
        }
    }

    /// The pointer is at (`x`, `y`): the dabs that now fall.
    pub(crate) fn to(&mut self, x: f32, y: f32) -> Vec<Placed> {
        let mut steps = Vec::new();
        self.curve.to((x, y), |x, y| steps.push((x, y)));
        self.walk(&steps)
    }

    /// The release: the dabs of the last stretch.
    pub(crate) fn finish(&mut self) -> Vec<Placed> {
        let mut steps = Vec::new();
        self.curve.finish(|x, y| steps.push((x, y)));
        self.walk(&steps)
    }

    fn walk(&mut self, steps: &[(f32, f32)]) -> Vec<Placed> {
        let mut dabs = Vec::new();
        for &(x, y) in steps {
            self.spacing.along(x, y, |x, y, heading| dabs.push((x, y, heading)));
        }
        dabs.into_iter().map(|(x, y, heading)| self.place(x, y, heading)).collect()
    }

    /// The dab that falls at (`x`, `y`) with the stroke heading `heading`.
    fn place(&mut self, x: f32, y: f32, heading: (f32, f32)) -> Placed {
        let dynamics = self.dynamics;
        let (size, angle, scatter, flow) = (self.rng.f32(), self.rng.f32(), self.rng.f32(), self.rng.f32());
        // Never smaller than a pixel across.
        let scale = (1.0 - dynamics.size_jitter.clamp(0.0, 1.0) * size).max(1.0 / self.size.max(1.0));
        // The angle is Photoshop's, anticlockwise as seen; the layer's y
        // runs down, so the turn is its negative.
        let jitter = (angle * 2.0 - 1.0) * std::f32::consts::PI * dynamics.angle_jitter.clamp(0.0, 1.0);
        let follow = if dynamics.follow { heading.1.atan2(heading.0) } else { 0.0 };
        let turn = follow + jitter - dynamics.angle.to_radians();
        let across = (scatter * 2.0 - 1.0) * dynamics.scatter.clamp(0.0, MAX_SCATTER) * self.size;
        Placed {
            x: x - heading.1 * across,
            y: y + heading.0 * across,
            scale,
            shrink: 1.0 / scale,
            turn: if turn == 0.0 { (1.0, 0.0) } else { (turn.cos(), turn.sin()) },
            flow: self.flow * (1.0 - dynamics.flow_jitter.clamp(0.0, 1.0) * flow),
        }
    }
}

/// The brush sizes, in screen pixels: one range for the slider, the keys and
/// Shift + drag (`core/app-feel.md` §3.3). An app's size slider carries the
/// same two numbers. 1000 since [400], from 300: with a texture for a tip,
/// a brush that large is a stamp; measured in `core/performance.md`.
pub const MIN_SIZE: f32 = 6.0;
pub const MAX_SIZE: f32 = 1000.0;

/// Smudge's own top ([400], `Kind::largest`): past it a move's dabs cost
/// more than a 30 fps frame on a 4096² canvas at its fit (p95 34 ms at
/// 600 px, 69 at 1000; 25 at 500), measured in `core/performance.md`.
pub const SMUDGE_MAX_SIZE: f32 = 500.0;

/// `size` after a size key's `step` (±5, Shift ±10): the step as it is up
/// to 150 px, then times the size in hundreds, rounded ([400]: ±50 at
/// 1000, so the top isn't two hundred presses away), kept between
/// `MIN_SIZE` and the tool's `largest`.
pub(crate) fn stepped(size: f32, step: f32, largest: f32) -> f32 {
    (size + step * (size / 100.0).round().max(1.0)).clamp(MIN_SIZE, largest)
}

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
    /// How far apart a revealing brush's dabs fall, as a share of the size
    /// (`MIN_SPACING` to `MAX_SPACING`), whatever its tip ([286]). Smudge
    /// and Quick keep their own.
    pub spacing: f32,
    /// How much each dab adds, `MIN_FLOW` to 1, beside `strength`, which
    /// caps the stroke: Photoshop's Flow and Opacity ([286]). With tight
    /// spacing, a lower flow keeps a soft brush soft.
    pub flow: f32,
    /// What varies from dab to dab.
    pub dynamics: Dynamics,
}

/// A revealing brush's dynamics ([286]), each dab's own: all off to start,
/// when a stroke is a plain one at its spacing. Photoshop's classic brush
/// settings. A tool takes them, with its spacing and flow, from its tip's
/// preset or the session's tweak of it (`tips`, [398];
/// `core/brush-format.md` §2).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Dynamics {
    /// A mask tip's turn, in degrees anticlockwise, 0–359. Round has no
    /// angle.
    pub angle: f32,
    /// A random turn on top, 0–1: up to half a turn either way at 1.
    pub angle_jitter: f32,
    /// The angle follows the stroke's direction, the jitter on top.
    pub follow: bool,
    /// 0–1: each dab's size is the brush's times a random factor from
    /// (1 − jitter) to 1.
    pub size_jitter: f32,
    /// 0–`MAX_SCATTER` of the size: each dab moves a random distance
    /// across the stroke, either side, and never along it.
    pub scatter: f32,
    /// 0–1: each dab's flow times a random factor from (1 − jitter) to 1.
    pub flow_jitter: f32,
}

impl Settings {
    /// A plain brush: `SPACING` apart, full flow, no dynamics.
    pub fn plain(size: f32, softness: f32, strength: f32, radius: f32) -> Settings {
        Settings { size, softness, strength, radius, spacing: SPACING, flow: 1.0, dynamics: Dynamics::default() }
    }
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
                most = most.max((falloff.at(d * d, 1.0, 1.0) - dab_alpha(d, r, softness)).abs());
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
        assert_eq!(white.reach(false), 20.0);
        let grey = Scaled::new(&Stencil::new("grey", mask(64, 64, 1000)), 100.0);
        assert!((grey.at(3.0, 3.0) - 1000.0 / 65535.0).abs() < 1e-6, "the 16 bits survive");
        let wide = Scaled::new(&Stencil::new("wide", mask(400, 100, u16::MAX)), 80.0);
        assert!(wide.at(39.0, 0.0) > 0.99 && wide.at(0.0, 9.0) > 0.99);
        assert_eq!(wide.at(0.0, 12.0), 0.0, "a quarter as tall as it's wide");
        // Turned a quarter, the wide mask is tall ([286]); unturned and
        // at full size it reads as it lies.
        let dab = Dab::Mask(std::sync::Arc::new(wide));
        let lying = plain(0.0, 0.0);
        assert!(dab.at(39.0, 0.0, &lying) > 0.99 && dab.at(0.0, 12.0, &lying) == 0.0);
        assert_eq!(dab.reach(&lying), 41.0);
        let quarter = (90.0f32).to_radians();
        let stood = Placed { turn: (quarter.cos(), quarter.sin()), ..lying };
        assert!(dab.at(0.0, 39.0, &stood) > 0.99 && dab.at(0.0, -39.0, &stood) > 0.99, "as tall as it was wide");
        assert_eq!(dab.at(12.0, 0.0, &stood), 0.0, "and as narrow as it was short");
        assert!(dab.reach(&stood) > 40.0, "its reach covers the turned footprint");
        // At half the size it's half as wide.
        let half = Placed { scale: 0.5, shrink: 2.0, ..lying };
        assert!(dab.at(19.0, 0.0, &half) > 0.99 && dab.at(22.0, 0.0, &half) == 0.0);
    }

    /// The size keys' step grows with the size, whole numbers kept, and
    /// stops at the range's ends.
    #[test]
    fn the_size_keys_step_with_the_size() {
        assert_eq!(stepped(45.0, 5.0, MAX_SIZE), 50.0);
        assert_eq!(stepped(140.0, -10.0, MAX_SIZE), 130.0);
        assert_eq!(stepped(300.0, 5.0, MAX_SIZE), 315.0);
        assert_eq!(stepped(1000.0, -5.0, MAX_SIZE), 950.0);
        assert_eq!(stepped(990.0, 10.0, MAX_SIZE), MAX_SIZE);
        assert_eq!(stepped(490.0, 10.0, SMUDGE_MAX_SIZE), SMUDGE_MAX_SIZE);
        assert_eq!(stepped(8.0, -5.0, MAX_SIZE), MIN_SIZE);
        let mut size = MIN_SIZE;
        let presses = std::iter::from_fn(|| {
            size = stepped(size, 10.0, MAX_SIZE);
            (size < MAX_SIZE).then_some(size)
        })
        .count();
        assert!(presses < 40, "{presses} Shift presses from the bottom to the top");
    }

    /// A tip scaled up far past its own pixels ([400]: an 8 × 8 checker
    /// at the largest size, each of its pixels 125 across) is smoothed, not
    /// blocky: bilinear between its pixels, so across one of its edges the
    /// table steps by a little at a time, never from black to white.
    #[test]
    fn a_tip_scaled_up_is_smooth() {
        use crate::shapes::Stencil;
        let data = (0..64).map(|i| if (i % 8 + i / 8) % 2 == 0 { u16::MAX } else { 0 }).collect();
        let checker = Scaled::new(&Stencil::new("checker", zyme_brush::Mask { width: 8, height: 8, data }), MAX_SIZE);
        let row: Vec<f32> = (0..1000).map(|x| checker.at(x as f32 - 499.5, 62.5 - 500.0)).collect();
        let steepest = row.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
        assert!(steepest < 0.02, "a step of {steepest} between neighbours");
        assert!(row.iter().any(|&a| a > 0.99) && row.iter().any(|&a| a < 0.01), "still the checker");
    }

    fn plain(x: f32, y: f32) -> Placed {
        Placed { x, y, scale: 1.0, shrink: 1.0, turn: (1.0, 0.0), flow: 1.0 }
    }

    /// Every dab of a stroke through `samples`, the release's included.
    fn dabs(settings: &Settings, seed: u64, samples: &[(f32, f32)]) -> Vec<Placed> {
        let mut trail = Trail::new(settings, seed);
        let mut dabs: Vec<Placed> = samples.iter().flat_map(|&(x, y)| trail.to(x, y)).collect();
        dabs.extend(trail.finish());
        dabs
    }

    /// Round takes Spacing as a mask tip does ([286]): a share of the
    /// size, a tenth to start, and never under a pixel. With no dynamic
    /// set, every dab is a plain one.
    #[test]
    fn every_tip_is_spaced_by_its_settings() {
        let line = [(0.0, 0.0), (100.0, 0.0)];
        let spaced = |size: f32, spacing: f32| {
            let settings = Settings { spacing, ..Settings::plain(size, 0.5, 1.0, 0.0) };
            dabs(&settings, 1, &line)
        };
        let half = spaced(80.0, 0.5);
        assert_eq!(half.len(), 3, "half the size apart: 0, 40, 80");
        for (dab, x) in half.iter().zip([0.0, 40.0, 80.0]) {
            assert!((dab.x - x).abs() < 1e-3 && dab.y == 0.0, "{dab:?}");
            assert_eq!(*dab, plain(dab.x, dab.y), "nothing set, a plain dab");
        }
        assert_eq!(spaced(100.0, SPACING).len(), 11, "a tenth of the size to start");
        assert_eq!(spaced(300.0, 0.0).len(), 34, "never under the least, 1%: 3 pixels of 300");
        assert_eq!(spaced(6.0, MIN_SPACING).len(), 101, "nor under a pixel");
    }

    /// The curve goes through every sample, bends between them, and the
    /// release gives its last stretch.
    #[test]
    fn the_curve_passes_through_every_sample() {
        let samples =
            [(0.0, 0.0), (40.0, 0.0), (80.0, 30.0), (81.0, 31.0), (90.0, 120.0), (20.0, 160.0), (20.0, 160.0)];
        let mut curve = Curve::default();
        let mut steps = Vec::new();
        for (i, &sample) in samples.iter().enumerate() {
            curve.to(sample, |x, y| steps.push((x, y)));
            // One sample behind: the stretch up to the one before.
            let reached = if i == 0 { samples[0] } else { samples[(i - 1).min(4)] };
            assert_eq!(steps.last(), Some(&reached), "after sample {i}");
        }
        curve.finish(|x, y| steps.push((x, y)));
        assert_eq!(steps.last(), Some(&(20.0, 160.0)));
        curve.finish(|_, _| panic!("nothing left to give"));
        let mut from = 0;
        for sample in &samples[..6] {
            from +=
                steps[from..].iter().position(|step| step == sample).expect("the curve meets each sample, in order");
        }
        // Between (0, 0) and (40, 0) a straight line would stay on y = 0;
        // the curve leans away from the turn ahead, and never by much.
        let bend = steps.iter().filter(|step| step.0 > 0.0 && step.0 < 40.0).map(|step| step.1).fold(0.0, f32::min);
        assert!(bend < -0.5 && bend > -10.0, "it bends by {bend}");
        let longest =
            steps.windows(2).map(|pair| (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1)).fold(0.0, f32::max);
        assert!(longest < 2.0 * STEP, "its steps are short: {longest}");
    }

    /// A stroke's randomness is its seed's: the same seed and samples give
    /// the same dabs, another seed others.
    #[test]
    fn the_same_seed_gives_the_same_dabs() {
        let dynamics =
            Dynamics { angle: 30.0, angle_jitter: 1.0, follow: true, size_jitter: 0.5, scatter: 1.0, flow_jitter: 0.5 };
        let settings = Settings { flow: 0.8, dynamics, ..Settings::plain(40.0, 0.5, 1.0, 0.0) };
        let samples = [(10.0, 10.0), (60.0, 20.0), (120.0, 80.0), (90.0, 150.0)];
        let first = dabs(&settings, 7, &samples);
        assert!(first.len() > 30);
        assert_eq!(first, dabs(&settings, 7, &samples));
        assert_ne!(first, dabs(&settings, 8, &samples));
    }

    /// Each dynamic keeps to its range and to what it's for: Size jitter
    /// from (1 − jitter) to 1 of the size, Flow jitter the same of the
    /// flow, Scatter across the stroke and never along it, Angle jitter
    /// any turn, and Angle and Follow stroke a set one.
    #[test]
    fn each_dynamic_keeps_to_its_range() {
        let line = [(0.0, 50.0), (400.0, 50.0)];
        let with = |dynamics: Dynamics| {
            let settings = Settings { flow: 0.8, dynamics, ..Settings::plain(40.0, 0.5, 1.0, 0.0) };
            dabs(&settings, 286, &line)
        };
        let still = with(Dynamics::default());
        let spread = |values: Vec<f32>| {
            (values.iter().copied().fold(f32::INFINITY, f32::min), values.iter().copied().fold(0.0, f32::max))
        };

        let sized = with(Dynamics { size_jitter: 0.5, ..Dynamics::default() });
        let (least, most) = spread(sized.iter().map(|dab| dab.scale).collect());
        assert!(least >= 0.5 && most <= 1.0 && most - least > 0.3, "sizes from {least} to {most}");

        let flowed = with(Dynamics { flow_jitter: 0.5, ..Dynamics::default() });
        let (least, most) = spread(flowed.iter().map(|dab| dab.flow).collect());
        assert!(least >= 0.4 && most <= 0.8 && most - least > 0.2, "flows from {least} to {most}");
        assert!(still.iter().all(|dab| dab.flow == 0.8), "without it, the stroke's flow");

        let scattered = with(Dynamics { scatter: 1.0, ..Dynamics::default() });
        assert_eq!(scattered.len(), still.len());
        assert!(
            scattered.iter().zip(&still).all(|(dab, plain)| (dab.x - plain.x).abs() < 0.01),
            "never along the stroke"
        );
        let (least, most) = spread(scattered.iter().map(|dab| dab.y).collect());
        assert!(least >= 10.0 && most <= 90.0, "within its size either side: {least} to {most}");
        assert!(least < 30.0 && most > 70.0, "and on both sides: {least} to {most}");

        let turned = with(Dynamics { angle_jitter: 1.0, ..Dynamics::default() });
        let (least, most) = spread(turned.iter().map(|dab| dab.turn.0).collect());
        assert!(least < -0.8 && most > 0.8, "turns all the way round: cosines {least} to {most}");
        assert!(turned.iter().all(|dab| (dab.turn.0.hypot(dab.turn.1) - 1.0).abs() < 1e-5));

        // 90° is anticlockwise as seen: the tip's right is the layer's up.
        let set = with(Dynamics { angle: 90.0, ..Dynamics::default() });
        assert!(set.iter().all(|dab| dab.turn.0.abs() < 1e-6 && (dab.turn.1 + 1.0).abs() < 1e-6));
        // Following a stroke heading down, the tip's right is the layer's down.
        let settings = Settings {
            dynamics: Dynamics { follow: true, ..Dynamics::default() },
            ..Settings::plain(40.0, 0.5, 1.0, 0.0)
        };
        let down = dabs(&settings, 1, &[(50.0, 0.0), (50.0, 400.0)]);
        assert!(down[1..].iter().all(|dab| dab.turn.0.abs() < 1e-5 && (dab.turn.1 - 1.0).abs() < 1e-5));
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
