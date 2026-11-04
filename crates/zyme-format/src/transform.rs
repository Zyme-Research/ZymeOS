//! A layer's transform ([123]): its pixels scaled, turned and flipped about
//! their centre as they show, never baked in, so a picture on a reference
//! board keeps its full resolution however often it's scaled.
//!
//! The layer's pixels sit where they always do, their corner at the
//! layer's `x`, `y`; the transform moves them about the middle of that
//! rectangle: flipped first (in the pixels' own axes), then scaled, then
//! turned. A flatten maps the layer's pixels as they show (through its HSL
//! and its mask) onto the canvas this way, bilinearly with premultiplied
//! alpha, before its opacity and blend; the identity changes nothing, byte
//! for byte, and isn't written.

use std::borrow::Cow;

use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::{BAND_PIXELS, Layer, MAX_THREADS, byte};

/// How a layer's pixels are scaled, turned and flipped about their centre.
/// In the manifest it's the layer's `transform` entry, its fields each left
/// out at their default and the entry itself left out when it changes
/// nothing. A reader that doesn't know it shows the layer untransformed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    /// How many times its own size it shows, across, and down too unless
    /// `scale_y` says otherwise. 1 is its own size.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub scale: f32,
    /// Its scale down, when it isn't `scale` (stretched): left out when it
    /// is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_y: Option<f32>,
    /// Degrees, clockwise on screen (the canvas's y runs down).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotation: f32,
    /// Mirrored left for right, in the pixels' own axes.
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip_x: bool,
    /// Mirrored top for bottom, in the pixels' own axes.
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip_y: bool,
}

impl Default for Transform {
    fn default() -> Self {
        Transform::IDENTITY
    }
}

fn one() -> f32 {
    1.0
}

fn is_one(value: &f32) -> bool {
    *value == 1.0
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// The least and most a transform scales by: past these a scale reads as
/// the limit (and one that isn't a positive number as 1).
const LEAST_SCALE: f64 = 1e-4;
const MOST_SCALE: f64 = 1e4;

/// An affine map of the plane, `(x, y) → (a·x + b·y + tx, c·x + d·y + ty)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Affine {
    pub fn apply(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (self.a * x + self.b * y + self.tx, self.c * x + self.d * y + self.ty)
    }
}

impl Transform {
    /// Its own size, upright, unflipped.
    pub const IDENTITY: Transform =
        Transform { scale: 1.0, scale_y: None, rotation: 0.0, flip_x: false, flip_y: false };

    /// It changes nothing: the layer shows its pixels as they are.
    pub fn is_identity(&self) -> bool {
        self.scales() == (1.0, 1.0) && self.rotation == 0.0 && !self.flip_x && !self.flip_y
    }

    /// The scale across and down, each a positive number within range.
    pub fn scales(&self) -> (f64, f64) {
        let clean = |value: f32| {
            let value = f64::from(value);
            if value.is_finite() && value > 0.0 { value.clamp(LEAST_SCALE, MOST_SCALE) } else { 1.0 }
        };
        (clean(self.scale), clean(self.scale_y.unwrap_or(self.scale)))
    }

    /// The rotation's cosine and sine, exact at the quarter turns, so a
    /// picture turned square lands on whole pixels.
    fn turn(&self) -> (f64, f64) {
        let degrees = if self.rotation.is_finite() { f64::from(self.rotation).rem_euclid(360.0) } else { 0.0 };
        match degrees {
            0.0 => (1.0, 0.0),
            90.0 => (0.0, 1.0),
            180.0 => (-1.0, 0.0),
            270.0 => (0.0, -1.0),
            _ => {
                let (sin, cos) = degrees.to_radians().sin_cos();
                (cos, sin)
            }
        }
    }

    /// The map from the layer's own pixels (0..width, 0..height) onto the
    /// canvas, for a layer `size` with its corner at `corner`.
    pub fn to_canvas(&self, corner: (i32, i32), size: (u32, u32)) -> Affine {
        let (sx, sy) = self.scales();
        let (fx, fy) = (if self.flip_x { -1.0 } else { 1.0 }, if self.flip_y { -1.0 } else { 1.0 });
        let (cos, sin) = self.turn();
        let (half_w, half_h) = (f64::from(size.0) / 2.0, f64::from(size.1) / 2.0);
        let centre = (f64::from(corner.0) + half_w, f64::from(corner.1) + half_h);
        let (a, b, c, d) = (cos * sx * fx, -sin * sy * fy, sin * sx * fx, cos * sy * fy);
        Affine { a, b, c, d, tx: centre.0 - a * half_w - b * half_h, ty: centre.1 - c * half_w - d * half_h }
    }

    /// The map back from the canvas to the layer's own pixels: the inverse
    /// of [`Transform::to_canvas`].
    pub fn to_layer(&self, corner: (i32, i32), size: (u32, u32)) -> Affine {
        let (sx, sy) = self.scales();
        let (fx, fy) = (if self.flip_x { -1.0 } else { 1.0 }, if self.flip_y { -1.0 } else { 1.0 });
        let (cos, sin) = self.turn();
        let (half_w, half_h) = (f64::from(size.0) / 2.0, f64::from(size.1) / 2.0);
        let centre = (f64::from(corner.0) + half_w, f64::from(corner.1) + half_h);
        let (a, b, c, d) = (fx * cos / sx, fx * sin / sx, -fy * sin / sy, fy * cos / sy);
        Affine { a, b, c, d, tx: half_w - a * centre.0 - b * centre.1, ty: half_h - c * centre.0 - d * centre.1 }
    }

    /// Where the pixels' four corners land on the canvas: their top left,
    /// top right, bottom right and bottom left, in that order.
    pub fn corners(&self, corner: (i32, i32), size: (u32, u32)) -> [(f64, f64); 4] {
        let map = self.to_canvas(corner, size);
        let (w, h) = (f64::from(size.0), f64::from(size.1));
        [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|point| map.apply(point))
    }

    /// The whole canvas pixels the layer covers through the transform:
    /// `[x0, y0, x1, y1]`, x1 and y1 past the last.
    pub fn extent(&self, corner: (i32, i32), size: (u32, u32)) -> [i64; 4] {
        if self.is_identity() {
            let (x, y) = (i64::from(corner.0), i64::from(corner.1));
            return [x, y, x + i64::from(size.0), y + i64::from(size.1)];
        }
        let corners = self.corners(corner, size);
        let fold = |pick: fn(f64, f64) -> f64, axis: fn(&(f64, f64)) -> f64| {
            corners.iter().map(axis).reduce(pick).unwrap_or_default()
        };
        // A corner a hair off a whole pixel (a turn's sine) is on it.
        let snap = |v: f64| if (v - v.round()).abs() < 1e-6 { v.round() } else { v };
        let x0 = snap(fold(f64::min, |p| p.0)).floor() as i64;
        let y0 = snap(fold(f64::min, |p| p.1)).floor() as i64;
        let x1 = snap(fold(f64::max, |p| p.0)).ceil() as i64;
        let y1 = snap(fold(f64::max, |p| p.1)).ceil() as i64;
        [x0, y0, x1.max(x0), y1.max(y0)]
    }
}

/// `layer` as it shows through its transform, cut to `clip` (`[x0, y0, x1,
/// y1]` on the canvas): a new untransformed layer at canvas resolution with
/// the same blend and opacity, its HSL and mask already in its pixels, to
/// composite as any other. `None` where it doesn't reach `clip`.
pub(crate) fn warped(layer: &Layer, clip: [i64; 4]) -> Option<Layer> {
    let props = &layer.props;
    let size = layer.pixels().dimensions();
    let extent = props.transform.extent((props.x, props.y), size);
    let (x0, y0) = (extent[0].max(clip[0]), extent[1].max(clip[1]));
    let (x1, y1) = (extent[2].min(clip[2]), extent[3].min(clip[3]));
    if x0 >= x1 || y0 >= y1 || size.0 == 0 || size.1 == 0 {
        return None;
    }
    let shown = layer.shown();
    // A picture shown much smaller than its pixels is averaged down by the
    // whole factor first, so it isn't aliased: bilinear alone reads only
    // four of the many pixels under each one.
    let (sx, sy) = props.transform.scales();
    let factor = (1.0 / sx.max(sy)).floor().clamp(1.0, f64::from(size.0.min(size.1))) as u32;
    let source = if factor > 1 { Cow::Owned(shrink(&shown, factor)) } else { shown };
    let map = props.transform.to_layer((props.x, props.y), size);
    let (width, height) = ((x1 - x0) as u32, (y1 - y0) as u32);
    let mut pixels = RgbaImage::new(width, height);
    let stride = width as usize * 4;
    let sample = Sampler { source: &source, map, factor: f64::from(factor), corner: (x0, y0) };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(MAX_THREADS));
    let band = height.div_ceil(threads as u32).max(BAND_PIXELS.div_ceil(width)) as usize * stride;
    let rows: &mut [u8] = &mut pixels;
    if rows.len() <= band {
        sample.rows(rows, 0, stride);
    } else {
        std::thread::scope(|scope| {
            for (i, rows) in rows.chunks_mut(band).enumerate() {
                let sample = &sample;
                scope.spawn(move || sample.rows(rows, i * band / stride, stride));
            }
        });
    }
    let mut warped = Layer::new(String::new(), pixels);
    warped.props.x = i32::try_from(x0).ok()?;
    warped.props.y = i32::try_from(y0).ok()?;
    warped.props.blend = props.blend;
    warped.props.opacity = props.opacity;
    Some(warped)
}

/// What a warp reads its pixels through.
struct Sampler<'a> {
    /// The layer's pixels as they show, averaged down by `factor`.
    source: &'a RgbaImage,
    /// Canvas to the layer's own pixels.
    map: Affine,
    factor: f64,
    /// The canvas pixel of the warp's top left.
    corner: (i64, i64),
}

impl Sampler<'_> {
    /// Fills whole rows of the warp, the first its row `top`.
    fn rows(&self, rows: &mut [u8], top: usize, stride: usize) {
        for (i, row) in rows.chunks_exact_mut(stride).enumerate() {
            let y = (self.corner.1 + (top + i) as i64) as f64 + 0.5;
            for (j, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let x = (self.corner.0 + j as i64) as f64 + 0.5;
                let (u, v) = self.map.apply((x, y));
                *pixel = self.bilinear(u / self.factor - 0.5, v / self.factor - 0.5);
            }
        }
    }

    /// The source at (`u`, `v`), in its pixels with their centres on whole
    /// numbers: the four around it weighed by nearness, premultiplied, and
    /// clear outside it, so its edges are soft rather than stepped. On a
    /// whole number it's that pixel exactly.
    fn bilinear(&self, u: f64, v: f64) -> [u8; 4] {
        let (i, j) = (u.floor(), v.floor());
        let (tx, ty) = (u - i, v - j);
        let (width, height) = (i64::from(self.source.width()), i64::from(self.source.height()));
        let (i, j) = (i as i64, j as i64);
        let (mut alpha, mut colour) = (0.0, [0.0f64; 3]);
        for (di, dj, weight) in
            [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)]
        {
            let (x, y) = (i + di, j + dj);
            if weight == 0.0 || x < 0 || y < 0 || x >= width || y >= height {
                continue;
            }
            let Rgba(p) = *self.source.get_pixel(x as u32, y as u32);
            let a = weight * f64::from(p[3]);
            alpha += a;
            for (sum, c) in colour.iter_mut().zip(p) {
                *sum += a * f64::from(c);
            }
        }
        let out = (alpha + 0.5) as u8;
        if out == 0 {
            return [0; 4];
        }
        let [r, g, b] = colour.map(|sum| byte((sum / alpha / 255.0) as f32));
        [r, g, b, out]
    }
}

/// `pixels` averaged down by `factor` on each side, premultiplied, each
/// pixel the mean of the block of `factor` × `factor` it covers (fewer at
/// the right and bottom edges).
fn shrink(pixels: &RgbaImage, factor: u32) -> RgbaImage {
    let (width, height) = pixels.dimensions();
    RgbaImage::from_fn(width.div_ceil(factor), height.div_ceil(factor), |x, y| {
        let (mut alpha, mut colour, mut count) = (0u64, [0u64; 3], 0u64);
        for sy in y * factor..((y + 1) * factor).min(height) {
            for sx in x * factor..((x + 1) * factor).min(width) {
                let Rgba(p) = *pixels.get_pixel(sx, sy);
                let a = u64::from(p[3]);
                alpha += a;
                for (sum, c) in colour.iter_mut().zip(p) {
                    *sum += a * u64::from(c);
                }
                count += 1;
            }
        }
        if alpha == 0 {
            return Rgba([0; 4]);
        }
        let [r, g, b] = colour.map(|sum| ((sum + alpha / 2) / alpha) as u8);
        Rgba([r, g, b, ((alpha + count / 2) / count) as u8])
    })
}
