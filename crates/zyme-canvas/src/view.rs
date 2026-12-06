//! The canvas on screen ([178], #303): only the part of it the view shows,
//! at the view's own pixels, handed to Slint as an image that's drawn 1:1.
//!
//! Before, every frame handed Slint the whole flatten, document-sized, and
//! Qt converted all of it and scaled it to the window on the CPU: at 4096²
//! that cost more than Z's own work (`core/performance.md`, rule 2). Now
//! the piece keeps its flatten (`Piece::flat`, full resolution, what saves
//! and exports read) and, beside it, the canvas halved again and again
//! (the levels, premultiplied, each pixel the 2 × 2 average of the one
//! before), and the view is sampled from them:
//!
//! - **Zoomed in** to 100% and past, each screen pixel shows the canvas
//!   pixel under its centre (nearest, pixels as squares).
//! - **Zoomed out**, from the smallest level still at or above the size on
//!   screen, bilinearly: between 50% and 100% the flatten itself, at 25–50%
//!   its first halving, and so on. As Viz's levels are (`apps/viz.md`), so
//!   a fitted canvas is averaged rather than aliased.
//!
//! A change on the canvas (`View::changed`) marks the levels stale there and
//! the views behind; the next `show` brings the levels it needs up to date
//! in that rectangle only, and samples only the part of the view it
//! reaches. A pan or a zoom re-samples the whole view from the levels as
//! they are: nothing is flattened again.
//!
//! The image is the canvas laid on its ground (`Ground`: a checkerboard
//! where it's clear, [485], or white for an app that wants it), opaque, as
//! `SharedPixelBuffer<Rgb8Pixel>`:
//! Qt 6's raster `QPixmap::fromImage` turns every format Slint hands it
//! into its own (RGB32 for an opaque image), and RGB888 is the cheapest of
//! the three to turn (`core/performance.md`, Findings).
//!
//! There are two views, as there were two canvases before: each `show`
//! paints the one not shown last. Slint holds the image it shows, so
//! painting that one would copy it first.

use std::ops::Range;

use image::RgbaImage;
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};

use crate::rect::Rect;

/// The most threads painting splits into.
const PAINT_THREADS: usize = 8;

/// The fewest pixels a band of painting gets, so a thread is worth starting.
const PAINT_PIXELS: usize = 64 * 1024;

/// The deepest level kept: 4096 times smaller than the canvas.
const MAX_LEVEL: usize = 12;

/// What shows where the whole canvas is clear ([485]). Never part of the
/// piece: only the view draws it, and nothing exports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ground {
    /// The usual two neutral greys in squares (`CHECK` physical pixels,
    /// fixed to the view): the canvas's alpha shown as alpha. Z's.
    #[default]
    Checker,
    /// White, as every canvas showed before [485]: an app whose pieces lie
    /// on a ground of their own (Deck, Promise) keeps it explicitly.
    White,
}

/// The checkerboard's square, in the view's physical pixels.
const CHECK: i32 = 10;

/// The checkerboard's two greys, light and dark.
const CHECK_GREYS: [u8; 2] = [0xE6, 0xBF];

impl Ground {
    /// The ground's grey at the view's pixel (`x`, `y`).
    fn at(self, x: i32, y: i32) -> u8 {
        match self {
            Ground::White => u8::MAX,
            Ground::Checker => CHECK_GREYS[((x.div_euclid(CHECK) + y.div_euclid(CHECK)) & 1) as usize],
        }
    }
}

/// Where the canvas is in the view, in the view's physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    /// The canvas's top left corner, from the view's top left.
    pub origin: (f32, f32),
    /// Physical pixels per canvas pixel.
    pub zoom: f32,
    /// The view's size.
    pub size: (u32, u32),
}

impl Sight {
    /// The whole canvas at 1:1, in a view its own size: what a piece shows
    /// before a camera says otherwise (and what the tests read).
    pub fn whole(size: (u32, u32)) -> Sight {
        Sight { origin: (0.0, 0.0), zoom: 1.0, size }
    }

    /// The view's pixels the canvas (`canvas` its size) covers, its edges
    /// rounded to the nearest pixel: where the image goes.
    pub fn covers(&self, canvas: (u32, u32)) -> Rect {
        let edge = |origin: f32, side: u32, view: u32| {
            let near = origin.round().max(0.0);
            let far = (origin + side as f32 * self.zoom).round().min(view as f32).max(near);
            (near as i32, far as i32)
        };
        let (x0, x1) = edge(self.origin.0, canvas.0, self.size.0);
        let (y0, y1) = edge(self.origin.1, canvas.1, self.size.1);
        Rect { x0, y0, x1, y1 }
    }

    /// The level sampled: the smallest at or above the size on screen (0,
    /// the flatten, from 50% up).
    pub(crate) fn level(&self) -> usize {
        if self.zoom >= 1.0 || self.zoom <= 0.0 {
            return 0;
        }
        ((1.0 / f64::from(self.zoom)).log2().floor() as usize).min(MAX_LEVEL)
    }

    /// The view's pixels a change to canvas rectangle `changed` can reach,
    /// sampled at `level`: a pixel past it on each side, and for a level,
    /// two of its pixels (bilinear reads one each way).
    fn reach(&self, changed: Rect, level: usize) -> Rect {
        if changed.is_empty() {
            return changed;
        }
        let pad = if self.zoom >= 1.0 { 1.0 } else { 2.0 * f64::from(1u32 << level) + 1.0 };
        let (zoom, (ox, oy)) = (f64::from(self.zoom), (f64::from(self.origin.0), f64::from(self.origin.1)));
        let at = |origin: f64, canvas: i32, pad: f64| origin + (f64::from(canvas) + pad) * zoom;
        Rect {
            x0: at(ox, changed.x0, -pad).floor() as i32 - 1,
            y0: at(oy, changed.y0, -pad).floor() as i32 - 1,
            x1: at(ox, changed.x1, pad).ceil() as i32 + 1,
            y1: at(oy, changed.y1, pad).ceil() as i32 + 1,
        }
    }
}

/// The canvas on screen as Slint gets it: the image and where its top left
/// goes in the view, in physical pixels. It's drawn 1:1.
pub struct Shown {
    pub image: Image,
    pub at: (i32, i32),
}

/// A halving of the canvas, premultiplied: level `k` is `2^k` times smaller,
/// each pixel the average of the 2 × 2 under it (the edge's own pixel
/// repeated where an odd side runs out).
struct Level {
    width: u32,
    height: u32,
    pixels: Vec<[u8; 4]>,
    /// What's changed on the canvas since it was last brought up to date,
    /// in canvas pixels.
    stale: Rect,
}

/// One of the two views.
struct Buffer {
    pixels: SharedPixelBuffer<Rgb8Pixel>,
    /// What it was painted for, and the view's pixels it covers; `None`
    /// before it's painted, or once the canvas changed size.
    sight: Option<Sight>,
    covers: Rect,
    /// What's changed on the canvas since it was painted.
    behind: Rect,
}

impl Buffer {
    fn new() -> Buffer {
        Buffer { pixels: SharedPixelBuffer::new(0, 0), sight: None, covers: Rect::sized(0, 0, 0, 0), behind: none() }
    }
}

/// The canvas on screen: the levels and the two views.
pub(crate) struct View {
    levels: Vec<Level>,
    buffers: [Buffer; 2],
    /// The view shown last.
    shown: usize,
    /// What shows where the canvas is clear.
    ground: Ground,
}

fn none() -> Rect {
    Rect::sized(0, 0, 0, 0)
}

impl View {
    pub(crate) fn new(ground: Ground) -> View {
        View { levels: Vec::new(), buffers: [Buffer::new(), Buffer::new()], shown: 0, ground }
    }

    pub(crate) fn ground(&self) -> Ground {
        self.ground
    }

    /// The canvas laid on `ground` from now on: both views are painted
    /// again (the levels hold no ground, so they stay).
    pub(crate) fn set_ground(&mut self, ground: Ground) {
        if ground != self.ground {
            self.ground = ground;
            for buffer in &mut self.buffers {
                buffer.sight = None;
            }
        }
    }

    /// The canvas changed size: every level and view is made again.
    pub(crate) fn reset(&mut self) {
        self.levels.clear();
        for buffer in &mut self.buffers {
            buffer.sight = None;
            buffer.behind = none();
        }
    }

    /// Canvas rectangle `rect` of the flatten changed.
    pub(crate) fn changed(&mut self, rect: Rect) {
        for level in &mut self.levels {
            level.stale = level.stale.union(rect);
        }
        for buffer in &mut self.buffers {
            buffer.behind = buffer.behind.union(rect);
        }
    }

    /// The view as `sight` sees `flat` (the flatten, straight alpha, laid
    /// on the ground), if it differs from the one shown last: what changed since
    /// re-sampled, or all of it for a new sight.
    pub(crate) fn show(&mut self, flat: &RgbaImage, sight: Sight) -> Option<Shown> {
        let last = &self.buffers[self.shown];
        if last.sight == Some(sight) && last.behind.is_empty() {
            return None;
        }
        let canvas = flat.dimensions();
        let level = sight.level();
        refresh(&mut self.levels, flat, level);
        let next = 1 - self.shown;
        let buffer = &mut self.buffers[next];
        let covers = sight.covers(canvas);
        let region = if buffer.sight == Some(sight) && buffer.covers == covers {
            sight.reach(buffer.behind, level).intersect(covers)
        } else {
            let (width, height) = ((covers.x1 - covers.x0) as u32, (covers.y1 - covers.y0) as u32);
            if (buffer.pixels.width(), buffer.pixels.height()) != (width, height) {
                buffer.pixels = SharedPixelBuffer::new(width, height);
            }
            covers
        };
        if !region.is_empty() {
            let source = if level == 0 { Source::Flat(flat) } else { Source::Level(&self.levels[level - 1]) };
            paint(&mut buffer.pixels, covers, region, (sight, level, self.ground), &source);
        }
        buffer.sight = Some(sight);
        buffer.covers = covers;
        buffer.behind = none();
        self.shown = next;
        Some(Shown { image: Image::from_rgb8(buffer.pixels.clone()), at: (covers.x0, covers.y0) })
    }

    /// A drag's frame ([179], `overlay`): `frame`, the view's pixels
    /// `covers` (straight alpha), laid on the ground as it is. The view it
    /// lands in no longer shows the flatten, so the next `show` paints it
    /// whole.
    pub(crate) fn show_overlay(&mut self, frame: &RgbaImage, covers: Rect) -> Shown {
        let next = 1 - self.shown;
        let buffer = &mut self.buffers[next];
        let (width, height) = frame.dimensions();
        if (buffer.pixels.width(), buffer.pixels.height()) != (width, height) {
            buffer.pixels = SharedPixelBuffer::new(width, height);
        }
        let from = frame.as_raw().as_chunks::<4>().0;
        let row = width as usize;
        let ground = self.ground;
        in_bands(buffer.pixels.make_mut_slice(), row, 0, row, |y, out| {
            let vy = covers.y0 + y as i32;
            for (x, (pixel, &canvas)) in out.iter_mut().zip(&from[y * row..(y + 1) * row]).enumerate() {
                let [r, g, b] = on(premultiplied(canvas), ground.at(covers.x0 + x as i32, vy));
                *pixel = Rgb8Pixel::new(r, g, b);
            }
        });
        buffer.sight = None;
        buffer.behind = none();
        self.shown = next;
        Shown { image: Image::from_rgb8(buffer.pixels.clone()), at: (covers.x0, covers.y0) }
    }
}

/// A canvas pixel (straight alpha) premultiplied, as the levels hold it.
fn premultiplied(pixel: [u8; 4]) -> [u8; 4] {
    let alpha = u32::from(pixel[3]);
    std::array::from_fn(|i| if i == 3 { pixel[3] } else { ((u32::from(pixel[i]) * alpha + 127) / 255) as u8 })
}

/// A premultiplied pixel laid on the ground's `grey`, as the view shows it.
/// On white (255) it's exactly the straight pixel laid on white.
fn on(pixel: [u8; 4], grey: u8) -> [u8; 3] {
    let under = (u32::from(grey) * (255 - u32::from(pixel[3])) + 127) / 255;
    std::array::from_fn(|i| (u32::from(pixel[i]) + under).min(255) as u8)
}

/// What a level or the view is sampled from: the flatten (premultiplied as
/// it's read) or a level.
enum Source<'a> {
    Flat(&'a RgbaImage),
    Level(&'a Level),
}

impl Source<'_> {
    fn size(&self) -> (u32, u32) {
        match self {
            Source::Flat(flat) => flat.dimensions(),
            Source::Level(level) => (level.width, level.height),
        }
    }
}

/// Levels 1 to `upto` brought up to date where the canvas changed, each
/// from the one before (level 1 from the flatten), made the first time
/// they're needed.
fn refresh(levels: &mut Vec<Level>, flat: &RgbaImage, upto: usize) {
    let canvas = flat.dimensions();
    for k in 1..=upto {
        if levels.len() < k {
            let (width, height) = (canvas.0.div_ceil(1 << k), canvas.1.div_ceil(1 << k));
            levels.push(Level {
                width,
                height,
                pixels: vec![[0; 4]; width as usize * height as usize],
                stale: Rect::sized(0, 0, canvas.0, canvas.1),
            });
        }
        let (below, from) = levels.split_at_mut(k - 1);
        let level = &mut from[0];
        let stale = std::mem::replace(&mut level.stale, none()).clip(canvas.0, canvas.1);
        if stale.is_empty() {
            continue;
        }
        let rect = Rect {
            x0: stale.x0 >> k,
            y0: stale.y0 >> k,
            x1: (stale.x1 + (1 << k) - 1) >> k,
            y1: (stale.y1 + (1 << k) - 1) >> k,
        }
        .clip(level.width, level.height);
        let source = match below.last() {
            Some(before) => Source::Level(before),
            None => Source::Flat(flat),
        };
        match source {
            Source::Flat(flat) => {
                let pixels = flat.as_raw().as_chunks::<4>().0;
                halve(level, rect, flat.dimensions(), |i| premultiplied(pixels[i]));
            }
            Source::Level(before) => halve(level, rect, (before.width, before.height), |i| before.pixels[i]),
        }
    }
}

/// `rect` of `level` made again from the level before it, `size`, read
/// through `fetch` (by index).
fn halve(level: &mut Level, rect: Rect, size: (u32, u32), fetch: impl Fn(usize) -> [u8; 4] + Sync) {
    let (sw, sh) = (size.0 as usize, size.1 as usize);
    let columns = rect.x0 as usize..rect.x1 as usize;
    let width = level.width as usize;
    let rows = &mut level.pixels[rect.y0 as usize * width..rect.y1 as usize * width];
    in_bands(rows, width, rect.y0 as usize, columns.len(), |y, row| {
        let (y0, y1) = (2 * y, (2 * y + 1).min(sh - 1));
        for x in columns.clone() {
            let (x0, x1) = (2 * x, (2 * x + 1).min(sw - 1));
            let four = [fetch(y0 * sw + x0), fetch(y0 * sw + x1), fetch(y1 * sw + x0), fetch(y1 * sw + x1)];
            row[x] = std::array::from_fn(|c| ((four.iter().map(|p| u32::from(p[c])).sum::<u32>() + 2) / 4) as u8);
        }
    });
}

/// Where a screen pixel samples along one axis: the pixel (`near`) and its
/// neighbour (`far`) of the level, and how much of `far` (out of 256).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tap {
    near: u32,
    far: u32,
    weight: u32,
}

/// The taps for the view's pixels `range` along one axis, the canvas's
/// `origin` there, sampling `level` (its side `side`): nearest from 100%
/// up, else bilinear about each pixel's centre.
fn taps(range: Range<i32>, origin: f32, zoom: f32, level: usize, side: u32) -> Vec<Tap> {
    let last = i64::from(side) - 1;
    let clamp = |i: f64| (i as i64).clamp(0, last) as u32;
    let scale = f64::from(1u32 << level);
    range
        .map(|p| {
            let centre = (f64::from(p) + 0.5 - f64::from(origin)) / f64::from(zoom);
            if zoom >= 1.0 {
                let near = clamp(centre.floor());
                return Tap { near, far: near, weight: 0 };
            }
            let u = centre / scale - 0.5;
            let mut i = u.floor();
            let mut weight = ((u - i) * 256.0).round() as u32;
            if weight >= 256 {
                (i, weight) = (i + 1.0, 0);
            }
            Tap { near: clamp(i), far: clamp(i + 1.0), weight }
        })
        .collect()
}

/// `region` of the view (`covers` is where `pixels` lie in it) sampled from
/// `source` at `level` as `sight` sees it, laid on `ground`.
fn paint(
    pixels: &mut SharedPixelBuffer<Rgb8Pixel>,
    covers: Rect,
    region: Rect,
    (sight, level, ground): (Sight, usize, Ground),
    source: &Source,
) {
    let (sw, sh) = source.size();
    let columns = taps(region.x0..region.x1, sight.origin.0, sight.zoom, level, sw);
    let rows = taps(region.y0..region.y1, sight.origin.1, sight.zoom, level, sh);
    let width = pixels.width() as usize;
    let (first, last) = ((region.y0 - covers.y0) as usize, (region.y1 - covers.y0) as usize);
    let left = (region.x0 - covers.x0) as usize;
    let out = &mut pixels.make_mut_slice()[first * width..last * width];
    let stride = sw as usize;
    let sample = |fetch: &(dyn Fn(usize) -> [u8; 4] + Sync), out: &mut [Rgb8Pixel]| {
        in_bands(out, width, first, columns.len(), |y, row| {
            let tap = rows[y - first];
            let (near, far) = (tap.near as usize * stride, tap.far as usize * stride);
            let vy = covers.y0 + y as i32;
            for (k, (pixel, column)) in row[left..left + columns.len()].iter_mut().zip(&columns).enumerate() {
                let (x0, x1) = (column.near as usize, column.far as usize);
                // Each tap laid on the ground under this screen pixel, then
                // mixed: on white, as the view mixed before [485].
                let grey = ground.at(region.x0 + k as i32, vy);
                let fetch = |i: usize| on(fetch(i), grey);
                let [r, g, b] = if tap.weight == 0 && column.weight == 0 {
                    fetch(near + x0)
                } else {
                    let (wx, wy) = (column.weight, tap.weight);
                    let mix = |a: [u8; 3], b: [u8; 3]| -> [u32; 3] {
                        std::array::from_fn(|c| u32::from(a[c]) * (256 - wx) + u32::from(b[c]) * wx)
                    };
                    let top = mix(fetch(near + x0), fetch(near + x1));
                    let bottom = mix(fetch(far + x0), fetch(far + x1));
                    std::array::from_fn(|c| ((top[c] * (256 - wy) + bottom[c] * wy + 32_768) >> 16) as u8)
                };
                *pixel = Rgb8Pixel::new(r, g, b);
            }
        });
    };
    match source {
        Source::Flat(flat) => {
            let flat = flat.as_raw().as_chunks::<4>().0;
            sample(&|i| premultiplied(flat[i]), out);
        }
        Source::Level(level) => sample(&|i| level.pixels[i], out),
    }
}

/// `rows` (whole rows `width` long, the first of them row `first`) painted
/// a row at a time by `paint(y, row)`, `columns` pixels of each, in bands
/// on threads of their own once there's enough to share.
fn in_bands<P: Send>(
    rows: &mut [P],
    width: usize,
    first: usize,
    columns: usize,
    paint: impl Fn(usize, &mut [P]) + Sync,
) {
    if width == 0 || rows.is_empty() {
        return;
    }
    let count = rows.len() / width;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(PAINT_THREADS));
    let per = count.div_ceil(threads).max(PAINT_PIXELS.div_ceil(columns.max(1)));
    if count <= per {
        for (i, row) in rows.chunks_mut(width).enumerate() {
            paint(first + i, row);
        }
        return;
    }
    let paint = &paint;
    std::thread::scope(|scope| {
        for (band, rows) in rows.chunks_mut(per * width).enumerate() {
            scope.spawn(move || {
                for (i, row) in rows.chunks_mut(width).enumerate() {
                    paint(first + band * per + i, row);
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixels(shown: &Shown) -> SharedPixelBuffer<Rgb8Pixel> {
        shown.image.to_rgb8().expect("rgb")
    }

    /// The flatten laid on white, as an image of its own.
    fn paper(flat: &RgbaImage) -> Vec<[u8; 3]> {
        flat.pixels().map(|p| on(premultiplied(p.0), u8::MAX)).collect()
    }

    /// What the screen showed before [178], modelled: the whole canvas on
    /// white scaled by Qt (`QPainter` with smooth pixmaps), each screen
    /// pixel the bilinear mix of the 2 × 2 canvas pixels around its
    /// centre, over the canvas's (fractional) place on screen.
    fn qt_scaled(flat: &RgbaImage, sight: Sight, covers: Rect) -> Vec<[u8; 3]> {
        let paper = paper(flat);
        let (w, h) = flat.dimensions();
        let at = |x: i64, y: i64| {
            paper[(y.clamp(0, i64::from(h) - 1) * i64::from(w) + x.clamp(0, i64::from(w) - 1)) as usize]
        };
        let mut out = Vec::new();
        for y in covers.y0..covers.y1 {
            for x in covers.x0..covers.x1 {
                let u = (f64::from(x) + 0.5 - f64::from(sight.origin.0)) / f64::from(sight.zoom) - 0.5;
                let v = (f64::from(y) + 0.5 - f64::from(sight.origin.1)) / f64::from(sight.zoom) - 0.5;
                let (i, j) = (u.floor(), v.floor());
                let (fx, fy) = (u - i, v - j);
                let (i, j) = (i as i64, j as i64);
                out.push(std::array::from_fn(|c| {
                    let p = |x, y| f64::from(at(x, y)[c]);
                    let top = p(i, j) * (1.0 - fx) + p(i + 1, j) * fx;
                    let bottom = p(i, j + 1) * (1.0 - fx) + p(i + 1, j + 1) * fx;
                    (top * (1.0 - fy) + bottom * fy).round() as u8
                }));
            }
        }
        out
    }

    /// A picture like a photograph: soft gradients, a hard-edged disc, a
    /// half-clear corner, so the paper shows.
    fn picture(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| {
            let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
            let wave = |a: f32, b: f32| ((a * 6.0).sin() * (b * 4.0).cos() * 0.5 + 0.5) * 255.0;
            let (dx, dy) = (fx - 0.6, fy - 0.4);
            let disc = dx * dx + dy * dy < 0.04;
            let alpha = if fx < 0.15 && fy < 0.15 { 120 } else { 255 };
            if disc {
                image::Rgba([230, 40, 30, alpha])
            } else {
                image::Rgba([wave(fx, fy) as u8, wave(fy, fx) as u8, (fx * 255.0) as u8, alpha])
            }
        })
    }

    /// The canvas the check runs on, and the fit of it in a 1000 × 700 view
    /// as the camera fits (0.9 of the view, centred: 35%, so the first
    /// halving is sampled), 20% (a 4096² canvas's fit in Z's window: the
    /// second), and 100% and 400% somewhere in it.
    const CANVAS: (u32, u32) = (2400, 1800);

    fn sights() -> [(&'static str, Sight); 4] {
        let size = (1000, 700);
        let (w, h) = (CANVAS.0 as f32, CANVAS.1 as f32);
        let fit = (1000.0 / w).min(700.0 / h) * 0.9;
        let centred = |zoom: f32| Sight { origin: ((1000.0 - w * zoom) / 2.0, (700.0 - h * zoom) / 2.0), zoom, size };
        [
            ("fit", centred(fit)),
            ("20%", centred(0.2)),
            ("100%", Sight { origin: (-130.0, -90.0), zoom: 1.0, size }),
            ("400%", Sight { origin: (-2400.0, -1300.0), zoom: 4.0, size }),
        ]
    }

    /// [178]'s check: the view looks as it did. At 100% it's the canvas
    /// exactly; at 400% each screen pixel is the canvas pixel under its
    /// centre (pixels as squares, as the Spec has them; Qt drew it smooth,
    /// `apps/promise.md`'s old gap). Zoomed out it's within a level or two
    /// of Qt's bilinear scale of the whole canvas, which the filter changes
    /// on purpose: Qt mixed the 2 × 2 canvas pixels around one point of a
    /// screen pixel's 3–5 pixel footprint, the view samples a halving that
    /// averaged them all. The two part only where the picture changes
    /// within a footprint (the disc's edge, up to 77 levels at a few
    /// pixels), and agree on the rest. Tolerance: a mean difference under
    /// half a level of 255, and 99% of values within 2 (measured: 0.12 and
    /// 1 at the fit, 0.29 and 1 at 20%).
    #[test]
    fn the_view_looks_as_it_did() {
        let flat = picture(CANVAS.0, CANVAS.1);
        for (name, sight) in sights() {
            let mut view = View::new(Ground::White);
            let shown = view.show(&flat, sight).expect("a view");
            let covers = sight.covers(flat.dimensions());
            assert_eq!(shown.at, (covers.x0, covers.y0), "{name}");
            let got = pixels(&shown);
            assert_eq!((got.width() as i32, got.height() as i32), (covers.x1 - covers.x0, covers.y1 - covers.y0));
            let got: Vec<[u8; 3]> = got.as_slice().iter().map(|p| [p.r, p.g, p.b]).collect();
            match name {
                "fit" | "20%" => {
                    let before = qt_scaled(&flat, sight, covers);
                    let mut differences: Vec<u8> =
                        got.iter().zip(&before).flat_map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c]))).collect();
                    let mean = differences.iter().map(|&d| f64::from(d)).sum::<f64>() / differences.len() as f64;
                    differences.sort_unstable();
                    let p99 = differences[differences.len() * 99 / 100];
                    assert!(mean < 0.5 && p99 <= 2, "at {name}: mean {mean:.2}, 99% within {p99}");
                }
                _ => {
                    let paper = paper(&flat);
                    let mut expected = Vec::new();
                    for y in covers.y0..covers.y1 {
                        for x in covers.x0..covers.x1 {
                            let cx = ((x as f32 + 0.5 - sight.origin.0) / sight.zoom).floor() as usize;
                            let cy = ((y as f32 + 0.5 - sight.origin.1) / sight.zoom).floor() as usize;
                            expected.push(paper[cy * CANVAS.0 as usize + cx]);
                        }
                    }
                    assert!(got == expected, "at {name}, the canvas's pixels");
                }
            }
        }
    }

    /// A change re-samples only what it reaches, and the result is what a
    /// fresh view of the changed flatten shows, whichever of the two views
    /// it lands in; a pan with nothing changed re-samples from the levels.
    #[test]
    fn a_change_shows_as_a_fresh_view_would() {
        let mut flat = picture(700, 500);
        let size = (640, 480);
        for zoom in [0.2, 0.37, 0.6, 1.0, 2.5] {
            let sight = Sight { origin: (17.3, -11.6), zoom, size };
            let mut view = View::new(Ground::White);
            let mut held = Vec::new();
            held.push(view.show(&flat, sight).expect("first"));
            assert!(view.show(&flat, sight).is_none(), "nothing changed");
            for step in 0..4u8 {
                let rect = Rect::sized(40 + 90 * i32::from(step), 30 + 60 * i32::from(step), 70, 50);
                for y in rect.y0..rect.y1 {
                    for x in rect.x0..rect.x1 {
                        flat.put_pixel(x as u32, y as u32, image::Rgba([step * 60, 255 - step * 50, 9, 200]));
                    }
                }
                view.changed(rect);
                let shown = view.show(&flat, sight).expect("changed");
                let fresh = View::new(Ground::White).show(&flat, sight).expect("fresh");
                assert!(pixels(&shown).as_slice() == pixels(&fresh).as_slice(), "zoom {zoom}, step {step}");
                // As Slint holds what it shows.
                held.push(shown);
            }
            let panned = Sight { origin: (sight.origin.0 + 33.0, sight.origin.1 - 7.0), ..sight };
            let shown = view.show(&flat, panned).expect("panned");
            let fresh = View::new(Ground::White).show(&flat, panned).expect("fresh");
            assert!(pixels(&shown).as_slice() == pixels(&fresh).as_slice(), "zoom {zoom}, panned");
        }
    }

    /// A level is the 2 × 2 average of the one before, an odd side's last
    /// pixel averaged with itself.
    #[test]
    fn levels_halve_the_paper() {
        let flat = RgbaImage::from_fn(5, 3, |x, y| image::Rgba([(x * 50) as u8, (y * 100) as u8, 0, 255]));
        let mut levels = Vec::new();
        refresh(&mut levels, &flat, 2);
        assert_eq!((levels[0].width, levels[0].height, levels[1].width, levels[1].height), (3, 2, 2, 1));
        assert_eq!(levels[0].pixels[0], [25, 50, 0, 255]);
        assert_eq!(levels[0].pixels[2], [200, 50, 0, 255], "the odd column with itself");
        assert_eq!(levels[0].pixels[5], [200, 200, 0, 255], "and the odd row");
    }

    /// [485]: where the canvas is clear the view shows the checkerboard,
    /// its squares fixed to the view's pixels at any zoom; where it's
    /// opaque, the canvas; half-clear, the two mixed. White still lays it
    /// on white.
    #[test]
    fn a_clear_canvas_shows_the_checkerboard() {
        let mut flat = RgbaImage::new(40, 30);
        flat.put_pixel(0, 0, image::Rgba([10, 20, 30, 255]));
        flat.put_pixel(1, 0, image::Rgba([255, 0, 0, 128]));
        for zoom in [1.0, 0.5] {
            let sight = Sight { origin: (0.0, 0.0), zoom, size: (40, 30) };
            let shown = pixels(&View::new(Ground::Checker).show(&flat, sight).expect("a view"));
            let row = shown.width() as usize;
            let at = |x: usize, y: usize| {
                let p = shown.as_slice()[y * row + x];
                [p.r, p.g, p.b]
            };
            let [light, dark] = CHECK_GREYS;
            assert_eq!(at(5, 12), [dark; 3], "zoom {zoom}");
            assert_eq!(at(12, 12), [light; 3], "zoom {zoom}");
            assert_eq!(at(3, 3), [light; 3], "zoom {zoom}");
        }
        let sight = Sight::whole((40, 30));
        let shown = pixels(&View::new(Ground::Checker).show(&flat, sight).expect("a view"));
        let half = 128 + (u32::from(CHECK_GREYS[0]) * 127 + 127) / 255;
        assert_eq!(shown.as_slice()[0], Rgb8Pixel::new(10, 20, 30));
        assert_eq!(shown.as_slice()[1], Rgb8Pixel::new(half as u8, 115, 115));
        let white = pixels(&View::new(Ground::White).show(&flat, sight).expect("a view"));
        assert_eq!(white.as_slice()[5], Rgb8Pixel::new(255, 255, 255));
    }

    #[test]
    fn the_level_is_the_smallest_at_or_above_the_screen() {
        let at = |zoom| Sight { origin: (0.0, 0.0), zoom, size: (10, 10) }.level();
        assert_eq!(
            [at(4.0), at(1.0), at(0.75), at(0.5), at(0.38), at(0.25), at(0.2), at(0.1)],
            [0, 0, 0, 1, 1, 2, 2, 3]
        );
    }

    /// A view shows only the canvas's part of it, its edges on whole
    /// pixels.
    #[test]
    fn it_covers_only_the_canvas_in_view() {
        let sight = Sight { origin: (-50.4, 20.6), zoom: 0.5, size: (300, 200) };
        assert_eq!(sight.covers((1000, 100)), Rect { x0: 0, y0: 21, x1: 300, y1: 71 });
        let off = Sight { origin: (400.0, 0.0), ..sight };
        assert!(off.covers((1000, 100)).is_empty());
    }
}
