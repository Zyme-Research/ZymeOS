//! Resizing a layer with Move's eight handles ([64]), as Zyme Draw's do
//! (Fabric.js's defaults, `uniformScaling: false`): a corner scales width and
//! height freely, Shift keeps the aspect, an edge scales one axis, and the
//! opposite corner or edge stays put. `.zyme` layers have no scale, so a
//! resize resamples the pixels, once, at the release (`resample`); the drag
//! previews at display scale (`core/app-feel.md` §3.2).

use image::RgbaImage;

use crate::rect::Rect;
use crate::reveal::{premultiply, unpremultiply};

/// A resize can't take a side of the layer past this: warp's own limit.
pub(crate) const MAX_SIDE: u32 = 8192;

/// One of the eight handles on the current layer's bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Handle {
    /// Clockwise from the top left, the order the window draws them in: its
    /// cursor for each is picked by the index (corner, edge, corner, edge).
    pub const ALL: [Handle; 8] = [
        Handle::TopLeft,
        Handle::Top,
        Handle::TopRight,
        Handle::Right,
        Handle::BottomRight,
        Handle::Bottom,
        Handle::BottomLeft,
        Handle::Left,
    ];

    /// Which sides it moves: −1 the left (or top), 1 the right (or bottom),
    /// 0 neither.
    pub(crate) fn sides(self) -> (i32, i32) {
        match self {
            Handle::TopLeft => (-1, -1),
            Handle::Top => (0, -1),
            Handle::TopRight => (1, -1),
            Handle::Right => (1, 0),
            Handle::BottomRight => (1, 1),
            Handle::Bottom => (0, 1),
            Handle::BottomLeft => (-1, 1),
            Handle::Left => (-1, 0),
        }
    }

    pub(crate) fn is_corner(self) -> bool {
        let (sx, sy) = self.sides();
        sx != 0 && sy != 0
    }

    /// Where it sits on `rect`, in the rectangle's own units.
    pub fn on(self, rect: Rect) -> (f32, f32) {
        let (sx, sy) = self.sides();
        let at = |side: i32, a: i32, b: i32| match side {
            -1 => a as f32,
            1 => b as f32,
            _ => (a + b) as f32 / 2.0,
        };
        (at(sx, rect.x0, rect.x1), at(sy, rect.y0, rect.y1))
    }

    /// The handle on `rect` nearest (`x`, `y`) within `reach`.
    pub(crate) fn at(rect: Rect, x: f32, y: f32, reach: f32) -> Option<Handle> {
        Handle::ALL
            .into_iter()
            .map(|handle| {
                let (hx, hy) = handle.on(rect);
                (handle, (hx - x).hypot(hy - y))
            })
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(handle, _)| handle)
    }

    /// The rectangle `start` becomes with this handle dragged by (`dx`,
    /// `dy`): the opposite side stays put, each side is at least 1 px (a
    /// drag past the opposite side clamps there, it doesn't flip the layer)
    /// and at most `MAX_SIDE`. `keep` (Shift) keeps a corner's aspect, by
    /// how far the pointer has gone along the diagonal; an edge ignores it.
    pub(crate) fn drag(self, start: Rect, dx: f32, dy: f32, keep: bool) -> Rect {
        let (sx, sy) = self.sides();
        let (w, h) = ((start.x1 - start.x0) as f32, (start.y1 - start.y0) as f32);
        let (mut width, mut height) = (w + sx as f32 * dx, h + sy as f32 * dy);
        let max = MAX_SIDE as f32;
        if keep && self.is_corner() {
            // The pointer's corner projected onto the diagonal, as a scale.
            let t = (width * w + height * h) / (w * w + h * h);
            let t = t.max(1.0 / w).max(1.0 / h).min(max / w).min(max / h);
            (width, height) = (w * t, h * t);
        }
        let side = |v: f32| v.round().clamp(1.0, max) as i32;
        let (width, height) = (side(width), side(height));
        let span = |side: i32, a: i32, b: i32, size: i32| match side {
            -1 => (b - size, b),
            1 => (a, a + size),
            _ => (a, b),
        };
        let (x0, x1) = span(sx, start.x0, start.x1, width);
        let (y0, y1) = span(sy, start.y0, start.y1, height);
        Rect { x0, y0, x1, y1 }
    }
}

/// `source` resampled to `width` × `height`, with premultiplied alpha so no
/// colour bleeds in from transparent pixels. Each axis on its own: an area
/// average where it shrinks (every source pixel counts by how much of it
/// falls in the new one, so nothing shimmers or aliases, however far it
/// shrinks) and Catmull-Rom where it grows (sharp, and the filter imports
/// are fitted with). Edges extend. Only `window` (x0, y0, x1, y1, in the
/// new pixels) is drawn, if it's given, and the rest left clear: a drag's
/// preview draws only what's in the view.
pub(crate) fn resample(source: &RgbaImage, width: u32, height: u32, window: Option<[u32; 4]>) -> RgbaImage {
    let mut out = RgbaImage::new(width, height);
    let [x0, y0, x1, y1] = window.map_or([0, 0, width, height], |[x0, y0, x1, y1]| {
        [x0.min(width), y0.min(height), x1.min(width), y1.min(height)]
    });
    if x0 >= x1 || y0 >= y1 || source.width() == 0 || source.height() == 0 {
        return out;
    }
    let across = Taps::new(source.width(), width, x0..x1);
    let down = Taps::new(source.height(), height, y0..y1);
    // The source rows the window's rows reach, each resampled across first.
    let (first, last) = down.reach();
    let columns = (x1 - x0) as usize;
    let stride = source.width() as usize * 4;
    let raw = source.as_raw();
    let mut rows = vec![[0.0f32; 4]; (last - first) * columns];
    in_bands(&mut rows, columns, |row, band| {
        for (y, into) in (first + row..).zip(band.chunks_exact_mut(columns)) {
            let from = &raw[y * stride..(y + 1) * stride];
            for (pixel, i) in into.iter_mut().zip(0..) {
                let mut sum = [0.0f32; 4];
                for (x, weight) in across.of(i) {
                    let texel =
                        premultiply(image::Rgba([from[x * 4], from[x * 4 + 1], from[x * 4 + 2], from[x * 4 + 3]]));
                    sum.iter_mut().zip(texel).for_each(|(sum, c)| *sum += c * weight);
                }
                *pixel = sum;
            }
        }
    });
    let stride = width as usize * 4;
    let span = x0 as usize * 4..x1 as usize * 4;
    let window = &mut out.as_mut()[y0 as usize * stride..y1 as usize * stride];
    in_bands(window, stride, |row, band| {
        for (i, line) in (row..).zip(band.chunks_exact_mut(stride)) {
            let pixels = line[span.clone()].as_chunks_mut::<4>().0;
            for (column, pixel) in pixels.iter_mut().enumerate() {
                let mut sum = [0.0f32; 4];
                for (y, weight) in down.of(i) {
                    let texel = rows[(y - first) * columns + column];
                    sum.iter_mut().zip(texel).for_each(|(sum, c)| *sum += c * weight);
                }
                // Catmull-Rom overshoots at hard edges: colour can't be
                // more than its alpha.
                let alpha = sum[3].clamp(0.0, 255.0);
                let clamp = |c: f32| c.clamp(0.0, alpha);
                *pixel = unpremultiply([clamp(sum[0]), clamp(sum[1]), clamp(sum[2]), alpha]).0;
            }
        }
    });
    out
}

/// One axis of a resample: for each new pixel in the window, the source
/// pixels it's made of and their weights.
struct Taps {
    /// Per new pixel, from the window's first: where its taps start in
    /// `taps` and how many it has.
    spans: Vec<(usize, usize)>,
    taps: Vec<(usize, f32)>,
}

impl Taps {
    fn new(from: u32, to: u32, window: std::ops::Range<u32>) -> Taps {
        let ratio = from as f64 / to as f64;
        let last = from as i64 - 1;
        let mut spans = Vec::with_capacity(window.len());
        let mut taps = Vec::new();
        for i in window {
            let start = taps.len();
            if from == to {
                taps.push((i as usize, 1.0));
            } else if to < from {
                // The area average: the source span the new pixel covers.
                let (a, b) = (f64::from(i) * ratio, f64::from(i + 1) * ratio);
                for j in (a.floor() as i64)..(b.ceil() as i64) {
                    let cover = (b.min(j as f64 + 1.0) - a.max(j as f64)) / ratio;
                    if cover > 0.0 {
                        taps.push((j.clamp(0, last) as usize, cover as f32));
                    }
                }
            } else {
                let c = (f64::from(i) + 0.5) * ratio - 0.5;
                let base = c.floor();
                let t = (c - base) as f32;
                let (t2, t3) = (t * t, t * t * t);
                let weights = [
                    (-t3 + 2.0 * t2 - t) / 2.0,
                    (3.0 * t3 - 5.0 * t2 + 2.0) / 2.0,
                    (-3.0 * t3 + 4.0 * t2 + t) / 2.0,
                    (t3 - t2) / 2.0,
                ];
                for (k, weight) in (-1..=2).zip(weights) {
                    taps.push(((base as i64 + k).clamp(0, last) as usize, weight));
                }
            }
            spans.push((start, taps.len() - start));
        }
        Taps { spans, taps }
    }

    /// The taps of the window's `i`th new pixel.
    fn of(&self, i: usize) -> impl Iterator<Item = (usize, f32)> + '_ {
        let (start, len) = self.spans[i];
        self.taps[start..start + len].iter().copied()
    }

    /// The source pixels any tap reaches, as a half-open range.
    fn reach(&self) -> (usize, usize) {
        let first = self.taps.iter().map(|&(j, _)| j).min().unwrap_or(0);
        let last = self.taps.iter().map(|&(j, _)| j).max().map_or(0, |j| j + 1);
        (first, last)
    }
}

/// The most threads a resample splits into.
const THREADS: usize = 16;

/// The fewest pixels a band gets, so a thread is worth starting.
const BAND_PIXELS: usize = 16 * 1024;

/// Runs `work` over bands of whole rows of `rows` (`row` items to a row), on
/// threads of their own, with the index of each band's first row.
fn in_bands<T: Send>(rows: &mut [T], row: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let row = row.max(1);
    let height = rows.len() / row;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(THREADS));
    let per_band = height.div_ceil(threads).max(BAND_PIXELS.div_ceil(row)).max(1);
    if height <= per_band {
        work(0, rows);
        return;
    }
    let work = &work;
    std::thread::scope(|scope| {
        for (i, band) in rows.chunks_mut(per_band * row).enumerate() {
            scope.spawn(move || work(i * per_band, band));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Rect = Rect { x0: 100, y0: 200, x1: 300, y1: 300 };

    #[test]
    fn a_corner_moves_and_the_opposite_one_stays() {
        let r = Handle::BottomRight.drag(START, 50.0, -20.0, false);
        assert_eq!(r, Rect { x0: 100, y0: 200, x1: 350, y1: 280 });
        let r = Handle::TopLeft.drag(START, -30.0, 40.0, false);
        assert_eq!(r, Rect { x0: 70, y0: 240, x1: 300, y1: 300 });
        let r = Handle::TopRight.drag(START, 10.0, 10.0, false);
        assert_eq!(r, Rect { x0: 100, y0: 210, x1: 310, y1: 300 });
        let r = Handle::BottomLeft.drag(START, 10.0, 10.0, false);
        assert_eq!(r, Rect { x0: 110, y0: 200, x1: 300, y1: 310 });
    }

    #[test]
    fn an_edge_scales_one_axis() {
        assert_eq!(Handle::Right.drag(START, 40.0, 99.0, false), Rect { x0: 100, y0: 200, x1: 340, y1: 300 });
        assert_eq!(Handle::Left.drag(START, 40.0, 99.0, true), Rect { x0: 140, y0: 200, x1: 300, y1: 300 });
        assert_eq!(Handle::Top.drag(START, 99.0, -25.0, false), Rect { x0: 100, y0: 175, x1: 300, y1: 300 });
        assert_eq!(Handle::Bottom.drag(START, 99.0, 25.0, true), Rect { x0: 100, y0: 200, x1: 300, y1: 325 });
    }

    #[test]
    fn shift_keeps_a_corners_aspect() {
        // 200 × 100: whatever way the pointer goes, it stays 2:1.
        for (dx, dy) in [(100.0, 0.0), (0.0, 50.0), (60.0, -10.0), (-150.0, -40.0)] {
            let r = Handle::BottomRight.drag(START, dx, dy, true);
            let (w, h) = (r.x1 - r.x0, r.y1 - r.y0);
            assert!((w - 2 * h).abs() <= 1, "{dx}, {dy}: {w} × {h}");
            assert_eq!((r.x0, r.y0), (100, 200), "the opposite corner stays");
        }
        let r = Handle::TopLeft.drag(START, -200.0, -100.0, true);
        assert_eq!(r, Rect { x0: -100, y0: 100, x1: 300, y1: 300 });
    }

    #[test]
    fn a_drag_past_the_opposite_side_clamps_at_one_pixel() {
        assert_eq!(Handle::Right.drag(START, -500.0, 0.0, false), Rect { x0: 100, y0: 200, x1: 101, y1: 300 });
        assert_eq!(Handle::TopLeft.drag(START, 900.0, 900.0, false), Rect { x0: 299, y0: 299, x1: 300, y1: 300 });
        let r = Handle::BottomRight.drag(START, -900.0, -900.0, true);
        assert!(r.x1 - r.x0 >= 1 && r.y1 - r.y0 >= 1, "{r:?}");
    }

    #[test]
    fn handles_sit_on_the_bounds() {
        let at: Vec<(f32, f32)> = Handle::ALL.iter().map(|h| h.on(START)).collect();
        assert_eq!(
            at,
            [
                (100.0, 200.0),
                (200.0, 200.0),
                (300.0, 200.0),
                (300.0, 250.0),
                (300.0, 300.0),
                (200.0, 300.0),
                (100.0, 300.0),
                (100.0, 250.0)
            ]
        );
        assert_eq!(Handle::at(START, 305.0, 252.0, 14.0), Some(Handle::Right));
        assert_eq!(Handle::at(START, 200.0, 250.0, 14.0), None);
    }

    #[test]
    fn a_flat_colour_stays_flat_both_ways() {
        let source = RgbaImage::from_pixel(37, 23, image::Rgba([200, 40, 90, 255]));
        for (w, h) in [(80, 11), (5, 60), (1, 1), (37, 46)] {
            let out = resample(&source, w, h, None);
            assert_eq!(out.dimensions(), (w, h));
            assert!(out.pixels().all(|p| p.0 == [200, 40, 90, 255]), "{w} × {h}");
        }
    }

    #[test]
    fn shrinking_by_a_whole_factor_averages_and_colour_does_not_bleed_from_clear_pixels() {
        let source = RgbaImage::from_fn(4, 2, |x, _| {
            if x % 2 == 0 { image::Rgba([0, 0, 0, 255]) } else { image::Rgba([255, 255, 255, 255]) }
        });
        let out = resample(&source, 2, 1, None);
        assert!(out.pixels().all(|p| p.0 == [128, 128, 128, 255]), "{:?}", out.as_raw());
        // Red next to clear: half as opaque, still red.
        let source =
            RgbaImage::from_fn(
                2,
                1,
                |x, _| if x == 0 { image::Rgba([255, 0, 0, 255]) } else { image::Rgba([0, 255, 0, 0]) },
            );
        assert_eq!(resample(&source, 1, 1, None).get_pixel(0, 0).0, [255, 0, 0, 128]);
    }

    #[test]
    fn a_window_draws_only_itself_and_matches_the_whole() {
        let mut rng = fastrand::Rng::with_seed(64);
        let source = RgbaImage::from_fn(90, 70, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
        for (w, h) in [(200, 40), (30, 150)] {
            let whole = resample(&source, w, h, None);
            let part = resample(&source, w, h, Some([10, 5, 25, 30]));
            for (x, y, p) in part.enumerate_pixels() {
                let inside = (10..25).contains(&x) && (5..30).contains(&y);
                assert_eq!(p, if inside { whole.get_pixel(x, y) } else { &image::Rgba([0; 4]) }, "{x}, {y}");
            }
        }
    }
}
