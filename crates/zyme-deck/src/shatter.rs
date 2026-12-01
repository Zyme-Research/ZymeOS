//! The shatter reading (Zyme Draw's `shatter.js`, [330]): a picture
//! reduced to its most shattered alpha mask, Rails' and Char's stencil.
//! Ten candidate masks are worked out (three luminance thresholds, four
//! posterize bands, three edge maps), each scored by how many separate
//! fragments it breaks into, 4-connected, and the winner is the reading.
//! Masks covering almost nothing (under 2%) or almost everything (over
//! 65%) aren't shattered, they're empty or solid, and don't score.
//!
//! The scoring runs on a proxy 256 pixels wide, where counting fragments is
//! cheap; the winning candidate is then applied to the picture at its own
//! size, as Zyme Draw's `maskFor` is, before it's fitted to land. There is
//! no randomness in it: a picture always reads the same way.
//!
//! The arithmetic is the JS's: luminance in Rec. 709's weights worked out
//! in double precision and kept as single (a `Float32Array`), the
//! thresholds and bands compared against it, and the edge map Sobel's
//! magnitude squared against the threshold squared, then one dilation pass
//! for line weight. A transparent pixel reads as black, as a canvas's
//! `getImageData` gives it.

use image::{GrayImage, RgbaImage, imageops};

/// The proxy's width for the scoring.
pub const PROXY_WIDTH: u32 = 256;

/// What a candidate mask keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Luminance under the parameter: the darks.
    Threshold,
    /// Luminance in the parameter's quarter of the range (0 to 3): a
    /// posterize band, the midtones.
    Band,
    /// Sobel's magnitude over the parameter, a pixel thick either way.
    Edges,
}

impl Kind {
    /// What the panel says the picture did (`READING_LABEL`).
    pub fn label(self) -> &'static str {
        match self {
            Kind::Threshold => "shattered along its darks",
            Kind::Band => "shattered along its midtones",
            Kind::Edges => "shattered along its edges",
        }
    }
}

/// One candidate mask: its kind and its parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub kind: Kind,
    pub param: u32,
}

const fn candidate(kind: Kind, param: u32) -> Candidate {
    Candidate { kind, param }
}

/// Zyme Draw's `CANDIDATES`, in its order: a tie goes to the first.
pub const CANDIDATES: [Candidate; 10] = [
    candidate(Kind::Threshold, 70),
    candidate(Kind::Threshold, 110),
    candidate(Kind::Threshold, 150),
    candidate(Kind::Band, 0),
    candidate(Kind::Band, 1),
    candidate(Kind::Band, 2),
    candidate(Kind::Band, 3),
    candidate(Kind::Edges, 100),
    candidate(Kind::Edges, 140),
    candidate(Kind::Edges, 180),
];

/// What a picture none of whose candidates scores reads as.
pub const FALLBACK: Candidate = candidate(Kind::Threshold, 110);

/// The share of the picture a mask must cover to score, and the most.
const MIN_COVERAGE: f64 = 0.02;
const MAX_COVERAGE: f64 = 0.65;

/// Each pixel's luminance, `computeLum`'s: Rec. 709's weights in double
/// precision, kept as single.
pub fn luminance(pixels: &RgbaImage) -> Vec<f32> {
    pixels
        .pixels()
        .map(|pixel| {
            let [r, g, b, a] = pixel.0;
            if a == 0 {
                return 0.0;
            }
            (0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b)) as f32
        })
        .collect()
}

/// The mask `candidate` makes of `lum`, `width` across: 1 kept, 0 not
/// (`maskFor`).
pub fn mask_for(lum: &[f32], width: usize, candidate: Candidate) -> Vec<u8> {
    let param = f64::from(candidate.param);
    match candidate.kind {
        Kind::Threshold => lum.iter().map(|&l| u8::from(f64::from(l) < param)).collect(),
        Kind::Band => lum.iter().map(|&l| u8::from((f64::from(l) / 64.0).floor().min(3.0) == param)).collect(),
        Kind::Edges => edges(lum, width, param * param),
    }
}

/// Sobel's magnitude squared over `limit`, then one dilation pass, as
/// `maskFor`'s edges: the border row and column never edge themselves.
fn edges(lum: &[f32], width: usize, limit: f64) -> Vec<u8> {
    let len = lum.len();
    let height = len.checked_div(width).unwrap_or(0);
    let at = |i: usize| f64::from(lum[i]);
    let mut raw = vec![0_u8; len];
    for y in 1..height.saturating_sub(1) {
        for x in 1..width.saturating_sub(1) {
            let i = y * width + x;
            let (up, down) = (i - width, i + width);
            // Left to right, as the JS adds them.
            let gx = at(up + 1) + 2.0 * at(i + 1) + at(down + 1) - at(up - 1) - 2.0 * at(i - 1) - at(down - 1);
            let gy = at(down - 1) + 2.0 * at(down) + at(down + 1) - at(up - 1) - 2.0 * at(up) - at(up + 1);
            raw[i] = u8::from(gx * gx + gy * gy > limit);
        }
    }
    (0..len)
        .map(|i| {
            let x = i % width;
            let near = raw[i] == 1
                || (x > 0 && raw[i - 1] == 1)
                || (x + 1 < width && raw[i + 1] == 1)
                || (i >= width && raw[i - width] == 1)
                || (i + width < len && raw[i + width] == 1);
            u8::from(near)
        })
        .collect()
}

/// One separate fragment of a mask, 4-connected: how many pixels it holds
/// and its bounds, both ends included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fragment {
    pub area: usize,
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

/// A mask's fragments in the order `countFragments` finds them: by the
/// first pixel of each, in reading order. Their count is the mask's score.
pub fn fragments(mask: &[u8], width: usize) -> Vec<Fragment> {
    let len = mask.len();
    let mut seen = vec![false; len];
    let mut stack = Vec::new();
    let mut found = Vec::new();
    for start in 0..len {
        if mask[start] == 0 || seen[start] {
            continue;
        }
        let (x, y) = (start % width, start / width);
        let mut fragment = Fragment { area: 0, left: x, top: y, right: x, bottom: y };
        seen[start] = true;
        stack.push(start);
        while let Some(p) = stack.pop() {
            let (x, y) = (p % width, p / width);
            fragment.area += 1;
            fragment.left = fragment.left.min(x);
            fragment.right = fragment.right.max(x);
            fragment.top = fragment.top.min(y);
            fragment.bottom = fragment.bottom.max(y);
            let neighbours = [
                (x > 0).then(|| p - 1),
                (x + 1 < width).then_some(p + 1),
                (p >= width).then(|| p - width),
                (p + width < len).then_some(p + width),
            ];
            for next in neighbours.into_iter().flatten() {
                if mask[next] == 1 && !seen[next] {
                    seen[next] = true;
                    stack.push(next);
                }
            }
        }
        found.push(fragment);
    }
    found
}

/// The proxy's size for a picture `width` × `height`: 256 across and
/// `Math.round(256 × height / width)` down, at least 1.
pub fn proxy_size(width: u32, height: u32) -> (u32, u32) {
    let down = (f64::from(PROXY_WIDTH) * f64::from(height) / f64::from(width.max(1)) + 0.5).floor();
    (PROXY_WIDTH, (down as u32).max(1))
}

/// Each candidate's score on `pixels` as the proxy has it, `None` for one
/// whose coverage rules it out, in `CANDIDATES`' order.
pub fn scores(pixels: &RgbaImage) -> [Option<usize>; 10] {
    let (width, height) = proxy_size(pixels.width(), pixels.height());
    let proxy = if pixels.dimensions() == (width, height) {
        luminance(pixels)
    } else {
        // A canvas's `drawImage` scaled, bilinear.
        luminance(&imageops::resize(pixels, width, height, imageops::FilterType::Triangle))
    };
    let width = width as usize;
    CANDIDATES.map(|candidate| {
        let mask = mask_for(&proxy, width, candidate);
        let area: usize = mask.iter().map(|&m| usize::from(m)).sum();
        let coverage = area as f64 / mask.len().max(1) as f64;
        (MIN_COVERAGE..=MAX_COVERAGE).contains(&coverage).then(|| fragments(&mask, width).len())
    })
}

/// The candidate that breaks `pixels` into the most fragments, the first
/// of a tie, or `FALLBACK` (`pickMostShattered`).
pub fn most_shattered(pixels: &RgbaImage) -> Candidate {
    let mut best: Option<(Candidate, usize)> = None;
    for (candidate, score) in CANDIDATES.into_iter().zip(scores(pixels)) {
        let Some(score) = score else { continue };
        if best.is_none_or(|(_, top)| score > top) {
            best = Some((candidate, score));
        }
    }
    best.map_or(FALLBACK, |(candidate, _)| candidate)
}

/// A picture's reading: the candidate that won and its mask, white kept.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub candidate: Candidate,
    pub mask: GrayImage,
}

impl Reading {
    /// `pixels` read at their own size (`pickMostShattered`, then `maskFor`
    /// on the whole picture).
    pub fn of(pixels: &RgbaImage) -> Reading {
        let candidate = most_shattered(pixels);
        let mask = mask_for(&luminance(pixels), pixels.width() as usize, candidate);
        let white = mask.into_iter().map(|m| m * 255).collect();
        let mask = GrayImage::from_raw(pixels.width(), pixels.height(), white).unwrap_or_default();
        Reading { candidate, mask }
    }

    /// The mask brought to `size`, the picture's as it lands, filtered as
    /// the picture is (`zyme_canvas::piece::fit`), so its edges soften as
    /// Fabric's scaled stencil's do.
    pub fn fitted(self, (width, height): (u32, u32)) -> Reading {
        if self.mask.dimensions() == (width, height) {
            return self;
        }
        let mask = imageops::resize(&self.mask, width, height, imageops::FilterType::CatmullRom);
        Reading { mask, ..self }
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
    const BLACK: Rgba<u8> = Rgba([0, 0, 0, 255]);
    /// Luminance 100: band 1, darker than 110 and 150 but not 70.
    const GREY: Rgba<u8> = Rgba([100, 100, 100, 255]);

    /// A 256 × 64 picture, so the proxy is the picture itself: on white,
    /// two black squares, 12 px, at (10, 10) and (40, 30), and three grey
    /// ones, 14 px, at (80, 8), (120, 20) and (200, 40).
    fn squares() -> RgbaImage {
        let mut picture = RgbaImage::from_pixel(256, 64, WHITE);
        let mut fill = |(x0, y0): (u32, u32), side: u32, colour| {
            for y in y0..y0 + side {
                for x in x0..x0 + side {
                    picture.put_pixel(x, y, colour);
                }
            }
        };
        fill((10, 10), 12, BLACK);
        fill((40, 30), 12, BLACK);
        fill((80, 8), 14, GREY);
        fill((120, 20), 14, GREY);
        fill((200, 40), 14, GREY);
        picture
    }

    fn square(left: usize, top: usize, side: usize) -> Fragment {
        Fragment { area: side * side, left, top, right: left + side - 1, bottom: top + side - 1 }
    }

    /// The scores and the winner worked out by hand from `shatter.js`'s
    /// arithmetic. The picture is 16 384 pixels, so a mask scores between
    /// 328 (2%) and 10 649 (65%). Threshold 70 keeps the two black squares
    /// (288 px, 1.8%: too few); 110 and 150 add the grey ones (876 px, 5.3%):
    /// five fragments. Band 0 is the black alone (too few), band 1 the grey
    /// alone (588 px): three; bands 2 and 3 are nothing and the white (too
    /// much). Each edge map rings every square: Sobel's magnitude along a
    /// grey square's side is 4 × 155 = 620 and 155 × √2 off its corner (more
    /// for black), over even 180, so each map has five rings, 6.3% of the
    /// picture. The edge maps tie threshold 110 at five, and the first of a
    /// tie wins: threshold 110, "shattered along its darks".
    #[test]
    fn the_most_shattered_reading_is_shatter_js_s() {
        let picture = squares();
        assert_eq!(proxy_size(256, 64), (256, 64));
        assert_eq!(proxy_size(1000, 1333), (256, 341), "Math.round(256 × 1333 / 1000)");
        assert_eq!(proxy_size(3, 1), (256, 85));
        let scores = scores(&picture);
        assert_eq!(scores, [None, Some(5), Some(5), None, Some(3), None, None, Some(5), Some(5), Some(5)]);
        let winner = most_shattered(&picture);
        assert_eq!(winner, candidate(Kind::Threshold, 110));
        assert_eq!(winner.kind.label(), "shattered along its darks");

        let lum = luminance(&picture);
        let darks = mask_for(&lum, 256, winner);
        assert_eq!(
            fragments(&darks, 256),
            [square(80, 8, 14), square(10, 10, 12), square(120, 20, 14), square(40, 30, 12), square(200, 40, 14)],
            "in reading order of each one's first pixel"
        );
        let midtones = mask_for(&lum, 256, candidate(Kind::Band, 1));
        assert_eq!(fragments(&midtones, 256), [square(80, 8, 14), square(120, 20, 14), square(200, 40, 14)]);
        // An edge map's ring: Sobel's reach is the pixel either side of the
        // border (and the one off each corner), and the cross-shaped
        // dilation one more, so the ring runs from two outside the square to
        // two inside it, its four outer corners and its middle left open.
        // The grey square at (80, 8) rings from row 6, so it's found first.
        let rings = fragments(&mask_for(&lum, 256, candidate(Kind::Edges, 100)), 256);
        assert_eq!(rings.len(), 5);
        let ring = rings[1];
        assert_eq!((ring.left, ring.top, ring.right, ring.bottom), (8, 8, 23, 23), "the first black square's");
        assert_eq!(ring.area, 16 * 16 - 4 - 8 * 8, "round a 12 px square: 16 across, corners and middle 8 open");
        assert_eq!((rings[0].left, rings[0].top, rings[0].area), (78, 6, 18 * 18 - 4 - 10 * 10));
    }

    /// A picture finer than the proxy reads one way there and another at
    /// its own size, as Zyme Draw's does: the window tests' 48 × 60
    /// pictures, stripes 2 px wide, are drawn up to 256 wide, where their
    /// edges are separate lines and win; at their own size every pixel is
    /// beside an edge, so the mask is solid but for the border. A Rails
    /// stencil of one is a flat colour, which Blur's stroke can't change.
    #[test]
    fn a_picture_finer_than_the_proxy_reads_solid_at_its_own_size() {
        let mut rng = fastrand::Rng::with_seed(330);
        for _ in 0..12 {
            let light = Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]);
            let dark = Rgba([light[0] / 3, light[1] / 3, light[2] / 3, 255]);
            let picture = RgbaImage::from_fn(48, 60, |x, _| if x % 4 < 2 { dark } else { light });
            let reading = Reading::of(&picture);
            if reading.candidate.kind != Kind::Edges {
                continue;
            }
            let inside = (1..47).all(|x| (1..59).all(|y| reading.mask.get_pixel(x, y).0 == [255]));
            assert!(inside, "{light:?}: solid inside its border");
            return;
        }
        panic!("no striped picture read along its edges");
    }

    /// With nothing that scores (a plain picture) it reads as threshold
    /// 110; a transparent pixel is black; the reading's mask is the
    /// picture's size, white kept, and fits to land with soft edges.
    #[test]
    fn a_plain_picture_falls_back_and_the_mask_fits() {
        let plain = RgbaImage::from_pixel(300, 200, GREY);
        assert_eq!(scores(&plain), [None; 10]);
        assert_eq!(most_shattered(&plain), FALLBACK);
        let clear = RgbaImage::from_pixel(1, 1, Rgba([255, 255, 255, 0]));
        assert_eq!(luminance(&clear), [0.0]);

        let reading = Reading::of(&squares());
        assert_eq!(reading.mask.dimensions(), (256, 64));
        assert_eq!(reading.mask.get_pixel(15, 15).0, [255], "a dark square, kept");
        assert_eq!(reading.mask.get_pixel(0, 0).0, [0], "the white, not");
        let fitted = reading.fitted((512, 128));
        assert_eq!(fitted.mask.dimensions(), (512, 128));
        assert_eq!(fitted.mask.get_pixel(30, 30).0, [255]);
        assert_eq!(fitted.mask.get_pixel(2, 2).0, [0]);
    }
}
