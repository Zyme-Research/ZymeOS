//! Warp: a grid warp of one layer, not liquify. A lattice of 3 × 3 cells
//! covers the layer; dragging a node bends a smooth surface through every
//! node (a Catmull-Rom bicubic patch, which passes exactly through each one),
//! and the layer's pixels follow it. Ported from Zyme Draw's "Gwarp"
//! (`warpMesh.js`).
//!
//! The surface is cut into a fine triangle mesh and each triangle is drawn
//! with its pixels sampled from where it was. Where the warp pulls inwards
//! the layer becomes transparent; where it pushes outwards the layer grows.

use image::RgbaImage;

use crate::reveal::{premultiply, unpremultiply};

/// Cells across and down.
pub const CELLS: usize = 3;
/// Mesh steps per cell.
const SUB: usize = 8;
/// A warp can't grow a layer past this, however far a node is dragged.
const MAX_SIDE: f32 = 8192.0;

/// The lattice's nodes, row by row, in the layer's own pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Lattice {
    nodes: Vec<(f32, f32)>,
}

impl Lattice {
    /// An unbent lattice over a layer `width` × `height`.
    pub fn new(width: u32, height: u32) -> Lattice {
        let n = CELLS as f32;
        let nodes = (0..=CELLS)
            .flat_map(|row| {
                (0..=CELLS).map(move |column| (column as f32 / n * width as f32, row as f32 / n * height as f32))
            })
            .collect();
        Lattice { nodes }
    }

    pub fn nodes(&self) -> &[(f32, f32)] {
        &self.nodes
    }

    /// The node nearest (`x`, `y`) within `reach` pixels.
    pub fn nearest(&self, x: f32, y: f32, reach: f32) -> Option<usize> {
        self.nodes
            .iter()
            .enumerate()
            .map(|(i, &(nx, ny))| (i, (nx - x).hypot(ny - y)))
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    pub fn set(&mut self, node: usize, x: f32, y: f32) {
        if let Some(slot) = self.nodes.get_mut(node) {
            *slot = (x, y);
        }
    }

    /// A node, with one extrapolated ring beyond the edges (`P₋₁ = 2P₀ − P₁`)
    /// so the outer cells have neighbours. Columns are extended first, then
    /// rows, which keeps an unbent lattice exactly flat at the corners too.
    fn node(&self, row: isize, column: isize) -> (f32, f32) {
        let last = CELLS as isize;
        let beyond = |a: (f32, f32), b: (f32, f32)| (2.0 * a.0 - b.0, 2.0 * a.1 - b.1);
        if column < 0 {
            return beyond(self.node(row, 0), self.node(row, 1));
        }
        if column > last {
            return beyond(self.node(row, last), self.node(row, last - 1));
        }
        if row < 0 {
            return beyond(self.node(0, column), self.node(1, column));
        }
        if row > last {
            return beyond(self.node(last, column), self.node(last - 1, column));
        }
        self.nodes[row as usize * (CELLS + 1) + column as usize]
    }

    /// Where the point at (`u`, `v`), each 0–1 across the unbent layer, ends up.
    fn surface(&self, u: f32, v: f32) -> (f32, f32) {
        let n = CELLS as f32;
        let (cu, su) = cell(u * n);
        let (cv, sv) = cell(v * n);
        let mut columns = [(0.0, 0.0); 4];
        for (k, column) in columns.iter_mut().enumerate() {
            let c = cu + k as isize - 1;
            let points: [(f32, f32); 4] = std::array::from_fn(|j| self.node(cv + j as isize - 1, c));
            *column = catmull_rom(points, sv);
        }
        catmull_rom(columns, su)
    }
}

/// The cell holding a coordinate along one axis, and how far into it.
fn cell(t: f32) -> (isize, f32) {
    let index = (t.floor() as isize).clamp(0, CELLS as isize - 1);
    (index, t - index as f32)
}

fn catmull_rom(p: [(f32, f32); 4], s: f32) -> (f32, f32) {
    let axis = |a: f32, b: f32, c: f32, d: f32| {
        0.5 * (2.0 * b + (c - a) * s + (2.0 * a - 5.0 * b + 4.0 * c - d) * s * s + (3.0 * b - a - 3.0 * c + d) * s * s * s)
    };
    (axis(p[0].0, p[1].0, p[2].0, p[3].0), axis(p[0].1, p[1].1, p[2].1, p[3].1))
}

/// The layer bent by `lattice`: its new pixels, and where their top-left
/// corner sits relative to the old layer's.
pub fn warp(source: &RgbaImage, lattice: &Lattice) -> (RgbaImage, i32, i32) {
    let steps = CELLS * SUB;
    let (width, height) = (source.width() as f32, source.height() as f32);
    let grid: Vec<((f32, f32), (f32, f32))> = (0..=steps)
        .flat_map(|j| (0..=steps).map(move |i| (i as f32 / steps as f32, j as f32 / steps as f32)))
        .map(|(u, v)| (lattice.surface(u, v), (u * width, v * height)))
        .collect();

    let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for ((x, y), _) in &grid {
        (left, top, right, bottom) = (left.min(*x), top.min(*y), right.max(*x), bottom.max(*y));
    }
    let (left, top) = (left.floor().max(-MAX_SIDE), top.floor().max(-MAX_SIDE));
    let out_width = (right.ceil() - left).clamp(1.0, MAX_SIDE) as u32;
    let out_height = (bottom.ceil() - top).clamp(1.0, MAX_SIDE) as u32;
    let mut out = RgbaImage::new(out_width, out_height);

    let at = |i: usize, j: usize| {
        let ((x, y), uv) = grid[j * (steps + 1) + i];
        ((x - left, y - top), uv)
    };
    for j in 0..steps {
        for i in 0..steps {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            triangle(&mut out, source, [a, b, c]);
            triangle(&mut out, source, [a, c, d]);
        }
    }
    (out, left as i32, top as i32)
}

type Vertex = ((f32, f32), (f32, f32));

/// Draws one triangle of the mesh into `out`, sampling `source` at the
/// matching place. Edges are taken slightly generously so neighbouring
/// triangles leave no seam.
fn triangle(out: &mut RgbaImage, source: &RgbaImage, [p0, p1, p2]: [Vertex; 3]) {
    let ((x0, y0), (x1, y1), (x2, y2)) = (p0.0, p1.0, p2.0);
    let area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
    if area.abs() < 1e-6 {
        return;
    }
    let (w, h) = (out.width() as f32, out.height() as f32);
    let xa = x0.min(x1).min(x2).floor().max(0.0) as u32;
    let xb = x0.max(x1).max(x2).ceil().min(w) as u32;
    let ya = y0.min(y1).min(y2).floor().max(0.0) as u32;
    let yb = y0.max(y1).max(y2).ceil().min(h) as u32;
    const EDGE: f32 = -1e-3;
    for py in ya..yb {
        for px in xa..xb {
            let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
            let w0 = ((x1 - x) * (y2 - y) - (x2 - x) * (y1 - y)) / area;
            let w1 = ((x2 - x) * (y0 - y) - (x0 - x) * (y2 - y)) / area;
            let w2 = 1.0 - w0 - w1;
            if w0 < EDGE || w1 < EDGE || w2 < EDGE {
                continue;
            }
            let u = w0 * p0.1.0 + w1 * p1.1.0 + w2 * p2.1.0;
            let v = w0 * p0.1.1 + w1 * p1.1.1 + w2 * p2.1.1;
            out.put_pixel(px, py, unpremultiply(sample(source, u, v)));
        }
    }
}

/// Bilinear, premultiplied, transparent beyond the edges.
fn sample(source: &RgbaImage, u: f32, v: f32) -> [f32; 4] {
    let (x, y) = (u - 0.5, v - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let texel = |tx: f32, ty: f32| {
        if tx < 0.0 || ty < 0.0 || tx >= source.width() as f32 || ty >= source.height() as f32 {
            [0.0; 4]
        } else {
            premultiply(*source.get_pixel(tx as u32, ty as u32))
        }
    };
    let (a, b, c, d) = (texel(x0, y0), texel(x0 + 1.0, y0), texel(x0, y0 + 1.0), texel(x0 + 1.0, y0 + 1.0));
    std::array::from_fn(|i| {
        let top = a[i] + (b[i] - a[i]) * fx;
        let bottom = c[i] + (d[i] - c[i]) * fx;
        top + (bottom - top) * fy
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn pattern() -> RgbaImage {
        RgbaImage::from_fn(48, 36, |x, y| Rgba([(x * 5) as u8, (y * 7) as u8, ((x + y) * 3) as u8, 255]))
    }

    #[test]
    fn an_unbent_lattice_is_a_flat_surface() {
        let lattice = Lattice::new(90, 60);
        for (u, v) in [(0.0, 0.0), (0.5, 0.25), (1.0, 1.0), (0.1, 0.9)] {
            let (x, y) = lattice.surface(u, v);
            assert!((x - u * 90.0).abs() < 1e-3 && (y - v * 60.0).abs() < 1e-3, "({u},{v}) went to ({x},{y})");
        }
    }

    #[test]
    fn an_unbent_warp_changes_nothing() {
        let source = pattern();
        let (out, dx, dy) = warp(&source, &Lattice::new(source.width(), source.height()));
        assert_eq!((dx, dy, out.dimensions()), (0, 0, source.dimensions()));
        assert_eq!(out, source);
    }

    #[test]
    fn the_surface_passes_through_a_dragged_node() {
        let mut lattice = Lattice::new(90, 90);
        lattice.set(5, 40.0, 25.0);
        let (x, y) = lattice.surface(1.0 / 3.0, 1.0 / 3.0);
        assert!((x - 40.0).abs() < 1e-3 && (y - 25.0).abs() < 1e-3);
    }

    #[test]
    fn pushing_an_edge_out_grows_the_layer() {
        let source = pattern();
        let mut lattice = Lattice::new(source.width(), source.height());
        // The middle of the top edge, pulled up.
        lattice.set(1, 16.0, -10.0);
        let (out, _, dy) = warp(&source, &lattice);
        assert!(dy < 0 && out.height() > source.height());
    }
}
