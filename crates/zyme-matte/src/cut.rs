//! A picture and its mask made into a cut-out: the mask becomes the alpha,
//! and the result is trimmed to the subject's bounds.

use image::{GrayImage, RgbaImage, imageops};

/// The faintest mask value that counts as subject when trimming: below it
/// is the model's haze, which would otherwise stop the trim from ever
/// cropping anything. Pixels under it keep their faint alpha inside the
/// bounds.
pub const FLOOR: u8 = 16;

/// The smallest rectangle `(x, y, width, height)` holding every mask value
/// at or above [`FLOOR`]. `None` if there's no subject.
pub fn bounds(mask: &GrayImage) -> Option<(u32, u32, u32, u32)> {
    bounds_at(mask, FLOOR)
}

/// [`bounds`] at another floor: every mask value at or above `floor`
/// (taken as at least 1, so a mask of nothing has no bounds).
pub fn bounds_at(mask: &GrayImage, floor: u8) -> Option<(u32, u32, u32, u32)> {
    let floor = floor.max(1);
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for (x, y, value) in mask.enumerate_pixels() {
        if value.0[0] < floor {
            continue;
        }
        found = Some(match found {
            None => (x, y, x, y),
            Some((left, top, right, bottom)) => (left.min(x), top.min(y), right.max(x), bottom.max(y)),
        });
    }
    found.map(|(left, top, right, bottom)| (left, top, right - left + 1, bottom - top + 1))
}

/// `image` with `mask` as its alpha (multiplied into any alpha it had),
/// trimmed to the subject's [`bounds`] if `trim`. `None` if trimming and
/// there's no subject, or the two aren't the same size. [`cut_at`] edge 0.
pub fn cut(image: &RgbaImage, mask: &GrayImage, trim: bool) -> Option<RgbaImage> {
    cut_at(image, mask, trim, 0)
}

/// `mask` with every value under `edge` dropped to 0: the mask a cut-out at
/// that edge has, as Matte's window writes it beside one.
pub fn edged(mask: &GrayImage, edge: u8) -> GrayImage {
    let mut out = mask.clone();
    for value in out.pixels_mut() {
        if value.0[0] < edge {
            value.0[0] = 0;
        }
    }
    out
}

/// A cut-out at a chosen edge, as Matte's window makes them: the mask
/// [`edged`] at `edge` becomes the alpha, so what's under it is dropped,
/// and the trim is to [`bounds_at`] the edge or [`FLOOR`], whichever is
/// higher. Edge 0 is the model's mask as it is, and [`cut`] exactly.
pub fn cut_at(image: &RgbaImage, mask: &GrayImage, trim: bool, edge: u8) -> Option<RgbaImage> {
    if image.dimensions() != mask.dimensions() {
        return None;
    }
    let edged = edged(mask, edge);
    let (x, y, width, height) =
        if trim { bounds_at(&edged, edge.max(FLOOR))? } else { (0, 0, image.width(), image.height()) };
    let mut out = imageops::crop_imm(image, x, y, width, height).to_image();
    let alpha = imageops::crop_imm(&edged, x, y, width, height).to_image();
    for (pixel, value) in out.pixels_mut().zip(alpha.pixels()) {
        pixel.0[3] = ((u16::from(pixel.0[3]) * u16::from(value.0[0]) + 127) / 255) as u8;
    }
    Some(out)
}
