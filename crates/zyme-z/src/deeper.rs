//! Deeper ([469], Image ▸ Deeper): Deck's Deeper card in Z, in place. A
//! frame in the canvas's own proportions is laid over it (the canvas's
//! frame route, `Canvas::lay_frame_with`, as Deck's Closer lays one): 70%
//! each way and centred, moved from inside and scaled by its corners with
//! the aspect kept, upright, never larger than the canvas and never
//! smaller than a quarter of it each way, the most the model's ×4 brings
//! back. Enter commits it, Esc drops it.
//!
//! The commit runs on a thread of its own (`Job::run`): the visible
//! document flattened, cropped to the frame (whole pixels, transparent
//! where the frame reaches past the canvas), made four times bigger by
//! Real-ESRGAN through the Upscaler's library (`zyme_upscaler`, its model
//! files, tiles, threads and ONNX Runtime) at its true pixels, and drawn
//! back at the canvas's size with Lanczos3. Its answer replaces the
//! document as one layer, one undo step (`Canvas::replace_with`). Where
//! the model or the runtime isn't there (or the run fails) the crop is
//! enlarged plainly, with Lanczos3, and the status line says why, as Deck's
//! Deeper stands without its model. Nothing is downloaded.

use std::sync::Arc;

use image::RgbaImage;
use image::imageops::{self, FilterType};
use zyme_canvas::shapes::Frame;
use zyme_canvas::{Framing, Primitive, Stencil};
use zyme_format::{Document, Layer};
use zyme_upscaler::{Options, Scale, Upscaler};

/// The frame's opening share of the canvas, each way (Deck's Closer's
/// `OPENING`, Zyme Draw's `scaleX: 0.7`).
pub const OPENING: f32 = 0.7;

/// The model's own factor, the most it enlarges: the frame is never
/// smaller than the canvas over this, each way.
pub const MOST: u32 = 4;

/// The layer it lays, and the start of its lineage.
pub const NAME: &str = "Deeper";

/// How the Upscaler is opened: as Deck's Deeper opens it, the general
/// model alone at full denoise, the threads the library's default.
pub const OPTIONS: Options = Options { denoise: 1.0, threads: None };

/// What opens the Upscaler: `Upscaler::open` in the program, a stand-in in
/// the tests, so no test loads the model.
pub type Opener = fn(Options) -> Result<Upscaler, zyme_upscaler::Error>;

/// The frame as it opens on a canvas `size` big: centred, 70% each way,
/// upright.
pub fn opening(size: (u32, u32)) -> Frame {
    let (width, height) = (size.0 as f32, size.1 as f32);
    Frame { centre: (width / 2.0, height / 2.0), size: (width * OPENING, height * OPENING), angle: 0.0 }
}

/// How it may change on a canvas `size` big: up to the whole canvas, down
/// to a quarter of it each way, and never turned.
pub fn framing(size: (u32, u32)) -> Framing {
    let (width, height) = (size.0 as f32, size.1 as f32);
    let most = MOST as f32;
    Framing { largest: (width, height), smallest: (width / most, height / most), upright: true }
}

/// The frame's stencil: a plain rectangle.
pub fn stencil() -> Arc<Stencil> {
    Arc::new(Stencil::primitive(Primitive::Rectangle))
}

/// The work a commit leaves for the thread: the document as it stood, the
/// frame, and what opens the model.
pub struct Job {
    pub id: u64,
    pub doc: Document,
    pub frame: Frame,
    pub opener: Opener,
}

/// What came back: the canvas's size it was made for, the picture at that
/// size, and why the model wasn't used, if it wasn't.
pub struct Done {
    pub id: u64,
    pub size: (u32, u32),
    pub pixels: RgbaImage,
    pub plain: Option<String>,
}

impl Job {
    /// Flattened, cropped and brought back to the canvas's size: by the
    /// model, or plainly where it can't be had.
    pub fn run(self) -> Done {
        let size = (self.doc.width, self.doc.height);
        let flat = zyme_format::flatten(&self.doc);
        let crop = crop(&flat, self.frame);
        let deepened = (self.opener)(OPTIONS).and_then(|upscaler| upscale(&crop, size, &upscaler));
        let (pixels, plain) = match deepened {
            Ok(pixels) => (pixels, None),
            Err(why) => {
                eprintln!("zyme-z: Deeper enlarges the crop plainly: {why}");
                (resized(crop, size), Some(why.to_string()))
            }
        };
        Done { id: self.id, size, pixels, plain }
    }
}

/// The whole pixels `frame` holds of `flat`: its edges rounded to the
/// nearest pixel, at least one each way, transparent where it reaches
/// past the canvas.
pub fn crop(flat: &RgbaImage, frame: Frame) -> RgbaImage {
    let (fw, fh) = frame.size;
    let x0 = (frame.centre.0 - fw / 2.0).round() as i64;
    let y0 = (frame.centre.1 - fh / 2.0).round() as i64;
    let (width, height) = ((fw.round() as u32).max(1), (fh.round() as u32).max(1));
    let mut out = RgbaImage::new(width, height);
    imageops::overlay(&mut out, flat, -x0, -y0);
    out
}

/// `crop` made four times bigger by the model, then drawn at `size`.
pub fn upscale(crop: &RgbaImage, size: (u32, u32), upscaler: &Upscaler) -> Result<RgbaImage, zyme_upscaler::Error> {
    let big = upscaler.upscale(crop, Scale::X4, zyme_upscaler::default_tile())?;
    Ok(resized(big, size))
}

/// `picture` at `size`, by Lanczos3; as it is if it's that size already.
fn resized(picture: RgbaImage, size: (u32, u32)) -> RgbaImage {
    if picture.dimensions() == size {
        return picture;
    }
    imageops::resize(&picture, size.0, size.1, FilterType::Lanczos3)
}

/// The one layer it lays: named Deeper, its lineage naming Deeper and what
/// the piece came from.
pub fn layer(pixels: RgbaImage, from: Option<&str>) -> Layer {
    let mut layer = Layer::new(NAME, pixels);
    layer.props.derived_from = Some(match from {
        Some(from) => format!("{NAME} of {from}"),
        None => NAME.to_owned(),
    });
    layer
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use image::Rgba;
    use zyme_upscaler::Network;

    /// The model's stand-in: no features, so the ×4 is the picture enlarged
    /// by nearest neighbour (the network's own add), and no model loaded.
    pub struct Nearest;

    impl Network for Nearest {
        fn features(&self, _input: Vec<f32>, height: usize, width: usize) -> Result<Vec<f32>, zyme_upscaler::Error> {
            // The body's 48 planes (3 colours × 4 × 4).
            Ok(vec![0.0; 48 * height * width])
        }
    }

    pub fn nearest(_: Options) -> Result<Upscaler, zyme_upscaler::Error> {
        Ok(Upscaler::with_network(Box::new(Nearest)))
    }

    pub fn missing(_: Options) -> Result<Upscaler, zyme_upscaler::Error> {
        Err(zyme_upscaler::Error::Missing("realesr-general-x4v3.onnx".into()))
    }

    #[test]
    fn the_frame_opens_at_70_percent_and_stops_at_a_quarter() {
        let frame = opening((2400, 3000));
        assert_eq!(frame.centre, (1200.0, 1500.0));
        assert!((frame.size.0 - 1680.0).abs() < 1e-3 && (frame.size.1 - 2100.0).abs() < 1e-3);
        let framing = framing((2400, 3000));
        assert_eq!(framing, Framing { largest: (2400.0, 3000.0), smallest: (600.0, 750.0), upright: true });
    }

    /// The crop is the frame's whole pixels, and past the canvas it's clear.
    #[test]
    fn the_crop_is_the_frame_s_pixels() {
        let flat = RgbaImage::from_fn(8, 10, |x, y| Rgba([x as u8, y as u8, 7, 255]));
        let crop = crop(&flat, Frame { centre: (4.0, 5.0), size: (2.0, 2.5), angle: 0.0 });
        assert_eq!(crop.dimensions(), (2, 3));
        assert_eq!(crop.get_pixel(0, 0), &Rgba([3, 4, 7, 255]));
        let off = super::crop(&flat, Frame { centre: (0.0, 0.0), size: (2.0, 2.0), angle: 0.0 });
        assert_eq!(off.get_pixel(0, 0), &Rgba([0, 0, 0, 0]));
        assert_eq!(off.get_pixel(1, 1), &Rgba([0, 0, 7, 255]));
    }

    /// Without the model the crop is enlarged plainly, and why is kept.
    #[test]
    fn without_the_model_the_crop_is_enlarged_plainly() {
        let mut doc = Document::new(8, 10);
        doc.layers.push(Layer::new("flat", RgbaImage::from_pixel(8, 10, Rgba([90, 20, 200, 255]))));
        let frame = Frame { centre: (4.0, 5.0), size: (4.0, 5.0), angle: 0.0 };
        let done = Job { id: 1, doc, frame, opener: missing }.run();
        assert_eq!(done.pixels.dimensions(), (8, 10));
        assert!(done.plain.as_deref().is_some_and(|why| why.contains("isn't installed")), "{:?}", done.plain);
        assert!(done.pixels.pixels().all(|pixel| pixel == &Rgba([90, 20, 200, 255])));
    }

    #[test]
    fn its_lineage_names_deeper() {
        let pixels = RgbaImage::new(1, 1);
        assert_eq!(layer(pixels.clone(), None).props.derived_from.as_deref(), Some("Deeper"));
        assert_eq!(layer(pixels, Some("scan.png")).props.derived_from.as_deref(), Some("Deeper of scan.png"));
    }

    #[test]
    #[ignore]
    fn measure_deeper() {
        for (w, h) in [(2400u32, 3000u32), (4096, 4096)] {
            let mut doc = Document::new(w, h);
            let mut s: u32 = 7;
            doc.layers.push(Layer::new(
                "n",
                RgbaImage::from_fn(w, h, |x, y| {
                    s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                    Rgba([(x ^ y) as u8, (s >> 24) as u8, (x / 7) as u8, 255])
                }),
            ));
            for share in [0.25f32, 0.7] {
                let frame = Frame {
                    centre: (w as f32 / 2.0, h as f32 / 2.0),
                    size: (w as f32 * share, h as f32 * share),
                    angle: 0.0,
                };
                let t = std::time::Instant::now();
                let done = Job { id: 1, doc: doc.clone(), frame, opener: Upscaler::open }.run();
                eprintln!("MEASURE {w}x{h} share {share}: {:.1} s plain={:?}", t.elapsed().as_secs_f64(), done.plain);
            }
        }
    }
}
