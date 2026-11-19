//! The lens (`world.js`'s vertex shader) and what goes through it: which
//! cells of which tiles are in view, the rectangle each covers in the
//! window, and which one is under the pointer (`scene.js`'s picker). No GPU
//! here; `cells.wgsl` does [`View::unproject`]'s arithmetic again for every
//! pixel, and the picker asks of the pointer what the shader asks of a
//! pixel, so what's picked is what's drawn.
//!
//! The source puts each vertex at depth `D + bow · D · (r² / maxR²) · 0.5`
//! in front of a 45° camera, `D` being the distance at which one unit is one
//! pixel. Dividing by depth, `D` cancels: a point `c` pixels from the
//! window's centre lands at `c / k`, with `k = 1 + bow · 0.5 · r² / maxR²`.
//! So no camera is kept, only `k`.
//!
//! The source bends its mesh's vertices and lets the GPU draw straight
//! between them. Here the lens is run backwards for each pixel instead:
//! which plane point lands on it. With `beta = bow · 0.5 / maxR²` and the
//! pixel `s` from the centre, `k` is the root of `beta s² k² − k + 1 = 0`
//! nearer 1, `2 / (1 + √(1 − 4 beta s²))`, and the plane point is `s k`. So a
//! cell that reaches past the eye (a strong bulge) is simply never asked
//! for, a lens that shrinks shows the plane once and not its fold, and
//! nothing is stretched between two vertices on either side of either.

use crate::tile::{self, Cell, Point, Tile};

/// The lens as the source has it: a bowl seen from inside.
pub const BOW: f32 = -0.87;
/// A plane point this near the eye (`k` at or under it) has no place in the
/// window: its projection runs off to infinity.
#[cfg(test)]
const NEAR: f32 = 0.1;
/// How far past a cell's outline its rectangle reaches, in pixels: room for
/// the antialiased edge and for the outline's bow between two of its points.
const PAD: f32 = 3.0;

/// The window, where the endless plane sits under it, and the lens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The window, in pixels.
    pub width: f32,
    pub height: f32,
    /// Where tile (0, 0)'s corner is from the window's corner, in tile
    /// units. Kept in `f64` so a long drag loses nothing.
    pub pan: [f64; 2],
    /// Lens strength: 0 is flat, negative bulges toward the eye, positive
    /// shrinks away from it.
    pub bow: f32,
}

/// One cell of one tile, in view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance {
    pub tx: i32,
    pub ty: i32,
    pub cell: u32,
    /// The tile's corner from the window's corner, in tile units: the tile's
    /// place plus the pan, added in `f64` and small once added.
    pub offset: Point,
}

impl View {
    /// Pixels per tile unit: one tile is as tall as the window.
    pub fn scale(&self) -> f32 {
        self.height.max(1.0) / tile::HEIGHT
    }

    /// The view at its start: tile (0, 0) centred.
    pub fn centred(width: f32, height: f32, bow: f32) -> Self {
        let mut view = View { width, height, pan: [0.0; 2], bow };
        let scale = f64::from(view.scale());
        view.pan = [
            (f64::from(width) / scale - f64::from(tile::WIDTH)) / 2.0,
            (f64::from(height) / scale - f64::from(tile::HEIGHT)) / 2.0,
        ];
        view
    }

    /// Moves the plane by a drag of (`dx`, `dy`) pixels.
    pub fn drag(&mut self, dx: f64, dy: f64) {
        let scale = f64::from(self.scale());
        self.pan[0] += dx / scale;
        self.pan[1] += dy / scale;
    }

    /// Where tile (`tx`, `ty`)'s corner is from the window's corner.
    pub fn offset(&self, tx: i32, ty: i32) -> Point {
        [
            (f64::from(tx) * f64::from(tile::WIDTH) + self.pan[0]) as f32,
            (f64::from(ty) * f64::from(tile::HEIGHT) + self.pan[1]) as f32,
        ]
    }

    fn half(&self) -> [f32; 2] {
        [self.width / 2.0, self.height / 2.0]
    }

    /// The lens's `k` is `1 + beta · r²`, `r` in pixels from the centre.
    fn beta(&self) -> f32 {
        let half = self.half();
        self.bow * 0.5 / (half[0] * half[0] + half[1] * half[1])
    }

    /// The lens forwards, as the source runs it: where the point `local` of a
    /// tile at `offset` lands in the window, in pixels from its top-left
    /// corner. `None` for one that isn't shown: too near the eye, or (under
    /// a lens that shrinks) past where the plane turns edge-on and would
    /// fold back over itself. Nothing is drawn or picked this way round any
    /// more; the tests hold [`View::unproject`] to it.
    #[cfg(test)]
    pub fn project(&self, local: Point, offset: Point) -> Option<Point> {
        let (scale, half) = (self.scale(), self.half());
        let c = [(local[0] + offset[0]) * scale - half[0], (local[1] + offset[1]) * scale - half[1]];
        let k = 1.0 + self.beta() * (c[0] * c[0] + c[1] * c[1]);
        (k > NEAR && k < 2.0).then(|| [half[0] + c[0] / k, half[1] + c[1] / k])
    }

    /// The lens backwards, as the shader runs it for a pixel: the plane
    /// point shown at the window point (`x`, `y`), in tile units from the
    /// window's corner. `None` outside the disc a lens that shrinks by more
    /// than half brings the whole plane into.
    pub fn unproject(&self, x: f32, y: f32) -> Option<Point> {
        let (scale, half) = (self.scale(), self.half());
        let s = [x - half[0], y - half[1]];
        let root = 1.0 - 4.0 * self.beta() * (s[0] * s[0] + s[1] * s[1]);
        if root < 0.0 {
            return None;
        }
        let k = 2.0 / (1.0 + root.sqrt());
        Some([(s[0] * k + half[0]) / scale, (s[1] * k + half[1]) / scale])
    }

    /// How much of the plane the window shows, in pixels from its centre:
    /// how far across and down, and how far in any direction.
    fn sight(&self) -> ([f32; 2], f32) {
        let (half, beta) = (self.half(), self.beta());
        let corner = half[0].hypot(half[1]);
        // The plane point seen `r` pixels from the centre is `r · k(r)` out.
        let k = |r: f32| 2.0 / (1.0 + (1.0 - 4.0 * beta * r * r).max(0.0).sqrt());
        if beta <= 0.0 {
            // A lens that magnifies shows less the further out: the edges'
            // middles see furthest along each axis.
            return ([half[0] * k(half[0]), half[1] * k(half[1])], corner * k(corner));
        }
        // One that shrinks shows more the further out, as far as the corner
        // or the rim of its disc, whichever is nearer.
        let edge = corner.min(0.5 / beta.sqrt());
        let radius = edge * k(edge);
        ([(half[0] * k(edge)).min(radius), (half[1] * k(edge)).min(radius)], radius)
    }

    /// Every cell in view, sorted by cell.
    pub fn instances(&self, tile: &Tile) -> Vec<Instance> {
        let scale = f64::from(self.scale());
        let (reach, _) = self.sight();
        let half = [f64::from(self.width) / scale / 2.0, f64::from(self.height) / scale / 2.0];
        let reach = [f64::from(reach[0]) / scale, f64::from(reach[1]) / scale];
        // The part of the plane in view, in tile units from the window's corner.
        let lo = [half[0] - reach[0], half[1] - reach[1]];
        let hi = [half[0] + reach[0], half[1] + reach[1]];
        let (w, h) = (f64::from(tile::WIDTH), f64::from(tile::HEIGHT));
        // A cell can hang over its tile's edge, so one more tile each way,
        // and each cell's own box decides.
        let tiles_x = ((lo[0] - self.pan[0]) / w).floor() as i32 - 1..=((hi[0] - self.pan[0]) / w).floor() as i32 + 1;
        let tiles_y = ((lo[1] - self.pan[1]) / h).floor() as i32 - 1..=((hi[1] - self.pan[1]) / h).floor() as i32 + 1;
        let mut found = Vec::new();
        for (index, cell) in tile.cells.iter().enumerate() {
            for ty in tiles_y.clone() {
                for tx in tiles_x.clone() {
                    let offset = self.offset(tx, ty);
                    let inside = (0..2).all(|axis| {
                        f64::from(cell.max[axis] + offset[axis]) >= lo[axis]
                            && f64::from(cell.min[axis] + offset[axis]) <= hi[axis]
                    });
                    if inside {
                        found.push(Instance { tx, ty, cell: index as u32, offset });
                    }
                }
            }
        }
        found
    }

    /// The rectangle that covers `cell` of a tile at `offset` in the window:
    /// its top-left and bottom-right corners, in pixels. The cell's outline
    /// goes through the lens a point at a time; a point further out than the
    /// window sees is drawn in to that distance first, which keeps the part
    /// in sight covered and the arithmetic away from the eye.
    pub fn rect(&self, cell: &Cell, offset: Point) -> [f32; 4] {
        let (scale, half, beta) = (self.scale(), self.half(), self.beta());
        let (_, radius) = self.sight();
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for point in &cell.polygon {
            let c = [(point[0] + offset[0]) * scale - half[0], (point[1] + offset[1]) * scale - half[1]];
            let r = c[0].hypot(c[1]);
            let pull = if r > radius { radius / r } else { 1.0 };
            let c = [c[0] * pull, c[1] * pull];
            let k = 1.0 + beta * (c[0] * c[0] + c[1] * c[1]);
            for axis in 0..2 {
                let at = half[axis] + c[axis] / k;
                lo[axis] = lo[axis].min(at);
                hi[axis] = hi[axis].max(at);
            }
        }
        let size = [self.width, self.height];
        let lo = [0, 1].map(|axis| (lo[axis] - PAD).clamp(0.0, size[axis]));
        let hi = [0, 1].map(|axis| (hi[axis] + PAD).clamp(lo[axis], size[axis]));
        [lo[0], lo[1], hi[0], hi[1]]
    }

    /// The instance under the window point (`x`, `y`): the one whose cell
    /// holds the plane point the lens shows there.
    pub fn pick(&self, tile: &Tile, instances: &[Instance], x: f32, y: f32) -> Option<usize> {
        let at = self.unproject(x, y)?;
        instances.iter().position(|instance| {
            let local = [at[0] - instance.offset[0], at[1] - instance.offset[1]];
            tile.cells.get(instance.cell as usize).is_some_and(|cell| cell.holds(local))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Control;
    use crate::tile::{Params, generate};

    fn tile() -> Tile {
        generate(Params { seed: 4752, count: 28, gap: 4.0, round: 0.85 })
    }

    fn close(a: Point, b: Point) -> bool {
        (a[0] - b[0]).abs() < 1e-2 && (a[1] - b[1]).abs() < 1e-2
    }

    /// The lens at its source's strength, flat, and at both ends of the
    /// panel's range.
    fn bows() -> [f32; 4] {
        let (least, most, _) = Control::Lens.range();
        [BOW, 0.0, least, most]
    }

    #[test]
    fn the_lens_is_the_sources_arithmetic() {
        let view = View { width: 1600.0, height: 900.0, pan: [0.0; 2], bow: BOW };
        assert_eq!(view.scale(), 2.0);
        // The centre stays put.
        let centre = view.project([400.0, 225.0], [0.0; 2]).expect("in front");
        assert!(close(centre, [800.0, 450.0]));
        // A point half way to the corner: r²/maxR² = 0.25, so the depth is
        // D(1 - 0.87 · 0.125) and it's pushed out by that.
        let k = 1.0 - 0.87 * 0.5 * 0.25;
        let out = view.project([600.0, 337.5], [0.0; 2]).expect("in front");
        assert!(close(out, [800.0 + 400.0 / k, 450.0 + 225.0 / k]));
        // The source's own way round: a 45° camera D away, a vertex at depth.
        let d = 450.0 / (22.5f32).to_radians().tan();
        let depth = d + BOW * d * 0.25 * 0.5;
        assert!(close(out, [800.0 + 400.0 * d / depth, 450.0 + 225.0 * d / depth]));
        // A tile's offset is added before the lens, and a flat lens is none.
        assert_eq!(view.project([200.0, 112.5], [400.0, 225.0]), view.project([600.0, 337.5], [0.0; 2]));
        let flat = View { bow: 0.0, ..view };
        assert!(close(flat.project([123.0, 45.0], [10.0, 20.0]).expect("in front"), [266.0, 130.0]));
        // Far enough out, the surface passes the eye: not projected.
        assert_eq!(view.project([2000.0, 225.0], [0.0; 2]), None);
    }

    #[test]
    fn the_lens_runs_backwards_to_where_it_came_from() {
        for bow in bows() {
            let mut view = View::centred(1920.0, 1080.0, bow);
            view.drag(250.0, -90.0);
            let (mut shown, mut dark) = (0, 0);
            for y in (0..1080).step_by(27) {
                for x in (0..1920).step_by(31) {
                    let at = [x as f32 + 0.5, y as f32 + 0.5];
                    let Some(plane) = view.unproject(at[0], at[1]) else {
                        dark += 1;
                        continue;
                    };
                    // At the very rim of a shrinking lens's disc the way
                    // forward is lost to rounding; anywhere else it's back
                    // where it started.
                    if let Some(back) = view.project(plane, [0.0; 2]) {
                        assert!((back[0] - at[0]).abs() < 0.05 && (back[1] - at[1]).abs() < 0.05, "bow {bow}: {at:?}");
                        shown += 1;
                    }
                }
            }
            // Only a lens that shrinks by more than half leaves any of the
            // window dark: the corners, outside its disc.
            assert_eq!(dark > 0, bow > 0.5, "bow {bow}: {dark} dark");
            assert!(shown > 1800 && shown + dark > 2470, "bow {bow}: {shown} shown, {dark} dark");
        }
        // The middle of the window is the middle of the plane in view.
        let view = View::centred(1600.0, 900.0, -2.0);
        assert!(close(view.unproject(800.0, 450.0).expect("in the disc"), [400.0, 225.0]));
    }

    #[test]
    fn the_picker_finds_each_cell_where_the_lens_puts_it() {
        for bow in bows() {
            let tile = tile();
            let mut view = View::centred(1280.0, 720.0, bow);
            view.drag(-3333.0, 1717.0);
            let instances = view.instances(&tile);
            let mut seen = 0;
            for (index, instance) in instances.iter().enumerate() {
                let cell = &tile.cells[instance.cell as usize];
                let Some(at) = view.project(cell.centroid, instance.offset) else { continue };
                if at[0] < 0.0 || at[1] < 0.0 || at[0] > view.width || at[1] > view.height {
                    continue;
                }
                seen += 1;
                assert_eq!(view.pick(&tile, &instances, at[0], at[1]), Some(index), "bow {bow}");
            }
            assert!(seen > 10, "bow {bow}: {seen} cells' centres in the window");
        }
    }

    #[test]
    fn the_picker_agrees_with_the_lens_at_both_ends_of_its_range() {
        // What a pixel shows is the cell that holds the plane point the lens
        // puts there. So for pixels all over the window, at the source's
        // lens and at both ends of the panel's, for small cells and big:
        // the picker's cell holds that point; no other cell of any tile
        // does, in view or not (nothing in sight is missing from the list,
        // and nothing is drawn twice); and the pixel is inside the rectangle
        // the cell is drawn in.
        for bow in bows() {
            for count in [28, 6] {
                let tile = generate(Params { seed: 4752, count, gap: 4.0, round: 0.85 });
                let mut view = View::centred(1920.0, 1080.0, bow);
                view.drag(-777.0, 4321.0);
                let instances = view.instances(&tile);
                let mut picked = 0;
                for y in (0..1080).step_by(19) {
                    for x in (0..1920).step_by(23) {
                        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
                        let found = view.pick(&tile, &instances, x, y);
                        let Some(at) = view.unproject(x, y) else {
                            assert_eq!(found, None);
                            continue;
                        };
                        let tx = ((f64::from(at[0]) - view.pan[0]) / f64::from(tile::WIDTH)).floor() as i32;
                        let ty = ((f64::from(at[1]) - view.pan[1]) / f64::from(tile::HEIGHT)).floor() as i32;
                        let mut holding = Vec::new();
                        for (ty, tx) in (ty - 1..=ty + 1).flat_map(|ty| (tx - 1..=tx + 1).map(move |tx| (ty, tx))) {
                            let offset = view.offset(tx, ty);
                            for (cell, shape) in tile.cells.iter().enumerate() {
                                if shape.holds([at[0] - offset[0], at[1] - offset[1]]) {
                                    holding.push((tx, ty, cell as u32));
                                }
                            }
                        }
                        let found = found.map(|index| instances[index]);
                        assert_eq!(
                            found.map(|instance| (instance.tx, instance.ty, instance.cell)).as_slice(),
                            holding.as_slice(),
                            "bow {bow}, {count} cells: ({x}, {y})"
                        );
                        if let Some(instance) = found {
                            picked += 1;
                            let rect = view.rect(&tile.cells[instance.cell as usize], instance.offset);
                            // With a pixel to spare, but at the window's edge.
                            assert!(
                                rect[0] <= (x - 1.0).max(0.0)
                                    && rect[2] >= (x + 1.0).min(view.width)
                                    && rect[1] <= (y - 1.0).max(0.0)
                                    && rect[3] >= (y + 1.0).min(view.height),
                                "bow {bow}, {count} cells: ({x}, {y}) is outside {rect:?}"
                            );
                        }
                    }
                }
                assert!(picked > 2500, "bow {bow}, {count} cells: {picked} pixels on a cell");
            }
        }
    }

    #[test]
    fn the_window_is_covered_wherever_it_is_dragged() {
        // No gap: every point of the window is inside some cell, however far
        // the plane has been dragged, in any direction, and however strong
        // the lens (but outside the disc of one that shrinks past a half).
        let tile = generate(Params { seed: 4752, count: 28, gap: 0.0, round: 0.0 });
        let (least, most, _) = Control::Lens.range();
        for (bow, drag) in [
            (BOW, [0.0, 0.0]),
            (BOW, [9.0e8, -4.0e8]),
            (0.4, [-123_456.0, 98_765.0]),
            (0.0, [77.0, 5.0e7]),
            (least, [-5.0e6, 31.0]),
            (most, [1234.0, 5.0e6]),
        ] {
            let mut view = View::centred(1280.0, 720.0, bow);
            view.drag(drag[0], drag[1]);
            let instances = view.instances(&tile);
            for y in (5..720).step_by(65) {
                for x in (5..1280).step_by(85) {
                    assert_eq!(
                        view.pick(&tile, &instances, x as f32, y as f32).is_some(),
                        view.unproject(x as f32, y as f32).is_some(),
                        "bow {bow}, drag {drag:?}: ({x}, {y})"
                    );
                }
            }
        }
    }

    #[test]
    fn dragging_moves_the_plane_and_the_pictures_repeat() {
        let tile = tile();
        let mut view = View::centred(1600.0, 900.0, BOW);
        let before = view.instances(&tile);
        assert!(before.windows(2).all(|pair| pair[0].cell <= pair[1].cell), "sorted by cell");
        // One tile to the right: the same cells, of the tile one to the left.
        view.drag(f64::from(tile::WIDTH) * f64::from(view.scale()), 0.0);
        let after = view.instances(&tile);
        assert_eq!(after.len(), before.len());
        for (a, b) in before.iter().zip(&after) {
            assert_eq!((a.tx - 1, a.ty, a.cell), (b.tx, b.ty, b.cell));
            assert!(close(a.offset, b.offset));
        }
    }
}
