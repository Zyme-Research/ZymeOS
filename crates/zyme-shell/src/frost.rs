//! The bars as frosted glass ([304]): with Settings' Bars Blur on and the
//! bars less than solid, each bar's ground is the wallpaper's own strip
//! under it, blurred, with the theme's ground over it at the bars' opacity.
//! The wallpaper is a still picture, so the two strips are worked out once,
//! on the CPU, on the wallpaper's thread, whenever the background, the logo
//! as glass, the plain colour the theme gives, the screen's size or the
//! bars' heights change (`crate::wallpaper`); while nothing changes they
//! cost nothing, and nothing is blurred per frame. Pixels in, pixels out.
//!
//! A strip is opaque, so the bar hides a window under it rather than
//! blurring it: only the wallpaper is ever behind the glass.
//!
//! The blur is `crate::glass`'s box blur, three passes each way, which is
//! near enough a Gaussian (a deviation of about the radius). The strip is
//! blurred with what's beside it: the wallpaper past the bar's inner edge
//! bleeds into it as it would behind real glass, and at the screen's edges
//! the outermost pixels are held, so the bar's ends and its outer edge
//! don't darken.

use image::Rgba;
use zyme_thumbs::RgbaImage;

use crate::glass;

/// The blur's radius in logical pixels: each box pass reaches this far
/// either way. Fixed; there's no slider.
pub const RADIUS: f32 = 12.0;

/// How many times the box is passed each way.
const PASSES: usize = 3;

/// The bars' heights on the screen and the blur's radius, in physical
/// pixels: what the strips are made at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Strips {
    /// The top bar's height, from the screen's top.
    pub top: u32,
    /// The taskbar's height, from the screen's foot.
    pub bottom: u32,
    pub radius: u32,
}

impl Strips {
    /// From the bars' heights in logical pixels (`Metrics.bar`,
    /// `Metrics.taskbar`) at the surface's scale factor.
    pub fn at(bar: f32, taskbar: f32, scale: f32) -> Strips {
        let px = |length: f32| (length * scale).round().max(0.0) as u32;
        Strips { top: px(bar), bottom: px(taskbar), radius: px(RADIUS).max(1) }
    }

    /// Nothing to make a strip at yet (a surface not laid out).
    pub fn is_empty(&self) -> bool {
        self.top == 0 && self.bottom == 0
    }
}

/// The wallpaper under each bar, blurred: opaque, the screen's width, the
/// bar's height.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frost {
    pub top: RgbaImage,
    pub bottom: RgbaImage,
}

/// Both bars' strips from `canvas`, the wallpaper flattened at the screen's
/// size (opaque).
pub fn frost(canvas: &RgbaImage, strips: Strips) -> Frost {
    let bottom = strips.bottom.min(canvas.height());
    Frost {
        top: strip(canvas, 0, strips.top, strips.radius),
        bottom: strip(canvas, canvas.height() - bottom, bottom, strips.radius),
    }
}

/// `canvas`'s rows from `y`, `height` of them (held to the canvas), blurred
/// by `radius` with the rows above and below them. Empty when there's
/// nothing to blur.
pub fn strip(canvas: &RgbaImage, y: u32, height: u32, radius: u32) -> RgbaImage {
    let (width, tall) = canvas.dimensions();
    let height = height.min(tall.saturating_sub(y));
    if width == 0 || height == 0 {
        return RgbaImage::new(0, 0);
    }
    let radius = radius.max(1) as usize;
    // The box blur reads nothing past its field, and after every pass that
    // nothing has crept one radius further in: the field is the strip with
    // that much round it, so none of it reaches the strip.
    let reach = PASSES * radius;
    let (wide, high) = (width as usize + 2 * reach, height as usize + 2 * reach);
    // The canvas's pixel under a place in the field, its edges held.
    let column = |x: usize| x.saturating_sub(reach).min(width as usize - 1) as u32;
    let row = |line: usize| (y as usize + line).saturating_sub(reach).min(tall as usize - 1) as u32;

    let mut out = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 255]));
    let mut field = vec![0.0f32; wide * high];
    let mut scratch = vec![0.0f32; wide * high];
    for channel in 0..3 {
        for (line, cells) in field.chunks_exact_mut(wide).enumerate() {
            let from = row(line);
            for (x, cell) in cells.iter_mut().enumerate() {
                *cell = f32::from(canvas.get_pixel(column(x), from)[channel]);
            }
        }
        for _ in 0..PASSES {
            glass::blur(&field, &mut scratch, wide, high, radius, (1, wide));
            glass::blur(&scratch, &mut field, wide, high, radius, (wide, 1));
        }
        for (x, line, pixel) in out.enumerate_pixels_mut() {
            let blurred = field[(line as usize + reach) * wide + x as usize + reach];
            pixel[channel] = blurred.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREY: Rgba<u8> = Rgba([0x3d, 0x3f, 0x3b, 255]);
    const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
    const BLACK: Rgba<u8> = Rgba([0, 0, 0, 255]);

    #[test]
    fn the_strips_are_the_bars_sizes_at_the_screens_scale() {
        assert_eq!(Strips::at(44.0, 44.0, 1.0), Strips { top: 44, bottom: 44, radius: 12 });
        assert_eq!(Strips::at(44.0, 44.0, 1.25), Strips { top: 55, bottom: 55, radius: 15 });
        assert_eq!(Strips::at(44.0, 48.0, 2.0), Strips { top: 88, bottom: 96, radius: 24 });
        assert!(Strips::at(0.0, 0.0, 1.0).is_empty(), "not laid out yet");
        assert!(!Strips::at(44.0, 44.0, 1.0).is_empty());
    }

    #[test]
    fn a_plain_wallpaper_frosts_to_itself_to_its_edges() {
        let canvas = RgbaImage::from_pixel(320, 200, GREY);
        let made = frost(&canvas, Strips { top: 44, bottom: 30, radius: 12 });
        assert_eq!(made.top.dimensions(), (320, 44));
        assert_eq!(made.bottom.dimensions(), (320, 30));
        assert!(made.top.pixels().all(|p| *p == GREY), "the colour, not darkened at the screen's edges");
        assert!(made.bottom.pixels().all(|p| *p == GREY));
    }

    #[test]
    fn a_hard_edge_under_a_bar_is_softened_and_stays_opaque() {
        // Black on the left half, white on the right.
        let canvas = RgbaImage::from_fn(400, 300, |x, _| if x < 200 { BLACK } else { WHITE });
        let top = strip(&canvas, 0, 44, 12);
        assert!(top.pixels().all(|p| p[3] == 255), "opaque: a window under the bar is hidden");
        let row: Vec<u8> = (0..400).map(|x| top.get_pixel(x, 20)[0]).collect();
        assert_eq!((row[0], row[399]), (0, 255), "far from the edge, as it was");
        assert!(row.windows(2).all(|pair| pair[0] <= pair[1]), "one smooth rise");
        assert!((120..=135).contains(&row[199]) && (120..=135).contains(&row[200]), "half way at the edge");
        assert!(row[190] > 40 && row[210] < 215, "spread over the radius, no step left");
        assert!(row[199 - 36] == 0 && row[200 + 36] == 255, "and no further than three passes reach");
        // Every row of the strip is the same: the edge runs straight down.
        assert!((0..44).all(|y| top.get_pixel(195, y) == top.get_pixel(195, 0)));
    }

    #[test]
    fn the_wallpaper_past_the_bars_inner_edge_bleeds_into_it() {
        // White under where the top bar is, black below it.
        let canvas = RgbaImage::from_fn(200, 300, |_, y| if y < 44 { WHITE } else { BLACK });
        let made = frost(&canvas, Strips { top: 44, bottom: 44, radius: 12 });
        assert_eq!(*made.top.get_pixel(100, 0), WHITE, "its outer edge is the screen's: held, not darkened");
        let inner = made.top.get_pixel(100, 43)[0];
        assert!((120..200).contains(&inner), "the black below shows at its inner edge: {inner}");
        assert_eq!(*made.bottom.get_pixel(100, 43), BLACK, "the taskbar's strip is the foot's rows");
        assert_eq!(*made.bottom.get_pixel(0, 0), BLACK);
    }

    #[test]
    fn the_same_wallpaper_gives_the_same_strips_and_odd_sizes_give_none() {
        let canvas = RgbaImage::from_fn(240, 160, |x, y| Rgba([(x % 256) as u8, (y * 3 % 256) as u8, 90, 255]));
        let strips = Strips { top: 44, bottom: 44, radius: 12 };
        assert!(frost(&canvas, strips) == frost(&canvas, strips), "worked out twice, the same");
        assert!(frost(&canvas, strips).top != image::imageops::crop_imm(&canvas, 0, 0, 240, 44).to_image());
        // A bar taller than the screen is held to it; nothing gives nothing.
        assert_eq!(strip(&canvas, 0, 400, 12).dimensions(), (240, 160));
        assert_eq!(strip(&canvas, 160, 44, 12).dimensions(), (0, 0));
        assert_eq!(strip(&RgbaImage::new(0, 0), 0, 44, 12).dimensions(), (0, 0));
        assert_eq!(frost(&canvas, Strips::default()).top.dimensions(), (0, 0));
        assert_eq!(strip(&canvas, 0, 44, 0).dimensions(), (240, 44), "a radius of nothing is one pixel");
    }
}
