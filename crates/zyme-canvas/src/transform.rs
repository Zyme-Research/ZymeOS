//! Rotate, distort and flip on Move ([90]), for warping cutouts into place.
//!
//! A layer's four corners are a quad (`Quad`): its rectangle until it's
//! turned or distorted. With Move in hand, a press just outside a corner
//! turns the quad about its centre (`turned`, Shift snapping the top edge
//! to 15°), and Mod + a press on a corner moves that corner alone
//! (`distorted`, a free perspective; Mod + Shift slides it along an edge,
//! a skew). The layer's pixels are the quad's projective map of the
//! pixels it had before (`render`): previewed at display scale while the
//! drag runs and made once, at full resolution, at the release, as a warp
//! is (`core/app-feel.md` §3.2).
//!
//! Z's layers are pixels (a `.zyme` layer's own transform, [123], is
//! Viz's), so the result is baked into pixels.
//! What keeps repeated transforms from compounding blur is the kept
//! `Pose`: the pixels the layer had before its first turn or distort and
//! where their corners sit now, kept beside the layer (as warp keeps its
//! lattice, in memory only) until something else changes its pixels. The
//! next turn or distort starts from those, so a layer turned ten times is
//! resampled once from what it was, not ten times over. A flip mirrors the
//! pose with the pixels; anything else (a brush, a resize, a warp, a mask
//! command, an undo) ends it.
//!
//! Flips (`Flip`, Mirror's own) are exact: pixels are swapped, not
//! resampled.

use image::RgbaImage;

use crate::mirror::Flip;
use crate::rect::Rect;
use crate::reveal::unpremultiply;
use crate::warp;

/// Four corners, in the order of the source's top left, top right,
/// bottom right and bottom left (clockwise on screen while it's
/// unflipped).
pub type Quad = [(f32, f32); 4];

/// How far outside a corner a press turns the layer, in screen pixels,
/// whatever the zoom: past the handle's own reach (`HANDLE_REACH`), up to
/// this.
pub const TURN_REACH: f32 = 40.0;

/// Shift snaps a turn to this.
pub const SNAP_DEGREES: f32 = 15.0;

/// A turn or distort can't take a side of the layer past this: warp's and
/// resize's limit.
const MAX_SIDE: f32 = 8192.0;

/// What a transforming press on Move takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Grab {
    /// Just outside a corner: the layer turns about its centre.
    Turn,
    /// Mod on a corner (its index in the quad): it moves alone.
    Corner(usize),
    /// A handle of a group's bounds ([102]): the group resizes, its layers
    /// mapped as a turn or distort maps them.
    Scale(crate::scale::Handle),
}

/// A layer's pixels before its first turn or distort, and where their
/// corners sit now, relative to the layer's own corner: the layer's pixels
/// are `render(source, corners)`.
#[derive(Debug, Clone)]
pub(crate) struct Pose {
    pub source: RgbaImage,
    /// The layer's mask then, covering `source` exactly, as opaque grey
    /// (`mask::proxy`), mapped with the pixels.
    pub mask: Option<RgbaImage>,
    pub corners: Quad,
}

impl Pose {
    /// `source` as it is: its corners on its own rectangle.
    pub(crate) fn new(source: RgbaImage, mask: Option<RgbaImage>) -> Pose {
        let corners = rect_corners(Rect::sized(0, 0, source.width(), source.height()));
        Pose { source, mask, corners }
    }

    /// The corners are the source's own rectangle: it's just its pixels,
    /// and there's nothing worth keeping.
    pub(crate) fn is_plain(&self) -> bool {
        self.corners == rect_corners(Rect::sized(0, 0, self.source.width(), self.source.height()))
    }

    /// The pose of a layer `size` big flipped as `flip`: the same source,
    /// its corners mirrored across the layer.
    pub(crate) fn flipped(mut self, flip: Flip, size: (u32, u32)) -> Pose {
        let (width, height) = (size.0 as f32, size.1 as f32);
        for (x, y) in &mut self.corners {
            if flip.across {
                *x = width - *x;
            }
            if flip.down {
                *y = height - *y;
            }
        }
        self
    }
}

/// A rectangle's corners, top left first, clockwise.
pub(crate) fn rect_corners(rect: Rect) -> Quad {
    let (x0, y0, x1, y1) = (rect.x0 as f32, rect.y0 as f32, rect.x1 as f32, rect.y1 as f32);
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

/// `quad` moved by (`dx`, `dy`).
pub(crate) fn offset(quad: &Quad, dx: f32, dy: f32) -> Quad {
    quad.map(|(x, y)| (x + dx, y + dy))
}

/// The middle of the four corners: a rectangle's centre, and what a turn
/// goes round.
pub fn centre(quad: &Quad) -> (f32, f32) {
    let (x, y) = quad.iter().fold((0.0, 0.0), |(sx, sy), &(x, y)| (sx + x, sy + y));
    (x / 4.0, y / 4.0)
}

/// `start` turned about its centre by the angle the pointer went round it
/// from `from` to `to`. With `snap` (Shift) the top edge (the source's)
/// lands on a multiple of `SNAP_DEGREES`, so a turned layer can be put
/// straight again.
pub(crate) fn turned(start: &Quad, from: (f32, f32), to: (f32, f32), snap: bool) -> Quad {
    let (cx, cy) = centre(start);
    let at = |(x, y): (f32, f32)| (y - cy).atan2(x - cx);
    let mut angle = at(to) - at(from);
    if snap {
        let edge = (start[1].1 - start[0].1).atan2(start[1].0 - start[0].0);
        let step = SNAP_DEGREES.to_radians();
        angle = ((edge + angle) / step).round() * step - edge;
    }
    let (sin, cos) = angle.sin_cos();
    start.map(|(x, y)| {
        let (dx, dy) = (x - cx, y - cy);
        (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
    })
}

/// `start` with `corner` dragged by (`dx`, `dy`), the others put. With
/// `skew` (Mod + Shift) it slides along whichever of its two edges the drag
/// goes most along. `None` if the quad would fold over or flatten (it must
/// stay convex for the map to hold): the drag stops at the last good one.
pub(crate) fn distorted(start: &Quad, corner: usize, dx: f32, dy: f32, skew: bool) -> Option<Quad> {
    let corner = corner % 4;
    let (x, y) = start[corner];
    let (mut dx, mut dy) = (dx, dy);
    if skew {
        let along = |other: usize| {
            let (ex, ey) = (start[other].0 - x, start[other].1 - y);
            let length = ex.hypot(ey).max(f32::EPSILON);
            let (ux, uy) = (ex / length, ey / length);
            let t = dx * ux + dy * uy;
            (ux * t, uy * t)
        };
        let (a, b) = (along((corner + 1) % 4), along((corner + 3) % 4));
        (dx, dy) = if a.0.hypot(a.1) >= b.0.hypot(b.1) { a } else { b };
    }
    let mut quad = *start;
    quad[corner] = (x + dx, y + dy);
    let size = bounds(&quad);
    let fits = (size.x1 - size.x0) as f32 <= MAX_SIDE && (size.y1 - size.y0) as f32 <= MAX_SIDE;
    (convex(&quad) && fits).then_some(quad)
}

/// The quad turns the same way at every corner and has some area: a
/// projective map from the source's rectangle onto it holds everywhere
/// inside. Either winding (a flipped layer turns the other way).
pub(crate) fn convex(quad: &Quad) -> bool {
    let turns: [f32; 4] = std::array::from_fn(|i| {
        let (a, b, c) = (quad[i], quad[(i + 1) % 4], quad[(i + 2) % 4]);
        (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0)
    });
    const LEAST: f32 = 1e-3;
    turns.iter().all(|&t| t > LEAST) || turns.iter().all(|&t| t < -LEAST)
}

/// (`x`, `y`) is inside the (convex) quad or on its edge.
pub(crate) fn contains(quad: &Quad, x: f32, y: f32) -> bool {
    let sides: [f32; 4] = std::array::from_fn(|i| {
        let (a, b) = (quad[i], quad[(i + 1) % 4]);
        (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)
    });
    sides.iter().all(|&s| s >= 0.0) || sides.iter().all(|&s| s <= 0.0)
}

/// The corner of `quad` nearest (`x`, `y`) within `reach`.
pub fn corner_at(quad: &Quad, x: f32, y: f32, reach: f32) -> Option<usize> {
    quad.iter()
        .enumerate()
        .map(|(i, &(cx, cy))| (i, (cx - x).hypot(cy - y)))
        .filter(|&(_, d)| d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// A press at (`x`, `y`) turns the quad: it's outside it, within `reach`
/// of a corner.
pub fn turns_at(quad: &Quad, x: f32, y: f32, reach: f32) -> bool {
    !contains(quad, x, y) && corner_at(quad, x, y, reach).is_some()
}

/// The whole pixels the quad covers, at most `MAX_SIDE` a side.
pub(crate) fn bounds(quad: &Quad) -> Rect {
    let (x0, y0, x1, y1) = quad.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(x0, y0, x1, y1), &(x, y)| {
        (x0.min(x), y0.min(y), x1.max(x), y1.max(y))
    });
    // A corner a hair off a whole pixel (a quarter turn's sine) is on it.
    let snap = |v: f32| if (v - v.round()).abs() < 1e-3 { v.round() } else { v };
    let (x0, y0, x1, y1) = (snap(x0), snap(y0), snap(x1), snap(y1));
    let (x0, y0) = (x0.floor(), y0.floor());
    let width = (x1.ceil() - x0).clamp(1.0, MAX_SIDE);
    let height = (y1.ceil() - y0).clamp(1.0, MAX_SIDE);
    Rect::sized(x0 as i32, y0 as i32, width as u32, height as u32)
}

/// How much the map from a `width` × `height` source onto `quad` scales
/// it overall, along a side: the square root of the ratio of their areas.
pub(crate) fn overall_scale(quad: &Quad, width: u32, height: u32) -> f32 {
    let area =
        quad.iter().zip(quad.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>().abs() / 2.0;
    (area / (width as f32 * height as f32).max(1.0)).sqrt()
}

/// A projective map of the plane, a 3 × 3 matrix row by row, in `f64` so a
/// large layer's far corner still lands where it should.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Homography([f64; 9]);

impl Homography {
    /// The map from the unit square ((0, 0), (1, 0), (1, 1), (0, 1)) onto
    /// `quad`'s corners in order (Heckbert's square-to-quad). `None` for a
    /// quad no map reaches (three corners in a line).
    pub(crate) fn square_to(quad: &Quad) -> Option<Homography> {
        let [(x0, y0), (x1, y1), (x2, y2), (x3, y3)] = quad.map(|(x, y)| (f64::from(x), f64::from(y)));
        let (sx, sy) = (x0 - x1 + x2 - x3, y0 - y1 + y2 - y3);
        let (g, h) = if sx.abs() < 1e-9 && sy.abs() < 1e-9 {
            (0.0, 0.0)
        } else {
            let (dx1, dx2, dy1, dy2) = (x1 - x2, x3 - x2, y1 - y2, y3 - y2);
            let den = dx1 * dy2 - dx2 * dy1;
            if den.abs() < 1e-12 {
                return None;
            }
            ((sx * dy2 - dx2 * sy) / den, (dx1 * sy - sx * dy1) / den)
        };
        Some(Homography([x1 - x0 + g * x1, x3 - x0 + h * x3, x0, y1 - y0 + g * y1, y3 - y0 + h * y3, y0, g, h, 1.0]))
    }

    /// The map back. `None` if it has none.
    pub(crate) fn inverse(&self) -> Option<Homography> {
        let [a, b, c, d, e, f, g, h, i] = self.0;
        let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
        if det.abs() < 1e-18 {
            return None;
        }
        let adj = [
            e * i - f * h,
            c * h - b * i,
            b * f - c * e,
            f * g - d * i,
            a * i - c * g,
            c * d - a * f,
            d * h - e * g,
            b * g - a * h,
            a * e - b * d,
        ];
        Some(Homography(adj.map(|v| v / det)))
    }

    /// Where (`x`, `y`) goes; `None` past the map's horizon (a point that
    /// would land behind it), which nothing inside a convex quad is.
    pub(crate) fn apply(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let m = &self.0;
        let w = m[6] * x + m[7] * y + m[8];
        (w > 1e-12).then(|| ((m[0] * x + m[1] * y + m[2]) / w, (m[3] * x + m[4] * y + m[5]) / w))
    }
}

/// `source` mapped onto `quad` (its corners, in order, wherever they are):
/// the pixels `bounds(quad)` covers, drawn at `scale` (0–1) of that size,
/// each sampled bilinearly, premultiplied, from where it came from, and
/// clear outside the quad (its edge softened by the bilinear's half
/// pixel, as a warp's is). `source` may be the real source averaged down
/// (`warp::shrink`): the map is over its whole, whatever its size. Only
/// `window` (x0, y0, x1, y1 in the drawn pixels) is drawn, if it's given,
/// and the rest left clear. Returns the pixels and the rectangle they stand
/// for, in `quad`'s own units.
pub(crate) fn render(source: &RgbaImage, quad: &Quad, scale: f32, window: Option<[u32; 4]>) -> (RgbaImage, Rect) {
    let rect = bounds(quad);
    let (width, height) = ((rect.x1 - rect.x0) as u32, (rect.y1 - rect.y0) as u32);
    let shown = |full: u32| ((full as f32 * scale).ceil() as u32).clamp(1, full);
    let (pw, ph) = (shown(width), shown(height));
    let mut out = RgbaImage::new(pw, ph);
    let Some(back) = Homography::square_to(quad).and_then(|map| map.inverse()) else { return (out, rect) };
    if source.width() == 0 || source.height() == 0 {
        return (out, rect);
    }
    let [x0, y0, x1, y1] =
        window.map_or([0, 0, pw, ph], |[x0, y0, x1, y1]| [x0.min(pw), y0.min(ph), x1.min(pw), y1.min(ph)]);
    if x0 >= x1 || y0 >= y1 {
        return (out, rect);
    }
    let (sw, sh) = (source.width() as f32, source.height() as f32);
    let (kx, ky) = (f64::from(width) / f64::from(pw), f64::from(height) / f64::from(ph));
    let (left, top) = (f64::from(rect.x0), f64::from(rect.y0));
    // A source pixel's worth past the edge still has some of the edge in it.
    let (mu, mv) = (1.0 / f64::from(sw), 1.0 / f64::from(sh));
    let stride = pw as usize * 4;
    let rows = &mut out.as_mut()[y0 as usize * stride..y1 as usize * stride];
    warp::in_bands(rows, pw, y0, |first, rows| {
        for (y, row) in (first..).zip(rows.chunks_exact_mut(stride)) {
            let cy = top + (f64::from(y) + 0.5) * ky;
            let pixels = row.as_chunks_mut::<4>().0;
            for x in x0..x1 {
                let cx = left + (f64::from(x) + 0.5) * kx;
                let Some((u, v)) = back.apply(cx, cy) else { continue };
                if u < -mu || v < -mv || u > 1.0 + mu || v > 1.0 + mv {
                    continue;
                }
                let texel = warp::sample(source, u as f32 * sw, v as f32 * sh);
                pixels[x as usize] = unpremultiply(texel).0;
            }
        }
    });
    (out, rect)
}

/// The source to sample for a render at `scale` of its quad's size:
/// averaged down by the whole factor nearest under how far the map and the
/// scale together shrink it (`warp::shrink`), so a small result is an
/// average, not aliased; `None` when it doesn't shrink, and the source
/// itself is the one.
pub(crate) fn level(source: &RgbaImage, quad: &Quad, scale: f32) -> Option<RgbaImage> {
    let shrink = overall_scale(quad, source.width(), source.height()) * scale;
    warp::shrink(source, shrink.min(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, imageops};

    fn noisy(width: u32, height: u32) -> RgbaImage {
        let mut rng = fastrand::Rng::with_seed(90);
        RgbaImage::from_fn(width, height, |_, _| Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]))
    }

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
    }

    #[test]
    fn the_map_takes_the_square_corners_to_the_quads() {
        let quads: [Quad; 3] = [
            [(10.0, 20.0), (110.0, 20.0), (110.0, 80.0), (10.0, 80.0)],
            [(0.0, 0.0), (100.0, 10.0), (90.0, 120.0), (-5.0, 70.0)],
            [(50.0, 0.0), (100.0, 50.0), (50.0, 100.0), (0.0, 50.0)],
        ];
        for quad in quads {
            let map = Homography::square_to(&quad).expect("a map");
            let back = map.inverse().expect("an inverse");
            for (corner, (u, v)) in quad.iter().zip([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]) {
                let (x, y) = map.apply(u, v).expect("in front");
                assert!(close((x as f32, y as f32), *corner), "{quad:?}: {corner:?} → {x}, {y}");
                let (bu, bv) = back.apply(f64::from(corner.0), f64::from(corner.1)).expect("in front");
                assert!(close((bu as f32, bv as f32), (u as f32, v as f32)));
            }
        }
    }

    #[test]
    fn a_plain_quad_renders_the_source_as_it_is() {
        let source = noisy(37, 23);
        let quad = rect_corners(Rect::sized(0, 0, 37, 23));
        let (out, rect) = render(&source, &quad, 1.0, None);
        assert_eq!(rect, Rect::sized(0, 0, 37, 23));
        assert_eq!(out, source);
    }

    #[test]
    fn a_quarter_turn_is_the_pixels_turned() {
        let source = noisy(40, 30);
        let start = rect_corners(Rect::sized(100, 200, 40, 30));
        // The pointer goes a quarter round the centre, clockwise on screen.
        let (cx, cy) = centre(&start);
        let quad = turned(&start, (cx + 50.0, cy), (cx, cy + 50.0), false);
        assert!(close(quad[0], (135.0, 195.0)), "{quad:?}");
        let (out, rect) = render(&source, &quad, 1.0, None);
        assert_eq!(rect, Rect::sized(105, 195, 30, 40), "turned about the centre");
        let expected = imageops::rotate90(&source);
        for (a, b) in out.pixels().zip(expected.pixels()) {
            assert!(a.0.iter().zip(b.0).all(|(a, b)| a.abs_diff(b) <= 1), "{a:?} {b:?}");
        }
    }

    #[test]
    fn shift_snaps_the_top_edge_to_fifteen_degrees() {
        let start = rect_corners(Rect::sized(0, 0, 200, 100));
        let (cx, cy) = centre(&start);
        let edge = |q: &Quad| (q[1].1 - q[0].1).atan2(q[1].0 - q[0].0).to_degrees();
        for degrees in [3.0f32, 9.0, 22.0, 40.0, -50.0, 170.0] {
            let to = (cx + 80.0 * degrees.to_radians().cos(), cy + 80.0 * degrees.to_radians().sin());
            let free = turned(&start, (cx + 80.0, cy), to, false);
            assert!((edge(&free) - degrees).abs() < 1e-2, "{degrees}: {}", edge(&free));
            let snapped = turned(&start, (cx + 80.0, cy), to, true);
            let angle = edge(&snapped);
            assert!(((angle / 15.0).round() * 15.0 - angle).abs() < 1e-2, "{degrees} snapped to {angle}");
            assert!((angle - degrees).abs() <= 7.5 + 1e-2);
            assert!(close(centre(&snapped), (cx, cy)), "about the centre");
        }
        // A turned quad snaps back straight.
        let tilted = turned(&start, (cx + 80.0, cy), (cx + 80.0, cy + 9.0), false);
        let straight = turned(&tilted, (cx + 80.0, cy), (cx + 80.0, cy - 2.0), true);
        assert!(edge(&straight).abs() < 1e-3, "{}", edge(&straight));
    }

    #[test]
    fn a_corner_moves_alone_and_skew_keeps_it_on_an_edge() {
        let start = rect_corners(Rect::sized(0, 0, 200, 100));
        for corner in 0..4 {
            let quad = distorted(&start, corner, 13.0, -7.0, false).expect("convex");
            for i in 0..4 {
                let expected = if i == corner { (start[i].0 + 13.0, start[i].1 - 7.0) } else { start[i] };
                assert!(close(quad[i], expected), "{corner}: {quad:?}");
            }
        }
        // Mostly across: along the top edge; mostly down: along the side.
        let skew = distorted(&start, 1, 30.0, 4.0, true).expect("convex");
        assert!(close(skew[1], (230.0, 0.0)), "{skew:?}");
        let skew = distorted(&start, 2, -3.0, 25.0, true).expect("convex");
        assert!(close(skew[2], (200.0, 125.0)), "{skew:?}");
        // Folding over is refused.
        assert!(distorted(&start, 0, 300.0, 150.0, false).is_none());
        assert!(distorted(&start, 0, 200.0, 100.0, false).is_none());
    }

    #[test]
    fn a_distorted_render_lands_each_corner_where_it_was_dragged() {
        let source = RgbaImage::from_fn(60, 40, |x, y| match (x < 30, y < 20) {
            (true, true) => Rgba([255, 0, 0, 255]),
            (false, true) => Rgba([0, 255, 0, 255]),
            (false, false) => Rgba([0, 0, 255, 255]),
            (true, false) => Rgba([255, 255, 0, 255]),
        });
        let quad: Quad = [(10.0, 5.0), (90.0, 0.0), (70.0, 60.0), (0.0, 45.0)];
        let (out, rect) = render(&source, &quad, 1.0, None);
        assert_eq!(rect, Rect::sized(0, 0, 90, 60));
        // Just inside each corner, the colour of the source's own.
        let inside = |(x, y): (f32, f32)| {
            let (cx, cy) = centre(&quad);
            let (px, py) = (x + (cx - x) * 0.08, y + (cy - y) * 0.08);
            out.get_pixel(px as u32, py as u32).0
        };
        assert_eq!(inside(quad[0]), [255, 0, 0, 255]);
        assert_eq!(inside(quad[1]), [0, 255, 0, 255]);
        assert_eq!(inside(quad[2]), [0, 0, 255, 255]);
        assert_eq!(inside(quad[3]), [255, 255, 0, 255]);
        // Outside the quad, clear.
        assert_eq!(out.get_pixel(1, 1).0[3], 0);
        assert_eq!(out.get_pixel(88, 58).0[3], 0);
    }

    #[test]
    fn a_window_draws_only_itself_and_a_preview_has_the_shape() {
        let source = noisy(80, 50);
        let quad: Quad = [(3.0, 9.0), (120.0, 0.0), (100.0, 70.0), (0.0, 60.0)];
        let (whole, rect) = render(&source, &quad, 1.0, None);
        let (part, _) = render(&source, &quad, 1.0, Some([10, 5, 40, 30]));
        for (x, y, p) in part.enumerate_pixels() {
            let inside = (10..40).contains(&x) && (5..30).contains(&y);
            assert_eq!(p, if inside { whole.get_pixel(x, y) } else { &Rgba([0; 4]) }, "{x}, {y}");
        }
        let (preview, same) = render(&source, &quad, 0.5, None);
        assert_eq!(same, rect, "it stands for the same rectangle");
        assert_eq!(rect, Rect::sized(0, 0, 120, 70));
        assert_eq!(preview.dimensions(), (60, 35));
    }

    #[test]
    fn a_flipped_pose_mirrors_its_corners() {
        let pose = Pose { source: noisy(4, 4), mask: None, corners: [(1.0, 0.0), (9.0, 2.0), (8.0, 10.0), (0.0, 7.0)] };
        let flipped = pose.clone().flipped(Flip { across: true, down: false }, (9, 10));
        assert_eq!(flipped.corners, [(8.0, 0.0), (0.0, 2.0), (1.0, 10.0), (9.0, 7.0)]);
        let both = pose.flipped(Flip { across: true, down: true }, (9, 10));
        assert_eq!(both.corners[0], (8.0, 10.0));
        assert!(Pose::new(noisy(5, 3), None).is_plain());
    }

    #[test]
    fn turning_is_outside_a_corner_and_nowhere_else() {
        let quad = rect_corners(Rect::sized(0, 0, 100, 50));
        assert!(turns_at(&quad, -10.0, -10.0, 40.0));
        assert!(turns_at(&quad, 120.0, 60.0, 40.0));
        assert!(!turns_at(&quad, 5.0, 5.0, 40.0), "inside");
        assert!(!turns_at(&quad, 50.0, -10.0, 40.0), "beside an edge's middle");
        assert!(!turns_at(&quad, -60.0, -60.0, 40.0), "too far");
        assert_eq!(corner_at(&quad, 98.0, 3.0, 14.0), Some(1));
    }
}
