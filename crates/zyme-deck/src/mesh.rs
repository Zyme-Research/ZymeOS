//! The warp mesh, Gwarp's engine ([441]): Zyme Draw's `warpMesh.js`,
//! ported. It reads a picture and a control lattice and draws the bent
//! sheet into an output picture; the lattice's handles, drags and undo
//! are the card's (`card::gwarp`), as `gwarp.jsx` keeps them apart.
//!
//! **The surface.** The lattice is (N+1)² nodes in normalized
//! coordinates (0 to 1, never pixels, so one lattice draws at any size),
//! and the sheet bends as a bicubic Catmull-Rom patch over them, so
//! dragging one node curves its neighbourhood rather than creasing at it.
//! Catmull-Rom reads one node past each end, so the grid gets a ring
//! extrapolated linearly (`2P₀ − P₁`) and the curve is defined to the edge.
//!
//! **The edge.** Corners move, so an inward pull would uncover the piece.
//! Two measures answer it. The texture is the picture with an edge-repeat
//! border (`TEXTURE_PAD` a side), which gives the skirt real pixels to
//! read and keeps the source map one affine function of (u, v). The skirt
//! is one ring of quads past the sheet reaching a whole canvas outward
//! (`SKIRT`) along each edge's outward normal: a tangent cancels at a
//! corner pulled diagonally inward, two normals reinforce.
//!
//! **The blit.** Zyme Draw cuts the destination into triangles and, for
//! each, clips to it (half a pixel oversize, `EXPAND`, so neighbours
//! overlap and no hairline shows) and draws the texture through the affine
//! that carries its source triangle onto it. Here each triangle fills the
//! output pixels whose centres fall in that same oversize triangle, read
//! back through the same affine, inverted, bilinear (a browser canvas's
//! smoothing), in the same order, so a fold shows the triangle drawn last.
//! The padded border is not built: reading the picture clamped at its edge
//! is the same pixels. Row bands are drawn on threads, every band walking
//! every triangle in order, so the picture is the same however many run.

use image::{Rgba, RgbaImage};

/// Source-side padding, a share of each side.
pub const TEXTURE_PAD: f64 = 0.1;

/// The outer ring's reach past the sheet, in normalized units: a whole
/// canvas of edge smear, so no pull outruns it.
const SKIRT: f64 = 1.0;

/// Fine steps per lattice cell across the sheet.
pub const SUB: usize = 8;

/// Destination triangles are filled this many pixels oversize, pushed out
/// from their centroid, so neighbours overlap.
const EXPAND: f64 = 0.5;

/// A point in normalized coordinates (or, in a geometry, pixels).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// A control lattice: `cells` a side, its (cells + 1)² nodes row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Lattice {
    pub cells: usize,
    pub nodes: Vec<Point>,
}

impl Lattice {
    /// A lattice at rest (`createLattice`): nodes on a uniform grid.
    pub fn new(cells: usize) -> Lattice {
        let cells = cells.max(1);
        let nodes = (0..=cells)
            .flat_map(|j| (0..=cells).map(move |i| Point { x: i as f64 / cells as f64, y: j as f64 / cells as f64 }))
            .collect();
        Lattice { cells, nodes }
    }

    /// The node in column `i`, row `j`.
    pub fn node(&self, i: usize, j: usize) -> Point {
        self.nodes[j * (self.cells + 1) + i]
    }

    /// The surface as it stands, on a lattice of `cells` (`resampleLattice`):
    /// each new node where the surface already is at its own (u, v), so a
    /// change of grid refines a bend rather than throwing it away. Not
    /// lossless: a coarser grid can't hold all a finer one did.
    pub fn resample(&self, cells: usize) -> Lattice {
        if cells == self.cells {
            return self.clone();
        }
        let surface = self.surface();
        let n = cells as f64;
        let nodes = (0..=cells)
            .flat_map(|j| (0..=cells).map(move |i| (i, j)))
            .map(|(i, j)| surface.at(i as f64 / n, j as f64 / n))
            .collect();
        Lattice { cells, nodes }
    }

    /// The lattice is at rest (`isFlatLattice`).
    pub fn is_flat(&self) -> bool {
        let n = self.cells as f64;
        (0..=self.cells).all(|j| {
            (0..=self.cells).all(|i| {
                let p = self.node(i, j);
                (p.x - i as f64 / n).abs() <= 1e-9 && (p.y - j as f64 / n).abs() <= 1e-9
            })
        })
    }

    /// Its surface, to evaluate (`makeSurface`).
    pub fn surface(&self) -> Surface {
        Surface::new(self)
    }
}

/// One lattice's surface: (u, v) in [0, 1]² to normalized destination,
/// clamped to the sheet. The skirt past it is the geometry's.
pub struct Surface {
    /// The grid with its extrapolated ring (`buildExtended`), side `s`,
    /// as x, y pairs.
    e: Vec<f64>,
    s: usize,
    n: usize,
}

/// The uniform Catmull-Rom basis: through `p1` at 0 and `p2` at 1.
fn cr(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * (2.0 * p1
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

impl Surface {
    fn new(lattice: &Lattice) -> Surface {
        let n = lattice.cells;
        let s = n + 3;
        let mut e = vec![0.0; s * s * 2];
        let at = |i: usize, j: usize| (j * s + i) * 2;
        for j in 0..=n {
            for i in 0..=n {
                let p = lattice.node(i, j);
                let o = at(i + 1, j + 1);
                (e[o], e[o + 1]) = (p.x, p.y);
            }
        }
        for j in 1..=n + 1 {
            let (l0, l1, lo) = (at(1, j), at(2, j), at(0, j));
            e[lo] = 2.0 * e[l0] - e[l1];
            e[lo + 1] = 2.0 * e[l0 + 1] - e[l1 + 1];
            let (r0, r1, ro) = (at(n + 1, j), at(n, j), at(n + 2, j));
            e[ro] = 2.0 * e[r0] - e[r1];
            e[ro + 1] = 2.0 * e[r0 + 1] - e[r1 + 1];
        }
        for i in 0..=n + 2 {
            let (t0, t1, to) = (at(i, 1), at(i, 2), at(i, 0));
            e[to] = 2.0 * e[t0] - e[t1];
            e[to + 1] = 2.0 * e[t0 + 1] - e[t1 + 1];
            let (b0, b1, bo) = (at(i, n + 1), at(i, n), at(i, n + 2));
            e[bo] = 2.0 * e[b0] - e[b1];
            e[bo + 1] = 2.0 * e[b0 + 1] - e[b1 + 1];
        }
        Surface { e, s, n }
    }

    /// The surface at (`u`, `v`), each clamped to [0, 1] (`patch`): four
    /// rows interpolated across u, then those four across v.
    pub fn at(&self, u: f64, v: f64) -> Point {
        let (e, s, n) = (&self.e, self.s, self.n);
        let (fu, fv) = (u.clamp(0.0, 1.0) * n as f64, v.clamp(0.0, 1.0) * n as f64);
        let i0 = (fu.floor().max(0.0) as usize).min(n - 1);
        let j0 = (fv.floor().max(0.0) as usize).min(n - 1);
        let (tu, tv) = (fu - i0 as f64, fv - j0 as f64);
        let mut rows = [(0.0, 0.0); 4];
        for (k, row) in rows.iter_mut().enumerate() {
            let b = (j0 + k) * s + i0;
            let (a0, a1, a2, a3) = (b * 2, (b + 1) * 2, (b + 2) * 2, (b + 3) * 2);
            *row = (cr(e[a0], e[a1], e[a2], e[a3], tu), cr(e[a0 + 1], e[a1 + 1], e[a2 + 1], e[a3 + 1], tu));
        }
        Point {
            x: cr(rows[0].0, rows[1].0, rows[2].0, rows[3].0, tv),
            y: cr(rows[0].1, rows[1].1, rows[2].1, rows[3].1, tv),
        }
    }
}

/// The sheet's extent in a texture: its padding and the picture's size at
/// the texture's scale (`makePaddedTexture`'s return, less its canvas).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    pub pad_x: f64,
    pub pad_y: f64,
    pub width: f64,
    pub height: f64,
}

/// The picture a warp reads, at one tier's size (`makePaddedTexture`):
/// its padded border read as the picture clamped at its edge.
pub struct Texture {
    pub image: RgbaImage,
    pub pad_x: u32,
    pub pad_y: u32,
}

/// JS's `Math.round`.
fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

impl Texture {
    /// `master` at `scale` (the picture itself at 1, brought down once,
    /// Catmull-Rom, for a smaller tier, so each triangle reads about 1:1),
    /// with its padding.
    pub fn new(master: RgbaImage, scale: f64) -> Texture {
        let width = round(f64::from(master.width()) * scale).max(1.0) as u32;
        let height = round(f64::from(master.height()) * scale).max(1.0) as u32;
        let image = if (width, height) == master.dimensions() {
            master
        } else {
            image::imageops::resize(&master, width, height, image::imageops::FilterType::CatmullRom)
        };
        let pad_x = round(f64::from(width) * TEXTURE_PAD) as u32;
        let pad_y = round(f64::from(height) * TEXTURE_PAD) as u32;
        Texture { image, pad_x, pad_y }
    }

    pub fn extent(&self) -> Extent {
        Extent {
            pad_x: f64::from(self.pad_x),
            pad_y: f64::from(self.pad_y),
            width: f64::from(self.image.width()),
            height: f64::from(self.image.height()),
        }
    }

    /// The padded texture at (`x`, `y`), bilinear, texel centres at the
    /// half pixel: the picture clamped at its edge past the pad, as the
    /// border repeats it.
    fn sample(&self, x: f64, y: f64) -> [u8; 4] {
        let (w, h) = (self.image.width() as i64, self.image.height() as i64);
        let fx = x - f64::from(self.pad_x) - 0.5;
        let fy = y - f64::from(self.pad_y) - 0.5;
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = ((fx - x0) as f32, (fy - y0) as f32);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let (xa, xb) = (x0.clamp(0, w - 1) as usize * 4, (x0 + 1).clamp(0, w - 1) as usize * 4);
        let stride = w as usize * 4;
        let (ya, yb) = (y0.clamp(0, h - 1) as usize * stride, (y0 + 1).clamp(0, h - 1) as usize * stride);
        let raw: &[u8] = self.image.as_raw();
        let (a, b, c, d) = (&raw[ya + xa..][..4], &raw[ya + xb..][..4], &raw[yb + xa..][..4], &raw[yb + xb..][..4]);
        std::array::from_fn(|k| {
            let top = f32::from(a[k]) + (f32::from(b[k]) - f32::from(a[k])) * tx;
            let bottom = f32::from(c[k]) + (f32::from(d[k]) - f32::from(c[k])) * tx;
            (top + (bottom - top) * ty + 0.5) as u8
        })
    }
}

/// The mesh for one lattice at one output size (`warpGeometry`): matched
/// source and destination vertex grids, side `m`, the sheet with one ring
/// of skirt around it. Source is measured in the texture, destination in
/// the output.
pub struct Geometry {
    pub m: usize,
    pub dx: Vec<f64>,
    pub dy: Vec<f64>,
    pub sx: Vec<f64>,
    pub sy: Vec<f64>,
}

/// One edge sample's outward offset (`ringOffset`): `cw` names the
/// quarter turn carrying its tangent to its outward normal.
fn ring_offset(tx: f64, ty: f64, cw: bool) -> Point {
    let (nx, ny) = if cw { (ty, -tx) } else { (-ty, tx) };
    let l = nx.hypot(ny);
    if l == 0.0 {
        return Point::default();
    }
    Point { x: nx / l * SKIRT, y: ny / l * SKIRT }
}

/// `lattice`'s mesh drawn `w` × `h` from a texture of `texture`'s extent,
/// `sub` fine steps a cell (`SUB`).
pub fn geometry(lattice: &Lattice, w: f64, h: f64, texture: Extent, sub: usize) -> Geometry {
    let surface = lattice.surface();
    let steps = lattice.cells * sub;
    let k = steps + 1;
    let m = k + 2;

    let mut ts = Vec::with_capacity(m);
    ts.push(-TEXTURE_PAD);
    ts.extend((0..=steps).map(|s| s as f64 / steps as f64));
    ts.push(1.0 + TEXTURE_PAD);

    let (mut dx, mut dy) = (vec![0.0; m * m], vec![0.0; m * m]);
    let (mut sx, mut sy) = (vec![0.0; m * m], vec![0.0; m * m]);
    for j in 0..m {
        for i in 0..m {
            sx[j * m + i] = texture.pad_x + ts[i] * texture.width;
            sy[j * m + i] = texture.pad_y + ts[j] * texture.height;
        }
    }

    let inner = |a: usize, b: usize| (b + 1) * m + (a + 1);
    for b in 0..k {
        for a in 0..k {
            let p = surface.at(a as f64 / steps as f64, b as f64 / steps as f64);
            dx[inner(a, b)] = p.x * w;
            dy[inner(a, b)] = p.y * h;
        }
    }

    // The skirt ring, offset from the boundary along its outward normal,
    // tangents by central difference where there's room for one.
    let near = |i: usize| {
        if i < 1 {
            0
        } else if i > k - 2 {
            k - 2
        } else {
            i - 1
        }
    };
    for a in 0..k {
        let i0 = near(a);
        let i1 = i0 + 1;
        let (t0, t1) = (inner(i0, 0), inner(i1, 0));
        let off = ring_offset(dx[t1] - dx[t0], dy[t1] - dy[t0], true);
        let at = inner(a, 0);
        dx[a + 1] = dx[at] + off.x * w;
        dy[a + 1] = dy[at] + off.y * h;
        let (t0, t1) = (inner(i0, k - 1), inner(i1, k - 1));
        let off = ring_offset(dx[t1] - dx[t0], dy[t1] - dy[t0], false);
        let at = inner(a, k - 1);
        dx[(m - 1) * m + a + 1] = dx[at] + off.x * w;
        dy[(m - 1) * m + a + 1] = dy[at] + off.y * h;
    }
    for b in 0..k {
        let j0 = near(b);
        let j1 = j0 + 1;
        let (t0, t1) = (inner(0, j0), inner(0, j1));
        let off = ring_offset(dx[t1] - dx[t0], dy[t1] - dy[t0], false);
        let at = inner(0, b);
        dx[(b + 1) * m] = dx[at] + off.x * w;
        dy[(b + 1) * m] = dy[at] + off.y * h;
        let (t0, t1) = (inner(k - 1, j0), inner(k - 1, j1));
        let off = ring_offset(dx[t1] - dx[t0], dy[t1] - dy[t0], true);
        let at = inner(k - 1, b);
        dx[(b + 1) * m + m - 1] = dx[at] + off.x * w;
        dy[(b + 1) * m + m - 1] = dy[at] + off.y * h;
    }
    // Corners take both their edges' offsets.
    let mut corner = |at: usize, ring_a: usize, ring_b: usize, sheet: usize| {
        dx[at] = dx[ring_a] + dx[ring_b] - dx[sheet];
        dy[at] = dy[ring_a] + dy[ring_b] - dy[sheet];
    };
    corner(0, 1, m, inner(0, 0));
    corner(m - 1, m - 2, 2 * m - 1, inner(k - 1, 0));
    corner((m - 1) * m, (m - 1) * m + 1, (m - 2) * m, inner(0, k - 1));
    corner((m - 1) * m + m - 1, (m - 1) * m + m - 2, (m - 2) * m + m - 1, inner(k - 1, k - 1));

    Geometry { m, dx, dy, sx, sy }
}

/// One triangle ready to fill: its oversize destination corners, the
/// affine from destination back to source, and the rows and columns it
/// may reach.
struct Tri {
    corners: [(f64, f64); 3],
    /// Source x = a·u + c·v + e, source y = b·u + d·v + f.
    map: [f64; 6],
    cols: (u32, u32),
    rows: (u32, u32),
}

/// The triangle `i0 i1 i2` of `g`, unless either side is degenerate
/// (`drawTri`'s solve divides by its source area; a destination with none
/// draws nothing).
fn triangle(g: &Geometry, [i0, i1, i2]: [usize; 3], (w, h): (u32, u32)) -> Option<Tri> {
    let (x1, y1, x2, y2, x3, y3) = (g.sx[i0], g.sy[i0], g.sx[i1], g.sy[i1], g.sx[i2], g.sy[i2]);
    if x1 * (y2 - y3) + x2 * (y3 - y1) + x3 * (y1 - y2) == 0.0 {
        return None;
    }
    let (u1, v1, u2, v2, u3, v3) = (g.dx[i0], g.dy[i0], g.dx[i1], g.dy[i1], g.dx[i2], g.dy[i2]);
    let det = u1 * (v2 - v3) + u2 * (v3 - v1) + u3 * (v1 - v2);
    if det == 0.0 || !det.is_finite() {
        return None;
    }
    // Cramer's rule, drawTri's with the two sides swapped: its transform
    // inverted.
    let (w1, w2, w3) = (u2 * v3 - u3 * v2, u3 * v1 - u1 * v3, u1 * v2 - u2 * v1);
    let solve = |p1: f64, p2: f64, p3: f64| {
        (
            (p1 * (v2 - v3) + p2 * (v3 - v1) + p3 * (v1 - v2)) / det,
            (p1 * (u3 - u2) + p2 * (u1 - u3) + p3 * (u2 - u1)) / det,
            (p1 * w1 + p2 * w2 + p3 * w3) / det,
        )
    };
    let (a, c, e) = solve(x1, x2, x3);
    let (b, d, f) = solve(y1, y2, y3);
    // The clip, pushed out from the centroid.
    let (gx, gy) = ((u1 + u2 + u3) / 3.0, (v1 + v2 + v3) / 3.0);
    let out = |u: f64, v: f64| {
        let (px, py) = (u - gx, v - gy);
        let l = px.hypot(py);
        let l = if l == 0.0 { 1.0 } else { l };
        (u + px / l * EXPAND, v + py / l * EXPAND)
    };
    let corners = [out(u1, v1), out(u2, v2), out(u3, v3)];
    let low = |f: fn(&(f64, f64)) -> f64| corners.iter().map(f).fold(f64::INFINITY, f64::min);
    let high = |f: fn(&(f64, f64)) -> f64| corners.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
    // The pixels whose centres it may hold: centre x + 0.5 in [low, high].
    let span = |lo: f64, hi: f64, size: u32| {
        let first = (lo - 0.5).ceil().max(0.0);
        let last = ((hi - 0.5).floor() + 1.0).min(f64::from(size));
        if first >= last { (0, 0) } else { (first as u32, last as u32) }
    };
    let cols = span(low(|p| p.0), high(|p| p.0), w);
    let rows = span(low(|p| p.1), high(|p| p.1), h);
    if cols.0 == cols.1 || rows.0 == rows.1 {
        return None;
    }
    Some(Tri { corners, map: [a, b, c, d, e, f], cols, rows })
}

impl Tri {
    /// The columns whose pixel centres it holds (or touches) on the row
    /// whose centres are at `y`: where its edges cross that row.
    fn span(&self, y: f64) -> (u32, u32) {
        let [p0, p1, p2] = self.corners;
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for ((ax, ay), (bx, by)) in [(p0, p1), (p1, p2), (p2, p0)] {
            if y < ay.min(by) || y > ay.max(by) {
                continue;
            }
            if ay == by {
                (lo, hi) = (lo.min(ax.min(bx)), hi.max(ax.max(bx)));
                continue;
            }
            let x = ax + (y - ay) * (bx - ax) / (by - ay);
            (lo, hi) = (lo.min(x), hi.max(x));
        }
        if lo > hi {
            return (0, 0);
        }
        let first = (lo - 0.5).ceil().max(f64::from(self.cols.0));
        let last = ((hi - 0.5).floor() + 1.0).min(f64::from(self.cols.1));
        if first >= last { (0, 0) } else { (first as u32, last as u32) }
    }
}

/// The sheet bent by `lattice` drawn into `out`, at whatever size `out`
/// is (`renderWarp`), from `texture`. What no triangle reaches is
/// transparent; the skirt reaches everything.
pub fn render(out: &mut RgbaImage, texture: &Texture, lattice: &Lattice) {
    let (w, h) = out.dimensions();
    let g = geometry(lattice, f64::from(w), f64::from(h), texture.extent(), SUB);
    let m = g.m;
    let mut tris = Vec::with_capacity((m - 1) * (m - 1) * 2);
    for j in 0..m - 1 {
        for i in 0..m - 1 {
            let a = j * m + i;
            let (b, d) = (a + 1, a + m);
            let e = d + 1;
            tris.extend(triangle(&g, [a, b, d], (w, h)));
            tris.extend(triangle(&g, [b, e, d], (w, h)));
        }
    }
    for pixel in out.pixels_mut() {
        *pixel = Rgba([0, 0, 0, 0]);
    }
    if w == 0 || h == 0 {
        return;
    }
    let threads = std::thread::available_parallelism().map_or(1, usize::from).clamp(1, 8);
    let band = (h as usize).div_ceil(threads);
    let stride = w as usize * 4;
    std::thread::scope(|scope| {
        for (index, rows) in out.as_mut().chunks_mut(band * stride).enumerate() {
            let tris = &tris;
            scope.spawn(move || {
                let top = (index * band) as u32;
                let bottom = top + (rows.len() / stride) as u32;
                for tri in tris {
                    let (from, to) = (tri.rows.0.max(top), tri.rows.1.min(bottom));
                    for y in from..to {
                        let cy = f64::from(y) + 0.5;
                        let line = &mut rows[(y - top) as usize * stride..][..stride];
                        let [a, b, c, d, e, f] = tri.map;
                        let (first, last) = tri.span(cy);
                        for x in first..last {
                            let cx = f64::from(x) + 0.5;
                            let colour = texture.sample(a * cx + c * cy + e, b * cx + d * cy + f);
                            line[x as usize * 4..][..4].copy_from_slice(&colour);
                        }
                    }
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    //! `warpMesh.test.mjs`'s checks, case for case, on the same 2400 ×
    //! 3000 master and the same lattices; and the blit, which the JS
    //! leaves to the eye.

    use super::*;

    const W: f64 = 2400.0;
    const H: f64 = 3000.0;
    /// Stands in for a padded master: its extent and its pad.
    const TEX: Extent = Extent { pad_x: 240.0, pad_y: 300.0, width: W, height: H };

    fn bent() -> Lattice {
        let mut lattice = Lattice::new(3);
        lattice.nodes[4 + 1] = Point { x: 0.55, y: 0.2 };
        lattice
    }

    #[test]
    fn the_identity_is_the_identity_map() {
        for n in 2..=5 {
            let surface = Lattice::new(n).surface();
            let mut worst: f64 = 0.0;
            let (mut u, mut v);
            u = 0.0;
            while u <= 1.0 + 1e-9 {
                v = 0.0;
                while v <= 1.0 + 1e-9 {
                    let p = surface.at(u, v);
                    worst = worst.max((p.x - u).abs()).max((p.y - v).abs());
                    v += 0.019;
                }
                u += 0.017;
            }
            assert!(worst < 1e-9, "N = {n}: {worst:e}");
        }
    }

    #[test]
    fn a_dragged_node_bends_its_neighbourhood_and_no_further() {
        let surface = bent().surface();
        let n = 3.0;
        let at = surface.at(1.0 / n, 1.0 / n);
        assert!((at.x - 0.55).abs() < 1e-9 && (at.y - 0.2).abs() < 1e-9, "where dragged: {at:?}");
        let near = surface.at(1.0 / n + 0.05, 1.0 / n);
        assert!((near.x - (1.0 / n + 0.05)).hypot(near.y - 1.0 / n) > 0.01, "the neighbourhood bends");
        let far = surface.at(1.0, 1.0);
        assert!((far.x - 1.0).hypot(far.y - 1.0) < 1e-9, "the far corner stays put");
        let mut jump: f64 = 0.0;
        for k in 0..=100 {
            let v = f64::from(k) / 100.0;
            let (a, b) = (surface.at(1.0 / n - 1e-6, v), surface.at(1.0 / n + 1e-6, v));
            jump = jump.max((a.x - b.x).hypot(a.y - b.y));
        }
        assert!(jump < 1e-5, "no crease at a cell seam: {jump:e}");
    }

    /// The mesh's outer ring, walked round.
    fn outer_ring(g: &Geometry) -> Vec<(f64, f64)> {
        let m = g.m;
        let at = |k: usize| (g.dx[k], g.dy[k]);
        let mut ring: Vec<(f64, f64)> = (0..m).map(at).collect();
        ring.extend((1..m).map(|j| at(j * m + m - 1)));
        ring.extend((0..m - 1).rev().map(|i| at((m - 1) * m + i)));
        ring.extend((1..m - 1).rev().map(|j| at(j * m)));
        ring
    }

    fn inside(poly: &[(f64, f64)], x: f64, y: f64) -> bool {
        let mut c = false;
        let mut k = poly.len() - 1;
        for i in 0..poly.len() {
            let ((xi, yi), (xk, yk)) = (poly[i], poly[k]);
            if (yi > y) != (yk > y) && x < (xk - xi) * (y - yi) / (yk - yi) + xi {
                c = !c;
            }
            k = i;
        }
        c
    }

    /// Samples of the artboard the ring leaves out, on a `steps` grid.
    fn uncovered(lattice: &Lattice, steps: u32) -> usize {
        let ring = outer_ring(&geometry(lattice, W, H, TEX, SUB));
        let mut out = 0;
        let mut y = 1.0;
        while y < H {
            let mut x = 1.0;
            while x < W {
                out += usize::from(!inside(&ring, x, y));
                x += W / f64::from(steps);
            }
            y += H / f64::from(steps);
        }
        out
    }

    /// The bug the JS's suite exists for: a skirt along the tangent left a
    /// hole at a corner pulled diagonally inward.
    #[test]
    fn the_skirt_covers_the_artboard() {
        let p = |x, y| Point { x, y };
        let cases: [(&str, &[(usize, Point)]); 6] = [
            ("at rest", &[]),
            ("top-left corner pulled diagonally inward", &[(0, p(0.18, 0.14))]),
            ("keystone inward", &[(0, p(0.15, 0.12)), (3, p(0.85, 0.12)), (12, p(0.15, 0.88)), (15, p(0.85, 0.88))]),
            ("an edge dragged deep inward", &[(1, p(1.0 / 3.0, 0.35)), (2, p(2.0 / 3.0, 0.35))]),
            ("the top edge squeezed", &[(0, p(0.25, 0.05)), (3, p(0.75, 0.05))]),
            ("an interior node hauled far off", &[(5, p(0.9, 0.1))]),
        ];
        for (name, moves) in cases {
            let mut lattice = Lattice::new(3);
            for &(k, at) in moves {
                lattice.nodes[k] = at;
            }
            assert_eq!(uncovered(&lattice, 40), 0, "{name}");
        }
    }

    #[test]
    fn the_source_spans_the_master_at_every_output() {
        let g = geometry(&Lattice::new(3), W, H, TEX, SUB);
        let m = g.m;
        assert!(g.sx[0].abs() < 1e-6 && g.sy[0].abs() < 1e-6, "the ring at the padded edge");
        assert!((g.sx[m + 1] - TEX.pad_x).abs() < 1e-6 && (g.sy[m + 1] - TEX.pad_y).abs() < 1e-6);
        let last = (m - 2) * m + m - 2;
        assert!(g.dx[m + 1].abs() < 1e-6 && g.dy[m + 1].abs() < 1e-6);
        assert!((g.dx[last] - W).abs() < 1e-6 && (g.dy[last] - H).abs() < 1e-6, "at rest, 1:1");
        let mut degenerate = 0;
        for j in 0..m - 1 {
            for i in 0..m - 1 {
                let a = j * m + i;
                let (b, d) = (a + 1, a + m);
                let det = (g.sx[b] - g.sx[a]) * (g.sy[d] - g.sy[a]) - (g.sx[d] - g.sx[a]) * (g.sy[b] - g.sy[a]);
                degenerate += usize::from(det == 0.0);
            }
        }
        assert_eq!(degenerate, 0, "no zero-area source triangles");

        for out in [1.0, 2.0, 3.0] {
            let g = geometry(&Lattice::new(3), W / out, H / out, TEX, SUB);
            let m = g.m;
            let (near, far) = (m + 1, (m - 2) * m + m - 2);
            assert!((g.sx[near] - TEX.pad_x).abs() < 1e-6 && (g.sy[near] - TEX.pad_y).abs() < 1e-6);
            assert!((g.sx[far] - (TEX.pad_x + W)).abs() < 1e-6 && (g.sy[far] - (TEX.pad_y + H)).abs() < 1e-6);
            assert!(g.dx[near].abs() < 1e-6 && g.dy[near].abs() < 1e-6);
            assert!((g.dx[far] - W / out).abs() < 1e-6 && (g.dy[far] - H / out).abs() < 1e-6, "1/{out}");

            // A texture matched to the tier blits 1:1.
            let tier = Extent {
                pad_x: round(W / out * TEXTURE_PAD),
                pad_y: round(H / out * TEXTURE_PAD),
                width: W / out,
                height: H / out,
            };
            let g = geometry(&Lattice::new(3), W / out, H / out, tier, SUB);
            let ratio = (g.sx[far] - g.sx[near]) / (g.dx[far] - g.dx[near]);
            assert!((ratio - 1.0).abs() < 1e-9, "1/{out}: {ratio}");
        }
    }

    /// The largest gap between two lattices' surfaces, on a 0.02 grid.
    fn drift(a: &Lattice, b: &Lattice) -> f64 {
        let (a, b) = (a.surface(), b.surface());
        let mut most: f64 = 0.0;
        for j in 0..=50 {
            for i in 0..=50 {
                let (u, v) = (f64::from(i) / 50.0, f64::from(j) / 50.0);
                let (p, q) = (a.at(u, v), b.at(u, v));
                most = most.max((p.x - q.x).hypot(p.y - q.y));
            }
        }
        most
    }

    #[test]
    fn a_resample_refines_a_bend() {
        let lattice = bent();
        assert_eq!(lattice.resample(3), lattice, "the same density changes nothing");
        assert!(Lattice::new(3).resample(5).is_flat(), "a flat lattice resamples flat");
        assert!(!lattice.is_flat());

        let fine = lattice.resample(5);
        let before = lattice.surface();
        let mut worst: f64 = 0.0;
        for j in 0..=5 {
            for i in 0..=5 {
                let want = before.at(f64::from(i as u32) / 5.0, f64::from(j as u32) / 5.0);
                let got = fine.node(i, j);
                worst = worst.max((got.x - want.x).hypot(got.y - want.y));
            }
        }
        assert!(worst < 1e-12, "the new nodes sit on the old surface: {worst:e}");

        let d = 0.22;
        let mut dragged = Lattice::new(3);
        dragged.nodes[5] = Point { x: 1.0 / 3.0 + d, y: 1.0 / 3.0 };
        let up = drift(&dragged, &dragged.resample(5));
        let down = drift(&dragged, &dragged.resample(2));
        assert!(up < d * 0.15, "refining keeps most of the bend: {up}");
        assert!(down > up * 3.0, "coarsening loses more: {down}");
        let mut small = Lattice::new(3);
        small.nodes[5] = Point { x: 1.0 / 3.0 + d / 4.0, y: 1.0 / 3.0 };
        assert!(drift(&small, &small.resample(5)) < up * 0.4, "the drift scales with the gesture");

        assert_eq!(uncovered(&fine.resample(3), 20), 0, "coverage holds after a resample");
    }

    /// A picture whose every pixel says where it is.
    fn ramp(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| Rgba([(x * 255 / (w - 1)) as u8, (y * 255 / (h - 1)) as u8, 90, 255]))
    }

    /// At rest the warp is the picture, pixel for pixel, at the picture's
    /// size; at a third, its own third (each triangle about 1:1).
    #[test]
    fn at_rest_the_warp_is_the_picture() {
        let picture = ramp(120, 150);
        let mut out = RgbaImage::new(120, 150);
        render(&mut out, &Texture::new(picture.clone(), 1.0), &Lattice::new(3));
        assert!(out == picture);
        let third = Texture::new(picture, 1.0 / 3.0);
        let mut small = RgbaImage::new(40, 50);
        render(&mut small, &third, &Lattice::new(4));
        assert!(small == third.image);
    }

    /// A node dragged carries the pixel under it there; a corner pulled
    /// in leaves no hole, the edge smeared out to the border.
    #[test]
    fn a_drag_carries_the_picture_and_the_skirt_fills_the_edge() {
        let picture = ramp(240, 300);
        let texture = Texture::new(picture.clone(), 1.0);
        let mut lattice = Lattice::new(3);
        // The node at (80, 100) dragged to (120, 60).
        lattice.nodes[5] = Point { x: 0.5, y: 0.2 };
        let mut out = RgbaImage::new(240, 300);
        render(&mut out, &texture, &lattice);
        let (got, want) = (out.get_pixel(120, 60).0, picture.get_pixel(80, 100).0);
        assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 2), "{got:?} {want:?}");
        assert!(out.get_pixel(239, 299) == picture.get_pixel(239, 299), "the far corner stays put");

        let mut pulled = Lattice::new(3);
        pulled.nodes[0] = Point { x: 0.18, y: 0.14 };
        render(&mut out, &texture, &pulled);
        assert!(out.pixels().all(|p| p.0[3] == 255), "no hole");
        let (got, want) = (out.get_pixel(0, 0).0, picture.get_pixel(0, 0).0);
        assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 2), "the edge repeated: {got:?} {want:?}");
    }

    /// A node hauled past its neighbours folds the sheet: still covered,
    /// and drawn the same each time (each band walks every triangle in
    /// order, so the one drawn last shows).
    #[test]
    fn a_fold_is_covered_and_drawn_the_same_each_time() {
        let texture = Texture::new(ramp(200, 250), 1.0);
        let mut lattice = Lattice::new(2);
        lattice.nodes[4] = Point { x: 0.95, y: 0.9 };
        let (mut a, mut b) = (RgbaImage::new(200, 250), RgbaImage::new(200, 250));
        render(&mut a, &texture, &lattice);
        render(&mut b, &texture, &lattice);
        assert!(a == b);
        assert!(a.pixels().all(|p| p.0[3] == 255));
    }
}
