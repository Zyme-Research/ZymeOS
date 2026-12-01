//! Fracture (Zyme Draw's `fracture.jsx` on `fractureField.js`, #576): the
//! whole piece breaks into a jittered grid of rectangular tiles, each
//! sliding as a rigid block, an all-over displacement you then compose by
//! carving it back with the mask brush. Seed the distribution, size the
//! chunks, then erase the fracture wherever the piece should stay whole.
//!
//! The field is `computeFracture`'s, ported to the bit (`fracture`): full
//! span horizontal seams split the height into bands, each band split into
//! its own columns, so vertical seams offset band to band (a brick break,
//! not a checkerboard); every seam is nudged by up to ±35% of the base
//! spacing, so they stay in order with no sort, and every tile slides by
//! one offset at a random angle, at most 60% of its shorter side, so
//! bigger tiles slide farther. Every output pixel belongs to a tile and
//! reads the piece from where its tile came, clamped at the edge, so the
//! field has no holes. The stream is `mulberry32` on the seed, the seams
//! and offsets kept in single precision as the JS's `Float32Array`s keep
//! them. It works the piece at its own 2400 × 3000.
//!
//! The fractured piece is a layer over the piece with a white mask at the
//! influence's opacity, Zyme Draw's full-canvas overlay, and the mask
//! brush is in hand for the whole round with no Arrange
//! (`graft::MaskModes::brushing`, `reveal::Brush::sliders` at 60 px): Erase
//! cuts the untouched piece back through, Restore brings the fracture back.
//! A new seed or scale lays a new field into the layer as it stands,
//! its mask kept, and is no undo step, as Zyme Draw's redraw in place is
//! none: Ctrl+Z still takes back the last stroke. The deck's flatten bakes
//! what remains.

use image::{GrayImage, Luma, RgbaImage};
use zyme_canvas::Kind;
use zyme_canvas::rect::Rect;
use zyme_format::{Layer, Mask};

use super::graft::MaskModes;
use super::reveal::{Brush, MASTER_SCALE};
use super::reverberate::mulberry32;
use super::{Canvas, Card, Control, Ctx, Input, Picture, Reply, reopen, share, take_doc};
use crate::deck::Session;

/// A tile's slide at most, a share of its shorter side.
const DISP_FRACTION: f64 = 0.6;
/// A seam's wander, a share of the base spacing (under 1, so seams stay in
/// order).
const JITTER: f64 = 0.7;

/// The Seed slider's top, Scale's range in Zyme Draw's display pixels
/// (fine gravel to a handful of plates), and the opening: Scale 600,
/// Influence 100%, the brush 60 px at full strength.
const SEED_MAX: u32 = 99;
const SCALES: (f32, f32) = (20.0, 600.0);
const SCALE: u32 = 600;
const SIZE: f32 = 60.0;

/// What the sliders say on hover, Zyme Draw's `title`s.
pub const SEED_TIP: &str = "Re-roll the distribution of chunks";
pub const SCALE_TIP: &str = "How big the chunks are — bigger chunks slide farther";
pub const INFLUENCE_TIP: &str = "How strongly the fractured layer sits over the piece";

/// JS's `Math.round` of a positive share.
fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// `seams`: `n` cells over `extent`, the n + 1 boundaries, first 0 and
/// last `extent`, each between nudged by up to ±JITTER / 2 of the spacing,
/// kept in single precision.
fn seams(n: usize, extent: u32, rng: &mut impl FnMut() -> f64) -> Vec<f32> {
    let spacing = f64::from(extent) / n as f64;
    let mut b = vec![0.0f32; n + 1];
    b[n] = extent as f32;
    for (i, seam) in b.iter_mut().enumerate().take(n).skip(1) {
        *seam = (i as f64 * spacing + (rng() - 0.5) * JITTER * spacing) as f32;
    }
    b
}

/// Each place along `extent`, the cell of `seams` it falls in.
fn cells(extent: u32, seams: &[f32]) -> Vec<usize> {
    let last = seams.len().saturating_sub(2);
    let mut cell = 0;
    (0..extent)
        .map(|at| {
            while cell < last && f64::from(at) >= f64::from(seams[cell + 1]) {
                cell += 1;
            }
            cell
        })
        .collect()
}

/// A band across the piece: each column's tile, and each tile's slide.
struct Band {
    col_of: Vec<usize>,
    slides: Vec<(f32, f32)>,
}

/// `computeFracture`: the piece broken and slid for `seed` (0 to 99) and
/// `scale` (a tile's size in Zyme Draw's display pixels, ×3 on the
/// master), at the piece's own size.
pub fn fracture(master: &RgbaImage, seed: u32, scale: u32) -> RgbaImage {
    let (w, h) = master.dimensions();
    let cell = (scale * MASTER_SCALE).max(8);
    let mut rng = mulberry32((seed + 1).wrapping_mul(0x9e37_79b1));
    let rows = (round(f64::from(h) / f64::from(cell)) as usize).max(1);
    let row_y = seams(rows, h, &mut rng);
    let row_of = cells(h, &row_y);
    let bands: Vec<Band> = (0..rows)
        .map(|r| {
            let band_h = f64::from(row_y[r + 1]) - f64::from(row_y[r]);
            let cols = (round(f64::from(w) / f64::from(cell)) as usize).max(1);
            let col_x = seams(cols, w, &mut rng);
            let col_of = cells(w, &col_x);
            let slides = (0..cols)
                .map(|c| {
                    let tile_w = f64::from(col_x[c + 1]) - f64::from(col_x[c]);
                    let angle = rng() * std::f64::consts::PI * 2.0;
                    let mag = tile_w.min(band_h) * DISP_FRACTION * rng();
                    ((angle.cos() * mag) as f32, (angle.sin() * mag) as f32)
                })
                .collect();
            Band { col_of, slides }
        })
        .collect();
    let (last_x, last_y) = (i64::from(w) - 1, i64::from(h) - 1);
    RgbaImage::from_fn(w, h, |x, y| {
        let band = &bands[row_of[y as usize]];
        let (dx, dy) = band.slides[band.col_of[x as usize]];
        // The tile slid by (dx, dy): the piece from where it came,
        // truncated as `| 0` does and clamped at the edge.
        let sx = ((f64::from(x) - f64::from(dx)) as i64).clamp(0, last_x);
        let sy = ((f64::from(y) - f64::from(dy)) as i64).clamp(0, last_y);
        *master.get_pixel(sx as u32, sy as u32)
    })
}

pub struct Fracture {
    hint: &'static str,
    modes: MaskModes,
    brush: Brush,
    /// The piece as dealt, which every field is made from.
    source: Option<RgbaImage>,
    seed: u32,
    scale: u32,
    /// Influence, in percent.
    influence: f32,
    /// The fractured layer.
    layer: usize,
}

impl Fracture {
    pub fn new(hint: &'static str) -> Fracture {
        Fracture {
            hint,
            modes: MaskModes::brushing(),
            brush: Brush::new(Kind::Brush),
            source: None,
            seed: 0,
            scale: SCALE,
            influence: 100.0,
            layer: 0,
        }
    }

    /// The field for the seed and scale now laid into the layer as it
    /// stands, its mask kept: no undo step.
    fn refield(&self, canvas: &mut Canvas) {
        let Some(source) = &self.source else { return };
        let field = fracture(source, self.seed, self.scale);
        let Some(layer) = canvas.piece.doc.layers.get_mut(self.layer) else { return };
        layer.set_pixels(field);
        let (width, height) = canvas.piece.size();
        canvas.piece.touch(Rect::sized(0, 0, width, height));
    }
}

impl Card for Fracture {
    /// A random distribution, so no two deals fracture the same way.
    fn randomize(&mut self, dice: &mut fastrand::Rng) {
        self.seed = dice.u32(0..=SEED_MAX);
    }

    /// The piece fractured into a layer over it, its mask white, at full
    /// influence, and the mask brush in hand at Zyme Draw's opening.
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        let canvas = ctx.canvas;
        let mut doc = take_doc(canvas);
        let source = zyme_format::flatten(&doc);
        let (width, height) = source.dimensions();
        (self.scale, self.influence) = (SCALE, 100.0);
        let mut layer = Layer::new("Fracture", fracture(&source, self.seed, self.scale));
        layer.mask = Some(Mask::new(0, 0, GrayImage::from_pixel(width, height, Luma([255])), 0));
        self.source = Some(source);
        self.layer = doc.layers.len();
        doc.layers.push(layer);
        reopen(canvas, doc);
        canvas.piece.choose(self.layer);
        self.brush = Brush::sliders(Kind::Brush, canvas, SIZE, 1.0);
        self.modes.open(canvas);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        let canvas = ctx.canvas;
        if self.brush.update(canvas, input) {
            return Reply::Changed;
        }
        if let Some(reply) = self.modes.update(canvas, input) {
            return reply;
        }
        match input {
            // Seed and Scale show their value as they move; the field is
            // made again where the slider lands, as Zyme Draw's debounce
            // makes it once the drag rests.
            Input::Slide { key: "seed", value } => self.seed = value.round().clamp(0.0, SEED_MAX as f32) as u32,
            Input::Slide { key: "scale", value } => self.scale = value.round().clamp(SCALES.0, SCALES.1) as u32,
            Input::Release { key: "seed" | "scale" } => self.refield(canvas),
            // Influence is live, and no undo step.
            Input::Slide { key: "overlay", value } => {
                self.influence = value.round().clamp(5.0, 100.0);
                let Some(layer) = canvas.piece.doc.layers.get_mut(self.layer) else { return Reply::Nothing };
                layer.props.opacity = share(self.influence);
                let (width, height) = canvas.piece.size();
                canvas.piece.touch(Rect::sized(0, 0, width, height));
            }
            _ => return Reply::Nothing,
        }
        Reply::Changed
    }

    /// The piece as dealt let go; the layer goes with the piece.
    fn commit(&mut self, _ctx: Ctx) {
        self.source = None;
    }

    fn cleanup(&mut self, _ctx: Ctx) {
        self.source = None;
    }

    /// The card's words, Seed, Scale and Influence, then
    /// `MaskBrushControls`: Erase and Restore, and the brush block.
    fn controls(&self, canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let mut rows = vec![
            Control::Hint(self.hint.to_owned()),
            Control::Slider {
                key: "seed",
                label: "Seed",
                value: self.seed as f32,
                min: 0.0,
                max: SEED_MAX as f32,
                unit: "",
            },
            Control::Slider {
                key: "scale",
                label: "Scale",
                value: self.scale as f32,
                min: SCALES.0,
                max: SCALES.1,
                unit: "px",
            },
            Control::Slider {
                key: "overlay",
                label: "Influence",
                value: self.influence,
                min: 5.0,
                max: 100.0,
                unit: "%",
            },
            self.modes.row(),
        ];
        rows.extend(self.brush.rows(canvas));
        rows
    }

    fn tool(&self) -> Option<Kind> {
        Some(self.modes.tool())
    }

    /// The fractured layer is what the mask brush paints.
    fn placed(&self, canvas: &Canvas) -> std::ops::Range<usize> {
        if self.layer < canvas.piece.doc.layers.len() { self.layer..self.layer + 1 } else { 0..0 }
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    /// A master whose every pixel names where it is: red its x, green its
    /// y, so a field says where each pixel came from.
    fn named(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| Rgba([x as u8, y as u8, 7, 255]))
    }

    /// The JS's check of a field, `h = h × 31 + byte` over its bytes.
    fn hash(image: &RgbaImage) -> u32 {
        image.as_raw().iter().fold(0u32, |h, &byte| h.wrapping_mul(31).wrapping_add(u32::from(byte)))
    }

    /// The field is `computeFracture`'s: Node ran a verbatim copy of
    /// `fractureField.js` on the same named masters (40 × 30 at seed 0,
    /// scale 4: three bands of three tiles; 60 × 45 at seed 99, scale 5)
    /// and printed these hashes and where these pixels came from.
    #[test]
    fn the_field_is_fracture_field_s() {
        for (w, h, seed, scale, want, samples) in [
            (40, 30, 0, 4, 1_386_332_700u32, [(0, 0, 0, 2), (39, 29, 39, 29), (17, 11, 12, 12), (20, 15, 15, 16)]),
            (60, 45, 99, 5, 1_279_998_371, [(0, 0, 0, 3), (59, 44, 56, 44), (17, 11, 15, 13), (30, 22, 31, 16)]),
        ] {
            let field = fracture(&named(w, h), seed, scale);
            for (x, y, from_x, from_y) in samples {
                assert_eq!(field.get_pixel(x, y).0, [from_x, from_y, 7, 255], "{w}×{h} ({x}, {y})");
            }
            assert_eq!(hash(&field), want, "{w}×{h}");
        }
    }

    /// Every tile slides as one block: at the default scale the master
    /// breaks into two bands of one tile each, each pixel of a tile read
    /// from one offset.
    #[test]
    fn a_tile_slides_as_one_block() {
        let master = RgbaImage::from_fn(2400, 3000, |x, y| {
            Rgba([(x % 256) as u8, (y % 256) as u8, (x / 256) as u8, (y / 256) as u8])
        });
        let field = fracture(&master, 42, SCALE);
        let from = |x: u32, y: u32| {
            let [r, g, b, a] = field.get_pixel(x, y).0;
            (i64::from(b) * 256 + i64::from(r) - i64::from(x), i64::from(a) * 256 + i64::from(g) - i64::from(y))
        };
        // The first band reaches 975 at least (1500 less its seam's 35%),
        // and no slide is over 900, so neither read is clamped.
        let top = from(1200, 900);
        assert_ne!(top, (0, 0), "it slid");
        assert_eq!(from(1300, 950), top, "the same tile, the same slide");
        assert_ne!(from(1200, 2800), top, "another band, another slide");
    }
}
