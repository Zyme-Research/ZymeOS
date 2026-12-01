//! The camera: where the canvas sits in the view and how large
//! (`core/app-feel.md` §3.1). The canvas is a page on a pasteboard: it stays
//! fixed in a dark void and the camera roams over it, so a zoom or a pan
//! moves the view, never the piece, and nothing of it reaches a save.
//!
//! Plain Rust, no Slint. Screen points are logical pixels from the view's top left;
//! canvas points are the canvas's own pixels.

/// The zoom range, in screen pixels per canvas pixel: the defaults, which
/// an app may narrow for a while (`Camera::set_zoom_bounds`).
pub(crate) const MIN_ZOOM: f32 = 0.1;
pub(crate) const MAX_ZOOM: f32 = 8.0;

/// How fast the wheel zooms: `zoom *= 1 − Δy × RATE`, tuned for a trackpad.
/// Look's and Viz's cameras zoom at this rate too ([`wheel_zoom`]).
pub const RATE: f32 = 0.0018;

/// The largest wheel step one event takes, in pixels. Slint's winit backend
/// already turns a mouse wheel's line into 60 pixels and passes a trackpad's
/// pixels as they are, so both arrive in one unit; a notch is one step of
/// 11%, and a burst from a fast or high-resolution wheel can't flip the
/// factor or leap the range.
pub const MAX_STEP: f32 = 120.0;

/// How much of the canvas stays in the view on each axis, at least, in screen
/// pixels: a soft clamp that keeps the page findable and the void usable.
const KEEP: f32 = 96.0;

/// A fit fills this much of the view: a breath of void, so it reads as a
/// floating page.
const FIT: f32 = 0.9;

/// The zoom a wheel step asks for from `zoom`, before any range: `delta`
/// as Slint gives it (positive away from you, which zooms in), capped at
/// [`MAX_STEP`]. The wheel-and-drag core every camera shares (this one,
/// Look's and Viz's), so they zoom alike.
pub fn wheel_zoom(zoom: f32, delta: f32) -> f32 {
    // The rate's sign is the web's, where a step toward you is positive
    // and zooms out.
    let dy = (-delta).clamp(-MAX_STEP, MAX_STEP);
    zoom * (1.0 - dy * RATE)
}

/// Where `origin` goes when the zoom is multiplied by `k` keeping the
/// screen point `at` still: what was under it before is under it after.
pub fn zoomed_origin(origin: (f32, f32), at: (f32, f32), k: f32) -> (f32, f32) {
    (at.0 - (at.0 - origin.0) * k, at.1 - (at.1 - origin.1) * k)
}

/// Where the origin is during a drag of (`dx`, `dy`) screen pixels from
/// where it was at the press, `from`: what's dragged follows the hand.
/// Measured from the press, not move by move, so a drag back from a clamp
/// returns it to where the hand is.
pub fn panned(from: (f32, f32), dx: f32, dy: f32) -> (f32, f32) {
    (from.0 + dx, from.1 + dy)
}

pub struct Camera {
    /// The canvas's size, in its own pixels.
    canvas: (f32, f32),
    /// The view's size, in screen pixels.
    view: (f32, f32),
    zoom: f32,
    /// Where the canvas's top left corner is in the view.
    origin: (f32, f32),
    /// The band a wheel zoom keeps to: `MIN_ZOOM` to `MAX_ZOOM`, unless an
    /// app has narrowed it (`set_zoom_bounds`).
    bounds: (f32, f32),
}

impl Camera {
    /// A camera on a canvas `width` × `height`, before the view has a size.
    pub(crate) fn new(width: u32, height: u32) -> Camera {
        Camera {
            canvas: (width as f32, height as f32),
            view: (0.0, 0.0),
            zoom: 1.0,
            origin: (0.0, 0.0),
            bounds: (MIN_ZOOM, MAX_ZOOM),
        }
    }

    /// The canvas has a new size (Canvas size, or New at another): the
    /// camera fits it again. True if it changed.
    pub(crate) fn set_canvas(&mut self, width: u32, height: u32) -> bool {
        let canvas = (width as f32, height as f32);
        if canvas == self.canvas {
            return false;
        }
        self.canvas = canvas;
        self.fit();
        true
    }

    /// The canvas's size, in its own pixels, as the camera has it.
    pub fn canvas(&self) -> (f32, f32) {
        self.canvas
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn origin(&self) -> (f32, f32) {
        self.origin
    }

    /// The view's size, in screen pixels; (0, 0) before it has one.
    pub fn view(&self) -> (f32, f32) {
        self.view
    }

    /// The view has a new size: the canvas is fitted to it again. True if it
    /// changed.
    pub fn set_view(&mut self, width: f32, height: f32) -> bool {
        if (width, height) == self.view || width <= 0.0 || height <= 0.0 {
            return false;
        }
        self.view = (width, height);
        self.fit();
        true
    }

    /// Fits and centres the canvas at 0.9 of the view. The one re-fit: the
    /// `0` key, a resize, New and the first import all come here.
    pub fn fit(&mut self) {
        let (vw, vh) = self.view;
        if vw <= 0.0 || vh <= 0.0 {
            return;
        }
        self.zoom = ((vw / self.canvas.0).min(vh / self.canvas.1) * FIT).clamp(MIN_ZOOM, MAX_ZOOM);
        self.origin = ((vw - self.canvas.0 * self.zoom) / 2.0, (vh - self.canvas.1 * self.zoom) / 2.0);
        self.clamp();
    }

    /// Frames the canvas rectangle `rect` (x, y, width, height, in canvas
    /// pixels): fitted at `margin` of the view and centred on it, as `fit`
    /// frames the whole canvas (Zyme Draw's `canvasNav.focusRect`, which a
    /// card uses to dive to a region). The app commanding the camera, so
    /// it isn't held to the wheel's band; the soft clamp still holds.
    /// Returns the zoom it landed on, for a band set around it; `None`,
    /// and nothing moved, before the view has a size or for an empty
    /// rectangle.
    pub fn focus(&mut self, rect: [f32; 4], margin: f32) -> Option<f32> {
        let [x, y, width, height] = rect;
        let (vw, vh) = self.view;
        if vw <= 0.0 || vh <= 0.0 || width <= 0.0 || height <= 0.0 || margin <= 0.0 {
            return None;
        }
        self.zoom = (vw / width).min(vh / height) * margin;
        let (cx, cy) = (x + width / 2.0, y + height / 2.0);
        self.origin = (vw / 2.0 - cx * self.zoom, vh / 2.0 - cy * self.zoom);
        self.clamp();
        Some(self.zoom)
    }

    /// Narrows the band a wheel zoom keeps to, (min, max) in screen pixels
    /// per canvas pixel, or with `None` puts the defaults back (Zyme Draw's
    /// `setZoomBounds`, a card's soft lock for its round). It moves
    /// nothing: the zoom now stays until the wheel next turns. A band
    /// that's empty or not positive is no band, and changes nothing.
    pub fn set_zoom_bounds(&mut self, bounds: Option<(f32, f32)>) {
        match bounds {
            None => self.bounds = (MIN_ZOOM, MAX_ZOOM),
            Some((min, max)) if min > 0.0 && min <= max => self.bounds = (min, max),
            Some(_) => {}
        }
    }

    /// The band a wheel zoom keeps to now.
    pub fn zoom_bounds(&self) -> (f32, f32) {
        self.bounds
    }

    /// A wheel step with Ctrl/Cmd held, `delta` as Slint gives it (positive
    /// away from you): zooms toward `at`, the cursor's point on the screen,
    /// which stays where it is.
    pub fn wheel(&mut self, at: (f32, f32), delta: f32) {
        self.zoom_at(at, wheel_zoom(self.zoom, delta));
    }

    /// Zooms to `zoom` (clamped to the band, `zoom_bounds`) keeping the
    /// screen point `at` still: the canvas point under it before is under
    /// it after.
    pub fn zoom_at(&mut self, at: (f32, f32), zoom: f32) {
        let zoom = zoom.clamp(self.bounds.0, self.bounds.1);
        self.origin = zoomed_origin(self.origin, at, zoom / self.zoom);
        self.zoom = zoom;
        self.clamp();
    }

    /// Moves the view by a drag of (`dx`, `dy`) screen pixels from where the
    /// canvas's corner was at the press, `from`: the canvas follows the hand.
    /// Measured from the press, not move by move, so a drag back from the
    /// clamp returns the canvas to where the hand is.
    pub(crate) fn pan(&mut self, from: (f32, f32), dx: f32, dy: f32) {
        self.origin = panned(from, dx, dy);
        self.clamp();
    }

    /// The canvas point under the screen point (`x`, `y`). The one place a
    /// pointer turns into canvas pixels.
    pub fn to_canvas(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.origin.0) / self.zoom, (y - self.origin.1) / self.zoom)
    }

    /// The part of the canvas's plane in the view (x0, y0, x1, y1, in canvas
    /// pixels, reaching past the canvas where the view does), or `None`
    /// before the view has a size.
    pub(crate) fn seen(&self) -> Option<[f32; 4]> {
        let (vw, vh) = self.view;
        if vw <= 0.0 || vh <= 0.0 {
            return None;
        }
        let ((x0, y0), (x1, y1)) = (self.to_canvas(0.0, 0.0), self.to_canvas(vw, vh));
        Some([x0, y0, x1, y1])
    }

    /// The screen point over the canvas point (`x`, `y`).
    pub fn to_screen(&self, x: f32, y: f32) -> (f32, f32) {
        (self.origin.0 + x * self.zoom, self.origin.1 + y * self.zoom)
    }

    /// Keeps at least `KEEP` screen pixels of the canvas in the view on each
    /// axis (all of it, when it's smaller than that on screen).
    fn clamp(&mut self) {
        let keep = |origin: f32, size: f32, view: f32| {
            let size = size * self.zoom;
            let keep = KEEP.min(size).min(view);
            origin.max(keep - size).min(view - keep)
        };
        self.origin =
            (keep(self.origin.0, self.canvas.0, self.view.0), keep(self.origin.1, self.canvas.1, self.view.1));
    }
}

/// The navigation keys, Space and Ctrl/Cmd, held: while either is, a press
/// pans instead of reaching a tool. Holding them changes nothing by itself.
#[derive(Default)]
pub struct Hand {
    space: bool,
    control: bool,
}

/// One of the two navigation keys.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NavKey {
    Space,
    Control,
}

impl Hand {
    /// A navigation key went down or up. A key-repeat is a down for a key
    /// already down, so it changes nothing.
    pub fn key(&mut self, key: NavKey, down: bool) {
        match key {
            NavKey::Space => self.space = down,
            NavKey::Control => self.control = down,
        }
    }

    /// Armed from a key's down until both keys are up.
    #[cfg(test)]
    pub(crate) fn armed(&self) -> bool {
        self.space || self.control
    }

    /// Space is held: a press pans, whatever the tool.
    pub fn space(&self) -> bool {
        self.space
    }

    /// Ctrl/Cmd is held: a press pans, unless the tool makes selections,
    /// where it's Mod and subtracts.
    pub fn control(&self) -> bool {
        self.control
    }

    /// The window lost the keys (Alt-Tab, Cmd-Tab), which swallows the
    /// key-ups: disarmed, so the hand can't stick.
    pub fn drop_keys(&mut self) {
        *self = Hand::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Camera {
        let mut camera = Camera::new(1600, 2000);
        camera.set_view(900.0, 800.0);
        camera
    }

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-2 && (a.1 - b.1).abs() < 1e-2
    }

    #[test]
    fn a_fit_centres_the_canvas_at_nine_tenths() {
        let camera = camera();
        assert!((camera.zoom() - 0.36).abs() < 1e-6, "{}", camera.zoom());
        // 576 × 720 on screen, centred in 900 × 800.
        assert!(close(camera.origin(), (162.0, 40.0)), "{:?}", camera.origin());
        assert!(close(camera.to_canvas(450.0, 400.0), (800.0, 1000.0)));
    }

    #[test]
    fn zooming_keeps_the_point_under_the_cursor_still() {
        let mut camera = camera();
        for at in [(450.0, 400.0), (200.0, 120.0), (700.0, 650.0), (170.0, 700.0)] {
            for delta in [60.0, 60.0, 120.0, -60.0, 3.5, -240.0, 60.0, 60.0, 60.0] {
                let under = camera.to_canvas(at.0, at.1);
                camera.wheel(at, delta);
                assert!(close(camera.to_screen(under.0, under.1), at), "{at:?} after {delta}: {:?}", camera.origin());
            }
        }
        // Wheel up, away from you, zooms in; one notch is one step.
        let mut camera = self::camera();
        let before = camera.zoom();
        camera.wheel((450.0, 400.0), 60.0);
        assert!((camera.zoom() / before - (1.0 + 60.0 * RATE)).abs() < 1e-5);
        camera.wheel((450.0, 400.0), -60.0);
        assert!(camera.zoom() < before * (1.0 + 60.0 * RATE));
    }

    #[test]
    fn zoom_stays_within_its_range() {
        let mut camera = camera();
        (0..400).for_each(|_| camera.wheel((450.0, 400.0), 120.0));
        assert_eq!(camera.zoom(), MAX_ZOOM);
        // A huge step is taken as one of the largest, never past zero.
        camera.wheel((450.0, 400.0), -100_000.0);
        assert!((camera.zoom() - MAX_ZOOM * (1.0 - MAX_STEP * RATE)).abs() < 1e-4);
        (0..400).for_each(|_| camera.wheel((450.0, 400.0), -120.0));
        assert_eq!(camera.zoom(), MIN_ZOOM);
    }

    /// The canvas's span on screen on each axis that's inside the view.
    fn kept(camera: &Camera) -> (f32, f32) {
        let (x0, y0) = camera.to_screen(0.0, 0.0);
        let (x1, y1) = camera.to_screen(1600.0, 2000.0);
        (x1.min(900.0) - x0.max(0.0), y1.min(800.0) - y0.max(0.0))
    }

    #[test]
    fn the_clamp_holds_at_the_extremes() {
        for zoom in [MIN_ZOOM, 0.36, 1.0, MAX_ZOOM] {
            let mut camera = camera();
            camera.zoom_at((450.0, 400.0), zoom);
            for (dx, dy) in [(1e6, 0.0), (-1e6, 0.0), (0.0, 1e6), (0.0, -1e6), (1e6, 1e6), (-1e6, -1e6)] {
                camera.pan(camera.origin(), dx, dy);
                let (kx, ky) = kept(&camera);
                let (wx, wy) = (KEEP.min(1600.0 * camera.zoom()), KEEP.min(2000.0 * camera.zoom()));
                assert!(kx >= wx - 1e-3 && ky >= wy - 1e-3, "zoom {zoom}, pan {dx},{dy}: kept {kx} × {ky}");
            }
            // Zooming out at a far corner, the clamp still holds.
            camera.pan(camera.origin(), 1e6, 1e6);
            camera.zoom_at((899.0, 799.0), MIN_ZOOM);
            let (kx, ky) = kept(&camera);
            assert!(kx >= KEEP - 1e-3 && ky >= KEEP - 1e-3, "kept {kx} × {ky}");
        }
        // Inside the clamp, a pan is exact.
        let mut camera = camera();
        let origin = camera.origin();
        camera.pan(origin, 30.0, -20.0);
        assert!(close(camera.origin(), (origin.0 + 30.0, origin.1 - 20.0)));
        // Past the clamp and back, the canvas is where the hand left it.
        camera.pan(origin, 1e6, 0.0);
        camera.pan(origin, 30.0, -20.0);
        assert!(close(camera.origin(), (origin.0 + 30.0, origin.1 - 20.0)));
    }

    #[test]
    fn a_resize_refits() {
        let mut camera = camera();
        camera.wheel((100.0, 100.0), 120.0);
        camera.pan(camera.origin(), 50.0, 50.0);
        assert!(camera.set_view(1200.0, 1000.0));
        assert!((camera.zoom() - 0.45).abs() < 1e-6);
        assert!(!camera.set_view(1200.0, 1000.0), "the same size is no change");
    }

    /// Any size fits at nine tenths of the view, centred, landscape and
    /// portrait, and a new canvas size refits.
    #[test]
    fn any_canvas_size_fits_and_centres() {
        for (width, height) in [(1600, 2000), (2400, 1600), (1600, 2400), (2048, 2048), (2560, 1440), (64, 8192)] {
            let mut camera = Camera::new(width, height);
            camera.set_view(900.0, 800.0);
            let zoom = ((900.0 / width as f32).min(800.0 / height as f32) * FIT).clamp(MIN_ZOOM, MAX_ZOOM);
            assert!((camera.zoom() - zoom).abs() < 1e-6, "{width} × {height}: {}", camera.zoom());
            if zoom > MIN_ZOOM {
                let middle = camera.to_screen(width as f32 / 2.0, height as f32 / 2.0);
                assert!(close(middle, (450.0, 400.0)), "{width} × {height}: {middle:?}");
            }
        }
        let mut camera = camera();
        camera.wheel((100.0, 100.0), 120.0);
        assert!(camera.set_canvas(2400, 1600));
        assert!((camera.zoom() - 0.3375).abs() < 1e-6, "{}", camera.zoom());
        assert!(close(camera.to_screen(1200.0, 800.0), (450.0, 400.0)));
        assert!(!camera.set_canvas(2400, 1600), "the same size is no change");
        assert_eq!(camera.canvas(), (2400.0, 1600.0));
    }

    /// [438], G-60: a rectangle is framed as the whole canvas is, at the
    /// margin given, past the wheel's band, and the zoom it landed on comes
    /// back; before the view has a size, or for no rectangle, nothing moves.
    #[test]
    fn a_rectangle_is_focused_at_its_margin() {
        let mut camera = camera();
        let zoom = camera.focus([700.0, 900.0, 200.0, 100.0], FIT);
        // 900 / 200 against 800 / 100: the width leads, at nine tenths.
        assert!(zoom.is_some_and(|zoom| (zoom - 4.05).abs() < 1e-5), "{zoom:?}");
        assert_eq!(zoom, Some(camera.zoom()));
        assert!(close(camera.to_screen(800.0, 950.0), (450.0, 400.0)), "centred: {:?}", camera.origin());
        // Smaller than the band lets the wheel go: a command, not a wheel.
        let zoom = camera.focus([799.0, 999.0, 2.0, 2.0], 1.0);
        assert!(zoom.is_some_and(|zoom| (zoom - 400.0).abs() < 1e-3), "{zoom:?}");
        assert!(close(camera.to_screen(800.0, 1000.0), (450.0, 400.0)));
        let before = (camera.zoom(), camera.origin());
        assert_eq!(camera.focus([0.0, 0.0, 0.0, 10.0], FIT), None);
        assert_eq!((camera.zoom(), camera.origin()), before, "no rectangle, nothing moved");
        let mut unseen = Camera::new(1600, 2000);
        assert_eq!(unseen.focus([0.0, 0.0, 100.0, 100.0], FIT), None);
        // The whole canvas focused is the fit.
        let mut camera = self::camera();
        let fit = (camera.zoom(), camera.origin());
        camera.wheel((100.0, 100.0), 120.0);
        camera.focus([0.0, 0.0, 1600.0, 2000.0], FIT);
        assert!((camera.zoom() - fit.0).abs() < 1e-6 && close(camera.origin(), fit.1));
    }

    /// [438], G-60: a narrowed band holds the wheel, a bad one changes
    /// nothing, and `None` puts the defaults back.
    #[test]
    fn the_zoom_band_narrows_and_comes_back() {
        let mut camera = camera();
        assert_eq!(camera.zoom_bounds(), (MIN_ZOOM, MAX_ZOOM));
        camera.set_zoom_bounds(Some((0.3, 0.5)));
        assert_eq!(camera.zoom_bounds(), (0.3, 0.5));
        assert!((camera.zoom() - 0.36).abs() < 1e-6, "setting the band moves nothing");
        (0..100).for_each(|_| camera.wheel((450.0, 400.0), 120.0));
        assert_eq!(camera.zoom(), 0.5);
        (0..100).for_each(|_| camera.wheel((450.0, 400.0), -120.0));
        assert_eq!(camera.zoom(), 0.3);
        for bad in [(0.0, 1.0), (2.0, 1.0), (-1.0, 4.0)] {
            camera.set_zoom_bounds(Some(bad));
            assert_eq!(camera.zoom_bounds(), (0.3, 0.5), "{bad:?} is no band");
        }
        camera.set_zoom_bounds(None);
        assert_eq!(camera.zoom_bounds(), (MIN_ZOOM, MAX_ZOOM));
        (0..400).for_each(|_| camera.wheel((450.0, 400.0), 120.0));
        assert_eq!(camera.zoom(), MAX_ZOOM);
    }

    #[test]
    fn the_hand_is_armed_until_both_keys_are_up() {
        let mut hand = Hand::default();
        assert!(!hand.armed());
        hand.key(NavKey::Space, true);
        hand.key(NavKey::Space, true);
        assert!(hand.armed(), "a repeat changes nothing");
        hand.key(NavKey::Control, true);
        hand.key(NavKey::Space, false);
        assert!(hand.armed(), "Ctrl still down");
        hand.key(NavKey::Control, false);
        assert!(!hand.armed());
        hand.key(NavKey::Control, true);
        hand.drop_keys();
        assert!(!hand.armed(), "losing focus disarms");
    }
}
