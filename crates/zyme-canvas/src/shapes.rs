//! Mask shapes ([88]): a shape dragged out on the canvas, moved, scaled
//! and turned with handles, and committed as a selection. A shape is a
//! brush mask (`zyme_brush::Mask`, `core/brush-format.md`): one format, so
//! the brush designer can make shapes and any shape doubles as a brush.
//! The built-in primitives are drawn here (`Primitive`), not shipped as
//! files; an app's library adds shapes saved from a layer's alpha or
//! brightness, or from the selection (`from_alpha`, `from_brightness`,
//! `from_selection`).
//!
//! A shape ready to place is a `Stencil`: its mask averaged down by halves
//! (so a small placement isn't aliased), and its 50% contour, found once,
//! for the ants. A shape on the canvas is a `Placement`: a stencil in a
//! `Frame` (a centre, a size and an angle, in canvas pixels). Its mask is
//! made only when it's committed (`Placement::mask`): each canvas pixel
//! inside the frame samples the level nearest its scale bilinearly, so the
//! shape is resampled smoothly and soft greys stay soft (a partial
//! selection).
//!
//! The handles are Move's eight (`scale::Handle`), on the frame turned
//! with it, plus a knob above the top edge that turns it.

use std::sync::Arc;

use image::GrayImage;
use zyme_brush::Mask;

use crate::outline;
use crate::scale::Handle;

/// A primitive's longer side, in pixels: the brush designer's default.
pub(crate) const SIDE: u32 = 512;

/// How far above the frame's top edge its turning knob sits, in screen
/// pixels.
pub(crate) const KNOB: f32 = 28.0;

/// A turn with Shift held snaps to this many degrees.
pub(crate) const SNAP_DEGREES: f32 = 15.0;

/// The longest side a placement can be dragged to, in canvas pixels.
const MAX_SIDE: f32 = 16384.0;

/// The levels stop halving once their longer side is this small.
const SMALLEST: u32 = 8;

/// The contour is found on the first level whose longer side is at most
/// this: enough for the ants at any size a placement shows at, and cheap
/// to turn every frame.
const CONTOUR_SIDE: u32 = 256;

/// The built-in shapes, drawn in code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Primitive {
    Circle,
    Rectangle,
    Rounded,
    Triangle,
    Star,
    Ring,
    Hexagon,
}

impl Primitive {
    /// In the order of the picker.
    pub const ALL: [Primitive; 7] = [
        Primitive::Circle,
        Primitive::Rectangle,
        Primitive::Rounded,
        Primitive::Triangle,
        Primitive::Star,
        Primitive::Ring,
        Primitive::Hexagon,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Primitive::Circle => "Circle",
            Primitive::Rectangle => "Rectangle",
            Primitive::Rounded => "Rounded rectangle",
            Primitive::Triangle => "Triangle",
            Primitive::Star => "Star",
            Primitive::Ring => "Ring",
            Primitive::Hexagon => "Hexagon",
        }
    }

    /// Its mask, anti-aliased, its longer side `SIDE`. The triangle (equal
    /// sided, point up), the star (five points, point up) and the hexagon
    /// (flat top) keep their own proportions; the rest are square.
    pub(crate) fn mask(self) -> Mask {
        let s = SIDE as f32;
        let half = s / 2.0;
        let grey = match self {
            Primitive::Circle => outline::fill((SIDE, SIDE), &outline::ellipse(0.0, 0.0, s, s), true),
            Primitive::Rectangle => outline::fill((SIDE, SIDE), &[(0.0, 0.0), (s, 0.0), (s, s), (0.0, s)], true),
            Primitive::Rounded => outline::fill((SIDE, SIDE), &rounded(s, s, s * 0.2), true),
            Primitive::Ring => {
                let mut ring = outline::fill((SIDE, SIDE), &outline::ellipse(0.0, 0.0, s, s), true);
                let inset = s * 0.2;
                let hole = outline::fill((SIDE, SIDE), &outline::ellipse(inset, inset, s - inset, s - inset), true);
                ring.iter_mut().zip(hole.iter()).for_each(|(value, &hole)| *value = value.saturating_sub(hole));
                ring
            }
            Primitive::Triangle => fitted(&regular(3, half, -90.0)),
            Primitive::Star => fitted(&star(5, half, half * 0.382)),
            Primitive::Hexagon => fitted(&regular(6, half, 0.0)),
        };
        to_mask(&grey)
    }
}

/// A polygon of `count` corners `radius` from the origin, the first at
/// `start` degrees (0 is to the right, −90 straight up).
fn regular(count: usize, radius: f32, start: f32) -> Vec<(f32, f32)> {
    (0..count)
        .map(|i| {
            let angle = (start + 360.0 * i as f32 / count as f32).to_radians();
            (radius * angle.cos(), radius * angle.sin())
        })
        .collect()
}

/// A star of `points` points, `outer` and `inner` radii, point up.
fn star(points: usize, outer: f32, inner: f32) -> Vec<(f32, f32)> {
    (0..points * 2)
        .map(|i| {
            let radius = if i % 2 == 0 { outer } else { inner };
            let angle = (-90.0 + 180.0 * i as f32 / points as f32).to_radians();
            (radius * angle.cos(), radius * angle.sin())
        })
        .collect()
}

/// A rectangle `width` × `height` with corners rounded by `radius`, as a
/// polygon whose arcs have a corner every few degrees.
fn rounded(width: f32, height: f32, radius: f32) -> Vec<(f32, f32)> {
    const STEPS: usize = 24;
    let centres = [
        (width - radius, height - radius, 0.0f32),
        (radius, height - radius, 90.0),
        (radius, radius, 180.0),
        (width - radius, radius, 270.0),
    ];
    centres
        .iter()
        .flat_map(|&(cx, cy, from)| {
            (0..=STEPS).map(move |i| {
                let angle = (from + 90.0 * i as f32 / STEPS as f32).to_radians();
                (cx + radius * angle.cos(), cy + radius * angle.sin())
            })
        })
        .collect()
}

/// `points` scaled so their longer extent is `SIDE` and filled into a mask
/// just big enough for them, anti-aliased.
fn fitted(points: &[(f32, f32)]) -> GrayImage {
    let (x0, y0, x1, y1) = points.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(x0, y0, x1, y1), &(x, y)| {
        (x0.min(x), y0.min(y), x1.max(x), y1.max(y))
    });
    let scale = SIDE as f32 / (x1 - x0).max(y1 - y0).max(f32::EPSILON);
    let moved: Vec<(f32, f32)> = points.iter().map(|&(x, y)| ((x - x0) * scale, (y - y0) * scale)).collect();
    let size = (((x1 - x0) * scale).round().max(1.0) as u32, ((y1 - y0) * scale).round().max(1.0) as u32);
    outline::fill(size, &moved, true)
}

/// An 8-bit mask as a brush's 16-bit one.
fn to_mask(grey: &GrayImage) -> Mask {
    Mask { width: grey.width(), height: grey.height(), data: grey.iter().map(|&v| u16::from(v) * 257).collect() }
}

/// What of a whole-canvas mask (or anything 8-bit) selects anything,
/// trimmed to its bounds, as a shape; `None` when nothing does.
fn trimmed(grey: &GrayImage) -> Option<Mask> {
    let (width, height) = grey.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (width, height, 0, 0);
    for (x, y, pixel) in grey.enumerate_pixels() {
        if pixel[0] > 0 {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let part = image::imageops::crop_imm(grey, x0, y0, x1 - x0, y1 - y0).to_image();
    Some(to_mask(&part))
}

/// A shape from a layer's alpha (`pixels` as it shows, through its mask):
/// as opaque as it is, trimmed. `None` when nothing of it shows.
pub fn from_alpha(pixels: &image::RgbaImage) -> Option<Mask> {
    trimmed(&GrayImage::from_fn(pixels.width(), pixels.height(), |x, y| image::Luma([pixels.get_pixel(x, y)[3]])))
}

/// A shape from a layer's brightness (`pixels` as it shows): each pixel as
/// selected as its luma (Rec. 709) is above `threshold` (0–255), ramped
/// over `softness` levels either side of it (0 is a hard cut), times its
/// alpha, so what's transparent is never part of it. Trimmed; `None` when
/// nothing is bright enough.
pub fn from_brightness(pixels: &image::RgbaImage, threshold: f32, softness: f32) -> Option<Mask> {
    let grey = GrayImage::from_fn(pixels.width(), pixels.height(), |x, y| {
        let [r, g, b, a] = pixels.get_pixel(x, y).0;
        let luma = 0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b);
        let on = if softness <= 0.0 {
            if luma >= threshold { 1.0 } else { 0.0 }
        } else {
            ((luma - threshold + softness) / (2.0 * softness)).clamp(0.0, 1.0)
        };
        image::Luma([(on * f32::from(a)).round() as u8])
    });
    trimmed(&grey)
}

/// A shape from the selection's mask (the canvas's size), trimmed to what
/// it selects. `None` when it selects nothing.
pub fn from_selection(mask: &GrayImage) -> Option<Mask> {
    trimmed(mask)
}

/// A shape ready to place: its mask at full size and averaged down by
/// halves, and its 50% contour in the unit square.
#[derive(Debug)]
pub struct Stencil {
    pub name: String,
    levels: Vec<Level>,
    /// Straight runs of the contour, each from one point to the other, in
    /// the unit square (0..1 both ways).
    contour: Vec<[(f32, f32); 2]>,
}

/// One level of a stencil: a mask, 0 to `u16::MAX`.
#[derive(Debug)]
struct Level {
    width: u32,
    height: u32,
    data: Vec<u16>,
}

impl Level {
    /// The value at (`x`, `y`); 0 outside.
    fn at(&self, x: i64, y: i64) -> f32 {
        if x < 0 || y < 0 || x >= i64::from(self.width) || y >= i64::from(self.height) {
            return 0.0;
        }
        f32::from(self.data[y as usize * self.width as usize + x as usize])
    }

    /// Bilinear at (`x`, `y`) in pixel centres' coordinates (the centre of
    /// pixel 0 is 0); 0 beyond the edge, so the edge itself is soft.
    fn sample(&self, x: f32, y: f32) -> f32 {
        let (fx, fy) = (x.floor(), y.floor());
        let (tx, ty) = (x - fx, y - fy);
        let (ix, iy) = (fx as i64, fy as i64);
        let top = self.at(ix, iy) * (1.0 - tx) + self.at(ix + 1, iy) * tx;
        let bottom = self.at(ix, iy + 1) * (1.0 - tx) + self.at(ix + 1, iy + 1) * tx;
        top * (1.0 - ty) + bottom * ty
    }

    /// Half the size each way (rounded up), each pixel the average of the
    /// ones it covers.
    fn halved(&self) -> Level {
        let (width, height) = (self.width.div_ceil(2), self.height.div_ceil(2));
        let mut data = Vec::with_capacity(width as usize * height as usize);
        for y in 0..height {
            for x in 0..width {
                let (sx, sy) = (i64::from(x) * 2, i64::from(y) * 2);
                let mut sum = 0.0;
                let mut count = 0.0;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    if sx + dx < i64::from(self.width) && sy + dy < i64::from(self.height) {
                        sum += self.at(sx + dx, sy + dy);
                        count += 1.0;
                    }
                }
                data.push((sum / count).round() as u16);
            }
        }
        Level { width, height, data }
    }
}

impl Stencil {
    /// `mask` ready to place, as `name`. An empty mask (no pixels) is a
    /// single clear pixel.
    pub fn new(name: impl Into<String>, mask: Mask) -> Stencil {
        let first = if mask.width == 0 || mask.height == 0 || mask.data.len() != (mask.width * mask.height) as usize {
            Level { width: 1, height: 1, data: vec![0] }
        } else {
            Level { width: mask.width, height: mask.height, data: mask.data }
        };
        let mut levels = vec![first];
        while let Some(last) = levels.last()
            && last.width.max(last.height) > SMALLEST
        {
            let next = last.halved();
            levels.push(next);
        }
        let traced = levels.iter().find(|level| level.width.max(level.height) <= CONTOUR_SIDE).unwrap_or(&levels[0]);
        let contour = contour(traced);
        Stencil { name: name.into(), levels, contour }
    }

    /// A primitive, ready to place.
    pub fn primitive(primitive: Primitive) -> Stencil {
        Stencil::new(primitive.name(), primitive.mask())
    }

    /// Its full size, in its own pixels.
    pub(crate) fn size(&self) -> (u32, u32) {
        (self.levels[0].width, self.levels[0].height)
    }

    /// Width over height.
    pub(crate) fn aspect(&self) -> f32 {
        let (width, height) = self.size();
        width as f32 / height.max(1) as f32
    }

    /// The mask fitted within `side` × `side` pixels (its longer side
    /// `side`, at most its own), from the nearest level at or above that
    /// size and averaged from there: a thumbnail, white the shape.
    pub fn thumbnail(&self, side: u32) -> GrayImage {
        let (width, height) = self.size();
        let long = width.max(height).max(1) as f32;
        let fit = |v: u32| ((v as f32 * side as f32 / long).round() as u32).clamp(1, v.max(1));
        let (tw, th) = (fit(width), fit(height));
        let level = self.level_for(tw as f32, th as f32);
        GrayImage::from_fn(tw, th, |x, y| {
            let sx = (x as f32 + 0.5) * level.width as f32 / tw as f32 - 0.5;
            let sy = (y as f32 + 0.5) * level.height as f32 / th as f32 - 0.5;
            let clamp_x = sx.clamp(0.0, level.width as f32 - 1.0);
            let clamp_y = sy.clamp(0.0, level.height as f32 - 1.0);
            image::Luma([(level.sample(clamp_x, clamp_y) / 257.0).round() as u8])
        })
    }

    /// The mask at `width` × `height` pixels as 0–1 (white 1), from the
    /// nearest level at or above that size and sampled bilinearly there,
    /// as `thumbnail` is but kept at the mask's 16 bits: a brush tip
    /// scaled to a stroke's size ([185], `brush::Scaled`). Rows go to
    /// threads (`brush::in_bands`), since a large brush's tip is millions
    /// of pixels.
    pub(crate) fn fitted(&self, width: u32, height: u32) -> Vec<f32> {
        let (width, height) = (width.max(1), height.max(1));
        let level = self.level_for(width as f32, height as f32);
        let mut out = vec![0.0f32; width as usize * height as usize];
        let rows: Vec<(usize, &mut [f32])> = out.chunks_mut(width as usize).enumerate().collect();
        let (lw, lh) = (level.width as f32, level.height as f32);
        crate::brush::in_bands(rows, width as usize, |(y, row)| {
            let sy = ((y as f32 + 0.5) * lh / height as f32 - 0.5).clamp(0.0, lh - 1.0);
            for (x, value) in row.iter_mut().enumerate() {
                let sx = ((x as f32 + 0.5) * lw / width as f32 - 0.5).clamp(0.0, lw - 1.0);
                *value = level.sample(sx, sy) / f32::from(u16::MAX);
            }
        });
        out
    }

    /// The smallest level still at least `width` × `height`: sampling it
    /// bilinearly takes no more than two of its pixels to one, so nothing
    /// aliases.
    fn level_for(&self, width: f32, height: f32) -> &Level {
        self.levels
            .iter()
            .take_while(|level| level.width as f32 >= width && level.height as f32 >= height)
            .last()
            .unwrap_or(&self.levels[0])
    }
}

/// `level`'s 50% contour, on the lines between its pixels, as straight
/// runs, in the unit square.
fn contour(level: &Level) -> Vec<[(f32, f32); 2]> {
    let (width, height) = (i64::from(level.width), i64::from(level.height));
    let inside = |x: i64, y: i64| level.at(x, y) >= 32768.0;
    let (w, h) = (width as f32, height as f32);
    let mut runs = Vec::new();
    // Along each line between rows, then each line between columns.
    for y in 0..=height {
        let mut start: Option<i64> = None;
        for x in 0..=width {
            let edge = x < width && inside(x, y - 1) != inside(x, y);
            match (edge, start) {
                (true, None) => start = Some(x),
                (false, Some(from)) => {
                    runs.push([(from as f32 / w, y as f32 / h), (x as f32 / w, y as f32 / h)]);
                    start = None;
                }
                _ => {}
            }
        }
    }
    for x in 0..=width {
        let mut start: Option<i64> = None;
        for y in 0..=height {
            let edge = y < height && inside(x - 1, y) != inside(x, y);
            match (edge, start) {
                (true, None) => start = Some(y),
                (false, Some(from)) => {
                    runs.push([(x as f32 / w, from as f32 / h), (x as f32 / w, y as f32 / h)]);
                    start = None;
                }
                _ => {}
            }
        }
    }
    runs
}

/// Where a shape sits on the canvas: its centre, its size (width, height)
/// and its turn (radians, clockwise on screen), in canvas pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub centre: (f32, f32),
    pub size: (f32, f32),
    pub angle: f32,
}

/// How a frame laid by the app may change (`Canvas::lay_frame_with`): its
/// corners keep its aspect and stop at `largest` and at `smallest` either
/// way, and with `upright` it has no knob and never turns. `lay_frame`'s is
/// `Framing::up_to`: no least size, and turning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Framing {
    pub largest: (f32, f32),
    pub smallest: (f32, f32),
    pub upright: bool,
}

impl Framing {
    /// Never larger than `largest`, as small as a pixel, and turning.
    pub fn up_to(largest: (f32, f32)) -> Framing {
        Framing { largest, smallest: (0.0, 0.0), upright: false }
    }
}

/// What a press on a placement takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Grab {
    /// A new shape dragged out corner to corner.
    Out,
    /// The shape, to move it.
    Move,
    /// One of its eight handles, to scale it.
    Scale(Handle),
    /// The knob above it, to turn it.
    Turn,
}

impl Frame {
    /// The unit square's (`u`, `v`) on the canvas.
    pub(crate) fn on_canvas(self, u: f32, v: f32) -> (f32, f32) {
        let (lx, ly) = ((u - 0.5) * self.size.0, (v - 0.5) * self.size.1);
        let (sin, cos) = self.angle.sin_cos();
        (self.centre.0 + lx * cos - ly * sin, self.centre.1 + lx * sin + ly * cos)
    }

    /// The canvas point (`x`, `y`) in the frame's own axes, from its centre.
    fn local(self, x: f32, y: f32) -> (f32, f32) {
        let (px, py) = (x - self.centre.0, y - self.centre.1);
        let (sin, cos) = self.angle.sin_cos();
        (px * cos + py * sin, -px * sin + py * cos)
    }

    /// Its four corners, clockwise from the top left.
    pub(crate) fn corners(&self) -> [(f32, f32); 4] {
        [self.on_canvas(0.0, 0.0), self.on_canvas(1.0, 0.0), self.on_canvas(1.0, 1.0), self.on_canvas(0.0, 1.0)]
    }

    /// Where `handle` sits on it, on the canvas.
    pub fn handle(&self, handle: Handle) -> (f32, f32) {
        let (sx, sy) = handle.sides();
        self.on_canvas(0.5 + sx as f32 * 0.5, 0.5 + sy as f32 * 0.5)
    }

    /// Where the turning knob sits at `zoom`: `KNOB` screen pixels above
    /// the top edge's middle, turned with it.
    pub fn knob(&self, zoom: f32) -> (f32, f32) {
        let up = KNOB / zoom + self.size.1 / 2.0;
        let (sin, cos) = self.angle.sin_cos();
        (self.centre.0 + up * sin, self.centre.1 - up * cos)
    }

    /// The canvas point (`x`, `y`) is inside it.
    pub(crate) fn contains(&self, x: f32, y: f32) -> bool {
        let (lx, ly) = self.local(x, y);
        lx.abs() <= self.size.0 / 2.0 && ly.abs() <= self.size.1 / 2.0
    }

    /// What a press at (`x`, `y`) takes: the knob, a handle (within `reach`
    /// canvas pixels; the nearest), or the shape itself; `None` outside.
    pub(crate) fn grab(&self, x: f32, y: f32, reach: f32, zoom: f32) -> Option<Grab> {
        let near = |(hx, hy): (f32, f32)| (hx - x).hypot(hy - y);
        if near(self.knob(zoom)) <= reach {
            return Some(Grab::Turn);
        }
        let handle = Handle::ALL
            .into_iter()
            .map(|handle| (handle, near(self.handle(handle))))
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(handle, _)| Grab::Scale(handle));
        handle.or_else(|| self.contains(x, y).then_some(Grab::Move))
    }

    /// A new shape dragged out from `from` to `to`, upright, corner to
    /// corner; with `keep` (Shift) it has the shape's own `aspect` (width
    /// over height), as big as the larger of the two ways asks.
    pub(crate) fn dragged_out(aspect: f32, from: (f32, f32), to: (f32, f32), keep: bool) -> Frame {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let (mut width, mut height) = (dx.abs().min(MAX_SIDE), dy.abs().min(MAX_SIDE));
        if keep {
            let aspect = aspect.max(f32::EPSILON);
            let scale = width.max(height * aspect);
            (width, height) = (scale, scale / aspect);
        }
        let centre = (from.0 + width.copysign(dx) / 2.0, from.1 + height.copysign(dy) / 2.0);
        Frame { centre, size: (width, height), angle: 0.0 }
    }

    /// Moved by (`dx`, `dy`).
    pub(crate) fn moved(&self, dx: f32, dy: f32) -> Frame {
        Frame { centre: (self.centre.0 + dx, self.centre.1 + dy), ..*self }
    }

    /// `handle` dragged from `from` to `to`, as Move's handles resize a
    /// layer but along the frame's own axes: the opposite side stays put,
    /// a corner scales both ways freely and with `keep` (Shift) keeps the
    /// aspect, an edge scales one way. Never smaller than a pixel.
    pub(crate) fn scaled(&self, handle: Handle, from: (f32, f32), to: (f32, f32), keep: bool) -> Frame {
        let (sin, cos) = self.angle.sin_cos();
        let (px, py) = (to.0 - from.0, to.1 - from.1);
        let (dx, dy) = (px * cos + py * sin, -px * sin + py * cos);
        let (sx, sy) = handle.sides();
        let (w, h) = self.size;
        let (mut width, mut height) = (w + sx as f32 * dx, h + sy as f32 * dy);
        if keep && handle.is_corner() && w > 0.0 && h > 0.0 {
            let t = (width * w + height * h) / (w * w + h * h);
            let t = t.max(1.0 / w).max(1.0 / h).min(MAX_SIDE / w).min(MAX_SIDE / h);
            (width, height) = (w * t, h * t);
        }
        let (width, height) = (width.clamp(1.0, MAX_SIDE), height.clamp(1.0, MAX_SIDE));
        // The centre moves half the change, toward the dragged side.
        let (lx, ly) = (sx as f32 * (width - w) / 2.0, sy as f32 * (height - h) / 2.0);
        let centre = (self.centre.0 + lx * cos - ly * sin, self.centre.1 + lx * sin + ly * cos);
        Frame { centre, size: (width, height), angle: self.angle }
    }

    /// A frame's (`Canvas::lay_frame`) `handle` dragged from `from` to
    /// `to`, this the frame as it last was: a corner scales it from
    /// `start` keeping its aspect, as Fabric's uniform scaling does, and an
    /// edge takes nothing. Past `framing.largest` either way it's that size
    /// where it last fitted, as Zyme Draw's frame cards stop it; under
    /// `framing.smallest` either way it stays as it last was (Z's Deeper,
    /// [469]: the corners stop).
    pub(crate) fn framed(
        &self,
        start: &Frame,
        handle: Handle,
        from: (f32, f32),
        to: (f32, f32),
        framing: &Framing,
    ) -> Frame {
        if !handle.is_corner() {
            return *self;
        }
        let next = start.scaled(handle, from, to, true);
        // A hair over, from the aspect's arithmetic, is still the whole.
        let fits = |side: f32, most: f32| side <= most + 1e-3;
        let (largest, smallest) = (framing.largest, framing.smallest);
        if !fits(smallest.0, next.size.0) || !fits(smallest.1, next.size.1) {
            return *self;
        }
        if fits(next.size.0, largest.0) && fits(next.size.1, largest.1) {
            next
        } else {
            Frame { size: largest, ..*self }
        }
    }

    /// Turned by the angle the pointer went round its centre from `from`
    /// to `to`; with `snap` (Shift) the turn is a multiple of
    /// `SNAP_DEGREES`.
    pub(crate) fn turned(&self, from: (f32, f32), to: (f32, f32), snap: bool) -> Frame {
        let at = |(x, y): (f32, f32)| (y - self.centre.1).atan2(x - self.centre.0);
        let mut angle = self.angle + at(to) - at(from);
        if snap {
            let step = SNAP_DEGREES.to_radians();
            angle = (angle / step).round() * step;
        }
        Frame { angle: angle.rem_euclid(std::f32::consts::TAU), ..*self }
    }
}

/// A shape on the canvas, not yet committed.
#[derive(Debug, Clone)]
pub struct Placement {
    pub stencil: Arc<Stencil>,
    pub frame: Frame,
}

impl Placement {
    /// The mask it makes on a canvas `size` big: each canvas pixel inside
    /// the frame samples the stencil's level nearest its scale bilinearly,
    /// so the edge is smooth and soft greys stay soft.
    pub fn mask(&self, size: (u32, u32)) -> GrayImage {
        let (width, height) = size;
        let mut out = GrayImage::new(width, height);
        let frame = self.frame;
        let (fw, fh) = frame.size;
        if fw < f32::EPSILON || fh < f32::EPSILON {
            return out;
        }
        let corners = frame.corners();
        let (x0, y0, x1, y1) =
            corners.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(x0, y0, x1, y1), &(x, y)| {
                (x0.min(x), y0.min(y), x1.max(x), y1.max(y))
            });
        let clip = |v: f32, max: u32| (v.max(0.0) as u32).min(max);
        let (x0, y0) = (clip(x0.floor() - 1.0, width), clip(y0.floor() - 1.0, height));
        let (x1, y1) = (clip(x1.ceil() + 1.0, width), clip(y1.ceil() + 1.0, height));
        let level = self.stencil.level_for(fw, fh);
        let (lw, lh) = (level.width as f32, level.height as f32);
        for y in y0..y1 {
            for x in x0..x1 {
                let (lx, ly) = frame.local(x as f32 + 0.5, y as f32 + 0.5);
                let (u, v) = (lx / fw + 0.5, ly / fh + 0.5);
                if !(-0.1..=1.1).contains(&u) || !(-0.1..=1.1).contains(&v) {
                    continue;
                }
                let value = level.sample(u * lw - 0.5, v * lh - 0.5);
                out.put_pixel(x, y, image::Luma([(value / 257.0).round().clamp(0.0, 255.0) as u8]));
            }
        }
        out
    }

    /// Its contour as ants: two sets of path commands in canvas pixels,
    /// dashes about `dash` canvas pixels long, each dash's set from where
    /// it is, as the selection's ants are.
    pub(crate) fn dashes(&self, dash: f32) -> [String; 2] {
        let dash = dash.max(0.5);
        let mut sets = [String::new(), String::new()];
        for &[(u0, v0), (u1, v1)] in &self.stencil.contour {
            let (ax, ay) = self.frame.on_canvas(u0, v0);
            let (bx, by) = self.frame.on_canvas(u1, v1);
            let length = (bx - ax).hypot(by - ay);
            let pieces = (length / dash).ceil().max(1.0) as usize;
            for i in 0..pieces {
                let (t0, t1) = (i as f32 / pieces as f32, (i + 1) as f32 / pieces as f32);
                let (x0, y0) = (ax + (bx - ax) * t0, ay + (by - ay) * t0);
                let (x1, y1) = (ax + (bx - ax) * t1, ay + (by - ay) * t1);
                let set = (((x0 + x1 + y0 + y1) / 2.0 / dash).floor() as i64).rem_euclid(2) as usize;
                sets[set].push_str(&format!("M {x0:.1} {y0:.1} L {x1:.1} {y1:.1} "));
            }
        }
        sets
    }

    /// Its handles at `zoom`, in canvas pixels: Move's eight, in
    /// `Handle::ALL`'s order, then the turning knob.
    pub(crate) fn nodes(&self, zoom: f32) -> Vec<(f32, f32)> {
        Handle::ALL.into_iter().map(|handle| self.frame.handle(handle)).chain([self.frame.knob(zoom)]).collect()
    }

    /// Its frame and, with `knob`, the knob's stalk, as path commands in
    /// canvas pixels.
    pub(crate) fn guides(&self, zoom: f32, knob: bool) -> String {
        let [a, b, c, d] = self.frame.corners();
        let mut path = String::new();
        for (i, (x, y)) in [a, b, c, d, a].into_iter().enumerate() {
            let command = if i == 0 { 'M' } else { 'L' };
            path.push_str(&format!("{command} {x:.1} {y:.1} "));
        }
        if knob {
            let top = self.frame.handle(Handle::Top);
            let knob = self.frame.knob(zoom);
            path.push_str(&format!("M {:.1} {:.1} L {:.1} {:.1} ", top.0, top.1, knob.0, knob.1));
        }
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CANVAS: (u32, u32) = (400, 300);

    /// The mask's sum, in whole pixels selected.
    fn area(mask: &GrayImage) -> f32 {
        mask.iter().map(|&v| f32::from(v) / 255.0).sum()
    }

    fn full(mask: &Mask) -> f32 {
        mask.data.iter().map(|&v| f32::from(v) / 65535.0).sum::<f32>() / (mask.width * mask.height) as f32
    }

    #[test]
    fn each_primitive_is_its_shape() {
        let pi = std::f32::consts::PI;
        // Each one's share of its own box, as geometry has it.
        let expected = [
            (Primitive::Circle, pi / 4.0),
            (Primitive::Rectangle, 1.0),
            (Primitive::Rounded, 1.0 - (4.0 - pi) * 0.04),
            (Primitive::Triangle, 0.5),
            (Primitive::Ring, pi / 4.0 * (1.0 - 0.36)),
            (Primitive::Hexagon, 0.75),
        ];
        for (primitive, share) in expected {
            let mask = primitive.mask();
            assert_eq!(mask.width.max(mask.height), SIDE, "{primitive:?}");
            assert!((full(&mask) - share).abs() < 0.01, "{primitive:?}: {} not {share}", full(&mask));
        }
        let star = Primitive::Star.mask();
        assert!(full(&star) > 0.3 && full(&star) < 0.5, "a star is less than half its box");
        // The ring's middle is clear and the circle's is full.
        let (ring, circle) = (Primitive::Ring.mask(), Primitive::Circle.mask());
        let middle = (SIDE / 2 * SIDE + SIDE / 2) as usize;
        assert_eq!((ring.data[middle], circle.data[middle]), (0, u16::MAX));
        // Equal sided: the triangle's height is √3/2 its side.
        let triangle = Primitive::Triangle.mask();
        assert_eq!((triangle.width, triangle.height), (SIDE, (SIDE as f32 * 3f32.sqrt() / 2.0).round() as u32));
        assert_eq!(Primitive::ALL.len(), 7);
    }

    #[test]
    fn a_dragged_out_shape_fills_its_box() {
        let circle = Arc::new(Stencil::primitive(Primitive::Circle));
        let frame = Frame::dragged_out(circle.aspect(), (300.0, 250.0), (100.0, 50.0), false);
        assert_eq!(frame, Frame { centre: (200.0, 150.0), size: (200.0, 200.0), angle: 0.0 });
        let mask = Placement { stencil: Arc::clone(&circle), frame }.mask(CANVAS);
        let disc = std::f32::consts::PI * 100.0 * 100.0;
        assert!((area(&mask) - disc).abs() / disc < 0.01, "{} vs {disc}", area(&mask));
        assert_eq!(mask.get_pixel(200, 150)[0], 255);
        assert_eq!(mask.get_pixel(105, 55)[0], 0, "outside the disc, in its box's corner");
        // Its edge is anti-aliased: some pixels are partly selected.
        assert!(mask.iter().any(|&v| v > 20 && v < 235));
        // Shift keeps the shape's aspect.
        let triangle = Stencil::primitive(Primitive::Triangle);
        let kept = Frame::dragged_out(triangle.aspect(), (0.0, 0.0), (100.0, 30.0), true);
        assert!((kept.size.0 / kept.size.1 - triangle.aspect()).abs() < 1e-4);
        assert_eq!(kept.size.0, 100.0);
    }

    #[test]
    fn soft_greys_stay_soft_at_any_scale() {
        // A flat grey square: half selected wherever it's placed, larger
        // or smaller than it is.
        let grey = Mask { width: 64, height: 64, data: vec![32768; 64 * 64] };
        let stencil = Arc::new(Stencil::new("grey", grey));
        for side in [10.0, 64.0, 250.0] {
            let frame = Frame { centre: (200.0, 150.0), size: (side, side), angle: 0.0 };
            let mask = Placement { stencil: Arc::clone(&stencil), frame }.mask(CANVAS);
            assert!((i32::from(mask.get_pixel(200, 150)[0]) - 128).abs() <= 1, "{side}");
            assert!(mask.iter().all(|&v| v <= 129), "nothing past half at {side}");
        }
    }

    #[test]
    fn a_small_placement_is_averaged_not_aliased() {
        // Stripes a pixel wide: shrunk eight times they average to grey.
        let data = (0..256 * 256).map(|i| if i % 2 == 0 { u16::MAX } else { 0 }).collect();
        let stencil = Arc::new(Stencil::new("stripes", Mask { width: 256, height: 256, data }));
        let frame = Frame { centre: (200.0, 150.0), size: (32.0, 32.0), angle: 0.0 };
        let mask = Placement { stencil, frame }.mask(CANVAS);
        for x in 190..210 {
            let v = i32::from(mask.get_pixel(x, 150)[0]);
            assert!((v - 128).abs() <= 2, "{x}: {v}");
        }
    }

    #[test]
    fn handles_move_scale_and_turn_it() {
        let start = Frame { centre: (200.0, 150.0), size: (100.0, 60.0), angle: 0.0 };
        assert_eq!(start.moved(10.0, -5.0).centre, (210.0, 145.0));
        // The right edge dragged 40 px right: wider, the left edge put.
        let wider = start.scaled(Handle::Right, (250.0, 150.0), (290.0, 170.0), false);
        assert_eq!((wider.size, wider.centre), ((140.0, 60.0), (220.0, 150.0)));
        // A corner with Shift keeps the aspect.
        let kept = start.scaled(Handle::BottomRight, (250.0, 180.0), (300.0, 180.0), true);
        assert!((kept.size.0 / kept.size.1 - 100.0 / 60.0).abs() < 1e-4);
        assert_eq!(start.handle(Handle::TopLeft), (150.0, 120.0));
        // Turned a quarter: the right edge's handle is now below the centre.
        let turned = start.turned((300.0, 150.0), (200.0, 250.0), false);
        assert!((turned.angle - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        let (x, y) = turned.handle(Handle::Right);
        assert!((x - 200.0).abs() < 1e-3 && (y - 200.0).abs() < 1e-3);
        // Scaling a turned frame works along its own axes.
        let longer = turned.scaled(Handle::Right, (200.0, 200.0), (200.0, 240.0), false);
        assert!((longer.size.0 - 140.0).abs() < 1e-3 && (longer.size.1 - 60.0).abs() < 1e-3);
        assert!((longer.centre.0 - 200.0).abs() < 1e-3 && (longer.centre.1 - 170.0).abs() < 1e-3);
        // Shift snaps a turn.
        let snapped = start.turned((300.0, 150.0), (300.0, 160.0), true);
        assert!(snapped.angle.abs() < 1e-4, "a small turn snaps to none");
        // What a press takes.
        let zoom = 1.0;
        assert_eq!(start.grab(150.0, 120.0, 14.0, zoom), Some(Grab::Scale(Handle::TopLeft)));
        assert_eq!(start.grab(200.0, 120.0 - KNOB, 14.0, zoom), Some(Grab::Turn));
        assert_eq!(start.grab(210.0, 160.0, 14.0, zoom), Some(Grab::Move));
        assert_eq!(start.grab(10.0, 10.0, 14.0, zoom), None);
    }

    #[test]
    fn a_turned_rectangle_selects_a_diamond() {
        let rectangle = Arc::new(Stencil::primitive(Primitive::Rectangle));
        let frame = Frame { centre: (200.0, 150.0), size: (100.0, 100.0), angle: std::f32::consts::FRAC_PI_4 };
        let mask = Placement { stencil: rectangle, frame }.mask(CANVAS);
        assert!((area(&mask) - 10000.0).abs() < 100.0, "{}", area(&mask));
        assert_eq!(mask.get_pixel(200, 150 - 65)[0], 255, "a corner points up");
        assert_eq!(mask.get_pixel(160, 110)[0], 0, "the upright square's corner is clear");
    }

    #[test]
    fn the_contour_follows_the_shape() {
        let placement = Placement {
            stencil: Arc::new(Stencil::primitive(Primitive::Rectangle)),
            frame: Frame { centre: (200.0, 150.0), size: (100.0, 50.0), angle: 0.0 },
        };
        let [even, odd] = placement.dashes(4.0);
        assert!(!even.is_empty() && !odd.is_empty());
        let all = format!("{even}{odd}");
        assert!(all.contains("150.0 125.0") || all.contains("150.0 125"), "the top left corner");
        assert_eq!(placement.nodes(1.0).len(), 9);
        assert!(placement.guides(1.0, true).starts_with("M 150.0 125.0"));
    }

    #[test]
    fn shapes_come_from_alpha_brightness_and_the_selection() {
        let pixels = image::RgbaImage::from_fn(50, 40, |x, y| {
            let inside = (10..30).contains(&x) && (5..25).contains(&y);
            let bright = if x < 20 { 250 } else { 10 };
            image::Rgba([bright, bright, bright, if inside { 255 } else { 0 }])
        });
        let alpha = from_alpha(&pixels).expect("something shows");
        assert_eq!((alpha.width, alpha.height), (20, 20), "trimmed to what shows");
        assert!(alpha.data.iter().all(|&v| v == u16::MAX));
        let bright = from_brightness(&pixels, 128.0, 0.0).expect("half is bright");
        assert_eq!((bright.width, bright.height), (10, 20), "only the bright half, transparent never");
        let soft = from_brightness(&pixels, 128.0, 200.0).expect("ramped");
        assert!(soft.data.iter().any(|&v| v > 0 && v < u16::MAX), "softness keeps greys");
        assert!(from_brightness(&pixels, 255.0, 0.0).is_none(), "nothing is that bright");
        let clear = image::RgbaImage::new(8, 8);
        assert!(from_alpha(&clear).is_none());
        let mut selection = GrayImage::new(100, 80);
        selection.put_pixel(40, 30, image::Luma([77]));
        selection.put_pixel(42, 33, image::Luma([255]));
        let shape = from_selection(&selection).expect("selected");
        assert_eq!((shape.width, shape.height), (3, 4));
        assert_eq!(shape.data[0], 77 * 257, "partly selected stays partial");
    }

    #[test]
    fn a_saved_shape_places_as_it_was_made() {
        let dir = std::env::temp_dir().join(format!("zyme-canvas-shape-{}.zb", std::process::id()));
        let mask = Primitive::Star.mask();
        let brush = zyme_brush::Brush {
            manifest: zyme_brush::Manifest {
                zyme_brush: zyme_brush::VERSION,
                name: "star".to_owned(),
                width: mask.width,
                height: mask.height,
                derived_from: None,
            },
            mask,
        };
        zyme_brush::save(&dir, &brush).expect("save");
        let loaded = zyme_brush::load(&dir).expect("load");
        std::fs::remove_dir_all(&dir).expect("cleanup");
        let frame = Frame { centre: (200.0, 150.0), size: (120.0, 114.0), angle: 0.3 };
        let made = Placement { stencil: Arc::new(Stencil::new("star", brush.mask)), frame }.mask(CANVAS);
        let read = Placement { stencil: Arc::new(Stencil::new("star", loaded.mask)), frame }.mask(CANVAS);
        assert_eq!(made, read);
        assert!(area(&made) > 1000.0);
    }

    #[test]
    fn a_thumbnail_fits_its_side() {
        let triangle = Stencil::primitive(Primitive::Triangle);
        let thumb = triangle.thumbnail(56);
        assert_eq!(thumb.width(), 56);
        assert!(thumb.height() < 56);
        assert_eq!(thumb.get_pixel(28, thumb.height() - 2)[0], 255, "the base's middle");
    }
}
