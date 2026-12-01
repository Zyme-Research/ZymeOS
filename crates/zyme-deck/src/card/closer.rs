//! Closer (Zyme Draw's `closer.jsx` on `frameCardFactory.jsx`, #575): a
//! frame laid over the piece, the piece's own 4 : 5, which you move, scale
//! by its corners and turn by its knob; the deck commits it, and what it
//! holds is mapped onto the whole piece, what's outside gone. No detail is
//! restored: past twice the zoom the enlargement stops interpolating, so
//! the grain reads as square blocks (Zyme Draw's `CRISP_ZOOM`). Then the
//! round holds open on the crop until Continue (`postCommitReview`).
//!
//! The frame is the canvas's (`Canvas::lay_frame`, the Shape tool's
//! placement with its corners keeping the aspect, no edge handles and
//! never past the piece), as Zyme Draw's is a Fabric rect with its side
//! controls hidden, uniform scaling on and a cap at scale 1. The crop runs
//! on the worker (`commit_work`), the deck saying "Committing…" while it
//! does.

use std::sync::Arc;

use image::{Rgba, RgbaImage};
use zyme_canvas::Kind;
use zyme_canvas::shapes::{Frame, Primitive, Stencil};
use zyme_format::{Document, Layer};

use super::{Answer, COMMITTED, CONTINUE, Canvas, Card, Control, Ctx, Job, Picture, Review, reopen};
use crate::deck::Session;

/// `cardHints.closer.commitNote`, after the description while the frame is
/// live.
pub const COMMIT_NOTE: &str = "Draw from the deck to commit the re-frame as it stands: no restoration, no waiting.";

/// The frame's opening share of the piece, each way (`scaleX: 0.7`).
pub const OPENING: f32 = 0.7;

/// At this zoom and under, the enlargement interpolates; past it, it's
/// blocks (`closer.jsx`'s `CRISP_ZOOM`).
pub const CRISP_ZOOM: f64 = 2.0;

/// Zyme Draw's re-fill under the crop, where the frame reached past the
/// piece.
const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);

pub struct Closer {
    hint: &'static str,
    /// The frame as the commit lifted it, for the crop.
    frame: Option<Frame>,
}

impl Closer {
    pub fn new(hint: &'static str) -> Closer {
        Closer { hint, frame: None }
    }
}

/// The frame as it opens: centred, 70% of the piece each way, upright.
pub fn opening(size: (u32, u32)) -> Frame {
    let (width, height) = (size.0 as f32, size.1 as f32);
    Frame { centre: (width / 2.0, height / 2.0), size: (width * OPENING, height * OPENING), angle: 0.0 }
}

impl Card for Closer {
    /// The frame laid, with the Shape tool taken up first so it stays
    /// (another tool drops a placement).
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        let canvas = ctx.canvas;
        let size = canvas.piece.size();
        canvas.budget.open = true;
        canvas.choose_tool(Kind::Shape);
        let rectangle = Arc::new(Stencil::primitive(Primitive::Rectangle));
        canvas.lay_frame(rectangle, opening(size), (size.0 as f32, size.1 as f32));
        self.frame = None;
    }

    fn commit(&mut self, ctx: Ctx) {
        self.frame = ctx.canvas.lift_frame();
    }

    /// The crop, on the worker, from the piece as it stands.
    fn commit_work(&mut self, ctx: Ctx) -> Option<Job> {
        let frame = self.frame?;
        let master = zyme_format::flatten(&ctx.canvas.piece.doc);
        Some(Box::new(move || Box::new(reframe(&master, frame)) as Answer))
    }

    /// The crop becomes the piece, before the flatten.
    fn landed(&mut self, ctx: Ctx, answer: Answer) {
        let Ok(crop) = answer.downcast::<RgbaImage>() else { return };
        let mut doc = Document::new(crop.width(), crop.height());
        doc.layers.push(Layer::new("Closer", *crop));
        reopen(ctx.canvas, doc);
    }

    fn review(&self) -> Option<Review> {
        Some(Review { label: CONTINUE, wait: "" })
    }

    /// The description, then what the commit did.
    fn reviewing(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        vec![Control::Hint(format!("{} {COMMITTED}", self.hint))]
    }

    fn cleanup(&mut self, ctx: Ctx) {
        ctx.canvas.lift_frame();
    }

    /// The description, then what the deck will do (`CloserTools`).
    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        vec![Control::Hint(format!("{} {COMMIT_NOTE}", self.hint))]
    }

    fn tool(&self) -> Option<Kind> {
        Some(Kind::Shape)
    }

    /// The frame is no step: Zyme Draw's Closer has no Undo.
    fn undoes(&self) -> bool {
        false
    }
}

/// What `frame` holds of `master`, mapped onto a picture `master`'s size
/// (Zyme Draw's `commit`): centred, its turn undone, enlarged by the
/// master's width over the frame's, white where it reached past the
/// piece. Each new pixel's centre is taken back through that map; at
/// `CRISP_ZOOM` and under it's read by Catmull-Rom, the canvas's own
/// enlargement (`scale::resample`) and the nearest it has to the browser's
/// high-quality smoothing, and past it the source pixel under it, as a
/// canvas with smoothing off draws.
pub fn reframe(master: &RgbaImage, frame: Frame) -> RgbaImage {
    reframe_with(master, frame, |zoom| zoom <= CRISP_ZOOM)
}

/// The re-frame's zoom (`frameCardFactory.jsx`'s): the master's width over
/// the frame's.
pub fn zoom(master_width: u32, frame: Frame) -> f64 {
    f64::from(master_width) / f64::from(frame.size.0)
}

/// `reframe` with the pair's other knob, `frameCardFactory.jsx`'s
/// `smoothing(zoom)`: whether the enlargement interpolates at this zoom
/// (Closer's up to `CRISP_ZOOM`, Deeper's always).
pub fn reframe_with(master: &RgbaImage, frame: Frame, smoothing: fn(f64) -> bool) -> RgbaImage {
    let (width, height) = master.dimensions();
    let mut out = RgbaImage::from_pixel(width, height, WHITE);
    if width == 0 || height == 0 || frame.size.0 <= 0.0 {
        return out;
    }
    let zoom = zoom(width, frame);
    let smooth = smoothing(zoom);
    let (sin, cos) = f64::from(frame.angle).sin_cos();
    let (cx, cy) = (f64::from(frame.centre.0), f64::from(frame.centre.1));
    let (half_w, half_h) = (f64::from(width) / 2.0, f64::from(height) / 2.0);
    let (w, h) = (f64::from(width), f64::from(height));
    let row = |y: u32, line: &mut [u8]| {
        let dy = (f64::from(y) + 0.5 - half_h) / zoom;
        for (x, pixel) in (0..width).zip(line.as_chunks_mut::<4>().0) {
            let dx = (f64::from(x) + 0.5 - half_w) / zoom;
            let (sx, sy) = (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos);
            if !(0.0..w).contains(&sx) || !(0.0..h).contains(&sy) {
                continue;
            }
            let colour =
                if smooth { cubic(master, sx - 0.5, sy - 0.5) } else { master.get_pixel(sx as u32, sy as u32).0 };
            *pixel = colour;
        }
    };
    let stride = width as usize * 4;
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let band = (height as usize).div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (index, rows) in out.chunks_mut(band * stride).enumerate() {
            let row = &row;
            scope.spawn(move || {
                for (offset, line) in rows.chunks_exact_mut(stride).enumerate() {
                    row((index * band + offset) as u32, line);
                }
            });
        }
    });
    out
}

/// Catmull-Rom's four weights at `t` between the second and third taps.
fn weights(t: f64) -> [f64; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [(-t3 + 2.0 * t2 - t) / 2.0, (3.0 * t3 - 5.0 * t2 + 2.0) / 2.0, (-3.0 * t3 + 4.0 * t2 + t) / 2.0, (t3 - t2) / 2.0]
}

/// `source` at (`x`, `y`) in pixel centres' coordinates, by Catmull-Rom
/// over the 4 × 4 around it, premultiplied, its edges extending.
fn cubic(source: &RgbaImage, x: f64, y: f64) -> [u8; 4] {
    let (bx, by) = (x.floor(), y.floor());
    let (wx, wy) = (weights(x - bx), weights(y - by));
    let (last_x, last_y) = (i64::from(source.width()) - 1, i64::from(source.height()) - 1);
    let mut sum = [0.0f64; 4];
    for (j, wy) in (-1..=2).zip(wy) {
        let sy = (by as i64 + j).clamp(0, last_y) as u32;
        for (i, wx) in (-1..=2).zip(wx) {
            let sx = (bx as i64 + i).clamp(0, last_x) as u32;
            let [r, g, b, a] = source.get_pixel(sx, sy).0.map(f64::from);
            let weight = wx * wy;
            let alpha = a / 255.0;
            sum[0] += r * alpha * weight;
            sum[1] += g * alpha * weight;
            sum[2] += b * alpha * weight;
            sum[3] += a * weight;
        }
    }
    // Catmull-Rom overshoots at hard edges: colour can't be more than its
    // alpha.
    let alpha = sum[3].clamp(0.0, 255.0);
    if alpha <= 0.0 {
        return [0, 0, 0, 0];
    }
    let colour = |c: f64| (c.clamp(0.0, alpha) * 255.0 / alpha).round() as u8;
    [colour(sum[0]), colour(sum[1]), colour(sum[2]), alpha.round() as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An 8 × 10 piece whose every pixel says where it is.
    fn numbered() -> RgbaImage {
        RgbaImage::from_fn(8, 10, |x, y| Rgba([x as u8 * 30, y as u8 * 25, 7, 255]))
    }

    fn at(image: &RgbaImage, x: u32, y: u32) -> (u8, u8) {
        let [r, g, _, _] = image.get_pixel(x, y).0;
        (r / 30, g / 25)
    }

    /// Zyme Draw's arithmetic, worked by hand: a frame a quarter of the
    /// piece's width at its centre is a zoom of 4, past `CRISP_ZOOM`, so
    /// each new pixel is the source pixel its centre lands in. Column `x`
    /// lands at 4 + (x + 0.5 − 4) / 4, row `y` at 5 + (y + 0.5 − 5) / 4.
    #[test]
    fn a_crisp_crop_is_zyme_draw_s_arithmetic() {
        let crop = reframe(&numbered(), Frame { centre: (4.0, 5.0), size: (2.0, 2.5), angle: 0.0 });
        let columns: Vec<u8> = (0..8).map(|x| at(&crop, x, 4).0).collect();
        assert_eq!(columns, [3, 3, 3, 3, 4, 4, 4, 4]);
        let rows: Vec<u8> = (0..10).map(|y| at(&crop, 0, y).1).collect();
        assert_eq!(rows, [3, 4, 4, 4, 4, 5, 5, 5, 5, 6]);
    }

    /// A frame turned a quarter clockwise: its turn is undone, so the
    /// crop's right runs down the source. New (x, y) lands at the centre
    /// plus (−dy, dx), each the offset from the middle over the zoom.
    #[test]
    fn a_turned_frame_is_turned_back() {
        let frame = Frame { centre: (4.0, 5.0), size: (2.0, 2.5), angle: std::f32::consts::FRAC_PI_2 };
        let crop = reframe(&numbered(), frame);
        for (x, y) in [(0, 0), (7, 0), (3, 9), (6, 2)] {
            let (dx, dy) = ((x as f64 + 0.5 - 4.0) / 4.0, (y as f64 + 0.5 - 5.0) / 4.0);
            let (sx, sy) = ((4.0 - dy).floor() as u8, (5.0 + dx).floor() as u8);
            assert_eq!(at(&crop, x, y), (sx, sy), "({x}, {y})");
        }
    }

    /// Where the frame reaches past the piece the crop is Zyme Draw's
    /// white, and a frame the piece's own size where it stands is the
    /// piece again.
    #[test]
    fn past_the_piece_is_white_and_the_whole_is_the_identity() {
        let piece = numbered();
        let off = reframe(&piece, Frame { centre: (0.0, 0.0), size: (2.0, 2.5), angle: 0.0 });
        assert_eq!(off.get_pixel(0, 0), &WHITE);
        assert_ne!(off.get_pixel(7, 9), &WHITE);
        let whole = reframe(&piece, Frame { centre: (4.0, 5.0), size: (8.0, 10.0), angle: 0.0 });
        assert_eq!(whole, piece);
    }

    /// At twice the zoom and under, it's smooth: a hard edge enlarged
    /// gains values between its two sides; past it, only the two.
    #[test]
    fn up_to_twice_it_smooths_and_past_it_it_s_blocks() {
        let edge =
            RgbaImage::from_fn(8, 10, |x, _| if x < 4 { Rgba([0, 0, 0, 255]) } else { Rgba([200, 200, 200, 255]) });
        let values = |crop: &RgbaImage| {
            let mut values: Vec<u8> = (0..8).map(|x| crop.get_pixel(x, 5).0[0]).collect();
            values.dedup();
            values
        };
        let smooth = reframe(&edge, Frame { centre: (4.0, 5.0), size: (4.0, 5.0), angle: 0.0 });
        assert!(values(&smooth).len() > 2, "{:?}", values(&smooth));
        let crisp = reframe(&edge, Frame { centre: (4.0, 5.0), size: (3.0, 3.75), angle: 0.0 });
        assert_eq!(values(&crisp), [0, 200]);
    }
}
