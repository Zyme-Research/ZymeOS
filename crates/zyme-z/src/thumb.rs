//! The layer rows' thumbnails ([85]): the layer's pixels on the paper, and
//! beside them its mask, if it has one, over the same bounds. Clicking one
//! targets it (Photoshop's way): the brushes paint the pixels or the mask.
//!
//! Each is point-sampled, a pixel of the layer per thumbnail pixel, so it
//! costs what the thumbnail's own pixels do whatever the layer's size, and
//! is made afresh each time the panel is shown, with nothing to keep in
//! step. The Shape tool's picker ([88]) shows each shape's mask the same
//! way (`shape`).

use image::RgbaImage;
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
use zyme_format::{Adjust, Mask};

/// The longer side of a thumbnail, in pixels: twice its size on screen, so
/// it stays sharp at a scale of 2.
pub const SIDE: u32 = 56;

/// The thumbnail's size for a layer `width` × `height`: the longer side
/// `SIDE`, the shorter in proportion, at least a pixel.
fn fitted(width: u32, height: u32) -> (u32, u32) {
    let long = width.max(height).max(1) as f32;
    let side = |v: u32| ((v as f32 * SIDE as f32 / long).round() as u32).clamp(1, SIDE);
    (side(width), side(height))
}

/// A thumbnail `size` big whose pixel (`x`, `y`) is `pixel` of the layer's
/// own pixel under its centre.
fn sampled(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 3]) -> Image {
    let (tw, th) = fitted(width, height);
    let mut buffer = SharedPixelBuffer::<Rgb8Pixel>::new(tw, th);
    if width == 0 || height == 0 {
        return Image::from_rgb8(buffer);
    }
    let at = |t: u32, full: u32, small: u32| (((t as f32 + 0.5) * full as f32 / small as f32) as u32).min(full - 1);
    for (i, out) in buffer.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i as u32 % tw, i as u32 / tw);
        let [r, g, b] = pixel(at(x, width, tw), at(y, height, th));
        *out = Rgb8Pixel { r, g, b };
    }
    Image::from_rgb8(buffer)
}

/// The layer's pixels through its adjustment ([122], [131]), on white (the paper),
/// unmasked. Only the sampled pixels are adjusted.
pub fn pixels(pixels: &RgbaImage, adjust: Adjust) -> Image {
    sampled(pixels.width(), pixels.height(), |x, y| {
        let pixel = adjust.adjust(pixels.get_pixel(x, y).0);
        let alpha = u16::from(pixel[3]);
        std::array::from_fn(|i| ((u16::from(pixel[i]) * alpha + 255 * (255 - alpha) + 127) / 255) as u8)
    })
}

/// The mask over the layer's bounds (`size`), white showing.
pub fn mask(mask: &Mask, size: (u32, u32)) -> Image {
    sampled(size.0, size.1, |x, y| [mask.at(i64::from(x), i64::from(y)); 3])
}

/// A mask shape's thumbnail ([88]): its mask, white the shape, at the
/// thumbnail's size (`Stencil::thumbnail` has averaged it down already).
pub fn shape(mask: &image::GrayImage) -> Image {
    sampled(mask.width(), mask.height(), |x, y| [mask.get_pixel(x, y)[0]; 3])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thumbnail_keeps_the_layer_s_shape() {
        assert_eq!(fitted(4000, 1000), (SIDE, SIDE / 4));
        assert_eq!(fitted(10, 4000), (1, SIDE));
        assert_eq!(fitted(0, 0), (1, 1));
        let half = RgbaImage::from_fn(200, 100, |x, _| image::Rgba([0, 0, 0, if x < 100 { 255 } else { 0 }]));
        let image = pixels(&half, Adjust::default());
        let buffer = image.to_rgb8().expect("rgb");
        let row = buffer.as_slice();
        assert_eq!((row[0].r, row[SIDE as usize - 1].r), (0, 255), "black on the left, the paper on the right");
    }
}
