//! Adjustment layers ([132]): a layer that holds an effect instead of
//! pixels, brushed on through its mask, as Affinity's are. A flatten, at
//! such a layer, takes the composite of everything below it, puts it
//! through the effect, and mixes the result back over it through the
//! layer's mask, opacity and blend; the layers above composite on top as
//! usual.
//!
//! Three effects: `blur` (a Gaussian), `noise` (Noise's grain, seeded) and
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
    /// blur's radius, rounded up; 0 for the others. A flatten of an area
    /// makes the composite below this much wider all round.
    pub fn margin(&self) -> u32 {
        match *self {
            Effect::Blur { radius } => Effect::radius(radius).ceil() as u32,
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
            return blur(Effect::radius(radius), base, rect, canvas);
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
