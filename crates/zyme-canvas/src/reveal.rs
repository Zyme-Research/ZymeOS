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

use crate::brush::Settings;
use crate::brush::{Spacing, dab_alpha};
use crate::rect::Rect;

/// What a stroke reveals.
pub(crate) enum Effect {
    /// Blur with this radius (its Gaussian sigma), in pixels.
    Blur(f32),
    /// Monochrome grain, from this seed.
    Noise(u64),
    /// Transparency.
    Erase,
    /// One colour everywhere: what Erase (black) and the mask Brush (its
    /// foreground grey) reveal on a mask (black hides, white shows;
    /// `Canvas` paints a mask as opaque grey).
    Flat(Rgba<u8>),
}

enum Target {
    Pixels(RgbaImage),
    Flat(Rgba<u8>),
    Clear,
}

/// A stroke in progress on one layer.
pub(crate) struct Reveal {
    before: RgbaImage,
    target: Target,
    /// How far each pixel has been revealed so far, 0–1.
    mask: Vec<f32>,
    settings: Settings,
    spacing: Spacing,
}

impl Reveal {
    pub(crate) fn begin(layer: &RgbaImage, effect: Effect, settings: Settings) -> Reveal {
        let target = match effect {
            Effect::Blur(radius) => Target::Pixels(blur(layer, radius)),
            Effect::Noise(seed) => Target::Pixels(noise(layer, seed)),
            Effect::Erase => Target::Clear,
            Effect::Flat(colour) => Target::Flat(colour),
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
    pub(crate) fn to(&mut self, layer: &mut RgbaImage, x: f32, y: f32) -> Rect {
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
                    Target::Flat(colour) => mix(before, *colour, k),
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

pub(crate) fn premultiply(pixel: Rgba<u8>) -> [f32; 4] {
    let alpha = f32::from(pixel[3]) / 255.0;
    [f32::from(pixel[0]) * alpha, f32::from(pixel[1]) * alpha, f32::from(pixel[2]) * alpha, f32::from(pixel[3])]
}

pub(crate) fn unpremultiply(pixel: [f32; 4]) -> Rgba<u8> {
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
///
/// Since [62] a stroke's layer can be the whole canvas, and blurring that a
/// pass at a time took 117 ms on one thread, seven frames at the press;
/// banding each pass onto threads only halved it, since every pass took the
/// whole image through memory. So each row has its three passes while it's
/// in the cache, and then each strip of columns is gathered into a buffer of
/// its own and has its three, the rows in bands and the strips on threads.
/// The image goes through memory about twice.
pub(crate) fn blur(image: &RgbaImage, sigma: f32) -> RgbaImage {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let mut blurred = RgbaImage::new(image.width(), image.height());
    if width == 0 || height == 0 {
        return blurred;
    }
    let radii = box_radii(sigma);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(BLUR_THREADS));
    let rows = height.div_ceil(threads);
    let raw = image.as_raw();
    let mut pixels = vec![[0.0f32; 4]; width * height];
    in_bands(&mut pixels, width, rows, |y0, band| {
        let mut line = Vec::with_capacity(width);
        for (y, row) in (y0..).zip(band.chunks_exact_mut(width)) {
            let from = raw[y * width * 4..(y + 1) * width * 4].as_chunks::<4>().0;
            for (pixel, from) in row.iter_mut().zip(from) {
                *pixel = premultiply(Rgba(*from));
            }
            for radius in radii {
                line.clear();
                line.extend_from_slice(row);
                box_line(&line, radius, |x, value| row[x] = value);
            }
        }
    });
    // Each strip comes back as its own rows, `STRIP` pixels wide or less.
    let strips: Vec<usize> = (0..width).step_by(STRIP).collect();
    let mut blurred_strips: Vec<Vec<[u8; 4]>> = vec![Vec::new(); strips.len()];
    let per_thread = strips.len().div_ceil(threads);
    std::thread::scope(|scope| {
        for (starts, outs) in strips.chunks(per_thread).zip(blurred_strips.chunks_mut(per_thread)) {
            let pixels = &pixels;
            scope.spawn(move || {
                for (&x0, out) in starts.iter().zip(outs) {
                    *out = blur_strip(pixels, width, height, x0..(x0 + STRIP).min(width), radii);
                }
            });
        }
    });
    in_bands(blurred.as_mut(), width * 4, rows, |y0, band| {
        for (y, row) in (y0..).zip(band.chunks_exact_mut(width * 4)) {
            let row = row.as_chunks_mut::<4>().0;
            for (&x0, strip) in strips.iter().zip(&blurred_strips) {
                let side = (x0 + STRIP).min(width) - x0;
                row[x0..x0 + side].copy_from_slice(&strip[y * side..(y + 1) * side]);
            }
        }
    });
    blurred
}

/// The most threads a blur splits into.
const BLUR_THREADS: usize = 16;

/// How many columns a blur takes down the image at once: 2000 rows of 32 are
/// 1 MB of premultiplied pixels, which stays in the cache for three passes.
const STRIP: usize = 32;

/// Runs `work` on `out` in bands of `rows` rows of `stride` items, each on a
/// thread of its own, with the row each band starts at.
fn in_bands<T: Send>(out: &mut [T], stride: usize, rows: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let size = (rows * stride).max(1);
    if out.len() <= size {
        work(0, out);
        return;
    }
    std::thread::scope(|scope| {
        for (i, band) in out.chunks_mut(size).enumerate() {
            let work = &work;
            scope.spawn(move || work(i * rows, band));
        }
    });
}

/// The columns `columns` of `pixels` (`width` × `height`, premultiplied, their
/// rows blurred), box blurred down by each of `radii` and unpremultiplied:
/// their own rows, `columns.len()` wide.
fn blur_strip(
    pixels: &[[f32; 4]],
    width: usize,
    height: usize,
    columns: std::ops::Range<usize>,
    radii: [usize; 3],
) -> Vec<[u8; 4]> {
    let side = columns.len();
    // Column by column, so each column is one run.
    let mut strip = vec![[0.0f32; 4]; side * height];
    for (y, row) in pixels.chunks_exact(width).enumerate() {
        for (i, pixel) in row[columns.clone()].iter().enumerate() {
            strip[i * height + y] = *pixel;
        }
    }
    let mut line = Vec::with_capacity(height);
    for column in strip.chunks_exact_mut(height) {
        for radius in radii {
            line.clear();
            line.extend_from_slice(column);
            box_line(&line, radius, |y, value| column[y] = value);
        }
    }
    let mut out = vec![[0u8; 4]; side * height];
    for (i, column) in strip.chunks_exact(height).enumerate() {
        for (y, value) in column.iter().enumerate() {
            out[y * side + i] = unpremultiply(*value).0;
        }
    }
    out
}

/// The radii of three box blurs that together approximate a Gaussian of
/// `sigma` (Kovesi, "Fast almost-Gaussian filtering").
pub(crate) fn box_radii(sigma: f32) -> [usize; 3] {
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

/// Zyme Draw's "Dust": a random offset, up to ±90, added to red, green
/// and blue, so the grain is grey. One offset per canvas pixel ([128]):
/// white noise, so the grain is as fine as the picture.
///
/// It survives the fit zoom because the screen doesn't average: both of
/// Slint's renderers (Qt's `QPainter` with smooth pixmaps, and femtovg
/// without mipmaps) scale the canvas down bilinearly, each screen pixel
/// mixing the 2 × 2 canvas pixels around one point. So the grain is drawn
/// at screen scale, a grain per screen pixel, keeping about two thirds of
/// its 1:1 amplitude at fit (`grain_survives_the_screen_at_fit`). [59]'s
/// 4 × 4 cells assumed a box average, Zyme Draw's browser canvas, which
/// keeps only about 0.38 of pixel grain at 0.38.
pub(crate) fn noise(image: &RgbaImage, seed: u64) -> RgbaImage {
    const STRENGTH: i32 = 90;
    let mut rng = fastrand::Rng::with_seed(seed);
    let mut grained = image.clone();
    for pixel in grained.pixels_mut() {
        let offset = rng.i32(-STRENGTH..=STRENGTH);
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

    /// The blur as it was before [62], on one thread, column by column.
    fn blur_on_one_thread(image: &RgbaImage, sigma: f32) -> RgbaImage {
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

    /// Split into bands, the blur is the one it was, to rounding: the sums
    /// down a column start at each band, not at the top.
    #[test]
    fn the_banded_blur_is_the_blur_it_was() {
        let mut rng = fastrand::Rng::with_seed(62);
        let image = RgbaImage::from_fn(97, 413, |_, _| Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
        for sigma in [1.0, 6.0, 20.0] {
            let (banded, one) = (blur(&image, sigma), blur_on_one_thread(&image, sigma));
            let most = banded.as_raw().iter().zip(one.as_raw()).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(most <= Some(1), "sigma {sigma}: off by {most:?}");
        }
        let tiny = RgbaImage::from_pixel(1, 3, Rgba([9, 9, 9, 255]));
        assert_eq!(blur(&tiny, 4.0), blur_on_one_thread(&tiny, 4.0));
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

    /// `values`, a `size` × `size` grid, scaled to `scale` as the screen
    /// scales the canvas: each output pixel sampled bilinearly at its
    /// centre mapped back, `(i + 0.5) / scale − 0.5`, from the 2 × 2 pixels
    /// around it, with no averaging past them (Qt's `QPainter` with
    /// `SmoothPixmapTransform`, and femtovg without mipmaps).
    fn screen_down(values: &[f32], size: usize, scale: f32) -> Vec<f32> {
        let out = (size as f32 * scale) as usize;
        // Each output column's two (input index, weight) pairs; the same for rows.
        let taps: Vec<[(usize, f32); 2]> = (0..out)
            .map(|i| {
                let at = ((i as f32 + 0.5) / scale - 0.5).clamp(0.0, (size - 1) as f32);
                let (left, t) = (at.floor() as usize, at.fract());
                [(left, 1.0 - t), ((left + 1).min(size - 1), t)]
            })
            .collect();
        let mut result = Vec::with_capacity(out * out);
        for rows in &taps {
            for columns in &taps {
                let sum: f32 = rows
                    .iter()
                    .flat_map(|&(y, wy)| columns.iter().map(move |&(x, wx)| values[y * size + x] * wy * wx))
                    .sum();
                result.push(sum);
            }
        }
        result
    }

    fn deviation(values: &[f32]) -> f32 {
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len() as f32).sqrt()
    }

    #[test]
    fn grain_is_one_canvas_pixel() {
        // Mid grey, so no offset clips and the grain is all there is.
        let image = RgbaImage::from_pixel(64, 64, Rgba([128, 128, 128, 255]));
        let grained = noise(&image, 3);
        let pairs = grained.pixels().zip(grained.pixels().skip(1)).filter(|(a, b)| a[0] != b[0]).count();
        // Cells would repeat an offset along a row; one per pixel almost never does.
        assert!(pairs > 64 * 64 * 9 / 10, "{pairs} neighbours differ");
    }

    #[test]
    fn grain_survives_the_screen_at_fit() {
        // Mid grey, so no offset clips and the grain is all there is.
        const SIZE: usize = 600;
        let image = RgbaImage::from_pixel(SIZE as u32, SIZE as u32, Rgba([128, 128, 128, 255]));
        let grain: Vec<f32> = noise(&image, 7).pixels().map(|p| f32::from(p[0]) - 128.0).collect();
        let full = deviation(&grain);
        // The fit zooms of a small window, the opening one and a large one.
        // 0.5 is the worst: every sample falls halfway between pixels.
        for scale in [0.38, 0.45, 0.5] {
            let seen = deviation(&screen_down(&grain, SIZE, scale));
            let ratio = seen / full;
            assert!(ratio > 0.45, "at {scale}× the grain keeps {ratio:.2} of its amplitude");
        }
    }
}
