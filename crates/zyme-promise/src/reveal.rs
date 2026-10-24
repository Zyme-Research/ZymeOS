//! Blur, noise and erase: brushes that reveal an effect. When a stroke
//! starts, the whole layer's effect is made once (a blurred copy, a grained
//! copy, or nothing at all for erase); each dab then mixes the layer towards
//! it, as far as the stroke's strength. Within one stroke dabs pile up in a
//! mask that saturates at full, so the stroke is smooth but going over the
//! same place again never goes past its strength. Ported from
//! Zyme Draw's reveal engine (`brushCore.js`, `blur.jsx`, `dust.jsx`).
//!
//! Mixing and blurring happen with premultiplied alpha, so colour doesn't
//! bleed in from transparent pixels.

use image::{Rgba, RgbaImage};

use crate::brush::{Spacing, dab_alpha};
use crate::rect::Rect;
use crate::tools::Settings;

/// What a stroke reveals.
pub enum Effect {
    /// Blur with this radius (its Gaussian sigma), in pixels.
    Blur(f32),
    /// Monochrome grain, from this seed.
    Noise(u64),
    /// Transparency.
    Erase,
}

enum Target {
    Pixels(RgbaImage),
    Clear,
}

/// A stroke in progress on one layer.
pub struct Reveal {
    before: RgbaImage,
    target: Target,
    /// How far each pixel has been revealed so far, 0–1.
    mask: Vec<f32>,
    settings: Settings,
    spacing: Spacing,
}

impl Reveal {
    pub fn begin(layer: &RgbaImage, effect: Effect, settings: Settings) -> Reveal {
        let target = match effect {
            Effect::Blur(radius) => Target::Pixels(blur(layer, radius)),
            Effect::Noise(seed) => Target::Pixels(noise(layer, seed)),
            Effect::Erase => Target::Clear,
        };
        let radius = settings.size / 2.0;
        Reveal {
            before: layer.clone(),
            target,
            mask: vec![0.0; layer.len() / 4],
            settings,
            // Zyme Draw's spacing: a dab every 35% of the radius.
            spacing: Spacing::new(radius * 0.35),
        }
    }

    /// Moves the stroke to (`x`, `y`) in the layer's own pixels, and returns
    /// what changed there.
    pub fn to(&mut self, layer: &mut RgbaImage, x: f32, y: f32) -> Rect {
        let mut changed = Rect::sized(0, 0, 0, 0);
        let mut dabs = Vec::new();
        self.spacing.to(x, y, |x, y| dabs.push((x, y)));
        for (x, y) in dabs {
            changed = changed.union(self.dab(layer, x, y));
        }
        changed
    }

    fn dab(&mut self, layer: &mut RgbaImage, cx: f32, cy: f32) -> Rect {
        let r = self.settings.size / 2.0;
        let area = Rect::around(cx, cy, r).clip(layer.width(), layer.height());
        let width = layer.width() as usize;
        for y in area.y0..area.y1 {
            for x in area.x0..area.x1 {
                let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
                let alpha = dab_alpha(d, r, self.settings.softness);
                if alpha <= 0.0 {
                    continue;
                }
                // Source-over: overlapping dabs fill in towards 1.
                let index = y as usize * width + x as usize;
                let mask = &mut self.mask[index];
                *mask += alpha * (1.0 - *mask);
                let k = *mask * self.settings.strength;
                let (px, py) = (x as u32, y as u32);
                let before = *self.before.get_pixel(px, py);
                let pixel = match &self.target {
                    Target::Pixels(target) => mix(before, *target.get_pixel(px, py), k),
                    Target::Clear => {
                        let mut cleared = before;
                        cleared[3] = (f32::from(before[3]) * (1.0 - k)).round() as u8;
                        cleared
                    }
                };
                layer.put_pixel(px, py, pixel);
            }
        }
        area
    }
}

/// `a` towards `b` by `k`, in premultiplied alpha.
fn mix(a: Rgba<u8>, b: Rgba<u8>, k: f32) -> Rgba<u8> {
    let (a, b) = (premultiply(a), premultiply(b));
    unpremultiply(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k))
}

pub fn premultiply(pixel: Rgba<u8>) -> [f32; 4] {
    let alpha = f32::from(pixel[3]) / 255.0;
    [f32::from(pixel[0]) * alpha, f32::from(pixel[1]) * alpha, f32::from(pixel[2]) * alpha, f32::from(pixel[3])]
}

pub fn unpremultiply(pixel: [f32; 4]) -> Rgba<u8> {
    let alpha = pixel[3].clamp(0.0, 255.0);
    if alpha < 0.5 {
        return Rgba([0; 4]);
    }
    let scale = 255.0 / alpha;
    Rgba([
        (pixel[0] * scale).round().clamp(0.0, 255.0) as u8,
        (pixel[1] * scale).round().clamp(0.0, 255.0) as u8,
        (pixel[2] * scale).round().clamp(0.0, 255.0) as u8,
        alpha.round() as u8,
    ])
}

/// A Gaussian blur of `sigma` pixels, approximated by three box blurs each
/// way, which costs the same at any radius. Beyond the layer's edge is
/// transparent, so a layer's edge softens as it's blurred.
pub fn blur(image: &RgbaImage, sigma: f32) -> RgbaImage {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let mut pixels: Vec<[f32; 4]> = image.pixels().map(|pixel| premultiply(*pixel)).collect();
    let mut line = Vec::new();
    for radius in box_radii(sigma) {
        for y in 0..height {
            line.clear();
            line.extend((0..width).map(|x| pixels[y * width + x]));
            box_line(&line, radius, |x, value| pixels[y * width + x] = value);
        }
        for x in 0..width {
            line.clear();
            line.extend((0..height).map(|y| pixels[y * width + x]));
            box_line(&line, radius, |y, value| pixels[y * width + x] = value);
        }
    }
    let mut blurred = RgbaImage::new(image.width(), image.height());
    for (pixel, value) in blurred.pixels_mut().zip(pixels) {
        *pixel = unpremultiply(value);
    }
    blurred
}

/// The radii of three box blurs that together approximate a Gaussian of
/// `sigma` (Kovesi, "Fast almost-Gaussian filtering").
fn box_radii(sigma: f32) -> [usize; 3] {
    let n = 3.0;
    let ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut lower = ideal.floor() as i64;
    if lower % 2 == 0 {
        lower -= 1;
    }
    let lower = lower.max(1);
    let wl = lower as f32;
    let m = ((12.0 * sigma * sigma - n * wl * wl - 4.0 * n * wl - 3.0 * n) / (-4.0 * wl - 4.0)).round() as i64;
    std::array::from_fn(|i| {
        let width = if (i as i64) < m { lower } else { lower + 2 };
        ((width - 1) / 2) as usize
    })
}

/// One box blur along a line, with nothing beyond its ends.
fn box_line(line: &[[f32; 4]], radius: usize, mut out: impl FnMut(usize, [f32; 4])) {
    let size = (2 * radius + 1) as f32;
    let mut sum = [0.0f32; 4];
    for value in line.iter().take(radius) {
        add(&mut sum, value, 1.0);
    }
    for i in 0..line.len() {
        if let Some(entering) = line.get(i + radius) {
            add(&mut sum, entering, 1.0);
        }
        out(i, sum.map(|channel| channel / size));
        if let Some(leaving) = i.checked_sub(radius).and_then(|j| line.get(j)) {
            add(&mut sum, leaving, -1.0);
        }
    }
}

fn add(sum: &mut [f32; 4], value: &[f32; 4], sign: f32) {
    for (total, channel) in sum.iter_mut().zip(value) {
        *total += channel * sign;
    }
}

/// The side of one grain cell, in canvas pixels: each cell is one offset.
/// The canvas is seen at its fit zoom, 0.38–0.5 depending on the window
/// (0.38 for the opening one), and the screen averages finer grain away,
/// so the saved piece came out grainier than the one you made
/// (`core/app-feel.md` §3.2, "the preview must match the export"). At 0.38
/// a 2 × 2 cell kept about 57% of its amplitude, a 3 × 3 about 71%, and a
/// 4 × 4 about 78%: the smallest that stays within a quarter of 1:1
/// (`grain_reads_the_same_at_fit_as_at_1_to_1`).
pub const GRAIN_CELL: u32 = 4;

/// Zyme Draw's "Dust": the same random offset, up to ±90, added to red,
/// green and blue, so the grain is grey. One offset per cell of
/// `GRAIN_CELL` pixels a side, so it reads the same at fit as at 1:1.
pub fn noise(image: &RgbaImage, seed: u64) -> RgbaImage {
    const STRENGTH: i32 = 90;
    let mut rng = fastrand::Rng::with_seed(seed);
    let columns = image.width().div_ceil(GRAIN_CELL);
    let offsets: Vec<i32> =
        (0..columns * image.height().div_ceil(GRAIN_CELL)).map(|_| rng.i32(-STRENGTH..=STRENGTH)).collect();
    let mut grained = image.clone();
    for (x, y, pixel) in grained.enumerate_pixels_mut() {
        let offset = offsets[((y / GRAIN_CELL) * columns + x / GRAIN_CELL) as usize];
        for channel in &mut pixel.0[..3] {
            *channel = (i32::from(*channel) + offset).clamp(0, 255) as u8;
        }
    }
    grained
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(size: f32, strength: f32) -> Settings {
        Settings { size, softness: 0.5, strength, radius: 4.0 }
    }

    #[test]
    fn blur_keeps_a_flat_colour_flat_inside() {
        let image = RgbaImage::from_pixel(40, 40, Rgba([120, 60, 30, 255]));
        let blurred = blur(&image, 3.0);
        assert_eq!(*blurred.get_pixel(20, 20), Rgba([120, 60, 30, 255]));
        assert!(blurred.get_pixel(0, 0)[3] < 255, "the edge fades into what's beyond it");
    }

    #[test]
    fn blur_spreads_a_point() {
        let mut image = RgbaImage::from_pixel(21, 21, Rgba([0, 0, 0, 255]));
        image.put_pixel(10, 10, Rgba([255, 255, 255, 255]));
        let blurred = blur(&image, 2.0);
        assert!(blurred.get_pixel(10, 10)[0] < 255);
        assert!(blurred.get_pixel(12, 10)[0] > 0);
        assert_eq!(blurred.get_pixel(20, 10)[0], 0);
    }

    #[test]
    fn erase_goes_to_transparent_and_doesnt_add_up_in_one_stroke() {
        let mut layer = RgbaImage::from_pixel(20, 20, Rgba([10, 20, 30, 255]));
        let mut stroke = Reveal::begin(&layer, Effect::Erase, settings(10.0, 1.0));
        stroke.to(&mut layer, 10.5, 10.5);
        assert_eq!(layer.get_pixel(10, 10)[3], 0);
        assert_eq!(layer.get_pixel(0, 0)[3], 255);

        let mut layer = RgbaImage::from_pixel(20, 20, Rgba([10, 20, 30, 255]));
        let mut stroke = Reveal::begin(&layer, Effect::Erase, settings(10.0, 0.5));
        for x in [10.5, 11.0, 11.5, 10.5] {
            stroke.to(&mut layer, x, 10.5);
        }
        assert_eq!(layer.get_pixel(10, 10)[3], 128, "half strength stays half");
    }

    #[test]
    fn noise_is_grey_and_seeded() {
        let image = RgbaImage::from_pixel(8, 8, Rgba([128, 128, 128, 255]));
        let grained = noise(&image, 1);
        assert_eq!(grained, noise(&image, 1));
        assert!(grained.pixels().all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255));
        assert!(grained.pixels().any(|p| p[0] != 128));
    }

    /// `values`, a `size` × `size` grid, box-downsampled to `scale`: each
    /// output pixel the area-weighted mean of the pixels its box covers, as
    /// the screen averages the canvas at that zoom.
    fn box_down(values: &[f32], size: usize, scale: f32) -> Vec<f32> {
        let out = (size as f32 * scale) as usize;
        let span = 1.0 / scale;
        // Each output column's (input index, weight) pairs; the same for rows.
        let weights: Vec<Vec<(usize, f32)>> = (0..out)
            .map(|i| {
                let (a, b) = (i as f32 * span, (i + 1) as f32 * span);
                (a as usize..(b.ceil() as usize).min(size))
                    .map(|j| (j, ((j + 1) as f32).min(b) - (j as f32).max(a)))
                    .filter(|&(_, w)| w > 0.0)
                    .collect()
            })
            .collect();
        let mut result = Vec::with_capacity(out * out);
        for rows in &weights {
            for columns in &weights {
                let (mut sum, mut total) = (0.0, 0.0);
                for &(y, wy) in rows {
                    for &(x, wx) in columns {
                        sum += values[y * size + x] * wy * wx;
                        total += wy * wx;
                    }
                }
                result.push(sum / total);
            }
        }
        result
    }

    fn deviation(values: &[f32]) -> f32 {
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len() as f32).sqrt()
    }

    #[test]
    fn grain_reads_the_same_at_fit_as_at_1_to_1() {
        // Mid grey, so no offset clips and the grain is all there is.
        const SIZE: usize = 600;
        let image = RgbaImage::from_pixel(SIZE as u32, SIZE as u32, Rgba([128, 128, 128, 255]));
        let grain: Vec<f32> = noise(&image, 7).pixels().map(|p| f32::from(p[0]) - 128.0).collect();
        let full = deviation(&grain);
        // The fit zooms of a small window, the opening one and a large one.
        for scale in [0.38, 0.45, 0.5] {
            let seen = deviation(&box_down(&grain, SIZE, scale));
            let ratio = seen / full;
            assert!(ratio > 0.75, "at {scale}× the grain keeps {ratio:.2} of its amplitude");
        }
    }
}
