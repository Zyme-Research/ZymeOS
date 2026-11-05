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
pub(crate) const CELLS: usize = 3;
/// Mesh steps per cell.
const SUB: usize = 8;
/// A warp can't grow a layer past this, however far a node is dragged.
const MAX_SIDE: f32 = 8192.0;

/// The lattice's nodes, row by row, in the layer's own pixels.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Lattice {
    nodes: Vec<(f32, f32)>,
}

impl Lattice {
    /// An unbent lattice over a layer `width` × `height`.
    pub(crate) fn new(width: u32, height: u32) -> Lattice {
        let n = CELLS as f32;
        let nodes = (0..=CELLS)
            .flat_map(|row| {
                (0..=CELLS).map(move |column| (column as f32 / n * width as f32, row as f32 / n * height as f32))
            })
            .collect();
        Lattice { nodes }
    }

    pub(crate) fn nodes(&self) -> &[(f32, f32)] {
        &self.nodes
    }

    /// The node nearest (`x`, `y`) within `reach` pixels.
    pub(crate) fn nearest(&self, x: f32, y: f32, reach: f32) -> Option<usize> {
        self.nodes
            .iter()
            .enumerate()
            .map(|(i, &(nx, ny))| (i, (nx - x).hypot(ny - y)))
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    pub(crate) fn set(&mut self, node: usize, x: f32, y: f32) {
        if let Some(slot) = self.nodes.get_mut(node) {
            *slot = (x, y);
        }
    }

    /// The lattice's lines as the warp bends them, each a polyline in the
    /// layer's own pixels, the rows first, then the columns. They follow the
    /// mesh's own edges, so a guide never shows a crease the warp doesn't
    /// have (`core/app-feel.md` §3.3).
    pub(crate) fn guides(&self) -> Vec<Vec<(f32, f32)>> {
        let steps = CELLS * SUB;
        let line = |k: usize, across: bool| -> Vec<(f32, f32)> {
            let at = k as f32 / CELLS as f32;
            (0..=steps)
                .map(|s| s as f32 / steps as f32)
                .map(|t| if across { self.surface(t, at) } else { self.surface(at, t) })
                .collect()
        };
        (0..=CELLS).map(|k| line(k, true)).chain((0..=CELLS).map(|k| line(k, false))).collect()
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

/// A layer's warp, kept between drags so the next one goes on bending the
/// same surface ([63]): the layer's pixels as they were before its first
/// warp, the lattice in those pixels' own coordinates, and where their
/// top-left corner sits relative to the layer's. Every drag warps `source`
/// through `lattice` afresh, so drags never resample a resample; and since
/// it's all relative to the layer, moving the layer keeps it. In memory
/// only: a saved layer is its pixels.
#[derive(Debug, Clone)]
pub(crate) struct Bend {
    pub source: RgbaImage,
    pub lattice: Lattice,
    pub from: (i32, i32),
    /// The layer's mask as it was before its first warp, covering `source`
    /// exactly, as opaque grey (`mask::proxy`): warped through the same
    /// lattice, so the mask goes with the pixels.
    pub mask: Option<RgbaImage>,
}

impl Bend {
    /// A fresh, unbent lattice over `pixels`, as they are.
    pub(crate) fn new(pixels: RgbaImage) -> Bend {
        let lattice = Lattice::new(pixels.width(), pixels.height());
        Bend { source: pixels, lattice, from: (0, 0), mask: None }
    }

    /// The lattice is still unbent: the warp is the source as it is, and
    /// there's nothing worth keeping.
    pub(crate) fn is_flat(&self) -> bool {
        self.lattice == Lattice::new(self.source.width(), self.source.height())
    }
}

/// The cell holding a coordinate along one axis, and how far into it.
fn cell(t: f32) -> (isize, f32) {
    let index = (t.floor() as isize).clamp(0, CELLS as isize - 1);
    (index, t - index as f32)
}

fn catmull_rom(p: [(f32, f32); 4], s: f32) -> (f32, f32) {
    let axis = |a: f32, b: f32, c: f32, d: f32| {
        0.5 * (2.0 * b
            + (c - a) * s
            + (2.0 * a - 5.0 * b + 4.0 * c - d) * s * s
            + (3.0 * b - a - 3.0 * c + d) * s * s * s)
    };
    (axis(p[0].0, p[1].0, p[2].0, p[3].0), axis(p[0].1, p[1].1, p[2].1, p[3].1))
}

/// The mesh for one bend of the lattice: each grid point's place on the bent
/// surface, relative to the bent layer's top-left corner, with the point
/// (`u`, `v`, each 0–1) of the unbent layer it came from; and the bent
/// layer's bounds. Both the preview and the full warp draw this one mesh,
/// so they have the same shape.
struct Mesh {
    points: Vec<((f32, f32), (f32, f32))>,
    left: f32,
    top: f32,
    width: u32,
    height: u32,
}

impl Mesh {
    fn new(lattice: &Lattice) -> Mesh {
        let steps = CELLS * SUB;
        let points: Vec<((f32, f32), (f32, f32))> = (0..=steps)
            .flat_map(|j| (0..=steps).map(move |i| (i as f32 / steps as f32, j as f32 / steps as f32)))
            .map(|(u, v)| (lattice.surface(u, v), (u, v)))
            .collect();
        let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for ((x, y), _) in &points {
            (left, top, right, bottom) = (left.min(*x), top.min(*y), right.max(*x), bottom.max(*y));
        }
        let (left, top) = (left.floor().max(-MAX_SIDE), top.floor().max(-MAX_SIDE));
        let width = (right.ceil() - left).clamp(1.0, MAX_SIDE) as u32;
        let height = (bottom.ceil() - top).clamp(1.0, MAX_SIDE) as u32;
        Mesh { points, left, top, width, height }
    }

    /// Draws the mesh into `out`, with every position scaled by `scale` (the
    /// out image is that much of the bent layer's size) and `source`
    /// sampled across its own size; only inside `clip` (x0, y0, x1, y1 in
    /// `out`'s pixels), if it's given.
    fn draw(&self, out: &mut RgbaImage, source: &RgbaImage, scale: f32, clip: Option<[u32; 4]>) {
        let steps = CELLS * SUB;
        let (width, height) = (source.width() as f32, source.height() as f32);
        let at = |i: usize, j: usize| {
            let ((x, y), (u, v)) = self.points[j * (steps + 1) + i];
            (((x - self.left) * scale, (y - self.top) * scale), (u * width, v * height))
        };
        let mut triangles = Vec::with_capacity(steps * steps * 2);
        for j in 0..steps {
            for i in 0..steps {
                let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                triangles.push([a, b, c]);
                triangles.push([a, c, d]);
            }
        }
        // Each pixel is worked out on its own, so bands of rows draw on their
        // own threads, every band taking the triangles in the same order: the
        // last triangle to touch a pixel is the same, and so is the result.
        let (width, height) = out.dimensions();
        let [x0, y0, x1, y1] = clip.map_or([0, 0, width, height], |[x0, y0, x1, y1]| {
            [x0.min(width), y0.min(height), x1.min(width), y1.min(height)]
        });
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let stride = width as usize * 4;
        let rows = &mut out.as_mut()[y0 as usize * stride..y1 as usize * stride];
        in_bands(rows, width, y0, |top, rows| {
            let mut band = Band { rows, width, top, columns: (x0, x1) };
            for &triangle in &triangles {
                band.triangle(source, triangle);
            }
        });
    }
}

/// The most threads a warp draws on.
const MAX_THREADS: usize = 16;

/// The fewest pixels a band of a warp gets, so a thread is worth starting.
const BAND_PIXELS: u32 = 16 * 1024;

/// The layer bent by `lattice`, at full resolution: its new pixels, and where
/// their top-left corner sits relative to the old layer's.
pub(crate) fn warp(source: &RgbaImage, lattice: &Lattice) -> (RgbaImage, i32, i32) {
    let mesh = Mesh::new(lattice);
    let mut out = RgbaImage::new(mesh.width, mesh.height);
    mesh.draw(&mut out, source, 1.0, None);
    (out, mesh.left as i32, mesh.top as i32)
}

/// What a warp drag shows (`core/app-feel.md` §3.2, preview cheap, commit
/// once): the layer bent by `lattice` as `warp` bends it, drawn at `scale`
/// (0–1) of its size from `small`, the layer made ready by `shrink`. The
/// same mesh as the full warp, so the same shape; only coarser. Only what
/// lies in `seen` (x0, y0, x1, y1, in the unbent layer's pixels, as the
/// lattice is) is drawn, if it's given: the part of the layer in the view,
/// so a drag costs no more than the view's pixels however large the layer.
/// The rest is left clear. Returns the preview, the full warp's size (which
/// the preview stands for), and where its corner sits, as `warp` does.
pub(crate) fn preview(
    small: &RgbaImage,
    lattice: &Lattice,
    scale: f32,
    seen: Option<[f32; 4]>,
) -> (RgbaImage, (u32, u32), i32, i32) {
    let mesh = Mesh::new(lattice);
    let width = ((mesh.width as f32 * scale).ceil() as u32).clamp(1, mesh.width);
    let height = ((mesh.height as f32 * scale).ceil() as u32).clamp(1, mesh.height);
    let mut out = RgbaImage::new(width, height);
    // In the preview's own pixels, a pixel wider each way.
    let clip = seen.map(|[x0, y0, x1, y1]| {
        let at = |v: f32, from: f32| ((v - from) * scale).max(0.0);
        let (left, top) = (mesh.left, mesh.top);
        [
            (at(x0, left).floor() as u32).saturating_sub(1),
            (at(y0, top).floor() as u32).saturating_sub(1),
            at(x1, left).ceil() as u32 + 1,
            at(y1, top).ceil() as u32 + 1,
        ]
    });
    mesh.draw(&mut out, small, scale, clip);
    (out, (mesh.width, mesh.height), mesh.left as i32, mesh.top as i32)
}

/// The layer made ready for previews at `scale`: averaged down by the whole
/// factor nearest under 1 ÷ `scale`, so a preview samples a picture near its
/// own size and doesn't shimmer as it bends. `None` when that factor is 1:
/// the layer itself is the one to sample. Averaged with premultiplied alpha,
/// so colour doesn't bleed in from transparent pixels. Made once, at the
/// press, in bands of rows on threads of their own.
pub(crate) fn shrink(source: &RgbaImage, scale: f32) -> Option<RgbaImage> {
    let factor = (1.0 / scale.max(1e-3)).floor().max(1.0) as u32;
    if factor == 1 {
        return None;
    }
    let (width, height) = (source.width().div_ceil(factor), source.height().div_ceil(factor));
    let mut out = RgbaImage::new(width, height);
    in_bands(out.as_mut(), width, 0, |top, rows| {
        for (y, row) in (top..).zip(rows.chunks_exact_mut(width as usize * 4)) {
            for (x, pixel) in (0..).zip(row.as_chunks_mut::<4>().0) {
                let (x0, y0) = (x * factor, y * factor);
                let (x1, y1) = ((x0 + factor).min(source.width()), (y0 + factor).min(source.height()));
                let mut sum = [0.0f32; 4];
                for sy in y0..y1 {
                    for sx in x0..x1 {
                        let from = premultiply(*source.get_pixel(sx, sy));
                        sum.iter_mut().zip(from).for_each(|(sum, c)| *sum += c);
                    }
                }
                let count = ((x1 - x0) * (y1 - y0)) as f32;
                pixel.copy_from_slice(&unpremultiply(sum.map(|c| c / count)).0);
            }
        }
    });
    Some(out)
}

/// A preview stretched back to the full warp's `width` × `height`, each
/// pixel the nearest of the preview's, so it can stand in the layer while
/// the drag runs. A copy, not a resample: it costs what moving the bytes
/// does. It's written over `reuse` (the layer's last pixels), so a drag
/// doesn't take fresh memory every frame.
pub(crate) fn enlarge(preview: &RgbaImage, width: u32, height: u32, reuse: RgbaImage) -> RgbaImage {
    let mut raw = reuse.into_raw();
    raw.resize(width as usize * height as usize * 4, 0);
    let Some(mut out) = RgbaImage::from_raw(width, height, raw) else { return RgbaImage::new(width, height) };
    let nearest = |at: u32, full: u32, small: u32| {
        (((at as f32 + 0.5) * small as f32 / full as f32) as u32).min(small - 1) as usize
    };
    let columns: Vec<usize> = (0..width).map(|x| nearest(x, width, preview.width())).collect();
    let (stride, from_stride) = (width as usize * 4, preview.width() as usize * 4);
    let raw = preview.as_raw();
    in_bands(out.as_mut(), width, 0, |top, rows| {
        for (y, row) in (top..).zip(rows.chunks_exact_mut(stride)) {
            let from = nearest(y, height, preview.height()) * from_stride;
            let from = &raw[from..from + from_stride];
            for (pixel, &column) in row.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
                pixel.copy_from_slice(&from[column * 4..column * 4 + 4]);
            }
        }
    });
    out
}

/// Runs `paint` over bands of `rows`, whole rows of an image `width` wide
/// whose first is row `top` (it gets the band's first row's index and its
/// bytes), on threads of their own, or on this one for a small image.
pub(crate) fn in_bands(rows: &mut [u8], width: u32, top: u32, paint: impl Fn(u32, &mut [u8]) + Sync) {
    let height = (rows.len() / (width.max(1) as usize * 4)) as u32;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(MAX_THREADS));
    let per_band = height.div_ceil(threads as u32).max(BAND_PIXELS.div_ceil(width.max(1))).max(1) as usize;
    let bands = rows.chunks_mut(per_band * width as usize * 4).enumerate();
    let paint = &paint;
    let first = |i: usize| top + (i * per_band) as u32;
    if height as usize <= per_band {
        bands.for_each(|(i, rows)| paint(first(i), rows));
    } else {
        std::thread::scope(|scope| {
            for (i, rows) in bands {
                scope.spawn(move || paint(first(i), rows));
            }
        });
    }
}

type Vertex = ((f32, f32), (f32, f32));

/// A band of whole rows of the image a mesh is drawn into, whose first row
/// is row `top`, drawn only within `columns` (x0, x1).
struct Band<'a> {
    rows: &'a mut [u8],
    width: u32,
    top: u32,
    columns: (u32, u32),
}

impl Band<'_> {
    /// Draws the part of one triangle of the mesh in this band, sampling
    /// `source` at the matching place. Edges are taken slightly generously so
    /// neighbouring triangles leave no seam.
    fn triangle(&mut self, source: &RgbaImage, [p0, p1, p2]: [Vertex; 3]) {
        let ((x0, y0), (x1, y1), (x2, y2)) = (p0.0, p1.0, p2.0);
        let area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
        if area.abs() < 1e-6 {
            return;
        }
        let rows = (self.rows.len() / (self.width as usize * 4)) as u32;
        let (w, top, bottom) = (self.width as f32, self.top, self.top + rows);
        let xa = (x0.min(x1).min(x2).floor().max(0.0) as u32).max(self.columns.0);
        let xb = (x0.max(x1).max(x2).ceil().min(w) as u32).min(self.columns.1);
        let ya = (y0.min(y1).min(y2).floor().max(0.0) as u32).max(top);
        let yb = (y0.max(y1).max(y2).ceil().max(0.0) as u32).min(bottom);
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
                let at = ((py - top) * self.width + px) as usize * 4;
                self.rows[at..at + 4].copy_from_slice(&unpremultiply(sample(source, u, v)).0);
            }
        }
    }
}

/// Bilinear, premultiplied, transparent beyond the edges.
pub(crate) fn sample(source: &RgbaImage, u: f32, v: f32) -> [f32; 4] {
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

    /// The warp as it was before previews ([58]), one thread, kept to hold
    /// the banded one to it.
    fn reference(source: &RgbaImage, lattice: &Lattice) -> (RgbaImage, i32, i32) {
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

    fn noisy(width: u32, height: u32) -> RgbaImage {
        let mut rng = fastrand::Rng::with_seed(58);
        RgbaImage::from_fn(width, height, |_, _| Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]))
    }

    /// Bends that pull in, push out, fold over and cross the layer's corner.
    fn bends(width: u32, height: u32) -> Vec<Lattice> {
        let (w, h) = (width as f32, height as f32);
        [
            (0, -40.0, -30.0),
            (5, 0.6 * w, 0.2 * h),
            (6, 0.1 * w, 0.9 * h),
            (15, 1.3 * w, 1.1 * h),
            (9, -0.2 * w, 0.4 * h),
        ]
        .iter()
        .scan(Lattice::new(width, height), |lattice, &(node, x, y)| {
            lattice.set(node, x, y);
            Some(lattice.clone())
        })
        .collect()
    }

    /// The full warp is the same, byte for byte, as the single-threaded one
    /// it replaced, on an image big enough to be split into bands.
    #[test]
    fn the_full_warp_is_the_warp_it_was() {
        for (width, height) in [(48, 36), (420, 610)] {
            let source = noisy(width, height);
            for lattice in bends(width, height) {
                let (out, dx, dy) = warp(&source, &lattice);
                let (expected, ex, ey) = reference(&source, &lattice);
                assert_eq!((dx, dy, out.dimensions()), (ex, ey, expected.dimensions()));
                assert!(out == expected, "{width}×{height}: {:?}", lattice.nodes());
            }
        }
    }

    /// At full scale the preview is the warp; below it, it stands for the
    /// same bounds, at its scale of the size, and where the warp has pixels
    /// the preview has them too (the shape doesn't move, it only coarsens).
    #[test]
    fn a_preview_has_the_warps_shape() {
        let source = RgbaImage::from_pixel(400, 300, Rgba([200, 40, 90, 255]));
        for lattice in bends(400, 300) {
            let (full, dx, dy) = warp(&source, &lattice);
            let (same, size, px, py) = preview(&source, &lattice, 1.0, None);
            assert!(same == full && size == full.dimensions() && (px, py) == (dx, dy));

            let scale = 0.25;
            let small = shrink(&source, scale).expect("a quarter");
            let (shown, size, px, py) = preview(&small, &lattice, scale, None);
            assert_eq!((size, px, py), (full.dimensions(), dx, dy));
            assert_eq!(shown.width(), (full.width() as f32 * scale).ceil() as u32);
            let stood = enlarge(&shown, size.0, size.1, RgbaImage::new(3, 3));
            assert_eq!(stood.dimensions(), full.dimensions());
            // Coverage agrees but for the pixels along the outline.
            let differ = full.pixels().zip(stood.pixels()).filter(|(a, b)| (a[3] > 0) != (b[3] > 0)).count();
            let outline = 2 * (full.width() + full.height()) as usize * 6;
            assert!(differ < outline, "{differ} pixels disagree");
        }
    }

    /// Only what's seen is drawn, and there it's the same as drawing it all.
    #[test]
    fn a_preview_draws_only_what_is_seen() {
        let source = noisy(400, 300);
        for lattice in bends(400, 300) {
            let (full, dx, dy) = warp(&source, &lattice);
            let seen = [120.0, 40.0, 260.0, 170.0];
            let (part, size, ..) = preview(&source, &lattice, 1.0, Some(seen));
            assert_eq!(size, full.dimensions());
            for (x, y, pixel) in part.enumerate_pixels() {
                let (lx, ly) = ((x as i32 + dx) as f32, (y as i32 + dy) as f32);
                let inside = (seen[0]..seen[2]).contains(&lx) && (seen[1]..seen[3]).contains(&ly);
                let outside =
                    !(seen[0] - 2.0..seen[2] + 2.0).contains(&lx) || !(seen[1] - 2.0..seen[3] + 2.0).contains(&ly);
                if inside {
                    assert_eq!(pixel, full.get_pixel(x, y));
                } else if outside {
                    assert_eq!(pixel[3], 0);
                }
            }
        }
    }

    #[test]
    fn shrinking_averages_with_alpha() {
        let mut source = RgbaImage::from_pixel(4, 2, Rgba([255, 0, 0, 255]));
        source.put_pixel(1, 0, Rgba([0, 255, 0, 0]));
        let small = shrink(&source, 0.5).expect("half");
        assert_eq!(small.dimensions(), (2, 1));
        // The transparent pixel adds no green.
        assert_eq!(*small.get_pixel(0, 0), Rgba([255, 0, 0, 191]));
        assert!(shrink(&source, 0.8).is_none(), "nothing to gain under 2×");
    }

    #[test]
    fn guides_pass_through_the_nodes() {
        let mut lattice = Lattice::new(90, 90);
        lattice.set(5, 40.0, 25.0);
        let guides = lattice.guides();
        assert_eq!(guides.len(), 2 * (CELLS + 1));
        // Row 1 and column 1 both pass through node 5, at a third of the way.
        for line in [&guides[1], &guides[CELLS + 2]] {
            let (x, y) = line[SUB];
            assert!((x - 40.0).abs() < 1e-3 && (y - 25.0).abs() < 1e-3);
        }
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
