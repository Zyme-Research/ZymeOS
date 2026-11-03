//! Where the picture sits in the window and how large. The canvas apps'
//! camera (`zyme_canvas::camera`, `core/app-feel.md` §3.1) in a viewer's
//! terms: the same wheel rate and step cap, zoom toward the cursor, a drag
//! that follows the hand from the press, and the soft clamp that keeps the
//! picture findable. What differs is the fit: a viewer fits the whole
//! window, not 0.9 of it, and never past 100%, so a small picture shows at
//! its own size; and 100% is one picture pixel to one device pixel.
//!
//! Plain Rust, no Slint. Screen points are logical pixels from the
//! picture area's top left; picture points are the picture's own pixels.

/// The zoom range, in logical pixels per picture pixel. A picture too big
/// to fit at the least zoom fits anyway.
const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 8.0;

/// How fast the wheel zooms: `zoom *= 1 − Δy × RATE`, the canvas's rate.
const RATE: f32 = 0.0018;

/// The largest wheel step one event takes, in pixels: a mouse wheel's line
/// arrives as 60, so a notch is one step of 11%, as on the canvas.
const MAX_STEP: f32 = 120.0;

/// What + and − zoom by, about the middle of the window.
const KEY_STEP: f32 = 1.25;

/// How much of the picture stays in the window on each axis, at least, in
/// screen pixels: the canvas's soft clamp.
const KEEP: f32 = 96.0;

pub struct Camera {
    /// The picture's size, in its own pixels.
    picture: (f32, f32),
    /// The picture area's size, in logical pixels.
    view: (f32, f32),
    /// Device pixels per logical pixel.
    scale: f32,
    zoom: f32,
    /// Where the picture's top left corner is in the view.
    origin: (f32, f32),
    /// Fitted, and not zoomed or moved since: a resize fits it again.
    fitted: bool,
}

impl Default for Camera {
    fn default() -> Self {
        Camera { picture: (1.0, 1.0), view: (0.0, 0.0), scale: 1.0, zoom: 1.0, origin: (0.0, 0.0), fitted: true }
    }
}

impl Camera {
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn origin(&self) -> (f32, f32) {
        self.origin
    }

    /// The zoom as a person reads it: 100 is one picture pixel to one
    /// device pixel.
    pub fn percent(&self) -> u32 {
        (self.zoom * self.scale * 100.0).round() as u32
    }

    /// A new picture, `width` × `height`: fitted.
    pub fn set_picture(&mut self, width: u32, height: u32) {
        self.picture = (width.max(1) as f32, height.max(1) as f32);
        self.fit();
    }

    /// The window has a new size or scale. A fitted picture is fitted
    /// again; one zoomed or moved keeps its zoom and its middle stays the
    /// window's middle.
    pub fn set_view(&mut self, width: f32, height: f32, scale: f32) {
        if width <= 0.0 || height <= 0.0 || ((width, height) == self.view && scale == self.scale) {
            return;
        }
        let (old, centre) = (self.view, (width / 2.0, height / 2.0));
        self.view = (width, height);
        self.scale = scale.max(0.1);
        if self.fitted {
            self.fit();
        } else {
            self.origin = (self.origin.0 + centre.0 - old.0 / 2.0, self.origin.1 + centre.1 - old.1 / 2.0);
            self.clamp();
        }
    }

    /// The whole picture in the window, centred, never past 100%: the `0`
    /// key, a new picture and a resize of a fitted one.
    pub fn fit(&mut self) {
        let (vw, vh) = self.view;
        self.fitted = true;
        if vw <= 0.0 || vh <= 0.0 {
            return;
        }
        self.zoom = (vw / self.picture.0).min(vh / self.picture.1).min(self.actual());
        self.origin = ((vw - self.picture.0 * self.zoom) / 2.0, (vh - self.picture.1 * self.zoom) / 2.0);
    }

    /// 100%, about the middle of the window: the `1` key.
    pub fn one_to_one(&mut self) {
        self.zoom_at(self.middle(), self.actual());
    }

    /// + (`inward`) or −: one step about the middle of the window.
    pub fn step(&mut self, inward: bool) {
        let zoom = if inward { self.zoom * KEY_STEP } else { self.zoom / KEY_STEP };
        self.zoom_at(self.middle(), zoom);
    }

    /// A wheel step, `delta` as Slint gives it (positive away from you,
    /// which zooms in): toward `at`, the cursor's point, which stays still.
    pub fn wheel(&mut self, at: (f32, f32), delta: f32) {
        let dy = (-delta).clamp(-MAX_STEP, MAX_STEP);
        self.zoom_at(at, self.zoom * (1.0 - dy * RATE));
    }

    /// Moves the picture by a drag of (`dx`, `dy`) from where its corner was
    /// at the press, `from`: it follows the hand, and a drag back from the
    /// clamp returns it to where the hand is.
    pub fn pan(&mut self, from: (f32, f32), dx: f32, dy: f32) {
        self.origin = (from.0 + dx, from.1 + dy);
        self.fitted = false;
        self.clamp();
    }

    /// Zooms to `zoom` (within the range) keeping the screen point `at`
    /// still.
    fn zoom_at(&mut self, at: (f32, f32), zoom: f32) {
        let least = MIN_ZOOM.min((self.view.0 / self.picture.0).min(self.view.1 / self.picture.1));
        let zoom = zoom.clamp(least, MAX_ZOOM.max(self.actual()));
        let k = zoom / self.zoom;
        self.origin = (at.0 - (at.0 - self.origin.0) * k, at.1 - (at.1 - self.origin.1) * k);
        self.zoom = zoom;
        self.fitted = false;
        self.clamp();
    }

    /// The zoom at 100%: one picture pixel to one device pixel.
    fn actual(&self) -> f32 {
        1.0 / self.scale
    }

    fn middle(&self) -> (f32, f32) {
        (self.view.0 / 2.0, self.view.1 / 2.0)
    }

    /// Keeps at least `KEEP` screen pixels of the picture in the window on
    /// each axis (all of it, when it's smaller than that on screen).
    fn clamp(&mut self) {
        let keep = |origin: f32, size: f32, view: f32| {
            let size = size * self.zoom;
            let keep = KEEP.min(size).min(view);
            origin.max(keep - size).min(view - keep)
        };
        self.origin =
            (keep(self.origin.0, self.picture.0, self.view.0), keep(self.origin.1, self.picture.1, self.view.1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camera on a `width` × `height` picture in a 1000 × 500 window.
    fn on(width: u32, height: u32) -> Camera {
        let mut camera = Camera::default();
        camera.set_view(1000.0, 500.0, 1.0);
        camera.set_picture(width, height);
        camera
    }

    #[test]
    fn a_fit_fills_the_window_but_never_past_one_to_one() {
        let big = on(4000, 1000);
        assert!((big.zoom() - 0.25).abs() < 1e-6);
        assert_eq!(big.origin(), (0.0, 125.0));
        let small = on(100, 50);
        assert_eq!((small.zoom(), small.percent()), (1.0, 100));
        assert_eq!(small.origin(), (450.0, 225.0));

        // On a 2× screen, 100% is a picture pixel to a device pixel.
        let mut sharp = Camera::default();
        sharp.set_view(1000.0, 500.0, 2.0);
        sharp.set_picture(100, 50);
        assert_eq!((sharp.zoom(), sharp.percent()), (0.5, 100));
    }

    #[test]
    fn the_wheel_zooms_toward_the_cursor() {
        let mut camera = on(4000, 1000);
        let at = (300.0, 200.0);
        let under = |c: &Camera| ((at.0 - c.origin().0) / c.zoom(), (at.1 - c.origin().1) / c.zoom());
        let before = under(&camera);
        camera.wheel(at, 60.0);
        assert!((camera.zoom() / 0.25 - (1.0 + 60.0 * RATE)).abs() < 1e-5, "one notch is one step");
        let after = under(&camera);
        assert!((before.0 - after.0).abs() < 1e-2 && (before.1 - after.1).abs() < 1e-2, "{before:?} {after:?}");
        // A burst is capped at one big step.
        let zoom = camera.zoom();
        camera.wheel(at, 10_000.0);
        assert!((camera.zoom() / zoom - (1.0 + MAX_STEP * RATE)).abs() < 1e-5);
    }

    #[test]
    fn keys_step_fit_and_go_one_to_one() {
        let mut camera = on(4000, 1000);
        camera.step(true);
        assert!((camera.zoom() - 0.25 * KEY_STEP).abs() < 1e-6);
        camera.step(false);
        camera.step(false);
        assert!((camera.zoom() - 0.25 / KEY_STEP).abs() < 1e-6);
        camera.one_to_one();
        assert_eq!(camera.percent(), 100);
        // About the middle: the picture's middle stays the window's.
        assert_eq!(camera.origin(), (500.0 - 2000.0, 250.0 - 500.0));
        camera.fit();
        assert!((camera.zoom() - 0.25).abs() < 1e-6);
        // The range: never below 0.1 (unless that's the fit), never above 8.
        for _ in 0..100 {
            camera.step(true);
        }
        assert_eq!(camera.zoom(), MAX_ZOOM);
        for _ in 0..100 {
            camera.step(false);
        }
        assert_eq!(camera.zoom(), MIN_ZOOM);
        let mut huge = on(40_000, 100);
        huge.step(false);
        assert!((huge.zoom() - 0.025).abs() < 1e-6, "a fit below the range stays reachable");
    }

    #[test]
    fn a_drag_follows_the_hand_within_the_clamp() {
        let mut camera = on(4000, 1000);
        camera.one_to_one();
        let from = camera.origin();
        camera.pan(from, -120.0, 30.0);
        assert_eq!(camera.origin(), (from.0 - 120.0, from.1 + 30.0));
        // Far off: 96px of it stay in the window.
        camera.pan(from, 100_000.0, 0.0);
        assert_eq!(camera.origin().0, 1000.0 - KEEP);
    }

    #[test]
    fn a_resize_refits_a_fitted_picture_and_keeps_a_zoomed_one() {
        let mut camera = on(4000, 1000);
        camera.set_view(2000.0, 1000.0, 1.0);
        assert!((camera.zoom() - 0.5).abs() < 1e-6);
        camera.one_to_one();
        let origin = camera.origin();
        camera.set_view(1000.0, 500.0, 1.0);
        assert_eq!(camera.percent(), 100);
        assert_eq!(camera.origin(), (origin.0 - 500.0, origin.1 - 250.0));
    }
}
