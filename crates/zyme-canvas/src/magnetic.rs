//! The magnetic lasso ([84]): Lasso's third way of tracing, whose outline
//! snaps to the strongest edge near the pointer as it's moved, for clean
//! cutouts of hard-edged shapes. It's a live wire (intelligent scissors):
//! between one anchor and the pointer the outline is the cheapest path
//! over the current layer, where crossing a strong edge's pixels is cheap
//! and anything else is dear, so the path runs along the edges.
//!
//! - **Edges** (`Edges`): the current layer as the region tools read it
//!   (`region::Sample`: through its mask, premultiplied), its gradient
//!   taken once at the first click on the pixels' corners, not their
//!   centres: each corner's 2 × 2 difference per channel, the strongest
//!   channel's magnitude, scaled so a hard step from 0 to 255 is 255. On
//!   the corners a hard step's edge is one line, exactly between its
//!   pixels, so the path runs along it and the fill selects whole pixels
//!   on its side, none half.
//! - **Contrast** (`Magnet::contrast`, a percentage as Photoshop's): an
//!   edge weaker than it counts as none, so grain and JPEG blocks don't
//!   pull the path.
//! - **Cost**: entering a pixel costs `8 + 96 · (1 − e)`, with `e` its edge
//!   strength (0–1) past the contrast, times 1 straight or √2 diagonally:
//!   following a hard edge is 13 times cheaper than open ground, so the
//!   path takes a detour of up to that much to stay on one, and on a flat
//!   ground it's a straight line.
//! - **Width** (`Magnet::width`, screen pixels): the pointer is snapped to
//!   the strongest edge within it (the nearest of equals), so the hand
//!   only has to pass near the edge.
//! - **Anchors**: the first click is one; as the pointer gets more than
//!   `SPACING` screen pixels from the last anchor, one drops automatically
//!   (at that distance toward the pointer, snapped), and the path to it is
//!   fixed. A click drops one by hand, Backspace takes the last off, a
//!   click on the start or Enter closes, Esc cancels (the canvas's).
//! - **Windowing**: the search from an anchor is a Dijkstra over a square
//!   round it that reaches as far as the pointer can get before the next
//!   anchor drops plus the width (`Tree`). It's grown once per anchor, and
//!   every pointer move after is a walk back along it, so a move costs
//!   the path's length. The spacing is screen pixels (at most `MAX_SPACING`
//!   canvas pixels) and the width at most `MAX_WIDTH` canvas pixels, so a
//!   window is at most about 390 pixels a side at any zoom.
//!
//! The finished outline is filled and finished as the other lassos'
//! (`outline`), so it's an ordinary [81] selection with the usual
//! modifiers.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::Arc;

use crate::region::Sample;

/// The width Lasso opens at, in screen pixels: Photoshop's 10.
pub(crate) const WIDTH: f32 = 10.0;

/// The contrast Lasso opens at, a percentage: Photoshop's 10%.
pub(crate) const CONTRAST: u8 = 10;

/// How far the pointer gets from the last anchor before one drops on its
/// own, in screen pixels: a few anchors along a hand's span, so a wrong
/// turn costs little to Backspace off.
pub(crate) const SPACING: f32 = 40.0;

/// The spacing's and the width's limits in canvas pixels, so a window
/// stays small at a low zoom.
const MAX_SPACING: f32 = 128.0;
const MAX_WIDTH: f32 = 64.0;

/// A pixel on open ground costs this much more than one on the hardest
/// edge, less one (`cost`).
const OPEN: u32 = 96;
const ON_EDGE: u32 = 8;

/// The magnetic lasso's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Magnet {
    /// How far from the pointer an edge pulls it, in screen pixels.
    pub width: f32,
    /// The weakest edge that counts, as a percentage of the hardest.
    pub contrast: u8,
}

impl Default for Magnet {
    fn default() -> Magnet {
        Magnet { width: WIDTH, contrast: CONTRAST }
    }
}

impl Magnet {
    /// The contrast as an edge strength, 0–255.
    fn threshold(self) -> u8 {
        ((u32::from(self.contrast.min(100)) * 255 + 50) / 100) as u8
    }
}

/// How strong an edge each pixel corner of the canvas is on the layer,
/// 0–255: a lattice one wider and taller than the canvas.
#[derive(Clone, PartialEq)]
pub(crate) struct Edges {
    width: usize,
    height: usize,
    strength: Vec<u8>,
}

impl std::fmt::Debug for Edges {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Edges({} × {})", self.width, self.height)
    }
}

impl Edges {
    /// The layer's edges on its pixels' corners: at each, the four pixels
    /// round it (held to the canvas) differenced across and down per
    /// channel, the strongest channel's magnitude halved (a hard 0 to 255
    /// step is 255), clamped.
    pub(crate) fn of(sample: &Sample) -> Edges {
        let (columns, rows) = sample.dimensions();
        let (width, height) = (columns + 1, rows + 1);
        let pixels = sample.pixels();
        let mut strength = vec![0u8; width * height];
        if columns == 0 || rows == 0 {
            return Edges { width, height, strength };
        }
        for y in 0..height {
            let (up, down) = (y.saturating_sub(1).min(rows - 1) * columns, y.min(rows - 1) * columns);
            for x in 0..width {
                let (l, r) = (x.saturating_sub(1).min(columns - 1), x.min(columns - 1));
                let (a, b, c, d) = (pixels[up + l], pixels[up + r], pixels[down + l], pixels[down + r]);
                let mut most = 0i32;
                for k in 0..4 {
                    let (a, b, c, d) = (i32::from(a[k]), i32::from(b[k]), i32::from(c[k]), i32::from(d[k]));
                    let (gx, gy) = (b + d - a - c, c + d - a - b);
                    most = most.max(gx * gx + gy * gy);
                }
                if most > 0 {
                    strength[y * width + x] = ((most as f32).sqrt() / 2.0).min(255.0) as u8;
                }
            }
        }
        Edges { width, height, strength }
    }

    /// The edge strength at corner (`x`, `y`), which must be on the lattice.
    fn at(&self, x: i32, y: i32) -> u8 {
        self.strength[y as usize * self.width + x as usize]
    }

    /// The corner nearest (`x`, `y`) on the canvas.
    fn clamp(&self, x: f32, y: f32) -> (i32, i32) {
        let x = (x.round() as i32).clamp(0, self.width as i32 - 1);
        let y = (y.round() as i32).clamp(0, self.height as i32 - 1);
        (x, y)
    }

    /// The strongest edge corner within `radius` canvas pixels of `at` and
    /// inside `window` (x0, y0, x1, y1, exclusive), the nearest of equals;
    /// `at` itself (held to the window) when none reaches `threshold`.
    fn snap(&self, at: (f32, f32), radius: f32, threshold: u8, window: (i32, i32, i32, i32)) -> (i32, i32) {
        let (x0, y0, x1, y1) = window;
        let (cx, cy) = self.clamp(at.0, at.1);
        let held = (cx.clamp(x0, x1 - 1), cy.clamp(y0, y1 - 1));
        let reach = radius.max(0.0).ceil() as i32;
        let mut best: Option<(u8, f32, (i32, i32))> = None;
        for y in (cy - reach).max(y0)..(cy + reach + 1).min(y1) {
            for x in (cx - reach).max(x0)..(cx + reach + 1).min(x1) {
                let far = (x as f32 - at.0).hypot(y as f32 - at.1);
                let strength = self.at(x, y);
                if far > radius + 0.5 || strength < threshold.max(1) {
                    continue;
                }
                let better = best.is_none_or(|(s, f, _)| strength > s || (strength == s && far < f));
                if better {
                    best = Some((strength, far, (x, y)));
                }
            }
        }
        best.map_or(held, |(_, _, at)| at)
    }

    /// What entering (`x`, `y`) costs, as `threshold` counts edges.
    fn cost(&self, x: i32, y: i32, threshold: u8) -> u32 {
        let strength = self.at(x, y);
        let edge = if strength >= threshold { u32::from(strength) } else { 0 };
        ON_EDGE + (255 - edge) * OPEN / 255
    }
}

/// The cheapest paths from one anchor to every corner of a window round it.
#[derive(Debug, Clone, PartialEq)]
struct Tree {
    root: (i32, i32),
    threshold: u8,
    /// The window on the canvas: x0, y0, x1, y1, exclusive.
    window: (i32, i32, i32, i32),
    /// Each window pixel's step back toward the root (its index in the
    /// window), `u32::MAX` at the root.
    back: Vec<u32>,
}

impl Tree {
    /// A Dijkstra from `root` over the square `radius` round it, held to
    /// the canvas.
    fn grow(edges: &Edges, root: (i32, i32), radius: i32, threshold: u8) -> Tree {
        let x0 = (root.0 - radius).max(0);
        let y0 = (root.1 - radius).max(0);
        let x1 = (root.0 + radius + 1).min(edges.width as i32);
        let y1 = (root.1 + radius + 1).min(edges.height as i32);
        let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let cost: Vec<u32> =
            (0..w * h).map(|i| edges.cost(x0 + (i % w) as i32, y0 + (i / w) as i32, threshold)).collect();
        let mut best = vec![u32::MAX; w * h];
        let mut back = vec![u32::MAX; w * h];
        let start = (root.1 - y0) as usize * w + (root.0 - x0) as usize;
        best[start] = 0;
        let mut queue = BinaryHeap::new();
        queue.push(Reverse((0u32, start as u32)));
        while let Some(Reverse((spent, i))) = queue.pop() {
            let i = i as usize;
            if spent > best[i] {
                continue;
            }
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let n = ny as usize * w + nx as usize;
                let step = if dx != 0 && dy != 0 { 14 } else { 10 };
                let next = spent + cost[n] * step;
                if next < best[n] {
                    best[n] = next;
                    back[n] = i as u32;
                    queue.push(Reverse((next, n as u32)));
                }
            }
        }
        Tree { root, threshold, window: (x0, y0, x1, y1), back }
    }

    fn holds(&self, (x, y): (i32, i32)) -> bool {
        let (x0, y0, x1, y1) = self.window;
        x >= x0 && y >= y0 && x < x1 && y < y1
    }

    /// The path from the root to `to` (in the window), both ends included.
    fn path(&self, to: (i32, i32)) -> Vec<(i32, i32)> {
        let (x0, y0, x1, _) = self.window;
        let w = (x1 - x0) as usize;
        let mut i = (to.1 - y0) as usize * w + (to.0 - x0) as usize;
        let mut path = vec![to];
        while let Some(&back) = self.back.get(i)
            && back != u32::MAX
        {
            i = back as usize;
            path.push((x0 + (i % w) as i32, y0 + (i / w) as i32));
        }
        path.reverse();
        path
    }
}

/// A magnetic outline being traced.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Magnetic {
    edges: Arc<Edges>,
    /// The fixed path, corner by corner, from the start through every
    /// anchor.
    path: Vec<(i32, i32)>,
    /// Where each anchor is in `path`; the first is the start.
    anchors: Vec<usize>,
    /// The live wire from the last anchor to the pointer, both included.
    live: Vec<(i32, i32)>,
    /// The search from the last anchor, kept while the pointer stays in it.
    tree: Option<Tree>,
    /// The pointer, last seen.
    pointer: (f32, f32),
    /// How far (canvas pixels) the pointer may be from the last anchor
    /// before one drops, past the spacing: after a Backspace, the pointer
    /// may be far from the anchor it went back to, and it shouldn't drop
    /// anchors straight back to it.
    slack: f32,
}

/// Corner `p` on the canvas.
fn corner((x, y): (i32, i32)) -> (f32, f32) {
    (x as f32, y as f32)
}

impl Magnetic {
    /// The first click, at `at` on the canvas, snapped to the strongest
    /// edge within the width; `scale` is canvas pixels per screen pixel.
    pub(crate) fn new(edges: Arc<Edges>, at: (f32, f32), scale: f32, magnet: Magnet) -> Magnetic {
        let window = (0, 0, edges.width as i32, edges.height as i32);
        let start = edges.snap(at, width(scale, magnet), magnet.threshold(), window);
        Magnetic { edges, path: vec![start], anchors: vec![0], live: vec![start], tree: None, pointer: at, slack: 0.0 }
    }

    fn last(&self) -> (i32, i32) {
        self.path.last().copied().unwrap_or_default()
    }

    /// The search from the last anchor, grown to reach `radius` if the one
    /// kept doesn't hold `to`.
    fn tree(&mut self, to: (i32, i32), radius: f32, threshold: u8) -> &Tree {
        let root = self.last();
        let kept = self.tree.take().filter(|tree| tree.root == root && tree.threshold == threshold && tree.holds(to));
        self.tree.insert(kept.unwrap_or_else(|| Tree::grow(&self.edges, root, radius.ceil() as i32 + 2, threshold)))
    }

    /// The live wire to the strongest edge near `at`, the search reaching
    /// `limit` canvas pixels past the anchor.
    fn wire(&mut self, at: (f32, f32), limit: f32, width: f32, threshold: u8) -> Vec<(i32, i32)> {
        let (cx, cy) = self.edges.clamp(at.0, at.1);
        let window = self.tree((cx, cy), limit + width, threshold).window;
        let to = self.edges.snap(at, width, threshold, window);
        self.tree.as_ref().map_or_else(|| vec![to], |tree| tree.path(to))
    }

    /// Fixes `wire` (from the last anchor) onto the path and anchors its
    /// end; false if it goes nowhere.
    fn anchor(&mut self, wire: &[(i32, i32)]) -> bool {
        if wire.len() < 2 {
            return false;
        }
        self.path.extend_from_slice(&wire[1..]);
        self.anchors.push(self.path.len() - 1);
        self.tree = None;
        self.slack = 0.0;
        self.live = vec![self.last()];
        true
    }

    /// The pointer is at `at`: the live wire runs to the strongest edge
    /// near it, and anchors drop each spacing toward it while it's
    /// farther than that from the last.
    pub(crate) fn follow(&mut self, at: (f32, f32), scale: f32, magnet: Magnet) {
        self.pointer = at;
        let (spacing, width, threshold) = (spacing(scale), width(scale, magnet), magnet.threshold());
        // At most this many anchors at once, however far the pointer jumped.
        for _ in 0..256 {
            let anchor = corner(self.last());
            let far = (at.0 - anchor.0).hypot(at.1 - anchor.1);
            let limit = spacing.max(self.slack);
            if far <= limit {
                self.slack = self.slack.min(far);
                self.live = self.wire(at, limit, width, threshold);
                return;
            }
            // One spacing toward the pointer, pulled no further than half
            // a spacing so each anchor gets on.
            let t = spacing / far;
            let toward = (anchor.0 + (at.0 - anchor.0) * t, anchor.1 + (at.1 - anchor.1) * t);
            let wire = self.wire(toward, spacing, width.min(spacing / 2.0), threshold);
            if !self.anchor(&wire) {
                break;
            }
        }
        let anchor = self.last();
        self.live = vec![anchor, self.edges.clamp(at.0, at.1)];
    }

    /// A click at `at`: on the start (within `reach` canvas pixels) of an
    /// outline that's gone further than that from it, it closes (true);
    /// anywhere else it anchors the live wire's end there.
    pub(crate) fn click(&mut self, at: (f32, f32), reach: f32, scale: f32, magnet: Magnet) -> bool {
        let start = corner(self.path[0]);
        let near = |p: (f32, f32)| (p.0 - start.0).hypot(p.1 - start.1) <= reach;
        let gone = self.path.iter().chain(&self.live).any(|&p| !near(corner(p)));
        if near(at) && gone {
            self.seal(scale, magnet);
            return true;
        }
        self.follow(at, scale, magnet);
        let wire = std::mem::take(&mut self.live);
        if !self.anchor(&wire) {
            self.live = wire;
        }
        false
    }

    /// Closes it: the live wire is fixed, and a wire runs on back to the
    /// start if the last anchor's search reaches it (otherwise the fill's
    /// straight line closes it).
    pub(crate) fn seal(&mut self, scale: f32, magnet: Magnet) {
        let wire = std::mem::take(&mut self.live);
        self.anchor(&wire);
        let start = self.path[0];
        let last = self.last();
        if last != start && self.path.len() > 2 {
            let reach = (start.0 - last.0).abs().max((start.1 - last.1).abs()) as f32;
            if reach <= spacing(scale) + width(scale, magnet) {
                let threshold = magnet.threshold();
                let back = self.tree(start, reach, threshold).path(start);
                // The path's last pixel is the start itself: the fill closes it.
                self.path.extend(back.iter().skip(1).take(back.len().saturating_sub(2)));
            }
        }
        self.live.clear();
        self.tree = None;
    }

    /// Backspace: the last anchor comes off, with the path to it, and the
    /// live wire runs from the one before to the pointer. False with only
    /// the start left.
    pub(crate) fn unanchor(&mut self, scale: f32, magnet: Magnet) -> bool {
        if self.anchors.len() < 2 {
            return false;
        }
        self.anchors.pop();
        let keep = self.anchors.last().map_or(1, |&i| i + 1);
        self.path.truncate(keep);
        self.tree = None;
        let anchor = corner(self.last());
        let pointer = self.pointer;
        self.slack = (pointer.0 - anchor.0).hypot(pointer.1 - anchor.1).min(MAX_SPACING * 2.0);
        self.follow(pointer, scale, magnet);
        true
    }

    /// How many anchors there are, the start among them.
    #[cfg(test)]
    pub(crate) fn anchors(&self) -> usize {
        self.anchors.len()
    }

    /// The outline so far, on the pixels' corners: the fixed path and the
    /// live wire.
    pub(crate) fn points(&self) -> Vec<(f32, f32)> {
        self.path.iter().chain(self.live.iter().skip(1)).copied().map(corner).collect()
    }
}

/// The spacing in canvas pixels at `scale` canvas pixels per screen pixel.
fn spacing(scale: f32) -> f32 {
    (SPACING * scale).clamp(2.0, MAX_SPACING)
}

/// The width in canvas pixels.
fn width(scale: f32, magnet: Magnet) -> f32 {
    (magnet.width.max(0.0) * scale).min(MAX_WIDTH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outline::fill;
    use image::RgbaImage;

    /// A canvas `size` big, light, with a dark square from `from` to `to`.
    fn square(size: (u32, u32), from: (u32, u32), to: (u32, u32)) -> Arc<Edges> {
        let mut pixels = RgbaImage::from_pixel(size.0, size.1, image::Rgba([230, 220, 210, 255]));
        for y in from.1..to.1 {
            for x in from.0..to.0 {
                pixels.put_pixel(x, y, image::Rgba([40, 50, 60, 255]));
            }
        }
        Arc::new(Edges::of(&Sample::of(&pixels, (0, 0), None, size)))
    }

    /// The pixels a mask and the true square disagree on.
    fn wrong(mask: &image::GrayImage, from: (u32, u32), to: (u32, u32)) -> usize {
        mask.enumerate_pixels()
            .filter(|&(x, y, m)| {
                let inside = x >= from.0 && x < to.0 && y >= from.1 && y < to.1;
                (m[0] >= 128) != inside
            })
            .count()
    }

    /// A wobbly trace `off` pixels outside then inside a square's edge,
    /// a point every few pixels, at zoom 1.
    fn rough(from: (f32, f32), to: (f32, f32), off: f32) -> Vec<(f32, f32)> {
        let corners = [(from.0, from.1), (to.0, from.1), (to.0, to.1), (from.0, to.1), (from.0, from.1)];
        let mut points = Vec::new();
        for (side, pair) in corners.windows(2).enumerate() {
            let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
            let steps = ((bx - ax).abs() + (by - ay).abs()) as usize / 3;
            // Outward from the side.
            let (nx, ny) = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)][side];
            for i in 0..steps {
                let t = i as f32 / steps as f32;
                let wobble = off * (t * 17.0 + side as f32).sin();
                points.push((ax + (bx - ax) * t + nx * wobble, ay + (by - ay) * t + ny * wobble));
            }
        }
        points
    }

    #[test]
    fn a_hard_step_is_the_strongest_edge() {
        let edges = square((40, 40), (10, 10), (30, 30));
        assert_eq!(edges.at(20, 20), 0, "flat inside");
        assert_eq!(edges.at(2, 2), 0, "flat outside");
        // The largest channel's step: 230 down to 40.
        assert_eq!(edges.at(10, 20), 190, "on the step, between its pixels");
        assert_eq!((edges.at(9, 20), edges.at(11, 20)), (0, 0), "one line");
        assert_eq!(edges.at(30, 20), 190, "the far side");
    }

    #[test]
    fn the_pointer_snaps_to_the_edge_within_the_width() {
        let edges = square((80, 80), (20, 20), (60, 60));
        let window = (0, 0, 80, 80);
        let threshold = Magnet::default().threshold();
        assert_eq!(edges.snap((14.0, 40.0), 10.0, threshold, window), (20, 40));
        assert_eq!(edges.snap((5.0, 40.0), 10.0, threshold, window), (5, 40), "out of reach: where it is");
    }

    /// The test the issue asks for: a rough trace round a hard-edged square,
    /// up to 6 px off its edge either way, closes onto the edge.
    #[test]
    fn a_rough_trace_closes_onto_the_edge() {
        let (size, from, to) = ((240, 200), (50, 40), (190, 160));
        let edges = square(size, from, to);
        let magnet = Magnet::default();
        let trace = rough((50.0, 40.0), (190.0, 160.0), 6.0);
        let mut magnetic = Magnetic::new(Arc::clone(&edges), trace[0], 1.0, magnet);
        for &at in &trace[1..] {
            magnetic.follow(at, 1.0, magnet);
        }
        assert!(magnetic.anchors() > 8, "anchors dropped on their own: {}", magnetic.anchors());
        assert!(magnetic.click((51.0, 41.0), 14.0, 1.0, magnet), "a click on the start closes");
        let mask = fill(size, &magnetic.points(), false);
        // The path runs on the step, between its pixels: at most a corner
        // pixel's cut (2 of the 520 along its edge, measured).
        let off = wrong(&mask, from, to);
        assert!(off <= 8, "{off} wrong pixels");
        // The same trace dragged straight (a freehand) is far off.
        let freehand = wrong(&fill(size, &trace, false), from, to);
        assert!(freehand > 3 * off, "{freehand} freehand vs {off}");
    }

    /// Backspace takes the last anchor and its path off; a click drops one
    /// by hand; the start alone can't be taken off.
    #[test]
    fn backspace_takes_the_last_anchor_off() {
        let edges = square((200, 200), (40, 40), (160, 160));
        let magnet = Magnet::default();
        let mut magnetic = Magnetic::new(Arc::clone(&edges), (40.0, 38.0), 1.0, magnet);
        assert!(!magnetic.unanchor(1.0, magnet), "only the start");
        magnetic.follow((70.0, 37.0), 1.0, magnet);
        assert_eq!(magnetic.anchors(), 1, "within the spacing");
        assert!(!magnetic.click((70.0, 37.0), 14.0, 1.0, magnet));
        assert_eq!(magnetic.anchors(), 2, "a click anchors");
        let one = magnetic.points();
        assert!(one.iter().all(|&(_, y)| (39.0..=41.0).contains(&y)), "along the top edge: {one:?}");
        magnetic.follow((140.0, 43.0), 1.0, magnet);
        assert!(magnetic.anchors() >= 3, "dropped on the way");
        let before = magnetic.anchors();
        assert!(magnetic.unanchor(1.0, magnet));
        assert_eq!(magnetic.anchors(), before - 1);
        // The live wire still runs to the pointer, from the anchor before.
        assert!(magnetic.points().last().is_some_and(|&(x, _)| (x - 140.0).abs() <= 3.0));
        assert_eq!(magnetic.anchors(), before - 1, "no anchor drops back straight away");
    }

    /// A jump far across the canvas drops anchors along the way, each
    /// window small.
    #[test]
    fn a_jump_drops_anchors_on_the_way() {
        let edges = square((400, 300), (20, 20), (380, 280));
        let magnet = Magnet::default();
        let mut magnetic = Magnetic::new(Arc::clone(&edges), (20.0, 18.0), 1.0, magnet);
        magnetic.follow((375.0, 23.0), 1.0, magnet);
        assert!(magnetic.anchors() >= 8, "{}", magnetic.anchors());
        assert!(magnetic.points().iter().all(|&(_, y)| (19.0..=21.0).contains(&y)), "along the edge");
    }

    /// What it costs on a 1600 × 2000 layer: the edges at the first click,
    /// a window grown at the zoom that fits it (about 0.38), and a move.
    /// `cargo test --release -p zyme-canvas -- --ignored --nocapture magnetic_timing`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn magnetic_timing() {
        let ms = |start: std::time::Instant| start.elapsed().as_secs_f64() * 1000.0;
        let pixels = RgbaImage::from_fn(1600, 2000, |x, y| {
            let inside = (x as f32 - 800.0).hypot(y as f32 - 1000.0) < 600.0;
            let grain = ((x * 7 + y * 13) % 11) as u8;
            if inside { image::Rgba([60 + grain, 70, 80, 255]) } else { image::Rgba([220, 210 + grain, 200, 255]) }
        });
        let start = std::time::Instant::now();
        let sample = Sample::of(&pixels, (0, 0), None, (1600, 2000));
        let edges = Arc::new(Edges::of(&sample));
        eprintln!("sample and edges: {:.1} ms", ms(start));
        let scale = 1.0 / 0.38;
        let magnet = Magnet::default();
        let start = std::time::Instant::now();
        let mut magnetic = Magnetic::new(Arc::clone(&edges), (200.0, 1000.0), scale, magnet);
        magnetic.follow((205.0, 990.0), scale, magnet);
        eprintln!("first move (a window grown): {:.1} ms", ms(start));
        let start = std::time::Instant::now();
        magnetic.follow((207.0, 980.0), scale, magnet);
        eprintln!("a move in the window: {:.2} ms", ms(start));
        let start = std::time::Instant::now();
        let mut anchors = 0;
        for i in 0..200 {
            let angle = std::f32::consts::PI - i as f32 * 0.005;
            magnetic.follow((800.0 + 603.0 * angle.cos(), 1000.0 - 603.0 * angle.sin()), scale, magnet);
            anchors = magnetic.anchors();
        }
        eprintln!("200 moves along an arc, {anchors} anchors: {:.1} ms", ms(start));
    }
}
