//! The off-white canvas weave on the five non-picture faces of a canvas,
//! ported from `createCanvasWeaveTexture` in `src/textures.js`.

use crate::textures::Pixels;

/// Texture edge, pixels.
pub const SIZE: u32 = 256;
/// Base colour `#f2efe9`.
pub const BASE: [u8; 3] = [0xf2, 0xef, 0xe9];
/// Thread colour is black at this opacity (`rgba(0, 0, 0, 0.05)`).
pub const THREAD_ALPHA: f32 = 0.05;
/// Threads per edge.
pub const DIVISIONS: u32 = 32;

/// How much of pixel `[k, k + 1)` the stroke `[lo, hi)` covers.
fn coverage(k: i64, lo: f32, hi: f32) -> f32 {
    (hi.min(k as f32 + 1.0) - lo.max(k as f32)).clamp(0.0, 1.0)
}

/// Draw the weave: a flat base with one vertical and one horizontal stroke per
/// division, each composited source-over like a 2D canvas stroke.
pub fn weave_pixels() -> Pixels {
    let size = SIZE as usize;
    let step = SIZE as f32 / DIVISIONS as f32;
    let line_width = (step * 0.4).max(1.0);
    // Remaining fraction of the base colour per pixel (thread is black).
    let mut keep = vec![1.0_f32; size * size];
    for i in 0..DIVISIONS {
        let centre = (i as f32 * step).round() + 0.5;
        let (lo, hi) = (centre - line_width / 2.0, centre + line_width / 2.0);
        let first = lo.floor() as i64;
        let last = hi.ceil() as i64;
        for k in first.max(0)..last.min(size as i64) {
            let alpha = THREAD_ALPHA * coverage(k, lo, hi);
            let k = k as usize;
            // Vertical stroke: column k, every row.
            for row in 0..size {
                keep[row * size + k] *= 1.0 - alpha;
            }
            // Horizontal stroke: row k, every column.
            for value in &mut keep[k * size..(k + 1) * size] {
                *value *= 1.0 - alpha;
            }
        }
    }
    let mut rgba = Vec::with_capacity(size * size * 4);
    for value in keep {
        for base in BASE {
            rgba.push((f32::from(base) * value).round() as u8);
        }
        rgba.push(255);
    }
    Pixels {
        width: SIZE,
        height: SIZE,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texel(p: &Pixels, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * p.width + x) * 4) as usize;
        [p.rgba[i], p.rgba[i + 1], p.rgba[i + 2]]
    }

    #[test]
    fn threads_darken_the_base_by_five_percent_and_crossings_twice() {
        let p = weave_pixels();
        assert_eq!((p.width, p.height), (256, 256));
        // Between threads: the base colour.
        assert_eq!(texel(&p, 5, 5), BASE);
        // On one thread (x = 8, between horizontal threads): 95 %.
        assert_eq!(texel(&p, 8, 5), [230, 227, 221]);
        assert_eq!(texel(&p, 5, 8), [230, 227, 221]);
        // Where two cross: 90.25 %.
        assert_eq!(texel(&p, 8, 8), [218, 216, 210]);
        // A stroke is 3.2 px wide centred on x + 0.5: three full pixels and a
        // tenth of one either side.
        assert_eq!(texel(&p, 9, 5), [230, 227, 221]);
        assert_eq!(texel(&p, 7, 5), [230, 227, 221]);
        assert_eq!(texel(&p, 6, 5), [241, 238, 232]);
        assert_eq!(texel(&p, 10, 5), [241, 238, 232]);
        assert_eq!(texel(&p, 11, 5), BASE);
    }
}
