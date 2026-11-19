//! The logo as glass ([238]): embossed and clear, the background under it
//! bent and lit as through a pane. The wallpaper is a still picture, so this
//! is worked out once, on the CPU, whenever the background, the logo's size,
//! its look or the screen's size changes, and baked into the wallpaper the
//! UI draws 1:1; while nothing changes it costs nothing. No shader and no
//! 3D: pixels in, pixels out.
//!
//! The recipe, all from the logo's own alpha (the shape the UI draws):
//!
//! 1. **Relief.** The alpha, box-blurred twice by the bevel's width, is a
//!    height: flat on top inside the strokes, sloping down across their
//!    edges. The bevel is a 120th of the logo's width, at least a pixel (2
//!    at Medium on 1920 px, 4 at Large).
//! 2. **Bending.** Where the relief slopes, the background is read from a
//!    little way along the slope (up to `1.5 × bevel + 2` pixels, bilinear),
//!    so its edges bend at the logo's edges as through thick glass.
//! 3. **Light.** From the top left: slopes facing it are lifted towards
//!    white (up to 45%), slopes facing away darkened (up to 30%), and the
//!    whole body takes a faint sheen (10% towards white), so over a plain
//!    colour it reads as an embossed mark of that colour.
//! 4. **Coverage.** The result is laid over the background by the logo's
//!    alpha: where the shape isn't, not a pixel changes.

use std::sync::OnceLock;

use image::imageops::{self, FilterType};
use image::{GrayImage, Rgba};
use zyme_settings::background::LogoSize;
use zyme_thumbs::RgbaImage;

/// The logo the UI draws (`ui/wallpaper.slint`), 2000 × 550: its alpha is
/// the shape.
const LOGO: &[u8] = include_bytes!("../ui/assets/desktop-logo.png");

/// The logo's own size, in pixels.
const LOGO_SIZE: (u32, u32) = (2000, 550);

/// The share of the body's colour moved towards white: the glass's sheen.
const SHEEN: f32 = 0.10;
/// The most a slope facing the light is lifted towards white.
const HIGHLIGHT: f32 = 0.45;
/// The most a slope facing away is darkened.
const SHADE: f32 = 0.30;

/// Where the logo sits on a screen, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// The logo's place on a `screen`, as `ui/wallpaper.slint` places it: its
/// share of the width, never past its own 2000 pixels, its proportions
/// kept, centred.
pub fn place(size: LogoSize, screen: (u32, u32)) -> Rect {
    let wide = (screen.0 as f32 * size.share()).min(LOGO_SIZE.0 as f32);
    let width = (wide.round() as u32).max(1);
    let height = ((wide * LOGO_SIZE.1 as f32 / LOGO_SIZE.0 as f32).round() as u32).max(1);
    Rect { x: screen.0.saturating_sub(width) / 2, y: screen.1.saturating_sub(height) / 2, width, height }
}

/// The logo's alpha at its own size, decoded once.
fn shape() -> Option<&'static GrayImage> {
    static SHAPE: OnceLock<Option<GrayImage>> = OnceLock::new();
    SHAPE
        .get_or_init(|| {
            let logo = image::load_from_memory_with_format(LOGO, image::ImageFormat::Png).ok()?.to_rgba8();
            Some(GrayImage::from_fn(logo.width(), logo.height(), |x, y| image::Luma([logo.get_pixel(x, y)[3]])))
        })
        .as_ref()
}

/// The logo's alpha at `width` × `height`, resized with Lanczos (as the
/// pre-scaled copies the UI draws were).
pub fn mask(width: u32, height: u32) -> Option<GrayImage> {
    Some(imageops::resize(shape()?, width, height, FilterType::Lanczos3))
}

/// The logo, as glass, worked into an opaque `canvas` (the screen's
/// background) at `size`. `None` leaves the canvas as it was (the logo
/// couldn't be read, which an embedded asset never fails to be).
pub fn apply(canvas: &mut RgbaImage, size: LogoSize) -> Option<Rect> {
    let rect = place(size, canvas.dimensions());
    if rect.width > canvas.width() || rect.height > canvas.height() {
        return None;
    }
    let mask = mask(rect.width, rect.height)?;
    let bevel = (rect.width as f32 / 120.0).max(1.0);
    let reach = 1.5 * bevel + 2.0;
    let radius = bevel.round().max(1.0) as usize;
    let pad = 2 * radius + 2;
    let relief = relief(&mask, pad, radius);
    let stride = rect.width as usize + 2 * pad;

    // What's under the logo and round it, read before anything's written.
    let margin = reach.ceil() as u32 + 1;
    let (left, top) = (rect.x.saturating_sub(margin), rect.y.saturating_sub(margin));
    let right = (rect.x + rect.width + margin).min(canvas.width());
    let bottom = (rect.y + rect.height + margin).min(canvas.height());
    let under = imageops::crop_imm(canvas, left, top, right - left, bottom - top).to_image();

    let light = std::f32::consts::FRAC_1_SQRT_2;
    for (mx, my, coverage) in mask.enumerate_pixels() {
        if coverage[0] == 0 {
            continue;
        }
        let alpha = f32::from(coverage[0]) / 255.0;
        // The relief's slope, about 1 at its steepest: it climbs 0 to 1
        // over two blurs, some four bevels, and a central difference spans
        // two pixels.
        let at = (my as usize + pad) * stride + mx as usize + pad;
        let mut sx = (relief[at + 1] - relief[at - 1]) * 2.0 * bevel;
        let mut sy = (relief[at + stride] - relief[at - stride]) * 2.0 * bevel;
        let steep = sx.hypot(sy);
        if steep > 1.0 {
            sx /= steep;
            sy /= steep;
        }
        let (x, y) = (rect.x + mx, rect.y + my);
        let seen = sample(&under, (x - left) as f32 + sx * reach, (y - top) as f32 + sy * reach);
        // Facing the top left: the relief rises away from the light there.
        let facing = (sx + sy) * light;
        let lift = SHEEN + HIGHLIGHT * facing.max(0.0);
        let dim = 1.0 - SHADE * (-facing).max(0.0);
        let original = *canvas.get_pixel(x, y);
        let mut out = original;
        for channel in 0..3 {
            let glass = (seen[channel] + (255.0 - seen[channel]) * lift) * dim;
            let blended = f32::from(original[channel]) * (1.0 - alpha) + glass * alpha;
            out[channel] = blended.round().clamp(0.0, 255.0) as u8;
        }
        canvas.put_pixel(x, y, out);
    }
    Some(rect)
}

/// The mask, `pad` pixels of nothing round it, as 0–1, blurred twice by a
/// box `radius` wide each way: a height that slopes across the edges.
fn relief(mask: &GrayImage, pad: usize, radius: usize) -> Vec<f32> {
    let (width, height) = (mask.width() as usize + 2 * pad, mask.height() as usize + 2 * pad);
    let mut field = vec![0.0f32; width * height];
    for (x, y, value) in mask.enumerate_pixels() {
        field[(y as usize + pad) * width + x as usize + pad] = f32::from(value[0]) / 255.0;
    }
    let mut scratch = vec![0.0f32; width * height];
    for _ in 0..2 {
        blur(&field, &mut scratch, width, height, radius, (1, width));
        blur(&scratch, &mut field, width, height, radius, (width, 1));
    }
    field
}

/// One box-blur pass: along rows when `step` is `(1, width)` (each
/// element's neighbour, each line's start), down columns when it's
/// `(width, 1)`. Out of bounds is nothing. The bars' frost uses it too
/// ([304], `crate::frost`).
pub(crate) fn blur(from: &[f32], to: &mut [f32], width: usize, height: usize, radius: usize, step: (usize, usize)) {
    let (along, across) = step;
    let (length, lines) = if along == 1 { (width, height) } else { (height, width) };
    let scale = 1.0 / (2 * radius + 1) as f32;
    for line in 0..lines {
        let start = line * across;
        let mut sum: f32 = (0..=radius.min(length - 1)).map(|i| from[start + i * along]).sum();
        for i in 0..length {
            to[start + i * along] = sum * scale;
            if i + radius + 1 < length {
                sum += from[start + (i + radius + 1) * along];
            }
            if i >= radius {
                sum -= from[start + (i - radius) * along];
            }
        }
    }
}

/// `image` read at a point between pixels, its edges held.
fn sample(image: &RgbaImage, x: f32, y: f32) -> [f32; 3] {
    let max = |side: u32| (side.max(1) - 1) as f32;
    let (x, y) = (x.clamp(0.0, max(image.width())), y.clamp(0.0, max(image.height())));
    let (x0, y0) = (x.floor() as u32, y.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(image.width() - 1), (y0 + 1).min(image.height() - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let pixel = |x, y| -> Rgba<u8> { *image.get_pixel(x, y) };
    let (a, b, c, d) = (pixel(x0, y0), pixel(x1, y0), pixel(x0, y1), pixel(x1, y1));
    std::array::from_fn(|i| {
        let top = f32::from(a[i]) * (1.0 - fx) + f32::from(b[i]) * fx;
        let bottom = f32::from(c[i]) * (1.0 - fx) + f32::from(d[i]) * fx;
        top * (1.0 - fy) + bottom * fy
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A background with something to bend: diagonal stripes of colour.
    fn stripes(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            let band = ((x + y) / 7) % 3;
            Rgba([60 + 60 * band as u8, 90, 200 - 50 * band as u8, 255])
        })
    }

    /// Outside the shape not a pixel moves; inside, all but a few do.
    fn check(before: &RgbaImage, after: &RgbaImage, size: LogoSize) {
        let rect = place(size, before.dimensions());
        let mask = mask(rect.width, rect.height).expect("the logo");
        let (mut inside, mut changed) = (0, 0);
        for (x, y, pixel) in before.enumerate_pixels() {
            let covered = x >= rect.x
                && y >= rect.y
                && x < rect.x + rect.width
                && y < rect.y + rect.height
                && mask.get_pixel(x - rect.x, y - rect.y)[0] > 0;
            if !covered {
                assert_eq!(after.get_pixel(x, y), pixel, "outside the shape at {x},{y}");
            } else if mask.get_pixel(x - rect.x, y - rect.y)[0] == 255 {
                inside += 1;
                changed += usize::from(after.get_pixel(x, y) != pixel);
            }
        }
        assert!(inside > 0, "the logo covers something");
        assert!(changed * 100 >= inside * 99, "{changed} of {inside} inside changed");
    }

    #[test]
    fn the_logo_is_placed_as_the_ui_places_it() {
        assert_eq!(place(LogoSize::Medium, (1920, 1080)), Rect { x: 840, y: 507, width: 240, height: 66 });
        assert_eq!(place(LogoSize::Large, (1920, 1080)), Rect { x: 720, y: 474, width: 480, height: 132 });
        assert_eq!(place(LogoSize::Small, (1920, 1080)).width, 160);
        assert_eq!(place(LogoSize::Large, (10000, 4000)).width, 2000, "never past its pixels");
    }

    #[test]
    fn glass_changes_only_the_logo_over_a_picture() {
        for size in LogoSize::ALL {
            let before = stripes(640, 360);
            let mut after = before.clone();
            assert!(apply(&mut after, size).is_some());
            check(&before, &after, size);
        }
    }

    #[test]
    fn glass_over_a_plain_colour_is_an_embossed_mark_of_it() {
        let before = RgbaImage::from_pixel(1280, 720, Rgba([0x3d, 0x3f, 0x3b, 255]));
        let mut after = before.clone();
        let rect = apply(&mut after, LogoSize::Large).expect("drawn");
        check(&before, &after, LogoSize::Large);
        // Lit on its top-left edges, shaded on the bottom-right ones.
        let (mut lighter, mut darker) = (false, false);
        for y in rect.y..rect.y + rect.height {
            for x in rect.x..rect.x + rect.width {
                let (was, now) = (before.get_pixel(x, y)[1], after.get_pixel(x, y)[1]);
                lighter |= now > was + 40;
                darker |= now < was;
            }
        }
        assert!(lighter && darker, "a highlight and a shade");
    }

    #[test]
    fn the_same_inputs_give_the_same_picture() {
        let background = stripes(800, 450);
        let (mut one, mut two) = (background.clone(), background.clone());
        apply(&mut one, LogoSize::Medium);
        apply(&mut two, LogoSize::Medium);
        assert!(one == two, "worked out twice, the same");
        assert!(one != background);
    }
}
