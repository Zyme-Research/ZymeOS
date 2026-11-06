//! Adjustment layers ([132]): a layer that holds an effect instead of
//! pixels, brushed on through its mask, as Affinity's are. A flatten, at
//! such a layer, takes the composite of everything below it, puts it
//! through the effect, and mixes the result back over it through the
//! layer's mask, opacity and blend; the layers above composite on top as
//! usual.
//!
//! Three effects: `blur` (a Gaussian; from `BOX_FROM` up, three boxes
//! matching it, [156]), `noise` (Noise's grain, seeded) and
//! `hsv` (the hue, saturation and lightness of a layer's own [`Adjust`]).
//!
//! [`Adjust`]: crate::Adjust

use serde::{Deserialize, Serialize};

use crate::{Adjust, Blend, MAX_THREADS, UNIT, byte};

/// What an adjustment layer does to the composite below it. In the
/// manifest it's the layer's `effect` entry, named by its `type`:
///
/// ```json
/// "effect": { "type": "blur", "radius": 12.0 }
/// "effect": { "type": "noise", "amount": 0.5, "seed": 7 }
/// "effect": { "type": "hsv", "hue": 30.0, "saturation": -20.0, "lightness": 0.0 }
/// ```
///
/// A reader skips a layer whose type it doesn't know.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Effect {
    /// A Gaussian blur reaching `radius` canvas pixels (0–1000): σ is a
    /// third of it, so the kernel ends at 3σ.
    Blur { radius: f32 },
    /// Monochrome grain, as the Noise brush lays it ([128]): one grey
    /// offset per `size`-pixel cell (1, a canvas pixel, when absent), up
    /// to ±90 at an `amount` of 1 (0–1). The offsets come from `seed` and
    /// the cell's place on the canvas, so a flatten is the same every time
    /// and any area of it matches the whole.
    Noise {
        amount: f32,
        #[serde(default = "one", skip_serializing_if = "is_one")]
        size: u32,
        #[serde(default)]
        seed: u32,
    },
    /// Hue (degrees, −180–180), saturation and lightness (−100–100):
    /// the same model as a layer's own hue, saturation and lightness
    /// ([122]).
    Hsv {
        #[serde(default)]
        hue: f32,
        #[serde(default)]
        saturation: f32,
        #[serde(default)]
        lightness: f32,
    },
}

fn one() -> u32 {
    1
}

fn is_one(value: &u32) -> bool {
    *value == 1
}

/// The most a blur reaches, in canvas pixels.
const MOST_RADIUS: f32 = 1000.0;

/// The most a grain cell is, in canvas pixels a side.
const MOST_SIZE: u32 = 4096;

/// The Noise brush's strength ([128]): grain at an amount of 1 moves each
/// channel by up to this.
const STRENGTH: i32 = 90;

impl Effect {
    /// The `type`s this crate knows: an adjustment layer of any other is
    /// skipped when read.
    pub const TYPES: [&'static str; 3] = ["blur", "noise", "hsv"];

    /// A blur's radius in its range (one that isn't a number reads as 0).
    fn radius(radius: f32) -> f32 {
        if radius.is_finite() { radius.clamp(0.0, MOST_RADIUS) } else { 0.0 }
    }

    /// How far beyond a pixel the effect reads, in canvas pixels: a
    /// blur's radius, rounded up (past `BOX_FROM`, its three boxes' reach,
    /// which can be a pixel more); 0 for the others. A flatten of an area
    /// makes the composite below this much wider all round.
    pub fn margin(&self) -> u32 {
        match *self {
            Effect::Blur { radius } => {
                let radius = Effect::radius(radius);
                let reach = radius.ceil() as u32;
                Boxes::of(radius).map_or(reach, |boxes| reach.max(boxes.reach()))
            }
            Effect::Noise { .. } | Effect::Hsv { .. } => 0,
        }
    }

    /// It changes nothing: a blur of radius 0, noise of amount 0, hsv at
    /// 0, 0, 0.
    pub fn is_none(&self) -> bool {
        match *self {
            Effect::Blur { .. } => self.margin() == 0,
            Effect::Noise { amount, .. } => !(amount.is_finite() && amount > 0.0),
            Effect::Hsv { hue, saturation, lightness } => Adjust::hsl(hue, saturation, lightness).is_none(),
        }
    }

    /// The effect of `base` (the composite so far, which covers `rect`
    /// and, for a blur, its margin within the canvas) over `rect` (canvas
    /// pixels, `[x0, y0, x1, y1]`, inside a canvas `canvas` in size): RGBA
    /// bytes, straight alpha, `rect`'s size.
    pub(crate) fn apply(&self, base: &Frame, rect: [i64; 4], canvas: (u32, u32)) -> Vec<u8> {
        if let Effect::Blur { radius } = *self {
            let radius = Effect::radius(radius);
            return match Boxes::of(radius) {
                Some(boxes) => box_blur(boxes, base, rect, canvas),
                None => blur(radius, base, rect, canvas),
            };
        }
        let width = (rect[2] - rect[0]) as usize;
        let mut out = vec![0u8; width * (rect[3] - rect[1]) as usize * 4];
        // Row by row, so bands of rows go on threads of their own ([133]):
        // each pixel is the same whichever band it falls in.
        match *self {
            Effect::Blur { .. } => {}
            Effect::Noise { amount, size, seed } => {
                let amount = if amount.is_finite() { amount.clamp(0.0, 1.0) } else { 0.0 };
                let size = i64::from(size.clamp(1, MOST_SIZE));
                in_bands(&mut out, width * 4, rect[1], |row, y| {
                    row.copy_from_slice(base.span(y, rect[0], rect[2]));
                    for (pixel, x) in row.as_chunks_mut::<4>().0.iter_mut().zip(rect[0]..) {
                        if pixel[3] == 0 {
                            continue;
                        }
                        let offset = (grain(seed, x.div_euclid(size), y.div_euclid(size)) as f32 * amount).round();
                        for channel in &mut pixel[..3] {
                            *channel = (i32::from(*channel) + offset as i32).clamp(0, 255) as u8;
                        }
                    }
                });
            }
            Effect::Hsv { hue, saturation, lightness } => {
                let shift = Adjust::hsl(hue, saturation, lightness).shift();
                in_bands(&mut out, width * 4, rect[1], |row, y| {
                    row.copy_from_slice(base.span(y, rect[0], rect[2]));
                    if let Some(shift) = &shift {
                        shift.row(row);
                    }
                });
            }
        }
        out
    }
}

/// A seeded offset for the grain cell (`x`, `y`), −90–90: SplitMix64's
/// finaliser over the seed and the cell, so it's the same wherever the
/// flatten starts.
fn grain(seed: u32, x: i64, y: i64) -> i32 {
    let mut z = u64::from(seed).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (x as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ (y as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z % (2 * STRENGTH as u64 + 1)) as i32 - STRENGTH
}

/// Part of the canvas being flattened: whole rows `width` pixels wide, the
/// first pixel at canvas (`x`, `y`).
pub(crate) struct Frame<'a> {
    pub pixels: &'a [u8],
    pub x: i64,
    pub y: i64,
    pub width: usize,
}

impl Frame<'_> {
    /// Canvas row `y`, from canvas column `x0` to `x1`, RGBA bytes.
    fn span(&self, y: i64, x0: i64, x1: i64) -> &[u8] {
        let start = (y - self.y) as usize * self.width * 4;
        &self.pixels[start + (x0 - self.x) as usize * 4..start + (x1 - self.x) as usize * 4]
    }
}

/// A separable Gaussian of `base` over `rect`, in premultiplied alpha,
/// what falls past the canvas's edge read from its edge. Across first,
/// over the rows the second pass reads; then down. Each output pixel is
/// the same sum in the same order whatever area is asked for, so an area
/// matches the whole.
fn blur(radius: f32, base: &Frame, rect: [i64; 4], canvas: (u32, u32)) -> Vec<u8> {
    let reach = radius.ceil() as i64;
    let sigma = f64::from(radius) / 3.0;
    let weights: Vec<f64> = (-reach..=reach).map(|i| (-((i * i) as f64) / (2.0 * sigma * sigma)).exp()).collect();
    let total: f64 = weights.iter().sum();
    let weights: Vec<f32> = weights.iter().map(|w| (w / total) as f32).collect();
    let (width, height) = (i64::from(canvas.0), i64::from(canvas.1));
    let (top, bottom) = ((rect[1] - reach).max(0), (rect[3] + reach).min(height));
    let columns = (rect[2] - rect[0]) as usize;
    // Across: premultiplied, the rows the pass down reads.
    let mut across = vec![[0.0f32; 4]; columns * (bottom - top) as usize];
    let premultiplied = |x: i64, y: i64| {
        let start = ((y - base.y) as usize * base.width + (x - base.x) as usize) * 4;
        let pixel = &base.pixels[start..start + 4];
        let alpha = UNIT[usize::from(pixel[3])];
        [
            UNIT[usize::from(pixel[0])] * alpha,
            UNIT[usize::from(pixel[1])] * alpha,
            UNIT[usize::from(pixel[2])] * alpha,
            alpha,
        ]
    };
    in_bands(&mut across, columns, top, |row, y| {
        for (sum, x) in row.iter_mut().zip(rect[0]..) {
            for (weight, i) in weights.iter().zip(-reach..) {
                let pixel = premultiplied((x + i).clamp(0, width - 1), y);
                for (total, channel) in sum.iter_mut().zip(pixel) {
                    *total += weight * channel;
                }
            }
        }
    });
    // Down, into straight bytes.
    let mut out = vec![0u8; columns * (rect[3] - rect[1]) as usize * 4];
    let across = &across;
    in_bands(&mut out, columns * 4, rect[1], |row, y| {
        for (pixel, column) in row.as_chunks_mut::<4>().0.iter_mut().zip(0..) {
            let mut sum = [0.0f32; 4];
            for (weight, i) in weights.iter().zip(-reach..) {
                let line = ((y + i).clamp(0, height - 1) - top) as usize;
                for (total, channel) in sum.iter_mut().zip(across[line * columns + column]) {
                    *total += weight * channel;
                }
            }
            let alpha = sum[3];
            *pixel = if alpha <= 0.0 {
                [0; 4]
            } else {
                [byte(sum[0] / alpha), byte(sum[1] / alpha), byte(sum[2] / alpha), byte(alpha)]
            };
        }
    });
    out
}

/// From this radius up a blur is three box blurs ([156]), whose cost a
/// pixel doesn't grow with the radius, rather than the exact kernel, whose
/// does. Below it the exact kernel is cheap and a box is a few pixels
/// wide, too coarse to trust; from it the two are within `BOX_TOLERANCE`
/// of each other.
const BOX_FROM: f32 = 8.0;

/// How close the boxes come to the exact Gaussian, in bytes, per channel
/// premultiplied (a colour times its alpha, as the mix weighs it) and in
/// alpha, on hard edges and busy pictures alike (a test holds them to
/// it): under 2 % of the range.
#[cfg(test)]
const BOX_TOLERANCE: u8 = 4;

/// The fixed point a box's fractional ends are weighed in.
const FRACTION: u64 = 1024;

/// Three equal box blurs whose variance together is the Gaussian's
/// (Gwosdek et al., "Theoretical foundations of Gaussian convolution by
/// extended box filtering"): each box covers `inner` pixels either side
/// of the centre at full weight and the next one out at `edge` /
/// `FRACTION`, so the variance is matched exactly, not in integer steps,
/// and a radius drag moves smoothly.
#[derive(Clone, Copy)]
struct Boxes {
    inner: usize,
    edge: u64,
}

impl Boxes {
    /// The boxes for a blur of `radius` (σ a third of it), or `None` below
    /// `BOX_FROM`, where the exact kernel draws it.
    fn of(radius: f32) -> Option<Boxes> {
        if radius < BOX_FROM {
            return None;
        }
        let sigma = f64::from(radius) / 3.0;
        // Each box takes a third of the variance. A box of `r` either side
        // has variance r(r + 1)/3; the ends make up the rest.
        let variance = sigma * sigma / 3.0;
        let inner = (((1.0 + 12.0 * variance).sqrt() - 1.0) / 2.0).floor();
        let plain = inner * (inner + 1.0) / 3.0;
        let alpha = (2.0 * inner + 1.0) * (variance - plain) / (2.0 * ((inner + 1.0).powi(2) - variance));
        Some(Boxes { inner: inner as usize, edge: (alpha.clamp(0.0, 1.0) * FRACTION as f64).round() as u64 })
    }

    /// How far one box reads either side of its centre.
    fn one(self) -> usize {
        self.inner + 1
    }

    /// How far the three read together, in canvas pixels.
    fn reach(self) -> u32 {
        (3 * self.one()) as u32
    }

    /// One box along `lanes` lines side by side: `line` holds positions,
    /// each `lanes` values wide, and what comes back is `2 · one()`
    /// positions shorter, each the box's average of the positions round
    /// it, rounded. All in integers, so a pixel is the same sum whichever
    /// area it's worked out in.
    fn pass(self, line: &[[u32; 4]], lanes: usize) -> Vec<[u32; 4]> {
        let (inner, one) = (self.inner, self.one());
        let positions = line.len() / lanes;
        let Some(count) = positions.checked_sub(2 * one).filter(|&count| count > 0) else {
            return Vec::new();
        };
        let total = FRACTION * (2 * inner as u64 + 1) + 2 * self.edge;
        let at = |position: usize, lane: usize| line[position * lanes + lane];
        // The full-weight sum of positions 1..=2·inner+1, the first box's.
        let mut sums = vec![[0u64; 4]; lanes];
        for position in 1..=2 * inner + 1 {
            for (sum, lane) in sums.iter_mut().zip(0..) {
                for (total, value) in sum.iter_mut().zip(at(position, lane)) {
                    *total += u64::from(value);
                }
            }
        }
        let mut out = Vec::with_capacity(count * lanes);
        for start in 0..count {
            for (sum, lane) in sums.iter_mut().zip(0..) {
                let (before, after) = (at(start, lane), at(start + 2 * one, lane));
                let mut value = [0u32; 4];
                for i in 0..4 {
                    let weighed = FRACTION * sum[i] + self.edge * (u64::from(before[i]) + u64::from(after[i]));
                    value[i] = ((weighed + total / 2) / total) as u32;
                }
                out.push(value);
                if start + 1 < count {
                    let (leaving, coming) = (at(start + 1, lane), at(start + 2 * inner + 2, lane));
                    for i in 0..4 {
                        sum[i] = sum[i] + u64::from(coming[i]) - u64::from(leaving[i]);
                    }
                }
            }
        }
        out
    }

    /// The three boxes, one after another.
    fn passes(self, line: &[[u32; 4]], lanes: usize) -> Vec<[u32; 4]> {
        let once = self.pass(line, lanes);
        let twice = self.pass(&once, lanes);
        self.pass(&twice, lanes)
    }
}

/// How many columns the pass down takes at once: as wide as a cache line
/// or two of them, and enough of them to keep the threads busy.
const STRIP: usize = 32;

/// A Gaussian of `base` over `rect` as three boxes each way ([156]), what
/// falls past the canvas's edge read from its edge, as `blur` does.
/// Premultiplied in integers (a channel times alpha, 0–255²), across over
/// the rows the pass down reads, then down in strips of columns, each on
/// a thread. Every sum is exact, so an area matches the whole.
fn box_blur(boxes: Boxes, base: &Frame, rect: [i64; 4], canvas: (u32, u32)) -> Vec<u8> {
    let reach = i64::from(boxes.reach());
    let (width, height) = (i64::from(canvas.0), i64::from(canvas.1));
    let (top, bottom) = ((rect[1] - reach).max(0), (rect[3] + reach).min(height));
    let columns = (rect[2] - rect[0]) as usize;
    let rows = (rect[3] - rect[1]) as usize;
    let mut out = vec![0u8; columns * rows * 4];
    if columns == 0 || rows == 0 {
        return out;
    }
    // Across: each row's line, read past the canvas's edge from its edge.
    let mut across = vec![[0u32; 4]; columns * (bottom - top) as usize];
    in_bands(&mut across, columns, top, |row, y| {
        let line: Vec<[u32; 4]> = ((rect[0] - reach)..(rect[2] + reach))
            .map(|x| {
                let start = ((y - base.y) as usize * base.width + (x.clamp(0, width - 1) - base.x) as usize) * 4;
                let [r, g, b, a] = [0, 1, 2, 3].map(|i| u32::from(base.pixels[start + i]));
                [r * a, g * a, b * a, a * 255]
            })
            .collect();
        row.copy_from_slice(&boxes.passes(&line, 1));
    });
    // Down, a strip of columns at a time, into straight bytes.
    let across = &across;
    let down = |x0: usize| {
        let lanes = STRIP.min(columns - x0);
        let mut line = Vec::with_capacity((rows + 2 * reach as usize) * lanes);
        for y in (rect[1] - reach)..(rect[3] + reach) {
            let start = (y.clamp(0, height - 1) - top) as usize * columns + x0;
            line.extend_from_slice(&across[start..start + lanes]);
        }
        boxes.passes(&line, lanes)
    };
    let starts: Vec<usize> = (0..columns).step_by(STRIP).collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(MAX_THREADS));
    let mut strips: Vec<Vec<[u32; 4]>> = vec![Vec::new(); starts.len()];
    let per_thread = starts.len().div_ceil(threads);
    std::thread::scope(|scope| {
        for (starts, strips) in starts.chunks(per_thread).zip(strips.chunks_mut(per_thread)) {
            scope.spawn(move || {
                for (&x0, strip) in starts.iter().zip(strips) {
                    *strip = down(x0);
                }
            });
        }
    });
    let strips = &strips;
    let starts = &starts;
    in_bands(&mut out, columns * 4, rect[1], |row, y| {
        let line = (y - rect[1]) as usize;
        let pixels = row.as_chunks_mut::<4>().0;
        for (&x0, strip) in starts.iter().zip(strips) {
            let lanes = STRIP.min(columns - x0);
            for (pixel, sum) in pixels[x0..x0 + lanes].iter_mut().zip(&strip[line * lanes..(line + 1) * lanes]) {
                *pixel = straight(*sum);
            }
        }
    });
    out
}

/// A premultiplied integer pixel (channels times alpha, alpha times 255)
/// back to straight bytes, rounded.
fn straight([r, g, b, a]: [u32; 4]) -> [u8; 4] {
    if a == 0 {
        return [0; 4];
    }
    let (wide, half) = (u64::from(a), u64::from(a) / 2);
    let channel = |c: u32| ((u64::from(c) * 255 + half) / wide).min(255) as u8;
    [channel(r), channel(g), channel(b), ((a + 127) / 255).min(255) as u8]
}

/// Runs `fill` on each row of `rows` (`width` items each, the first canvas
/// row `top`), in bands on their own threads when there are enough.
pub(crate) fn in_bands<T: Send>(rows: &mut [T], width: usize, top: i64, fill: impl Fn(&mut [T], i64) + Sync) {
    if width == 0 || rows.is_empty() {
        return;
    }
    let count = rows.len() / width;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(MAX_THREADS));
    let band = count.div_ceil(threads).max(16) * width;
    let fill = &fill;
    let run = move |rows: &mut [T], first: i64| {
        for (row, y) in rows.chunks_exact_mut(width).zip(first..) {
            fill(row, y);
        }
    };
    if rows.len() <= band {
        run(rows, top);
        return;
    }
    std::thread::scope(|scope| {
        for (i, rows) in rows.chunks_mut(band).enumerate() {
            scope.spawn(move || run(rows, top + (i * band / width) as i64));
        }
    });
}

/// One pixel of an adjustment layer: `below` (the composite so far) mixed
/// towards `effect` (it through the effect, blended by `blend`) by `k`,
/// the mask times the opacity, in premultiplied alpha. Where the
/// composite is opaque this is source-over of the effect at alpha `k`
/// with the blend mode; where it isn't, the alpha moves towards the
/// effect's rather than thickening, so a half-clear pixel under an HSV
/// layer stays half clear and a blurred edge softens.
pub(crate) fn mix(blend: Blend, below: [u8; 4], effect: [u8; 4], k: f32) -> [u8; 4] {
    if below == effect || k <= 0.0 {
        return below;
    }
    if k >= 1.0 && blend == Blend::Normal {
        return effect;
    }
    let (alpha_b, alpha_e) = (UNIT[usize::from(below[3])], UNIT[usize::from(effect[3])]);
    let alpha = alpha_b + (alpha_e - alpha_b) * k;
    if alpha <= 0.0 {
        return below;
    }
    let mut out = [0; 4];
    for i in 0..3 {
        let (cb, ce) = (UNIT[usize::from(below[i])], UNIT[usize::from(effect[i])]);
        // Where there's nothing below, the effect shows unblended.
        let blended = if blend == Blend::Normal { ce } else { (1.0 - alpha_b) * ce + alpha_b * blend.apply(cb, ce) };
        out[i] = byte((cb * alpha_b + (blended * alpha_e - cb * alpha_b) * k) / alpha);
    }
    out[3] = byte(alpha);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The largest difference of any channel, premultiplied, or alpha,
    /// between the boxes and the exact kernel at `radius`, over all of a
    /// `width` × `height` picture drawn by `paint`.
    fn worst(radius: f32, width: u32, height: u32, paint: impl Fn(u32, u32) -> [u8; 4]) -> u8 {
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                pixels.extend_from_slice(&paint(x, y));
            }
        }
        let base = Frame { pixels: &pixels, x: 0, y: 0, width: width as usize };
        let rect = [0, 0, i64::from(width), i64::from(height)];
        let boxes = Boxes::of(radius).expect("past BOX_FROM");
        let fast = box_blur(boxes, &base, rect, (width, height));
        let exact = blur(radius, &base, rect, (width, height));
        let weighed = |pixel: &[u8; 4]| {
            let alpha = u32::from(pixel[3]);
            [0, 1, 2].map(|i| ((u32::from(pixel[i]) * alpha + 127) / 255) as u8).into_iter().chain([pixel[3]])
        };
        fast.as_chunks::<4>()
            .0
            .iter()
            .zip(exact.as_chunks::<4>().0)
            .flat_map(|(a, b)| weighed(a).zip(weighed(b)).map(|(a, b)| a.abs_diff(b)))
            .max()
            .unwrap_or(0)
    }

    /// Past `BOX_FROM` the boxes look as the exact Gaussian does, within
    /// `BOX_TOLERANCE` a channel: on a hard corner of colour, an edge of
    /// clear, and on a busy picture.
    #[test]
    fn the_boxes_match_the_exact_blur() {
        let edge =
            |x: u32, y: u32| -> [u8; 4] { if x < 60 && y < 50 { [250, 30, 10, 255] } else { [5, 40, 220, 255] } };
        let clear = |x: u32, _: u32| -> [u8; 4] { if x < 60 { [200, 120, 0, 255] } else { [0, 0, 0, 0] } };
        let busy = |x: u32, y: u32| -> [u8; 4] {
            [(x * 37 + y * 11) as u8, (y * 53 + 7) as u8, (x * y * 5 + 40) as u8, 120 + ((x ^ y) % 136) as u8]
        };
        let mut seen = 0;
        for radius in [BOX_FROM, 12.5, 23.5, 40.0, 97.0] {
            for paint in [&edge as &dyn Fn(u32, u32) -> [u8; 4], &clear, &busy] {
                let worst = worst(radius, 120, 100, paint);
                seen = seen.max(worst);
                assert!(worst <= BOX_TOLERANCE, "radius {radius}: {worst} apart");
            }
        }
        eprintln!("the boxes are at most {seen} from the exact blur");
    }

    /// The boxes' variance is the Gaussian's, and they reach no further
    /// than the margin says.
    #[test]
    fn the_boxes_are_the_gaussian_s_width() {
        for radius in [BOX_FROM, 17.3, 50.0, 400.0, MOST_RADIUS] {
            let boxes = Boxes::of(radius).expect("past BOX_FROM");
            let (r, a) = (boxes.inner as f64, boxes.edge as f64 / FRACTION as f64);
            let one = (r * (r + 1.0) * (2.0 * r + 1.0) / 3.0 + 2.0 * a * (r + 1.0).powi(2)) / (2.0 * r + 1.0 + 2.0 * a);
            let sigma = f64::from(radius) / 3.0;
            assert!((3.0 * one - sigma * sigma).abs() / (sigma * sigma) < 0.01, "radius {radius}");
            assert!(boxes.reach() <= Effect::Blur { radius }.margin());
        }
        assert!(Boxes::of(BOX_FROM - 0.5).is_none(), "the exact kernel below");
    }
}
