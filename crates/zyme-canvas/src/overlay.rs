//! Drags as an overlay ([179], #304): a Move, a resize, a turn, a distort
//! or a warp shown at the view's own pixels while it's dragged, flattened
//! at full resolution once, at the release.
//!
//! Before, every frame of a drag flattened the canvas wherever the layer
//! had been and was (a canvas-sized layer: all of it), and a resize, turn,
//! distort or warp first stretched its screen-sized preview back to the
//! layer's full size (`warp::enlarge`) to stand in the layer for that
//! flatten (`core/performance.md`, rule 4). Now, at the press, the layers
//! under the moving ones (the flatten `Piece` holds below them) and the
//! layers over them are sampled once at the view's pixels, and each frame
//! is three pictures that size: what's below, the moving layers drawn
//! straight into the view (their preview, or for a Move their pixels at
//! their new corner), and what's above, composited as a flatten
//! composites (`zyme_format::composite_area`), then laid on white. The
//! document's own flatten isn't touched until the release, which flattens
//! once where the layers were and are, exactly as before.
//!
//! What's above stays live: an adjustment layer over the moving one is an
//! adjustment layer at the view's size, so the preview looks like the
//! result. A blur's radius and a grain's cells are scaled to the view's
//! pixels with it (grain finer than a screen pixel is weakened by as much
//! as averaging it down would). Plain layers in a row (normal blend) are
//! composited into one picture at the press; one in another blend mode
//! stays a layer of its own.
//!
//! The view's pixels are sampled from the pictures averaged down by the
//! whole factor nearest under the zoom (`warp::shrink`, as the previews
//! are), bilinearly and premultiplied; at 100% and past, a canvas-sized
//! picture's pixels are squares, as the view shows them ([178]).

use std::borrow::Cow;
use std::ops::Range;

use image::{GrayImage, Luma, RgbaImage};
use zyme_format::{Area, Blend, Effect, Layer, Mask};

use crate::mask;
use crate::perf;
use crate::rect::Rect;
use crate::view::Sight;
use crate::warp;

/// A preview standing in a layer while its drag runs: the layer resized,
/// turned, distorted or bent at the drag's display scale, with its mask
/// (as `mask::proxy`'s grey) the same way, the canvas rectangle the two
/// stand for, and whether the pixels are through the layer's adjustment
/// already ([162]).
pub(crate) struct Standing {
    pub(crate) image: RgbaImage,
    pub(crate) mask: Option<RgbaImage>,
    pub(crate) rect: Rect,
    pub(crate) adjusted: bool,
}

/// Where an image's pixels lie on the canvas: its top left corner, and
/// how many canvas pixels each of its pixels spans, each way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stand {
    x: f64,
    y: f64,
    kx: f64,
    ky: f64,
}

impl Stand {
    /// An image `size` big stretched over canvas rectangle `rect`.
    pub(crate) fn over(rect: Rect, size: (u32, u32)) -> Stand {
        Stand {
            x: f64::from(rect.x0),
            y: f64::from(rect.y0),
            kx: f64::from(rect.x1 - rect.x0) / f64::from(size.0.max(1)),
            ky: f64::from(rect.y1 - rect.y0) / f64::from(size.1.max(1)),
        }
    }

    /// An image averaged down `factor` times (`warp::shrink`), its corner
    /// at canvas `corner`.
    pub(crate) fn at(corner: (i32, i32), factor: u32) -> Stand {
        let k = f64::from(factor.max(1));
        Stand { x: f64::from(corner.0), y: f64::from(corner.1), kx: k, ky: k }
    }
}

/// What a sample past an image's edge reads: its edge pixel (a picture
/// of the whole canvas), or nothing (a layer).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    Clamp,
    Clear,
}

/// A tap past a `Clear` image's edge.
const OFF: u32 = u32::MAX;

/// Where a view pixel samples along one axis: the image's pixel (`near`)
/// and its neighbour (`far`), and how much of `far` (out of 256).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tap {
    near: u32,
    far: u32,
    weight: u32,
}

impl Tap {
    fn reaches(&self) -> bool {
        self.near != OFF || self.far != OFF
    }
}

/// The taps for the view's pixels `range` along one axis (the canvas's
/// `origin` there, `zoom` view pixels per canvas pixel), for an image
/// `side` pixels long whose first pixel starts at canvas `from` and each
/// spans `k`: the pixel under each centre (`nearest`), else bilinear
/// about it.
fn taps(
    range: Range<i32>,
    (origin, zoom): (f32, f32),
    (from, k): (f64, f64),
    side: u32,
    nearest: bool,
    edge: Edge,
) -> Vec<Tap> {
    let last = f64::from(side) - 1.0;
    let index = |i: f64| match edge {
        Edge::Clamp => i.clamp(0.0, last) as u32,
        Edge::Clear if (0.0..=last).contains(&i) => i as u32,
        Edge::Clear => OFF,
    };
    range
        .map(|p| {
            let canvas = (f64::from(p) + 0.5 - f64::from(origin)) / f64::from(zoom);
            let at = (canvas - from) / k;
            if nearest {
                let near = index(at.floor());
                return Tap { near, far: near, weight: 0 };
            }
            let u = at - 0.5;
            let mut i = u.floor();
            let mut weight = ((u - i) * 256.0).round() as u32;
            if weight >= 256 {
                (i, weight) = (i + 1.0, 0);
            }
            Tap { near: index(i), far: index(i + 1.0), weight }
        })
        .collect()
}

/// `image` (straight alpha), lying on the canvas as `stand` has it,
/// sampled into `out` (the view's pixels `covers`, straight alpha) as
/// `sight` sees it. Only the view's pixels it reaches are written.
pub(crate) fn place(image: &RgbaImage, stand: Stand, sight: Sight, covers: Rect, edge: Edge, out: &mut RgbaImage) {
    let (sw, sh) = image.dimensions();
    if sw == 0 || sh == 0 || covers.is_empty() || sight.zoom <= 0.0 {
        return;
    }
    let nearest = sight.zoom >= 1.0 && stand.kx == 1.0 && stand.ky == 1.0;
    let columns = taps(covers.x0..covers.x1, (sight.origin.0, sight.zoom), (stand.x, stand.kx), sw, nearest, edge);
    let rows = taps(covers.y0..covers.y1, (sight.origin.1, sight.zoom), (stand.y, stand.ky), sh, nearest, edge);
    let reach = |taps: &[Tap]| {
        let first = taps.iter().position(Tap::reaches)?;
        let last = taps.iter().rposition(Tap::reaches)?;
        Some(first..last + 1)
    };
    let (Some(across), Some(down)) = (reach(&columns), reach(&rows)) else { return };
    let width = out.width() as usize;
    let stride = width * 4;
    let source = image.as_raw().as_chunks::<4>().0;
    let sw = sw as usize;
    let band = &mut out.as_mut()[down.start * stride..down.end * stride];
    warp::in_bands(band, width as u32, down.start as u32, |first, band| {
        for (y, row) in (first as usize..).zip(band.chunks_exact_mut(stride)) {
            let tap = rows[y];
            let pixels = &mut row.as_chunks_mut::<4>().0[across.clone()];
            for (pixel, column) in pixels.iter_mut().zip(&columns[across.clone()]) {
                *pixel = sample(source, sw, tap, *column);
            }
        }
    });
}

/// One view pixel from `source` (`width` pixels a row) at `row` and
/// `column`: the pixel itself, or the four around it mixed premultiplied.
fn sample(source: &[[u8; 4]], width: usize, row: Tap, column: Tap) -> [u8; 4] {
    if row.weight == 0 && column.weight == 0 {
        if row.near == OFF || column.near == OFF {
            return [0; 4];
        }
        return source[row.near as usize * width + column.near as usize];
    }
    let mut sum = [0u64; 4];
    for (y, wy) in [(row.near, 256 - row.weight), (row.far, row.weight)] {
        if y == OFF || wy == 0 {
            continue;
        }
        for (x, wx) in [(column.near, 256 - column.weight), (column.far, column.weight)] {
            if x == OFF || wx == 0 {
                continue;
            }
            let pixel = source[y as usize * width + x as usize];
            let weight = u64::from(pixel[3]) * u64::from(wy * wx);
            sum[3] += weight;
            for c in 0..3 {
                sum[c] += u64::from(pixel[c]) * weight;
            }
        }
    }
    if sum[3] == 0 {
        return [0; 4];
    }
    let colour = |c: u64| ((c + sum[3] / 2) / sum[3]) as u8;
    [colour(sum[0]), colour(sum[1]), colour(sum[2]), ((sum[3] + 32_768) >> 16) as u8]
}

/// The whole factor the pictures are averaged down by at `zoom` (view
/// pixels per canvas pixel): `warp::shrink`'s, at the zoom (at most 1).
fn factor(zoom: f32) -> u32 {
    (1.0 / zoom.clamp(1e-3, 1.0)).floor().max(1.0) as u32
}

/// `layer`'s pixels as they show (through its adjustment and mask),
/// averaged down for `zoom`, and by how much; `None` when they're the
/// layer's own pixels as they are, to be read from it.
fn picture(layer: &Layer, zoom: f32) -> Option<(RgbaImage, u32)> {
    let shown = layer.shown();
    match warp::shrink(&shown, zoom.min(1.0)) {
        Some(small) => Some((small, factor(zoom))),
        None => match shown {
            Cow::Owned(pixels) => Some((pixels, 1)),
            Cow::Borrowed(_) => None,
        },
    }
}

/// `layer`'s pixels through its mask but not its looks (adjust and
/// filter), averaged down for `zoom`, as `picture`: for a drag of the
/// looks themselves (`Overlay::live`), which go on at the view's size.
fn bare_picture(layer: &Layer, zoom: f32) -> Option<(RgbaImage, u32)> {
    let masked = layer.masked();
    match warp::shrink(&masked, zoom.min(1.0)) {
        Some(small) => Some((small, factor(zoom))),
        None => match masked {
            Cow::Owned(pixels) => Some((pixels, 1)),
            Cow::Borrowed(_) => None,
        },
    }
}

/// `layer` drawn into `out` (the view's pixels `covers`) from its
/// `picture`, its corner at `corner`.
fn draw(
    layer: &Layer,
    picture: Option<&(RgbaImage, u32)>,
    corner: (i32, i32),
    sight: Sight,
    covers: Rect,
    out: &mut RgbaImage,
) {
    match picture {
        Some((pixels, factor)) => place(pixels, Stand::at(corner, *factor), sight, covers, Edge::Clear, out),
        None => place(&layer.shown(), Stand::at(corner, 1), sight, covers, Edge::Clear, out),
    }
}

/// The overlay can show a drag of `moving` (from `lowest` up) in
/// `layers`: none of the layers from there up is transformed the old way
/// ([123], mapped at the flatten), and none of the moving ones is an
/// adjustment layer.
pub(crate) fn fits(layers: &[Layer], lowest: usize, moving: &[usize]) -> bool {
    let over = layers.get(lowest..).unwrap_or_default();
    !moving.is_empty()
        && over.iter().all(|layer| layer.props.transform.is_identity())
        && moving.iter().all(|&index| layers.get(index).is_some_and(|layer| !layer.is_adjustment()))
}

/// A layer the drag moves: its index in the document and its place in
/// the overlay's stack, its pixels averaged down (`picture`, made once),
/// and its preview, if its drag shows one.
struct Mover {
    index: usize,
    slot: usize,
    picture: Option<Option<(RgbaImage, u32)>>,
    standing: Option<Standing>,
}

/// A drag at the view's pixels: what's below the moving layers, and from
/// them up, a stack of layers the view's size (the moving ones drawn
/// again each frame), composited into `frame`.
pub(crate) struct Overlay {
    /// What it was made for: another sight makes it again.
    pub(crate) sight: Sight,
    covers: Rect,
    below: RgbaImage,
    stack: Vec<Layer>,
    movers: Vec<Mover>,
    frame: RgbaImage,
    scratch: RgbaImage,
    /// Something moved since the last frame.
    pub(crate) due: bool,
    /// The moving layers' looks (adjust and filter) are what's dragged
    /// ([452]): they're drawn from their masked pixels and their looks put
    /// on at the view's size each frame.
    live: bool,
}

impl Overlay {
    /// The overlay of a drag of `moving` in `layers` (`fits` it), from
    /// `lowest` up, as `sight` sees a canvas `canvas` in size; `below` is
    /// the flatten of the layers under `lowest`. `eager` makes the moving
    /// layers' pictures now (a Move, which shows them); otherwise they're
    /// made only if a frame needs them before a preview stands in.
    pub(crate) fn new(
        layers: &[Layer],
        (lowest, moving): (usize, &[usize]),
        below: &RgbaImage,
        canvas: (u32, u32),
        sight: Sight,
        eager: bool,
    ) -> Overlay {
        let covers = sight.covers(canvas);
        let (width, height) = ((covers.x1 - covers.x0) as u32, (covers.y1 - covers.y0) as u32);
        let blank = || RgbaImage::new(width, height);
        let all = Area { x: 0, y: 0, width, height };
        let zoom = sight.zoom;
        let mut view_below = blank();
        if lowest > 0 {
            let small = warp::shrink(below, zoom.min(1.0));
            let (pixels, factor) = small.as_ref().map_or((below, 1), |small| (small, factor(zoom)));
            place(pixels, Stand::at((0, 0), factor), sight, covers, Edge::Clamp, &mut view_below);
        }
        let mut stack = Vec::new();
        let mut movers = Vec::new();
        let mut run: Option<Layer> = None;
        let mut scratch = blank();
        for (index, layer) in layers.iter().enumerate().skip(lowest) {
            if moving.contains(&index) {
                stack.extend(run.take());
                let picture = eager.then(|| picture(layer, zoom));
                movers.push(Mover { index, slot: stack.len(), picture, standing: None });
                stack.push(Layer::new(String::new(), blank()));
                continue;
            }
            if !layer.props.visible || layer.props.opacity <= 0.0 {
                continue;
            }
            if let Some(effect) = layer.effect {
                let Some(mask) = layer.mask.as_ref().filter(|_| !effect.is_none()) else { continue };
                stack.extend(run.take());
                stack.push(adjustment(layer, effect, mask, sight, covers, &mut scratch));
                continue;
            }
            let mut pixels = blank();
            let corner = (layer.props.x, layer.props.y);
            draw(layer, picture(layer, zoom).as_ref(), corner, sight, covers, &mut pixels);
            let mut view = Layer::new(String::new(), pixels);
            (view.props.blend, view.props.opacity) = (layer.props.blend, layer.props.opacity);
            if layer.props.blend == Blend::Normal {
                // Plain layers in a row, as one picture.
                let into = run.get_or_insert_with(|| Layer::new(String::new(), blank()));
                let mut onto = std::mem::take(into.pixels_mut());
                zyme_format::composite_area(std::slice::from_ref(&view), &mut onto, all);
                into.set_pixels(onto);
            } else {
                stack.extend(run.take());
                stack.push(view);
            }
        }
        stack.extend(run.take());
        Overlay { sight, covers, below: view_below, stack, movers, frame: blank(), scratch, due: false, live: false }
    }

    /// The same overlay made again for another sight (`new`), keeping the
    /// previews standing in this one's layers.
    pub(crate) fn carry(&mut self, from: Overlay) {
        for (mover, old) in self.movers.iter_mut().zip(from.movers) {
            if mover.index == old.index {
                mover.standing = old.standing;
            }
        }
    }

    /// The moving layers' looks are what's dragged (the field's doc):
    /// their pictures are made again, without them.
    pub(crate) fn live(&mut self) {
        self.live = true;
        for mover in &mut self.movers {
            mover.picture = None;
        }
        self.due = true;
    }

    /// Its looks are what's dragged.
    pub(crate) fn is_live(&self) -> bool {
        self.live
    }

    /// The view's pixels it shows.
    pub(crate) fn covers(&self) -> Rect {
        self.covers
    }

    /// The layers this drag moves.
    pub(crate) fn moving(&self) -> Vec<usize> {
        self.movers.iter().map(|mover| mover.index).collect()
    }

    /// Where layer `index`'s preview stands, if one does: where the layer
    /// is shown to be while its drag runs.
    pub(crate) fn standing(&self, index: usize) -> Option<Rect> {
        let mover = self.movers.iter().find(|mover| mover.index == index)?;
        mover.standing.as_ref().map(|standing| standing.rect)
    }

    /// Layer `index`'s preview, and whether it's through the layer's
    /// adjustment already, if one stands in it.
    #[cfg(test)]
    pub(crate) fn preview(&self, index: usize) -> Option<(&RgbaImage, bool)> {
        let mover = self.movers.iter().find(|mover| mover.index == index)?;
        mover.standing.as_ref().map(|standing| (&standing.image, standing.adjusted))
    }

    /// `standing` stands in layer `index` from the next frame on.
    pub(crate) fn stand(&mut self, index: usize, standing: Standing) {
        if let Some(mover) = self.movers.iter_mut().find(|mover| mover.index == index) {
            mover.standing = Some(standing);
            self.due = true;
        }
    }

    /// The frame: the moving layers (of `layers`, the document's) drawn
    /// where they are now, over what's below and under what's above.
    pub(crate) fn compose(&mut self, layers: &[Layer]) -> &RgbaImage {
        self.due = false;
        let started = perf::start();
        let (sight, covers) = (self.sight, self.covers);
        for mover in &mut self.movers {
            let Some(layer) = layers.get(mover.index) else { continue };
            let Some(view) = self.stack.get_mut(mover.slot) else { continue };
            let mut pixels = std::mem::take(view.pixels_mut());
            pixels.fill(0);
            let mut looks = (zyme_format::Adjust::default(), zyme_format::Filter::NONE);
            match &mover.standing {
                Some(standing) => {
                    let stand = Stand::over(standing.rect, standing.image.dimensions());
                    place(&standing.image, stand, sight, covers, Edge::Clear, &mut pixels);
                    if let Some(mask) = &standing.mask {
                        self.scratch.fill(0);
                        place(mask, stand, sight, covers, Edge::Clear, &mut self.scratch);
                        hide(&mut pixels, &self.scratch);
                    }
                    if !standing.adjusted {
                        looks = layer.props.looks();
                    }
                }
                None if self.live => {
                    let picture = mover.picture.get_or_insert_with(|| bare_picture(layer, sight.zoom));
                    let corner = (layer.props.x, layer.props.y);
                    match picture {
                        Some((image, factor)) => {
                            place(image, Stand::at(corner, *factor), sight, covers, Edge::Clear, &mut pixels);
                        }
                        None => place(&layer.masked(), Stand::at(corner, 1), sight, covers, Edge::Clear, &mut pixels),
                    }
                    looks = layer.props.looks();
                }
                None => {
                    let picture = mover.picture.get_or_insert_with(|| picture(layer, sight.zoom));
                    draw(layer, picture.as_ref(), (layer.props.x, layer.props.y), sight, covers, &mut pixels);
                }
            }
            view.set_pixels(pixels);
            (view.props.adjust, view.props.filter) = looks;
            (view.props.blend, view.props.opacity, view.props.visible) =
                (layer.props.blend, layer.props.opacity, layer.props.visible);
        }
        perf::add(perf::Phase::Preview, started);
        let started = perf::start();
        self.frame.copy_from_slice(&self.below);
        let (width, height) = self.frame.dimensions();
        zyme_format::composite_area(&self.stack, &mut self.frame, Area { x: 0, y: 0, width, height });
        perf::add(perf::Phase::Flatten, started);
        &self.frame
    }
}

/// `pixels`' alpha times the mask in `mask` (its stand-in's grey, as it
/// was sampled: nothing where it's clear, as `mask::read_back` reads it).
fn hide(pixels: &mut RgbaImage, mask: &RgbaImage) {
    for (pixel, grey) in pixels.pixels_mut().zip(mask.pixels()) {
        let value = ((u32::from(grey[0]) * u32::from(grey[3]) + 127) / 255) as u8;
        pixel[3] = zyme_format::mask_alpha(pixel[3], value);
    }
}

/// Adjustment layer `layer` (its `effect` and `mask`) at the view's
/// pixels: a blur's radius and a grain's cells in view pixels, and its
/// mask sampled as its pixels are (`scratch` the view's size, to sample
/// into).
fn adjustment(
    layer: &Layer,
    effect: Effect,
    mask: &Mask,
    sight: Sight,
    covers: Rect,
    scratch: &mut RgbaImage,
) -> Layer {
    let zoom = sight.zoom;
    let effect = match effect {
        Effect::Blur { radius } => Effect::Blur { radius: radius * zoom },
        Effect::Noise { amount, size, seed } => {
            let cells = size as f32 * zoom;
            if cells >= 1.0 {
                Effect::Noise { amount, size: cells.round() as u32, seed }
            } else {
                Effect::Noise { amount: amount * cells, size: 1, seed }
            }
        }
        other => other,
    };
    let mut view = Layer::adjustment(String::new(), effect, 0, 0);
    (view.props.blend, view.props.opacity) = (layer.props.blend, layer.props.opacity);
    let (width, height) = scratch.dimensions();
    view.mask = Some(if mask.enabled {
        let proxy = mask::proxy(mask.pixels());
        let small = warp::shrink(&proxy, zoom.min(1.0));
        let (pixels, factor) = small.as_ref().map_or((&proxy, 1), |small| (small, factor(zoom)));
        let corner = (layer.props.x + mask.x, layer.props.y + mask.y);
        scratch.fill(0);
        place(pixels, Stand::at(corner, factor), sight, covers, Edge::Clear, scratch);
        // Its default past its pixels.
        let outside = u32::from(mask.default);
        let grey = GrayImage::from_fn(width, height, |x, y| {
            let [value, _, _, alpha] = scratch.get_pixel(x, y).0;
            let (value, alpha) = (u32::from(value), u32::from(alpha));
            Luma([((value * alpha + outside * (255 - alpha) + 127) / 255) as u8])
        });
        Mask::new(0, 0, grey, mask.default)
    } else {
        let mut off = Mask::new(0, 0, GrayImage::new(1, 1), u8::MAX);
        off.enabled = false;
        off
    });
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sight(zoom: f32, origin: (f32, f32), size: (u32, u32)) -> Sight {
        Sight { origin, zoom, size }
    }

    /// At 1:1 a placed image is its own pixels, where it stands, and
    /// nothing elsewhere.
    #[test]
    fn at_one_to_one_it_is_the_image() {
        let image = RgbaImage::from_fn(5, 4, |x, y| image::Rgba([x as u8 * 40, y as u8 * 50, 7, 200]));
        let view = sight(1.0, (0.0, 0.0), (12, 10));
        let covers = view.covers((12, 10));
        let mut out = RgbaImage::new(12, 10);
        place(&image, Stand::at((3, 2), 1), view, covers, Edge::Clear, &mut out);
        assert_eq!(out.get_pixel(3, 2), image.get_pixel(0, 0));
        assert_eq!(out.get_pixel(7, 5), image.get_pixel(4, 3));
        assert_eq!(out.get_pixel(8, 5).0, [0; 4]);
        assert_eq!(out.get_pixel(2, 2).0, [0; 4]);
    }

    /// Averaged down and sampled again, a flat colour stays that colour,
    /// and a clear surround doesn't darken it (premultiplied).
    #[test]
    fn a_flat_colour_stays_flat() {
        let image = RgbaImage::from_pixel(64, 64, image::Rgba([200, 100, 50, 255]));
        let view = sight(0.3, (5.0, 5.0), (40, 40));
        let covers = view.covers((100, 100));
        let mut out = RgbaImage::new((covers.x1 - covers.x0) as u32, (covers.y1 - covers.y0) as u32);
        let small = warp::shrink(&image, 0.3).expect("averaged down");
        place(&small, Stand::at((10, 10), factor(0.3)), view, covers, Edge::Clear, &mut out);
        let inside = out.get_pixel(10, 10).0;
        assert_eq!(inside, [200, 100, 50, 255]);
        let edge = out.pixels().find(|p| p[3] > 0 && p[3] < 255).expect("a soft edge");
        assert_eq!(&edge.0[..3], &[200, 100, 50]);
    }

    #[test]
    fn the_factor_is_shrinks() {
        assert_eq!([factor(2.0), factor(1.0), factor(0.6), factor(0.5), factor(0.22)], [1, 1, 1, 2, 4]);
    }
}
