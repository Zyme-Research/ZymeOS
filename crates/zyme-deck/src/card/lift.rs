//! Lift (Zyme Draw's `lift.jsx` on `liftSession.js`, #576): the clone
//! stamp. Drag a rectangle over the piece; on release a copy of its pixels
//! lifts free and follows the cursor; a click stamps it down. The source
//! stays as it was: nothing is removed, a second impression is added,
//! cropped where it runs off the edge. A round is as many of these as you
//! like.
//!
//! Zyme Draw's clone session, worked the same way: the marquee is clamped
//! to the piece, and a take smaller than 6 of its working pixels a side
//! (18 here, on the master) is a click, not a take. The copy is the
//! piece's whole master pixels, read from the piece as it stands with the
//! round's earlier copies in it (`take`), so cloning a place just stamped
//! takes what you see; it lifts from where it lies, offset from the
//! release so it doesn't jump, and lands on whole master pixels, 1:1.
//!
//! Deck lays it all itself (`Card::strokes`, `Card::follows`): the copies
//! go into a layer of their own over the piece, Zyme Draw's stamped
//! images, the one in hand drawn into it where it hangs and the layer put
//! back each time it moves, so it's in no history until the click. A
//! stamp is one undo step of that layer, the canvas's history, as Zyme
//! Draw's undo takes the last stamped copy away; while a copy is in hand
//! both are held (`Card::history`), as there. The marquee is the canvas's
//! marching ants (`Card::marquee`) where Zyme Draw draws a white rectangle
//! under a dashed black one. Esc discards the copy in hand, or clears a
//! marquee mid-drag, and otherwise passes along.

use image::{Rgba, RgbaImage};
use zyme_canvas::rect::Rect;
use zyme_format::Layer;

use super::{Canvas, Card, Control, Ctx, Hotkey, Input, Picture, Reply, Touch, reopen, take_doc};
use crate::deck::Session;

/// A take smaller than this a side, in master pixels, is a click: Zyme
/// Draw's 6 working pixels.
const MIN_LIFT: f32 = 6.0 * super::reveal::MASTER_SCALE as f32;

/// `cardHints.lift`.
pub const TAKE_HINT: &str = "Drag a rectangle over the piece. On release a copy lifts free and follows your cursor. Stamp as many copies as you like before drawing.";
pub const CARRY_HINT: &str = "A copy is following your cursor. Click to stamp it down. Esc discards it.";

/// The marquee's bounds (`marqueeBounds`): from its press to `to`, each
/// clamped to the piece, `[left, top, width, height]` in canvas pixels.
pub fn bounds(from: (f32, f32), to: (f32, f32), (width, height): (u32, u32)) -> [f32; 4] {
    let (w, h) = (width as f32, height as f32);
    let (x1, y1) = (from.0.clamp(0.0, w), from.1.clamp(0.0, h));
    let (x2, y2) = (to.0.clamp(0.0, w), to.1.clamp(0.0, h));
    [x1.min(x2), y1.min(y2), (x2 - x1).abs(), (y2 - y1).abs()]
}

/// JS's `Math.round`.
fn round(v: f32) -> i32 {
    (v + 0.5).floor() as i32
}

/// The rectangle a take copies (`beginCarry`'s `src`): whole master
/// pixels, at least one each way, `(x, y, width, height)`.
pub fn source([left, top, width, height]: [f32; 4]) -> (i32, i32, u32, u32) {
    (round(left), round(top), round(width).max(1) as u32, round(height).max(1) as u32)
}

/// `pixels` laid over `layer` at (`x`, `y`), source over, cropped at its
/// edges: where it reached.
fn lay(layer: &mut RgbaImage, pixels: &RgbaImage, (x, y): (i32, i32)) -> Rect {
    let (lw, lh) = (layer.width() as i32, layer.height() as i32);
    let reach = Rect {
        x0: x.clamp(0, lw),
        y0: y.clamp(0, lh),
        x1: (x + pixels.width() as i32).clamp(0, lw),
        y1: (y + pixels.height() as i32).clamp(0, lh),
    };
    for py in reach.y0..reach.y1 {
        for px in reach.x0..reach.x1 {
            let [r, g, b, a] = pixels.get_pixel((px - x) as u32, (py - y) as u32).0;
            if a == 0 {
                continue;
            }
            let under = layer.get_pixel_mut(px as u32, py as u32);
            if a == 255 {
                *under = Rgba([r, g, b, a]);
                continue;
            }
            let (sa, da) = (f32::from(a) / 255.0, f32::from(under.0[3]) / 255.0);
            let out = sa + da * (1.0 - sa);
            let mix = |s: u8, d: u8| ((f32::from(s) * sa + f32::from(d) * da * (1.0 - sa)) / out).round() as u8;
            *under = Rgba([mix(r, under.0[0]), mix(g, under.0[1]), mix(b, under.0[2]), (out * 255.0).round() as u8]);
        }
    }
    reach
}

/// `rect` of `from` put back into `layer`.
fn put_back(layer: &mut RgbaImage, from: &RgbaImage, rect: Rect) {
    for y in rect.y0..rect.y1 {
        for x in rect.x0..rect.x1 {
            layer.put_pixel(x as u32, y as u32, *from.get_pixel(x as u32, y as u32));
        }
    }
}

/// A copy in hand: its pixels, its offset from the pointer, where it
/// hangs now (and where it reached there), and the copies' layer as it
/// was before it lifted.
struct Carry {
    pixels: RgbaImage,
    offset: (f32, f32),
    at: (i32, i32),
    reached: Rect,
    kept: RgbaImage,
}

pub struct Lift {
    /// The copies' layer.
    layer: usize,
    /// A marquee being dragged: its press and where it's reached.
    marquee: Option<((f32, f32), (f32, f32))>,
    carry: Option<Carry>,
}

impl Lift {
    pub fn new() -> Lift {
        Lift { layer: 0, marquee: None, carry: None }
    }

    /// The marquee let go at `to`: a copy of what it holds lifts free
    /// where it lies, unless it was a click.
    fn take(&mut self, canvas: &mut Canvas, from: (f32, f32), to: (f32, f32)) -> bool {
        let size = canvas.piece.size();
        let box_ = bounds(from, to, size);
        if box_[2] < MIN_LIFT || box_[3] < MIN_LIFT {
            return false;
        }
        let (x, y, width, height) = source(box_);
        // The piece as it stands, the round's copies in it.
        let composite = zyme_format::flatten(&canvas.piece.doc);
        let pixels = RgbaImage::from_fn(width, height, |i, j| {
            let (px, py) = (x + i as i32, y + j as i32);
            if px < composite.width() as i32 && py < composite.height() as i32 {
                *composite.get_pixel(px as u32, py as u32)
            } else {
                Rgba([0, 0, 0, 0])
            }
        });
        let release = (to.0.clamp(0.0, size.0 as f32), to.1.clamp(0.0, size.1 as f32));
        let offset = (x as f32 - release.0, y as f32 - release.1);
        let Some(layer) = canvas.piece.doc.layers.get_mut(self.layer) else { return false };
        let kept = layer.pixels().clone();
        let reached = lay(layer.pixels_mut(), &pixels, (x, y));
        canvas.piece.touch(reached);
        self.carry = Some(Carry { pixels, offset, at: (x, y), reached, kept });
        true
    }

    /// The copy in hand follows the pointer to `to`, on whole master
    /// pixels.
    fn carry_to(&mut self, canvas: &mut Canvas, to: (f32, f32)) -> bool {
        let Some(carry) = &mut self.carry else { return false };
        let at = (round(to.0 + carry.offset.0), round(to.1 + carry.offset.1));
        if at == carry.at {
            return false;
        }
        let Some(layer) = canvas.piece.doc.layers.get_mut(self.layer) else { return false };
        let pixels = layer.pixels_mut();
        put_back(pixels, &carry.kept, carry.reached);
        let reached = lay(pixels, &carry.pixels, at);
        canvas.piece.touch(carry.reached.union(reached));
        (carry.at, carry.reached) = (at, reached);
        true
    }

    /// The click: the copy stamped where it hangs, one undo step.
    fn set_down(&mut self, canvas: &mut Canvas) -> bool {
        let Some(carry) = self.carry.take() else { return false };
        let Some(layer) = canvas.piece.doc.layers.get_mut(self.layer) else { return false };
        let laid = std::mem::replace(layer.pixels_mut(), carry.kept);
        canvas.piece.choose(self.layer);
        canvas.piece.settle_props();
        canvas.piece.set_layer_pixels(laid)
    }

    /// Esc: the copy in hand discarded, or the marquee cleared.
    fn cancel(&mut self, canvas: &mut Canvas) -> bool {
        if let Some(carry) = self.carry.take() {
            if let Some(layer) = canvas.piece.doc.layers.get_mut(self.layer) {
                put_back(layer.pixels_mut(), &carry.kept, carry.reached);
                canvas.piece.touch(carry.reached);
            }
            return true;
        }
        self.marquee.take().is_some()
    }
}

impl Default for Lift {
    fn default() -> Lift {
        Lift::new()
    }
}

impl Card for Lift {
    /// The copies' layer laid over the piece, empty.
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        let canvas = ctx.canvas;
        (self.marquee, self.carry) = (None, None);
        let mut doc = take_doc(canvas);
        let (width, height) = (doc.width, doc.height);
        self.layer = doc.layers.len();
        doc.layers.push(Layer::new("Lift", RgbaImage::new(width, height)));
        reopen(canvas, doc);
        canvas.piece.choose(self.layer);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        match input {
            Input::Hotkey("cancel") if self.cancel(ctx.canvas) => Reply::Changed,
            _ => Reply::Nothing,
        }
    }

    fn strokes(&self) -> bool {
        true
    }

    fn follows(&self) -> bool {
        self.carry.is_some()
    }

    /// A press stamps the copy in hand, or starts a marquee; its drag
    /// draws the marquee, and its release takes what it holds. With a copy
    /// in hand, the pointer's moves carry it.
    fn stroke(&mut self, ctx: Ctx, touch: Touch) -> bool {
        let canvas = ctx.canvas;
        match touch {
            Touch::Down(x, y) => {
                if self.carry.is_some() {
                    return self.set_down(canvas);
                }
                self.marquee = Some(((x, y), (x, y)));
                false
            }
            Touch::To(x, y) => {
                if self.carry.is_some() {
                    return self.carry_to(canvas, (x, y));
                }
                if let Some((_, now)) = &mut self.marquee {
                    *now = (x, y);
                }
                false
            }
            Touch::Up => match self.marquee.take() {
                Some((from, to)) => self.take(canvas, from, to),
                None => false,
            },
        }
    }

    fn marquee(&self) -> Option<[f32; 4]> {
        let ((x0, y0), (x1, y1)) = self.marquee?;
        Some([x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)])
    }

    /// Undo and Redo are held while a copy is in hand; the canvas's
    /// otherwise.
    fn history(&self, _canvas: &Canvas) -> Option<(bool, bool)> {
        self.carry.as_ref().map(|_| (false, false))
    }

    /// Esc while there's a take to back out of, else it passes along.
    fn hotkeys(&self) -> Vec<Hotkey> {
        if self.carry.is_none() && self.marquee.is_none() {
            return Vec::new();
        }
        vec![Hotkey { key: char::from(slint::platform::Key::Escape), shift: None, name: "cancel", sheet: false }]
    }

    /// A copy still in hand settles where it hangs; the copies stay for the
    /// deck's flatten.
    fn commit(&mut self, ctx: Ctx) {
        self.set_down(ctx.canvas);
        self.marquee = None;
    }

    fn cleanup(&mut self, _ctx: Ctx) {
        (self.marquee, self.carry) = (None, None);
    }

    /// `LiftTools`: the stage's hint, then Undo and Redo.
    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let hint = if self.carry.is_some() { CARRY_HINT } else { TAKE_HINT };
        vec![Control::Hint(hint.to_owned())]
    }

    /// Undo and Redo are offered, as `LiftTools` has them.
    fn undoes(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The marquee's bounds and the take's source are `liftSession.js`'s,
    /// worked from its arithmetic on the master: clamped to the piece,
    /// whole pixels, at least one each way.
    #[test]
    fn a_take_is_lift_session_s() {
        let size = (2400, 3000);
        assert_eq!(bounds((900.4, 700.6), (600.2, 1000.0), size), [600.2, 700.6, 900.4 - 600.2, 1000.0 - 700.6]);
        assert_eq!(bounds((-50.0, 2900.0), (100.0, 3100.0), size), [0.0, 2900.0, 100.0, 100.0], "clamped");
        assert_eq!(source([600.2, 700.6, 300.2, 299.4]), (600, 701, 300, 299));
        assert_eq!(source([10.5, 0.0, 0.2, 18.0]), (11, 0, 1, 18), "half up, as Math.round; at least one");
    }

    /// A copy laid past the edge is cropped there; a transparent pixel
    /// leaves what's under it.
    #[test]
    fn a_copy_is_cropped_at_the_edge() {
        let mut layer = RgbaImage::from_pixel(10, 10, Rgba([9, 9, 9, 255]));
        let mut copy = RgbaImage::from_pixel(4, 4, Rgba([200, 0, 0, 255]));
        copy.put_pixel(3, 3, Rgba([0, 0, 0, 0]));
        let reached = lay(&mut layer, &copy, (7, 7));
        assert_eq!((reached.x0, reached.y0, reached.x1, reached.y1), (7, 7, 10, 10));
        assert_eq!(layer.get_pixel(7, 7).0, [200, 0, 0, 255]);
        assert_eq!(layer.get_pixel(6, 6).0, [9, 9, 9, 255]);
    }
}
