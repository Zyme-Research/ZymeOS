//! Blur, noise and erase: brushes that reveal an effect. Each dab mixes
//! the layer towards the effect (a blurred copy, a grained copy, or
//! nothing at all for erase), as far as the stroke's strength. Within one
//! stroke dabs pile up in a mask that saturates at full, so the stroke is
//! smooth but going over the same place again never goes past its
//! strength. Ported from Zyme Draw's reveal engine (`brushCore.js`,
//! `blur.jsx`, `dust.jsx`).
//!
//! Since [286] the dabs fall along a curve through the pointer's samples
//! (`brush::Trail`), a tenth of the size apart to start whatever the tip,
//! each adding its flow's share of its alpha, and each with what the
//! stroke's dynamics make of it: a turn, a size, a place across the
//! stroke, a flow. The curve runs a sample behind the pointer, so the
//! release (`finish`) lays the last stretch.
//!
//! Since [180] nothing is made for the whole layer at the press: the
//! pixels as they were, the mask and the effect are made a tile at a time
//! (`tiles`) as the brush first reaches each, and a dab's rows of tiles
//! are worked on threads of their own (`brush::in_bands`).
//!
//! Mixing and blurring happen with premultiplied alpha, so colour doesn't
//! bleed in from transparent pixels.
//!
//! By default a stroke's effect is made from the layer as its press finds
//! it, so a second stroke over the first blurs the blur and grains the
//! grain again. Since [434] an app can keep a copy of the layer instead
//! (`Canvas::keep_source`, Deck's, from the piece as a card is dealt): the
//! effect is then made from that copy, as Zyme Draw's reveal makes every
//! stroke's from the master (`brushCore.js`), and each stroke mixes the
//! layer as it stands towards it. Blur over blur covers and doesn't
//! compound; at full strength a second stroke over the first changes
//! nothing. Under full strength strokes still pile up towards the one
//! effect, as Zyme Draw's source-over accumulation does.

use std::sync::Arc;

use image::{Rgba, RgbaImage};

use crate::brush::Settings;
use crate::brush::{self, Dab, Placed, Scaled, Trail};
use crate::rect::Rect;
use crate::tiles::{Grid, TILE, pixels_in};

/// What a stroke reveals.
#[derive(Clone, Copy)]
pub(crate) enum Effect {
    /// Blur with this radius (its Gaussian sigma), in pixels.
    Blur(f32),
    /// Monochrome grain from `seed`, one offset to each square of `cell`
    /// pixels a side (1 by default; Deck's 3, a working pixel of Zyme
    /// Draw's on its master, [434]).
    Noise { seed: u64, cell: u32 },
    /// A mask's stand-in feathered under the stroke ([442], Deck's Soften,
    /// `brushCore.js`'s `soften` op): taken towards its own blur of this
    /// sigma, from the mask as the press found it, by `soften`.
    Soften(f32),
    /// Transparency.
    Erase,
    /// One colour everywhere: what Erase (black) and the mask Brush (its
    /// foreground grey) reveal on a mask (black hides, white shows;
    /// `Canvas` paints a mask as opaque grey).
    Flat(Rgba<u8>),
}

/// A tile of the layer the stroke has reached.
struct Tile {
    /// Its pixels as the press found them.
    before: Vec<[u8; 4]>,
    /// How far each pixel has been revealed so far, 0–1.
    mask: Vec<f32>,
    /// The effect there (Blur and Noise; empty for the rest).
    target: Vec<[u8; 4]>,
}

/// A row of tiles (row `ty`) with the layer's rows of pixels it covers: a
/// dab's bands are made of them.
struct TileRow<'a> {
    ty: usize,
    tiles: &'a mut [Option<Box<Tile>>],
    pixels: &'a mut [u8],
}

/// A stroke in progress on one layer.
pub(crate) struct Reveal {
    effect: Effect,
    tiles: Grid<Tile>,
    settings: Settings,
    /// The round falloff, or a mask tip at the stroke's size ([185]).
    dab: Dab,
    /// Where its dabs land, and each one's turn, size and flow ([286]).
    trail: Trail,
    /// What Blur and Noise make their effect from, when an app keeps it
    /// ([434]): a copy of the layer, its size, as it was before this
    /// stroke and the ones before it. `None` is the layer as the press
    /// finds it.
    source: Option<Arc<RgbaImage>>,
}

impl Reveal {
    /// A stroke on `layer`: nothing is copied or made yet. With `tip`
    /// (scaled to the stroke's size) its dabs are that mask; without,
    /// round. Either way they're spaced by the settings' `spacing`, and
    /// `seed` is the stroke's randomness, for its dynamics. With `source`
    /// (the layer's size) the effect is made from it, not from `layer`.
    pub(crate) fn begin(
        layer: &RgbaImage,
        effect: Effect,
        settings: Settings,
        tip: Option<Arc<Scaled>>,
        seed: u64,
        source: Option<Arc<RgbaImage>>,
    ) -> Reveal {
        let dab = Dab::new(&settings, tip);
        let trail = Trail::new(&settings, seed);
        let source = source.filter(|source| source.dimensions() == layer.dimensions());
        Reveal { effect, tiles: Grid::new(layer.dimensions()), settings, dab, trail, source }
    }

    /// Moves the stroke to (`x`, `y`) in the layer's own pixels, and returns
    /// what changed there: the dabs up to the sample before this one, as
    /// the curve through them needs this one to know its bend.
    pub(crate) fn to(&mut self, layer: &mut RgbaImage, x: f32, y: f32) -> Rect {
        let dabs = self.trail.to(x, y);
        self.lay(layer, &dabs)
    }

    /// The release: the stretch up to the last sample, and what changed
    /// there.
    pub(crate) fn finish(&mut self, layer: &mut RgbaImage) -> Rect {
        let dabs = self.trail.finish();
        self.lay(layer, &dabs)
    }

    /// How far past what it reaches a dab can change pixels: a blur's
    /// reach (it spreads an edge out), none for the rest.
    pub(crate) fn spread(&self) -> i32 {
        match self.effect {
            Effect::Blur(sigma) => box_radii(sigma).iter().sum::<usize>() as i32,
            _ => 0,
        }
    }

    /// The bounding box of what the stroke has reached, and `layer` (the
    /// one it works) there as the press found it: for undo to compare
    /// with at the release, instead of a copy of the whole layer made at
    /// the press.
    pub(crate) fn original(&self, layer: &RgbaImage) -> (Rect, RgbaImage) {
        let covers = self.tiles.covers();
        (covers, self.tiles.original(layer, covers, |tile| &tile.before))
    }

    /// Makes the tiles `area` reaches that aren't made yet: their pixels
    /// as they are (the brush hasn't touched them), a clear mask, and the
    /// effect there. A blur's tiles are blurred together, from the pixels
    /// as the press found them (or the kept source) reaching as far as the
    /// blur does around them, so each is the whole layer's blur there, to
    /// rounding.
    fn reach(&mut self, layer: &RgbaImage, area: Rect) {
        let missing = self.tiles.missing(area);
        if missing.is_empty() {
            return;
        }
        let blurred = match self.effect {
            Effect::Blur(sigma) | Effect::Soften(sigma) => {
                let cover =
                    missing.iter().fold(Rect::sized(0, 0, 0, 0), |c, &(tx, ty)| c.union(self.tiles.rect(tx, ty)));
                let reach = box_radii(sigma).iter().sum::<usize>() as i32;
                let window = cover.grown(reach).clip(layer.width(), layer.height());
                let keep = cover.offset(-window.x0, -window.y0);
                // Read from the kept source, which no stroke changes; or
                // from the layer itself while the stroke hasn't changed
                // any of the window (its first dab, at the press).
                let blurred = if let Some(source) = &self.source {
                    blur_part(source, window, sigma, keep)
                } else if self.tiles.missing(window).len() == self.tiles.count(window) {
                    blur_part(layer, window, sigma, keep)
                } else {
                    let source = self.tiles.original(layer, window, |tile| &tile.before);
                    blur_part(&source, Rect::sized(0, 0, source.width(), source.height()), sigma, keep)
                };
                Some((cover, blurred))
            }
            _ => None,
        };
        let (effect, grid, source) = (self.effect, &self.tiles, self.source.as_deref());
        let mut made: Vec<((usize, usize), Option<Tile>)> = missing.into_iter().map(|at| (at, None)).collect();
        let slots = made.iter_mut().collect();
        brush::in_bands(slots, (TILE * TILE) as usize, |(at, tile): &mut ((usize, usize), Option<Tile>)| {
            *tile = Some(make_tile(layer, grid.rect(at.0, at.1), effect, blurred.as_ref(), source));
        });
        for (at, tile) in made {
            if let Some(tile) = tile {
                self.tiles.set(at, tile);
            }
        }
    }

    /// Lays `dabs`, in their order, and returns what changed. All of a
    /// move's dabs go down together ([286]): each adds to the tiles' masks,
    /// and then every pixel under them is mixed once, from the mask as it
    /// ends up. A pixel is only ever its mask's worth of the effect over
    /// what the press found, so that's what mixing after every dab gave;
    /// but at 1% spacing a move lays ten times the dabs it did, and the
    /// mix (premultiplying, a divide) is the dear half of a dab. The rows
    /// of tiles go to threads once a move, too, not once a dab, banded by
    /// all the dabs' pixels, so many small dabs get threads as one large
    /// one does.
    fn lay(&mut self, layer: &mut RgbaImage, dabs: &[Placed]) -> Rect {
        let (wide, high) = layer.dimensions();
        let dab = &self.dab;
        let placed: Vec<(&Placed, Rect)> = dabs
            .iter()
            .map(|placed| (placed, Rect::around(placed.x, placed.y, dab.reach(placed)).clip(wide, high)))
            .filter(|(_, area)| !area.is_empty())
            .collect();
        let changed = placed.iter().fold(Rect::sized(0, 0, 0, 0), |changed, (_, area)| changed.union(*area));
        if changed.is_empty() {
            return changed;
        }
        // Dab by dab, not `changed` whole: scattered dabs leave tiles
        // between them alone.
        for (_, area) in &placed {
            self.reach(layer, *area);
        }
        let (width, height) = (wide as usize, high as usize);
        let (columns, rows) = self.tiles.span(changed);
        let across = self.tiles.across();
        let tile = TILE as usize;
        // Each row of tiles with its rows of pixels: bands of them go to
        // threads, which then never share a pixel.
        let lines: Vec<TileRow> = (self.tiles.tiles.chunks_mut(across).zip(layer.chunks_mut(tile * width * 4)))
            .enumerate()
            .skip(rows.start)
            .take(rows.len())
            .map(|(ty, (tiles, pixels))| TileRow { ty, tiles, pixels })
            .collect();
        let (effect, strength, dab, placed) = (self.effect, self.settings.strength, &self.dab, &placed);
        let work: usize = placed.iter().map(|(_, area)| area.size().0 as usize * area.size().1 as usize).sum();
        brush::in_bands(lines, work / rows.len().max(1), |TileRow { ty, tiles, pixels }| {
            let pixels = pixels.as_chunks_mut::<4>().0;
            let (y0, th) = (ty * tile, tile.min(height - ty * tile));
            let row_of_tiles = Rect { y0: y0 as i32, y1: (y0 + th) as i32, ..changed };
            // What the dabs reach of each tile in the row: all that's mixed.
            let mut reached = vec![Rect::sized(0, 0, 0, 0); columns.len()];
            for &(placed, area) in placed {
                let within = area.intersect(row_of_tiles);
                if within.is_empty() {
                    continue;
                }
                for tx in within.x0 as usize / tile..(within.x1 as usize).div_ceil(tile) {
                    let Some(tile_at) = tiles[tx].as_deref_mut() else { continue };
                    let (x0, tw) = (tx * tile, tile.min(width - tx * tile));
                    let part = within.intersect(Rect { x0: x0 as i32, x1: (x0 + tw) as i32, ..within });
                    reached[tx - columns.start] = reached[tx - columns.start].union(part);
                    for y in part.y0 as usize..part.y1 as usize {
                        let dy = y as f32 + 0.5 - placed.y;
                        let masks = &mut tile_at.mask[(y - y0) * tw..][..tw];
                        for x in part.x0 as usize..part.x1 as usize {
                            // Full already, as most of a hard stroke's
                            // inside is: no dab adds to it.
                            let mask = &mut masks[x - x0];
                            if *mask >= 1.0 {
                                continue;
                            }
                            let alpha = dab.at(x as f32 + 0.5 - placed.x, dy, placed) * placed.flow;
                            // Source-over: overlapping dabs fill in towards 1.
                            *mask += alpha * (1.0 - *mask);
                        }
                    }
                }
            }
            for (tx, part) in columns.clone().zip(reached) {
                let Some(tile_at) = tiles[tx].as_deref().filter(|_| !part.is_empty()) else { continue };
                let (x0, tw) = (tx * tile, tile.min(width - tx * tile));
                for y in part.y0 as usize..part.y1 as usize {
                    let row = &mut pixels[(y - y0) * width..][part.x0 as usize..part.x1 as usize];
                    // The tile's place for the row's first pixel.
                    let at = (y - y0) * tw + part.x0 as usize - x0;
                    for (i, pixel) in (at..).zip(row) {
                        // Nothing has reached it yet: it's as it was.
                        if tile_at.mask[i] <= 0.0 {
                            continue;
                        }
                        let k = tile_at.mask[i] * strength;
                        let before = tile_at.before[i];
                        *pixel = match effect {
                            Effect::Blur(_) | Effect::Noise { .. } => mix(before, tile_at.target[i], k),
                            Effect::Flat(colour) => mix(before, colour.0, k),
                            Effect::Soften(_) => soften(before, tile_at.target[i], tile_at.mask[i], strength),
                            Effect::Erase => {
                                let mut cleared = before;
                                cleared[3] = byte(f32::from(before[3]) * (1.0 - k));
                                cleared
                            }
                        };
                    }
                }
            }
        });
        changed
    }
}

/// Tile `rect` of `layer` as a stroke first reaches it: its pixels as they
/// are (no dab has touched it), a clear mask, and `effect` there, a blur's
/// from `blurred` (the blur where it is, and that rectangle), a grain's on
/// `source` when there's one kept, else on the pixels as they are.
fn make_tile(
    layer: &RgbaImage,
    rect: Rect,
    effect: Effect,
    blurred: Option<&(Rect, RgbaImage)>,
    source: Option<&RgbaImage>,
) -> Tile {
    let before = pixels_in(layer, rect);
    let target = match (effect, blurred) {
        (Effect::Blur(_) | Effect::Soften(_), Some((at, blurred))) => pixels_in(blurred, rect.offset(-at.x0, -at.y0)),
        (Effect::Noise { seed, cell }, _) => {
            let kept = source.map(|source| pixels_in(source, rect));
            let ground = kept.as_deref().unwrap_or(&before);
            let side = (rect.x1 - rect.x0) as usize;
            let (x0, y0) = (rect.x0 as usize, rect.y0 as usize);
            (ground.iter().enumerate())
                .map(|(i, &pixel)| {
                    let index = grain_index(x0 + i % side, y0 + i / side, layer.width() as usize, cell);
                    grained(pixel, seed, index)
                })
                .collect()
        }
        _ => Vec::new(),
    };
    Tile { mask: vec![0.0; before.len()], before, target }
}

/// Which grain pixel (`x`, `y`) of a layer `width` wide takes, with one
/// to each square of `cell` pixels a side: the squares are counted row by
/// row, so at 1 it's the pixel's own place, as ever.
fn grain_index(x: usize, y: usize, width: usize, cell: u32) -> u64 {
    let cell = cell.max(1) as usize;
    (y / cell * width.div_ceil(cell) + x / cell) as u64
}

/// A mask's stand-in pixel `before` softened towards `blurred` (the
/// stand-in's blur there, transparent past the layer's edge) under a
/// stroke `reach` deep at `strength`: `brushCore.js`'s `applyMaskOp` for
/// `soften`, worked in its concealment (1 − grey), where past the mask's
/// edge conceals nothing. The blur is masked by the stroke
/// (`destination-in`), the mask has the stroke cut out of it at the
/// strength (`destination-out`), and the masked blur goes back over it at
/// the strength (`source-over`): s·a·b + c·(1 − s·a)·(1 − s·a·b).
pub(crate) fn soften(before: [u8; 4], blurred: [u8; 4], reach: f32, strength: f32) -> [u8; 4] {
    let concealed = 1.0 - f32::from(before[0]) / 255.0;
    // The blur's premultiplied grey is what of it shows, so what conceals
    // is its alpha less that.
    let alpha = f32::from(blurred[3]) / 255.0;
    let blur = alpha * (1.0 - f32::from(blurred[0]) / 255.0);
    let cut = strength * reach;
    let laid = cut * blur;
    let softened = laid + concealed * (1.0 - cut) * (1.0 - laid);
    let grey = byte(255.0 * (1.0 - softened));
    [grey, grey, grey, 255]
}

/// `a` towards `b` by `k`, in premultiplied alpha. Two opaque pixels
/// (most of a painting) skip the multiplying and dividing by alpha, which
/// changes nothing there.
pub(crate) fn mix(a: [u8; 4], b: [u8; 4], k: f32) -> [u8; 4] {
    if a[3] == 255 && b[3] == 255 {
        let channel = |i: usize| {
            let (a, b) = (f32::from(a[i]), f32::from(b[i]));
            byte(a + (b - a) * k)
        };
        return [channel(0), channel(1), channel(2), 255];
    }
    let (a, b) = (premultiply(Rgba(a)), premultiply(Rgba(b)));
    unpremultiply(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)).0
}

pub(crate) fn premultiply(pixel: Rgba<u8>) -> [f32; 4] {
    let alpha = f32::from(pixel[3]) / 255.0;
    [f32::from(pixel[0]) * alpha, f32::from(pixel[1]) * alpha, f32::from(pixel[2]) * alpha, f32::from(pixel[3])]
}

pub(crate) fn unpremultiply(pixel: [f32; 4]) -> Rgba<u8> {
    let alpha = pixel[3].clamp(0.0, 255.0);
    if alpha < 0.5 {
        return Rgba([0; 4]);
    }
    let scale = 255.0 / alpha;
    Rgba([byte(pixel[0] * scale), byte(pixel[1] * scale), byte(pixel[2] * scale), byte(alpha)])
}

/// `value` rounded to the nearest byte, clamped to 0–255: what
/// `value.round().clamp(0.0, 255.0) as u8` gives, but for a value a hair
/// under a half, which adding the half can carry up. Baseline x86-64 has
/// no rounding instruction, so `round` is a call; this is an add and a
/// saturating convert, and a dab makes several a pixel ([180]).
#[inline]
pub(crate) fn byte(value: f32) -> u8 {
    (value + 0.5) as u8
}

/// A Gaussian blur of `sigma` pixels, approximated by three box blurs each
/// way, which costs the same at any radius. Beyond the layer's edge is
/// transparent, so a layer's edge softens as it's blurred.
///
/// Since [62] a stroke's layer can be the whole canvas, and blurring that a
/// pass at a time took 117 ms on one thread, seven frames at the press;
/// banding each pass onto threads only halved it, since every pass took the
/// whole image through memory. So each row has its three passes while it's
/// in the cache, and then each strip of columns is gathered into a buffer of
/// its own and has its three, the rows in bands and the strips on threads.
/// The image goes through memory about twice.
#[cfg(test)]
pub(crate) fn blur(image: &RgbaImage, sigma: f32) -> RgbaImage {
    let all = Rect::sized(0, 0, image.width(), image.height());
    blur_part(image, all, sigma, all)
}

/// `keep` (inside `window`, at its corner) of the blur of `window` of
/// `image` (nothing beyond it): what a stroke's tiles need of a window
/// around them ([180]). The rows are blurred across all of the window, as
/// they reach past `keep`, but the columns only within it.
pub(crate) fn blur_part(image: &RgbaImage, window: Rect, sigma: f32, keep: Rect) -> RgbaImage {
    let window = window.clip(image.width(), image.height());
    let (width, height) = (window.size().0 as usize, window.size().1 as usize);
    let keep = keep.clip(width as u32, height as u32);
    let (kept_width, kept_height) = keep.size();
    let mut blurred = RgbaImage::new(kept_width, kept_height);
    if width == 0 || height == 0 || keep.is_empty() {
        return blurred;
    }
    let radii = box_radii(sigma);
    // A tile's worth ([180]) is too little to be worth many threads.
    let enough = (width * height).div_ceil(BLUR_PIXELS);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(BLUR_THREADS).min(enough));
    let rows = height.div_ceil(threads);
    let (stride, left, top) = (image.width() as usize * 4, window.x0.max(0) as usize * 4, window.y0.max(0) as usize);
    let raw = image.as_raw();
    let row_of = |y: usize| &raw[(top + y) * stride + left..][..width * 4];
    // Kept from the last blur on this thread: a stroke blurs tile after
    // tile, and fresh memory costs a fault a page.
    // Only the columns kept: the rows reach past them, the columns don't.
    let (kept_width, kept_height) = (kept_width as usize, kept_height as usize);
    let (columns, wanted) = (keep.x0 as usize..keep.x1 as usize, keep.y0 as usize..keep.y1 as usize);
    let mut pixels = ROWS.take();
    pixels.clear();
    pixels.resize(kept_width * height, [0.0; 4]);
    // Rows two at a time, side by side in one line ([180]): each pass's
    // running sum waits on the last add, so two independent sums in the
    // same instructions take about the time of one.
    in_bands(&mut pixels, kept_width, rows, |y0, band| {
        let (mut pair, mut line) = (vec![[0.0f32; 8]; width], Vec::with_capacity(width));
        for (k, both_rows) in band.chunks_mut(2 * kept_width).enumerate() {
            let y = y0 + 2 * k;
            let (a, b) = both_rows.split_at_mut(kept_width);
            let one = row_of(y).as_chunks::<4>().0;
            let two = (!b.is_empty()).then(|| row_of(y + 1).as_chunks::<4>().0);
            for (x, both) in pair.iter_mut().enumerate() {
                let second = two.map_or([0.0; 4], |two| premultiply(Rgba(two[x])));
                *both = join(premultiply(Rgba(one[x])), second);
            }
            for radius in radii {
                line.clear();
                line.extend_from_slice(&pair);
                box_line(&line, radius, &mut pair);
            }
            for (x, both) in pair[columns.clone()].iter().enumerate() {
                let (one, two) = split(*both);
                a[x] = one;
                if let Some(b) = b.get_mut(x) {
                    *b = two;
                }
            }
        }
    });
    // Each strip comes back as its own rows, `STRIP` pixels wide or less.
    let strips: Vec<usize> = (0..kept_width).step_by(STRIP).collect();
    let mut blurred_strips: Vec<Vec<[u8; 4]>> = vec![Vec::new(); strips.len()];
    let per_thread = strips.len().div_ceil(threads);
    std::thread::scope(|scope| {
        for (starts, outs) in strips.chunks(per_thread).zip(blurred_strips.chunks_mut(per_thread)) {
            let (pixels, wanted) = (&pixels, wanted.clone());
            scope.spawn(move || {
                let mut strip = Vec::new();
                for (&x0, out) in starts.iter().zip(outs) {
                    let columns = x0..(x0 + STRIP).min(kept_width);
                    *out = blur_strip(pixels, (kept_width, height), columns, wanted.clone(), radii, &mut strip);
                }
            });
        }
    });
    in_bands(blurred.as_mut(), kept_width * 4, kept_height.div_ceil(threads), |y0, band| {
        for (y, row) in (y0..).zip(band.chunks_exact_mut(kept_width * 4)) {
            let row = row.as_chunks_mut::<4>().0;
            for (&x0, strip) in strips.iter().zip(&blurred_strips) {
                let side = (x0 + STRIP).min(kept_width) - x0;
                row[x0..x0 + side].copy_from_slice(&strip[y * side..(y + 1) * side]);
            }
        }
    });
    ROWS.set(pixels);
    blurred
}

thread_local! {
    /// A blur's rows, premultiplied, kept for the next blur on the thread.
    static ROWS: std::cell::RefCell<Vec<[f32; 4]>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The most threads a blur splits into.
const BLUR_THREADS: usize = 16;

/// The fewest pixels a blur gives a thread: the flatten's bands' size.
const BLUR_PIXELS: usize = 64 * 1024;

/// How many columns a blur takes down the image at once: 2000 rows of 32 are
/// 1 MB of premultiplied pixels, which stays in the cache for three passes.
const STRIP: usize = 32;

/// Runs `work` on `out` in bands of `rows` rows of `stride` items, each on a
/// thread of its own, with the row each band starts at.
fn in_bands<T: Send>(out: &mut [T], stride: usize, rows: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let size = (rows * stride).max(1);
    if out.len() <= size {
        work(0, out);
        return;
    }
    std::thread::scope(|scope| {
        for (i, band) in out.chunks_mut(size).enumerate() {
            let work = &work;
            scope.spawn(move || work(i * rows, band));
        }
    });
}

/// The columns `columns` of `pixels` (`width` × `height`, premultiplied, their
/// rows blurred), box blurred down by each of `radii` and unpremultiplied:
/// their `wanted` rows, `columns.len()` wide.
fn blur_strip(
    pixels: &[[f32; 4]],
    (width, height): (usize, usize),
    columns: std::ops::Range<usize>,
    wanted: std::ops::Range<usize>,
    radii: [usize; 3],
    strip: &mut Vec<[f32; 8]>,
) -> Vec<[u8; 4]> {
    let side = columns.len();
    // Two columns at a time, side by side (as the rows are), each pair
    // one run; `strip` is reused from strip to strip.
    strip.clear();
    strip.resize(side.div_ceil(2) * height, [0.0; 8]);
    for (y, row) in pixels.chunks_exact(width).enumerate() {
        for (i, pixel) in row[columns.clone()].iter().enumerate() {
            strip[i / 2 * height + y][i % 2 * 4..][..4].copy_from_slice(pixel);
        }
    }
    let mut line = Vec::with_capacity(height);
    for column in strip.chunks_exact_mut(height) {
        for radius in radii {
            line.clear();
            line.extend_from_slice(column);
            box_line(&line, radius, column);
        }
    }
    let mut out = vec![[0u8; 4]; side * wanted.len()];
    for (i, column) in strip.chunks_exact(height).enumerate() {
        for (y, value) in column[wanted.clone()].iter().enumerate() {
            let (one, two) = split(*value);
            out[y * side + 2 * i] = unpremultiply(one).0;
            if 2 * i + 1 < side {
                out[y * side + 2 * i + 1] = unpremultiply(two).0;
            }
        }
    }
    out
}

/// Two premultiplied pixels side by side, for two lines blurred at once.
fn join(a: [f32; 4], b: [f32; 4]) -> [f32; 8] {
    [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]]
}

fn split(both: [f32; 8]) -> ([f32; 4], [f32; 4]) {
    ([both[0], both[1], both[2], both[3]], [both[4], both[5], both[6], both[7]])
}

/// The radii of three box blurs that together approximate a Gaussian of
/// `sigma` (Kovesi, "Fast almost-Gaussian filtering").
pub(crate) fn box_radii(sigma: f32) -> [usize; 3] {
    let n = 3.0;
    let ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut lower = ideal.floor() as i64;
    if lower % 2 == 0 {
        lower -= 1;
    }
    let lower = lower.max(1);
    let wl = lower as f32;
    let m = ((12.0 * sigma * sigma - n * wl * wl - 4.0 * n * wl - 3.0 * n) / (-4.0 * wl - 4.0)).round() as i64;
    std::array::from_fn(|i| {
        let width = if (i as i64) < m { lower } else { lower + 2 };
        ((width - 1) / 2) as usize
    })
}

/// One box blur along a line into `out` (as long), with nothing beyond
/// its ends. The running sum takes each pixel in and out in the same
/// order as ever, so it's the same blur to the bit; only the bounds
/// checks and a closure a pixel are gone ([180]).
fn box_line<const N: usize>(line: &[[f32; N]], radius: usize, out: &mut [[f32; N]]) {
    let size = (2 * radius + 1) as f32;
    let n = line.len();
    let mut sum = [0.0f32; N];
    for value in &line[..radius.min(n)] {
        add(&mut sum, value);
    }
    for i in 0..n {
        if i + radius < n {
            add(&mut sum, &line[i + radius]);
        }
        out[i] = sum.map(|channel| channel / size);
        if i >= radius {
            take(&mut sum, &line[i - radius]);
        }
    }
}

fn add<const N: usize>(sum: &mut [f32; N], value: &[f32; N]) {
    for (total, channel) in sum.iter_mut().zip(value) {
        *total += channel;
    }
}

fn take<const N: usize>(sum: &mut [f32; N], value: &[f32; N]) {
    for (total, channel) in sum.iter_mut().zip(value) {
        *total -= channel;
    }
}

/// Zyme Draw's "Dust": a random offset, up to ±90, added to red, green
/// and blue, so the grain is grey. One offset per canvas pixel ([128]):
/// white noise, so the grain is as fine as the picture. An app can make
/// it coarser (`Canvas::grain`, [434]): Deck's is one offset to a 3 × 3
/// square, `dust.jsx`'s grain per working pixel on its master, so the
/// export shows the grain the fit view does.
///
/// Zoomed out, the screen now averages ([178], `view`): the view is sampled
/// from the canvas halved until it's at most twice the size on screen, so
/// pixel grain keeps about a third of its 1:1 amplitude at 38–45% and a
/// sixth at 20% (`grain_survives_the_screen_at_fit`). Before, Qt scaled the
/// whole canvas bilinearly, each screen pixel mixing the 2 × 2 canvas
/// pixels around one point, which aliased the grain through at about two
/// thirds. [59]'s 4 × 4 cells assumed a box average, Zyme Draw's browser
/// canvas, as the view now is; at 100% and past the grain shows whole.
#[cfg(test)]
pub(crate) fn noise(image: &RgbaImage, seed: u64) -> RgbaImage {
    let mut out = image.clone();
    for (i, pixel) in out.pixels_mut().enumerate() {
        pixel.0 = grained(pixel.0, seed, i as u64);
    }
    out
}

/// `pixel` with the grain of pixel `index` (row by row) from `seed`.
fn grained(mut pixel: [u8; 4], seed: u64, index: u64) -> [u8; 4] {
    let offset = grain(seed, index);
    for channel in &mut pixel[..3] {
        *channel = (i32::from(*channel) + offset).clamp(0, 255) as u8;
    }
    pixel
}

/// The grain's offset at pixel `index` from `seed`, up to ±90: `fastrand`'s
/// WyRand at its `index + 1`th step, taken into range the way its `i32`
/// does, so the grain is the one a generator run across the layer made
/// before [180] (a run stepped over a value about once in 10⁸ draws to
/// keep the range even; this doesn't). Worked out per pixel, a tile's
/// grain is made with no need for the pixels before it.
fn grain(seed: u64, index: u64) -> i32 {
    const STRENGTH: i32 = 90;
    const STEP: u64 = 0x2d35_8dcc_aa6c_78a5;
    const MIX: u64 = 0x8bb8_4b93_962e_acc9;
    let s = seed.wrapping_add(STEP.wrapping_mul(index.wrapping_add(1)));
    let t = u128::from(s) * u128::from(s ^ MIX);
    let random = ((t as u64) ^ (t >> 64) as u64) as u32;
    let span = (2 * STRENGTH + 1) as u64;
    ((u64::from(random) * span) >> 32) as i32 - STRENGTH
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// [442]: Soften is `brushCore.js`'s `applyMaskOp` for `soften`, in
    /// its concealment (1 − grey): s·a·b + c·(1 − s·a)·(1 − s·a·b), with
    /// what's past the mask's edge (the blur's transparent share)
    /// concealing nothing.
    #[test]
    fn soften_is_brush_core_s_soften_op() {
        // c 0.2, b 0.8, a 1, s 0.5: 0.4 + 0.2 × 0.5 × 0.6 = 0.46 concealed.
        assert_eq!(soften([204; 4], [51, 51, 51, 255], 1.0, 0.5), [138, 138, 138, 255]);
        // The same reached half as deep at full strength.
        assert_eq!(soften([204; 4], [51, 51, 51, 255], 0.5, 1.0), [138, 138, 138, 255]);
        // At full, the mask becomes its blur.
        assert_eq!(soften([0, 0, 0, 255], [100, 100, 100, 255], 1.0, 1.0), [100, 100, 100, 255]);
        // Half the blur past the edge: of the black inside, half conceals.
        assert_eq!(soften([0, 0, 0, 255], [0, 0, 0, 128], 1.0, 1.0), [127, 127, 127, 255]);
        assert_eq!(soften([0, 0, 0, 255], [255, 255, 255, 128], 1.0, 1.0), [255, 255, 255, 255]);
        // Unreached, nothing changes.
        assert_eq!(soften([77, 77, 77, 255], [200, 200, 200, 255], 0.0, 1.0), [77, 77, 77, 255]);
    }

    fn settings(size: f32, strength: f32) -> Settings {
        Settings::plain(size, 0.5, strength, 4.0)
    }

    #[test]
    fn blur_keeps_a_flat_colour_flat_inside() {
        let image = RgbaImage::from_pixel(40, 40, Rgba([120, 60, 30, 255]));
        let blurred = blur(&image, 3.0);
        assert_eq!(*blurred.get_pixel(20, 20), Rgba([120, 60, 30, 255]));
        assert!(blurred.get_pixel(0, 0)[3] < 255, "the edge fades into what's beyond it");
    }

    #[test]
    fn blur_spreads_a_point() {
        let mut image = RgbaImage::from_pixel(21, 21, Rgba([0, 0, 0, 255]));
        image.put_pixel(10, 10, Rgba([255, 255, 255, 255]));
        let blurred = blur(&image, 2.0);
        assert!(blurred.get_pixel(10, 10)[0] < 255);
        assert!(blurred.get_pixel(12, 10)[0] > 0);
        assert_eq!(blurred.get_pixel(20, 10)[0], 0);
    }

    /// `unpremultiply` as it was before [180], rounding through `round`.
    pub(crate) fn unpremultiply_as_it_was(pixel: [f32; 4]) -> Rgba<u8> {
        let alpha = pixel[3].clamp(0.0, 255.0);
        if alpha < 0.5 {
            return Rgba([0; 4]);
        }
        let scale = 255.0 / alpha;
        let channel = |value: f32| (value * scale).round().clamp(0.0, 255.0) as u8;
        Rgba([channel(pixel[0]), channel(pixel[1]), channel(pixel[2]), alpha.round() as u8])
    }

    #[test]
    fn bytes_round_as_round_does() {
        for i in -2000..300_000 {
            let value = i as f32 / 1000.0 + 0.000_31;
            assert_eq!(byte(value), value.round().clamp(0.0, 255.0) as u8, "{value}");
        }
        assert_eq!(byte(f32::NAN), 0);
    }

    /// The blur as it was before [62], on one thread, column by column.
    fn blur_on_one_thread(image: &RgbaImage, sigma: f32) -> RgbaImage {
        let (width, height) = (image.width() as usize, image.height() as usize);
        let mut pixels: Vec<[f32; 4]> = image.pixels().map(|pixel| premultiply(*pixel)).collect();
        let mut line = Vec::new();
        for radius in box_radii(sigma) {
            for y in 0..height {
                line.clear();
                line.extend((0..width).map(|x| pixels[y * width + x]));
                let mut done = vec![[0.0; 4]; width];
                box_line(&line, radius, &mut done);
                for (x, value) in done.into_iter().enumerate() {
                    pixels[y * width + x] = value;
                }
            }
            for x in 0..width {
                line.clear();
                line.extend((0..height).map(|y| pixels[y * width + x]));
                let mut done = vec![[0.0; 4]; height];
                box_line(&line, radius, &mut done);
                for (y, value) in done.into_iter().enumerate() {
                    pixels[y * width + x] = value;
                }
            }
        }
        let mut blurred = RgbaImage::new(image.width(), image.height());
        for (pixel, value) in blurred.pixels_mut().zip(pixels) {
            *pixel = unpremultiply_as_it_was(value);
        }
        blurred
    }

    /// Split into bands, the blur is the one it was, to rounding: the sums
    /// down a column start at each band, not at the top.
    #[test]
    fn the_banded_blur_is_the_blur_it_was() {
        let mut rng = fastrand::Rng::with_seed(62);
        let image = RgbaImage::from_fn(97, 413, |_, _| Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
        for sigma in [1.0, 6.0, 20.0] {
            let (banded, one) = (blur(&image, sigma), blur_on_one_thread(&image, sigma));
            let most = banded.as_raw().iter().zip(one.as_raw()).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(most <= Some(1), "sigma {sigma}: off by {most:?}");
        }
        let tiny = RgbaImage::from_pixel(1, 3, Rgba([9, 9, 9, 255]));
        assert_eq!(blur(&tiny, 4.0), blur_on_one_thread(&tiny, 4.0));
    }

    /// The stroke as it was before [180]: the whole layer copied and its
    /// effect made at the press, a full-size mask, one thread, the
    /// falloff worked out per pixel.
    struct Whole {
        before: RgbaImage,
        target: Option<RgbaImage>,
        effect: Effect,
        mask: Vec<f32>,
        settings: Settings,
        trail: Trail,
    }

    impl Whole {
        fn begin(
            layer: &RgbaImage,
            effect: Effect,
            settings: Settings,
            grain: impl Fn(&RgbaImage, u64) -> RgbaImage,
        ) -> Whole {
            let target = match effect {
                Effect::Blur(radius) => Some(blur_on_one_thread(layer, radius)),
                Effect::Noise { seed, .. } => Some(grain(layer, seed)),
                // Soften has a test of its own (`soften_is_brush_core_s_soften_op`).
                Effect::Erase | Effect::Flat(_) | Effect::Soften(_) => None,
            };
            let trail = Trail::new(&settings, 0);
            Whole { before: layer.clone(), target, effect, mask: vec![0.0; layer.len() / 4], settings, trail }
        }

        /// The dabs fall where the stroke's do ([286]): what's compared
        /// is how each is laid.
        fn to(&mut self, layer: &mut RgbaImage, x: f32, y: f32) {
            let dabs = self.trail.to(x, y);
            self.lay(layer, &dabs);
        }

        fn finish(&mut self, layer: &mut RgbaImage) {
            let dabs = self.trail.finish();
            self.lay(layer, &dabs);
        }

        fn lay(&mut self, layer: &mut RgbaImage, dabs: &[Placed]) {
            for &Placed { x: cx, y: cy, .. } in dabs {
                let r = self.settings.size / 2.0;
                let area = Rect::around(cx, cy, r).clip(layer.width(), layer.height());
                for y in area.y0..area.y1 {
                    for x in area.x0..area.x1 {
                        let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
                        let alpha = crate::brush::dab_alpha(d, r, self.settings.softness);
                        if alpha <= 0.0 {
                            continue;
                        }
                        let mask = &mut self.mask[y as usize * layer.width() as usize + x as usize];
                        *mask += alpha * (1.0 - *mask);
                        let k = *mask * self.settings.strength;
                        let (px, py) = (x as u32, y as u32);
                        let before = *self.before.get_pixel(px, py);
                        let (a, b) = match (&self.target, self.effect) {
                            (Some(target), _) => (before, *target.get_pixel(px, py)),
                            (None, Effect::Flat(colour)) => (before, colour),
                            _ => {
                                let mut cleared = before;
                                cleared[3] = (f32::from(before[3]) * (1.0 - k)).round() as u8;
                                layer.put_pixel(px, py, cleared);
                                continue;
                            }
                        };
                        let (a, b) = (premultiply(a), premultiply(b));
                        let laid = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
                        layer.put_pixel(px, py, unpremultiply_as_it_was(laid));
                    }
                }
            }
        }
    }

    /// The grain as a generator run across the layer made it before [180].
    fn grain_run(image: &RgbaImage, seed: u64) -> RgbaImage {
        let mut rng = fastrand::Rng::with_seed(seed);
        let mut grained = image.clone();
        for pixel in grained.pixels_mut() {
            let offset = rng.i32(-90..=90);
            for channel in &mut pixel.0[..3] {
                *channel = (i32::from(*channel) + offset).clamp(0, 255) as u8;
            }
        }
        grained
    }

    /// A painting with soft edges and holes, so alpha varies.
    fn painting(width: u32, height: u32) -> RgbaImage {
        let mut rng = fastrand::Rng::with_seed(180);
        RgbaImage::from_fn(width, height, |x, y| {
            let alpha = if (x / 37 + y / 23) % 5 == 0 { rng.u8(..) } else { 255 };
            Rgba([(x * 3) as u8 ^ rng.u8(..32), (y * 5) as u8, rng.u8(..), alpha])
        })
    }

    /// Tiled, banded and looked up, every brush that reveals lays down what
    /// it did before [180], to within one step a channel.
    #[test]
    fn the_tiled_stroke_is_the_stroke_it_was() {
        let path = [(20.0, 30.0), (60.0, 41.0), (130.0, 90.0), (190.0, 150.0), (150.0, 170.0), (40.0, 120.0)];
        let effects = [
            Effect::Blur(4.0),
            Effect::Blur(15.0),
            Effect::Noise { seed: 7, cell: 1 },
            Effect::Erase,
            Effect::Flat(Rgba([90, 90, 90, 255])),
        ];
        for effect in effects {
            // The last is big enough on a big enough layer that its rows
            // of tiles go to threads.
            let cases = [
                (60.0, 0.5, 0.8, 1),
                (130.0, 0.0, 1.0, 1),
                (9.0, 1.0, 0.6, 1),
                (300.0, 0.3, 0.5, 1),
                (520.0, 0.5, 0.9, 3),
            ];
            for (size, softness, strength, scale) in cases {
                // Round's spacing as it was then, 35% of the radius.
                let settings = Settings { spacing: 0.175, ..Settings::plain(size, softness, strength, 0.0) };
                let mut old = painting(230 * scale, 190 * scale);
                let mut new = old.clone();
                let mut whole = Whole::begin(&old, effect, settings, grain_run);
                let mut tiled = Reveal::begin(&new, effect, settings, None, 0, None);
                for (x, y) in path {
                    let (x, y) = (x * scale as f32, y * scale as f32);
                    whole.to(&mut old, x, y);
                    tiled.to(&mut new, x, y);
                }
                whole.finish(&mut old);
                tiled.finish(&mut new);
                let most = old.as_raw().iter().zip(new.as_raw()).map(|(a, b)| a.abs_diff(*b)).max();
                assert!(most <= Some(1), "size {size}, softness {softness}: off by {most:?}");
                let (covers, original) = tiled.original(&new);
                assert_eq!(original, crate::tiles::crop(&whole.before, covers), "what it kept is the layer as it was");
            }
        }
    }

    #[test]
    fn the_grain_is_the_one_a_run_made() {
        let image = painting(97, 61);
        for seed in [0, 1, 0xdead_beef] {
            assert_eq!(noise(&image, seed), grain_run(&image, seed));
        }
    }

    #[test]
    fn erase_goes_to_transparent_and_doesnt_add_up_in_one_stroke() {
        let mut layer = RgbaImage::from_pixel(20, 20, Rgba([10, 20, 30, 255]));
        let mut stroke = Reveal::begin(&layer, Effect::Erase, settings(10.0, 1.0), None, 0, None);
        stroke.to(&mut layer, 10.5, 10.5);
        assert_eq!(layer.get_pixel(10, 10)[3], 0);
        assert_eq!(layer.get_pixel(0, 0)[3], 255);

        let mut layer = RgbaImage::from_pixel(20, 20, Rgba([10, 20, 30, 255]));
        let mut stroke = Reveal::begin(&layer, Effect::Erase, settings(10.0, 0.5), None, 0, None);
        for x in [10.5, 11.0, 11.5, 10.5] {
            stroke.to(&mut layer, x, 10.5);
        }
        stroke.finish(&mut layer);
        assert_eq!(layer.get_pixel(10, 10)[3], 128, "half strength stays half");
    }

    /// Flow is how much each dab adds ([286]): one dab at half flow goes
    /// half way, dabs piling up go on towards the strength, which caps the
    /// stroke as before.
    #[test]
    fn flow_scales_each_dab() {
        let flowed = |flow: f32, strength: f32, path: &[f32]| {
            let mut layer = RgbaImage::from_pixel(60, 20, Rgba([10, 20, 30, 255]));
            let settings = Settings { softness: 0.0, flow, ..settings(10.0, strength) };
            let mut stroke = Reveal::begin(&layer, Effect::Erase, settings, None, 0, None);
            for &x in path {
                stroke.to(&mut layer, x, 10.5);
            }
            stroke.finish(&mut layer);
            layer.get_pixel(10, 10)[3]
        };
        assert_eq!(flowed(1.0, 1.0, &[10.5]), 0, "full flow, as ever");
        assert_eq!(flowed(0.5, 1.0, &[10.5]), 128, "one dab at half flow erases half");
        assert_eq!(flowed(0.5, 0.5, &[10.5]), 191, "under a half strength, a quarter");
        let piled = flowed(0.5, 1.0, &[10.5, 12.5]);
        assert!(piled < 64, "three dabs over it pile up: {piled}");
        assert_eq!(flowed(0.5, 0.5, &[10.5, 40.5, 10.5]), 128, "but never past the strength");
    }

    /// A 300 px hard Round's edge at the default spacing ([286]): the row
    /// a pixel and a half inside it is erased all along a fast stroke. At
    /// 17.5% of the size, where Round's dabs fell before, the scallops
    /// between them left it standing.
    #[test]
    fn a_large_hard_round_has_no_scallops() {
        let standing = |spacing: f32| {
            let mut layer = RgbaImage::from_pixel(900, 340, Rgba([10, 20, 30, 255]));
            let settings = Settings { softness: 0.0, spacing, ..settings(300.0, 1.0) };
            let mut stroke = Reveal::begin(&layer, Effect::Erase, settings, None, 0, None);
            stroke.to(&mut layer, 200.0, 170.0);
            stroke.to(&mut layer, 700.0, 170.0);
            stroke.finish(&mut layer);
            (250..650).filter(|&x| layer.get_pixel(x, 21)[3] > 0).count()
        };
        assert_eq!(standing(crate::brush::SPACING), 0, "a smooth edge");
        assert!(standing(0.175) > 50, "scalloped, as it was");
    }

    #[test]
    fn noise_is_grey_and_seeded() {
        let image = RgbaImage::from_pixel(8, 8, Rgba([128, 128, 128, 255]));
        let grained = noise(&image, 1);
        assert_eq!(grained, noise(&image, 1));
        assert!(grained.pixels().all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255));
        assert!(grained.pixels().any(|p| p[0] != 128));
    }

    /// `image` as the view shows it at `zoom` (`view`, [178]): its red,
    /// each screen pixel's.
    fn on_screen(image: &RgbaImage, zoom: f32) -> Vec<f32> {
        let size = image.dimensions();
        let sight = crate::view::Sight { origin: (0.0, 0.0), zoom, size };
        let mut view = crate::view::View::new(crate::view::Ground::White);
        let shown = view.show(image, sight).expect("a view");
        shown.image.to_rgb8().expect("rgb").as_slice().iter().map(|p| f32::from(p.r)).collect()
    }

    fn deviation(values: &[f32]) -> f32 {
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len() as f32).sqrt()
    }

    #[test]
    fn grain_is_one_canvas_pixel() {
        // Mid grey, so no offset clips and the grain is all there is.
        let image = RgbaImage::from_pixel(64, 64, Rgba([128, 128, 128, 255]));
        let grained = noise(&image, 3);
        let pairs = grained.pixels().zip(grained.pixels().skip(1)).filter(|(a, b)| a[0] != b[0]).count();
        // Cells would repeat an offset along a row; one per pixel almost never does.
        assert!(pairs > 64 * 64 * 9 / 10, "{pairs} neighbours differ");
    }

    #[test]
    fn grain_survives_the_screen_at_fit() {
        // Mid grey, so no offset clips and the grain is all there is.
        const SIZE: usize = 600;
        let image = RgbaImage::from_pixel(SIZE as u32, SIZE as u32, Rgba([128, 128, 128, 255]));
        let grained = noise(&image, 7);
        let full = deviation(&grained.pixels().map(|p| f32::from(p[0])).collect::<Vec<_>>());
        // The fit zooms of a small window, the opening one and a large one,
        // and a 4096² canvas's fit in Z's window.
        // Each screen pixel averages the 2^L × 2^L canvas pixels of its
        // level (0.5^L of white noise's amplitude), then mixes 2 × 2 of
        // those (about ⅔ more, but none at exactly 50%). Measured: 0.17 at
        // 20%, 0.33 at 38% and 45%, 0.5 at 50%.
        for (scale, keeps) in [(0.2, 0.15), (0.38, 0.3), (0.45, 0.3), (0.5, 0.45)] {
            let ratio = deviation(&on_screen(&grained, scale)) / full;
            assert!(ratio > keeps, "at {scale}× the grain keeps {ratio:.2} of its amplitude");
        }
    }
}
