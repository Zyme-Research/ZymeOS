//! Cut out subject ([87]): the model run on a layer of an app's piece, off
//! the UI thread. Z makes the mask an ordinary selection ([81]) to refine
//! and then cut or copy; Promise erases everything but the subject, for
//! good ([208]). Nothing is cut or masked here. Moved here from Z ([208]) so
//! the two run it alike.
//!
//! The layer is copied as it shows (through an enabled mask) on the UI
//! thread, and the model runs on a thread of its own, so the window never
//! waits on it. The mask comes back at the layer's own size and is placed
//! where the layer lies on the canvas, which is also its scale: a resized
//! layer's pixels are already at its size on the canvas.
//!
//! The model is loaded once per run of the app and shared by every request
//! (`matte`); the first use downloads its weights, the line saying so going
//! to the status line. It runs on ONNX Runtime ([455], [459]); where its
//! library can't be loaded, the request says the cutout can't run here and
//! why, as any other failure is said.

use std::sync::{Arc, Mutex, PoisonError};

use crate::{Error, FLOOR, Matte, Model};
use image::{GrayImage, Luma, Rgba, RgbaImage};

/// What the worker needs to cut out one layer's subject.
pub struct Job {
    /// The request's number: a newer one supersedes it.
    pub id: u64,
    /// The current layer's pixels as they show.
    pub pixels: RgbaImage,
    /// Where its corner lies on the canvas.
    pub at: (i32, i32),
    /// The canvas's size when it was asked.
    pub canvas: (u32, u32),
}

/// A request done: the selection's mask, the canvas's size, or why not.
pub struct Done {
    pub id: u64,
    pub canvas: (u32, u32),
    pub result: Result<GrayImage, String>,
}

impl Job {
    /// Runs `mask` (the model, or a stand-in in tests) on the layer laid
    /// over white, and places what it finds on the canvas.
    pub fn run(self, mask: impl FnOnce(&RgbaImage) -> Result<GrayImage, String>) -> Done {
        let Job { id, pixels, at, canvas } = self;
        let result = mask(&over_white(&pixels)).and_then(|found| {
            if found.dimensions() == pixels.dimensions() {
                Ok(place(&found, &pixels, at, canvas))
            } else {
                Err("the cutout came back at the wrong size".to_owned())
            }
        });
        Done { id, canvas, result }
    }
}

/// The layer laid over white: what's hidden or transparent reads as a
/// plain ground to the model, not as whatever colour it happens to hold.
fn over_white(pixels: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(pixels.width(), pixels.height(), |x, y| {
        let [r, g, b, a] = pixels.get_pixel(x, y).0;
        let over = |c: u8| ((u32::from(c) * u32::from(a) + 255 * (255 - u32::from(a)) + 127) / 255) as u8;
        Rgba([over(r), over(g), over(b), 255])
    })
}

/// The mask `found` for the layer `pixels` (the same size), placed with
/// its corner at `at` on a canvas `canvas` big: each value times the
/// layer's alpha there, so nothing transparent is selected, the model's
/// faint haze (under `FLOOR`) left out, and what hangs off the canvas
/// dropped.
pub fn place(found: &GrayImage, pixels: &RgbaImage, at: (i32, i32), canvas: (u32, u32)) -> GrayImage {
    let mut out = GrayImage::new(canvas.0, canvas.1);
    let (width, height) = found.dimensions();
    let x0 = at.0.max(0);
    let y0 = at.1.max(0);
    let x1 = (i64::from(at.0) + i64::from(width)).min(i64::from(canvas.0)) as i32;
    let y1 = (i64::from(at.1) + i64::from(height)).min(i64::from(canvas.1)) as i32;
    for y in y0..y1 {
        for x in x0..x1 {
            let (lx, ly) = ((x - at.0) as u32, (y - at.1) as u32);
            let value = found.get_pixel(lx, ly)[0];
            if value < FLOOR {
                continue;
            }
            let alpha = u32::from(pixels.get_pixel(lx, ly)[3]);
            let value = ((u32::from(value) * alpha + 127) / 255) as u8;
            out.put_pixel(x as u32, y as u32, Luma([value]));
        }
    }
    out
}

/// The model, loaded once and shared by every request. A second request
/// while the first loads (or downloads) waits for it rather than
/// downloading beside it.
static MATTE: Mutex<Option<Arc<Matte>>> = Mutex::new(None);

/// The model, loaded (and its weights downloaded, `notice` saying so) the
/// first time.
pub fn matte(notice: impl FnOnce(&str)) -> Result<Arc<Matte>, String> {
    let mut held = MATTE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(matte) = held.as_ref() {
        return Ok(Arc::clone(matte));
    }
    let matte = Arc::new(Matte::open(Model::default(), notice).map_err(readable)?);
    *held = Some(Arc::clone(&matte));
    Ok(matte)
}

/// What the status line says where ONNX Runtime can't be loaded: the
/// cutout stays in the menu and says plainly why it can't run (principle
/// 10); the whole reason goes to stderr.
pub const UNAVAILABLE: &str = "the cutout can't run here: ONNX Runtime isn't installed (the zyme-onnxruntime package).";

/// Why the model couldn't run, short enough for the status line. The
/// whole of it goes to stderr, named after the program running it
/// (`zyme-z: cut out subject: …`).
pub fn readable(error: Error) -> String {
    eprintln!("{}: cut out subject: {error}", program());
    match error {
        Error::Download { .. } => {
            "the cutout model isn't downloaded yet and there's no network: connect, and it downloads once (4.6 MB)."
                .to_owned()
        }
        Error::Unavailable(_) => UNAVAILABLE.to_owned(),
        other => other.to_string(),
    }
}

/// The running program's file name, for its lines on stderr.
fn program() -> String {
    std::env::args_os()
        .next()
        .and_then(|arg| std::path::Path::new(&arg).file_name().map(|name| name.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "zyme".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mask_lands_where_the_layer_lies_through_its_alpha() {
        // A 4 × 3 layer, its right column transparent, hanging off the
        // canvas's left edge by one.
        let pixels = RgbaImage::from_fn(4, 3, |x, _| Rgba([10, 20, 30, if x == 3 { 0 } else { 255 }]));
        let found = GrayImage::from_fn(4, 3, |x, y| Luma([if y == 2 { 8 } else { 200 + x as u8 }]));
        let mask = place(&found, &pixels, (-1, 2), (5, 6));
        assert_eq!(mask.dimensions(), (5, 6));
        let row = |y: u32| (0..5).map(|x| mask.get_pixel(x, y)[0]).collect::<Vec<_>>();
        assert_eq!(row(1), [0; 5], "above the layer");
        assert_eq!(row(2), [201, 202, 0, 0, 0], "the column off the canvas dropped, the transparent one not selected");
        assert_eq!(row(3), [201, 202, 0, 0, 0]);
        assert_eq!(row(4), [0; 5], "haze under the floor left out");
    }

    #[test]
    fn the_model_sees_the_layer_over_white() {
        let pixels = RgbaImage::from_fn(2, 1, |x, _| Rgba([0, 0, 0, if x == 0 { 255 } else { 0 }]));
        let white = over_white(&pixels);
        assert_eq!(white.get_pixel(0, 0).0, [0, 0, 0, 255]);
        assert_eq!(white.get_pixel(1, 0).0, [255, 255, 255, 255]);
    }

    #[test]
    fn a_missing_runtime_is_said_plainly() {
        let unavailable = zyme_onnx::Unavailable::new("libonnxruntime.so.1: cannot open shared object file");
        assert_eq!(readable(Error::Unavailable(unavailable.clone())), UNAVAILABLE);
        // The whole of it, as stderr has it.
        let whole = Error::Unavailable(unavailable).to_string();
        assert!(whole.starts_with("the cutout can't run here: ONNX Runtime can't be loaded"), "{whole}");
    }

    #[test]
    fn a_mask_of_the_wrong_size_is_an_error() {
        let job = Job { id: 1, pixels: RgbaImage::new(4, 4), at: (0, 0), canvas: (8, 8) };
        let done = job.run(|_| Ok(GrayImage::new(3, 3)));
        assert!(done.result.is_err());
    }
}
