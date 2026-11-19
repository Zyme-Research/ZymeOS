//! How far a point is inside a cell's outline, and which way is in: what
//! each pixel works out for itself in `cells.wgsl` (its `outline` is this
//! arithmetic again, as its lens is `lens.rs`'s), so the rim is lit from the
//! outline's own shape and not from a mesh's triangles. No GPU here: the
//! picker asks the same question, and the tests are of this.
//!
//! A cell's outline is its straight edges joined by the arcs that round its
//! corners. The plane inside it divides among them: each edge has the strip
//! square to it between its two arcs' centres, each arc the wedge its centre
//! opens toward its corner. In a strip the distance is to the edge's line; in
//! a wedge it's the arc's radius less the distance to its centre. Where a
//! strip meets a wedge the two agree, in distance and in direction, so
//! nothing shows there.

use crate::tile::Point;

/// One corner of a cell, with the edge that leaves it for the next corner.
/// Corners go round the way that makes `[-normal.y, normal.x]` the edge's
/// direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    /// The edge's normal, one long, pointing out of the cell.
    pub normal: Point,
    /// Inside the edge's line, `dot(p, normal) <= limit`.
    pub limit: f32,
    /// The arc that rounds the corner: its centre and radius. A sharp
    /// corner is its own centre, radius 0.
    pub centre: Point,
    pub radius: f32,
}

/// What a point is nearest to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Near {
    /// How far inside the outline, in tile units; negative outside.
    pub distance: f32,
    /// The way in from the nearest part of the outline, one long (nothing at
    /// an arc's very centre).
    pub inward: Point,
    /// The way in as the emboss lights it: `inward` eased, over about `soft`
    /// tile units, across the lines where the nearest part changes, so a
    /// wide rim has no ridge where two edges' slopes meet. Every edge's way
    /// in is weighed by how near its line is, and inside a wedge the arc's
    /// joins them as their lines fall behind it. At most one long; shorter
    /// where opposite slopes meet.
    pub slope: Point,
    /// How far inside as the emboss measures its rim: `distance` eased the
    /// same way (the smooth least of the same weights), so the rim's inner
    /// edge turns a corner in a curve and not at a point. Never more than
    /// `distance`, and the same wherever one edge or arc is much the nearest.
    pub eased: f32,
}

fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

/// The direction an edge runs in, from its outward normal.
fn along(normal: Point) -> Point {
    [-normal[1], normal[0]]
}

/// How wide the easing of [`Near::slope`] is, as a share of the rim's depth.
pub const SOFT: f32 = 0.25;

/// The nearest of `corners`' outline to `p`.
pub fn near(corners: &[Corner], p: Point, soft: f32) -> Near {
    let mut best = Near { distance: f32::MAX, inward: [0.0; 2], slope: [0.0; 2], eased: f32::MIN };
    let Some(last) = corners.last() else { return Near { distance: f32::MIN, ..best } };
    let soft = soft.max(1e-3);
    // The nearest edge's line, should no strip or wedge claim the point (a
    // point on a boundary, by rounding).
    let mut plain = (f32::MAX, [0.0; 2]);
    let (mut sum, mut total) = ([0.0f32; 2], 0.0f32);
    let weight = |distance: f32| (-(distance / soft).clamp(-30.0, 60.0)).exp();
    // The edge before: the way it runs, and how far inside its line.
    let mut before = (along(last.normal), last.limit - dot(p, last.normal));
    for (index, corner) in corners.iter().enumerate() {
        let next = corners[(index + 1) % corners.len()];
        let run = along(corner.normal);
        let rel = [p[0] - corner.centre[0], p[1] - corner.centre[1]];
        let line = corner.limit - dot(p, corner.normal);
        let straight = [-corner.normal[0], -corner.normal[1]];
        if line < plain.0 {
            plain = (line, straight);
        }
        let heavy = weight(line);
        sum = [sum[0] + straight[0] * heavy, sum[1] + straight[1] * heavy];
        total += heavy;
        let piece = if dot(rel, run) >= 0.0 {
            // Past this corner's arc: the edge's, if short of the next one's.
            (dot([p[0] - next.centre[0], p[1] - next.centre[1]], run) <= 0.0).then_some((line, straight))
        } else if dot(rel, before.0) > 0.0 {
            // Between the two edges' ends: the arc's.
            let far = rel[0].hypot(rel[1]);
            let inward = if far > 1e-6 { [-rel[0] / far, -rel[1] / far] } else { [0.0; 2] };
            let arc = corner.radius - far;
            // Its slope counts as its two edges' lines fall behind it: not
            // at all where it meets either, or at its own centre.
            let behind = |line: f32| 1.0 - (-(line - arc).max(0.0) / soft).exp();
            let heavy = weight(arc) * behind(before.1) * behind(line);
            sum = [sum[0] + inward[0] * heavy, sum[1] + inward[1] * heavy];
            total += heavy;
            Some((arc, inward))
        } else {
            None
        };
        if let Some((distance, inward)) = piece
            && distance < best.distance
        {
            (best.distance, best.inward) = (distance, inward);
        }
        before = (run, line);
    }
    if best.distance == f32::MAX {
        (best.distance, best.inward) = plain;
    }
    best.slope = [sum[0] / total, sum[1] / total];
    best.eased = -soft * total.ln();
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{Params, generate, shaped};

    /// A 100 × 60 box, its corners rounded `round` of the way.
    fn boxed(round: f64) -> Vec<Corner> {
        shaped(&[[0.0, 0.0], [100.0, 0.0], [100.0, 60.0], [0.0, 60.0]], round).0
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    fn points_close(a: Point, b: Point) -> bool {
        close(a[0], b[0]) && close(a[1], b[1])
    }

    #[test]
    fn a_sharp_box_at_its_edge_corner_and_centre() {
        let corners = boxed(0.0);
        assert_eq!(corners.len(), 4);
        // The centre is half the short side from the two long edges.
        assert!(close(near(&corners, [50.0, 30.0], 1.0).distance, 30.0));
        // On an edge, and just inside and outside it: the way in is square
        // to the edge.
        for (p, distance, inward) in [
            ([50.0, 0.0], 0.0, [0.0, 1.0]),
            ([50.0, 7.0], 7.0, [0.0, 1.0]),
            ([50.0, -2.0], -2.0, [0.0, 1.0]),
            ([100.0, 30.0], 0.0, [-1.0, 0.0]),
            ([4.0, 30.0], 4.0, [1.0, 0.0]),
            ([70.0, 55.0], 5.0, [0.0, -1.0]),
        ] {
            let found = near(&corners, p, 1.0);
            assert!(close(found.distance, distance), "{p:?}: {found:?}");
            assert!(points_close(found.inward, inward), "{p:?}: {found:?}");
        }
        // The corner itself, and beyond it: the distance is to the corner,
        // not to either edge's line.
        assert!(close(near(&corners, [0.0, 0.0], 1.0).distance, 0.0));
        let beyond = near(&corners, [-3.0, -4.0], 1.0);
        assert!(close(beyond.distance, -5.0), "{beyond:?}");
        assert!(points_close(beyond.inward, [0.6, 0.8]));
        let beyond = near(&corners, [112.0, 65.0], 1.0);
        assert!(close(beyond.distance, -13.0), "{beyond:?}");
    }

    #[test]
    fn a_round_box_at_its_edge_corner_and_centre() {
        // Fully round: each arc starts half the short side (30) from its
        // corner, and at a right angle its radius is that too.
        let corners = boxed(1.0);
        assert!(corners.iter().all(|corner| close(corner.radius, 30.0)));
        assert!(points_close(corners[0].centre, [30.0, 30.0]));
        assert!(points_close(corners[2].centre, [70.0, 30.0]));
        assert!(close(near(&corners, [50.0, 30.0], 1.0).distance, 30.0));
        assert!(close(near(&corners, [50.0, 0.0], 1.0).distance, 0.0));
        // The box's corner is outside now, by the diagonal less the radius.
        let corner = near(&corners, [0.0, 0.0], 1.0);
        assert!(close(corner.distance, 30.0 - 30.0 * 2.0f32.sqrt()), "{corner:?}");
        assert!(points_close(corner.inward, [0.5f32.sqrt(), 0.5f32.sqrt()]));
        // On the arc, the distance is nothing and the way in is to its centre.
        let on = [30.0 - 30.0 * 0.6, 30.0 - 30.0 * 0.8];
        let found = near(&corners, on, 1.0);
        assert!(close(found.distance, 0.0), "{found:?}");
        assert!(points_close(found.inward, [0.6, 0.8]));
        // Where the arc meets the edge the two agree: nothing jumps.
        let (arc, edge) = (near(&corners, [29.999, 5.0], 1.0), near(&corners, [30.001, 5.0], 1.0));
        assert!(close(arc.distance, edge.distance) && points_close(arc.inward, edge.inward), "{arc:?} {edge:?}");
        // Half round: a 15 radius, centred 15 in.
        let corners = boxed(0.5);
        assert!(close(corners[0].radius, 15.0) && points_close(corners[0].centre, [15.0, 15.0]));
        assert!(close(near(&corners, [0.0, 0.0], 1.0).distance, 15.0 - 15.0 * 2.0f32.sqrt()));
    }

    /// The distance from `p` to the nearest of `polygon`'s sides.
    fn to_sides(polygon: &[Point], p: Point) -> f32 {
        let n = polygon.len();
        (0..n)
            .map(|i| {
                let (a, b) = (polygon[i], polygon[(i + 1) % n]);
                let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
                let t = (dot(ap, ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
                (ap[0] - ab[0] * t).hypot(ap[1] - ab[1] * t)
            })
            .fold(f32::MAX, f32::min)
    }

    #[test]
    fn the_distance_is_to_the_outline_everywhere_in_a_cell() {
        // Against the outline's own points, joined: a pixel's distance is
        // to the nearest of their sides, to within what steps round an arc
        // leave.
        for params in [
            Params { seed: 4752, count: 28, gap: 4.0, round: 0.85 },
            Params { seed: 1, count: 6, gap: 10.0, round: 1.0 },
            Params { seed: 99, count: 64, gap: 0.0, round: 0.0 },
            Params { seed: 31337, count: 13, gap: 24.0, round: 0.4 },
        ] {
            let mut inside = 0;
            for cell in &generate(params).cells {
                for step in 0..400 {
                    let (i, j) = ((step % 20) as f32 + 0.5, (step / 20) as f32 + 0.5);
                    let p = [
                        cell.min[0] - 6.0 + (cell.max[0] - cell.min[0] + 12.0) * i / 20.0,
                        cell.min[1] - 6.0 + (cell.max[1] - cell.min[1] + 12.0) * j / 20.0,
                    ];
                    let found = near(&cell.corners, p, 1.0);
                    let expected = to_sides(&cell.polygon, p);
                    // The points cut at most 0.05 inside an arc.
                    let slack = 0.08;
                    assert!(
                        (found.distance.abs() - expected).abs() < slack,
                        "{params:?} at {p:?}: {found:?}, {expected} from the points"
                    );
                    assert_eq!(found.distance >= 0.0, cell.holds(p));
                    if found.distance > 0.0 {
                        inside += 1;
                        let length = found.inward[0].hypot(found.inward[1]);
                        assert!((length - 1.0).abs() < 1e-3 || length == 0.0);
                        assert!(found.slope[0].hypot(found.slope[1]) < 1.0 + 1e-3);
                        assert!(found.eased <= found.distance + 1e-3, "{p:?}: {found:?}");
                    }
                }
            }
            assert!(inside > 1000, "{params:?}: {inside} points inside");
        }
    }

    #[test]
    fn the_way_in_turns_without_a_step() {
        // Round the default look's cells just inside their rims, the way in
        // never jumps: no facet. (A fan lit a triangle at a time jumped at
        // every spoke.)
        let tile = generate(Params { seed: 4752, count: 28, gap: 4.0, round: 0.85 });
        for cell in &tile.cells {
            let soft = SOFT * 0.18 * cell.depth;
            let rim: Vec<Point> = (0..4000)
                .filter_map(|step| {
                    // A ring of points 2 units inside the outline, found by
                    // walking in from outside along a ray from the middle.
                    let angle = step as f32 / 4000.0 * std::f32::consts::TAU;
                    let ray = [angle.cos(), angle.sin()];
                    let (mut lo, mut hi) = (0.0f32, 400.0f32);
                    for _ in 0..40 {
                        let mid = (lo + hi) / 2.0;
                        let p = [cell.centroid[0] + ray[0] * mid, cell.centroid[1] + ray[1] * mid];
                        if near(&cell.corners, p, 1.0).distance > 2.0 { lo = mid } else { hi = mid }
                    }
                    (lo > 0.0).then(|| [cell.centroid[0] + ray[0] * lo, cell.centroid[1] + ray[1] * lo])
                })
                .collect();
            assert!(rim.len() > 3900);
            for pair in rim.windows(2) {
                let (a, b) = (near(&cell.corners, pair[0], soft), near(&cell.corners, pair[1], soft));
                let turned = (a.slope[0] - b.slope[0]).hypot(a.slope[1] - b.slope[1]);
                assert!(turned < 0.2, "{:?} to {:?}: {a:?}, {b:?}", pair[0], pair[1]);
                let apart = (pair[0][0] - pair[1][0]).hypot(pair[0][1] - pair[1][1]);
                assert!((a.eased - b.eased).abs() <= apart + 1e-3, "the rim's measure has no step either");
            }
        }
    }

    #[test]
    fn a_ridge_between_two_slopes_is_eased() {
        // A sharp box's corner: on the line where its two edges are equally
        // near, the nearest is one or the other, but the lit slope is their
        // mean, and to either side it turns over about `soft`.
        let corners = boxed(0.0);
        let on = near(&corners, [10.0, 10.0], 2.0);
        assert!(points_close(on.slope, [0.5, 0.5]));
        let beside = near(&corners, [10.5, 10.0], 2.0);
        assert!(beside.slope[1] > 0.5 && beside.slope[1] < 0.6 && points_close(beside.inward, [0.0, 1.0]));
        let far = near(&corners, [10.0, 30.0], 2.0);
        assert!(points_close(far.slope, [1.0, 0.0]));
        // The rim's measure is eased with it: on the ridge, where two edges
        // are as near as each other, it's less by `soft · ln 2` (a rounded
        // corner in the rim's inner edge); away from it, it's the distance.
        assert!(close(on.distance, 10.0) && close(on.eased, 10.0 - 2.0 * 2.0f32.ln()));
        assert!(close(far.distance, 10.0) && close(far.eased, 10.0));
        // Round a corner's arc it's the arc's own.
        let round = near(&boxed(1.0), [12.0, 12.0], 0.5);
        assert!(close(round.eased, round.distance) && close(round.distance, 30.0 - 18.0 * 2.0f32.sqrt()));
        // No cell at all holds nothing.
        assert!(near(&[], [0.0, 0.0], 1.0).distance < 0.0);
    }
}
