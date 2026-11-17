//! Where the graph sits in the window and how large: the canvas apps'
//! camera (`zyme_canvas::camera`, `core/app-feel.md` §3.1) on a plane with
//! no edge, as Viz's is. Its wheel-and-drag core is theirs (the wheel rate
//! and step cap, zoom toward the cursor, a pan that follows the hand from
//! the press); what differs is that a plain wheel pans (a graph is scrolled
//! round, there's no brush to keep it from), there's no page to keep in
//! view (no soft clamp), and a fit frames the nodes, never past 100%.
//!
//! The camera changes only how the graph is drawn and how the pointer is
//! read: nodes keep their places in the graph's own coordinates
//! (`layout`), so where they're put is the same at any zoom.
//!
//! Plain Rust, no Slint. Screen points are logical pixels from the graph
//! view's top left; graph points are the layout's.

use serde::{Deserialize, Serialize};
use zyme_canvas::camera;

use crate::layout::{self, Point};

/// The zoom range, in screen pixels per graph pixel: far enough out to see
/// a few dozen apps at once, near enough in to read a long path.
pub const MIN_ZOOM: f32 = 0.2;
pub const MAX_ZOOM: f32 = 2.0;

/// Below this zoom a folder's path (mono `text-xs`, 11px at 100%) is under
/// 8px and can't be read: it hides, and the name stays.
pub const PATHS_FROM: f32 = 0.7;

/// A fit fills this much of the view, as the canvas's does.
const FIT: f32 = 0.9;

/// A port reaches at least this far past a node's edge on the screen, in
/// pixels, however far out the view is: it stays a target.
const MIN_REACH: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub zoom: f32,
    /// Where the graph's origin is in the view.
    pub pan: [f32; 2],
}

impl Default for Camera {
    fn default() -> Self {
        Camera { zoom: 1.0, pan: [0.0, 0.0] }
    }
}

impl Camera {
    /// One read from `nodes.json`, kept only if it can be: a zoom out of
    /// range is brought into it, and anything not a number is the default.
    pub fn sane(self) -> Camera {
        if self.zoom.is_finite() && self.pan.iter().all(|p| p.is_finite()) {
            Camera { zoom: self.zoom.clamp(MIN_ZOOM, MAX_ZOOM), pan: self.pan }
        } else {
            Camera::default()
        }
    }

    /// The graph point under the screen point. The one place a pointer
    /// turns into graph coordinates.
    pub fn to_graph(self, at: Point) -> Point {
        Point { x: (at.x - self.pan[0]) / self.zoom, y: (at.y - self.pan[1]) / self.zoom }
    }

    /// The screen point over the graph point.
    pub fn to_screen(self, at: Point) -> Point {
        Point { x: self.pan[0] + at.x * self.zoom, y: self.pan[1] + at.y * self.zoom }
    }

    /// A distance on the screen, in the graph's pixels.
    pub fn to_graph_distance(self, dx: f32, dy: f32) -> (f32, f32) {
        (dx / self.zoom, dy / self.zoom)
    }

    /// How far past a node's edge a pointer still counts as over it, in the
    /// graph's pixels: a port's reach, and never less than [`MIN_REACH`]
    /// on the screen.
    pub fn reach(&self) -> f32 {
        layout::PORT_REACH.max(MIN_REACH / self.zoom)
    }

    /// Whether folder paths can be read at this zoom.
    pub fn paths(&self) -> bool {
        self.zoom >= PATHS_FROM
    }

    /// A wheel step with Ctrl/Cmd held (or a pinch's), `delta` as Slint
    /// gives it (positive away from you, which zooms in), toward `at`, the
    /// cursor's point, which stays still.
    pub fn wheel(&mut self, at: Point, delta: f32) {
        self.zoom_at(at, camera::wheel_zoom(self.zoom, delta));
    }

    /// Zooms to `zoom` (within the range), keeping the screen point `at`
    /// still: the graph point under it before is under it after.
    pub fn zoom_at(&mut self, at: Point, zoom: f32) {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let (x, y) = camera::zoomed_origin((self.pan[0], self.pan[1]), (at.x, at.y), zoom / self.zoom);
        self.pan = [x, y];
        self.zoom = zoom;
    }

    /// A plain wheel step: the graph moves with it, as a page scrolls
    /// (a step away from you shows what's above).
    pub fn scroll(&mut self, dx: f32, dy: f32) {
        self.pan = [self.pan[0] + dx, self.pan[1] + dy];
    }

    /// Moves the view by a drag of (`dx`, `dy`) screen pixels from where the
    /// origin was at the press, `from`: the graph follows the hand.
    pub fn pan(&mut self, from: [f32; 2], dx: f32, dy: f32) {
        let (x, y) = camera::panned((from[0], from[1]), dx, dy);
        self.pan = [x, y];
    }

    /// Pans so the graph point `at` is in the middle of a `view` that
    /// size, at the zoom it has: a folder added that was already on the
    /// graph is shown rather than added twice.
    pub fn centre_on(&mut self, at: Point, view: (f32, f32)) {
        self.pan = [view.0 / 2.0 - at.x * self.zoom, view.1 / 2.0 - at.y * self.zoom];
    }

    /// Frames every node (`points`, their top lefts) at 0.9 of a `view`
    /// that size, centred, never past 100%: the `0` key, View ▸ Fit and
    /// Re-arrange. No nodes, or no view yet, is the graph's origin at the
    /// top left at 100%.
    pub fn fit(&mut self, points: &[Point], view: (f32, f32)) {
        let Some([x0, y0, x1, y1]) = bounds(points) else {
            *self = Camera::default();
            return;
        };
        let (vw, vh) = view;
        if vw <= 0.0 || vh <= 0.0 {
            *self = Camera::default();
            return;
        }
        self.zoom = ((vw / (x1 - x0)).min(vh / (y1 - y0)) * FIT).clamp(MIN_ZOOM, 1.0);
        let middle = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        self.pan = [vw / 2.0 - middle.0 * self.zoom, vh / 2.0 - middle.1 * self.zoom];
    }
}

/// The box round every node, ports included (`[x0, y0, x1, y1]`), or None
/// with no nodes.
fn bounds(points: &[Point]) -> Option<[f32; 4]> {
    let reach = layout::PORT_REACH;
    points.iter().fold(None, |bounds, at| {
        let node = [at.x - reach, at.y, at.x + layout::NODE_WIDTH + reach, at.y + layout::NODE_HEIGHT];
        Some(match bounds {
            None => node,
            Some([x0, y0, x1, y1]) => [x0.min(node[0]), y0.min(node[1]), x1.max(node[2]), y1.max(node[3])],
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Side;
    use crate::layout::{NODE_HEIGHT, NODE_WIDTH, hit, port_point};
    use zyme_canvas::camera::RATE;

    fn close(a: Point, b: Point) -> bool {
        (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3
    }

    #[test]
    fn the_wheel_zooms_toward_the_cursor_and_a_plain_wheel_pans() {
        let mut camera = Camera::default();
        let at = Point { x: 300.0, y: 200.0 };
        let before = camera.to_graph(at);
        camera.wheel(at, 60.0);
        assert!((camera.zoom - (1.0 + 60.0 * RATE)).abs() < 1e-5, "one notch is one step");
        assert!(close(camera.to_graph(at), before), "what was under the cursor still is");
        (0..200).for_each(|_| camera.wheel(at, -10_000.0));
        assert_eq!(camera.zoom, MIN_ZOOM);
        (0..400).for_each(|_| camera.wheel(at, 120.0));
        assert_eq!(camera.zoom, MAX_ZOOM);

        let mut camera = Camera::default();
        camera.scroll(0.0, 60.0);
        assert_eq!(camera.pan, [0.0, 60.0], "a step away shows what's above");
        camera.pan([10.0, 10.0], -30.0, 5.0);
        assert_eq!(camera.pan, [-20.0, 15.0], "a drag from the press");
    }

    /// The pointer read at 50% and 200%, panned: what's under a node's box
    /// or its port on the screen is that node in the graph.
    #[test]
    fn the_screen_maps_to_the_graph_for_hit_testing_at_any_zoom() {
        let points = [Point { x: 40.0, y: 40.0 }, Point { x: 320.0, y: 124.0 }];
        for zoom in [0.5, 2.0, 0.25] {
            let camera = Camera { zoom, pan: [-75.0, 30.0] };
            for (index, &node) in points.iter().enumerate() {
                // The middle of its box.
                let middle = camera.to_screen(Point { x: node.x + NODE_WIDTH / 2.0, y: node.y + NODE_HEIGHT / 2.0 });
                assert_eq!(hit(&points, camera.to_graph(middle), camera.reach()), Some(index), "box at {zoom}");
                // Its ports, drawn on its edges, and a few screen pixels out.
                for side in [Side::Left, Side::Right] {
                    let port = camera.to_screen(port_point(node, side));
                    assert_eq!(hit(&points, camera.to_graph(port), camera.reach()), Some(index), "port at {zoom}");
                    let out = if side == Side::Left { -3.0 } else { 3.0 };
                    let near = Point { x: port.x + out, y: port.y };
                    assert_eq!(hit(&points, camera.to_graph(near), camera.reach()), Some(index), "near at {zoom}");
                }
            }
            // Empty space between them, and past a port's reach.
            let gap = camera.to_screen(Point { x: 40.0 + NODE_WIDTH + 40.0, y: 60.0 });
            assert_eq!(hit(&points, camera.to_graph(gap), camera.reach()), None, "gap at {zoom}");
            let past = camera.to_screen(Point { x: 40.0 - camera.reach() - 1.0, y: 60.0 });
            assert_eq!(hit(&points, camera.to_graph(past), camera.reach()), None, "past at {zoom}");
        }
        // A distance on the screen is the zoom's share of it in the graph.
        let camera = Camera { zoom: 0.5, pan: [100.0, 100.0] };
        assert_eq!(camera.to_graph_distance(30.0, -10.0), (60.0, -20.0));
        assert_eq!(Camera { zoom: 0.25, pan: [0.0, 0.0] }.reach(), 16.0, "four screen pixels at least");
        assert_eq!(Camera { zoom: 2.0, pan: [0.0, 0.0] }.reach(), layout::PORT_REACH);
    }

    #[test]
    fn a_fit_frames_every_node_never_past_one_to_one() {
        // A graph far wider than the window.
        let points = [Point { x: 0.0, y: 0.0 }, Point { x: 3000.0 - NODE_WIDTH, y: 600.0 - NODE_HEIGHT }];
        let mut camera = Camera { zoom: 1.7, pan: [999.0, -40.0] };
        camera.fit(&points, (1000.0, 500.0));
        let width = 3000.0 + 2.0 * layout::PORT_REACH;
        assert!((camera.zoom - 1000.0 / width * FIT).abs() < 1e-6, "{}", camera.zoom);
        let middle = camera.to_screen(Point { x: 1500.0, y: 300.0 });
        assert!(close(middle, Point { x: 500.0, y: 250.0 }), "centred: {middle:?}");
        for &at in &points {
            let (a, b) =
                (camera.to_screen(at), camera.to_screen(Point { x: at.x + NODE_WIDTH, y: at.y + NODE_HEIGHT }));
            assert!(a.x >= 0.0 && a.y >= 0.0 && b.x <= 1000.0 && b.y <= 500.0, "in the view: {a:?} {b:?}");
        }
        // One small node: 100%, centred.
        camera.fit(&points[..1], (1000.0, 500.0));
        assert_eq!(camera.zoom, 1.0);
        // So far out it's past the range: the furthest out there is.
        camera.fit(&[Point::default(), Point { x: 1e6, y: 0.0 }], (1000.0, 500.0));
        assert_eq!(camera.zoom, MIN_ZOOM);
        camera.fit(&[], (1000.0, 500.0));
        assert_eq!(camera, Camera::default());
    }

    #[test]
    fn paths_hide_where_they_cant_be_read() {
        assert!(Camera::default().paths());
        assert!(Camera { zoom: PATHS_FROM, pan: [0.0, 0.0] }.paths());
        assert!(!Camera { zoom: 0.5, pan: [0.0, 0.0] }.paths());
    }

    #[test]
    fn a_saved_camera_is_kept_only_if_it_can_be() {
        let camera = Camera { zoom: 0.6, pan: [-120.0, 40.0] };
        assert_eq!(camera.sane(), camera);
        assert_eq!(Camera { zoom: 50.0, pan: [0.0, 0.0] }.sane().zoom, MAX_ZOOM);
        assert_eq!(Camera { zoom: f32::NAN, pan: [0.0, 0.0] }.sane(), Camera::default());
        assert_eq!(Camera { zoom: 1.0, pan: [f32::INFINITY, 0.0] }.sane(), Camera::default());
    }
}
