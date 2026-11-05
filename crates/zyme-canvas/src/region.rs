//! The region selection tools ([83]): **Wand** (a click selects the pixels
//! within a tolerance of the clicked colour, joined to it or anywhere) and
//! **Quick** (a brush whose dabs seed a region that grows over similar
//! colour and stops at strong edges). Both read the current layer, never
//! the composite ([81]: every selection operation works on the current
//! layer), as it shows: its pixels through its enabled mask, premultiplied
//! so every transparent pixel is the same colour (`Sample`). What hangs
//! off the canvas is never selected, and the canvas outside the layer reads
//! as transparent.
//!
//! The grow is a flood fill on two thresholds, the cheapest thing that's
//! interactive at 1600 × 2000 and still respects edges:
//! - **colour range:** a pixel joins only if it's within the tolerance of
//!   the seed it grew from, so a slow ramp can't carry the region away;
//! - **gradient:** and only if it's within a quarter of the tolerance
//!   (at least 4) of the neighbour it's reached from, on the smoothed
//!   layer, where a crisp edge is spread over three steps: so an edge of
//!   about three quarters of the tolerance stops it even between colours
//!   the range would allow.
//!
//! The layer is smoothed by a 3 × 3 box first, so a photograph's grain
//! doesn't leave the region full of pinholes, and what's grown is closed
//! (a 3 × 3 dilate, then erode) at the release for the ones left. A
//! stroke's dabs share what they've grown, so no pixel is visited twice:
//! the whole stroke costs at most one pass over the canvas, however long
//! it's dragged.
//!
//! Either finishes as Marquee and Lasso do (`Finish`): anti-aliased (a
//! 3 × 3 box over the hard edge) and feathered.

use image::{GrayImage, RgbaImage};
use zyme_format::Mask;

use crate::outline::Finish;
use crate::selection;

/// The tolerance both tools open at: Photoshop's 32, out of 255.
pub(crate) const TOLERANCE: u8 = 32;

/// The Wand tool's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wand {
    /// How far (0–255, the largest difference of any channel) a colour can
    /// be from the clicked one and still be selected.
    pub tolerance: u8,
    /// Only what's joined to the clicked pixel through selected pixels;
    /// off, every pixel of the layer within the tolerance.
    pub contiguous: bool,
    pub finish: Finish,
}

impl Default for Wand {
    fn default() -> Wand {
        Wand { tolerance: TOLERANCE, contiguous: true, finish: Finish::default() }
    }
}

/// The Quick tool's settings; its size is the canvas's brush size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quick {
    /// The grow's colour range (0–255); its gradient threshold is a
    /// quarter of it.
    pub tolerance: u8,
    pub finish: Finish,
}

impl Default for Quick {
    fn default() -> Quick {
        Quick { tolerance: TOLERANCE, finish: Finish::default() }
    }
}

type Px = [u8; 4];

/// The current layer as the region tools read it: the canvas's size, each
/// pixel premultiplied by its alpha (times the layer's enabled mask), and
/// transparent where the layer doesn't reach.
pub(crate) struct Sample {
    width: usize,
    height: usize,
    pixels: Vec<Px>,
}

impl Sample {
    /// A layer whose pixels are `pixels`, with their corner at `at` on a
    /// canvas `size` big, seen through `mask` if it's on.
    pub(crate) fn of(pixels: &RgbaImage, at: (i32, i32), mask: Option<&Mask>, size: (u32, u32)) -> Sample {
        let (width, height) = (size.0 as usize, size.1 as usize);
        let mut out = vec![[0; 4]; width * height];
        let (lw, lh) = pixels.dimensions();
        let mask = mask.filter(|mask| mask.enabled).map(|mask| mask.covering(lw, lh));
        let (x0, y0) = (at.0.max(0), at.1.max(0));
        let x1 = (i64::from(at.0) + i64::from(lw)).min(width as i64) as i32;
        let y1 = (i64::from(at.1) + i64::from(lh)).min(height as i64) as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                let (lx, ly) = ((x - at.0) as u32, (y - at.1) as u32);
                let [r, g, b, a] = pixels.get_pixel(lx, ly).0;
                let a = mask.as_ref().map_or(a, |mask| scale(a, mask.pixels().get_pixel(lx, ly)[0]));
                out[y as usize * width + x as usize] = [scale(r, a), scale(g, a), scale(b, a), a];
            }
        }
        Sample { width, height, pixels: out }
    }

    /// Its width and height: the canvas's.
    pub(crate) fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// Its pixels, row by row.
    pub(crate) fn pixels(&self) -> &[Px] {
        &self.pixels
    }

    /// The pixel at (`x`, `y`) on the canvas, by its index; `None` off it.
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        (x < self.width && y < self.height).then_some(y * self.width + x)
    }

    /// Averaged over 3 × 3, the edge held.
    fn smoothed(&self) -> Sample {
        let (width, height) = (self.width, self.height);
        if width == 0 || height == 0 {
            return Sample { width, height, pixels: self.pixels.clone() };
        }
        let mut across = vec![[0u16; 4]; width * height];
        for (row, sums) in self.pixels.chunks_exact(width).zip(across.chunks_exact_mut(width)) {
            for (x, sum) in sums.iter_mut().enumerate() {
                let (l, c, r) = (row[x.saturating_sub(1)], row[x], row[(x + 1).min(width - 1)]);
                *sum = std::array::from_fn(|k| u16::from(l[k]) + u16::from(c[k]) + u16::from(r[k]));
            }
        }
        let mut pixels = vec![[0u8; 4]; width * height];
        for (y, row) in pixels.chunks_exact_mut(width).enumerate() {
            let (up, down) = (y.saturating_sub(1) * width, (y + 1).min(height - 1) * width);
            for (x, pixel) in row.iter_mut().enumerate() {
                let (u, c, d) = (across[up + x], across[y * width + x], across[down + x]);
                *pixel = std::array::from_fn(|k| ((u[k] + c[k] + d[k] + 4) / 9) as u8);
            }
        }
        Sample { width, height, pixels }
    }
}

/// How far apart two colours are: the largest difference of a channel.
fn distance(a: Px, b: Px) -> u8 {
    a.iter().zip(b).map(|(&x, y)| x.abs_diff(y)).max().unwrap_or(0)
}

/// `a` scaled by `b`, both 0–255 as 0–1, rounded.
fn scale(a: u8, b: u8) -> u8 {
    ((u32::from(a) * u32::from(b) + 127) / 255) as u8
}

/// The pixels beside pixel `i` (left, right, up, down) on a `width` ×
/// `height` canvas.
fn neighbours(i: usize, width: usize, height: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % width, i / width);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < width).then(|| i + 1),
        (y > 0).then(|| i - width),
        (y + 1 < height).then(|| i + width),
    ]
    .into_iter()
    .flatten()
}

/// The Wand's click at (`x`, `y`) on the canvas: a hard mask the canvas's
/// size of the pixels within `tolerance` of the clicked one, joined to it
/// (`contiguous`) or anywhere. `None` for a click off the canvas.
pub(crate) fn wand(sample: &Sample, at: (i32, i32), tolerance: u8, contiguous: bool) -> Option<GrayImage> {
    let start = sample.index(at.0, at.1)?;
    let target = sample.pixels[start];
    let near = |pixel: Px| distance(pixel, target) <= tolerance;
    let (width, height) = (sample.width, sample.height);
    let mut mask = vec![0u8; width * height];
    if contiguous {
        mask[start] = 255;
        let mut stack = vec![start];
        while let Some(i) = stack.pop() {
            for n in neighbours(i, width, height) {
                if mask[n] == 0 && near(sample.pixels[n]) {
                    mask[n] = 255;
                    stack.push(n);
                }
            }
        }
    } else {
        for (m, &pixel) in mask.iter_mut().zip(&sample.pixels) {
            if near(pixel) {
                *m = 255;
            }
        }
    }
    GrayImage::from_raw(width as u32, height as u32, mask)
}

/// A region tool's hard mask finished as `finish` says: anti-aliased by a
/// 3 × 3 box, then feathered.
pub(crate) fn finish(mask: GrayImage, finish: Finish) -> GrayImage {
    let mask = if finish.anti_alias { soften(&mask) } else { mask };
    if finish.feather > 0.0 { selection::feather(&mask, finish.feather) } else { mask }
}

/// `mask` averaged over 3 × 3, the edge held: a hard edge goes to thirds.
fn soften(mask: &GrayImage) -> GrayImage {
    let (width, height) = (mask.width() as usize, mask.height() as usize);
    if width == 0 || height == 0 {
        return mask.clone();
    }
    let raw = mask.as_raw();
    let mut across = vec![0u16; width * height];
    for (row, sums) in raw.chunks_exact(width).zip(across.chunks_exact_mut(width)) {
        for (x, sum) in sums.iter_mut().enumerate() {
            *sum = u16::from(row[x.saturating_sub(1)]) + u16::from(row[x]) + u16::from(row[(x + 1).min(width - 1)]);
        }
    }
    let mut out = vec![0u8; width * height];
    for (y, row) in out.chunks_exact_mut(width).enumerate() {
        let (up, down) = (y.saturating_sub(1) * width, (y + 1).min(height - 1) * width);
        for (x, value) in row.iter_mut().enumerate() {
            *value = ((across[up + x] + across[y * width + x] + across[down + x] + 4) / 9) as u8;
        }
    }
    GrayImage::from_raw(mask.width(), mask.height(), out).unwrap_or_else(|| mask.clone())
}

/// A 3 × 3 max (`grow`) or min of a hard mask, the edge held.
fn spread(mask: &[u8], width: usize, height: usize, grow: bool) -> Vec<u8> {
    let pick = |a: u8, b: u8| if grow { a.max(b) } else { a.min(b) };
    let mut across = vec![0u8; width * height];
    for (row, out) in mask.chunks_exact(width).zip(across.chunks_exact_mut(width)) {
        for (x, value) in out.iter_mut().enumerate() {
            *value = pick(pick(row[x.saturating_sub(1)], row[x]), row[(x + 1).min(width - 1)]);
        }
    }
    let mut out = vec![0u8; width * height];
    for (y, row) in out.chunks_exact_mut(width).enumerate() {
        let (up, down) = (y.saturating_sub(1) * width, (y + 1).min(height - 1) * width);
        for (x, value) in row.iter_mut().enumerate() {
            *value = pick(pick(across[up + x], across[y * width + x]), across[down + x]);
        }
    }
    out
}

/// A Quick stroke's region, grown dab by dab.
pub(crate) struct Grow {
    /// The layer, smoothed.
    sample: Sample,
    tolerance: u8,
    /// The brush's radius in canvas pixels, fixed for the stroke.
    radius: f32,
    /// What's grown so far: 255 in, 0 out, the canvas's size.
    grown: GrayImage,
    /// Pixels grown whose neighbours are still to be tried, each with the
    /// seed it grew from.
    queue: Vec<(u32, u32)>,
    /// The last dab's centre.
    last: Option<(f32, f32)>,
}

impl Grow {
    /// A stroke over `sample` (the layer, as `Sample::of` reads it), with a
    /// brush `radius` canvas pixels.
    pub(crate) fn new(sample: &Sample, tolerance: u8, radius: f32) -> Grow {
        let grown = GrayImage::new(sample.width as u32, sample.height as u32);
        Grow { sample: sample.smoothed(), tolerance, radius: radius.max(0.5), grown, queue: Vec::new(), last: None }
    }

    /// The stroke goes on to (`x`, `y`) on the canvas, dabbing every half
    /// radius along the way (the first press dabs where it is). True if
    /// anything new grew.
    pub(crate) fn to(&mut self, x: f32, y: f32) -> bool {
        let Some((lx, ly)) = self.last else { return self.dab(x, y) };
        let spacing = (self.radius / 2.0).max(1.0);
        let length = (x - lx).hypot(y - ly);
        let mut grew = false;
        for i in 1..=(length / spacing).floor() as u32 {
            let t = i as f32 * spacing / length;
            grew |= self.dab(lx + (x - lx) * t, ly + (y - ly) * t);
        }
        grew
    }

    /// A dab at (`x`, `y`): the pixels under the brush within the
    /// tolerance of the one under its centre seed the region, which grows
    /// from them. The centre's always taken.
    fn dab(&mut self, cx: f32, cy: f32) -> bool {
        self.last = Some((cx, cy));
        let (width, height) = (self.sample.width, self.sample.height);
        let r = self.radius;
        let (x0, x1) = ((cx - r).floor().max(0.0) as usize, ((cx + r).ceil().max(0.0) as usize).min(width));
        let (y0, y1) = ((cy - r).floor().max(0.0) as usize, ((cy + r).ceil().max(0.0) as usize).min(height));
        if x0 >= x1 || y0 >= y1 {
            return false;
        }
        // The centre, held to the canvas for a dab hanging off it.
        let centre =
            (cx.floor().clamp(x0 as f32, (x1 - 1) as f32) as i32, cy.floor().clamp(y0 as f32, (y1 - 1) as f32) as i32);
        let Some(middle) = self.sample.index(centre.0, centre.1) else { return false };
        let target = self.sample.pixels[middle];
        let before = self.queue.len();
        let grown = &mut *self.grown;
        for y in y0..y1 {
            for x in x0..x1 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let i = y * width + x;
                let inside = dx * dx + dy * dy <= r * r || i == middle;
                if inside && grown[i] == 0 && distance(self.sample.pixels[i], target) <= self.tolerance {
                    grown[i] = 255;
                    self.queue.push((i as u32, i as u32));
                }
            }
        }
        let seeded = self.queue.len() > before;
        self.spread();
        seeded
    }

    /// Grows from everything queued until nothing more joins.
    fn spread(&mut self) {
        let (width, height) = (self.sample.width, self.sample.height);
        let step = (self.tolerance / 4).max(4);
        let grown = &mut *self.grown;
        while let Some((i, seed)) = self.queue.pop() {
            let (here, from) = (self.sample.pixels[i as usize], self.sample.pixels[seed as usize]);
            for n in neighbours(i as usize, width, height) {
                let pixel = self.sample.pixels[n];
                if grown[n] == 0 && distance(pixel, from) <= self.tolerance && distance(pixel, here) <= step {
                    grown[n] = 255;
                    self.queue.push((n as u32, seed));
                }
            }
        }
    }

    /// What's grown so far, hard: the live preview.
    pub(crate) fn grown(&self) -> &GrayImage {
        &self.grown
    }

    /// The stroke's mask: what grew, its pinholes closed, finished as
    /// `finish` says.
    pub(crate) fn mask(&self, finish: Finish) -> GrayImage {
        let (width, height) = (self.sample.width, self.sample.height);
        let closed = if width == 0 || height == 0 {
            self.grown.clone()
        } else {
            let grown = spread(self.grown.as_raw(), width, height, true);
            let closed = spread(&grown, width, height, false);
            GrayImage::from_raw(width as u32, height as u32, closed).unwrap_or_else(|| self.grown.clone())
        };
        self::finish(closed, finish)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const SIZE: (u32, u32) = (240, 200);

    /// A subject on a background: a disc of `inside` at the middle, radius
    /// 60, on `outside`, both with ±`grain` per channel of noise, hard
    /// edged.
    fn subject(inside: [u8; 3], outside: [u8; 3], grain: u8) -> RgbaImage {
        let mut rng = fastrand::Rng::with_seed(7);
        RgbaImage::from_fn(SIZE.0, SIZE.1, |x, y| {
            let (dx, dy) = (x as f32 - 120.0, y as f32 - 100.0);
            let base = if dx.hypot(dy) < 60.0 { inside } else { outside };
            let mut jitter = |c: u8| {
                let g = i16::from(grain);
                (i16::from(c) + rng.i16(-g..=g)).clamp(0, 255) as u8
            };
            Rgba([jitter(base[0]), jitter(base[1]), jitter(base[2]), 255])
        })
    }

    fn in_disc(x: u32, y: u32, radius: f32) -> bool {
        (x as f32 - 120.0).hypot(y as f32 - 100.0) < radius
    }

    /// How well `mask` matches the disc: the share of the disc's pixels
    /// (well inside) it selects, and how many pixels well outside it does.
    fn score(mask: &GrayImage) -> (f32, usize) {
        let (mut inside, mut hit, mut stray) = (0, 0, 0);
        for (x, y, m) in mask.enumerate_pixels() {
            if in_disc(x, y, 58.0) {
                inside += 1;
                hit += usize::from(m[0] >= 128);
            } else if !in_disc(x, y, 62.0) {
                stray += usize::from(m[0] >= 128);
            }
        }
        (hit as f32 / inside as f32, stray)
    }

    fn sample(pixels: &RgbaImage) -> Sample {
        Sample::of(pixels, (0, 0), None, SIZE)
    }

    #[test]
    fn the_wand_takes_the_subject_and_stops_at_its_edge() {
        let picture = subject([200, 60, 40], [40, 90, 200], 8);
        let mask = wand(&sample(&picture), (120, 100), TOLERANCE, true).expect("on the canvas");
        let (hit, stray) = score(&mask);
        assert!(hit > 0.99, "the disc is selected ({hit})");
        assert_eq!(stray, 0, "nothing past its edge");
        // Clicked on the background, it's the background.
        let mask = wand(&sample(&picture), (5, 5), TOLERANCE, true).expect("on the canvas");
        let (hit, _) = score(&mask);
        assert_eq!(hit, 0.0);
        assert!(mask.get_pixel(235, 195)[0] == 255);
    }

    #[test]
    fn the_wand_tolerance_and_contiguity() {
        // Two discs of the same colour, apart: contiguous takes one.
        let mut picture = RgbaImage::from_pixel(SIZE.0, SIZE.1, Rgba([0, 0, 0, 255]));
        for (x, y, p) in picture.enumerate_pixels_mut() {
            if (x as f32 - 50.0).hypot(y as f32 - 50.0) < 20.0 || (x as f32 - 180.0).hypot(y as f32 - 150.0) < 20.0 {
                *p = Rgba([250, 250, 250, 255]);
            }
            if x > 100 && x < 110 {
                *p = Rgba([20, 20, 20, 255]);
            }
        }
        let s = sample(&picture);
        let one = wand(&s, (50, 50), TOLERANCE, true).expect("on");
        assert_eq!(one.get_pixel(50, 50)[0], 255);
        assert_eq!(one.get_pixel(180, 150)[0], 0, "the other disc isn't joined");
        let both = wand(&s, (50, 50), TOLERANCE, false).expect("on");
        assert_eq!(both.get_pixel(180, 150)[0], 255, "not contiguous: both");
        // Tolerance: the dark-grey stripe joins black at 32, not at 0.
        let wide = wand(&s, (5, 5), TOLERANCE, true).expect("on");
        assert_eq!(wide.get_pixel(105, 5)[0], 255);
        assert_eq!(wide.get_pixel(200, 5)[0], 255, "across the stripe");
        let exact = wand(&s, (5, 5), 0, true).expect("on");
        assert_eq!(exact.get_pixel(105, 5)[0], 0);
        assert_eq!(exact.get_pixel(200, 5)[0], 0, "the stripe walls it off");
        assert!(wand(&s, (-1, 5), TOLERANCE, true).is_none(), "off the canvas");
    }

    #[test]
    fn transparent_is_one_colour_and_the_canvas_past_the_layer_is_transparent() {
        // A layer smaller than the canvas, its own corner transparent.
        let mut layer = RgbaImage::from_pixel(100, 100, Rgba([200, 30, 30, 255]));
        for y in 0..20 {
            for x in 0..20 {
                layer.put_pixel(x, y, Rgba([x as u8 * 10, 99, 7, 0]));
            }
        }
        let s = Sample::of(&layer, (50, 40), None, SIZE);
        let mask = wand(&s, (0, 0), 0, true).expect("on");
        assert_eq!(mask.get_pixel(55, 45)[0], 255, "the layer's transparent corner joins the empty canvas");
        assert_eq!(mask.get_pixel(100, 100)[0], 0, "its red doesn't");
        // An enabled mask hides as alpha does; a disabled one doesn't.
        let mut hide = Mask::new(0, 0, GrayImage::from_pixel(100, 100, image::Luma([255])), 255);
        hide.pixels_mut().put_pixel(50, 50, image::Luma([0]));
        let s = Sample::of(&layer, (50, 40), Some(&hide), SIZE);
        assert_eq!(wand(&s, (0, 0), 0, false).expect("on").get_pixel(100, 90)[0], 255);
        hide.enabled = false;
        let s = Sample::of(&layer, (50, 40), Some(&hide), SIZE);
        assert_eq!(wand(&s, (0, 0), 0, false).expect("on").get_pixel(100, 90)[0], 0);
    }

    /// A short scribble inside the disc grows to fill it and stops at its
    /// edge, through the grain; one on the background takes the
    /// background and leaves the disc.
    #[test]
    fn quick_selection_grows_to_the_edges() {
        let picture = subject([180, 150, 120], [60, 80, 70], 12);
        let s = sample(&picture);
        let mut grow = Grow::new(&s, TOLERANCE, 8.0);
        grow.to(110.0, 95.0);
        grow.to(130.0, 105.0);
        let mask = grow.mask(Finish::default());
        let (hit, stray) = score(&mask);
        assert!(hit > 0.99, "the disc fills ({hit})");
        assert_eq!(stray, 0, "it stops at the edge");

        let mut grow = Grow::new(&s, TOLERANCE, 8.0);
        grow.to(20.0, 20.0);
        let mask = grow.mask(Finish::default());
        let (hit, _) = score(&mask);
        assert_eq!(hit, 0.0, "the background leaves the disc");
        assert_eq!(mask.get_pixel(230, 190)[0], 255);
    }

    /// A crisp edge stops the grow even where the far side is within the
    /// colour range of the seed; a gentle ramp is followed, but only as
    /// far as the range from the seed.
    #[test]
    fn a_strong_edge_stops_the_grow_and_a_ramp_is_bounded() {
        // 100 on the left, 128 on the right: within the range (32), but a
        // step the gradient threshold (8) stops, even smoothed into three.
        let picture = RgbaImage::from_fn(SIZE.0, SIZE.1, |x, _| {
            let v = if x < 120 { 100 } else { 128 };
            Rgba([v, v, v, 255])
        });
        let s = sample(&picture);
        let mut grow = Grow::new(&s, TOLERANCE, 4.0);
        grow.to(20.0, 100.0);
        let mask = grow.mask(Finish { feather: 0.0, anti_alias: false });
        assert_eq!(mask.get_pixel(60, 10)[0], 255, "the flat side fills");
        assert_eq!(mask.get_pixel(200, 10)[0], 0, "a step of 28 is an edge");

        let ramp = RgbaImage::from_fn(SIZE.0, SIZE.1, |x, _| {
            let v = 60 + x as u8 / 2;
            Rgba([v, v, v, 255])
        });
        let s = sample(&ramp);
        let mut grow = Grow::new(&s, TOLERANCE, 4.0);
        grow.to(20.0, 100.0);
        let mask = grow.mask(Finish { feather: 0.0, anti_alias: false });
        assert_eq!(mask.get_pixel(60, 10)[0], 255, "along the ramp");
        assert_eq!(mask.get_pixel(150, 10)[0], 0, "but no further than the range from the seed");
    }

    #[test]
    fn finishing_softens_the_edge() {
        let picture = subject([200, 60, 40], [40, 90, 200], 0);
        let s = sample(&picture);
        let hard = wand(&s, (120, 100), TOLERANCE, true).expect("on");
        assert!(hard.iter().all(|&m| m == 0 || m == 255));
        let soft = finish(hard.clone(), Finish::default());
        assert!(soft.iter().any(|&m| m > 0 && m < 255), "anti-aliased");
        assert_eq!(soft.get_pixel(120, 100)[0], 255);
        let feathered = finish(hard, Finish { feather: 6.0, anti_alias: false });
        assert!(feathered.iter().filter(|&&m| m > 0 && m < 255).count() > 1000, "feathered");
    }

    /// A long stroke costs one pass of the canvas at most: no pixel joins
    /// twice. Timed on a 1600 × 2000 layer (release:
    /// `cargo test -p zyme-canvas --release region_timing -- --ignored --nocapture`).
    #[test]
    #[ignore = "timing"]
    fn region_timing() {
        use std::time::Instant;
        let size = (1600, 2000);
        let mut rng = fastrand::Rng::with_seed(3);
        let picture = RgbaImage::from_fn(size.0, size.1, |x, y| {
            let (dx, dy) = (x as f32 - 800.0, y as f32 - 1000.0);
            let base: u8 = if dx.hypot(dy) < 600.0 { 180 } else { 60 };
            let v = base.saturating_add(rng.u8(..12));
            Rgba([v, v / 2, 255 - v, 255])
        });
        let t = Instant::now();
        let s = Sample::of(&picture, (0, 0), None, size);
        println!("sample {:?}", t.elapsed());
        let t = Instant::now();
        let mask = wand(&s, (800, 1000), TOLERANCE, true);
        println!("wand contiguous {:?}", t.elapsed());
        assert!(mask.is_some());
        let t = Instant::now();
        let _ = wand(&s, (800, 1000), TOLERANCE, false);
        println!("wand anywhere {:?}", t.elapsed());
        let t = Instant::now();
        let mut grow = Grow::new(&s, TOLERANCE, 20.0);
        println!("quick press (smooth) {:?}", t.elapsed());
        let t = Instant::now();
        grow.to(800.0, 1000.0);
        println!("quick first dab (fills the disc) {:?}", t.elapsed());
        let t = Instant::now();
        for i in 0..200 {
            grow.to(800.0 + i as f32 * 3.0, 1000.0);
        }
        println!("quick 200 more moves {:?}", t.elapsed());
        let t = Instant::now();
        let _ = grow.mask(Finish::default());
        println!("quick release (close, anti-alias) {:?}", t.elapsed());
    }
}
