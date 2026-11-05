//! The Zyme layered format (`core/file-format.md`).
//!
//! A `.zyme` is a directory: a small mutable manifest saying how the layers
//! stack, plus immutable chunks of pixels named by the BLAKE3 hash of their
//! PNG bytes. It's Git's object model applied to pixels.
//!
//! ```text
//! name.zyme/
//! ├── manifest.json   size, layers bottom to top, lineage
//! ├── preview.png     the flatten, written by every save
//! └── chunks/
//!     └── <blake3>.png   8-bit RGBA, sRGB, straight alpha; never overwritten
//!                        (a layer mask's: 8-bit greyscale)
//! ```
//!
//! A layer's pixels are only reachable through [`Layer::pixels_mut`] and
//! [`Layer::set_pixels`], which forget the layer's chunk. That's how saving
//! knows which layers changed: an untouched layer keeps its chunk and costs
//! nothing, a changed one is encoded and hashed into a new chunk. A layer's
//! [`Mask`] keeps its own chunk the same way.
//!
//! An adjustment layer ([132], [`Effect`]) has no pixels: its effect
//! applies to everything below it, through its mask.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, Cursor};
use std::path::{Path, PathBuf};

use std::borrow::Cow;

use image::{ImageFormat, Rgb, RgbImage};
use serde::{Deserialize, Deserializer, Serialize};

pub use effect::Effect;
use effect::Frame;
pub use image::{GrayImage, RgbaImage};
pub use transform::{Affine, Transform};

mod effect;
mod transform;

/// The format version this crate reads and writes.
pub const VERSION: u32 = 1;
/// A bundle's file extension.
pub const EXTENSION: &str = "zyme";

const MANIFEST: &str = "manifest.json";
/// The flattened piece every save writes beside the manifest: 8-bit RGBA
/// PNG, sRGB, straight alpha, for whatever wants a look without decoding
/// layers.
pub const PREVIEW: &str = "preview.png";
const CHUNKS: &str = "chunks";

/// How a layer mixes with what's under it. The separable modes of the W3C
/// Compositing and Blending spec that matter for paper and print.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Blend {
    #[default]
    Normal,
    Multiply,
    Screen,
    Darken,
    Lighten,
}

impl Blend {
    /// The blend function B(backdrop, source) on one channel, 0.0–1.0.
    fn apply(self, cb: f32, cs: f32) -> f32 {
        match self {
            Blend::Normal => cs,
            Blend::Multiply => cb * cs,
            Blend::Screen => cb + cs - cb * cs,
            Blend::Darken => cb.min(cs),
            Blend::Lighten => cb.max(cs),
        }
    }
}

/// A mode this crate doesn't know reads as `normal`, so a file from a newer
/// app still opens.
impl<'de> Deserialize<'de> for Blend {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match String::deserialize(deserializer)?.as_str() {
            "multiply" => Blend::Multiply,
            "screen" => Blend::Screen,
            "darken" => Blend::Darken,
            "lighten" => Blend::Lighten,
            _ => Blend::Normal,
        })
    }
}

/// Everything about a layer except its pixels: the same in memory and on disk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerProps {
    pub name: String,
    /// Offset of the layer's top-left corner on the canvas. Either may be
    /// negative, and a layer may run past the canvas: it's clipped on
    /// flatten, never cropped.
    pub x: i32,
    pub y: i32,
    #[serde(default)]
    pub blend: Blend,
    /// 0.0–1.0.
    #[serde(default = "opaque")]
    pub opacity: f32,
    #[serde(default = "shown")]
    pub visible: bool,
    /// Lineage: what this layer came from, as a free string for now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived_from: Option<String>,
    /// Its hue, saturation and lightness ([122]) and its brightness and
    /// contrast ([131]): `hue`, `saturation`, `lightness`, `brightness`
    /// and `contrast` in the layer's entry, each left out at 0.
    #[serde(flatten)]
    pub adjust: Adjust,
    /// Its scale, turn and flip about its centre ([123]): a `transform`
    /// entry, left out when it changes nothing.
    #[serde(default, skip_serializing_if = "Transform::is_identity")]
    pub transform: Transform,
}

/// A layer's adjustment, live, as opacity is: Photoshop's Hue/Saturation
/// ([122]), then Brightness/Contrast ([131]). A flatten applies it to the
/// layer's pixels before their mask, opacity and blend; all five at 0
/// change nothing, byte for byte. A reader that doesn't know a field skips
/// it and shows the layer without it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Adjust {
    /// Degrees round the colour wheel, −180–180.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub hue: f32,
    /// −100–100: −100 is grey, 100 twice as saturated.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub saturation: f32,
    /// −100–100: −100 is black, 100 white.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lightness: f32,
    /// −100–100: GIMP's brightness, halfway to black or white at the ends.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub brightness: f32,
    /// −100–100: GIMP's contrast, −100 flat mid-grey, 100 a threshold at
    /// the middle.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub contrast: f32,
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

impl Adjust {
    /// All five at 0 (or not numbers): the pixels as they are.
    pub fn is_none(&self) -> bool {
        self.shift().is_none()
    }

    /// Only the hue, saturation and lightness: brightness and contrast at 0.
    pub fn hsl(hue: f32, saturation: f32, lightness: f32) -> Self {
        Adjust { hue, saturation, lightness, ..Adjust::default() }
    }

    /// Each value in its range (hue ±180, the others ±100), one that isn't
    /// a number at 0: what a flatten applies.
    pub fn clamped(&self) -> Self {
        let value = |v: f32, limit: f32| if v.is_finite() { v.clamp(-limit, limit) } else { 0.0 };
        Adjust {
            hue: value(self.hue, 180.0),
            saturation: value(self.saturation, 100.0),
            lightness: value(self.lightness, 100.0),
            brightness: value(self.brightness, 100.0),
            contrast: value(self.contrast, 100.0),
        }
    }

    /// One straight-alpha RGBA pixel through it, its alpha kept.
    pub fn adjust(&self, pixel: [u8; 4]) -> [u8; 4] {
        let mut pixel = pixel;
        if let Some(shift) = self.shift() {
            shift.pixel(&mut pixel);
        }
        pixel
    }

    /// What the pixels go through, clamped to the ranges; `None` when it
    /// changes nothing.
    fn shift(&self) -> Option<Shift> {
        let Adjust { hue, saturation, lightness, brightness, contrast } = self.clamped();
        let any = [hue, saturation, lightness, brightness, contrast].iter().any(|&v| v != 0.0);
        // GIMP's slant, tan((c + 1)·π/4): 0 at −100, 1 at 0, a step at 100.
        let slant = if contrast >= 100.0 {
            f32::INFINITY
        } else {
            (f64::from(contrast / 100.0 + 1.0) * std::f64::consts::FRAC_PI_4).tan() as f32
        };
        any.then(|| Shift {
            hue: hue / 360.0,
            saturation: 1.0 + saturation / 100.0,
            lightness: lightness / 100.0,
            brightness: brightness / 200.0,
            slant,
        })
    }
}

/// [`Adjust`] worked out for the pixels: the hue's turn as a fraction of
/// the wheel, the factor on HSL saturation, lightness −1–1, brightness
/// −½–½ and contrast's slant about the middle.
#[derive(Debug, Clone, Copy)]
struct Shift {
    hue: f32,
    saturation: f32,
    lightness: f32,
    brightness: f32,
    slant: f32,
}

impl Shift {
    /// Photoshop's Hue/Saturation, as GIMP models it: the colour to HSL,
    /// its hue turned and its saturation scaled (0 is HSL's grey, the mean
    /// of the brightest and darkest channel, as Photoshop's −100 is), back
    /// to RGB, and then lightness mixing towards black or white, so −100
    /// is black and 100 white. Then GIMP's Brightness-Contrast ([131]) on
    /// each channel: brightness mixes towards black or white as lightness
    /// does, at half strength, and contrast scales about the middle grey
    /// by its slant. Alpha stays; a clear pixel is left alone, since
    /// nothing of it shows.
    #[inline]
    fn pixel(&self, pixel: &mut [u8; 4]) {
        if pixel[3] == 0 {
            return;
        }
        let [r, g, b] = [UNIT[usize::from(pixel[0])], UNIT[usize::from(pixel[1])], UNIT[usize::from(pixel[2])]];
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let light = (max + min) / 2.0;
        let mut rgb = if max == min || (self.hue == 0.0 && self.saturation == 1.0) {
            [r, g, b]
        } else {
            let range = max - min;
            let saturation = if light > 0.5 { range / (2.0 - max - min) } else { range / (max + min) };
            let hue = if max == r {
                (g - b) / range + if g < b { 6.0 } else { 0.0 }
            } else if max == g {
                (b - r) / range + 2.0
            } else {
                (r - g) / range + 4.0
            };
            let hue = (hue / 6.0 + self.hue).rem_euclid(1.0);
            from_hsl(hue, (saturation * self.saturation).clamp(0.0, 1.0), light)
        };
        toward(&mut rgb, self.lightness);
        toward(&mut rgb, self.brightness);
        if self.slant != 1.0 {
            for c in &mut rgb {
                *c = if self.slant.is_infinite() {
                    if *c > 0.5 {
                        1.0
                    } else if *c < 0.5 {
                        0.0
                    } else {
                        0.5
                    }
                } else {
                    (*c - 0.5) * self.slant + 0.5
                };
            }
        }
        for (out, c) in pixel.iter_mut().zip(rgb) {
            *out = byte(c);
        }
    }

    /// A row of RGBA bytes through it.
    fn row(&self, row: &mut [u8]) {
        row.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| self.pixel(pixel));
    }
}

/// Each channel mixed towards black by `−by` or white by `by` (−1–1).
#[inline]
fn toward(rgb: &mut [f32; 3], by: f32) {
    if by < 0.0 {
        rgb.iter_mut().for_each(|c| *c *= 1.0 + by);
    } else if by > 0.0 {
        rgb.iter_mut().for_each(|c| *c += (1.0 - *c) * by);
    }
}

/// HSL (each 0–1, hue a fraction of the wheel) to RGB, 0–1.
fn from_hsl(hue: f32, saturation: f32, light: f32) -> [f32; 3] {
    if saturation == 0.0 {
        return [light; 3];
    }
    let q = if light < 0.5 { light * (1.0 + saturation) } else { light + saturation - light * saturation };
    let p = 2.0 * light - q;
    let channel = |t: f32| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [channel(hue + 1.0 / 3.0), channel(hue), channel(hue - 1.0 / 3.0)]
}

/// `pixels` through `shift`, in bands of rows on their own threads as a
/// flatten is.
fn adjust_image(pixels: &RgbaImage, shift: Shift) -> RgbaImage {
    let mut adjusted = pixels.clone();
    let stride = adjusted.width() as usize * 4;
    if stride == 0 {
        return adjusted;
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(MAX_THREADS));
    let height = adjusted.height();
    let band = height.div_ceil(threads as u32).max(BAND_PIXELS.div_ceil(adjusted.width())) as usize * stride;
    let rows: &mut [u8] = &mut adjusted;
    if rows.len() <= band {
        shift.row(rows);
        return adjusted;
    }
    std::thread::scope(|scope| {
        for rows in rows.chunks_mut(band) {
            scope.spawn(move || shift.row(rows));
        }
    });
    adjusted
}

/// A layer's pixels through its adjustment, kept with the adjustment they were made for
/// (`Layer::keep_adjusted`), so a flatten reads them rather than adjusting
/// each time. A cache: a copy of the layer starts without it, and two
/// layers compare the same whatever they keep.
#[derive(Default)]
struct Adjusted(Option<Box<(Adjust, RgbaImage)>>);

impl Clone for Adjusted {
    fn clone(&self) -> Self {
        Adjusted(None)
    }
}

impl PartialEq for Adjusted {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl fmt::Debug for Adjusted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_some() { "Adjusted(kept)" } else { "Adjusted(none)" })
    }
}

fn opaque() -> f32 {
    1.0
}

fn shown() -> bool {
    true
}

fn white() -> u8 {
    u8::MAX
}

/// A layer's mask as the manifest records it, in the layer's entry. A
/// reader that doesn't know the field skips it and shows the layer
/// unmasked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManifestMask {
    /// The mask chunk's BLAKE3 hash: an 8-bit greyscale PNG.
    pub chunk: String,
    /// The chunk's corner, relative to the layer's corner (its `x`, `y`),
    /// so moving a layer carries its mask.
    pub x: i32,
    pub y: i32,
    /// The chunk's size.
    pub width: u32,
    pub height: u32,
    /// The mask's value everywhere outside the chunk, 0–255.
    #[serde(default = "white")]
    pub default: u8,
    /// A disabled mask is kept but hides nothing.
    #[serde(default = "shown")]
    pub enabled: bool,
}

/// A layer as the manifest records it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManifestLayer {
    #[serde(flatten)]
    pub props: LayerProps,
    /// The chunk's BLAKE3 hash, 64 lowercase hex characters.
    pub chunk: String,
    /// The chunk's size, so a reader can lay out a document without decoding.
    pub width: u32,
    pub height: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<ManifestMask>,
}

/// An adjustment layer ([132]) as the manifest records it: `"kind":
/// "adjust"`, then these. No position or size: it covers the canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManifestAdjust {
    pub name: String,
    #[serde(default)]
    pub blend: Blend,
    /// The amount, 0.0–1.0.
    #[serde(default = "opaque")]
    pub opacity: f32,
    #[serde(default = "shown")]
    pub visible: bool,
    pub effect: Effect,
    /// Where the effect applies, white fully; its corner relative to the
    /// canvas's. Absent, it's all black: the effect applies nowhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<ManifestMask>,
}

/// One entry of the manifest's `layers`: a layer of pixels (no `kind`,
/// exactly as before [132]) or an adjustment layer (`"kind": "adjust"`).
#[derive(Debug, Clone, PartialEq)]
pub enum ManifestEntry {
    Pixels(ManifestLayer),
    Adjust(ManifestAdjust),
}

impl ManifestEntry {
    /// The entry's layer of pixels, if it is one.
    pub fn pixels(&self) -> Option<&ManifestLayer> {
        match self {
            ManifestEntry::Pixels(layer) => Some(layer),
            ManifestEntry::Adjust(_) => None,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            ManifestEntry::Pixels(layer) => &layer.props.name,
            ManifestEntry::Adjust(adjust) => &adjust.name,
        }
    }

    /// Every chunk the entry names: its pixels' and its mask's.
    fn chunks(&self) -> impl Iterator<Item = &String> {
        let (pixels, mask) = match self {
            ManifestEntry::Pixels(layer) => (Some(&layer.chunk), layer.mask.as_ref()),
            ManifestEntry::Adjust(adjust) => (None, adjust.mask.as_ref()),
        };
        pixels.into_iter().chain(mask.map(|mask| &mask.chunk))
    }
}

/// A layer of pixels writes exactly the entry it always has; an
/// adjustment layer leads with its `kind`.
impl Serialize for ManifestEntry {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Tagged<'a> {
            kind: &'static str,
            #[serde(flatten)]
            adjust: &'a ManifestAdjust,
        }
        match self {
            ManifestEntry::Pixels(layer) => layer.serialize(serializer),
            ManifestEntry::Adjust(adjust) => Tagged { kind: KIND_ADJUST, adjust }.serialize(serializer),
        }
    }
}

/// The `kind` of an adjustment layer's entry.
const KIND_ADJUST: &str = "adjust";

/// The manifest's `layers`, skipping any entry of a `kind` this crate
/// doesn't know and any adjustment layer of an unknown `type`, so a file
/// from a newer app still opens (what it has of them is dropped if it's
/// saved again).
fn entries<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<ManifestEntry>, D::Error> {
    use serde::de::Error as _;
    let values = Vec::<serde_json::Value>::deserialize(deserializer)?;
    let mut entries = Vec::with_capacity(values.len());
    for value in values {
        let entry = match value.get("kind") {
            None | Some(serde_json::Value::Null) => {
                ManifestEntry::Pixels(ManifestLayer::deserialize(value).map_err(D::Error::custom)?)
            }
            Some(kind) if kind == KIND_ADJUST => {
                let known = value
                    .get("effect")
                    .and_then(|effect| effect.get("type"))
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|name| Effect::TYPES.contains(&name));
                if !known {
                    continue;
                }
                ManifestEntry::Adjust(ManifestAdjust::deserialize(value).map_err(D::Error::custom)?)
            }
            Some(_) => continue,
        };
        entries.push(entry);
    }
    Ok(entries)
}

/// How a Viz board shows behind its pictures ([141]): the manifest's
/// `board`, each field left out while it's the app's default. Kept as the
/// strings written, so a value this crate doesn't know (a later grid) costs
/// a reader nothing: Viz reads `background` as `#rrggbb` and `grid` as
/// `none`, `dots` or `lines`. No flatten, thumbnail or other app reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardLook {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<String>,
}

impl BoardLook {
    /// Nothing set: the board shows as it always has.
    pub fn is_empty(&self) -> bool {
        self.background.is_none() && self.grid.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// Format version; always [`VERSION`] when written.
    pub zyme: u32,
    pub width: u32,
    pub height: u32,
    /// Lineage of the whole composition, as a free string for now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived_from: Option<String>,
    /// A Viz board's look ([141]); absent on every other piece.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<BoardLook>,
    /// Bottom to top: the order they're composited in.
    #[serde(deserialize_with = "entries")]
    pub layers: Vec<ManifestEntry>,
}

impl Manifest {
    /// Some layer is scaled, turned or flipped ([123]): an app that keeps
    /// layers as plain pixels bakes that in (the flatten shows it).
    pub fn transformed(&self) -> bool {
        self.layers.iter().filter_map(ManifestEntry::pixels).any(|layer| !layer.props.transform.is_identity())
    }

    /// Some layer is an adjustment layer ([132]).
    pub fn adjusted(&self) -> bool {
        self.layers.iter().any(|entry| matches!(entry, ManifestEntry::Adjust(_)))
    }
}

/// `alpha` scaled by a mask's `value`, both 0–255 as 0–1, rounded: how a
/// mask hides a pixel, in a flatten and when it's applied.
pub fn mask_alpha(alpha: u8, value: u8) -> u8 {
    ((u32::from(alpha) * u32::from(value) + 127) / 255) as u8
}

/// A layer mask: greyscale, white shows the layer's pixels, black hides
/// them, without erasing them. Its pixels have bounds of their own, their
/// corner at (`x`, `y`) relative to the layer's corner, and everywhere
/// outside them it's `default`. A flatten multiplies the layer's alpha by
/// it. The same mask any layer kind can carry, pixels or not.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    pub x: i32,
    pub y: i32,
    pub default: u8,
    /// Off, it's kept but hides nothing.
    pub enabled: bool,
    pixels: GrayImage,
    /// The chunk holding `pixels`, while they're unchanged since the last
    /// load or save.
    chunk: Option<String>,
}

impl Mask {
    /// An enabled mask of `pixels` with its corner at (`x`, `y`) on the
    /// layer, `default` outside them.
    pub fn new(x: i32, y: i32, pixels: GrayImage, default: u8) -> Mask {
        Mask { x, y, default, enabled: true, pixels, chunk: None }
    }

    pub fn pixels(&self) -> &GrayImage {
        &self.pixels
    }

    /// The pixels, to change. The mask gets a new chunk on the next save.
    pub fn pixels_mut(&mut self) -> &mut GrayImage {
        self.chunk = None;
        &mut self.pixels
    }

    /// Replaces the pixels; the size may change.
    pub fn set_pixels(&mut self, pixels: GrayImage) {
        self.chunk = None;
        self.pixels = pixels;
    }

    pub fn chunk(&self) -> Option<&str> {
        self.chunk.as_deref()
    }

    /// The mask's value at (`x`, `y`) in the layer's own pixels.
    pub fn at(&self, x: i64, y: i64) -> u8 {
        let (mx, my) = (x - i64::from(self.x), y - i64::from(self.y));
        match (u32::try_from(mx), u32::try_from(my)) {
            (Ok(mx), Ok(my)) if mx < self.pixels.width() && my < self.pixels.height() => {
                self.pixels.as_raw()[my as usize * self.pixels.width() as usize + mx as usize]
            }
            _ => self.default,
        }
    }

    /// The same mask with its pixels exactly `width` × `height` at the
    /// layer's corner: cut down, or filled out with `default`. It hides
    /// the same within those bounds.
    pub fn covering(&self, width: u32, height: u32) -> Mask {
        if (self.x, self.y) == (0, 0) && self.pixels.dimensions() == (width, height) {
            return self.clone();
        }
        let pixels = GrayImage::from_fn(width, height, |x, y| image::Luma([self.at(i64::from(x), i64::from(y))]));
        Mask { pixels, chunk: None, x: 0, y: 0, ..*self }
    }

    /// Black for white: what it hid shows and what showed is hidden.
    pub fn invert(&mut self) {
        self.pixels_mut().iter_mut().for_each(|value| *value = u8::MAX - *value);
        self.default = u8::MAX - self.default;
    }

    /// The same mask and the same pixels, enabled or not alike.
    pub fn same(&self, other: &Mask) -> bool {
        (self.x, self.y, self.default, self.enabled) == (other.x, other.y, other.default, other.enabled)
            && self.pixels == other.pixels
    }

    /// Scales the alpha of `row` (RGBA bytes, the layer's row `y` from its
    /// column `x`) by the mask.
    fn hide_row(&self, row: &mut [u8], x: i64, y: i64) {
        for (i, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let value = self.at(x + i as i64, y);
            if value != u8::MAX {
                pixel[3] = mask_alpha(pixel[3], value);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub props: LayerProps,
    /// Its mask, if it has one.
    pub mask: Option<Mask>,
    pixels: RgbaImage,
    /// The chunk holding `pixels`, while they're unchanged since the last
    /// load or save.
    chunk: Option<String>,
    /// `pixels` through the adjustment, while they're kept.
    adjusted: Adjusted,
    /// An adjustment layer's effect ([132]): set, the layer has no pixels
    /// of its own (any it has are ignored and not saved), covers the whole
    /// canvas and applies the effect to everything below it through its
    /// mask, where `None` is all black (no effect anywhere) and a disabled
    /// one is all white. Its `x`/`y` only move the mask; its own
    /// adjustment, transform and lineage aren't used or saved.
    pub effect: Option<Effect>,
}

impl Layer {
    /// A new, visible, normal, fully opaque layer at the canvas origin.
    pub fn new(name: impl Into<String>, pixels: RgbaImage) -> Self {
        let props = LayerProps {
            name: name.into(),
            x: 0,
            y: 0,
            blend: Blend::Normal,
            opacity: 1.0,
            visible: true,
            derived_from: None,
            adjust: Adjust::default(),
            transform: Transform::IDENTITY,
        };
        Layer { props, mask: None, pixels, chunk: None, adjusted: Adjusted::default(), effect: None }
    }

    /// A new adjustment layer ([132]) on a canvas `width` × `height`: its
    /// mask all black, the canvas's size, so it changes nothing until it's
    /// painted on.
    pub fn adjustment(name: impl Into<String>, effect: Effect, width: u32, height: u32) -> Self {
        let mut layer = Layer::new(name, RgbaImage::new(0, 0));
        layer.effect = Some(effect);
        layer.mask = Some(Mask::new(0, 0, GrayImage::new(width, height), 0));
        layer
    }

    /// It's an adjustment layer.
    pub fn is_adjustment(&self) -> bool {
        self.effect.is_some()
    }

    pub fn pixels(&self) -> &RgbaImage {
        &self.pixels
    }

    /// The pixels through an enabled mask, their alpha times the mask's;
    /// otherwise the pixels themselves. Not through the adjustment: [`Layer::shown`]
    /// is that too.
    pub fn masked(&self) -> Cow<'_, RgbaImage> {
        self.hide(Cow::Borrowed(&self.pixels))
    }

    /// The pixels as they show ([122]): through the adjustment, then the mask.
    pub fn shown(&self) -> Cow<'_, RgbaImage> {
        self.hide(self.adjusted())
    }

    /// `pixels` (the layer's size) through an enabled mask.
    fn hide<'a>(&self, pixels: Cow<'a, RgbaImage>) -> Cow<'a, RgbaImage> {
        let Some(mask) = self.mask.as_ref().filter(|mask| mask.enabled) else { return pixels };
        let mut pixels = pixels.into_owned();
        let stride = pixels.width() as usize * 4;
        if stride > 0 {
            for (y, row) in pixels.chunks_exact_mut(stride).enumerate() {
                mask.hide_row(row, 0, y as i64);
            }
        }
        Cow::Owned(pixels)
    }

    /// The pixels through the adjustment ([122]): the kept ones if
    /// [`Layer::keep_adjusted`] made them for this adjustment, else made now; with
    /// none, the pixels themselves.
    pub fn adjusted(&self) -> Cow<'_, RgbaImage> {
        if let Some(kept) = self.kept() {
            return Cow::Borrowed(kept);
        }
        match self.props.adjust.shift() {
            Some(shift) => Cow::Owned(adjust_image(&self.pixels, shift)),
            None => Cow::Borrowed(&self.pixels),
        }
    }

    /// Makes the pixels through the adjustment and keeps them, so every flatten
    /// after reads them and costs what an unadjusted layer does, until the
    /// pixels or the adjustment change. Nothing to do if they're kept for this adjustment
    /// already; with none, any kept go.
    pub fn keep_adjusted(&mut self) {
        let hsl = self.props.adjust;
        match hsl.shift() {
            None => self.adjusted.0 = None,
            Some(_) if self.kept().is_some() => {}
            Some(shift) => self.adjusted.0 = Some(Box::new((hsl, adjust_image(&self.pixels, shift)))),
        }
    }

    /// The kept pixels through the adjustment, if they were made for the adjustment it
    /// has now.
    fn kept(&self) -> Option<&RgbaImage> {
        self.adjusted.0.as_deref().filter(|(hsl, _)| *hsl == self.props.adjust).map(|(_, pixels)| pixels)
    }

    /// Bakes the adjustment into the pixels, and it's 0 after: the layer shows the
    /// same. True if it had one.
    pub fn apply_adjust(&mut self) -> bool {
        if self.props.adjust.is_none() {
            return false;
        }
        let pixels = self.adjusted().into_owned();
        self.set_pixels(pixels);
        self.props.adjust = Adjust::default();
        true
    }

    /// Apply mask: an enabled mask is baked into the pixels' alpha, and
    /// either way it's gone. True if there was one.
    pub fn apply_mask(&mut self) -> bool {
        let Some(mask) = &self.mask else { return false };
        if mask.enabled {
            let pixels = self.masked().into_owned();
            self.set_pixels(pixels);
        }
        self.mask = None;
        true
    }

    /// The pixels, to change. The layer gets a new chunk on the next save.
    pub fn pixels_mut(&mut self) -> &mut RgbaImage {
        self.chunk = None;
        self.adjusted.0 = None;
        &mut self.pixels
    }

    /// Replaces the pixels; the size may change. The layer gets a new chunk
    /// on the next save.
    pub fn set_pixels(&mut self, pixels: RgbaImage) {
        self.chunk = None;
        self.adjusted.0 = None;
        self.pixels = pixels;
    }

    /// The chunk holding these pixels, if they haven't changed since the last
    /// load or save.
    pub fn chunk(&self) -> Option<&str> {
        self.chunk.as_deref()
    }

    /// The canvas pixels the layer covers, through its transform ([123]):
    /// `[x0, y0, x1, y1]`, x1 and y1 past the last.
    pub fn extent(&self) -> [i64; 4] {
        self.props.transform.extent((self.props.x, self.props.y), self.pixels.dimensions())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    pub derived_from: Option<String>,
    /// A Viz board's look ([141]): `None` on every other piece, and on a
    /// board left as it always showed.
    pub board: Option<BoardLook>,
    /// Bottom to top.
    pub layers: Vec<Layer>,
}

impl Document {
    /// An empty, transparent canvas.
    pub fn new(width: u32, height: u32) -> Self {
        Document { width, height, derived_from: None, board: None, layers: Vec::new() }
    }
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Manifest(serde_json::Error),
    Image(image::ImageError),
    /// A format version this crate doesn't know.
    Version(u32),
    /// A chunk is missing, misnamed, damaged, or not the size the manifest says.
    Chunk(String),
    /// A flat format this crate doesn't write.
    Unsupported(PathBuf),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Manifest(e) => write!(f, "manifest: {e}"),
            Error::Image(e) => write!(f, "image: {e}"),
            Error::Version(v) => write!(f, "zyme format version {v} is newer than this app ({VERSION})"),
            Error::Chunk(why) => write!(f, "chunk: {why}"),
            Error::Unsupported(path) => write!(f, "{}: only PNG and JPEG are written", path.display()),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<image::ImageError> for Error {
    fn from(e: image::ImageError) -> Self {
        Error::Image(e)
    }
}

/// Whether `path` is a `.zyme` bundle: a directory with the extension and a
/// manifest.
pub fn is_bundle(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == EXTENSION) && path.join(MANIFEST).is_file()
}

/// Reads only the manifest: layout and lineage, without decoding any pixels.
pub fn load_manifest(dir: &Path) -> Result<Manifest, Error> {
    let manifest: Manifest =
        serde_json::from_reader(BufReader::new(File::open(dir.join(MANIFEST))?)).map_err(Error::Manifest)?;
    if manifest.zyme > VERSION {
        return Err(Error::Version(manifest.zyme));
    }
    // The name becomes a path, so it must be a hash and nothing else.
    let chunks = manifest.layers.iter().flat_map(ManifestEntry::chunks);
    if let Some(bad) = chunks.into_iter().find(|chunk| !is_hash(chunk)) {
        return Err(Error::Chunk(format!("\"{bad}\" isn't a BLAKE3 hash")));
    }
    Ok(manifest)
}

/// Reads a bundle: the manifest and every layer's pixels. Each chunk is
/// checked against its hash.
pub fn load(dir: &Path) -> Result<Document, Error> {
    let manifest = load_manifest(dir)?;
    let layers = manifest
        .layers
        .into_iter()
        .map(|entry| match entry {
            ManifestEntry::Pixels(entry) => {
                let pixels = read_chunk(dir, &entry.chunk, &entry.props.name, (entry.width, entry.height))?;
                let mask = entry.mask.map(|mask| read_mask(dir, mask, &entry.props.name)).transpose()?;
                Ok(Layer {
                    props: entry.props,
                    mask,
                    pixels: pixels.to_rgba8(),
                    chunk: Some(entry.chunk),
                    adjusted: Adjusted::default(),
                    effect: None,
                })
            }
            ManifestEntry::Adjust(entry) => {
                let mask = entry.mask.map(|mask| read_mask(dir, mask, &entry.name)).transpose()?;
                let mut layer = Layer::new(entry.name, RgbaImage::new(0, 0));
                layer.props.blend = entry.blend;
                layer.props.opacity = entry.opacity;
                layer.props.visible = entry.visible;
                layer.mask = mask;
                layer.effect = Some(entry.effect);
                Ok(layer)
            }
        })
        .collect::<Result<_, Error>>()?;
    Ok(Document {
        width: manifest.width,
        height: manifest.height,
        derived_from: manifest.derived_from,
        board: manifest.board,
        layers,
    })
}

/// A mask's chunk, read and checked, as its manifest entry places it.
fn read_mask(dir: &Path, mask: ManifestMask, layer: &str) -> Result<Mask, Error> {
    let pixels = read_chunk(dir, &mask.chunk, layer, (mask.width, mask.height))?;
    Ok(Mask {
        x: mask.x,
        y: mask.y,
        default: mask.default,
        enabled: mask.enabled,
        pixels: pixels.to_luma8(),
        chunk: Some(mask.chunk),
    })
}

/// Opens a `.zyme` bundle, or a flat image (PNG, JPEG) as a one-layer
/// document its own size. A flat image's path becomes its lineage, so
/// importing a scan starts its ancestry.
pub fn open(path: &Path) -> Result<Document, Error> {
    if is_bundle(path) {
        return load(path);
    }
    let pixels = image::open(path)?.to_rgba8();
    let origin = path.display().to_string();
    let name = path.file_stem().map_or_else(|| origin.clone(), |stem| stem.to_string_lossy().into_owned());
    let mut layer = Layer::new(name, pixels);
    layer.props.derived_from = Some(origin.clone());
    let mut doc = Document::new(layer.pixels.width(), layer.pixels.height());
    doc.derived_from = Some(origin);
    doc.layers.push(layer);
    Ok(doc)
}

/// Writes `doc` into `dir`, creating it if needed. Layers changed since the
/// last load or save become new chunks; existing chunks are never
/// overwritten, and chunks no longer referenced stay on disk. The manifest is
/// replaced last and in one rename, so a failed save leaves the old document
/// whole. Every save also writes the flatten as [`PREVIEW`].
pub fn save(dir: &Path, doc: &mut Document) -> Result<(), Error> {
    let chunks = dir.join(CHUNKS);
    fs::create_dir_all(&chunks)?;
    let mut layers = Vec::with_capacity(doc.layers.len());
    for layer in &mut doc.layers {
        if let Some(effect) = layer.effect {
            // The mask's corner is the canvas's on disk: a move of the
            // layer is folded into it.
            let mask = match &mut layer.mask {
                Some(mask) => {
                    let mut entry = save_mask(dir, mask)?;
                    entry.x = entry.x.saturating_add(layer.props.x);
                    entry.y = entry.y.saturating_add(layer.props.y);
                    Some(entry)
                }
                None => None,
            };
            layers.push(ManifestEntry::Adjust(ManifestAdjust {
                name: layer.props.name.clone(),
                blend: layer.props.blend,
                opacity: layer.props.opacity,
                visible: layer.props.visible,
                effect,
                mask,
            }));
            continue;
        }
        // A layer loaded from elsewhere has a chunk that isn't here yet.
        let kept = layer.chunk.take().filter(|hash| chunk_path(dir, hash).is_file());
        let hash = match kept {
            Some(hash) => hash,
            None => write_chunk(dir, &layer.pixels)?,
        };
        let mask = match &mut layer.mask {
            Some(mask) => Some(save_mask(dir, mask)?),
            None => None,
        };
        layers.push(ManifestEntry::Pixels(ManifestLayer {
            props: layer.props.clone(),
            chunk: hash.clone(),
            width: layer.pixels.width(),
            height: layer.pixels.height(),
            mask,
        }));
        layer.chunk = Some(hash);
    }
    write_preview(dir, doc)?;
    let manifest = Manifest {
        zyme: VERSION,
        width: doc.width,
        height: doc.height,
        derived_from: doc.derived_from.clone(),
        board: doc.board.clone().filter(|board| !board.is_empty()),
        layers,
    };
    let json = serde_json::to_string_pretty(&manifest).map_err(Error::Manifest)?;
    write_atomic(&dir.join(MANIFEST), (json + "\n").as_bytes())
}

/// Writes the flatten of `doc` as the bundle's [`PREVIEW`], with fast
/// compression: it's made again on every save, and a save shouldn't wait
/// on squeezing it. Nothing for an empty canvas.
fn write_preview(dir: &Path, doc: &Document) -> Result<(), Error> {
    use image::ImageEncoder;
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    if doc.width == 0 || doc.height == 0 {
        return Ok(());
    }
    let flat = flatten(doc);
    let mut bytes = Vec::new();
    PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, FilterType::Adaptive).write_image(
        flat.as_raw(),
        flat.width(),
        flat.height(),
        image::ExtendedColorType::Rgba8,
    )?;
    write_atomic(&dir.join(PREVIEW), &bytes)
}

/// Writes a mask's chunk, unless it's there already, and gives back its
/// manifest entry. A mask with no pixels is written as one pixel of its
/// default, which hides the same.
fn save_mask(dir: &Path, mask: &mut Mask) -> Result<ManifestMask, Error> {
    if mask.pixels.width() == 0 || mask.pixels.height() == 0 {
        mask.set_pixels(GrayImage::from_pixel(1, 1, image::Luma([mask.default])));
    }
    let kept = mask.chunk.take().filter(|hash| chunk_path(dir, hash).is_file());
    let hash = match kept {
        Some(hash) => hash,
        None => write_chunk(dir, &mask.pixels)?,
    };
    mask.chunk = Some(hash.clone());
    Ok(ManifestMask {
        chunk: hash,
        x: mask.x,
        y: mask.y,
        width: mask.pixels.width(),
        height: mask.pixels.height(),
        default: mask.default,
        enabled: mask.enabled,
    })
}

/// Writes `doc` as a whole new bundle at `path`, replacing whatever is
/// there: what Save As and a first save do. The new bundle is written beside
/// it under a hidden name first, then swapped in by renames, so a failed
/// save leaves the old piece (or nothing) where it was, never half of
/// either. Every layer gets a chunk in the new bundle, re-encoded if it
/// isn't there.
pub fn save_as(path: &Path, doc: &mut Document) -> Result<(), Error> {
    let fresh = beside(path, "saving");
    // A leftover from a save that crashed; ours, so it can go.
    let _ = fs::remove_dir_all(&fresh);
    if let Err(e) = save(&fresh, doc) {
        let _ = fs::remove_dir_all(&fresh);
        return Err(e);
    }
    swap_in(&fresh, path).map_err(|e| {
        let _ = fs::remove_dir_all(&fresh);
        Error::Io(e)
    })
}

/// Moves `fresh` to `path`. Anything already at `path` is renamed aside
/// first and removed only once `fresh` is in place; if that last rename
/// fails, it's put back.
fn swap_in(fresh: &Path, path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return fs::rename(fresh, path),
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    let old = beside(path, "replaced");
    remove_any(&old);
    fs::rename(path, &old)?;
    if let Err(e) = fs::rename(fresh, path) {
        let _ = fs::rename(&old, path);
        return Err(e);
    }
    // Failing to clear the old one leaves a hidden leftover, not a lost save.
    remove_any(&old);
    Ok(())
}

/// A hidden sibling of `path` for a save in progress: `.name.zyme.<pid>.<what>.zyme`.
/// Ending in the extension makes it a bundle to everything that skips them
/// (an app drawing from its input folder, the file browser), so its chunks
/// never show on their own.
fn beside(path: &Path, what: &str) -> PathBuf {
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or(path.as_os_str()));
    name.push(format!(".{}.{what}.{EXTENSION}", std::process::id()));
    path.with_file_name(name)
}

fn remove_any(path: &Path) {
    let _ = match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(_) => Ok(()),
    };
}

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

/// The most threads a flatten splits into: past this it waits on memory, not
/// arithmetic.
const MAX_THREADS: usize = 8;

/// The fewest pixels a band of a flatten gets, so a thread is worth starting.
const BAND_PIXELS: u32 = 64 * 1024;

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
/// no alpha, so it's flattened onto white, the paper.
pub fn export(doc: &Document, path: &Path) -> Result<(), Error> {
    let flat = flatten(doc);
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
fn composite(rows: &mut [u8], left: i64, stride: usize, layer: &Layer, paint: &Paint, clip: (i64, i64, i64, i64)) {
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
struct Paint {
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
    shift: Option<Shift>,
}

impl Paint {
    fn new(layer: &Layer) -> Self {
        let opacity = layer.props.opacity.clamp(0.0, 1.0);
        Paint {
            mode: layer.props.blend,
            opacity,
            copies: layer.props.blend == Blend::Normal && opacity == 1.0,
            onto_empty: opacity >= 1e-30,
            alpha: std::array::from_fn(|a| byte(UNIT[a] * opacity)),
            shift: layer.props.adjust.shift(),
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

/// `unit` of every byte, so the inner loops look it up instead of dividing.
static UNIT: [f32; 256] = {
    let mut table = [0.0; 256];
    let mut i = 0;
    while i < 256 {
        table[i] = unit(i as u8);
        i += 1;
    }
    table
};

fn onto_white(flat: &RgbaImage) -> RgbImage {
    RgbImage::from_fn(flat.width(), flat.height(), |x, y| {
        let pixel = flat.get_pixel(x, y);
        let alpha = unit(pixel[3]);
        Rgb(std::array::from_fn(|i| byte(unit(pixel[i]) * alpha + (1.0 - alpha))))
    })
}

const fn unit(value: u8) -> f32 {
    value as f32 / 255.0
}

/// `value · 255`, rounded half away from zero as `f32::round` does, but
/// without its libm call, which cost more than the rest of a blend. Adding a
/// half in f64 is exact for every f32 from 0 to 255, so truncating rounds.
fn byte(value: f32) -> u8 {
    (f64::from(value.clamp(0.0, 1.0) * 255.0) + 0.5) as u8
}

fn is_hash(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn chunk_path(dir: &Path, hash: &str) -> PathBuf {
    dir.join(CHUNKS).join(format!("{hash}.png"))
}

fn read_chunk(dir: &Path, hash: &str, layer: &str, size: (u32, u32)) -> Result<image::DynamicImage, Error> {
    let bytes =
        fs::read(chunk_path(dir, hash)).map_err(|e| Error::Chunk(format!("{hash} for layer \"{layer}\": {e}")))?;
    if blake3::hash(&bytes).to_hex().as_str() != hash {
        return Err(Error::Chunk(format!("{hash} doesn't match its hash: the file is damaged")));
    }
    let pixels = image::load_from_memory_with_format(&bytes, ImageFormat::Png)?;
    if (pixels.width(), pixels.height()) != size {
        return Err(Error::Chunk(format!(
            "{hash} is {}×{}, the manifest says {}×{}",
            pixels.width(),
            pixels.height(),
            size.0,
            size.1
        )));
    }
    Ok(pixels)
}

/// Encodes the pixels (RGBA, or a mask's greyscale) as a PNG chunk named by
/// its hash, writing it only if it isn't there already, and returns the hash.
fn write_chunk<P>(dir: &Path, pixels: &image::ImageBuffer<P, Vec<u8>>) -> Result<String, Error>
where
    P: image::PixelWithColorType<Subpixel = u8>,
{
    let mut bytes = Vec::new();
    pixels.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)?;
    let hash = blake3::hash(&bytes).to_hex().to_string();
    let path = chunk_path(dir, &hash);
    if !path.is_file() {
        write_atomic(&path, &bytes)?;
    }
    Ok(hash)
}

/// Writes beside `path` and renames over it, so a reader never sees half a file.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    fs::write(&temp, bytes)?;
    fs::rename(&temp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    /// A fresh bundle path, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("zyme-format-test-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch dir");
            Scratch(dir)
        }

        fn bundle(&self) -> PathBuf {
            self.0.join("test.zyme")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn solid(width: u32, height: u32, rgba: [u8; 4]) -> RgbaImage {
        RgbaImage::from_pixel(width, height, Rgba(rgba))
    }

    fn chunk_count(bundle: &Path) -> usize {
        fs::read_dir(bundle.join(CHUNKS)).expect("chunks").count()
    }

    fn two_layers() -> Document {
        let mut doc = Document::new(4, 3);
        doc.derived_from = Some("a sketch".to_owned());
        doc.layers.push(Layer::new("paper", solid(4, 3, [250, 245, 235, 255])));
        let mut torn = Layer::new("torn map", solid(2, 5, [10, 80, 160, 200]));
        torn.props = LayerProps {
            x: -1,
            y: 1,
            blend: Blend::Multiply,
            opacity: 0.5,
            derived_from: Some("scans/harbour-map.jpg".to_owned()),
            ..torn.props
        };
        doc.layers.push(torn);
        doc
    }

    #[test]
    fn round_trip() {
        let scratch = Scratch::new("round-trip");
        let mut doc = two_layers();
        save(&scratch.bundle(), &mut doc).expect("save");
        assert!(is_bundle(&scratch.bundle()));
        assert_eq!(load(&scratch.bundle()).expect("load"), doc);
    }

    #[test]
    fn a_board_s_look_round_trips_and_is_absent_when_unset() {
        let scratch = Scratch::new("board-look");
        let mut doc = two_layers();
        save(&scratch.bundle(), &mut doc).expect("save");
        let manifest = fs::read_to_string(scratch.bundle().join(MANIFEST)).expect("manifest");
        assert!(!manifest.contains("\"board\""), "no look, no field");
        // Nothing set is the same as none: no field either.
        doc.board = Some(BoardLook::default());
        save(&scratch.bundle(), &mut doc).expect("save");
        assert_eq!(fs::read_to_string(scratch.bundle().join(MANIFEST)).expect("manifest"), manifest);
        doc.board = Some(BoardLook { background: Some("#e9e9e3".to_owned()), grid: Some("dots".to_owned()) });
        save(&scratch.bundle(), &mut doc).expect("save");
        let manifest = fs::read_to_string(scratch.bundle().join(MANIFEST)).expect("manifest");
        assert!(manifest.contains("\"background\": \"#e9e9e3\"") && manifest.contains("\"grid\": \"dots\""));
        assert_eq!(load(&scratch.bundle()).expect("load"), doc);
    }

    /// A layer half hidden by a mask: its left column shows, its right is
    /// hidden, and below its chunk the default shows half.
    fn masked() -> Document {
        let mut doc = Document::new(2, 3);
        let mut layer = Layer::new("cut out", solid(2, 3, [200, 50, 10, 255]));
        let pixels = GrayImage::from_fn(2, 2, |x, _| image::Luma([if x == 0 { 255 } else { 0 }]));
        layer.mask = Some(Mask::new(0, 0, pixels, 128));
        doc.layers.push(layer);
        doc
    }

    #[test]
    fn a_masked_layer_round_trips_and_flattens() {
        let scratch = Scratch::new("masked");
        let mut doc = masked();
        save(&scratch.bundle(), &mut doc).expect("save");
        let loaded = load(&scratch.bundle()).expect("load");
        assert_eq!(loaded, doc);
        assert!(loaded.layers[0].mask.as_ref().is_some_and(|mask| mask.chunk().is_some()));
        let flat = flatten(&loaded);
        assert_eq!(*flat.get_pixel(0, 0), Rgba([200, 50, 10, 255]));
        assert_eq!(flat.get_pixel(1, 1)[3], 0);
        assert_eq!(flat.get_pixel(0, 2)[3], 128);
        // An unchanged mask keeps its chunk: saving again adds nothing.
        let chunks = chunk_count(&scratch.bundle());
        save(&scratch.bundle(), &mut doc).expect("save again");
        assert_eq!(chunk_count(&scratch.bundle()), chunks);
    }

    #[test]
    fn a_disabled_mask_hides_nothing_and_apply_bakes_it() {
        let mut doc = masked();
        let shown = flatten(&doc);
        if let Some(mask) = &mut doc.layers[0].mask {
            mask.enabled = false;
        }
        assert_eq!(flatten(&doc).get_pixel(1, 1)[3], 255);
        if let Some(mask) = &mut doc.layers[0].mask {
            mask.enabled = true;
        }
        assert!(doc.layers[0].apply_mask());
        assert!(doc.layers[0].mask.is_none());
        assert_eq!(flatten(&doc), shown);
        assert_eq!(doc.layers[0].pixels().get_pixel(1, 0)[3], 0);
    }

    #[test]
    fn covering_and_invert_keep_what_the_mask_hides() {
        let mut mask = Mask::new(1, -1, GrayImage::from_pixel(1, 2, image::Luma([10])), 200);
        let covered = mask.covering(3, 2);
        assert_eq!((covered.x, covered.y, covered.pixels().dimensions()), (0, 0, (3, 2)));
        for (x, y) in [(0, 0), (1, 0), (2, 0), (1, 1), (5, 5)] {
            assert_eq!(covered.at(x, y), mask.at(x, y), "at {x},{y}");
        }
        mask.invert();
        assert_eq!((mask.at(1, 0), mask.at(0, 0)), (245, 55));
    }

    #[test]
    fn a_reader_without_masks_still_opens_a_masked_piece() {
        let scratch = Scratch::new("old-reader");
        let mut doc = masked();
        save(&scratch.bundle(), &mut doc).expect("save");
        // A manifest layer as it was before masks: the field is skipped.
        #[derive(Deserialize)]
        struct OldLayer {
            chunk: String,
            width: u32,
        }
        #[derive(Deserialize)]
        struct OldManifest {
            layers: Vec<OldLayer>,
        }
        let json = fs::read_to_string(scratch.bundle().join(MANIFEST)).expect("manifest");
        assert!(json.contains("\"mask\""));
        let old: OldManifest = serde_json::from_str(&json).expect("old reader");
        assert_eq!(old.layers[0].width, 2);
        assert_eq!(Some(old.layers[0].chunk.as_str()), doc.layers[0].chunk());
    }

    #[test]
    fn unchanged_layers_keep_their_chunk() {
        let scratch = Scratch::new("unchanged");
        let mut doc = two_layers();
        save(&scratch.bundle(), &mut doc).expect("save");
        let paper = doc.layers[0].chunk().map(str::to_owned);
        let torn = doc.layers[1].chunk().map(str::to_owned);

        doc.layers[1].pixels_mut().put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        assert_eq!(doc.layers[1].chunk(), None);
        save(&scratch.bundle(), &mut doc).expect("save again");

        assert_eq!(doc.layers[0].chunk().map(str::to_owned), paper);
        assert_ne!(doc.layers[1].chunk().map(str::to_owned), torn);
        // The old chunk stays: chunks are never deleted by a save.
        assert_eq!(chunk_count(&scratch.bundle()), 3);
    }

    #[test]
    fn identical_layers_share_a_chunk() {
        let scratch = Scratch::new("shared");
        let mut doc = Document::new(2, 2);
        doc.layers.push(Layer::new("a", solid(2, 2, [1, 2, 3, 4])));
        doc.layers.push(Layer::new("b", solid(2, 2, [1, 2, 3, 4])));
        save(&scratch.bundle(), &mut doc).expect("save");
        assert_eq!(chunk_count(&scratch.bundle()), 1);
    }

    #[test]
    fn an_area_flattens_as_the_whole_does() {
        let mut doc = Document::new(6, 5);
        doc.layers.push(Layer::new("under", RgbaImage::from_pixel(6, 5, Rgba([200, 40, 40, 255]))));
        let mut over = Layer::new("over", RgbaImage::from_pixel(3, 3, Rgba([20, 90, 220, 180])));
        over.props.x = 2;
        over.props.y = -1;
        over.props.blend = Blend::Multiply;
        doc.layers.push(over);
        let whole = flatten(&doc);
        let mut part = RgbaImage::from_pixel(6, 5, Rgba([1, 2, 3, 4]));
        flatten_area(&doc, &mut part, Area { x: 1, y: 0, width: 3, height: 9 });
        for (x, y, pixel) in part.enumerate_pixels() {
            let expected = if (1..4).contains(&x) { *whole.get_pixel(x, y) } else { Rgba([1, 2, 3, 4]) };
            assert_eq!(*pixel, expected, "at {x},{y}");
        }
    }

    #[test]
    fn save_as_writes_the_chunks_it_needs() {
        let scratch = Scratch::new("save-as");
        let mut doc = two_layers();
        save(&scratch.bundle(), &mut doc).expect("save");
        let elsewhere = scratch.0.join("copy.zyme");
        save(&elsewhere, &mut doc).expect("save as");
        assert_eq!(load(&elsewhere).expect("load copy"), doc);
    }

    #[test]
    fn missing_and_unknown_fields() {
        let scratch = Scratch::new("fields");
        let mut doc = Document::new(1, 1);
        doc.layers.push(Layer::new("only", solid(1, 1, [9, 9, 9, 255])));
        save(&scratch.bundle(), &mut doc).expect("save");
        let hash = doc.layers[0].chunk().expect("chunk");
        let json = format!(
            r#"{{"zyme": 1, "width": 1, "height": 1, "from_the_future": true,
                "layers": [{{"name": "only", "chunk": "{hash}", "x": 0, "y": 0,
                "width": 1, "height": 1, "blend": "overlay"}}]}}"#
        );
        fs::write(scratch.bundle().join(MANIFEST), json).expect("write manifest");
        let props = &load(&scratch.bundle()).expect("load").layers[0].props;
        assert_eq!(props.blend, Blend::Normal);
        assert_eq!(props.opacity, 1.0);
        assert!(props.visible);
    }

    #[test]
    fn save_as_replaces_a_bundle_whole() {
        let scratch = Scratch::new("replace");
        let bundle = scratch.bundle();
        let mut old = two_layers();
        save(&bundle, &mut old).expect("old piece");
        let mut new = Document::new(2, 2);
        new.layers.push(Layer::new("only", solid(2, 2, [9, 9, 9, 255])));
        save_as(&bundle, &mut new).expect("save as");
        let loaded = load(&bundle).expect("load");
        assert_eq!(loaded.layers.len(), 1);
        assert_eq!(chunk_count(&bundle), 1, "a whole new bundle, not the old one's chunks plus");
        let left: Vec<_> =
            fs::read_dir(&scratch.0).expect("read").filter_map(Result::ok).map(|e| e.file_name()).collect();
        assert_eq!(left, [std::ffi::OsString::from("test.zyme")], "nothing left beside it");
    }

    #[test]
    fn save_as_carries_chunks_into_a_new_bundle() {
        let scratch = Scratch::new("save-as-copy");
        let first = scratch.bundle();
        let second = scratch.0.join("second.zyme");
        let mut doc = two_layers();
        save(&first, &mut doc).expect("first");
        save_as(&second, &mut doc).expect("second");
        assert_eq!(load(&second).expect("load").layers.len(), 2);
        assert_eq!(load(&first).expect("first stays").layers.len(), 2);
    }

    #[test]
    fn a_failed_save_as_keeps_the_old_piece() {
        let scratch = Scratch::new("save-as-fails");
        let bundle = scratch.bundle();
        let mut old = two_layers();
        save(&bundle, &mut old).expect("old piece");
        // Something that can't be written into sits where the new one goes.
        fs::write(beside(&bundle, "saving"), "in the way").expect("block");
        let mut new = Document::new(2, 2);
        new.layers.push(Layer::new("only", solid(2, 2, [9, 9, 9, 255])));
        assert!(save_as(&bundle, &mut new).is_err());
        assert_eq!(load(&bundle).expect("old piece").layers.len(), 2);
    }

    #[test]
    fn a_failed_swap_puts_the_old_one_back() {
        let scratch = Scratch::new("swap-fails");
        let bundle = scratch.bundle();
        save(&bundle, &mut two_layers()).expect("old piece");
        assert!(swap_in(&scratch.0.join("never-written"), &bundle).is_err());
        assert_eq!(load(&bundle).expect("old piece").layers.len(), 2);
        assert!(!beside(&bundle, "replaced").exists());
    }

    #[test]
    fn newer_versions_are_refused() {
        let scratch = Scratch::new("version");
        let bundle = scratch.bundle();
        fs::create_dir_all(&bundle).expect("bundle");
        fs::write(bundle.join(MANIFEST), r#"{"zyme": 2, "width": 1, "height": 1, "layers": []}"#).expect("write");
        assert!(matches!(load(&bundle), Err(Error::Version(2))));
    }

    #[test]
    fn chunk_names_must_be_hashes() {
        let scratch = Scratch::new("names");
        let bundle = scratch.bundle();
        fs::create_dir_all(&bundle).expect("bundle");
        let json = r#"{"zyme": 1, "width": 1, "height": 1, "layers": [{"name": "x", "chunk": "../../secret",
            "x": 0, "y": 0, "width": 1, "height": 1}]}"#;
        fs::write(bundle.join(MANIFEST), json).expect("write");
        assert!(matches!(load(&bundle), Err(Error::Chunk(_))));
    }

    #[test]
    fn damaged_chunks_are_refused() {
        let scratch = Scratch::new("damaged");
        let mut doc = two_layers();
        save(&scratch.bundle(), &mut doc).expect("save");
        let hash = doc.layers[0].chunk().expect("chunk");
        let other = solid(4, 3, [0, 0, 0, 255]);
        other.save_with_format(chunk_path(&scratch.bundle(), hash), ImageFormat::Png).expect("overwrite");
        assert!(matches!(load(&scratch.bundle()), Err(Error::Chunk(_))));
    }

    #[test]
    fn flatten_blends_and_clips() {
        let mut doc = Document::new(3, 1);
        doc.layers.push(Layer::new("ground", solid(3, 1, [200, 100, 50, 255])));
        let mut over = Layer::new("over", solid(2, 1, [100, 255, 0, 255]));
        over.props.x = 2; // Only its first column lands on the canvas.
        over.props.blend = Blend::Multiply;
        doc.layers.push(over);
        let mut hidden = Layer::new("hidden", solid(3, 1, [0, 0, 0, 255]));
        hidden.props.visible = false;
        doc.layers.push(hidden);

        let flat = flatten(&doc);
        assert_eq!(*flat.get_pixel(0, 0), Rgba([200, 100, 50, 255]));
        // 200·100/255, 100·255/255, 50·0.
        assert_eq!(*flat.get_pixel(2, 0), Rgba([78, 100, 0, 255]));
    }

    #[test]
    fn flatten_opacity_and_empty_backdrop() {
        let mut doc = Document::new(2, 1);
        let mut half = Layer::new("half", solid(1, 1, [255, 0, 0, 255]));
        half.props.opacity = 0.5;
        doc.layers.push(Layer::new("white", solid(1, 1, [255, 255, 255, 255])));
        doc.layers.push(half);
        let mut alone = Layer::new("alone", solid(1, 1, [0, 0, 255, 255]));
        alone.props.x = 1;
        alone.props.blend = Blend::Multiply; // Nothing to multiply with: shows as is.
        doc.layers.push(alone);

        let flat = flatten(&doc);
        assert_eq!(*flat.get_pixel(0, 0), Rgba([255, 128, 128, 255]));
        assert_eq!(*flat.get_pixel(1, 0), Rgba([0, 0, 255, 255]));
    }

    #[test]
    fn flat_images_open_as_one_layer() {
        let scratch = Scratch::new("flat");
        let path = scratch.0.join("scan.png");
        solid(5, 2, [7, 8, 9, 255]).save(&path).expect("write png");
        let doc = open(&path).expect("open");
        assert_eq!((doc.width, doc.height, doc.layers.len()), (5, 2, 1));
        assert_eq!(doc.layers[0].props.name, "scan");
        assert_eq!(doc.layers[0].props.derived_from.as_deref(), Some(path.to_str().expect("utf-8")));
        assert_eq!(doc.derived_from, doc.layers[0].props.derived_from);
    }

    #[test]
    fn export_flattens_jpeg_onto_white() {
        let scratch = Scratch::new("export");
        let mut doc = Document::new(8, 8);
        doc.layers.push(Layer::new("nothing", solid(8, 8, [0, 0, 0, 0])));
        let path = scratch.0.join("out.jpg");
        export(&doc, &path).expect("export");
        let pixel = *image::open(&path).expect("read jpeg").to_rgb8().get_pixel(4, 4);
        assert!(pixel.0.iter().all(|&c| c > 250), "{pixel:?}");
        assert!(matches!(export(&doc, &scratch.0.join("out.bmp")), Err(Error::Unsupported(_))));
    }

    /// The flatten before [52], a pixel at a time through [`blend_pixel`]:
    /// the reference the fast one must match byte for byte.
    fn flatten_area_reference(doc: &Document, canvas: &mut RgbaImage, area: Area) {
        let x1 = area.x.saturating_add(area.width).min(canvas.width());
        let y1 = area.y.saturating_add(area.height).min(canvas.height());
        let (x0, y0) = (area.x.min(x1), area.y.min(y1));
        for y in y0..y1 {
            for x in x0..x1 {
                canvas.put_pixel(x, y, Rgba([0; 4]));
            }
        }
        let clip = (i64::from(x0), i64::from(y0), i64::from(x1), i64::from(y1));
        for layer in doc.layers.iter().filter(|layer| layer.props.visible && layer.props.opacity > 0.0) {
            let (x, y) = (i64::from(layer.props.x), i64::from(layer.props.y));
            let (width, height) = (i64::from(layer.pixels.width()), i64::from(layer.pixels.height()));
            let opacity = layer.props.opacity.clamp(0.0, 1.0);
            for cy in y.max(clip.1)..(y + height).min(clip.3) {
                for cx in x.max(clip.0)..(x + width).min(clip.2) {
                    let source =
                        Rgba(layer.props.adjust.adjust(layer.pixels.get_pixel((cx - x) as u32, (cy - y) as u32).0));
                    let backdrop = canvas.get_pixel_mut(cx as u32, cy as u32);
                    *backdrop = blend_pixel(layer.props.blend, source, *backdrop, opacity);
                }
            }
        }
    }

    /// One pixel of W3C "source-over with a blend mode", straight alpha in and out.
    fn blend_pixel(mode: Blend, source: Rgba<u8>, backdrop: Rgba<u8>, opacity: f32) -> Rgba<u8> {
        let alpha_s = unit(source[3]) * opacity;
        if alpha_s == 0.0 {
            return backdrop;
        }
        let alpha_b = unit(backdrop[3]);
        let alpha_o = alpha_s + alpha_b * (1.0 - alpha_s);
        Rgba(std::array::from_fn(|i| {
            if i == 3 {
                return byte_reference(alpha_o);
            }
            let (cs, cb) = (unit(source[i]), unit(backdrop[i]));
            let mixed = (1.0 - alpha_b) * cs + alpha_b * mode.apply(cb, cs);
            byte_reference((alpha_s * mixed + (1.0 - alpha_s) * alpha_b * cb) / alpha_o)
        }))
    }

    /// [`byte`] before [52].
    fn byte_reference(value: f32) -> u8 {
        (value.clamp(0.0, 1.0) * 255.0).round() as u8
    }

    /// Photoshop's Hue/Saturation at its edges ([122]): hue turns the
    /// wheel, −100 saturation is grey, ±100 lightness black and white,
    /// alpha stays and nothing at 0 changes.
    #[test]
    fn hue_saturation_and_lightness_move_colours_as_photoshop_s_do() {
        let hsl = Adjust::hsl;
        let red = [255, 0, 0, 200];
        assert_eq!(hsl(180.0, 0.0, 0.0).adjust(red), [0, 255, 255, 200], "red turns to cyan");
        assert_eq!(hsl(120.0, 0.0, 0.0).adjust(red), [0, 255, 0, 200]);
        assert_eq!(hsl(-120.0, 0.0, 0.0).adjust(red), [0, 0, 255, 200]);
        assert_eq!(hsl(0.0, -100.0, 0.0).adjust([200, 100, 50, 255]), [125, 125, 125, 255], "grey");
        assert_eq!(hsl(0.0, 100.0, 0.0).adjust([150, 100, 100, 255]), [175, 75, 75, 255], "twice as saturated");
        assert_eq!(hsl(40.0, 30.0, -100.0).adjust([200, 100, 50, 9]), [0, 0, 0, 9], "black");
        assert_eq!(hsl(40.0, 30.0, 100.0).adjust([200, 100, 50, 9]), [255, 255, 255, 9], "white");
        assert_eq!(hsl(0.0, 0.0, 50.0).adjust([0, 100, 255, 255]), [128, 178, 255, 255], "halfway to white");
        assert_eq!(hsl(90.0, 0.0, 0.0).adjust([77, 77, 77, 255]), [77, 77, 77, 255], "greys have no hue");
        assert_eq!(hsl(90.0, 50.0, 50.0).adjust([10, 20, 30, 0]), [10, 20, 30, 0], "a clear pixel is left alone");
        assert!(hsl(0.0, 0.0, 0.0).is_none() && hsl(f32::NAN, 0.0, 0.0).is_none());
        assert_eq!(hsl(360.0, 0.0, 0.0).adjust(red), hsl(180.0, 0.0, 0.0).adjust(red), "clamped to ±180");
        for v in 0..=255 {
            let pixel = [v, 255 - v, v / 3, 255];
            assert_eq!(Adjust::default().adjust(pixel), pixel);
            assert_eq!(hsl(-180.0, 0.0, 0.0).adjust(pixel), hsl(180.0, 0.0, 0.0).adjust(pixel));
        }
    }

    /// A layer's HSL is written only when it's set, read back, and an
    /// older manifest without it reads as none. The flatten applies it
    /// before the mask and opacity, kept or not, and a layer at 0 flattens
    /// byte for byte as before.
    #[test]
    fn a_layer_s_hsl_round_trips_and_flattens() {
        let scratch = Scratch::new("hsl");
        let mut doc = two_layers();
        let half = GrayImage::from_fn(2, 5, |_, y| image::Luma([if y < 2 { 255 } else { 90 }]));
        doc.layers[1].mask = Some(Mask::new(0, 0, half, 255));
        save(&scratch.bundle(), &mut doc).expect("save");
        let manifest = fs::read_to_string(scratch.bundle().join(MANIFEST)).expect("manifest");
        assert!(!manifest.contains("hue") && !manifest.contains("lightness"), "left out at 0");
        let plain = flatten(&doc);

        doc.layers[1].props.adjust = Adjust::hsl(120.0, -25.5, 10.0);
        save(&scratch.bundle(), &mut doc).expect("save");
        let manifest = fs::read_to_string(scratch.bundle().join(MANIFEST)).expect("manifest");
        assert!(manifest.contains("\"hue\": 120.0") && manifest.contains("\"saturation\": -25.5"));
        let back = load(&scratch.bundle()).expect("load");
        assert_eq!(back, doc);
        assert_eq!(back.layers[1].props.adjust, doc.layers[1].props.adjust);
        assert_eq!(back.layers[0].props.adjust, Adjust::default());

        let flat = flatten(&doc);
        assert!(flat != plain, "it shows");
        let mut adjusted = doc.clone();
        adjusted.layers[1].apply_adjust();
        assert_eq!(adjusted.layers[1].props.adjust, Adjust::default());
        assert_eq!(flatten(&adjusted), flat, "baked, it shows the same");
        doc.layers[1].keep_adjusted();
        assert_eq!(flatten(&doc), flat, "kept, the same");
        assert_eq!(doc.layers[1].shown().into_owned(), adjusted.layers[1].masked().into_owned());

        // Changed pixels aren't the kept ones any more.
        doc.layers[1].pixels_mut().put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        let mut fresh = doc.clone();
        fresh.layers[1].keep_adjusted();
        assert_eq!(flatten(&doc), flatten(&fresh));

        // A reader before [122] sees no HSL; one after reads a manifest
        // without it as none.
        let older = manifest.replace("\"hue\": 120.0,", "").replace("\"saturation\": -25.5,", "");
        let older = older.replace("\"lightness\": 10.0,", "");
        fs::write(scratch.bundle().join(MANIFEST), older).expect("write");
        assert_eq!(load(&scratch.bundle()).expect("load").layers[1].props.adjust, Adjust::default());
    }

    /// GIMP's Brightness-Contrast at its edges ([131]): brightness goes
    /// halfway to white or black, contrast −100 is mid-grey and 100 a
    /// threshold at the middle, and both come after the HSL.
    #[test]
    fn brightness_and_contrast_move_colours_as_gimp_s_do() {
        let bc = |brightness, contrast| Adjust { brightness, contrast, ..Adjust::default() };
        assert_eq!(bc(100.0, 0.0).adjust([0, 100, 255, 255]), [128, 178, 255, 255], "halfway to white");
        assert_eq!(bc(-100.0, 0.0).adjust([200, 100, 50, 7]), [100, 50, 25, 7], "halfway to black");
        assert_eq!(bc(0.0, -100.0).adjust([200, 100, 50, 255]), [128, 128, 128, 255], "flat grey");
        assert_eq!(bc(0.0, 100.0).adjust([200, 100, 128, 255]), [255, 0, 255, 255], "a threshold");
        assert_eq!(bc(0.0, 50.0).adjust([153, 102, 0, 255]), [189, 66, 0, 255], "a slant of tan(67.5°)");
        assert_eq!(bc(30.0, 40.0).adjust([10, 20, 30, 0]), [10, 20, 30, 0], "a clear pixel is left alone");
        assert!(bc(0.0, 0.0).is_none() && bc(f32::NAN, f32::INFINITY).is_none());
        assert_eq!(bc(250.0, -400.0).adjust([1, 2, 3, 255]), bc(100.0, -100.0).adjust([1, 2, 3, 255]), "clamped");
        let after = Adjust { lightness: -100.0, contrast: -100.0, ..Adjust::default() };
        assert_eq!(after.adjust([200, 100, 50, 255]), [128, 128, 128, 255], "contrast after lightness");
        let after = Adjust { lightness: 100.0, brightness: -100.0, ..Adjust::default() };
        assert_eq!(after.adjust([200, 100, 50, 255]), [128, 128, 128, 255], "brightness after lightness");
    }

    /// A layer's brightness and contrast ([131]) are written only when
    /// set, read back next to its HSL, and flatten as `Adjust::adjust` of
    /// each pixel does; a manifest from before them reads and writes back
    /// byte for byte.
    #[test]
    fn a_layer_s_brightness_and_contrast_round_trip_and_flatten() {
        let scratch = Scratch::new("brightness");
        let mut doc = two_layers();
        doc.layers[1].props.adjust = Adjust::hsl(30.0, 0.0, 0.0);
        save(&scratch.bundle(), &mut doc).expect("save");
        let before = fs::read(scratch.bundle().join(MANIFEST)).expect("manifest");
        let text = String::from_utf8(before.clone()).expect("utf-8");
        assert!(!text.contains("brightness") && !text.contains("contrast"), "left out at 0");
        let mut again = load(&scratch.bundle()).expect("load");
        save(&scratch.bundle(), &mut again).expect("save");
        assert_eq!(fs::read(scratch.bundle().join(MANIFEST)).expect("manifest"), before, "byte for byte");

        doc.layers[1].props.adjust.brightness = -35.0;
        doc.layers[1].props.adjust.contrast = 62.5;
        save(&scratch.bundle(), &mut doc).expect("save");
        let text = fs::read_to_string(scratch.bundle().join(MANIFEST)).expect("manifest");
        assert!(text.contains("\"brightness\": -35.0") && text.contains("\"contrast\": 62.5"));
        let back = load(&scratch.bundle()).expect("load");
        assert_eq!(back.layers[1].props.adjust, doc.layers[1].props.adjust);

        // The flatten of the adjusted layer is the flatten of its pixels
        // put through `adjust` one at a time.
        let mut by_hand = doc.clone();
        let adjust = by_hand.layers[1].props.adjust;
        by_hand.layers[1].pixels_mut().pixels_mut().for_each(|pixel| pixel.0 = adjust.adjust(pixel.0));
        by_hand.layers[1].props.adjust = Adjust::default();
        let flat = flatten(&doc);
        assert_eq!(flat, flatten(&by_hand));
        doc.layers[1].keep_adjusted();
        assert_eq!(flatten(&doc), flat, "kept, the same");
        let mut baked = doc.clone();
        assert!(baked.layers[1].apply_adjust());
        assert_eq!(flatten(&baked), flat, "baked, the same");
    }

    /// Every f32 from 0 to 1 (and past both ends) rounds to the same byte as
    /// `f32::round` did.
    #[test]
    fn byte_rounds_as_round_did() {
        for bits in 0..=1f32.to_bits() {
            let value = f32::from_bits(bits);
            assert_eq!(byte(value), byte_reference(value), "{value:e}");
        }
        for value in [-0.0, -1e-30, -1.0, 1.0000001, 2.0, f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
            assert_eq!(byte(value), byte_reference(value), "{value:e}");
        }
    }

    const MODES: [Blend; 5] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Darken, Blend::Lighten];

    /// Opacities at the edges: none, the smallest float, around where the
    /// empty-backdrop shortcut starts, tiny, nearly and fully opaque.
    const OPACITIES: [f32; 9] = [0.0, 1e-45, 9.9e-31, 1e-30, 1e-6, 0.5, 0.73, 0.999, 1.0];

    /// xorshift64*, so the test needs no dependency and always runs the same.
    struct Dice(u64);

    impl Dice {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }

        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }

        fn pick<T: Copy>(&mut self, from: &[T]) -> T {
            from[self.below(from.len() as u64) as usize]
        }

        /// An adjustment, often with a value at an edge or at 0.
        fn adjust(&mut self) -> Adjust {
            let mut value = |limit: f32| match self.below(4) {
                0 => 0.0,
                1 => self.pick(&[-limit, limit, 1.0, -1.0]),
                _ => (self.below(2001) as f32 / 1000.0 - 1.0) * limit,
            };
            Adjust {
                hue: value(180.0),
                saturation: value(100.0),
                lightness: value(100.0),
                brightness: value(100.0),
                contrast: value(100.0),
            }
        }

        /// A byte, often an edge value.
        fn byte(&mut self) -> u8 {
            match self.below(3) {
                0 => self.pick(&[0, 1, 254, 255]),
                _ => self.next() as u8,
            }
        }
    }

    /// Pairs every source pixel in `sources` with every backdrop in
    /// `backdrops`, in every mode and edge opacity, and checks the fast
    /// composite against [`blend_pixel`].
    fn check_every_pair(sources: &[[u8; 4]], backdrops: &[[u8; 4]]) {
        let width = sources.len() as u32;
        for mode in MODES {
            for opacity in OPACITIES {
                let mut source = Layer::new("s", RgbaImage::from_fn(width, 1, |x, _| Rgba(sources[x as usize])));
                source.props.blend = mode;
                source.props.opacity = opacity;
                for &backdrop in backdrops {
                    let mut canvas = solid(width, 1, backdrop);
                    composite(
                        &mut canvas,
                        0,
                        width as usize * 4,
                        &source,
                        &Paint::new(&source),
                        (0, 0, i64::from(width), 1),
                    );
                    for (x, pixel) in canvas.pixels().enumerate() {
                        let expected = blend_pixel(mode, Rgba(sources[x]), Rgba(backdrop), opacity);
                        assert_eq!(*pixel, expected, "{mode:?} at {opacity}: {:?} onto {backdrop:?}", sources[x]);
                    }
                }
            }
        }
    }

    /// Every source byte and alpha onto an empty backdrop, and every source
    /// byte at full alpha onto every backdrop byte and alpha: where the
    /// shortcuts run.
    #[test]
    fn the_shortcuts_give_the_same_bytes() {
        let every: Vec<[u8; 4]> =
            (0..=u16::MAX).map(|v| [(v >> 8) as u8, v as u8, (v >> 8) as u8 ^ 0x5a, v as u8]).collect();
        check_every_pair(&every, &[[0; 4], [255, 0, 128, 0]]);
        let opaque: Vec<[u8; 4]> = (0..=u8::MAX).map(|c| [c, 255 - c, c ^ 0x5a, 255]).collect();
        let backdrops: Vec<[u8; 4]> =
            (0..=u16::MAX).step_by(7).map(|v| [(v >> 8) as u8, v as u8, v as u8 ^ 0xa5, v as u8]).collect();
        check_every_pair(&opaque, &backdrops);
    }

    /// Random documents (every mode, partial alphas, edge opacities, layers
    /// that clip on every side, hidden ones), flattened whole and in random
    /// areas, the fast way and the reference way.
    #[test]
    fn flatten_matches_the_per_pixel_reference() {
        let mut dice = Dice(0x5eed_cafe_f00d_d00d);
        for _ in 0..200 {
            let (width, height) = (1 + dice.below(24) as u32, 1 + dice.below(24) as u32);
            let mut doc = Document::new(width, height);
            for _ in 0..dice.below(6) {
                let (w, h) = (dice.below(30) as u32, dice.below(30) as u32);
                let mut layer =
                    Layer::new("l", RgbaImage::from_fn(w, h, |_, _| Rgba(std::array::from_fn(|_| dice.byte()))));
                layer.props.x = dice.below(40) as i32 - 15;
                layer.props.y = dice.below(40) as i32 - 15;
                layer.props.blend = dice.pick(&MODES);
                layer.props.opacity = dice.pick(&OPACITIES);
                layer.props.visible = dice.below(8) != 0;
                if dice.below(3) == 0 {
                    layer.props.adjust = dice.adjust();
                    // Kept or adjusted as it's painted: the same either way.
                    if dice.below(2) == 0 {
                        layer.keep_adjusted();
                    }
                }
                doc.layers.push(layer);
            }
            let whole = RgbaImage::new(width, height);
            let (mut fast, mut reference) = (whole.clone(), whole);
            let all = Area { x: 0, y: 0, width, height };
            flatten_area(&doc, &mut fast, all);
            flatten_area_reference(&doc, &mut reference, all);
            assert_eq!(fast, reference);
            assert_eq!(flatten(&doc), reference);
            let area = Area {
                x: dice.below(u64::from(width) + 2) as u32,
                y: dice.below(u64::from(height) + 2) as u32,
                width: dice.below(u64::from(width) + 2) as u32,
                height: dice.below(u64::from(height) + 2) as u32,
            };
            let mut fast = RgbaImage::from_fn(width, height, |_, _| Rgba(std::array::from_fn(|_| dice.byte())));
            let mut reference = fast.clone();
            flatten_area(&doc, &mut fast, area);
            flatten_area_reference(&doc, &mut reference, area);
            assert_eq!(fast, reference, "{area:?}");
        }
    }

    /// An area big enough to split into bands on several threads flattens as
    /// the reference does, band edges and all.
    #[test]
    fn bands_flatten_as_one() {
        let mut dice = Dice(0xba4d_5eed);
        let mut doc = Document::new(700, 500);
        for (i, mode) in MODES.into_iter().enumerate() {
            let (w, h) = (300 + dice.below(500) as u32, 200 + dice.below(400) as u32);
            let mut layer =
                Layer::new("l", RgbaImage::from_fn(w, h, |_, _| Rgba(std::array::from_fn(|_| dice.byte()))));
            layer.props.x = dice.below(300) as i32 - 150;
            layer.props.y = dice.below(300) as i32 - 150;
            layer.props.blend = mode;
            layer.props.opacity = OPACITIES[i + 4];
            // Two adjusted ([122]): one kept, made in bands, one adjusted
            // as it's painted.
            if i % 2 == 1 {
                layer.props.adjust = dice.adjust();
                if i == 1 {
                    layer.keep_adjusted();
                }
            }
            doc.layers.push(layer);
        }
        let mut reference = RgbaImage::new(700, 500);
        flatten_area_reference(&doc, &mut reference, Area { x: 0, y: 0, width: 700, height: 500 });
        assert_eq!(flatten(&doc), reference);
        let area = Area { x: 13, y: 7, width: 650, height: 480 };
        let mut fast = RgbaImage::from_pixel(700, 500, Rgba([9, 8, 7, 6]));
        let mut reference = fast.clone();
        flatten_area(&doc, &mut fast, area);
        flatten_area_reference(&doc, &mut reference, area);
        assert_eq!(fast, reference);
    }

    /// Flattening the layers under each split point and compositing the rest
    /// onto them with [`composite_area`] gives the reference's bytes, in the
    /// area and outside it, for the random documents and the banded one.
    #[test]
    fn below_and_above_composite_as_the_whole_does() {
        let mut dice = Dice(0xb310_ca5e);
        let mut docs: Vec<(Document, Option<Area>)> = (0..120)
            .map(|_| {
                let (width, height) = (1 + dice.below(24) as u32, 1 + dice.below(24) as u32);
                let mut doc = Document::new(width, height);
                for _ in 0..dice.below(7) {
                    let (w, h) = (dice.below(30) as u32, dice.below(30) as u32);
                    let mut layer =
                        Layer::new("l", RgbaImage::from_fn(w, h, |_, _| Rgba(std::array::from_fn(|_| dice.byte()))));
                    layer.props.x = dice.below(40) as i32 - 15;
                    layer.props.y = dice.below(40) as i32 - 15;
                    layer.props.blend = dice.pick(&MODES);
                    layer.props.opacity = dice.pick(&OPACITIES);
                    layer.props.visible = dice.below(8) != 0;
                    doc.layers.push(layer);
                }
                (doc, None)
            })
            .collect();
        let mut banded = Document::new(700, 500);
        for (i, mode) in MODES.into_iter().enumerate() {
            let (w, h) = (300 + dice.below(500) as u32, 200 + dice.below(400) as u32);
            let mut layer =
                Layer::new("l", RgbaImage::from_fn(w, h, |_, _| Rgba(std::array::from_fn(|_| dice.byte()))));
            layer.props.x = dice.below(300) as i32 - 150;
            layer.props.y = dice.below(300) as i32 - 150;
            layer.props.blend = mode;
            layer.props.opacity = OPACITIES[i + 4];
            banded.layers.push(layer);
        }
        // Big enough to split into bands on several threads.
        docs.push((banded, Some(Area { x: 13, y: 7, width: 650, height: 480 })));
        for (doc, area) in &docs {
            let (width, height) = (doc.width, doc.height);
            let noise = RgbaImage::from_fn(width, height, |_, _| Rgba(std::array::from_fn(|_| dice.byte())));
            let area = area.unwrap_or(Area {
                x: dice.below(u64::from(width) / 2 + 2) as u32,
                y: dice.below(u64::from(height) / 2 + 2) as u32,
                width: dice.below(u64::from(width) + 2) as u32,
                height: dice.below(u64::from(height) + 2) as u32,
            });
            let mut reference = noise.clone();
            flatten_area_reference(doc, &mut reference, area);
            for split in 0..=doc.layers.len() {
                let (under, over) = doc.layers.split_at(split);
                let mut below = RgbaImage::from_pixel(width, height, Rgba([3, 1, 4, 1]));
                let lower = Document { layers: under.to_vec(), ..Document::new(width, height) };
                flatten_area(&lower, &mut below, Area { x: 0, y: 0, width, height });
                // The view as the app keeps it: noise outside the area, the
                // lower layers' flatten copied in, the rest composited over.
                let mut view = noise.clone();
                for (x, y, pixel) in below.enumerate_pixels() {
                    if (area.x..area.x.saturating_add(area.width)).contains(&x)
                        && (area.y..area.y.saturating_add(area.height)).contains(&y)
                    {
                        view.put_pixel(x, y, *pixel);
                    }
                }
                composite_area(over, &mut view, area);
                assert_eq!(view, reference, "split at {split} of {}, {area:?}", doc.layers.len());
            }
        }
    }

    /// [51]'s case: four 1040×832 layers on a 1600×2000 canvas, flattened over
    /// the area they cover. Run in release:
    /// `cargo test --release -p zyme-format -- --ignored --nocapture timing`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn timing() {
        let cases: [(&str, [u8; 4], [Blend; 4], f32); 2] = [
            ("opaque, normal", [180, 120, 60, 255], [Blend::Normal; 4], 1.0),
            (
                "partial alpha, blends",
                [180, 120, 60, 200],
                [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Darken],
                0.8,
            ),
        ];
        for (name, rgba, modes, opacity) in cases {
            let mut doc = Document::new(1600, 2000);
            for (i, blend) in modes.into_iter().enumerate() {
                let shade = rgba.map(|c| c.wrapping_add(i as u8 * 17));
                let mut layer = Layer::new("l", solid(1040, 832, [shade[0], shade[1], shade[2], rgba[3]]));
                layer.props.x = 280;
                layer.props.y = 584;
                layer.props.blend = blend;
                layer.props.opacity = if i == 0 { 1.0 } else { opacity };
                doc.layers.push(layer);
            }
            let mut canvas = RgbaImage::new(1600, 2000);
            let area = Area { x: 280, y: 584, width: 1043, height: 834 };
            flatten_area(&doc, &mut canvas, area);
            let runs = 20;
            let start = std::time::Instant::now();
            for _ in 0..runs {
                flatten_area(&doc, &mut canvas, area);
            }
            eprintln!("{name}: {:.2} ms", start.elapsed().as_secs_f64() * 1000.0 / f64::from(runs));
        }
    }

    /// A row of three pixels, red, green and blue, opaque.
    fn rgb_row() -> RgbaImage {
        RgbaImage::from_fn(3, 1, |x, _| Rgba([[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]][x as usize]))
    }

    #[test]
    fn a_transform_round_trips_and_is_left_out_when_it_does_nothing() {
        let scratch = Scratch::new("transform");
        let mut doc = two_layers();
        save(&scratch.bundle(), &mut doc).expect("save");
        let plain = fs::read(scratch.bundle().join(MANIFEST)).expect("manifest");
        assert!(!String::from_utf8_lossy(&plain).contains("transform"), "left out at the identity");

        // The identity written by hand reads the same, and writes nothing.
        doc.layers[1].props.transform = Transform { scale: 1.0, ..Transform::IDENTITY };
        save(&scratch.bundle(), &mut doc).expect("save");
        assert_eq!(fs::read(scratch.bundle().join(MANIFEST)).expect("manifest"), plain, "byte for byte");

        doc.layers[1].props.transform =
            Transform { scale: 0.25, scale_y: Some(0.5), rotation: 30.0, flip_x: true, flip_y: false };
        save(&scratch.bundle(), &mut doc).expect("save");
        let manifest = fs::read_to_string(scratch.bundle().join(MANIFEST)).expect("manifest");
        assert!(manifest.contains("\"transform\": {"), "{manifest}");
        assert!(manifest.contains("\"scale\": 0.25") && manifest.contains("\"rotation\": 30.0"));
        assert!(manifest.contains("\"flip_x\": true") && !manifest.contains("flip_y"), "defaults left out");
        let back = load(&scratch.bundle()).expect("load");
        assert_eq!(back, doc);
        assert_eq!(back.layers[0].props.transform, Transform::IDENTITY);

        // A reader before [123] sees none; one after reads a manifest without
        // it as the identity, and a part of one with the rest at defaults.
        let json = format!(
            r#"{{"zyme": 1, "width": 4, "height": 3, "layers": [{{"name": "a", "chunk": "{}", "x": 0, "y": 0,
                "width": 4, "height": 3, "transform": {{"rotation": 90.0}}}}]}}"#,
            doc.layers[0].chunk().expect("chunk")
        );
        fs::write(scratch.bundle().join(MANIFEST), json).expect("write");
        let read = load(&scratch.bundle()).expect("load").layers[0].props.transform;
        assert_eq!(read, Transform { rotation: 90.0, ..Transform::IDENTITY });
    }

    #[test]
    fn flips_and_quarter_turns_move_pixels_exactly() {
        let mut doc = Document::new(3, 3);
        let mut row = Layer::new("row", rgb_row());
        row.props.y = 1;
        doc.layers.push(row);
        let at = |flat: &RgbaImage, x: u32, y: u32| flat.get_pixel(x, y).0;
        let (red, green, blue) = ([255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]);

        doc.layers[0].props.transform.flip_x = true;
        let flat = flatten(&doc);
        assert_eq!([at(&flat, 0, 1), at(&flat, 1, 1), at(&flat, 2, 1)], [blue, green, red]);
        assert_eq!(at(&flat, 0, 0), [0; 4]);

        // A quarter turn clockwise about its centre (1.5, 1.5): the left end
        // goes to the top, a column at x = 1.
        doc.layers[0].props.transform = Transform { rotation: 90.0, ..Transform::IDENTITY };
        assert_eq!(doc.layers[0].extent(), [1, 0, 2, 3]);
        let flat = flatten(&doc);
        assert_eq!([at(&flat, 1, 0), at(&flat, 1, 1), at(&flat, 1, 2)], [red, green, blue]);
        assert_eq!([at(&flat, 0, 1), at(&flat, 2, 1)], [[0; 4], [0; 4]]);

        // A half turn is both flips.
        doc.layers[0].props.transform = Transform { rotation: -180.0, ..Transform::IDENTITY };
        let turned = flatten(&doc);
        doc.layers[0].props.transform = Transform { flip_x: true, flip_y: true, ..Transform::IDENTITY };
        assert_eq!(flatten(&doc), turned);
        assert_eq!([at(&turned, 0, 1), at(&turned, 2, 1)], [blue, red]);
    }

    #[test]
    fn a_scale_grows_about_the_centre_with_soft_edges() {
        let mut doc = Document::new(6, 6);
        let mut layer = Layer::new("red", solid(2, 2, [200, 10, 10, 255]));
        (layer.props.x, layer.props.y) = (1, 1);
        layer.props.transform.scale = 2.0;
        assert_eq!(layer.extent(), [0, 0, 4, 4]);
        doc.layers.push(layer);
        let flat = flatten(&doc);
        assert_eq!(flat.get_pixel(1, 1).0, [200, 10, 10, 255], "inside, the picture");
        assert_eq!(flat.get_pixel(2, 2).0, [200, 10, 10, 255]);
        // The edge pixels are partly covered, their colour kept.
        let edge = flat.get_pixel(0, 0).0;
        assert_eq!(&edge[..3], &[200, 10, 10]);
        assert_eq!(edge[3], 143, "a quarter pixel outside on each axis: 0.75²");
        assert_eq!(flat.get_pixel(4, 4).0, [0; 4], "past its extent, nothing");

        // Stretched: twice as wide, as tall as it was.
        doc.layers[0].props.transform.scale_y = Some(1.0);
        assert_eq!(doc.layers[0].extent(), [0, 1, 4, 3]);
    }

    #[test]
    fn a_picture_shown_small_is_averaged_not_aliased() {
        // A one-pixel checker, black and white, shown at a quarter: grey.
        let checker = RgbaImage::from_fn(64, 64, |x, y| {
            let v = if (x + y) % 2 == 0 { 0 } else { 255 };
            Rgba([v, v, v, 255])
        });
        let mut doc = Document::new(16, 16);
        let mut layer = Layer::new("checker", checker);
        (layer.props.x, layer.props.y) = (-24, -24);
        layer.props.transform.scale = 0.25;
        assert_eq!(layer.extent(), [0, 0, 16, 16]);
        doc.layers.push(layer);
        let flat = flatten(&doc);
        for (x, y) in [(3, 3), (8, 8), (12, 5)] {
            let p = flat.get_pixel(x, y).0;
            assert!(p[0].abs_diff(128) <= 1 && p[3] == 255, "{p:?} at {x}, {y}");
        }
    }

    #[test]
    fn a_transformed_layer_shows_its_hsl_and_mask_and_flattens_by_areas() {
        let mut doc = Document::new(40, 30);
        doc.layers.push(Layer::new("paper", solid(40, 30, [240, 235, 220, 255])));
        let mut picture =
            Layer::new("photo", RgbaImage::from_fn(17, 9, |x, y| Rgba([x as u8 * 15, y as u8 * 28, 90, 220])));
        (picture.props.x, picture.props.y) = (11, 9);
        picture.props.blend = Blend::Multiply;
        picture.props.opacity = 0.8;
        picture.props.adjust = Adjust { hue: 40.0, ..Adjust::default() };
        picture.mask = Some(Mask::new(0, 0, GrayImage::from_fn(17, 9, |x, _| image::Luma([x as u8 * 15])), 255));
        picture.props.transform =
            Transform { scale: 1.6, scale_y: Some(1.2), rotation: 33.0, flip_x: false, flip_y: true };
        doc.layers.push(picture);
        let whole = flatten(&doc);

        // The HSL and mask go in before the transform: baked into the pixels
        // first, the picture flattens the same.
        let mut baked = doc.clone();
        baked.layers[1].apply_adjust();
        baked.layers[1].apply_mask();
        assert_eq!(flatten(&baked), whole);

        // Any area flattens as that part of the whole.
        for area in [Area { x: 0, y: 0, width: 13, height: 30 }, Area { x: 13, y: 4, width: 20, height: 9 }] {
            let mut canvas = whole.clone();
            for y in area.y..area.y + area.height {
                for x in area.x..area.x + area.width {
                    canvas.put_pixel(x, y, Rgba([1, 2, 3, 4]));
                }
            }
            flatten_area(&doc, &mut canvas, area);
            assert_eq!(canvas, whole);
        }
        // Turned 33°, it shows outside its own rectangle.
        let untransformed = {
            let mut plain = doc.clone();
            plain.layers[1].props.transform = Transform::IDENTITY;
            flatten(&plain)
        };
        assert_ne!(untransformed, whole);
    }

    #[test]
    fn the_maps_go_there_and_back() {
        let transform = Transform { scale: 2.5, scale_y: Some(0.5), rotation: 71.0, flip_x: true, flip_y: false };
        let (corner, size) = ((-30, 12), (40, 22));
        let (there, back) = (transform.to_canvas(corner, size), transform.to_layer(corner, size));
        for point in [(0.0, 0.0), (40.0, 22.0), (13.5, 3.25)] {
            let (x, y) = back.apply(there.apply(point));
            assert!((x - point.0).abs() < 1e-9 && (y - point.1).abs() < 1e-9);
        }
        // The centre stays put.
        let (cx, cy) = there.apply((20.0, 11.0));
        assert!((cx + 10.0).abs() < 1e-9 && (cy - 23.0).abs() < 1e-9);
        // Flipped across, the top left corner is on the right.
        let flipped = Transform { flip_x: true, ..Transform::IDENTITY }.corners((0, 0), (4, 2));
        assert_eq!(flipped, [(4.0, 0.0), (0.0, 0.0), (0.0, 2.0), (4.0, 2.0)]);
        // A scale that isn't a positive number reads as 1.
        assert!(Transform { scale: f32::NAN, ..Transform::IDENTITY }.is_identity());
        assert!(Transform { scale: -2.0, ..Transform::IDENTITY }.is_identity());
    }

    /// A busy picture: every pixel different, some of it half clear.
    fn busy(width: u32, height: u32, clear_from: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            let alpha = if x >= clear_from { 90 + (y * 13 % 120) as u8 } else { 255 };
            Rgba([(x * 37 + y * 11) as u8, (y * 53 + 7) as u8, (x * y * 5 + 40) as u8, alpha])
        })
    }

    /// Pixel layers with three adjustment layers among them: a blur partly
    /// painted on, grain on half, HSV with its mask off (everywhere), and
    /// a second blur, moved, on top of them.
    fn adjusted() -> Document {
        let (width, height) = (23, 17);
        let mut doc = Document::new(width, height);
        doc.layers.push(Layer::new("paper", busy(width, height, 19)));
        let mut cut = Layer::new("cut", busy(6, 8, 3));
        cut.props.x = 3;
        cut.props.y = -2;
        cut.props.blend = Blend::Multiply;
        doc.layers.push(cut);
        let mut blur = Layer::adjustment("blur", Effect::Blur { radius: 3.5 }, width, height);
        if let Some(mask) = &mut blur.mask {
            *mask.pixels_mut() = GrayImage::from_fn(width, height, |x, _| image::Luma([(x * 28).min(255) as u8]));
        }
        doc.layers.push(blur);
        let mut over = Layer::new("over", busy(5, 5, 2));
        over.props.x = 15;
        over.props.y = 10;
        doc.layers.push(over);
        let mut noise = Layer::adjustment("grain", Effect::Noise { amount: 0.6, size: 1, seed: 7 }, width, height);
        noise.props.opacity = 0.8;
        noise.props.blend = Blend::Screen;
        if let Some(mask) = &mut noise.mask {
            *mask.pixels_mut() = GrayImage::from_fn(width, height, |_, y| image::Luma([if y < 9 { 255 } else { 0 }]));
        }
        doc.layers.push(noise);
        let mut hsv =
            Layer::adjustment("hsv", Effect::Hsv { hue: 60.0, saturation: -30.0, lightness: 10.0 }, width, height);
        if let Some(mask) = &mut hsv.mask {
            mask.enabled = false;
        }
        doc.layers.push(hsv);
        let mut again = Layer::adjustment("blur again", Effect::Blur { radius: 2.0 }, width, height);
        again.props.x = 2;
        if let Some(mask) = &mut again.mask {
            mask.set_pixels(GrayImage::from_pixel(10, 12, image::Luma([255])));
        }
        doc.layers.push(again);
        let mut top = Layer::new("top", busy(4, 3, 9));
        top.props.x = 1;
        top.props.y = 1;
        doc.layers.push(top);
        doc
    }

    /// Adjustment layers ([132]) are written as `"kind": "adjust"` with
    /// their `effect` and mask, and read back the same, again and again.
    #[test]
    fn adjustment_layers_round_trip_exactly() {
        let scratch = Scratch::new("adjust-round-trip");
        let mut doc = adjusted();
        let flat = flatten(&doc);
        save(&scratch.bundle(), &mut doc).expect("save");
        let manifest = fs::read_to_string(scratch.bundle().join(MANIFEST)).expect("manifest");
        assert!(manifest.contains("\"kind\": \"adjust\""), "{manifest}");
        assert!(manifest.contains("\"effect\": {\n        \"type\": \"blur\",\n        \"radius\": 3.5"), "{manifest}");
        assert!(manifest.contains("\"type\": \"noise\"") && manifest.contains("\"seed\": 7"));
        assert!(!manifest.contains("\"size\""), "a grain of one pixel is left out");
        let loaded = load(&scratch.bundle()).expect("load");
        // The moved blur's mask comes back with the move folded in.
        let mut expected = doc.clone();
        expected.layers[6].props.x = 0;
        if let Some(mask) = &mut expected.layers[6].mask {
            mask.x = 2;
        }
        assert_eq!(loaded, expected);
        assert_eq!(flatten(&loaded), flat, "and flattens the same");
        assert!(load_manifest(&scratch.bundle()).expect("manifest").adjusted());
        let mut again = loaded;
        save(&scratch.bundle(), &mut again).expect("save again");
        assert_eq!(fs::read_to_string(scratch.bundle().join(MANIFEST)).expect("manifest"), manifest, "byte for byte");
        // The preview is the flatten.
        let preview = image::open(scratch.bundle().join(PREVIEW)).expect("preview").to_rgba8();
        assert_eq!(preview, flat);
    }

    /// A piece from before [132] reads and writes back byte for byte, and
    /// every save leaves a preview beside it.
    #[test]
    fn an_old_piece_writes_back_byte_for_byte() {
        let scratch = Scratch::new("old-piece");
        let old = include_str!("old-manifest.json");
        // The chunks it names.
        let mut doc = Document::new(4, 3);
        doc.layers.push(Layer::new("paper", solid(4, 3, [250, 245, 235, 255])));
        doc.layers.push(Layer::new("torn", solid(2, 5, [10, 80, 160, 200])));
        doc.layers[1].mask = Some(Mask::new(0, 1, GrayImage::from_pixel(2, 2, image::Luma([90])), 200));
        save(&scratch.bundle(), &mut doc).expect("chunks");
        fs::write(scratch.bundle().join(MANIFEST), old).expect("old manifest");
        let mut loaded = load(&scratch.bundle()).expect("load");
        assert!(loaded.layers.iter().all(|layer| layer.effect.is_none()));
        fs::remove_file(scratch.bundle().join(PREVIEW)).expect("preview was written");
        save(&scratch.bundle(), &mut loaded).expect("save");
        assert_eq!(fs::read_to_string(scratch.bundle().join(MANIFEST)).expect("manifest"), old, "byte for byte");
        let preview = image::open(scratch.bundle().join(PREVIEW)).expect("preview").to_rgba8();
        assert_eq!(preview, flatten(&loaded));
    }

    /// A new adjustment layer's mask is all black, and so is none: either
    /// way, nothing changes, byte for byte.
    #[test]
    fn a_black_mask_changes_nothing() {
        let (width, height) = (23, 17);
        let mut plain = Document::new(width, height);
        plain.layers.push(Layer::new("paper", busy(width, height, 19)));
        let flat = flatten(&plain);
        for effect in [
            Effect::Blur { radius: 4.0 },
            Effect::Noise { amount: 1.0, size: 1, seed: 3 },
            Effect::Hsv { hue: 90.0, saturation: 50.0, lightness: -20.0 },
        ] {
            let mut doc = plain.clone();
            doc.layers.push(Layer::adjustment("new", effect, width, height));
            assert!(doc.layers[1].mask.as_ref().is_some_and(|mask| mask.pixels().dimensions() == (width, height)));
            assert_eq!(flatten(&doc), flat, "{effect:?}, new");
            doc.layers[1].mask = None;
            assert_eq!(flatten(&doc), flat, "{effect:?}, no mask");
            // All white, it does something.
            doc.layers[1].mask = Some(Mask::new(0, 0, GrayImage::new(0, 0), 255));
            assert_ne!(flatten(&doc), flat, "{effect:?}, white");
        }
    }

    /// Any area of a piece with adjustment layers flattens as the whole
    /// does, a blur's margin included; and the layers above any point,
    /// composited onto the flatten of those below it, give the same.
    #[test]
    fn an_area_with_adjustment_layers_flattens_as_the_whole_does() {
        let doc = adjusted();
        let whole = flatten(&doc);
        let areas = [
            Area { x: 0, y: 0, width: 1, height: 1 },
            Area { x: 22, y: 16, width: 5, height: 5 },
            Area { x: 4, y: 3, width: 3, height: 2 },
            Area { x: 10, y: 0, width: 1, height: 17 },
            Area { x: 0, y: 8, width: 23, height: 1 },
            Area { x: 1, y: 14, width: 21, height: 3 },
            Area { x: 7, y: 5, width: 9, height: 8 },
        ];
        for area in areas {
            let mut part = RgbaImage::from_pixel(23, 17, Rgba([1, 2, 3, 4]));
            flatten_area(&doc, &mut part, area);
            for (x, y, pixel) in part.enumerate_pixels() {
                let inside = (area.x..area.x + area.width).contains(&x) && (area.y..area.y + area.height).contains(&y);
                let expected = if inside { *whole.get_pixel(x, y) } else { Rgba([1, 2, 3, 4]) };
                assert_eq!(*pixel, expected, "{area:?} at {x},{y}");
            }
            for split in 0..=doc.layers.len() {
                let (under, over) = doc.layers.split_at(split);
                let mut canvas = flatten(&Document { layers: under.to_vec(), ..doc.clone() });
                composite_area(over, &mut canvas, area);
                for (x, y, pixel) in canvas.enumerate_pixels() {
                    let inside =
                        (area.x..area.x + area.width).contains(&x) && (area.y..area.y + area.height).contains(&y);
                    if inside {
                        assert_eq!(pixel, whole.get_pixel(x, y), "split {split}, {area:?} at {x},{y}");
                    }
                }
            }
        }
        // Each effect alone does something, and the blur reaches past its
        // painted edge.
        for index in [2, 4, 5, 6] {
            let mut without = doc.clone();
            without.layers.remove(index);
            assert_ne!(flatten(&without), whole, "layer {index}");
        }
    }

    /// A big blur and its area, larger than a band, so the threads split it.
    #[test]
    fn a_wide_blur_s_area_matches_the_whole() {
        let (width, height) = (300, 260);
        let mut doc = Document::new(width, height);
        doc.layers.push(Layer::new("paper", busy(width, height, 250)));
        let mut blur = Layer::adjustment("blur", Effect::Blur { radius: 9.25 }, width, height);
        if let Some(mask) = &mut blur.mask {
            *mask.pixels_mut() = GrayImage::from_fn(width, height, |x, y| image::Luma([((x + y) % 256) as u8]));
        }
        doc.layers.push(blur);
        let whole = flatten(&doc);
        let area = Area { x: 280, y: 3, width: 40, height: 250 };
        let mut part = RgbaImage::new(width, height);
        flatten_area(&doc, &mut part, area);
        for y in 3..253 {
            for x in 280..300 {
                assert_eq!(part.get_pixel(x, y), whole.get_pixel(x, y), "at {x},{y}");
            }
        }
    }

    /// The blur is a Gaussian: a dot spreads evenly round itself, an even
    /// field stays even, and what's clear past an edge softens it.
    #[test]
    fn a_blur_spreads_a_dot_evenly() {
        let mut dot = Document::new(15, 15);
        let mut black = solid(15, 15, [0, 0, 0, 255]);
        black.put_pixel(7, 7, Rgba([255, 255, 255, 255]));
        dot.layers.push(Layer::new("dot", black));
        let mut blur = Layer::adjustment("blur", Effect::Blur { radius: 3.0 }, 15, 15);
        blur.mask = Some(Mask::new(0, 0, GrayImage::new(0, 0), 255));
        dot.layers.push(blur.clone());
        let flat = flatten(&dot);
        let at = |x, y| flat.get_pixel(x, y)[0];
        assert!(at(7, 7) < 255 && at(7, 7) > at(8, 7) && at(8, 7) > at(9, 7) && at(9, 7) > 0);
        assert_eq!((at(6, 7), at(7, 6), at(7, 8)), (at(8, 7), at(8, 7), at(8, 7)), "even all round");
        assert_eq!(at(7, 11), 0, "past the radius nothing");
        let mut field = Document::new(9, 9);
        field.layers.push(Layer::new("field", solid(9, 9, [120, 60, 30, 255])));
        let mut blur = Layer::adjustment("blur", Effect::Blur { radius: 3.0 }, 9, 9);
        blur.mask = Some(Mask::new(0, 0, GrayImage::new(0, 0), 255));
        field.layers.push(blur.clone());
        assert!(flatten(&field).pixels().all(|pixel| pixel.0 == [120, 60, 30, 255]), "the edge reads the edge");
        let mut edge = Document::new(9, 1);
        edge.layers
            .push(Layer::new("half", RgbaImage::from_fn(9, 1, |x, _| Rgba([200, 0, 0, if x < 4 { 255 } else { 0 }]))));
        edge.layers.push(blur);
        let flat = flatten(&edge);
        assert!(flat.get_pixel(3, 0)[3] < 255 && flat.get_pixel(4, 0)[3] > 0, "softened both ways");
        assert_eq!(flat.get_pixel(4, 0)[0], 200, "its colour, not darkened by the clear");
    }

    /// Grain is grey, as the Noise brush's is, up to ±90 at full amount,
    /// one offset a pixel (or a cell of `size`), and the same every time
    /// for a seed.
    #[test]
    fn noise_is_seeded_grey_and_fine() {
        let grey = |seed, size, amount| {
            let mut doc = Document::new(40, 30);
            doc.layers.push(Layer::new("grey", solid(40, 30, [128, 128, 128, 255])));
            let mut noise = Layer::adjustment("grain", Effect::Noise { amount, size, seed }, 40, 30);
            noise.mask = Some(Mask::new(0, 0, GrayImage::new(0, 0), 255));
            doc.layers.push(noise);
            flatten(&doc)
        };
        let flat = grey(5, 1, 1.0);
        assert_eq!(flat, grey(5, 1, 1.0), "the same every time");
        assert_ne!(flat, grey(6, 1, 1.0), "another seed, another grain");
        assert!(flat.pixels().all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255), "grey");
        assert!(flat.pixels().all(|p| (38..=218).contains(&p[0])), "within ±90");
        let (least, most) = flat.pixels().fold((255, 0), |(least, most), p| (least.min(p[0]), most.max(p[0])));
        assert!(least < 60 && most > 196, "the whole range: {least}–{most}");
        let neighbours = flat.pixels().zip(flat.pixels().skip(1)).filter(|(a, b)| a[0] != b[0]).count();
        assert!(neighbours > 1000, "a grain per pixel");
        let half = grey(5, 1, 0.5);
        assert!(half.pixels().all(|p| (83..=173).contains(&p[0])), "half the amount, half the reach");
        let cells = grey(5, 4, 1.0);
        assert!(cells.enumerate_pixels().all(|(x, y, p)| p == cells.get_pixel(x / 4 * 4, y / 4 * 4)), "cells of 4");
    }

    /// The HSV effect, at full strength, is a layer's own hue, saturation
    /// and lightness applied to the composite.
    #[test]
    fn hsv_is_the_layer_hsl_of_the_composite() {
        let mut doc = Document::new(23, 17);
        doc.layers.push(Layer::new("paper", busy(23, 17, 30)));
        let mut hsv = Layer::adjustment("hsv", Effect::Hsv { hue: -75.0, saturation: 40.0, lightness: -15.0 }, 23, 17);
        hsv.mask = Some(Mask::new(0, 0, GrayImage::new(0, 0), 255));
        doc.layers.push(hsv);
        let adjust = Adjust::hsl(-75.0, 40.0, -15.0);
        let paper = busy(23, 17, 30);
        for (x, y, pixel) in flatten(&doc).enumerate_pixels() {
            assert_eq!(pixel.0, adjust.adjust(paper.get_pixel(x, y).0), "at {x},{y}");
        }
    }

    /// A reader skips a layer kind or an adjustment type it doesn't know,
    /// and refuses a known one that's broken.
    #[test]
    fn unknown_kinds_and_effects_are_skipped() {
        let scratch = Scratch::new("unknown-kinds");
        let mut doc = Document::new(1, 1);
        doc.layers.push(Layer::new("only", solid(1, 1, [9, 9, 9, 255])));
        save(&scratch.bundle(), &mut doc).expect("save");
        let hash = doc.layers[0].chunk().expect("chunk");
        let manifest = |extra: &str| {
            format!(
                r#"{{"zyme": 1, "width": 1, "height": 1, "layers": [
                {{"name": "only", "chunk": "{hash}", "x": 0, "y": 0, "width": 1, "height": 1}},
                {extra}]}}"#
            )
        };
        let read = |json: String| {
            fs::write(scratch.bundle().join(MANIFEST), json).expect("write manifest");
            load(&scratch.bundle())
        };
        let skipped = [
            r#"{"kind": "text", "name": "words", "text": "hello"}"#,
            r#"{"kind": "adjust", "name": "curves", "effect": {"type": "curves", "points": [0, 1]}}"#,
            r#"{"kind": "adjust", "name": "nothing"}"#,
        ];
        for extra in skipped {
            let loaded = read(manifest(extra)).expect("load");
            assert_eq!(loaded.layers.len(), 1, "{extra}");
        }
        let blur =
            r#"{"kind": "adjust", "name": "soft", "effect": {"type": "blur", "radius": 2, "from_the_future": 1}}"#;
        let loaded = read(manifest(blur)).expect("load");
        assert_eq!(loaded.layers[1].effect, Some(Effect::Blur { radius: 2.0 }));
        assert!(loaded.layers[1].mask.is_none(), "no mask: all black");
        assert_eq!((loaded.layers[1].props.opacity, loaded.layers[1].props.blend), (1.0, Blend::Normal));
        let broken = r#"{"kind": "adjust", "name": "soft", "effect": {"type": "blur"}}"#;
        assert!(matches!(read(manifest(broken)), Err(Error::Manifest(_))));
    }
}
