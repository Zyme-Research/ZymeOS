//! Where nodes go when nobody has put them anywhere, and where a wire's
//! ends are. Coordinates are the graph's own, in logical pixels at 100%;
//! the window's camera (`camera`) zooms and pans them onto the screen.
//!
//! The automatic layout is layered left to right by the longest path:
//! a folder that only feeds apps is in the first column, each app one
//! column past the furthest folder that feeds it, each output one past its
//! app. So a folder that's one app's output and another's input sits
//! between them and a chain reads left to right. An app with no input goes
//! where it would if something fed it (the apps' column), so apps and
//! folders keep to columns of their own. A cycle (an app reading its own
//! output) is broken where a depth-first walk first comes back on itself,
//! and the rest is laid out as usual.
//!
//! A folder inside another on the graph is joined to it by a containment
//! line ([`containment`]), which the layering never sees: only wires place
//! nodes, so the columns are the same with the lines or without.

use crate::graph::{Graph, Inside, Port, Side};

/// A node's size, the same for apps and folders.
pub const NODE_WIDTH: f32 = 184.0;
pub const NODE_HEIGHT: f32 = 52.0;
/// From one column's left edge to the next: a node and a 96px gap for the wires.
pub const COLUMN_PITCH: f32 = 280.0;
/// From one node's top to the next's in a column: a 32px gap.
pub const ROW_PITCH: f32 = 84.0;
/// Around the whole graph.
pub const MARGIN: f32 = 40.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// Each node's column, counted from 0 at the left.
pub fn columns(graph: &Graph) -> Vec<usize> {
    let count = graph.nodes.len();
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut fed = vec![false; count];
    for wire in &graph.wires {
        if !next[wire.from].contains(&wire.to) {
            next[wire.from].push(wire.to);
            fed[wire.to] = true;
        }
    }

    // A depth-first walk from the nodes nothing feeds, then (for a cycle
    // with no way in) from folders before apps, so a folder an app both
    // reads and writes sits before it. A wire back to a node still being
    // walked closes a cycle and is left out of the layering.
    let starts = (0..count)
        .filter(|&node| !fed[node])
        .chain((0..count).filter(|&node| !graph.nodes[node].is_app()))
        .chain(0..count);
    #[derive(Clone, Copy, PartialEq)]
    enum Seen {
        No,
        Walking,
        Done,
    }
    let mut seen = vec![Seen::No; count];
    let mut before: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut finished = Vec::with_capacity(count);
    for start in starts {
        if seen[start] != Seen::No {
            continue;
        }
        seen[start] = Seen::Walking;
        let mut stack = vec![(start, 0)];
        while let Some(top) = stack.last_mut() {
            let node = top.0;
            let Some(&to) = next[node].get(top.1) else {
                seen[node] = Seen::Done;
                finished.push(node);
                stack.pop();
                continue;
            };
            top.1 += 1;
            match seen[to] {
                Seen::Walking => {}
                Seen::Done => before[to].push(node),
                Seen::No => {
                    before[to].push(node);
                    seen[to] = Seen::Walking;
                    stack.push((to, 0));
                }
            }
        }
    }

    // Reversed, the order the walk finished in puts every kept wire's
    // start before its end.
    let mut column = vec![0; count];
    for &node in finished.iter().rev() {
        column[node] = match before[node].iter().map(|&from| column[from] + 1).max() {
            Some(after) => after,
            None => usize::from(graph.nodes[node].is_app()),
        };
    }
    let first = column.iter().copied().min().unwrap_or(0);
    column.iter_mut().for_each(|c| *c -= first);
    column
}

/// Every node's place. Within a column, nodes are in the order of the
/// average row of what they're wired to in the columns before (fewer
/// crossings), those wired to nothing before last, ties in the graph's
/// order (apps by slug, folders by path). Each column is evenly spaced and
/// centred on the tallest.
pub fn arrange(graph: &Graph) -> Vec<Point> {
    let column = columns(graph);
    let count = graph.nodes.len();
    let columns = column.iter().max().map_or(0, |last| last + 1);
    let mut row = vec![0; count];
    let mut stacks: Vec<Vec<usize>> = Vec::with_capacity(columns);
    for c in 0..columns {
        let mut members: Vec<(f32, usize)> = (0..count)
            .filter(|&node| column[node] == c)
            .map(|node| {
                let earlier: Vec<f32> = graph
                    .wires
                    .iter()
                    .filter_map(|wire| match () {
                        () if wire.to == node && column[wire.from] < c => Some(row[wire.from] as f32),
                        () if wire.from == node && column[wire.to] < c => Some(row[wire.to] as f32),
                        () => None,
                    })
                    .collect();
                let order =
                    if earlier.is_empty() { f32::INFINITY } else { earlier.iter().sum::<f32>() / earlier.len() as f32 };
                (order, node)
            })
            .collect();
        members.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (i, &(_, node)) in members.iter().enumerate() {
            row[node] = i;
        }
        stacks.push(members.into_iter().map(|(_, node)| node).collect());
    }

    let tallest = stacks.iter().map(Vec::len).max().unwrap_or(0);
    let mut points = vec![Point::default(); count];
    for (c, stack) in stacks.iter().enumerate() {
        let top = MARGIN + (tallest - stack.len()) as f32 * ROW_PITCH / 2.0;
        for (i, &node) in stack.iter().enumerate() {
            points[node] = Point { x: MARGIN + c as f32 * COLUMN_PITCH, y: top + i as f32 * ROW_PITCH };
        }
    }
    points
}

/// The middle of a port, for a node whose top left is at `node`.
pub fn port_point(node: Point, side: Side) -> Point {
    let x = match side {
        Side::Left => node.x,
        Side::Right => node.x + NODE_WIDTH,
    };
    Point { x, y: node.y + NODE_HEIGHT / 2.0 }
}

/// A wire from port to port: a cubic leaving and arriving level, as SVG
/// path commands relative to its box, and the box (top left, width,
/// height), which holds the whole curve.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    pub at: Point,
    pub width: f32,
    pub height: f32,
    pub commands: String,
}

/// How far past a node's edge a pointer still counts as over it at 100%:
/// a port sticks out by half its width.
pub const PORT_REACH: f32 = 8.0;

/// The node under `at`, the topmost (last drawn) where they overlap: where
/// a wire in flight would land. `reach` is how far past its left and right
/// edges still counts, in graph pixels (`Camera::reach`, which keeps a
/// port a target zoomed out).
pub fn hit(points: &[Point], at: Point, reach: f32) -> Option<usize> {
    points.iter().rposition(|node| {
        (node.x - reach..=node.x + NODE_WIDTH + reach).contains(&at.x)
            && (node.y..=node.y + NODE_HEIGHT).contains(&at.y)
    })
}

/// The curve between `start` and `end` on nodes placed at `points`.
pub fn curve(points: &[Point], start: Port, end: Port) -> Curve {
    curve_between(port_point(points[start.node], start.side), port_point(points[end.node], end.side))
}

/// The curve leaving `from` rightwards and arriving at `to` from the left:
/// between two ports, or a wire in flight between a port and the pointer.
pub fn curve_between(from: Point, to: Point) -> Curve {
    let ends = controls(from, to);
    // A cubic stays inside its four points; a pixel more for the stroke.
    let left = ends.iter().map(|p| p.x).fold(f32::INFINITY, f32::min) - 1.0;
    let top = ends.iter().map(|p| p.y).fold(f32::INFINITY, f32::min) - 1.0;
    let right = ends.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max) + 1.0;
    let bottom = ends.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max) + 1.0;
    let [a, b, c, d] = ends.map(|p| (p.x - left, p.y - top));
    Curve {
        at: Point { x: left, y: top },
        width: right - left,
        height: bottom - top,
        commands: format!(
            "M {:.1} {:.1} C {:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
            a.0, a.1, b.0, b.1, c.0, c.1, d.0, d.1
        ),
    }
}

/// The cubic's four points from `from` to `to`, leaving and arriving level.
fn controls(from: Point, to: Point) -> [Point; 4] {
    // Bends at least a little even when the ends are close or the wire runs
    // backwards (a broken cycle, or a node dragged past another).
    let pull = ((to.x - from.x).abs() / 2.0).max(48.0);
    [from, Point { x: from.x + pull, y: from.y }, Point { x: to.x - pull, y: to.y }, to]
}

/// A containment line's dots, along it: 2px drawn in every 6px, in the
/// graph's pixels, so they scale with the zoom as a wire's bends do.
const DOT: f32 = 2.0;
const DOT_PITCH: f32 = 6.0;
/// A skipped child's line is broken at the parent's end: it stops this far
/// short of the parent's box, at a bar across it this long, so skipped and
/// read can be told apart without hovering.
const BREAK: f32 = 8.0;
const BAR: f32 = 8.0;

/// The middle of a node whose top left is at `node`.
fn middle(node: Point) -> Point {
    Point { x: node.x + NODE_WIDTH / 2.0, y: node.y + NODE_HEIGHT / 2.0 }
}

/// Where the straight line from `from`, a node's middle, toward `toward`
/// leaves that node's box; None if `toward` is inside the box.
fn leaving(from: Point, toward: Point) -> Option<Point> {
    let (dx, dy) = (toward.x - from.x, toward.y - from.y);
    let across = |half: f32, d: f32| if d == 0.0 { f32::INFINITY } else { half / d.abs() };
    let t = across(NODE_WIDTH / 2.0, dx).min(across(NODE_HEIGHT / 2.0, dy));
    (t < 1.0).then_some(Point { x: from.x + t * dx, y: from.y + t * dy })
}

/// Where `inside`'s containment line runs, between its nodes' middles but
/// only where no box covers it: from the parent's edge to the child's.
/// None while the boxes overlap: there's nothing between them to draw.
pub fn containment_ends(points: &[Point], inside: &Inside) -> Option<(Point, Point)> {
    let (parent, child) = (middle(points[inside.parent]), middle(points[inside.child]));
    let (from, to) = (leaving(parent, child)?, leaving(child, parent)?);
    // Boxes that overlap with neither middle inside the other: the two
    // edges cross over, and the line would run backwards.
    let forwards = (to.x - from.x) * (child.x - parent.x) + (to.y - from.y) * (child.y - parent.y);
    (forwards > 0.0).then_some((from, to))
}

/// `inside`'s containment line as drawn: a dotted hairline, straight from
/// the parent's edge to the child's, broken and barred at the parent's end
/// when the parent's readers skip the child. Boxed as a wire is, its
/// commands relative to its box. None while the boxes overlap.
pub fn containment(points: &[Point], inside: &Inside) -> Option<Curve> {
    let (from, to) = containment_ends(points, inside)?;
    let length = ((to.x - from.x).powi(2) + (to.y - from.y).powi(2)).sqrt();
    let (ux, uy) = ((to.x - from.x) / length, (to.y - from.y) / length);
    let along = |d: f32| Point { x: from.x + d * ux, y: from.y + d * uy };
    let mut strokes = Vec::new();
    let mut d = 0.0;
    if inside.skipped {
        let mark = along(BREAK);
        let (px, py) = (-uy * BAR / 2.0, ux * BAR / 2.0);
        strokes.push((Point { x: mark.x - px, y: mark.y - py }, Point { x: mark.x + px, y: mark.y + py }));
        d = BREAK + DOT_PITCH / 2.0;
    }
    while d < length {
        strokes.push((along(d), along((d + DOT).min(length))));
        d += DOT_PITCH;
    }
    let ends = strokes.iter().flat_map(|&(a, b)| [a, b]);
    let left = ends.clone().map(|p| p.x).fold(f32::INFINITY, f32::min) - 1.0;
    let top = ends.clone().map(|p| p.y).fold(f32::INFINITY, f32::min) - 1.0;
    let right = ends.clone().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max) + 1.0;
    let bottom = ends.map(|p| p.y).fold(f32::NEG_INFINITY, f32::max) + 1.0;
    let commands = strokes
        .iter()
        .map(|(a, b)| format!("M {:.1} {:.1} L {:.1} {:.1}", a.x - left, a.y - top, b.x - left, b.y - top))
        .collect::<Vec<_>>()
        .join(" ");
    Some(Curve { at: Point { x: left, y: top }, width: right - left, height: bottom - top, commands })
}

/// How far `at` is from `inside`'s containment line, in graph pixels, for
/// hovering it; None while it isn't drawn.
pub fn containment_distance(points: &[Point], inside: &Inside, at: Point) -> Option<f32> {
    let (from, to) = containment_ends(points, inside)?;
    Some(segment_distance(from, to, at))
}

/// How far a click may land from a wire, on the screen, and still pick it:
/// a hairline is too thin to hit exactly.
pub const WIRE_REACH: f32 = 6.0;

/// How far `at` is from the wire between `start` and `end` on nodes placed
/// at `points`, in graph pixels: the cubic walked as 32 straight steps,
/// which a hairline at any zoom can't tell from the curve.
pub fn wire_distance(points: &[Point], start: Port, end: Port, at: Point) -> f32 {
    let [a, b, c, d] = controls(port_point(points[start.node], start.side), port_point(points[end.node], end.side));
    let along = |t: f32| {
        let u = 1.0 - t;
        let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        Point { x: w0 * a.x + w1 * b.x + w2 * c.x + w3 * d.x, y: w0 * a.y + w1 * b.y + w2 * c.y + w3 * d.y }
    };
    const STEPS: u16 = 32;
    let mut nearest = f32::INFINITY;
    let mut last = a;
    for step in 1..=STEPS {
        let next = along(f32::from(step) / f32::from(STEPS));
        nearest = nearest.min(segment_distance(last, next, at));
        last = next;
    }
    nearest
}

/// How far `at` is from the straight segment `a`–`b`.
fn segment_distance(a: Point, b: Point, at: Point) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 { (((at.x - a.x) * dx + (at.y - a.y) * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
    let (x, y) = (a.x + t * dx - at.x, a.y + t * dy - at.y);
    (x * x + y * y).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::NodeKey;
    use crate::graph::tests::{entries, find, real};

    fn column_of(graph: &Graph, layers: &[usize], key: NodeKey) -> usize {
        layers[find(graph, &key).expect("a node")]
    }

    fn app(slug: &str) -> NodeKey {
        NodeKey::App(slug.into())
    }

    fn folder(path: &str) -> NodeKey {
        NodeKey::Folder(path.into())
    }

    #[test]
    fn a_chain_reads_left_to_right() {
        let graph = real(
            &entries(&[
                ("promise", Some("/Zyme"), "/Zyme/Promise"),
                ("other", Some("/Zyme/Promise"), "/Zyme/Other"),
                ("brush-designer", None, "/brushes"),
                ("late", Some("/Zyme"), "/Zyme/Late"),
            ]),
            None,
        );
        let layers = columns(&graph);
        assert_eq!(column_of(&graph, &layers, folder("/Zyme")), 0);
        assert_eq!(column_of(&graph, &layers, app("promise")), 1);
        assert_eq!(column_of(&graph, &layers, folder("/Zyme/Promise")), 2);
        assert_eq!(column_of(&graph, &layers, app("other")), 3);
        assert_eq!(column_of(&graph, &layers, folder("/Zyme/Other")), 4);
        // No input: with the apps, its output with the outputs.
        assert_eq!(column_of(&graph, &layers, app("brush-designer")), 1);
        assert_eq!(column_of(&graph, &layers, folder("/brushes")), 2);
        assert_eq!(column_of(&graph, &layers, app("late")), 1);

        // Evenly spaced columns and rows; one-node columns centred on the tallest.
        let points = arrange(&graph);
        let at = |key: NodeKey| points[find(&graph, &key).expect("node")];
        assert_eq!(at(folder("/Zyme")).x, MARGIN);
        assert_eq!(at(app("promise")).x, MARGIN + COLUMN_PITCH);
        assert_eq!(at(app("other")).x, MARGIN + 3.0 * COLUMN_PITCH);
        // Fed apps first, in slug order (late before promise), the unfed last.
        assert_eq!(at(app("late")).y, MARGIN);
        assert_eq!(at(app("promise")).y, MARGIN + ROW_PITCH);
        assert_eq!(at(app("brush-designer")).y, MARGIN + 2.0 * ROW_PITCH);
        assert_eq!(at(folder("/Zyme")).y, MARGIN + ROW_PITCH, "centred on the three apps");
        assert_eq!(at(app("other")).y, MARGIN + ROW_PITCH);
    }

    #[test]
    fn a_cycle_is_broken_not_hung() {
        // Promise reads its own output.
        let graph = real(&entries(&[("promise", Some("/loop"), "/loop")]), None);
        let layers = columns(&graph);
        assert_eq!(column_of(&graph, &layers, folder("/loop")), 0);
        assert_eq!(column_of(&graph, &layers, app("promise")), 1);

        // A longer loop, with a way in, and the rest still laid out.
        let graph = real(
            &entries(&[
                ("a", Some("/start"), "/x"),
                ("b", Some("/x"), "/y"),
                ("c", Some("/y"), "/start"),
                ("d", None, "/d"),
            ]),
            None,
        );
        let layers = columns(&graph);
        let order: Vec<usize> = [folder("/start"), app("a"), folder("/x"), app("b"), folder("/y"), app("c")]
            .map(|key| column_of(&graph, &layers, key))
            .to_vec();
        assert_eq!(order, [0, 1, 2, 3, 4, 5]);
        assert_eq!(column_of(&graph, &layers, app("d")), 1);
        assert_eq!(arrange(&graph).len(), graph.nodes.len());
    }

    #[test]
    fn a_pointer_hits_the_topmost_node_ports_included() {
        let points = [Point { x: 0.0, y: 0.0 }, Point { x: 100.0, y: 20.0 }];
        assert_eq!(hit(&points, Point { x: 10.0, y: 10.0 }, PORT_REACH), Some(0));
        assert_eq!(hit(&points, Point { x: 120.0, y: 30.0 }, PORT_REACH), Some(1), "the later one is drawn on top");
        assert_eq!(hit(&points, Point { x: -6.0, y: NODE_HEIGHT / 2.0 }, PORT_REACH), Some(0), "on its left port");
        assert_eq!(hit(&points, Point { x: 10.0, y: NODE_HEIGHT + 1.0 }, PORT_REACH), None);
        assert_eq!(hit(&points, Point { x: 500.0, y: 10.0 }, PORT_REACH), None);
    }

    #[test]
    fn nothing_lays_out_as_nothing() {
        assert!(arrange(&Graph::default()).is_empty());
    }

    #[test]
    fn a_curve_runs_port_to_port_inside_its_box() {
        let points = [Point { x: 0.0, y: 0.0 }, Point { x: 300.0, y: 100.0 }];
        let curve = curve(&points, Port { node: 0, side: Side::Right }, Port { node: 1, side: Side::Left });
        assert_eq!(curve.at, Point { x: NODE_WIDTH - 1.0, y: NODE_HEIGHT / 2.0 - 1.0 });
        assert_eq!(curve.width, 300.0 - NODE_WIDTH + 2.0);
        assert_eq!(curve.height, 102.0);
        assert!(curve.commands.starts_with("M 1.0 1.0 C "), "{}", curve.commands);
        assert!(curve.commands.ends_with(&format!("{:.1} 101.0", 300.0 - NODE_WIDTH + 1.0)), "{}", curve.commands);
    }

    /// Where Slint 1.18 draws the point (`x`, `y`) of a Path's viewbox
    /// (`vw` by `vh`, at 0, 0) in a box `w` by `h` with a `stroke`-wide
    /// line: `Path::fitted_path_events` fits the viewbox into the box less
    /// the stroke, then moves it half a stroke in; lyon's `fit_box` scales
    /// by the smaller ratio both ways for `contain` (else each its own,
    /// `fill`) and centres it.
    fn drawn(x: f32, y: f32, (vw, vh): (f32, f32), (w, h): (f32, f32), stroke: f32, contain: bool) -> Point {
        let (bw, bh) = ((w - stroke).max(0.0), (h - stroke).max(0.0));
        let (mut sx, mut sy) = (bw / vw, bh / vh);
        if contain {
            sx = sx.min(sy);
            sy = sx;
        }
        Point { x: (x - vw / 2.0) * sx + bw / 2.0 + stroke / 2.0, y: (y - vh / 2.0) * sy + bh / 2.0 + stroke / 2.0 }
    }

    /// A curve's two ends, in its box, read back from its path commands.
    fn ends(curve: &Curve) -> [Point; 2] {
        let numbers: Vec<f32> = curve.commands.split(' ').filter_map(|word| word.parse().ok()).collect();
        let (n, last) = (numbers.len(), numbers.len() - 2);
        assert_eq!(n, 8, "{}", curve.commands);
        [Point { x: numbers[0], y: numbers[1] }, Point { x: numbers[last], y: numbers[last + 1] }]
    }

    #[test]
    fn a_wire_is_drawn_from_port_middle_to_port_middle_at_any_zoom() {
        // As `ui/app.slint` boxes a wire: its own box zoomed, a hairline
        // more each way, half before it, the viewbox the wire's, `fill`.
        let stroke = 1.0;
        // Level (an app and its output in one row: the box is 2px tall),
        // a little off level, and steep.
        for to in [Point { x: 280.0, y: 0.0 }, Point { x: 280.0, y: 3.0 }, Point { x: 280.0, y: 336.0 }] {
            let points = [Point { x: 0.0, y: 0.0 }, to];
            let (start, end) = (Port { node: 0, side: Side::Right }, Port { node: 1, side: Side::Left });
            let wire = curve(&points, start, end);
            let ports = [port_point(points[0], Side::Right), port_point(points[1], Side::Left)];
            for zoom in [0.25, 0.6, 1.0, 1.5, 3.0] {
                let at = Point { x: wire.at.x * zoom - stroke / 2.0, y: wire.at.y * zoom - stroke / 2.0 };
                let size = (wire.width * zoom + stroke, wire.height * zoom + stroke);
                for (end, port) in ends(&wire).into_iter().zip(ports) {
                    let on = drawn(end.x, end.y, (wire.width, wire.height), size, stroke, false);
                    let screen = Point { x: at.x + on.x, y: at.y + on.y };
                    let (dx, dy) = (screen.x - port.x * zoom, screen.y - port.y * zoom);
                    assert!(dx.abs() < 0.06 && dy.abs() < 0.06, "zoom {zoom}, to {to:?}: {dx}, {dy} off");
                }
            }
        }

        // The gap [272] saw: boxed at the wire's own size and `contain`,
        // a level wire at 100% scales by half and stops a quarter of its
        // length short of each port.
        let points = [Point { x: 0.0, y: 0.0 }, Point { x: 280.0, y: 0.0 }];
        let wire = curve(&points, Port { node: 0, side: Side::Right }, Port { node: 1, side: Side::Left });
        let [start, _] = ends(&wire);
        let on = drawn(start.x, start.y, (wire.width, wire.height), (wire.width, wire.height), stroke, true);
        assert!(on.x - start.x > 20.0, "{on:?}");
    }

    #[test]
    fn a_containment_line_runs_edge_to_edge_and_a_skipped_one_is_broken() {
        // The parent above, the child below in the same column.
        let points = [Point { x: 0.0, y: 0.0 }, Point { x: 0.0, y: 2.0 * ROW_PITCH }];
        let read = Inside { child: 1, parent: 0, skipped: false, why: String::new() };
        let (from, to) = containment_ends(&points, &read).expect("drawn");
        assert_eq!(from, Point { x: NODE_WIDTH / 2.0, y: NODE_HEIGHT }, "the parent's bottom edge");
        assert_eq!(to, Point { x: NODE_WIDTH / 2.0, y: 2.0 * ROW_PITCH }, "the child's top edge");
        let line = containment(&points, &read).expect("drawn");
        assert!(line.commands.starts_with("M 1.0 1.0 L 1.0 3.0"), "dotted from the parent's edge: {}", line.commands);
        // Skipped: a bar across it, a break short of the parent's edge.
        let skipped = Inside { skipped: true, why: "it is Promise's output".into(), ..read.clone() };
        let line = containment(&points, &skipped).expect("drawn");
        let bar = format!("M {:.1} 1.0 L 1.0 1.0 M {:.1} {:.1} ", BAR + 1.0, BAR / 2.0 + 1.0, DOT_PITCH / 2.0 + 1.0);
        assert!(line.commands.starts_with(&bar), "the bar, then the dots after a break: {}", line.commands);
        assert_eq!(line.at, Point { x: NODE_WIDTH / 2.0 - BAR / 2.0 - 1.0, y: NODE_HEIGHT + BREAK - 1.0 });
        // Hovered along it, not off to the side.
        let half = Point { x: NODE_WIDTH / 2.0 + 3.0, y: ROW_PITCH };
        assert!(containment_distance(&points, &read, half).expect("drawn") < WIRE_REACH);
        assert!(containment_distance(&points, &read, Point { x: 0.0, y: ROW_PITCH }).expect("drawn") > WIRE_REACH);
        // Boxes overlapping: nothing between them to draw.
        let over = [Point { x: 0.0, y: 0.0 }, Point { x: 20.0, y: 10.0 }];
        assert!(containment(&over, &read).is_none());
    }

    #[test]
    fn containment_lines_leave_the_layout_alone() {
        let joined = entries(&[("z", Some("/h/Zyme"), "/h/Z"), ("promise", Some("/h/Zyme"), "/h/Zyme/Promise")]);
        let graph = real(&joined, None);
        assert_eq!(graph.inside.len(), 1);
        let bare = Graph { inside: Vec::new(), ..graph.clone() };
        assert_eq!(arrange(&graph), arrange(&bare));
    }

    #[test]
    fn a_click_near_a_wire_is_measured_along_its_curve() {
        let points = [Point { x: 0.0, y: 0.0 }, Point { x: 400.0, y: 200.0 }];
        let (start, end) = (Port { node: 0, side: Side::Right }, Port { node: 1, side: Side::Left });
        let (a, b) = (port_point(points[0], Side::Right), port_point(points[1], Side::Left));
        // Its ends and its middle are on it; the middle of the straight
        // line between the ends is too, the curve being symmetrical.
        for on in [a, b, Point { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0 }] {
            assert!(wire_distance(&points, start, end, on) < 0.5, "{on:?}");
        }
        // Leaving level: just past the start, it's still at the port's height.
        let level = Point { x: a.x + 10.0, y: a.y + WIRE_REACH - 1.0 };
        assert!(wire_distance(&points, start, end, level) < WIRE_REACH);
        // Off to the side: far.
        assert!(wire_distance(&points, start, end, Point { x: a.x + 10.0, y: a.y + 60.0 }) > WIRE_REACH);
    }
}
