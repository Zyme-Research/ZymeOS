//! Subliminal Etch (Zyme Draw's `etch.jsx`, #576): a mark almost too small
//! to find. A small fixed frame is dragged anywhere on the piece; Zoom in
//! (or Enter) dives the camera all the way into it, where one master pixel
//! is a fat square on the screen, and a solid colour pixel brush etches a
//! tiny glyph, square by square. The deck's commit recedes to the whole
//! piece, where the etch is barely there.
//!
//! Zyme Draw's, worked the same way: the frame is 96 × 120 master pixels
//! (4 : 5), kept inside the piece, and its region snapped to the master's
//! grid at the dive, so the glyph lands 1:1; the dive is `focusRect` on it
//! at 90% of the view, and the wheel's band is held to 0.55 to 2.2 times
//! the zoom it landed on (`setZoomBounds`), so pan and zoom stay alive but
//! the whole piece stays out of reach until the commit. Each press is one
//! step of the glyph's own history (50 kept), its Undo and Redo the card's
//! (`Card::history`); a stroke stamps a `pixel`-wide square at each master
//! pixel it crosses, walked one pixel at a time between moves so a fast
//! stroke doesn't gap. The colour opens on a random hue (N rolls another);
//! `[` and `]` step the pixel size, 1 to 4.
//!
//! The glyph is a layer of its own over the piece, at its region; the
//! deck's flatten bakes it. The frame is the canvas's marching ants
//! (`Card::marquee`), where Zyme Draw draws a white rectangle under a
//! dashed black one.

use image::{Rgba, RgbaImage};
use zyme_canvas::rect::Rect;
use zyme_format::Layer;

use super::{Canvas, Card, Control, Ctx, Hotkey, Input, Picture, Reply, Rgb, Touch, reopen, take_doc};
use crate::deck::Session;

/// The glyph, in master pixels.
pub const GLYPH: (u32, u32) = (96, 120);
/// How many of the glyph's steps are kept.
const UNDO_CAP: usize = 50;
/// The pixel size's range.
const PIXELS: (u32, u32) = (1, 4);
/// The wheel's band around the zoom the dive lands on.
pub const GRAIN_ZOOM: (f32, f32) = (0.55, 2.2);
/// The dive's margin, `canvasNav`'s `FIT_MARGIN`.
const MARGIN: f32 = 0.9;
/// How far outside the frame a press still takes it, in screen pixels:
/// Fabric's `padding: 14`.
const PADDING: f32 = 14.0;

/// `cardHints.etch`.
pub const FRAME_HINT: &str =
    "Drag the small frame to where the mark should hide. Its size is fixed: about a hundred pixels of the piece.";
pub const ZOOM_IN: &str = "Zoom in";
pub const GRAIN_HINT: &str = "You are at the grain: every square is one pixel of the piece. Etch a small glyph; Space-drag or Ctrl-scroll to move over it. At full size it will be almost nothing.";
/// What the Pixel slider says on hover, Zyme Draw's `title`.
pub const PIXEL_TIP: &str = "[ and ]";

/// JS's `Math.round`.
fn round(v: f32) -> i32 {
    (v + 0.5).floor() as i32
}

/// The glyph's region for a frame centred at `centre` (canvas pixels):
/// its top left snapped to the master's grid, kept inside the piece.
pub fn region(centre: (f32, f32), (width, height): (u32, u32)) -> (i32, i32) {
    let (gw, gh) = (GLYPH.0 as i32, GLYPH.1 as i32);
    let left = round(centre.0 - gw as f32 / 2.0).clamp(0, width as i32 - gw);
    let top = round(centre.1 - gh as f32 / 2.0).clamp(0, height as i32 - gh);
    (left, top)
}

/// A `size`-wide square of `colour` at (`x`, `y`) of the glyph (`stamp`,
/// `fillRect` from `x − (size >> 1)`), cut at its edges.
pub fn stamp(glyph: &mut RgbaImage, (x, y): (i32, i32), size: u32, [r, g, b]: Rgb) {
    let size = size.max(1) as i32;
    let (x0, y0) = (x - (size >> 1), y - (size >> 1));
    for py in y0.max(0)..(y0 + size).min(glyph.height() as i32) {
        for px in x0.max(0)..(x0 + size).min(glyph.width() as i32) {
            glyph.put_pixel(px as u32, py as u32, Rgba([r, g, b, 255]));
        }
    }
}

/// The pixels a stroke crosses from `last` to `to`, after `last` (the
/// walk between two moves, so a fast stroke doesn't gap).
pub fn walk(last: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let (dx, dy) = (to.0 - last.0, to.1 - last.1);
    let steps = dx.abs().max(dy.abs()).max(1);
    (1..=steps)
        .map(|i| {
            let along = |from: i32, d: i32| round(from as f32 + (d * i) as f32 / steps as f32);
            (along(last.0, dx), along(last.1, dy))
        })
        .collect()
}

/// Where the card is: the frame being placed, or the glyph being etched.
enum Stage {
    /// The frame's centre, and the press dragging it with the frame's
    /// centre as the press found it.
    Frame { centre: (f32, f32), held: Option<((f32, f32), (f32, f32))> },
    /// The glyph's layer and its region, the last pixel a stroke reached,
    /// and the glyph's own history.
    Draw { layer: usize, at: (i32, i32), last: Option<(i32, i32)>, past: Vec<RgbaImage>, future: Vec<RgbaImage> },
}

pub struct Etch {
    stage: Stage,
    colour: Rgb,
    pixel: u32,
}

impl Etch {
    pub fn new() -> Etch {
        Etch { stage: Stage::Frame { centre: (0.0, 0.0), held: None }, colour: [0xc4, 0x3c, 0x28], pixel: 1 }
    }

    /// The frame's rectangle, `[x0, y0, x1, y1]` in canvas pixels.
    fn frame(centre: (f32, f32)) -> [f32; 4] {
        let (hw, hh) = (GLYPH.0 as f32 / 2.0, GLYPH.1 as f32 / 2.0);
        [centre.0 - hw, centre.1 - hh, centre.0 + hw, centre.1 + hh]
    }

    /// Zoom in: the region snapped, the glyph laid over it, and the camera
    /// dived to it with the wheel held near.
    fn dive(&mut self, canvas: &mut Canvas) -> bool {
        let Stage::Frame { centre, .. } = self.stage else { return false };
        let at = region(centre, canvas.piece.size());
        let mut doc = take_doc(canvas);
        let layer = doc.layers.len();
        let mut glyph = Layer::new("Subliminal Etch", RgbaImage::new(GLYPH.0, GLYPH.1));
        (glyph.props.x, glyph.props.y) = at;
        doc.layers.push(glyph);
        reopen(canvas, doc);
        canvas.piece.choose(layer);
        let rect = [at.0 as f32, at.1 as f32, GLYPH.0 as f32, GLYPH.1 as f32];
        if let Some(zoom) = canvas.camera.focus(rect, MARGIN) {
            canvas.camera.set_zoom_bounds(Some((zoom * GRAIN_ZOOM.0, zoom * GRAIN_ZOOM.1)));
        }
        self.stage = Stage::Draw { layer, at, last: None, past: Vec::new(), future: Vec::new() };
        true
    }

    fn glyph(canvas: &mut Canvas, layer: usize) -> Option<&mut RgbaImage> {
        canvas.piece.doc.layers.get_mut(layer).map(Layer::pixels_mut)
    }

    /// The glyph's region, to be drawn again.
    fn touch(canvas: &mut Canvas, at: (i32, i32)) {
        canvas.piece.touch(Rect::sized(at.0, at.1, GLYPH.0, GLYPH.1));
    }
}

impl Default for Etch {
    fn default() -> Etch {
        Etch::new()
    }
}

impl Card for Etch {
    /// The frame at the piece's centre, and the pixel at 1.
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        let (width, height) = ctx.canvas.piece.size();
        self.stage = Stage::Frame { centre: (width as f32 / 2.0, height as f32 / 2.0), held: None };
        self.pixel = PIXELS.0;
    }

    fn colour(&self) -> Option<Rgb> {
        Some(self.colour)
    }

    fn seed_colour(&mut self, colour: Rgb) {
        self.colour = colour;
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        match input {
            Input::Hotkey("zoom") | Input::Choose { key: "zoom", .. } if self.dive(ctx.canvas) => {}
            Input::Hotkey("smaller") => self.pixel = (self.pixel - 1).max(PIXELS.0),
            Input::Hotkey("bigger") => self.pixel = (self.pixel + 1).min(PIXELS.1),
            Input::Slide { key: "pixel", value } => {
                self.pixel = (value.round().max(0.0) as u32).clamp(PIXELS.0, PIXELS.1);
            }
            Input::Colour(colour) => self.colour = colour,
            _ => return Reply::Nothing,
        }
        Reply::Changed
    }

    fn strokes(&self) -> bool {
        true
    }

    /// While the frame is placed, a press on it (or within Fabric's
    /// padding) drags it, kept inside the piece. At the grain, a press is
    /// a step of the glyph's history and stamps where it lands; its drag
    /// stamps every pixel it crosses.
    fn stroke(&mut self, ctx: Ctx, touch: Touch) -> bool {
        let canvas = ctx.canvas;
        let (width, height) = canvas.piece.size();
        let reach = PADDING / canvas.camera.zoom().max(f32::MIN_POSITIVE);
        let (colour, pixel) = (self.colour, self.pixel);
        match (&mut self.stage, touch) {
            (Stage::Frame { centre, held }, Touch::Down(x, y)) => {
                let [x0, y0, x1, y1] = Etch::frame(*centre);
                let on = (x0 - reach..=x1 + reach).contains(&x) && (y0 - reach..=y1 + reach).contains(&y);
                *held = on.then_some(((x, y), *centre));
                false
            }
            (Stage::Frame { centre, held: Some((from, was)) }, Touch::To(x, y)) => {
                let (hw, hh) = (GLYPH.0 as f32 / 2.0, GLYPH.1 as f32 / 2.0);
                *centre = (
                    (was.0 + x - from.0).clamp(hw, width as f32 - hw),
                    (was.1 + y - from.1).clamp(hh, height as f32 - hh),
                );
                false
            }
            (Stage::Frame { held, .. }, Touch::Up) => {
                *held = None;
                false
            }
            (Stage::Frame { .. }, Touch::To(..)) => false,
            (Stage::Draw { layer, at, last, past, future }, Touch::Down(x, y)) => {
                let (layer, region) = (*layer, *at);
                let Some(glyph) = Etch::glyph(canvas, layer) else { return false };
                past.push(glyph.clone());
                if past.len() > UNDO_CAP {
                    past.remove(0);
                }
                future.clear();
                let p = ((x - region.0 as f32).floor() as i32, (y - region.1 as f32).floor() as i32);
                stamp(glyph, p, pixel, colour);
                *last = Some(p);
                Etch::touch(canvas, region);
                true
            }
            (Stage::Draw { layer, at, last: Some(last), .. }, Touch::To(x, y)) => {
                let (layer, region) = (*layer, *at);
                let Some(glyph) = Etch::glyph(canvas, layer) else { return false };
                let p = ((x - region.0 as f32).floor() as i32, (y - region.1 as f32).floor() as i32);
                for each in walk(*last, p) {
                    stamp(glyph, each, pixel, colour);
                }
                *last = p;
                Etch::touch(canvas, region);
                true
            }
            (Stage::Draw { last, .. }, Touch::Up) => {
                *last = None;
                false
            }
            (Stage::Draw { .. }, Touch::To(..)) => false,
        }
    }

    fn marquee(&self) -> Option<[f32; 4]> {
        match self.stage {
            Stage::Frame { centre, .. } => Some(Etch::frame(centre)),
            Stage::Draw { .. } => None,
        }
    }

    /// The glyph's own Undo and Redo, at the grain; none while the frame
    /// is placed.
    fn history(&self, _canvas: &Canvas) -> Option<(bool, bool)> {
        Some(match &self.stage {
            Stage::Frame { .. } => (false, false),
            Stage::Draw { past, future, .. } => (!past.is_empty(), !future.is_empty()),
        })
    }

    fn step(&mut self, ctx: Ctx, redo: bool) -> bool {
        let Stage::Draw { layer, at, past, future, .. } = &mut self.stage else { return false };
        let (from, to) = if redo { (future, past) } else { (past, future) };
        let Some(glyph) = Etch::glyph(ctx.canvas, *layer) else { return false };
        let Some(back) = from.pop() else { return false };
        to.push(std::mem::replace(glyph, back));
        Etch::touch(ctx.canvas, *at);
        true
    }

    /// Enter zooms in while the frame is placed, and is the deck's after;
    /// `[` and `]` step the pixel size, with Shift or without.
    fn hotkeys(&self) -> Vec<Hotkey> {
        let mut keys: Vec<Hotkey> = [('[', "smaller"), ('{', "smaller"), (']', "bigger"), ('}', "bigger")]
            .into_iter()
            .map(|(key, name)| Hotkey { key, shift: None, name, sheet: true })
            .collect();
        if matches!(self.stage, Stage::Frame { .. }) {
            keys.push(Hotkey { key: char::from(slint::platform::Key::Return), shift: None, name: "zoom", sheet: true });
        }
        keys
    }

    /// The deck draws only once it's at the grain, as Zyme Draw's `begin`
    /// waits on the frame.
    fn ready(&self, _session: &Session) -> bool {
        matches!(self.stage, Stage::Draw { .. })
    }

    fn undoes(&self) -> bool {
        matches!(self.stage, Stage::Draw { .. })
    }

    /// `EtchTools`: the frame's hint and Zoom in; at the grain, its hint,
    /// Color and Pixel.
    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        match self.stage {
            Stage::Frame { .. } => {
                vec![Control::Hint(FRAME_HINT.to_owned()), Control::Button { key: "zoom", label: ZOOM_IN.to_owned() }]
            }
            Stage::Draw { .. } => vec![
                Control::Hint(GRAIN_HINT.to_owned()),
                Control::Colour { key: "color", label: "Color", value: self.colour },
                Control::Slider {
                    key: "pixel",
                    label: "Pixel",
                    value: self.pixel as f32,
                    min: PIXELS.0 as f32,
                    max: PIXELS.1 as f32,
                    unit: "px",
                },
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The region is `beginEtch`'s, worked from its arithmetic on the
    /// master: the frame's centre less half the glyph, `Math.round`ed and
    /// kept inside.
    #[test]
    fn the_region_is_etch_s() {
        let size = (2400, 3000);
        assert_eq!(region((1200.0, 1500.0), size), (1152, 1440));
        assert_eq!(region((100.5, 60.5), size), (53, 1), "half up, as Math.round");
        assert_eq!(region((10.0, 2990.0), size), (0, 2880), "kept inside");
    }

    /// A square is `fillRect` from `x − (size >> 1)`: 1 is the pixel, 2
    /// reaches up and left, 3 is centred, 4 reaches two up and left; cut at
    /// the glyph's edge.
    #[test]
    fn a_square_is_fill_rect_s() {
        let red = [200, 0, 0];
        let painted = |size: u32, at: (i32, i32)| {
            let mut glyph = RgbaImage::new(8, 8);
            stamp(&mut glyph, at, size, red);
            let mut on: Vec<(u32, u32)> =
                glyph.enumerate_pixels().filter(|(_, _, p)| p[3] == 255).map(|(x, y, _)| (x, y)).collect();
            on.sort_unstable();
            on
        };
        assert_eq!(painted(1, (3, 3)), [(3, 3)]);
        assert_eq!(painted(2, (3, 3)), [(2, 2), (2, 3), (3, 2), (3, 3)]);
        assert_eq!(painted(3, (3, 3)).len(), 9);
        assert_eq!(painted(3, (3, 3))[0], (2, 2));
        assert_eq!(painted(4, (3, 3))[0], (1, 1));
        assert_eq!(painted(4, (0, 0)), [(0, 0), (0, 1), (1, 0), (1, 1)], "cut at the edge");
    }

    /// The walk between two moves is `onMove`'s: one pixel a step along
    /// the longer side, each rounded half up.
    #[test]
    fn the_walk_crosses_every_pixel() {
        assert_eq!(walk((0, 0), (4, 1)), [(1, 0), (2, 1), (3, 1), (4, 1)]);
        assert_eq!(walk((2, 2), (2, 2)), [(2, 2)]);
        assert_eq!(walk((5, 5), (2, 4)), [(4, 5), (3, 4), (2, 4)]);
    }
}
