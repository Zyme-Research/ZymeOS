//! Tiling: the picture worked a tile at a time, so memory stays bounded
//! however big it is, with no seam.
//!
//! *Why no seam can show:* every pixel the model gives depends only on the
//! input within 34 pixels of it (34 convolutions of 3 × 3; the shuffle and
//! the nearest-neighbour add are pixel-local). Each tile is run inside a
//! window reaching [`CONTEXT`] pixels past it on every side the picture
//! has, and only the tile's own part of the result is kept, so each kept
//! pixel saw everything it would have seen untiled. A tiled picture is the
//! untiled one, to the engine's rounding, not a blend that hides a join.
//! The window is slid inward at the picture's edges, so every window of a
//! picture is one size and the engine builds its plan once.
//!
//! *2×* is the 4× halved with Lanczos3, tile by tile: each tile's 4× is
//! taken [`MARGIN`] input pixels wider (8 at 4×, past Lanczos3's 6 at a
//! halving), halved, and cropped back, which gives what halving the whole
//! 4× picture would. So a 2× never holds the 4× picture in memory.

use image::imageops::{self, FilterType};
use image::{ImageBuffer, Rgb, RgbaImage};

use crate::net::{self, FACTOR, Network};
use crate::{Error, Scale};

/// Pixels of input a window reaches past its tile on each side: the
/// model's 34, and [`MARGIN`]'s 2 for the 2× path's Lanczos.
pub const CONTEXT: u32 = 34 + MARGIN;

/// Input pixels around a tile whose 4× is kept for the halving.
const MARGIN: u32 = 2;

/// The smallest tile asked for is taken as this.
pub const MIN_TILE: u32 = 32;

/// A result larger than this on a side is warned about (`--run` on stderr,
/// the window before its run).
pub const LARGE: u32 = 8192;

/// The tile size for this machine, from its memory (`/proc/meminfo` on
/// Linux): [`tile_for`].
pub fn default_tile() -> u32 {
    tile_for(total_memory())
}

/// The tile size for a machine with `bytes` of memory: 512 from 8 GB, 256
/// from 4 GB, 128 below; 256 when it's not known. At 512 a window is 584²
/// and the engine's working memory for it about 0.3 GB (`apps/upscaler.md`).
pub fn tile_for(bytes: Option<u64>) -> u32 {
    const GB: u64 = 1 << 30;
    match bytes {
        Some(bytes) if bytes >= 8 * GB => 512,
        Some(bytes) if bytes >= 4 * GB => 256,
        Some(_) => 128,
        None => 256,
    }
}

/// `MemTotal` in `/proc/meminfo`, in bytes; `None` off Linux.
fn total_memory() -> Option<u64> {
    let meminfo = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = meminfo.lines().find(|line| line.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib * 1024)
}

/// The size `scale` makes a `width × height` picture.
pub fn result_size(width: u32, height: u32, scale: Scale) -> (u32, u32) {
    (width.saturating_mul(scale.factor()), height.saturating_mul(scale.factor()))
}

/// Where a window `window` long starts on an axis `size` long, for a tile
/// starting at `inner`: [`CONTEXT`] before it, slid inward at the edges.
fn start(inner: u32, size: u32, window: u32) -> u32 {
    inner.saturating_sub(CONTEXT).min(size - window)
}

/// `image` through `net`, `scale` times bigger, in tiles of `tile`.
pub fn upscale(net: &dyn Network, image: &RgbaImage, scale: Scale, tile: u32) -> Result<RgbaImage, Error> {
    let (width, height) = image.dimensions();
    let factor = scale.factor();
    let (out_width, out_height) = result_size(width, height, scale);
    let mut out = RgbaImage::new(out_width, out_height);
    if width == 0 || height == 0 {
        return Ok(out);
    }
    let tile = tile.max(MIN_TILE);
    let span = tile.saturating_add(2 * CONTEXT);
    // An axis one window covers is one tile: its window is the picture's
    // whole side, so tiling it finer would only run that window again.
    let (tile_width, mut tile_height) =
        (if width <= span { width } else { tile }, if height <= span { height } else { tile });
    let (window_width, mut window_height) = (width.min(span), height.min(span));
    // A window both of whose sides are powers of two (a 512² or 1024²
    // picture whole) runs about four times slower on tract than one a
    // pixel off (`apps/upscaler.md` §6): such a picture is worked in two
    // halves across, each window 2 × CONTEXT taller than its half.
    if net.avoids_square_powers()
        && window_width.is_power_of_two()
        && window_height.is_power_of_two()
        && tile_height == height
        && height / 2 + 2 * CONTEXT < height
    {
        tile_height = height.div_ceil(2);
        window_height = tile_height + 2 * CONTEXT;
    }
    for y0 in (0..height).step_by(tile_height as usize) {
        let y1 = (y0 + tile_height).min(height);
        let wy = start(y0, height, window_height);
        for x0 in (0..width).step_by(tile_width as usize) {
            let x1 = (x0 + tile_width).min(width);
            let wx = start(x0, width, window_width);
            let (ww, wh) = (window_width as usize, window_height as usize);
            let input = planes(image, wx, wy, window_width, window_height);
            let features = net.features(input.clone(), wh, ww)?;
            let rgb = net::shuffle(&features, &input, wh, ww);
            let big = FACTOR as u32;
            // In the window's 4× (`rgb`, 4·ww wide), what's kept: the tile,
            // and for 2× the margin around it.
            let (px0, py0, px1, py1) = match scale {
                Scale::X4 => (x0, y0, x1, y1),
                Scale::X2 => (
                    x0.saturating_sub(MARGIN),
                    y0.saturating_sub(MARGIN),
                    (x1 + MARGIN).min(width),
                    (y1 + MARGIN).min(height),
                ),
            };
            let patch = ImageBuffer::<Rgb<f32>, Vec<f32>>::from_fn(big * (px1 - px0), big * (py1 - py0), |x, y| {
                let at = ((big * (py0 - wy) + y) as usize * FACTOR * ww + (big * (px0 - wx) + x) as usize) * 3;
                Rgb([rgb[at], rgb[at + 1], rgb[at + 2]])
            });
            let patch = match scale {
                Scale::X4 => patch,
                Scale::X2 => imageops::resize(&patch, patch.width() / 2, patch.height() / 2, FilterType::Lanczos3),
            };
            for oy in factor * y0..factor * y1 {
                for ox in factor * x0..factor * x1 {
                    let Rgb([r, g, b]) = *patch.get_pixel(ox - factor * px0, oy - factor * py0);
                    out.put_pixel(ox, oy, image::Rgba([byte(r), byte(g), byte(b), 255]));
                }
            }
        }
    }
    alpha(image, &mut out);
    Ok(out)
}

/// The window's colour as three planes in [0, 1], channel-major.
fn planes(image: &RgbaImage, x: u32, y: u32, width: u32, height: u32) -> Vec<f32> {
    let plane = (width * height) as usize;
    let mut planes = vec![0.0; 3 * plane];
    for row in 0..height {
        for column in 0..width {
            let pixel = image.get_pixel(x + column, y + row);
            let at = (row * width + column) as usize;
            for c in 0..3 {
                planes[c * plane + at] = f32::from(pixel[c]) / 255.0;
            }
        }
    }
    planes
}

/// A value in [0, 1] as a byte, rounded.
fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// `image`'s alpha resampled into `out` with Lanczos3, when it has any;
/// an opaque picture stays opaque.
fn alpha(image: &RgbaImage, out: &mut RgbaImage) {
    if image.pixels().all(|pixel| pixel[3] == 255) {
        return;
    }
    let plane =
        image::GrayImage::from_fn(image.width(), image.height(), |x, y| image::Luma([image.get_pixel(x, y)[3]]));
    let plane = imageops::resize(&plane, out.width(), out.height(), FilterType::Lanczos3);
    for (pixel, alpha) in out.pixels_mut().zip(plane.pixels()) {
        pixel[3] = alpha[0];
    }
}
