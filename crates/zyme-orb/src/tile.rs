//! The voronoi tile (`voronoi.js`): a seeded 800 × 450 tile of inset,
//! round-cornered convex cells that repeats without a seam in every direction,
//! and the hash that gives each cell of each tile a picture (`scene.js`).
//!
//! The source builds the cells with d3-delaunay over the seeds repeated on a
//! 3 × 3 wrap. Here each cell is cut straight from that definition: a box
//! around its seed, clipped by the bisector with every other seed of the
//! wrap. *About 28 seeds, so 250 clips a cell: no triangulation crate is worth
//! its weight.* The gap is cut in the same pass (each bisector moved half the
//! gap toward the seed), which is exactly the cell inset by that much and can
//! never turn a cell inside out, as insetting edge by edge can.
//!
//! A cell is kept as its straight edges and the arcs that round its corners
//! (`outline.rs`), which is what the fragment shader is handed: there is no
//! mesh.

use crate::outline::{self, Corner};

/// The tile's size, in its own units. One tile is as tall as the window.
pub const WIDTH: f32 = 800.0;
pub const HEIGHT: f32 = 450.0;

/// The fewest cells a tile is asked for: with fewer pictures than this the
/// cells stop getting bigger and the pictures repeat within a tile.
pub const FLOOR: u32 = 6;

/// How far a seed strays from its place on the grid, in grid cells.
const VARIANCE: f64 = 0.55;
/// In the outline's points: how far inside its arc a step along a rounded
/// corner may cut, and the longest step along a straight run.
const SAG: f64 = 0.05;
const STEP: f64 = 20.0;
/// The sine of the least bend that's rounded.
const STRAIGHT: f64 = 1e-3;

pub type Point = [f32; 2];
pub(crate) type P = [f64; 2];

/// What shapes a tile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub seed: u32,
    /// Cells asked for; the tile has the next whole grid's worth.
    pub count: u32,
    /// The space between two cells, in tile units.
    pub gap: f32,
    /// Corner roundness, 0 (sharp) to 1.
    pub round: f32,
}

/// One cell: its outline as the shader takes it (straight edges and the arcs
/// that round their corners) and as points, its middle, its bounding box,
/// and how deep it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub corners: Vec<Corner>,
    pub polygon: Vec<Point>,
    pub centroid: Point,
    pub min: Point,
    pub max: Point,
    /// Twice its area over its perimeter, before rounding (a circle's
    /// radius, a square's half side): what the emboss's width is a share of,
    /// so the rim is as wide all the way round.
    pub depth: f32,
}

impl Cell {
    /// Whether the cell holds `p`: what the shader fills.
    pub fn holds(&self, p: Point) -> bool {
        outline::near(&self.corners, p, 1.0).distance >= 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub cells: Vec<Cell>,
}

/// How many cells to ask for: what the look wants, but no more than there are
/// pictures (so few pictures give fewer, bigger cells) and never under
/// [`FLOOR`].
pub fn cell_count(wanted: u32, pictures: usize) -> u32 {
    wanted.min(u32::try_from(pictures).unwrap_or(u32::MAX)).max(FLOOR)
}

/// Which picture cell `cell` of tile (`tx`, `ty`) shows, of `total`: the
/// source's FNV-style hash, so the same place always shows the same picture.
/// 0 when there are none.
pub fn assign(tx: i32, ty: i32, cell: u32, total: u32) -> u32 {
    if total == 0 {
        return 0;
    }
    const PRIME: u32 = 16_777_619;
    let mut h: u32 = 2_166_136_261;
    h = (h ^ (tx as u32).wrapping_add(0x8000_0000)).wrapping_mul(PRIME);
    h = (h ^ (ty as u32).wrapping_add(0x8000_0000)).wrapping_mul(PRIME);
    h = (h ^ cell).wrapping_mul(PRIME);
    h ^= h >> 16;
    h % total
}

/// The source's seeded generator (mulberry32), giving numbers in 0..1.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// The seeds: a grid of at least `count` places, each jittered and wrapped
/// back into the tile.
fn seeds(seed: u32, count: u32) -> Vec<P> {
    let (w, h) = (f64::from(WIDTH), f64::from(HEIGHT));
    let count = f64::from(count.max(1));
    let mut cols = (count * w / h).sqrt().round().max(2.0);
    let rows = (count / cols).round().max(2.0);
    while cols * rows < count {
        cols += 1.0;
    }
    let (cell_w, cell_h) = (w / cols, h / rows);
    let mut rng = Rng(seed);
    let mut points = Vec::new();
    for j in 0..rows as u32 {
        for i in 0..cols as u32 {
            let jx = (rng.next() - 0.5) * VARIANCE;
            let jy = (rng.next() - 0.5) * VARIANCE;
            let x = (f64::from(i) + 0.5 + jx) * cell_w;
            let y = (f64::from(j) + 0.5 + jy) * cell_h;
            points.push([x.rem_euclid(w), y.rem_euclid(h)]);
        }
    }
    points
}

/// `polygon` cut down to the side of a line where `dot(x, normal) <= limit`.
fn clip(polygon: &[P], normal: P, limit: f64) -> Vec<P> {
    let side = |p: P| p[0] * normal[0] + p[1] * normal[1] - limit;
    let mut out = Vec::with_capacity(polygon.len() + 1);
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let (sa, sb) = (side(a), side(b));
        if sa <= 0.0 {
            out.push(a);
        }
        if (sa < 0.0 && sb > 0.0) || (sa > 0.0 && sb < 0.0) {
            let t = sa / (sa - sb);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

/// The periodic voronoi cell of seed `index`, inset by `inset`: every point
/// nearer this seed than any other, on a plane of tiles, by that margin.
fn voronoi_cell(seeds: &[P], index: usize, inset: f64) -> Vec<P> {
    let (w, h) = (f64::from(WIDTH), f64::from(HEIGHT));
    let p = seeds[index];
    let mut polygon = vec![[p[0] - w, p[1] - h], [p[0] + w, p[1] - h], [p[0] + w, p[1] + h], [p[0] - w, p[1] + h]];
    for dy in -1..=1 {
        for dx in -1..=1 {
            for (other, q) in seeds.iter().enumerate() {
                if other == index && dx == 0 && dy == 0 {
                    continue;
                }
                let q = [q[0] + f64::from(dx) * w, q[1] + f64::from(dy) * h];
                let (nx, ny) = (q[0] - p[0], q[1] - p[1]);
                let len = nx.hypot(ny);
                if len < 1e-9 {
                    continue;
                }
                let normal = [nx / len, ny / len];
                let mid = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
                polygon = clip(&polygon, normal, mid[0] * normal[0] + mid[1] * normal[1] - inset);
                if polygon.len() < 3 {
                    return Vec::new();
                }
            }
        }
    }
    polygon
}

/// Twice the signed area.
fn area2(points: &[P]) -> f64 {
    points
        .iter()
        .enumerate()
        .map(|(i, a)| (a, points[(i + 1) % points.len()]))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum()
}

fn valid(points: &[P]) -> bool {
    points.len() >= 3 && area2(points).abs() > 1.0
}

/// `points` without those that sit on the one before (a clip can leave two
/// in one place), so every edge has a length and a direction.
fn distinct(points: &[P]) -> Vec<P> {
    let mut out: Vec<P> = Vec::with_capacity(points.len());
    for &point in points {
        if out.last().is_none_or(|last| apart(*last, point)) {
            out.push(point);
        }
    }
    while out.len() > 1 && !apart(out[0], out[out.len() - 1]) {
        out.pop();
    }
    out
}

fn apart(a: P, b: P) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) > 1e-4
}

/// A convex outline (wound so its area is positive) as the shader takes it,
/// and as points. Each corner is rounded by a circle's arc that leaves its
/// two edges `round` of the way to half the shorter one, where the source's
/// quadratic curve left them. *An arc, because the distance to one is a
/// subtraction, which is what lets a pixel work out its own.* Each corner
/// also carries the straight edge that leaves it.
///
/// The points follow each arc within [`SAG`] of it and each straight run in
/// steps of [`STEP`] at most: enough that, put through the lens, they bound
/// the cell on the screen.
pub(crate) fn shaped(points: &[P], round: f64) -> (Vec<Corner>, Vec<P>) {
    let n = points.len();
    let edge = |i: usize| {
        let (a, b) = (points[i % n], points[(i + 1) % n]);
        let (x, y) = (b[0] - a[0], b[1] - a[1]);
        let len = x.hypot(y).max(1e-12);
        ([x / len, y / len], len)
    };
    // How far along its two edges each corner's arc begins, and its radius:
    // none for a corner too straight to round (its arc would be a circle too
    // big for the shader's arithmetic, for a bend no one can see).
    let arcs: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let ((u, len1), (v, len2)) = (edge(i + n - 1), edge(i));
            let reach = len1.min(len2) * 0.5 * round;
            let (cross, dot) = (u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]);
            if reach > 0.0 && cross > STRAIGHT { (reach, reach * cross / (1.0 - dot)) } else { (0.0, 0.0) }
        })
        .collect();
    let mut corners = Vec::with_capacity(n);
    let mut outline = Vec::new();
    for i in 0..n {
        let curr = points[i];
        let ((u, _), (v, len)) = (edge(i + n - 1), edge(i));
        let (reach, radius) = arcs[i];
        // The arc touches the edge before `reach` short of the corner, and
        // its centre is `radius` inside that edge.
        let centre = [curr[0] - reach * u[0] - radius * u[1], curr[1] - reach * u[1] + radius * u[0]];
        let normal = [v[1], -v[0]];
        corners.push(Corner {
            normal: [normal[0] as f32, normal[1] as f32],
            limit: (curr[0] * normal[0] + curr[1] * normal[1]) as f32,
            centre: [centre[0] as f32, centre[1] as f32],
            radius: radius as f32,
        });
        if radius > 0.0 {
            let turn = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
            // A step of angle a cuts r(1 - cos(a / 2)) inside the arc.
            let steps = (turn / (8.0 * SAG / radius).sqrt()).ceil().max(1.0) as u32;
            for k in 0..=steps {
                let (sin, cos) = (turn * f64::from(k) / f64::from(steps)).sin_cos();
                // From the edge before's outward normal, turned to this one's.
                let out = [u[1] * cos + u[0] * sin, u[1] * sin - u[0] * cos];
                outline.push([centre[0] + radius * out[0], centre[1] + radius * out[1]]);
            }
        } else {
            outline.push(curr);
        }
        let run = len - reach - arcs[(i + 1) % n].0;
        let steps = (run / STEP).ceil().max(1.0) as u32;
        for k in 1..steps {
            let along = reach + run * f64::from(k) / f64::from(steps);
            outline.push([curr[0] + v[0] * along, curr[1] + v[1] * along]);
        }
    }
    (corners, outline)
}

fn perimeter(points: &[P]) -> f64 {
    points
        .iter()
        .enumerate()
        .map(|(i, a)| (a, points[(i + 1) % points.len()]))
        .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]))
        .sum()
}

fn centroid(points: &[P]) -> P {
    let n = points.len() as f64;
    let mean = [points.iter().map(|p| p[0]).sum::<f64>() / n, points.iter().map(|p| p[1]).sum::<f64>() / n];
    let area = area2(points) / 2.0;
    if area.abs() < 1e-9 {
        return mean;
    }
    let (mut cx, mut cy) = (0.0, 0.0);
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        let f = a[0] * b[1] - b[0] * a[1];
        cx += (a[0] + b[0]) * f;
        cy += (a[1] + b[1]) * f;
    }
    [cx / (6.0 * area), cy / (6.0 * area)]
}

/// The tile `params` describe. A cell the gap leaves nothing of is left out.
pub fn generate(params: Params) -> Tile {
    let seeds = seeds(params.seed, params.count);
    let inset = f64::from(params.gap.max(0.0)) / 2.0;
    let round = f64::from(params.round.clamp(0.0, 1.0));
    let mut cells = Vec::new();
    for index in 0..seeds.len() {
        let mut sharp = distinct(&voronoi_cell(&seeds, index, inset));
        if !valid(&sharp) {
            continue;
        }
        if area2(&sharp) < 0.0 {
            sharp.reverse();
        }
        let (corners, outline) = shaped(&sharp, round);
        if !valid(&outline) {
            continue;
        }
        let depth = (area2(&sharp) / perimeter(&sharp)) as f32;
        let centre = centroid(&outline);
        let polygon: Vec<Point> = outline.iter().map(|p| [p[0] as f32, p[1] as f32]).collect();
        let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &polygon {
            for axis in 0..2 {
                min[axis] = min[axis].min(p[axis]);
                max[axis] = max[axis].max(p[axis]);
            }
        }
        cells.push(Cell { corners, polygon, centroid: [centre[0] as f32, centre[1] as f32], min, max, depth });
    }
    Tile { cells }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOKS: [Params; 4] = [
        Params { seed: 4752, count: 28, gap: 4.0, round: 0.85 },
        Params { seed: 1, count: 6, gap: 10.0, round: 1.0 },
        Params { seed: 99, count: 64, gap: 0.0, round: 0.0 },
        Params { seed: 31337, count: 13, gap: 24.0, round: 0.4 },
    ];

    fn area(polygon: &[Point]) -> f64 {
        let n = polygon.len();
        (0..n)
            .map(|i| (polygon[i], polygon[(i + 1) % n]))
            .map(|(a, b)| f64::from(a[0]) * f64::from(b[1]) - f64::from(b[0]) * f64::from(a[1]))
            .sum::<f64>()
            .abs()
            / 2.0
    }

    #[test]
    fn the_generator_is_the_sources() {
        // mulberry32(4752)'s first three numbers, from a separate working of
        // the source's arithmetic (not from this code).
        let mut rng = Rng(4752);
        for expected in [0.631_929_343_100_637_2, 0.033_076_497_027_650_476, 0.174_453_860_847_279_43] {
            assert!((rng.next() - expected).abs() < 1e-15);
        }
    }

    #[test]
    fn every_cell_is_convex() {
        for params in LOOKS {
            let tile = generate(params);
            assert!(!tile.cells.is_empty());
            for cell in &tile.cells {
                let n = cell.polygon.len();
                assert!(n >= 3);
                let turns: Vec<f32> = (0..n)
                    .map(|i| (cell.polygon[i], cell.polygon[(i + 1) % n], cell.polygon[(i + 2) % n]))
                    .map(|(a, b, c)| (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]))
                    .collect();
                // Every turn the same way, but for rounding in a straight run.
                assert!(turns.iter().all(|&t| t > -1e-2) || turns.iter().all(|&t| t < 1e-2), "{params:?}: {turns:?}");
                // Its middle is inside its box.
                assert!(
                    (0..2).all(|axis| cell.min[axis] < cell.centroid[axis] && cell.centroid[axis] < cell.max[axis])
                );
            }
        }
    }

    #[test]
    fn the_cells_tile_the_plane() {
        // With no gap and sharp corners the cells cover the tile exactly once:
        // their areas add up to it.
        for (seed, count) in [(4752, 28), (7, 6), (12345, 40)] {
            let tile = generate(Params { seed, count, gap: 0.0, round: 0.0 });
            let total: f64 = tile.cells.iter().map(|cell| area(&cell.polygon)).sum();
            let whole = f64::from(WIDTH) * f64::from(HEIGHT);
            assert!((total - whole).abs() < whole * 1e-4, "seed {seed}: {total} of {whole}");
        }
        // And with a gap, no point of a cell is nearer another tile's seed
        // (or another seed of its own) than its own: repeated at any tile
        // offset, cells never overlap.
        for params in LOOKS {
            let seeds = seeds(params.seed, params.count);
            let tile = generate(params);
            assert_eq!(tile.cells.len(), seeds.len(), "{params:?} loses no cell");
            for (index, cell) in tile.cells.iter().enumerate() {
                let own = seeds[index];
                for p in &cell.polygon {
                    let to = |q: P| (f64::from(p[0]) - q[0]).hypot(f64::from(p[1]) - q[1]);
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            for q in &seeds {
                                let q =
                                    [q[0] + f64::from(dx) * f64::from(WIDTH), q[1] + f64::from(dy) * f64::from(HEIGHT)];
                                assert!(to(own) <= to(q) + 1e-2, "{params:?}, cell {index}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_seed_always_gives_the_same_tile() {
        let params = LOOKS[0];
        assert_eq!(generate(params), generate(params));
        assert_ne!(generate(params), generate(Params { seed: params.seed + 1, ..params }));
        assert_eq!(generate(params).cells.len(), 28);
    }

    #[test]
    fn the_hash_is_the_sources() {
        // From a separate working of `hashAssign`'s arithmetic (not this code).
        assert_eq!(assign(0, 0, 0, 1000), 711);
        assert_eq!(assign(1, 0, 0, 1000), 38);
        assert_eq!(assign(0, 1, 0, 1000), 48);
        assert_eq!(assign(-1, -1, 27, 1000), 341);
        assert_eq!(assign(3, -7, 12, 37), 9);
        assert_eq!(assign(-2_000_000, 5, 3, 7), 0);
        // Always a picture there is, and none is not a division by zero.
        assert!((0..500).all(|i| assign(i - 250, i * 3, (i % 28) as u32, 13) < 13));
        assert_eq!(assign(4, 4, 4, 0), 0);
        assert_eq!(assign(4, 4, 4, 1), 0);
    }

    #[test]
    fn the_cell_count_follows_a_small_folder() {
        assert_eq!(cell_count(28, 1000), 28);
        assert_eq!(cell_count(28, 28), 28);
        assert_eq!(cell_count(28, 12), 12);
        assert_eq!(cell_count(28, 3), FLOOR);
        assert_eq!(cell_count(28, 0), FLOOR);
        assert_eq!(cell_count(4, 1000), FLOOR);
        // Fewer cells are bigger cells: the tile's area is shared out.
        let cells = |pictures| generate(Params { count: cell_count(28, pictures), ..LOOKS[0] }).cells.len();
        assert_eq!(cells(1000), 28);
        assert_eq!(cells(12), 12);
        assert_eq!(cells(2), 6);
    }
}
