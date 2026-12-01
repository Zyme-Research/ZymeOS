//! Deeper (Zyme Draw's `deeper.jsx` on `frameCardFactory.jsx`, #577):
//! Closer's frame session, the re-frame always smoothed, then detail
//! restored into the enlargement. Zooming in means fewer true pixels, so
//! past a zoom of 1.05 the re-frame is resampled at its true source detail
//! (the master's width over the zoom, clamped to 600–1200 px wide), made
//! four times bigger by Real-ESRGAN and drawn back at the master's size.
//!
//! The model runs through the Upscaler's library (`zyme_upscaler`: its
//! model files, tiling, threads and engine, ONNX Runtime alone) on the
//! worker (`commit_work`), with Zyme Draw's sidecar's model alone
//! (`realesr-general-x4v3`, denoise 1). As in Zyme Draw, the crop lands in
//! the piece at once and the detail arrives into it: the round is held
//! open on the crop with the wait note beside it while the worker runs.
//! Where the model can't be opened or run (no model, or no ONNX Runtime
//! to run it on), the plain re-frame stands,
//! Zyme Draw's degraded path, which says nothing more. Nothing is
//! downloaded.

use image::RgbaImage;
use image::imageops::{self, FilterType};
use zyme_canvas::Kind;
use zyme_canvas::shapes::Frame;
use zyme_format::{Document, Layer};
use zyme_upscaler::{Options, Scale, Upscaler};

use super::closer::{self, Closer};
use super::{Answer, COMMITTED, CONTINUE, Canvas, Card, Control, Ctx, Job, Picture, Review, reopen};
use crate::deck::Session;

/// `cardHints.deeper.commitNote`, after the description while the frame is
/// live.
pub const COMMIT_NOTE: &str =
    "Draw from the deck to commit the re-frame; restoring detail into the enlargement takes a few seconds.";

/// `cardHints.deeper.restoring`, the review's wait note while the worker
/// restores (`deeperReview`).
pub const RESTORING: &str = "Restoring detail into the enlargement…";

/// Past this zoom the detail is restored; at it and under, the re-frame
/// alone is the result (`zoom > 1.05`).
pub const RESTORE_ZOOM: f64 = 1.05;

/// The width the re-frame is resampled to before the model, at least and
/// at most (`restoreDetail`'s clamp, bounding the model's time).
pub const INPUT_WIDTHS: (u32, u32) = (600, 1200);

/// How the Upscaler is opened for Deeper: its model alone at full denoise,
/// as Zyme Draw's sidecar runs `realesr-general-x4v3` with no companion;
/// the threads the library's default.
pub const OPTIONS: Options = Options { denoise: 1.0, threads: None };

/// What opens the Upscaler: `Upscaler::open` in the program, a stand-in in
/// the tests, so no test loads the model.
pub type Opener = fn(Options) -> Result<Upscaler, zyme_upscaler::Error>;

pub struct Deeper {
    /// The frame session, Closer's own (`makeFrameCardHooks`).
    frame: Closer,
    hint: &'static str,
    opener: Opener,
    /// The crop and its zoom, waiting for the worker's restore.
    reframed: Option<(RgbaImage, f64)>,
}

impl Deeper {
    pub fn new(hint: &'static str, opener: Opener) -> Deeper {
        Deeper { frame: Closer::new(hint), hint, opener, reframed: None }
    }
}

impl Card for Deeper {
    fn begin(&mut self, ctx: Ctx, pictures: Vec<Picture>, note: Option<String>) {
        self.reframed = None;
        self.frame.begin(ctx, pictures, note);
    }

    /// The frame lifted and the crop laid in the piece at once, as Zyme
    /// Draw shows it before the restore is asked for; kept for the worker
    /// when the zoom is past `RESTORE_ZOOM`.
    fn commit(&mut self, ctx: Ctx) {
        let Some(frame) = ctx.canvas.lift_frame() else { return };
        let master = zyme_format::flatten(&ctx.canvas.piece.doc);
        let (crop, zoom) = reframed(&master, frame);
        lay(ctx.canvas, crop.clone());
        self.reframed = (zoom > RESTORE_ZOOM).then_some((crop, zoom));
    }

    /// The restore, on the worker: `Some` with the detail drawn back at the
    /// master's size, or `None` where the model couldn't be had.
    fn commit_work(&mut self, _ctx: Ctx) -> Option<Job> {
        let (crop, zoom) = self.reframed.take()?;
        let opener = self.opener;
        Some(Box::new(move || {
            let restored = opener(OPTIONS).and_then(|upscaler| restore(&crop, zoom, &upscaler));
            let restored = restored.map_err(|why| eprintln!("zyme-deck: Deeper keeps the plain re-frame: {why}")).ok();
            Box::new(restored) as Answer
        }))
    }

    /// The restored crop becomes the piece, before the flatten; without
    /// one, the plain re-frame already there stands.
    fn landed(&mut self, ctx: Ctx, answer: Answer) {
        if let Ok(restored) = answer.downcast::<Option<RgbaImage>>()
            && let Some(restored) = *restored
        {
            lay(ctx.canvas, restored);
        }
    }

    fn review(&self) -> Option<Review> {
        Some(Review { label: CONTINUE, wait: RESTORING })
    }

    /// The description, then what the commit did (`DeeperTools`).
    fn reviewing(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        vec![Control::Hint(format!("{} {COMMITTED}", self.hint))]
    }

    fn cleanup(&mut self, ctx: Ctx) {
        self.reframed = None;
        self.frame.cleanup(ctx);
    }

    /// The description, then what the deck will do (`DeeperTools`).
    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        vec![Control::Hint(format!("{} {COMMIT_NOTE}", self.hint))]
    }

    fn tool(&self) -> Option<Kind> {
        Some(Kind::Shape)
    }

    /// The frame is no step: Zyme Draw's Deeper has no Undo.
    fn undoes(&self) -> bool {
        false
    }
}

/// `master` re-framed to `frame` as Deeper's commit does, always smoothed
/// (`frameCardFactory.jsx`'s default `smoothing`), and its zoom.
pub fn reframed(master: &RgbaImage, frame: Frame) -> (RgbaImage, f64) {
    (closer::reframe_with(master, frame, |_| true), closer::zoom(master.width(), frame))
}

/// `crop` as the whole piece.
fn lay(canvas: &mut Canvas, crop: RgbaImage) {
    let mut doc = Document::new(crop.width(), crop.height());
    doc.layers.push(Layer::new("Deeper", crop));
    reopen(canvas, doc);
}

/// The size the re-frame is resampled to for the model: its true source
/// detail, the width over the zoom clamped to `INPUT_WIDTHS`, rounded, the
/// height keeping the aspect (`restoreDetail`'s `inputW`, `inputH`).
pub fn input_size(width: u32, height: u32, zoom: f64) -> (u32, u32) {
    let (least, most) = (f64::from(INPUT_WIDTHS.0), f64::from(INPUT_WIDTHS.1));
    let input_width = (f64::from(width) / zoom).clamp(least, most).round();
    let input_height = (input_width * f64::from(height) / f64::from(width)).round();
    (input_width as u32, input_height as u32)
}

/// Zyme Draw's `restoreDetail`: `crop` resampled at its true source detail
/// (`input_size`), made four times bigger by the model (fixed ×4, in the
/// Upscaler's tiles for this machine) and drawn back at `crop`'s size.
/// Both resamples are Lanczos3, the Upscaler's own, where the browser's
/// are its high-quality smoothing.
pub fn restore(crop: &RgbaImage, zoom: f64, upscaler: &Upscaler) -> Result<RgbaImage, zyme_upscaler::Error> {
    let (width, height) = crop.dimensions();
    let (input_width, input_height) = input_size(width, height, zoom);
    let input = imageops::resize(crop, input_width, input_height, FilterType::Lanczos3);
    let restored = upscaler.upscale(&input, Scale::X4, zyme_upscaler::default_tile())?;
    if restored.dimensions() == (width, height) {
        return Ok(restored);
    }
    Ok(imageops::resize(&restored, width, height, FilterType::Lanczos3))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `restoreDetail`'s clamp on the master, 2400 × 3000: a zoom of 1.5
    /// would be 1600 wide and is held to 1200; 3 is 800; 4 reaches the
    /// master in one ×4; 10 would be 240 and is held to 600.
    #[test]
    fn the_input_is_the_true_source_detail_clamped() {
        assert_eq!(input_size(2400, 3000, 1.5), (1200, 1500));
        assert_eq!(input_size(2400, 3000, 3.0), (800, 1000));
        assert_eq!(input_size(2400, 3000, 4.0), (600, 750));
        assert_eq!(input_size(2400, 3000, 10.0), (600, 750));
        // Math.round on both sides: 2400 / 2.7 = 888.9 → 889, its height
        // 889 × 1.25 = 1111.25 → 1111.
        assert_eq!(input_size(2400, 3000, 2.7), (889, 1111));
    }
}
