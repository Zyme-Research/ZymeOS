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
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for (x, y, value) in mask.enumerate_pixels() {
        if value.0[0] < FLOOR {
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
/// there's no subject, or the two aren't the same size.
pub fn cut(image: &RgbaImage, mask: &GrayImage, trim: bool) -> Option<RgbaImage> {
    if image.dimensions() != mask.dimensions() {
        return None;
    }
    let mut out = image.clone();
    for (pixel, value) in out.pixels_mut().zip(mask.pixels()) {
        pixel.0[3] = ((u16::from(pixel.0[3]) * u16::from(value.0[0]) + 127) / 255) as u8;
    }
    if !trim {
        return Some(out);
    }
    let (x, y, width, height) = bounds(mask)?;
    Some(imageops::crop_imm(&out, x, y, width, height).to_image())
}
