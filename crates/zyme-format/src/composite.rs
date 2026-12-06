//! The compositor: flattening a document's layers, or an area of them, and
//! exporting the flatten.

use std::path::Path;

use image::{ImageFormat, Rgb, RgbImage, RgbaImage};

use crate::effect::{self, Effect, Frame};
use crate::transform;
use crate::{BAND_PIXELS, Blend, Document, Error, Layer, Look, MAX_THREADS, UNIT, byte, unit};

/// One pixel under an adjustment layer ([132]): `below` (the composite
/// under it) mixed towards `effect` (that composite through its effect)
/// through the layer's mask value there (`mask`, 0–255), its `opacity`
/// and its `blend`, exactly as a flatten mixes it. For an app that keeps
/// the effect of what's below at hand while the mask is painted ([133]).
pub fn mix_effect(blend: Blend, below: [u8; 4], effect: [u8; 4], mask: u8, opacity: f32) -> [u8; 4] {
    if mask == 0 {
        return below;
    }
    effect::mix(blend, below, effect, UNIT[usize::from(mask)] * opacity.clamp(0.0, 1.0))
}

/// Composites the visible layers bottom to top onto a transparent canvas the
/// document's size, in sRGB with straight alpha, as Photoshop, Krita and GIMP
/// do by default.
pub fn flatten(doc: &Document) -> RgbaImage {
    let mut canvas = RgbaImage::new(doc.width, doc.height);
    flatten_area(doc, &mut canvas, Area { x: 0, y: 0, width: doc.width, height: doc.height });
    canvas
}

/// A rectangle on the canvas, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Flattens only `area` of `doc` into `canvas` (which must be the document's
/// size), leaving the rest of it as it was. An app redraws just what a stroke
/// changed this way, and gets the same pixels as [`flatten`].
pub fn flatten_area(doc: &Document, canvas: &mut RgbaImage, area: Area) {
    paint_area(&doc.layers, canvas, area, true);
}

/// Composites `layers`, bottom to top, onto what `area` of `canvas` already
/// holds, leaving the rest of it as it was. Flattening a stack's lower layers
/// with [`flatten_area`] and compositing the rest onto them with this gives
/// the same pixels as flattening the whole stack, so an app can keep the
/// layers under the one it's working on flat while that one changes.
pub fn composite_area(layers: &[Layer], canvas: &mut RgbaImage, area: Area) {
    paint_area(layers, canvas, area, false);
}

/// [`flatten_area`] (`clear`) or [`composite_area`] of `layers`.
fn paint_area(layers: &[Layer], canvas: &mut RgbaImage, area: Area, clear: bool) {
    let x1 = area.x.saturating_add(area.width).min(canvas.width());
    let y1 = area.y.saturating_add(area.height).min(canvas.height());
    let (x0, y0) = (area.x.min(x1), area.y.min(y1));
    if x0 == x1 || y0 == y1 {
        return;
    }
    let size = canvas.dimensions();
    let rect = [i64::from(x0), i64::from(y0), i64::from(x1), i64::from(y1)];
    // Compositing onto what the canvas holds, a blur below reads the
    // canvas past the area: what it held there before any of this, kept
    // as wide as every blur together can reach.
    let reach: i64 = layers.iter().filter_map(effect_of).map(|(_, effect)| i64::from(effect.margin())).sum();
    let base = (!clear && reach > 0).then(|| {
        let whole = Frame { pixels: canvas.as_raw(), x: 0, y: 0, width: size.0 as usize };
        Scratch::copy(&whole, grow(rect, reach, size))
    });
    let width = size.0 as usize;
    let mut view = View { pixels: canvas.as_mut(), x: 0, y: 0, width };
    paint(layers, &mut view, rect, clear, base.as_ref(), size);
}

/// Part of the canvas being painted: whole rows `width` pixels wide, the
/// first pixel at canvas (`x`, `y`).
struct View<'a> {
    pixels: &'a mut [u8],
    x: i64,
    y: i64,
    width: usize,
}

impl View<'_> {
    fn frame(&self) -> Frame<'_> {
        Frame { pixels: self.pixels, x: self.x, y: self.y, width: self.width }
    }
}

/// A rectangle of canvas pixels of its own, `[x0, y0, x1, y1]`: the
/// composite below a blur, as wide as the blur reaches.
struct Scratch {
    pixels: Vec<u8>,
    rect: [i64; 4],
}

impl Scratch {
    /// Clear, `rect` in size.
    fn clear(rect: [i64; 4]) -> Scratch {
        Scratch { pixels: vec![0; ((rect[2] - rect[0]) * (rect[3] - rect[1])) as usize * 4], rect }
    }

    /// `rect` of `from`, which covers it.
    fn copy(from: &Frame, rect: [i64; 4]) -> Scratch {
        let mut pixels = Vec::with_capacity(((rect[2] - rect[0]) * (rect[3] - rect[1])) as usize * 4);
        for y in rect[1]..rect[3] {
            let start = ((y - from.y) as usize * from.width + (rect[0] - from.x) as usize) * 4;
            pixels.extend_from_slice(&from.pixels[start..start + (rect[2] - rect[0]) as usize * 4]);
        }
        Scratch { pixels, rect }
    }

    fn view(&mut self) -> View<'_> {
        View {
            pixels: &mut self.pixels,
            x: self.rect[0],
            y: self.rect[1],
            width: (self.rect[2] - self.rect[0]) as usize,
        }
    }
}

/// `rect` grown by `by` all round, within a canvas `size`.
fn grow(rect: [i64; 4], by: i64, size: (u32, u32)) -> [i64; 4] {
    [
        (rect[0] - by).max(0),
        (rect[1] - by).max(0),
        (rect[2] + by).min(i64::from(size.0)),
        (rect[3] + by).min(i64::from(size.1)),
    ]
}

/// A layer's effect, if it's an adjustment layer that changes anything:
/// shown, its effect not nothing, with a mask (none is all black).
fn effect_of(layer: &Layer) -> Option<(&Layer, Effect)> {
    let effect = layer.effect?;
    (layer.props.visible && layer.props.opacity > 0.0 && layer.mask.is_some() && !effect.is_none())
        .then_some((layer, effect))
}

/// Clears (`clear`) and paints `layers` over `rect` of `view`, which
/// covers it. At the topmost adjustment layer the layers below it are
/// painted first (for a blur, into a scratch as wide as it reaches, from
/// `base` when compositing), the effect is taken of them and mixed in, and
/// the layers above go on top.
fn paint(layers: &[Layer], view: &mut View, rect: [i64; 4], clear: bool, base: Option<&Scratch>, size: (u32, u32)) {
    let Some(top) = layers.iter().rposition(|layer| effect_of(layer).is_some()) else {
        paint_plain(layers, view, rect, clear);
        return;
    };
    let Some((layer, effect)) = effect_of(&layers[top]) else { return };
    let reach = i64::from(effect.margin());
    let effected = if reach == 0 {
        paint(&layers[..top], view, rect, clear, base, size);
        effect.apply(&view.frame(), rect, size)
    } else {
        let grown = grow(rect, reach, size);
        let mut below = match base {
            Some(base) => {
                let from = Frame {
                    pixels: &base.pixels,
                    x: base.rect[0],
                    y: base.rect[1],
                    width: (base.rect[2] - base.rect[0]) as usize,
                };
                Scratch::copy(&from, grown)
            }
            None => Scratch::clear(grown),
        };
        paint(&layers[..top], &mut below.view(), grown, clear, base, size);
        let below = below.view();
        let effected = effect.apply(&below.frame(), rect, size);
        let span = (rect[2] - rect[0]) as usize * 4;
        for y in rect[1]..rect[3] {
            let from = ((y - below.y) as usize * below.width + (rect[0] - below.x) as usize) * 4;
            let onto = ((y - view.y) as usize * view.width + (rect[0] - view.x) as usize) * 4;
            view.pixels[onto..onto + span].copy_from_slice(&below.pixels[from..from + span]);
        }
        effected
    };
    // Mixed in through the mask (in the canvas's pixels, less the layer's
    // offset), opacity and blend.
    let opacity = layer.props.opacity.clamp(0.0, 1.0);
    let mask = layer.mask.as_ref();
    let (dx, dy) = (i64::from(layer.props.x), i64::from(layer.props.y));
    let span = (rect[2] - rect[0]) as usize;
    let stride = view.width * 4;
    let rows = &mut view.pixels[(rect[1] - view.y) as usize * stride..(rect[3] - view.y) as usize * stride];
    let (left, blend) = ((rect[0] - view.x) as usize * 4, layer.props.blend);
    // Bands of rows on threads of their own ([133]), each pixel the same
    // whichever band it falls in.
    effect::in_bands(rows, stride, rect[1], |row, y| {
        let effected = &effected[(y - rect[1]) as usize * span * 4..][..span * 4];
        let below = row[left..left + span * 4].as_chunks_mut::<4>().0;
        for ((pixel, effect), x) in below.iter_mut().zip(effected.as_chunks::<4>().0).zip(rect[0]..) {
            let value = match mask {
                Some(mask) if mask.enabled => mask.at(x - dx, y - dy),
                Some(_) => u8::MAX,
                None => 0,
            };
            if value == 0 {
                continue;
            }
            *pixel = effect::mix(blend, *pixel, *effect, UNIT[usize::from(value)] * opacity);
        }
    });
    paint(&layers[top + 1..], view, rect, false, base, size);
}

/// Clears (`clear`) and composites `layers` of pixels (adjustment layers
/// are skipped) over `rect` of `view`.
fn paint_plain(layers: &[Layer], view: &mut View, rect: [i64; 4], clear: bool) {
    let [x0, y0, x1, y1] = rect;
    let shown: Vec<&Layer> = layers
        .iter()
        .filter(|layer| layer.effect.is_none() && layer.props.visible && layer.props.opacity > 0.0)
        .collect();
    // A transformed layer ([123]) is mapped onto the canvas first, as much
    // of it as reaches the area, through its adjustment and mask; then it
    // composites as any other. None transformed, and nothing is made.
    let warped: Vec<Option<Layer>> = shown
        .iter()
        .filter(|layer| !layer.props.transform.is_identity())
        .map(|layer| transform::warped(layer, rect))
        .collect();
    let mut warped_layers = warped.iter();
    let layers: Vec<_> = shown
        .into_iter()
        .filter_map(
            |layer| {
                if layer.props.transform.is_identity() { Some(layer) } else { warped_layers.next()?.as_ref() }
            },
        )
        .map(|layer| (layer, Paint::new(layer)))
        .collect();
    let stride = view.width * 4;
    let columns = (x0, x1);
    let left = view.x;
    let rows = &mut view.pixels[(y0 - view.y) as usize * stride..(y1 - view.y) as usize * stride];
    // Rows don't depend on each other, so bands of them flatten on their own
    // threads. Each band is big enough to be worth a thread; a small area
    // (a brush dab, a thumbnail) is one band, drawn here.
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(MAX_THREADS));
    let band =
        ((y1 - y0) as u32).div_ceil(threads as u32).max(BAND_PIXELS.div_ceil((x1 - x0) as u32)) as usize * stride;
    if rows.len() <= band {
        paint_band(rows, y0, left, stride, columns, &layers, clear);
        return;
    }
    std::thread::scope(|scope| {
        for (i, rows) in rows.chunks_mut(band).enumerate() {
            let top = y0 + (i * band / stride) as i64;
            let layers = &layers;
            scope.spawn(move || paint_band(rows, top, left, stride, columns, layers, clear));
        }
    });
}

/// Clears (`clear`) and composites onto a band of whole rows, `rows`,
/// whose first row is canvas row `top` and first column canvas column
/// `left`, within `columns` (x0, x1).
fn paint_band(
    rows: &mut [u8],
    top: i64,
    left: i64,
    stride: usize,
    columns: (i64, i64),
    layers: &[(&Layer, Paint)],
    clear: bool,
) {
    if clear {
        let span = (columns.0 - left) as usize * 4..(columns.1 - left) as usize * 4;
        for row in rows.chunks_exact_mut(stride) {
            row[span.clone()].fill(0);
        }
    }
    let clip = (columns.0, top, columns.1, top + (rows.len() / stride) as i64);
    for (layer, paint) in layers {
        composite(rows, left, stride, layer, paint, clip);
    }
}

/// Flattens `doc` into a PNG or JPEG, chosen by `path`'s extension. JPEG has
/// no alpha, so it's flattened onto white, the paper. Guides ([482]) are
/// left out.
pub fn export(doc: &Document, path: &Path) -> Result<(), Error> {
    let flat = if doc.has_guides() { flatten(&doc.without_guides()) } else { flatten(doc) };
    match ImageFormat::from_path(path)? {
        ImageFormat::Png => flat.save(path)?,
        ImageFormat::Jpeg => onto_white(&flat).save(path)?,
        _ => return Err(Error::Unsupported(path.to_owned())),
    }
    Ok(())
}

/// Composites `layer` onto `rows` (whole rows, `stride` bytes each, the
/// first at canvas row `clip.1`, starting at canvas column `left`) within
/// `clip` (x0, y0, x1, y1), a row
/// slice at a time. The blend mode is matched once here, so each mode gets its
/// own inner loop with the blend function inlined.
pub(crate) fn composite(
    rows: &mut [u8],
    left: i64,
    stride: usize,
    layer: &Layer,
    paint: &Paint,
    clip: (i64, i64, i64, i64),
) {
    let (x, y) = (i64::from(layer.props.x), i64::from(layer.props.y));
    let (width, height) = (i64::from(layer.pixels.width()), i64::from(layer.pixels.height()));
    let columns = x.max(clip.0)..(x + width).min(clip.2);
    let lines = y.max(clip.1)..(y + height).min(clip.3);
    if columns.is_empty() || lines.is_empty() {
        return;
    }
    // Both are inside their images: the ranges are the intersection.
    let onto = (columns.start - left) as usize * 4..(columns.end - left) as usize * 4;
    let from = (columns.start - x) as usize * 4..(columns.end - x) as usize * 4;
    let backdrops =
        rows.chunks_exact_mut(stride).skip((lines.start - clip.1) as usize).take((lines.end - lines.start) as usize);
    // The adjustment's kept pixels, or the adjustment applied here a row at a time, as
    // they're painted ([122]).
    let (pixels, shift) = match layer.kept() {
        Some(kept) => (kept, None),
        None => (&layer.pixels, paint.shift),
    };
    let sources = pixels.chunks_exact(width as usize * 4).skip((lines.start - y) as usize);
    // A mask hides the source's pixels as they're painted, a row at a time.
    let mask = layer.mask.as_ref().filter(|mask| mask.enabled);
    let mut hidden = Vec::new();
    for ((backdrop, source), row) in backdrops.zip(sources).zip(lines.start - y..) {
        let (backdrop, mut source) = (&mut backdrop[onto.clone()], &source[from.clone()]);
        if mask.is_some() || shift.is_some() {
            hidden.clear();
            hidden.extend_from_slice(source);
            if let Some(shift) = shift {
                shift.row(&mut hidden);
            }
            if let Some(mask) = mask {
                mask.hide_row(&mut hidden, columns.start - x, row);
            }
            source = &hidden;
        }
        match paint.mode {
            Blend::Normal => paint.row(backdrop, source, |cb, cs| Blend::Normal.apply(cb, cs)),
            Blend::Multiply => paint.row(backdrop, source, |cb, cs| Blend::Multiply.apply(cb, cs)),
            Blend::Screen => paint.row(backdrop, source, |cb, cs| Blend::Screen.apply(cb, cs)),
            Blend::Darken => paint.row(backdrop, source, |cb, cs| Blend::Darken.apply(cb, cs)),
            Blend::Lighten => paint.row(backdrop, source, |cb, cs| Blend::Lighten.apply(cb, cs)),
        }
    }
}

/// What a layer paints with, worked out once per layer: W3C "source-over with
/// a blend mode", straight alpha in and out, in f32. The shortcuts in
/// [`Paint::row`] give the same bytes as the full sum, not near ones: saved
/// pieces and thumbnails must not shift (the tests check every case).
pub(crate) struct Paint {
    mode: Blend,
    opacity: f32,
    /// A source pixel at full alpha replaces the backdrop: `Normal` at
    /// opacity 1.
    copies: bool,
    /// Onto an empty backdrop the sum reduces to the source's colour over
    /// `alpha_s / alpha_s`, which rounds back to the source's byte as long as
    /// `alpha_s` isn't so small that `alpha_s · cs` loses precision. From an
    /// opacity of 1e-30 up it never is; below that, the full sum runs.
    onto_empty: bool,
    /// `byte(unit(a) · opacity)` for each source alpha `a`.
    alpha: [u8; 256],
    /// The layer's adjustment, if it has one, for a layer that doesn't keep its
    /// adjusted pixels.
    shift: Option<Look>,
}

impl Paint {
    pub(crate) fn new(layer: &Layer) -> Self {
        let opacity = layer.props.opacity.clamp(0.0, 1.0);
        Paint {
            mode: layer.props.blend,
            opacity,
            copies: layer.props.blend == Blend::Normal && opacity == 1.0,
            onto_empty: opacity >= 1e-30,
            alpha: std::array::from_fn(|a| byte(UNIT[a] * opacity)),
            shift: layer.props.look(),
        }
    }

    /// Paints one row of `source` onto the matching row of `backdrop`, both
    /// RGBA bytes, with `mix` the blend function B(backdrop, source).
    #[inline(always)]
    fn row(&self, backdrop: &mut [u8], source: &[u8], mix: impl Fn(f32, f32) -> f32) {
        for (b, s) in backdrop.as_chunks_mut::<4>().0.iter_mut().zip(source.as_chunks::<4>().0) {
            let alpha_s = UNIT[usize::from(s[3])] * self.opacity;
            if alpha_s == 0.0 {
                continue;
            }
            if self.copies && s[3] == u8::MAX {
                *b = *s;
                continue;
            }
            if self.onto_empty && b[3] == 0 {
                b[..3].copy_from_slice(&s[..3]);
                b[3] = self.alpha[usize::from(s[3])];
                continue;
            }
            let alpha_b = UNIT[usize::from(b[3])];
            let alpha_o = alpha_s + alpha_b * (1.0 - alpha_s);
            let (bare, under) = (1.0 - alpha_b, (1.0 - alpha_s) * alpha_b);
            for i in 0..3 {
                let (cs, cb) = (UNIT[usize::from(s[i])], UNIT[usize::from(b[i])]);
                // Where there's no backdrop, the source shows unblended.
                let mixed = bare * cs + alpha_b * mix(cb, cs);
                b[i] = byte((alpha_s * mixed + under * cb) / alpha_o);
            }
            b[3] = byte(alpha_o);
        }
    }
}

fn onto_white(flat: &RgbaImage) -> RgbImage {
    RgbImage::from_fn(flat.width(), flat.height(), |x, y| {
        let pixel = flat.get_pixel(x, y);
        let alpha = unit(pixel[3]);
        Rgb(std::array::from_fn(|i| byte(unit(pixel[i]) * alpha + (1.0 - alpha))))
    })
}
