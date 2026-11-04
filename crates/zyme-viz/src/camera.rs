//! Where the board sits in the window and how large: the canvas apps'
//! camera (`zyme_canvas::camera`, `core/app-feel.md` §3.1) on a plane with
//! no edge. The same wheel rate and step cap, zoom toward the cursor, and a
//! pan that follows the hand from the press; what differs is that there's
//! no page to keep in view (the board goes on for ever, so there's no soft
//! clamp), the range reaches further out (a board can be wide), and a fit
//! frames the pictures, never past 100%.
//!
//! Plain Rust, no Slint. Screen points are logical pixels from the board
//! view's top left; board points are board pixels, a picture's own pixels
//! at its own size.

/// The zoom range, in screen pixels per board pixel.
pub const MIN_ZOOM: f32 = 0.02;
pub const MAX_ZOOM: f32 = 16.0;

/// How fast the wheel zooms: `zoom *= 1 − Δy × RATE`, the canvas's rate.
const RATE: f32 = 0.0018;

/// The largest wheel step one event takes, in pixels: a notch is one step
/// of 11%, as on the canvas.
const MAX_STEP: f32 = 120.0;

/// A fit fills this much of the view, as the canvas's does.
const FIT: f32 = 0.9;

#[derive(Debug, Clone, PartialEq)]
pub struct Camera {
    /// The view's size, in screen pixels.
    view: (f32, f32),
    zoom: f32,
    /// Where the board's origin is in the view.
    origin: (f32, f32),
}

impl Default for Camera {
    fn default() -> Self {
        Camera { view: (0.0, 0.0), zoom: 1.0, origin: (0.0, 0.0) }
    }
}

impl Camera {
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn origin(&self) -> (f32, f32) {
        self.origin
    }

    pub fn view(&self) -> (f32, f32) {
        self.view
    }

    /// The zoom as a person reads it: 100 is a board pixel to a screen
    /// pixel.
    pub fn percent(&self) -> u32 {
        (self.zoom * 100.0).round() as u32
    }

    /// The view has a new size: what was in its middle stays there.
    pub fn set_view(&mut self, width: f32, height: f32) {
        if width <= 0.0 || height <= 0.0 || (width, height) == self.view {
            return;
        }
        let old = self.view;
        self.view = (width, height);
        self.origin = (self.origin.0 + (width - old.0) / 2.0, self.origin.1 + (height - old.1) / 2.0);
    }

    /// Frames `bounds` (`[x0, y0, x1, y1]` on the board) at 0.9 of the view,
    /// centred, never past 100%: the `0` key and an opened board. Nothing
    /// on the board centres its origin at 100%.
    pub fn fit(&mut self, bounds: Option<[f64; 4]>) {
        let (vw, vh) = self.view;
        let Some([x0, y0, x1, y1]) = bounds else {
            self.zoom = 1.0;
            self.origin = (vw / 2.0, vh / 2.0);
            return;
        };
        let (width, height) = ((x1 - x0).max(1.0) as f32, (y1 - y0).max(1.0) as f32);
        if vw > 0.0 && vh > 0.0 {
            self.zoom = ((vw / width).min(vh / height) * FIT).clamp(MIN_ZOOM, 1.0);
        }
        let middle = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
        self.origin = (vw / 2.0 - middle.0 * self.zoom, vh / 2.0 - middle.1 * self.zoom);
    }

    /// A wheel step, `delta` as Slint gives it (positive away from you,
    /// which zooms in), toward `at`, the cursor's point, which stays still.
    pub fn wheel(&mut self, at: (f32, f32), delta: f32) {
        let dy = (-delta).clamp(-MAX_STEP, MAX_STEP);
        self.zoom_at(at, self.zoom * (1.0 - dy * RATE));
    }

    /// Zooms to `zoom` (within the range), keeping the screen point `at`
    /// still.
    pub fn zoom_at(&mut self, at: (f32, f32), zoom: f32) {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let k = zoom / self.zoom;
        self.origin = (at.0 - (at.0 - self.origin.0) * k, at.1 - (at.1 - self.origin.1) * k);
        self.zoom = zoom;
    }

    /// Moves the view by a drag of (`dx`, `dy`) screen pixels from where the
    /// origin was at the press, `from`: the board follows the hand.
    pub fn pan(&mut self, from: (f32, f32), dx: f32, dy: f32) {
        self.origin = (from.0 + dx, from.1 + dy);
    }

    /// The board point under the screen point.
    pub fn to_board(&self, (x, y): (f32, f32)) -> (f64, f64) {
        (f64::from((x - self.origin.0) / self.zoom), f64::from((y - self.origin.1) / self.zoom))
    }

    /// The screen point over the board point.
    pub fn to_screen(&self, (x, y): (f64, f64)) -> (f32, f32) {
        (self.origin.0 + x as f32 * self.zoom, self.origin.1 + y as f32 * self.zoom)
    }

    /// The middle of the view, on the board.
    pub fn middle(&self) -> (f64, f64) {
        self.to_board((self.view.0 / 2.0, self.view.1 / 2.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Camera {
        let mut camera = Camera::default();
        camera.set_view(1000.0, 500.0);
        camera
    }

    #[test]
    fn the_wheel_zooms_toward_the_cursor() {
        let mut camera = camera();
        let at = (300.0, 200.0);
        let before = camera.to_board(at);
        camera.wheel(at, 60.0);
        assert!((camera.zoom() - (1.0 + 60.0 * RATE)).abs() < 1e-5, "one notch is one step");
        let after = camera.to_board(at);
        assert!((before.0 - after.0).abs() < 1e-3 && (before.1 - after.1).abs() < 1e-3);
        for _ in 0..200 {
            camera.wheel(at, -10_000.0);
        }
        assert_eq!(camera.zoom(), MIN_ZOOM);
    }

    #[test]
    fn a_fit_frames_the_pictures_never_past_one_to_one() {
        let mut camera = camera();
        camera.fit(Some([-1000.0, 0.0, 3000.0, 1000.0]));
        assert!((camera.zoom() - 0.225).abs() < 1e-6);
        let (x, y) = camera.to_screen((1000.0, 500.0));
        assert!((x - 500.0).abs() < 1e-3 && (y - 250.0).abs() < 1e-3, "centred");
        camera.fit(Some([0.0, 0.0, 10.0, 10.0]));
        assert_eq!(camera.percent(), 100);
        camera.fit(None);
        assert_eq!(camera.to_screen((0.0, 0.0)), (500.0, 250.0));
    }

    #[test]
    fn a_pan_follows_the_hand_and_a_resize_keeps_the_middle() {
        let mut camera = camera();
        let from = camera.origin();
        camera.pan(from, -120.0, 30.0);
        assert_eq!(camera.origin(), (from.0 - 120.0, from.1 + 30.0));
        // No clamp: the board goes on.
        camera.pan(from, 1e6, 0.0);
        assert_eq!(camera.origin().0, from.0 + 1e6);
        camera.pan(from, 0.0, 0.0);
        let middle = camera.middle();
        camera.set_view(2000.0, 900.0);
        let moved = camera.middle();
        assert!((middle.0 - moved.0).abs() < 1e-3 && (middle.1 - moved.1).abs() < 1e-3);
    }
}
