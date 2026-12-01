//! THE TYPE ([368], Zyme Draw's `typeLayer.js`, `rarity.js`,
//! `slotHomes.js`): the four slots that float above the plate until the
//! Press seals them. The name (upper left) and the type line (upper
//! right, its right edge its anchor) are single lines; the description is
//! a box that wraps; the rarity mark is a small vector punch. Each can be
//! picked, dragged, sized by its corner handles, nudged and scaled by the
//! arranging keys, and inked; the three of text are edited by a
//! double-click. The description's side handles reshape its box ([458]):
//! its width changes and its text re-wraps at the same size, a word longer
//! than the box standing out past its edge rather than splitting.
//!
//! Everything here is in face pixels (745 × 1040), as Fabric's objects
//! are. The slots are laid out as Fabric lays its text (`_fontSizeMult`
//! 1.13, `_fontSizeFraction` 0.222, a line height of 1.16, the box's
//! 1.25), measured and drawn with the face's own outlines (`ab_glyph`).
//! One drawing serves the screen and the Press: each slot is drawn at
//! the master's scale into a picture the window lays over the face, and
//! the Press lays the same pictures into the master, so the sealed face
//! is what was on screen at 3×.

use std::sync::Arc;

use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};
use image::{Rgba, RgbaImage};
use zyme_io::settings::{self, Value};

use super::commission::{Commission, Tier};
use super::fonts::Pair;
use crate::card::Rgb;

/// Zyme Draw's `INK`, and the two presets of the ink control.
pub const INK: Rgb = [0x14, 0x14, 0x14];
pub const BONE: Rgb = [0xf2, 0xef, 0xe8];

/// Fabric's text metrics: a line is `_fontSizeMult` of its size tall, its
/// baseline `_fontSizeFraction` of that above its foot.
const SIZE_MULT: f32 = 1.13;
const SIZE_FRACTION: f32 = 0.222;
/// `IText`'s line height, and the description's (`lineHeight: 1.25`).
const ITEXT_LINE_HEIGHT: f32 = 1.16;
const BOX_LINE_HEIGHT: f32 = 1.25;

/// The narrowest the description's box goes by its side handles, in face
/// pixels at scale 1: one em of its type.
pub const MIN_WIDTH: f32 = 26.0;

/// The break the editing field shows where the description's text wraps
/// (Unicode's line separator, a hard break to the field's layout): the
/// field shows the face's own lines, and the separator is a space again
/// in the text kept.
pub const SOFT_BREAK: char = '\u{2028}';

/// What the description says when the card has no text.
const NO_DESCRIPTION: &str = "Double-click to set the description.";

/// The key under Deck's settings file's `foundry` that keeps each plate's
/// learned homes (Zyme Draw's `deck.foundry.slotHomes` in localStorage).
const HOMES: &str = "slot_homes";

/// The four slots, in the order they are stacked (the mark topmost).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Name,
    TypeLine,
    Description,
    Mark,
}

impl Slot {
    pub const ALL: [Slot; 4] = [Slot::Name, Slot::TypeLine, Slot::Description, Slot::Mark];

    /// Its key in the learned homes, as Zyme Draw's.
    fn key(self) -> &'static str {
        match self {
            Slot::Name => "name",
            Slot::TypeLine => "typeLine",
            Slot::Description => "description",
            Slot::Mark => "rarity",
        }
    }

    /// The ink control's words for it (`uiText.json`'s `foundry.ink`).
    pub fn label(self) -> &'static str {
        match self {
            Slot::Name => "the name",
            Slot::TypeLine => "the type line",
            Slot::Description => "the description",
            Slot::Mark => "the mark",
        }
    }

    fn index(self) -> usize {
        match self {
            Slot::Name => 0,
            Slot::TypeLine => 1,
            Slot::Description => 2,
            Slot::Mark => 3,
        }
    }
}

/// Where a slot sits: Fabric's `left`, `top`, its scale (uniform, as the
/// corner handles keep it) and, for the description, its box's width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Home {
    pub left: f32,
    pub top: f32,
    pub scale: f32,
    pub width: f32,
}

/// `DEFAULT_HOMES`: the neutral seed for a plate never sealed, tuned to
/// the template's geometry. The type line's `left` is its right edge.
pub fn default_home(slot: Slot) -> Home {
    match slot {
        Slot::Name => Home { left: 50.0, top: 48.0, scale: 1.0, width: 0.0 },
        Slot::TypeLine => Home { left: 695.0, top: 56.0, scale: 1.0, width: 0.0 },
        Slot::Description => Home { left: 50.0, top: 660.0, scale: 1.0, width: 645.0 },
        // `MARK_HOME`: the centre of the template's rarity box.
        Slot::Mark => Home { left: 646.0, top: 987.0, scale: 1.0, width: 0.0 },
    }
}

/// The slots' font sizes (`DEFAULT_HOMES`' `fontSize`); never remembered.
fn font_size(slot: Slot) -> f32 {
    match slot {
        Slot::Name => 40.0,
        Slot::TypeLine => 24.0,
        _ => 26.0,
    }
}

/// A slot's handles: the four corners, clockwise from the top left, then
/// the description's middle left and right (Fabric's `ml`, `mr`, which
/// change its width).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    Corner(u8),
    Left,
    Right,
}

/// What a press took.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grab {
    Body(Slot),
    Handle(Slot, Handle),
}

/// A drag under way: what it took, where it was pressed, and the slot as
/// it was then.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drag {
    pub grab: Grab,
    from: (f32, f32),
    home: Home,
    bounds: [f32; 4],
}

/// One slot drawn at a scale: its picture, and where its top left lies
/// in that scale's pixels.
#[derive(Debug, Clone)]
pub struct Drawn {
    pub pixels: RgbaImage,
    pub at: (i32, i32),
}

/// The type layer: the slots' text, homes and ink, the mark's shape, and
/// the faces dealt.
pub struct Setting {
    pub pair: Pair,
    title: Arc<FontVec>,
    body: Arc<FontVec>,
    texts: [String; 3],
    homes: [Home; 4],
    inks: [Rgb; 4],
    tier: Tier,
    /// The mark's outline about its centre, in face pixels (`blotPoints`,
    /// or the singular diamond).
    mark: Vec<(f32, f32)>,
    /// The slot picked (the ink's target), and the one being edited.
    pub selected: Option<Slot>,
    pub editing: Option<Slot>,
    /// Counts every change the window must draw again.
    pub version: u64,
}

impl Setting {
    /// The slots mounted for `commission` in the dealt `pair`, each at the
    /// plate's learned home (`learned`) where it has one, else the default.
    /// The mark's blot is drawn from `dice`.
    pub fn new(
        commission: &Commission,
        description: &str,
        pair: Pair,
        (title, body): (Arc<FontVec>, Arc<FontVec>),
        learned: &[Option<Home>; 4],
        dice: &mut fastrand::Rng,
    ) -> Setting {
        let homes = Slot::ALL.map(|slot| learned[slot.index()].unwrap_or_else(|| default_home(slot)));
        let description = if description.is_empty() { NO_DESCRIPTION } else { description };
        let tier = commission.tier();
        let mut setting = Setting {
            pair,
            title,
            body,
            texts: [commission.name.to_owned(), commission.type_line.as_str().to_owned(), description.to_owned()],
            homes,
            inks: [INK; 4],
            tier,
            mark: mark_outline(tier, dice),
            selected: None,
            editing: None,
            version: 1,
        };
        // A learned box opens at least as wide as the text's longest word,
        // the width Fabric's `Textbox` gave it: so a plate sealed before the
        // box could be narrower than a word opens as it did.
        if learned[Slot::Description.index()].is_some() {
            let widest = setting.widest_word();
            let home = &mut setting.homes[Slot::Description.index()];
            home.width = home.width.max(widest);
        }
        setting
    }

    /// N's re-deal (`applyTypeFonts`): new faces on the living slots, their
    /// text, homes and ink kept.
    pub fn refont(&mut self, pair: Pair, (title, body): (Arc<FontVec>, Arc<FontVec>)) {
        self.pair = pair;
        self.title = title;
        self.body = body;
        self.version += 1;
    }

    pub fn text(&self, slot: Slot) -> &str {
        match slot {
            Slot::Mark => "",
            _ => &self.texts[slot.index()],
        }
    }

    /// A slot's text as edited. The name and type line are single lines.
    pub fn set_text(&mut self, slot: Slot, text: &str) {
        let text = match slot {
            Slot::Mark => return,
            Slot::Description => text.to_owned(),
            _ => text.replace(['\n', '\r'], " "),
        };
        if self.texts[slot.index()] != text {
            self.texts[slot.index()] = text;
            self.version += 1;
        }
    }

    pub fn home(&self, slot: Slot) -> Home {
        self.homes[slot.index()]
    }

    /// A text slot's size on the face: its font size at its scale.
    pub fn size(&self, slot: Slot) -> f32 {
        font_size(slot) * self.home(slot).scale
    }

    pub fn ink(&self, slot: Slot) -> Rgb {
        self.inks[slot.index()]
    }

    pub fn tier(&self) -> Tier {
        self.tier
    }

    /// The ink (`inkSlot`): the slot picked, or every slot with none.
    pub fn ink_with(&mut self, colour: Rgb) {
        match self.selected {
            Some(slot) => self.inks[slot.index()] = colour,
            None => self.inks = [colour; 4],
        }
        self.version += 1;
    }

    /// The face and size a text slot is set in, at scale 1.
    fn font(&self, slot: Slot) -> &FontVec {
        if slot == Slot::Description { &self.body } else { &self.title }
    }

    /// The description's longest word's advance, at scale 1.
    fn widest_word(&self) -> f32 {
        let (font, size) = (self.font(Slot::Description), font_size(Slot::Description));
        self.text(Slot::Description).split(['\n', ' ']).map(|word| measure(font, size, word)).fold(0.0, f32::max)
    }

    /// `slot`'s lines, its box's width and height, and its longest line's
    /// advance, at scale 1: Fabric's `IText` (one line, as wide as its
    /// text) or the description's box (wrapped by words at its width, a
    /// word longer than the box alone on its line and past its edge).
    fn laid(&self, slot: Slot) -> (Vec<String>, f32, f32, f32) {
        let size = font_size(slot);
        let font = self.font(slot);
        let measure = |text: &str| measure(font, size, text);
        if slot == Slot::Description {
            let width = self.home(slot).width;
            let lines = wrap(self.text(slot), width, &measure);
            let longest = lines.iter().map(|line| measure(line)).fold(0.0, f32::max);
            let height = line_box(size, BOX_LINE_HEIGHT, lines.len());
            (lines, width, height, longest)
        } else {
            let line = self.text(slot).to_owned();
            let width = measure(&line);
            (vec![line], width, line_box(size, ITEXT_LINE_HEIGHT, 1), width)
        }
    }

    /// `slot`'s lines as laid on the face, at every scale (the wrap is
    /// worked at scale 1).
    pub fn lines(&self, slot: Slot) -> Vec<String> {
        self.laid(slot).0
    }

    /// `slot`'s text as the editing field shows it: the description's
    /// lines as the face lays them, each wrap a `SOFT_BREAK`.
    pub fn shown(&self, slot: Slot) -> String {
        if slot != Slot::Description {
            return self.text(slot).to_owned();
        }
        let mut lines = self.lines(slot).into_iter();
        let mut shown = lines.next().unwrap_or_default();
        // `wrap` lays each paragraph's lines and the paragraphs in order:
        // lines whose spaces, the wrapped ones, rejoin into the text.
        let mut rest = self.text(slot)[shown.len()..].to_owned();
        for line in lines {
            let joint = rest.chars().next();
            shown.push(if joint == Some('\n') { '\n' } else { SOFT_BREAK });
            shown.push_str(&line);
            rest = rest[joint.map_or(0, char::len_utf8) + line.len()..].to_owned();
        }
        shown
    }

    /// The mark's outline's extent about its centre, stroke included.
    fn mark_extent(&self) -> (f32, f32, f32, f32) {
        let pad = if self.tier == Tier::Common { MARK_STROKE / 2.0 } else { 0.0 };
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in &self.mark {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        // Fabric centres the polygon on its points' box.
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        (x0 - cx - pad, y0 - cy - pad, x1 - cx + pad, y1 - cy + pad)
    }

    /// `slot`'s box on the face: `[x0, y0, x1, y1]`.
    pub fn bounds(&self, slot: Slot) -> [f32; 4] {
        let home = self.home(slot);
        if slot == Slot::Mark {
            let (x0, y0, x1, y1) = self.mark_extent();
            let s = home.scale;
            return [home.left + x0 * s, home.top + y0 * s, home.left + x1 * s, home.top + y1 * s];
        }
        let (_, width, height, _) = self.laid(slot);
        let (width, height) = (width * home.scale, height * home.scale);
        let x0 = if slot == Slot::TypeLine { home.left - width } else { home.left };
        [x0, home.top, x0 + width, home.top + height]
    }

    /// `slot`'s handles and where they are on the face.
    pub fn handles(&self, slot: Slot) -> Vec<(Handle, (f32, f32))> {
        let [x0, y0, x1, y1] = self.bounds(slot);
        let mut handles = vec![
            (Handle::Corner(0), (x0, y0)),
            (Handle::Corner(1), (x1, y0)),
            (Handle::Corner(2), (x1, y1)),
            (Handle::Corner(3), (x0, y1)),
        ];
        if slot == Slot::Description {
            let mid = (y0 + y1) / 2.0;
            handles.extend([(Handle::Left, (x0, mid)), (Handle::Right, (x1, mid))]);
        }
        handles
    }

    /// What a press at `at` (face pixels) takes: the picked slot's handle
    /// within `reach`, else the topmost slot under it (Fabric's
    /// `findTarget`, controls first).
    pub fn hit(&self, at: (f32, f32), reach: f32) -> Option<Grab> {
        if let Some(slot) = self.selected {
            let near = self.handles(slot).into_iter().find(|(_, (x, y))| (x - at.0).hypot(y - at.1) <= reach);
            if let Some((handle, _)) = near {
                return Some(Grab::Handle(slot, handle));
            }
        }
        Slot::ALL
            .into_iter()
            .rev()
            .find(|&slot| {
                let [x0, y0, x1, y1] = self.bounds(slot);
                (x0..=x1).contains(&at.0) && (y0..=y1).contains(&at.1)
            })
            .map(Grab::Body)
    }

    /// A drag begun with `grab` at `at`: its slot picked.
    pub fn begin(&mut self, grab: Grab, at: (f32, f32)) -> Drag {
        let slot = match grab {
            Grab::Body(slot) | Grab::Handle(slot, _) => slot,
        };
        if self.selected != Some(slot) {
            self.selected = Some(slot);
            self.version += 1;
        }
        Drag { grab, from: at, home: self.home(slot), bounds: self.bounds(slot) }
    }

    /// The drag at `at`: the slot moved, scaled from its opposite corner
    /// (uniformly, as Fabric's corners scale), or its box widened.
    pub fn drag(&mut self, drag: &Drag, at: (f32, f32)) {
        let (dx, dy) = (at.0 - drag.from.0, at.1 - drag.from.1);
        let mut home = drag.home;
        let [x0, y0, x1, y1] = drag.bounds;
        let slot = match drag.grab {
            Grab::Body(slot) => {
                home.left += dx;
                home.top += dy;
                slot
            }
            Grab::Handle(slot, Handle::Corner(corner)) => {
                let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
                let grabbed = corners[usize::from(corner)];
                let anchor = corners[usize::from((corner + 2) % 4)];
                let was = (grabbed.0 - anchor.0).hypot(grabbed.1 - anchor.1).max(1e-3);
                let now = (at.0 - anchor.0).hypot(at.1 - anchor.1);
                let factor = (now / was).max(0.05 / drag.home.scale.max(1e-3));
                home.scale = drag.home.scale * factor;
                // The new box, its anchor corner where it was.
                let (width, height) = ((x1 - x0) * factor, (y1 - y0) * factor);
                let nx0 = if anchor.0 == x0 { x0 } else { x1 - width };
                let ny0 = if anchor.1 == y0 { y0 } else { y1 - height };
                match slot {
                    Slot::Mark => {
                        // Centred on its box.
                        let (ex0, ey0, ..) = self.mark_extent();
                        home.left = nx0 - ex0 * home.scale;
                        home.top = ny0 - ey0 * home.scale;
                    }
                    Slot::TypeLine => {
                        home.left = nx0 + width;
                        home.top = ny0;
                    }
                    _ => {
                        home.left = nx0;
                        home.top = ny0;
                    }
                }
                slot
            }
            Grab::Handle(slot, side) => {
                // The description's box: its width changes, its text
                // rewraps, its scale stays.
                let delta = dx / home.scale;
                if side == Handle::Right {
                    home.width = (drag.home.width + delta).max(MIN_WIDTH);
                } else {
                    let width = (drag.home.width - delta).max(MIN_WIDTH);
                    home.left = drag.home.left + (drag.home.width - width) * home.scale;
                    home.width = width;
                }
                slot
            }
        };
        if self.homes[slot.index()] != home {
            self.homes[slot.index()] = home;
            self.version += 1;
        }
    }

    /// The arranging keys on the slot picked (`arrangeBindings`): a nudge
    /// in face pixels, or a scale by `factor` about its origin. False with
    /// none picked.
    pub fn arrange(&mut self, nudge: (f32, f32), factor: f32) -> bool {
        let Some(slot) = self.selected else { return false };
        let home = &mut self.homes[slot.index()];
        home.left += nudge.0;
        home.top += nudge.1;
        home.scale = (home.scale * factor).max(0.05);
        self.version += 1;
        true
    }

    /// Nothing picked (Esc, or a press off every slot). True if one was.
    pub fn deselect(&mut self) -> bool {
        if self.selected.take().is_some() {
            self.version += 1;
            return true;
        }
        false
    }

    /// `slot` drawn at `ppf` pixels a face pixel: its glyphs, or the mark,
    /// in its ink.
    pub fn draw(&self, slot: Slot, ppf: f32) -> Drawn {
        let [x0, y0, mut x1, y1] = self.bounds(slot);
        let home = self.home(slot);
        if slot != Slot::Mark {
            // A word longer than the box stands out past its edge.
            x1 = x1.max(x0 + self.laid(slot).3 * home.scale);
        }
        // Room round the box for what reaches past it (an accent, a tail).
        let pad = if slot == Slot::Mark { 2.0 } else { 0.6 * font_size(slot) * home.scale };
        let at = (((x0 - pad) * ppf).floor() as i32, ((y0 - pad) * ppf).floor() as i32);
        let size = |to: f32, origin: i32| (((to + pad) * ppf).ceil() as i32 - origin).max(1) as u32;
        let (width, height) = (size(x1, at.0), size(y1, at.1));
        let mut coverage = vec![0f32; (width * height) as usize];
        if slot == Slot::Mark {
            self.cover_mark(&mut coverage, (width, height), at, ppf);
        } else {
            self.cover_text(slot, &mut coverage, (width, height), at, ppf);
        }
        let [r, g, b] = self.ink(slot);
        let pixels = RgbaImage::from_fn(width, height, |x, y| {
            let alpha = coverage[(y * width + x) as usize].clamp(0.0, 1.0);
            Rgba([r, g, b, (alpha * 255.0).round() as u8])
        });
        Drawn { pixels, at }
    }

    /// A text slot's glyphs' coverage, laid as Fabric lays them.
    fn cover_text(&self, slot: Slot, coverage: &mut [f32], (width, height): (u32, u32), at: (i32, i32), ppf: f32) {
        let home = self.home(slot);
        let [x0, y0, ..] = self.bounds(slot);
        let font = self.font(slot);
        let size = font_size(slot);
        let em = size * home.scale * ppf;
        let scale = px_scale(font, em);
        let scaled = font.as_scaled(scale);
        let line_height = if slot == Slot::Description { BOX_LINE_HEIGHT } else { ITEXT_LINE_HEIGHT };
        let lines = self.lines(slot);
        for (i, line) in lines.iter().enumerate() {
            let baseline = y0 * ppf
                + (i as f32 * size * line_height * SIZE_MULT + size * SIZE_MULT * (1.0 - SIZE_FRACTION))
                    * home.scale
                    * ppf
                - at.1 as f32;
            let mut pen = x0 * ppf - at.0 as f32;
            let mut last = None;
            for c in line.chars() {
                let id = font.glyph_id(c);
                if let Some(last) = last {
                    pen += scaled.kern(last, id);
                }
                let glyph = id.with_scale_and_position(scale, point(pen, baseline));
                pen += scaled.h_advance(id);
                last = Some(id);
                let Some(outlined) = font.outline_glyph(glyph) else { continue };
                let bounds = outlined.px_bounds();
                outlined.draw(|gx, gy, c| {
                    let (x, y) = (bounds.min.x as i32 + gx as i32, bounds.min.y as i32 + gy as i32);
                    if x >= 0 && y >= 0 && (x as u32) < width && (y as u32) < height {
                        let cell = &mut coverage[(y as u32 * width + x as u32) as usize];
                        *cell = *cell + c - *cell * c;
                    }
                });
            }
        }
    }

    /// The mark's coverage: its outline filled (singular, scarce) or
    /// stroked 4 px wide (common), 4 × 4 samples a pixel.
    fn cover_mark(&self, coverage: &mut [f32], (width, height): (u32, u32), at: (i32, i32), ppf: f32) {
        let home = self.home(Slot::Mark);
        // The outline's points on the face, centred as Fabric centres it.
        let (mut px0, mut py0, mut px1, mut py1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in &self.mark {
            (px0, py0, px1, py1) = (px0.min(x), py0.min(y), px1.max(x), py1.max(y));
        }
        let (cx, cy) = ((px0 + px1) / 2.0, (py0 + py1) / 2.0);
        let points: Vec<(f32, f32)> = self
            .mark
            .iter()
            .map(|&(x, y)| {
                (
                    (home.left + (x - cx) * home.scale) * ppf - at.0 as f32,
                    (home.top + (y - cy) * home.scale) * ppf - at.1 as f32,
                )
            })
            .collect();
        let half = MARK_STROKE / 2.0 * home.scale * ppf;
        const N: u32 = 4;
        for y in 0..height {
            for x in 0..width {
                let mut hits = 0;
                for sy in 0..N {
                    for sx in 0..N {
                        let p = (x as f32 + (sx as f32 + 0.5) / N as f32, y as f32 + (sy as f32 + 0.5) / N as f32);
                        let on =
                            if self.tier == Tier::Common { near_outline(&points, p, half) } else { inside(&points, p) };
                        hits += u32::from(on);
                    }
                }
                coverage[(y * width + x) as usize] = hits as f32 / (N * N) as f32;
            }
        }
    }

    /// The homes to remember for this plate (`saveSlotHomes`): the three
    /// text slots' position, scale and the description's width.
    pub fn learned(&self) -> Value {
        let mut homes = object();
        for slot in [Slot::Name, Slot::TypeLine, Slot::Description] {
            let home = self.home(slot);
            let mut geo = object();
            for (key, value) in
                [("left", home.left), ("top", home.top), ("scaleX", home.scale), ("scaleY", home.scale), ("angle", 0.0)]
            {
                put(&mut geo, key, Value::from(f64::from(value)));
            }
            if slot == Slot::Description {
                put(&mut geo, "width", Value::from(f64::from(home.width)));
            }
            put(&mut homes, slot.key(), geo);
        }
        homes
    }
}

/// The common mark's ring, `strokeWidth: 4`.
const MARK_STROKE: f32 = 4.0;

/// An empty settings object.
fn object() -> Value {
    Value::Object(Default::default())
}

/// `key` set to `value` in the settings object `object`.
fn put(object: &mut Value, key: &str, value: Value) {
    if let Some(map) = object.as_object_mut() {
        map.insert(key.to_owned(), value);
    }
}

/// `ab_glyph`'s scale for an em of `em` pixels (its scale is ascent to
/// descent; Fabric's font size is the em).
fn px_scale(font: &FontVec, em: f32) -> PxScale {
    let units = font.units_per_em().unwrap_or(1000.0);
    PxScale::from(em * font.height_unscaled() / units)
}

/// `text`'s advance at `size`, kerned.
fn measure(font: &FontVec, size: f32, text: &str) -> f32 {
    let scaled = font.as_scaled(px_scale(font, size));
    let mut width = 0.0;
    let mut last = None;
    for c in text.chars() {
        let id = font.glyph_id(c);
        if let Some(last) = last {
            width += scaled.kern(last, id);
        }
        width += scaled.h_advance(id);
        last = Some(id);
    }
    width
}

/// A box of `lines` at `size` and `line_height`, as Fabric's
/// `calcTextHeight`: the last line without its line height.
fn line_box(size: f32, line_height: f32, lines: usize) -> f32 {
    let line = size * line_height * SIZE_MULT;
    line * lines.saturating_sub(1) as f32 + line / line_height
}

/// `text` wrapped at `width` (Fabric's `Textbox`): its own lines, each
/// broken at a space where the next word would cross the width, a word
/// longer than the width alone on its line and never split.
pub fn wrap(text: &str, width: f32, measure: &dyn Fn(&str) -> f32) -> Vec<String> {
    let space = measure(" ");
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        let mut line_width = 0.0;
        let mut started = true;
        for word in paragraph.split(' ') {
            let word_width = measure(word);
            if started {
                line.push_str(word);
                line_width = word_width;
                started = false;
            } else if line_width + space + word_width > width {
                lines.push(std::mem::take(&mut line));
                line.push_str(word);
                line_width = word_width;
            } else {
                line.push(' ');
                line.push_str(word);
                line_width += space + word_width;
            }
        }
        lines.push(line);
    }
    lines
}

/// The text kept for what the editing field shows: each `SOFT_BREAK` a
/// space again.
pub fn plain(shown: &str) -> String {
    shown.replace(SOFT_BREAK, " ")
}

/// The byte offset in `plain(shown)` of byte offset `at` in `shown`.
pub fn plain_offset(shown: &str, at: usize) -> usize {
    shown.char_indices().take_while(|&(i, _)| i < at).map(|(_, c)| if c == SOFT_BREAK { 1 } else { c.len_utf8() }).sum()
}

/// The byte offset in `shown` of byte offset `at` in its plain text: past
/// a wrap, the start of the next line.
pub fn shown_offset(shown: &str, at: usize) -> usize {
    let mut plain = 0;
    for (i, c) in shown.char_indices() {
        if plain >= at {
            return i;
        }
        plain += if c == SOFT_BREAK { 1 } else { c.len_utf8() };
    }
    shown.len()
}

/// The mark's outline (`makeRarityMark`): the singular diamond, a 28 px
/// square turned 45°; else `blotPoints(20, 16, 0.18)`, a ring of twenty
/// points each pushed in or out by up to 18%, from `dice`.
fn mark_outline(tier: Tier, dice: &mut fastrand::Rng) -> Vec<(f32, f32)> {
    if tier == Tier::Singular {
        let r = 14.0 * std::f32::consts::SQRT_2;
        return vec![(0.0, -r), (r, 0.0), (0.0, r), (-r, 0.0)];
    }
    (0..20)
        .map(|i| {
            let a = i as f32 / 20.0 * std::f32::consts::TAU;
            let r = 16.0 * (1.0 + (dice.f32() * 2.0 - 1.0) * 0.18);
            (a.cos() * r, a.sin() * r)
        })
        .collect()
}

/// `p` inside the closed outline `points` (even-odd).
fn inside(points: &[(f32, f32)], p: (f32, f32)) -> bool {
    let mut odd = false;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let ((xi, yi), (xj, yj)) = (points[i], points[j]);
        if (yi > p.1) != (yj > p.1) && p.0 < (xj - xi) * (p.1 - yi) / (yj - yi) + xi {
            odd = !odd;
        }
        j = i;
    }
    odd
}

/// `p` within `half` of the closed outline `points`.
fn near_outline(points: &[(f32, f32)], p: (f32, f32), half: f32) -> bool {
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let ((ax, ay), (bx, by)) = (points[j], points[i]);
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((p.0 - ax) * dx + (p.1 - ay) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
        if (ax + t * dx - p.0).hypot(ay + t * dy - p.1) <= half {
            return true;
        }
        j = i;
    }
    false
}

/// The homes learned for `plate` (`loadSlotHomes`), per slot, from Deck's
/// settings file; none for a plate never sealed.
pub fn learned(settings: Option<&std::path::Path>, plate: &str) -> [Option<Home>; 4] {
    let mut homes = [None; 4];
    let Some(stored) = settings.and_then(settings::read) else { return homes };
    let Some(plate) = stored.get(super::panel::SETTINGS).and_then(|f| f.get(HOMES)).and_then(|h| h.get(plate)) else {
        return homes;
    };
    for slot in [Slot::Name, Slot::TypeLine, Slot::Description] {
        let Some(geo) = plate.get(slot.key()) else { continue };
        let read = |key: &str| geo.get(key).and_then(Value::as_f64).map(|v| v as f32);
        let seed = default_home(slot);
        homes[slot.index()] = Some(Home {
            left: read("left").unwrap_or(seed.left),
            top: read("top").unwrap_or(seed.top),
            scale: read("scaleX").unwrap_or(seed.scale),
            width: read("width").unwrap_or(seed.width),
        });
    }
    homes
}

/// The slots' homes kept for `plate` (`saveSlotHomes`, at the Press),
/// beside every other plate's.
pub fn remember(settings: Option<&std::path::Path>, plate: &str, homes: Value) {
    let mut all = settings
        .and_then(settings::read)
        .and_then(|stored| stored.get(super::panel::SETTINGS)?.get(HOMES).filter(|h| h.is_object()).cloned())
        .unwrap_or_else(object);
    put(&mut all, plate, homes);
    super::panel::store(settings, HOMES, all);
}
