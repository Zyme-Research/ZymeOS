//! The composition: a `.zyme` document, which layer is being worked on, and
//! the view of it on screen. Only what a gesture changed is flattened again,
//! onto white, the paper, and during a gesture the layers under the one it
//! changes are kept flat, so only that one and those above it are composited.

use std::path::{Path, PathBuf};

use image::RgbaImage;
use image::imageops::{self, FilterType};
use slint::{Image, SharedPixelBuffer};
use zyme_format::{Adjust, Area, Blend, Document, Effect, Filter, Layer, LayerProps, Mask};

use crate::history::{Cap, Change, History, Snapshot, Step};
use crate::mask;
use crate::mirror::{Flip, Links, Mirror, Twin};
use crate::overlay::{self, Overlay, Standing};
use crate::perf;
use crate::rect::Rect;
use crate::reveal::{premultiply, unpremultiply};
use crate::selection::{self, Selection};
use crate::tiles::Grid;
use crate::transform::Pose;
use crate::view::{Ground, Shown, Sight, View};
use crate::warp::{self, Bend};

/// An import lands this large, at most, on each side of the canvas.
const PLACED: f32 = 0.65;

/// How far each import cascades, down and right, from one still where it
/// landed, so every one stays grabbable (`core/app-feel.md` §3.2).
const CASCADE: i32 = 36;

/// A pixel at this alpha or below (25 of 255, just under 10%) doesn't count
/// as the layer showing there, for Move's picking ([129]): a soft edge's
/// faint fringe, or a near-clear wash, lets the click through.
pub(crate) const PICK_ALPHA: u8 = 25;

/// How far a blur adjustment layer ([133]) may reach, in canvas pixels,
/// and still be drawn exactly while its mask is painted: past it, the
/// blur of what's below is made once at the press, averaged down so it
/// reaches about this far at its own size, and each dab mixes it in from
/// there (`Effected`); the release draws it exactly. Measured at 4096²
/// in a release build (`adjustment_timing`), a frame of a 600-pixel brush
/// on the mask costs about 6 ms drawn exactly at a reach of 8 and 11 ms at
/// 24, and about 3 ms from the averaged-down effect at any reach, so up to
/// 24 the strokes stay exact and within a frame.
pub(crate) const EXACT_REACH: u32 = 24;

/// Where the top layer landed: the centre of its landing slot and the
/// rectangle it covered then. While it still covers that, it hasn't been
/// moved, and the next import cascades from that slot.
#[derive(Clone, Copy)]
struct Landing {
    index: usize,
    centre: (i32, i32),
    at: Rect,
}

pub struct Piece {
    pub doc: Document,
    /// Index into `doc.layers` (bottom to top) of the layer being worked on.
    current: Option<usize>,
    /// Where it was last saved: saving again writes there.
    pub saved_to: Option<PathBuf>,
    /// Changed since it was last saved.
    pub unsaved: bool,
    flat: RgbaImage,
    /// The canvas on screen ([178], `view`): the flatten's halvings and the
    /// two views, only what the screen shows, at its own pixels.
    view: View,
    /// Where the canvas is on screen (`look`); `None` shows it whole at 1:1.
    sight: Option<Sight>,
    /// What's changed since the view was last drawn, on the canvas: a
    /// change to a layer under a blur adjustment layer ([133]) spreads by
    /// the blur's reach, so `redraw` grows it by every blur's.
    dirty: Rect,
    /// What's changed since the view was last drawn that spreads no
    /// further: an adjustment layer's own mask painted, grown already by
    /// the blurs above it.
    exact: Rect,
    /// The effect of the current blur adjustment layer on `below`, made
    /// averaged down while its mask is painted or its settings dragged
    /// (`EXACT_REACH`, `adjust_effect`), and what's been drawn from it
    /// since: the next redraw after `drop_below` draws that exactly.
    effected: Option<Effected>,
    coarse: Rect,
    /// The current adjustment layer's effect before its settings started
    /// changing live (`adjust_effect`), until they're let go
    /// (`settle_props`): one undo step.
    adjusting_effect: Option<(usize, Effect)>,
    /// The flatten of every layer under the current one, the canvas's size,
    /// while a gesture runs: it changes only the current layer, so a redraw
    /// copies this in and composites from the current layer up. Allocated at
    /// the first gesture and reused for every later one.
    below: RgbaImage,
    /// The layer `below` lies under, while it's kept: the current one, or
    /// the lowest of a group's Move ([162]).
    below_of: Option<usize>,
    /// The tiles of `below` flattened so far: it's made a tile at a time,
    /// as frames reach them (`hold_area`, [180]).
    below_held: Grid<()>,
    /// Where the layers under `below_of` are: `below` is clear elsewhere.
    below_covers: Rect,
    /// Where anything was ever flattened into `below`'s buffer: it's clear
    /// everywhere else already, as it was allocated, so a hold clears
    /// only this.
    below_written: Rect,
    /// The flatten of every layer over the ones a Move is moving, onto
    /// clear, the canvas's size, as a layer of its own, while that Move
    /// holds it (`hold_above`): a frame composites it over the moving
    /// layers rather than every layer above them ([162]). Allocated at
    /// the first Move and reused.
    above: Layer,
    /// The lowest layer in `above`, while it's kept, and where those
    /// layers cover the canvas: what's drawn there from it joins `coarse`,
    /// drawn exactly again once it's let go, as `effected`'s is.
    above_of: Option<usize>,
    above_covers: Rect,
    /// A Move's, resize's, turn's, distort's or warp's drag shown at the
    /// view's pixels ([179], `overlay`), while it runs: the flatten waits
    /// for the release, and what's changed (`dirty`) gathers till then.
    overlay: Option<Overlay>,
    /// Drags may be shown as an overlay: on, but for the tests that
    /// compare with the flatten every frame.
    pub(crate) overlays: bool,
    /// An app holds the view (`hold_view`, [452]): the overlay is its.
    held_view: bool,
    /// Each layer's pixels as an image of their own, by index, made when the
    /// layer first hangs off the canvas and again after its pixels change:
    /// what shows of it past the edge, under the crop matte. Each with the
    /// HSL (and filter, [433]) it was made through: another makes it
    /// again.
    loose: Vec<Option<((Adjust, Filter), Image)>>,
    /// Where the last import landed, for the next one to cascade from.
    landed: Option<Landing>,
    /// The layer a stroke grew to cover the canvas, until it's trimmed.
    grown: Option<Grown>,
    /// Each layer's kept warp or kept pose, by index, from its first warp
    /// (or turn or distort) until something else changes its pixels
    /// (`repixeled`). In memory only, never saved.
    kept: Vec<Option<Kept>>,
    /// Whether poses and warps are kept at all (`Canvas::keeping_poses`):
    /// on, Z's way, a release keeps them so the next transform maps from
    /// the source; off, Promise's ([206]), nothing is kept and every
    /// release resamples the pixels as they are.
    keeps: bool,
    /// Undo, when the app turned it on (`Canvas::with_undo`); `None` keeps
    /// nothing and costs nothing.
    history: Option<History>,
    /// The current layer as the gesture under way found it, while undo is on.
    pending: Option<Snapshot>,
    /// A brush stroke's `pending` hasn't its pixels yet: the layer's own
    /// are still them, but where the stroke reaches, and the stroke keeps
    /// those (`begin_stroke_step`, [180]).
    deferred: bool,
    /// The layer whose mask the brushes paint, by index: while it's the
    /// current layer and has a mask, its mask is targeted, not its pixels.
    mask_target: Option<usize>,
    /// The view shows the current layer's mask alone, as grey over the
    /// whole canvas (Photoshop's Alt + click on a mask, [96]), while it
    /// has one.
    viewing_mask: bool,
    /// Mirror's switch and axis ([89], `mirror`): off unless an app turns
    /// it on.
    pub mirror: Mirror,
    /// Which layers are linked twins, for the session only.
    links: Links,
    /// A gesture (`begin_step`) is under way, undo on or off: its end
    /// mirrors it onto the current layer's twins.
    gesture: bool,
    /// The twins' props at the gesture's press, while undo is on: a move
    /// moves them live, so their step needs where they were.
    twin_props: Vec<(usize, LayerProps)>,
    /// The layers selected besides the current one ([102]), by index: the
    /// Layers panel's Mod + click and Shift + click. Kept in step with the
    /// layers as they come, go and move; empty is the current layer alone.
    picked: Vec<usize>,
    /// The other layers a group's gesture works on (`begin_group_step`),
    /// while it's under way, and each as its press found them, while undo
    /// is on.
    group: Vec<usize>,
    group_pending: Vec<Snapshot>,
    /// Layers whose props a slider is changing live (`adjust_opacity`),
    /// with their props before its first change: one undo step when it's
    /// let go (`settle_props`).
    adjusting: Vec<(usize, LayerProps)>,
}

/// What's kept beside a layer for its next gesture, until its pixels
/// change: a warp's lattice, or a turn's or distort's pose. One or the
/// other: either ends the other, since each changes the pixels.
enum Kept {
    Bend(Bend),
    Pose(Pose),
}

/// A layer grown to cover the canvas for a stroke (`Piece::grow_to_canvas`):
/// which one, and the rectangle it covered before, which the trim keeps.
#[derive(Clone, Copy)]
struct Grown {
    index: usize,
    at: Rect,
}

/// The effect of a blur adjustment layer on the layers under it, averaged
/// down `factor` times each way and blurred at that size: a preview of it
/// to mix in while its mask is painted or its radius dragged ([133]).
struct Effected {
    small: RgbaImage,
    factor: u32,
}

impl Effected {
    /// `effect` of `below` averaged down `factor` times, if it's a blur and
    /// the factor is more than 1.
    fn of(below: &RgbaImage, effect: Effect, factor: u32) -> Option<Effected> {
        let Effect::Blur { radius } = effect else { return None };
        // Half over the whole factor, so `shrink` takes exactly it.
        let mut small = warp::shrink(below, 1.0 / (factor as f32 + 0.5))?;
        let mut blur = Layer::adjustment(String::new(), Effect::Blur { radius: radius / factor as f32 }, 0, 0);
        if let Some(mask) = &mut blur.mask {
            mask.enabled = false;
        }
        let (width, height) = small.dimensions();
        zyme_format::composite_area(std::slice::from_ref(&blur), &mut small, Area { x: 0, y: 0, width, height });
        Some(Effected { small, factor })
    }

    /// The effect at canvas pixel (`x`, `y`): the averaged-down blur
    /// sampled between its four nearest pixels, in premultiplied alpha.
    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let (width, height) = self.small.dimensions();
        let along = |at: u32, side: u32| {
            let at = ((at as f32 + 0.5) / self.factor as f32 - 0.5).clamp(0.0, (side - 1) as f32);
            let low = at.floor() as u32;
            (low, (low + 1).min(side - 1), at - low as f32)
        };
        let ((x0, x1, fx), (y0, y1, fy)) = (along(x, width), along(y, height));
        let mut sum = [0.0f32; 4];
        for (px, py, weight) in
            [(x0, y0, (1.0 - fx) * (1.0 - fy)), (x1, y0, fx * (1.0 - fy)), (x0, y1, (1.0 - fx) * fy), (x1, y1, fx * fy)]
        {
            let pixel = premultiply(*self.small.get_pixel(px, py));
            sum.iter_mut().zip(pixel).for_each(|(sum, c)| *sum += c * weight);
        }
        unpremultiply(sum).0
    }
}

/// How far the blur adjustment layers ([133]) among `layers` reach
/// together, in canvas pixels: what a change under them spreads by.
fn reach(layers: &[Layer]) -> i32 {
    layers
        .iter()
        .filter(|layer| layer.props.visible && layer.props.opacity > 0.0)
        .filter_map(|layer| layer.effect.filter(|effect| !effect.is_none()))
        .fold(0i32, |reach, effect| reach.saturating_add(effect.margin() as i32))
}

/// `layer`'s own pixels (not through its adjustment or mask) with `effect`
/// laid over them through `selection`, as an adjustment layer covering
/// the layer would composite over it in a flatten (`zyme_format`'s own
/// compositing, so it's the same maths as Z's): a blur reads past the
/// layer's edge from its edge, as a flatten reads past the canvas's. The
/// layer's size. The one place a bake's mask is made, so a selection
/// limits it ([207]; Promise's Select, [208]).
pub fn effected(layer: &Layer, effect: Effect, selection: Option<&Selection>) -> RgbaImage {
    let (width, height) = layer.pixels().dimensions();
    let mut over = Layer::adjustment(String::new(), effect, width, height);
    over.mask = Some(mask::made((width, height), (layer.props.x, layer.props.y), selection));
    let mut pixels = layer.pixels().clone();
    zyme_format::composite_area(std::slice::from_ref(&over), &mut pixels, Area { x: 0, y: 0, width, height });
    pixels
}

/// The name a new adjustment layer gets ([133]): its effect's, as Z and
/// Promise show it, noise as Dust ([470]). A layer saved with an older name
/// keeps it. Only Z and Promise read this; Deck names its own cards.
pub fn adjustment_name(effect: Effect) -> &'static str {
    match effect {
        Effect::Blur { .. } => "Blur",
        Effect::Noise { .. } => "Dust",
        Effect::Hsv { .. } => "Hue/Saturation",
    }
}

/// Where Arrange moves the current layer in the stack ([101]):
/// Photoshop's Mod + ] and Mod + [, and with Shift to the top or the
/// bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrange {
    Up,
    Down,
    Top,
    Bottom,
}

/// What Merge does to the stack ([103]), Photoshop's: one undo step each,
/// and each severs the lineage of what it merges (`CONTEXT.md` §4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Merge {
    /// Mod + E: the current layer into the one below; with several
    /// selected, they merge (`Selected`).
    Down,
    /// The selected layers into one, at the topmost one's place.
    Selected,
    /// Mod + Shift + E: the visible layers into one, at the topmost
    /// one's place; the hidden ones stay as they are.
    Visible,
    /// Every visible layer into one the canvas's size; the hidden ones go.
    Flatten,
}

/// The name Flatten image gives its one layer. Z has no locked Background
/// layer, and its paper isn't a layer, so it isn't Photoshop's.
pub const FLATTENED: &str = "Flattened";

/// The layer worked on after layer `index` goes, of the `count` left: the
/// one under it, or the bottom one; none with none left.
fn below(index: usize, count: usize) -> Option<usize> {
    (count > 0).then(|| index.saturating_sub(1).min(count - 1))
}

/// Where the layer at `index` is after the one at `from` moves to `to`:
/// the moved one is at `to`, and those it passed shift by one to make room.
pub(crate) fn moved_index(index: usize, from: usize, to: usize) -> usize {
    if index == from {
        to
    } else if from < to && (from + 1..=to).contains(&index) {
        index - 1
    } else if to < from && (to..from).contains(&index) {
        index + 1
    } else {
        index
    }
}

/// Something kept by layer index, moved with its layer from `from` to
/// `to`. It may be shorter than the stack (what's past its end is
/// nothing), so it grows with blanks where the move needs them.
pub(crate) fn move_slot<T>(slots: &mut Vec<Option<T>>, from: usize, to: usize) {
    let slot = if from < slots.len() { slots.remove(from) } else { None };
    if slots.len() < to {
        slots.resize_with(to, || None);
    }
    slots.insert(to, slot);
}

/// A layer that hangs off the canvas, as the view shows it: its own pixels,
/// where it lies on the canvas and how opaque. The canvas covers the part on
/// it, so only what hangs off is seen.
pub struct Overhang {
    pub image: Image,
    pub at: Rect,
    pub opacity: f32,
}

/// Where Canvas size holds the piece while the canvas grows or shrinks
/// around it: one of nine points, its `column` and `row` each 0, 1 or 2
/// (left, middle, right; top, middle, bottom). The layers keep their
/// pixels and their places relative to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchor {
    pub column: u8,
    pub row: u8,
}

impl Anchor {
    /// The middle: Canvas size's default.
    pub const CENTRE: Anchor = Anchor { column: 1, row: 1 };

    /// The nine, row by row from the top left.
    pub const ALL: [Anchor; 9] = {
        let mut all = [Anchor::CENTRE; 9];
        let mut i = 0;
        while i < 9 {
            all[i] = Anchor { column: (i % 3) as u8, row: (i / 3) as u8 };
            i += 1;
        }
        all
    };

    /// The anchor at `index` in `ALL`, if there is one.
    pub fn from_index(index: usize) -> Option<Anchor> {
        Anchor::ALL.get(index).copied()
    }

    /// Its index in `ALL`.
    pub fn index(self) -> usize {
        usize::from(self.row) * 3 + usize::from(self.column)
    }

    /// How far everything moves, in canvas pixels, when the canvas goes
    /// from `from` to `to` around this anchor: none at the left or top, the
    /// whole change at the right or bottom, half of it (rounded down) in the
    /// middle.
    pub fn shift(self, from: (u32, u32), to: (u32, u32)) -> (i32, i32) {
        let along = |part: u8, from: u32, to: u32| {
            ((i64::from(to) - i64::from(from)) * i64::from(part.min(2))).div_euclid(2) as i32
        };
        (along(self.column, from.0, to.0), along(self.row, from.1, to.1))
    }
}

impl Default for Anchor {
    fn default() -> Anchor {
        Anchor::CENTRE
    }
}

impl Piece {
    /// An empty piece `width` × `height` pixels: the size belongs to the
    /// piece, and the app chooses it (Z asks; Promise is always 1600 × 2000).
    pub fn new(width: u32, height: u32) -> Piece {
        Piece {
            doc: Document::new(width, height),
            current: None,
            saved_to: None,
            unsaved: false,
            flat: RgbaImage::new(width, height),
            view: View::new(Ground::default()),
            sight: None,
            dirty: Rect::sized(0, 0, width, height),
            exact: Rect::sized(0, 0, 0, 0),
            effected: None,
            coarse: Rect::sized(0, 0, 0, 0),
            adjusting_effect: None,
            below: RgbaImage::new(0, 0),
            below_of: None,
            below_held: Grid::new((0, 0)),
            below_covers: Rect::sized(0, 0, 0, 0),
            below_written: Rect::sized(0, 0, 0, 0),
            above: Layer::new(String::new(), RgbaImage::new(0, 0)),
            above_of: None,
            above_covers: Rect::sized(0, 0, 0, 0),
            overlay: None,
            overlays: true,
            held_view: false,
            loose: Vec::new(),
            landed: None,
            grown: None,
            kept: Vec::new(),
            keeps: true,
            history: None,
            pending: None,
            deferred: false,
            mask_target: None,
            viewing_mask: false,
            mirror: Mirror::default(),
            links: Links::default(),
            gesture: false,
            twin_props: Vec::new(),
            picked: Vec::new(),
            group: Vec::new(),
            group_pending: Vec::new(),
            adjusting: Vec::new(),
        }
    }

    pub fn current(&self) -> Option<usize> {
        self.current
    }

    /// The canvas's size, in its own pixels: the document's.
    pub fn size(&self) -> (u32, u32) {
        (self.doc.width, self.doc.height)
    }

    /// The whole canvas, as a rectangle.
    pub fn bounds(&self) -> Rect {
        Rect::sized(0, 0, self.doc.width, self.doc.height)
    }

    /// Canvas size: the canvas becomes `size`, held at `anchor`. Every layer
    /// keeps its pixels and moves with the anchor; what falls past the new
    /// edge hangs off it, as a layer moved there does. With undo on it's one
    /// step, which keeps only the two sizes and the shift. Nothing happens
    /// during a gesture, or for the size it already is. True if it changed.
    pub(crate) fn resize(&mut self, size: (u32, u32), anchor: Anchor) -> bool {
        let before = self.size();
        if self.pending.is_some() || size == before || size.0 == 0 || size.1 == 0 {
            return false;
        }
        let shift = anchor.shift(before, size);
        self.reshape(size, shift);
        if let Some(history) = &mut self.history {
            history.push(Step::Canvas { before, after: size, shift });
        }
        self.unsaved = true;
        true
    }

    /// The canvas becomes `size` with every layer moved by `shift`: the
    /// work of Canvas size, done and undone.
    fn reshape(&mut self, size: (u32, u32), shift: (i32, i32)) {
        for layer in &mut self.doc.layers {
            layer.props.x += shift.0;
            layer.props.y += shift.1;
        }
        (self.doc.width, self.doc.height) = size;
        // The cascade's slot was on the old canvas.
        self.landed = None;
        self.drop_below();
        self.reframe();
    }

    /// The flatten and the view made again at the document's size, if it
    /// changed, and all of it drawn again.
    fn reframe(&mut self) {
        let (width, height) = self.size();
        if self.flat.dimensions() != (width, height) {
            self.flat = RgbaImage::new(width, height);
            self.view.reset();
            self.below = RgbaImage::new(0, 0);
            self.above.set_pixels(RgbaImage::new(0, 0));
        }
        self.dirty = self.bounds();
    }

    /// Works on layer `index`, if there is one, and on it alone: a plain
    /// click on its row.
    pub fn choose(&mut self, index: usize) {
        if index < self.doc.layers.len() {
            self.picked.clear();
            self.make_current(index);
        }
    }

    /// Layer `index` becomes the current one, the selection otherwise as
    /// it is.
    fn make_current(&mut self, index: usize) {
        // Another layer's mask isn't the one being viewed.
        if self.current != Some(index) {
            self.view_mask(false);
        }
        self.current = Some(index);
        self.drop_below();
    }

    /// The selected layers, bottom first ([102]): the current one and
    /// those picked with it. None with no layer.
    pub fn selected(&self) -> Vec<usize> {
        let count = self.doc.layers.len();
        let mut selected: Vec<usize> =
            self.picked.iter().copied().chain(self.current).filter(|&index| index < count).collect();
        selected.sort_unstable();
        selected.dedup();
        selected
    }

    /// Layer `index` is selected: the current one, or picked with it.
    pub fn is_selected(&self, index: usize) -> bool {
        index < self.doc.layers.len() && (self.current == Some(index) || self.picked.contains(&index))
    }

    /// Mod + click on a layer's row: it's added to the selection and is
    /// the current layer (the one clicked last), or, selected already, it
    /// leaves the selection, and the topmost left is current. The last
    /// selected layer stays. True if the selection changed.
    pub fn pick(&mut self, index: usize) -> bool {
        if index >= self.doc.layers.len() || self.gesture {
            return false;
        }
        match self.current {
            None => {
                self.choose(index);
                true
            }
            Some(current) if current == index => {
                let Some(top) = self.picked.iter().copied().filter(|&i| i != index).max() else { return false };
                self.picked.retain(|&i| i != top && i != index);
                self.make_current(top);
                true
            }
            Some(_) if self.picked.contains(&index) => {
                self.picked.retain(|&i| i != index);
                true
            }
            Some(current) => {
                self.picked.push(current);
                self.make_current(index);
                true
            }
        }
    }

    /// Shift + click on a layer's row: every layer from the current one
    /// to it is selected, and nothing else; the current layer stays, so
    /// it anchors the next range. True if the selection changed.
    pub fn pick_range(&mut self, index: usize) -> bool {
        if index >= self.doc.layers.len() || self.gesture {
            return false;
        }
        let Some(current) = self.current else {
            self.choose(index);
            return true;
        };
        let before = self.selected();
        self.picked = (current.min(index)..=current.max(index)).filter(|&i| i != current).collect();
        self.selected() != before
    }

    /// The selected layers a group's gesture moves or transforms ([102]),
    /// the current one first: with Mirror on, a twin of one already in
    /// isn't, since it follows that one by mirroring (`mirror`). Nor is an
    /// adjustment layer ([133]): Move and Warp don't apply to one.
    pub(crate) fn sources(&self) -> Vec<usize> {
        let count = self.doc.layers.len();
        let Some(current) = self.current.filter(|&current| current < count) else { return Vec::new() };
        let mut sources: Vec<usize> = Vec::new();
        let mut followers: Vec<usize> = Vec::new();
        for index in std::iter::once(current).chain(self.selected().into_iter().filter(|&i| i != current)) {
            if followers.contains(&index) || self.is_adjustment(index) {
                continue;
            }
            sources.push(index);
            followers.extend(self.twins_of(index).into_iter().map(|(twin, _)| twin));
        }
        sources
    }

    /// More than one layer moves and transforms together (`sources`).
    pub(crate) fn grouped(&self) -> bool {
        self.sources().len() > 1
    }

    /// Where the group's layers cover the canvas together (`sources`):
    /// the bounds a group's handles, turn and distort work on. The current
    /// layer's alone when it's alone.
    pub(crate) fn group_rect(&self) -> Rect {
        self.sources().into_iter().fold(Rect::sized(0, 0, 0, 0), |rect, index| rect.union(self.rect_of(index)))
    }

    /// Sets the selected layers' blend mode, where it's a change. One undo
    /// step, whatever the count.
    pub fn set_blend(&mut self, blend: Blend) {
        let selected = self.selected();
        self.change_props(&selected, |props| props.blend = blend);
    }

    /// The eye on layer `index`'s row: it's hidden, or shown, and with it
    /// every selected layer, if it's one of them. One undo step. True if
    /// anything changed.
    pub fn toggle_visible(&mut self, index: usize) -> bool {
        let Some(visible) = self.doc.layers.get(index).map(|layer| !layer.props.visible) else { return false };
        let layers = if self.is_selected(index) { self.selected() } else { vec![index] };
        self.change_props(&layers, |props| props.visible = visible)
    }

    /// Renames layer `index` ([140]): its row's name, typed. Trimmed; an
    /// empty name, or the one it has, changes nothing. One undo step. True
    /// if it changed.
    pub fn rename_layer(&mut self, index: usize, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || self.pending.is_some() {
            return false;
        }
        self.change_props(&[index], |props| name.clone_into(&mut props.name))
    }

    /// Sets the selected layers' opacity (0–1) live, as a slider drags:
    /// no step yet, until it's let go (`settle_props`). True if anything
    /// changed.
    pub fn adjust_opacity(&mut self, opacity: f32) -> bool {
        if self.pending.is_some() {
            return false;
        }
        let opacity = opacity.clamp(0.0, 1.0);
        let selected = self.selected();
        if self.adjusting.is_empty() {
            self.adjusting =
                selected.iter().filter_map(|&i| Some((i, self.doc.layers.get(i)?.props.clone()))).collect();
        }
        let mut area = Rect::sized(0, 0, 0, 0);
        for &index in &selected {
            let rect = self.rect_of(index);
            let Some(layer) = self.doc.layers.get_mut(index).filter(|l| l.props.opacity != opacity) else { continue };
            layer.props.opacity = opacity;
            area = area.union(rect);
        }
        if area.is_empty() {
            return false;
        }
        self.touch(area);
        self.unsaved = true;
        // A held view shows the moving layer's opacity as it changes.
        if !selected.iter().all(|&index| self.holds_view_of(index)) {
            self.drop_below();
        }
        true
    }

    /// Sets the current layer's adjustment live, as the Adjust section's
    /// sliders move: hue, saturation and lightness ([122]), brightness and
    /// contrast ([131]). The current layer alone, whatever else is
    /// selected. No step yet, until the slider is let go (`settle_props`).
    /// True if anything changed.
    pub fn adjust_layer(&mut self, adjust: Adjust) -> bool {
        // An adjustment layer's own adjustment isn't used ([132]).
        if self.pending.is_some() || self.gesture || self.on_adjustment() {
            return false;
        }
        let adjust = adjust.clamped();
        let Some(index) = self.current.filter(|&index| index < self.doc.layers.len()) else { return false };
        if self.doc.layers[index].props.adjust == adjust {
            return false;
        }
        if !self.adjusting.iter().any(|(at, _)| *at == index) {
            self.adjusting.push((index, self.doc.layers[index].props.clone()));
        }
        let rect = self.rect_of(index);
        self.doc.layers[index].props.adjust = adjust;
        self.touch(rect);
        self.unsaved = true;
        if !self.holds_view_of(index) {
            self.drop_below();
        }
        true
    }

    /// Sets the current layer's CSS filter live ([433], Deck's Ghost,
    /// Stain and Hue): `hue-rotate()`, `saturate()`, `brightness()` and
    /// `contrast()`, as `adjust_layer` sets its adjust. No step yet, until
    /// the slider is let go (`settle_props`). True if anything changed.
    pub fn filter_layer(&mut self, filter: Filter) -> bool {
        if self.pending.is_some() || self.gesture || self.on_adjustment() {
            return false;
        }
        let filter = filter.clamped();
        let Some(index) = self.current.filter(|&index| index < self.doc.layers.len()) else { return false };
        if self.doc.layers[index].props.filter == filter {
            return false;
        }
        if !self.adjusting.iter().any(|(at, _)| *at == index) {
            self.adjusting.push((index, self.doc.layers[index].props.clone()));
        }
        let rect = self.rect_of(index);
        self.doc.layers[index].props.filter = filter;
        self.touch(rect);
        self.unsaved = true;
        // A held view puts the looks on at its own size ([452]).
        if !self.holds_view_of(index) {
            self.drop_below();
        }
        true
    }

    /// A new adjustment layer of `effect` ([133]) directly above the
    /// current layer (at the top with none), covering the whole canvas
    /// ([155]): its mask is what `selection` selects (its feather too), or
    /// with none all white, inverted if it `hides` (Hide all: black, so it
    /// changes nothing until it's painted in). It's the current layer
    /// after, alone. One undo step. Nothing happens during a gesture. True
    /// if it did.
    pub(crate) fn add_adjustment(&mut self, effect: Effect, selection: Option<&Selection>, hides: bool) -> bool {
        if self.gesture || self.pending.is_some() {
            return false;
        }
        self.settle_props();
        self.view_mask(false);
        let current = self.current;
        let index = current.map_or(self.doc.layers.len(), |current| current + 1).min(self.doc.layers.len());
        let (width, height) = self.size();
        let mut layer = Layer::adjustment(adjustment_name(effect), effect, width, height);
        let mut made = mask::made((width, height), (0, 0), selection);
        if hides {
            made.invert();
        }
        layer.mask = Some(made);
        let picked = std::mem::take(&mut self.picked);
        self.insert(index, layer);
        self.push_steps(vec![
            Step::Picked { picked, forward: false },
            Step::Added { index, current, layer: None },
            Step::Picked { picked: Vec::new(), forward: true },
        ]);
        self.unsaved = true;
        true
    }

    /// Sets the current adjustment layer's effect live ([133]), as its
    /// settings' sliders move: the layers under it are held flat, and a
    /// blur is drawn from what's below averaged down near the display
    /// `scale` (and no further than `EXACT_REACH` at that size), so a drag
    /// costs about the same at any radius (`core/app-feel.md` §3.2:
    /// preview cheap, commit once). No step yet, until it's let go
    /// (`settle_props`), which draws it exactly. Not during a gesture, or
    /// on a layer that isn't an adjustment layer, or for another type of
    /// effect. True if it changed.
    pub(crate) fn adjust_effect(&mut self, effect: Effect, scale: f32) -> bool {
        if self.pending.is_some() || self.gesture {
            return false;
        }
        let Some(index) = self.current.filter(|&index| self.is_adjustment(index)) else { return false };
        let Some(before) = self.doc.layers[index].effect else { return false };
        if before == effect || std::mem::discriminant(&before) != std::mem::discriminant(&effect) {
            return false;
        }
        if self.adjusting_effect.is_none() {
            self.adjusting_effect = Some((index, before));
        }
        self.doc.layers[index].effect = Some(effect);
        if self.below_of != Some(index) {
            self.drop_below();
            self.hold_under();
        }
        self.effected = self.coarse_effect(scale);
        self.exact = self.bounds();
        self.unsaved = true;
        true
    }

    /// What a slider changed live (`adjust_opacity`, `adjust_layer`) put
    /// back, with no step. True if anything was changed.
    #[cfg(test)]
    pub(crate) fn revert_props(&mut self) -> bool {
        let adjusting = std::mem::take(&mut self.adjusting);
        let mut area = Rect::sized(0, 0, 0, 0);
        if let Some((index, before)) = self.adjusting_effect.take()
            && let Some(layer) = self.doc.layers.get_mut(index).filter(|layer| layer.effect != Some(before))
        {
            layer.effect = Some(before);
            area = self.bounds();
        }
        for (index, before) in adjusting {
            let rect = self.rect_of(index);
            let Some(layer) = self.doc.layers.get_mut(index).filter(|layer| layer.props != before) else { continue };
            layer.props = before;
            area = area.union(rect.union(self.rect_of(index)));
        }
        if area.is_empty() {
            return false;
        }
        self.touch(area);
        self.drop_below();
        true
    }

    /// A slider let go: what it changed since its first change is one
    /// undo step (`adjust_opacity`). Anything that records a step settles
    /// first.
    pub fn settle_props(&mut self) {
        let adjusting = std::mem::take(&mut self.adjusting);
        let current = self.current;
        // An adjustment layer's settings dragged live ([133]): their step,
        // and what was drawn from the averaged-down effect is drawn exactly.
        if let Some((index, before)) = self.adjusting_effect.take() {
            if let Some(after) = self.doc.layers.get(index).and_then(|layer| layer.effect).filter(|e| *e != before) {
                self.push_steps(vec![Step::Effect { index, before, after }]);
            }
            self.drop_below();
        }
        let steps: Vec<Step> = adjusting
            .into_iter()
            .filter_map(|(index, before)| {
                let layer = self.doc.layers.get(index).filter(|layer| layer.props != before)?;
                let size = layer.pixels().dimensions();
                Some(Step::Layer(Change::props(index, current, before, layer.props.clone(), size)))
            })
            .collect();
        self.push_steps(steps);
    }

    /// `change` made to the props of `layers`, where it changes them: one
    /// undo step for all of them. During a gesture, its own step takes the
    /// change in. True if anything changed.
    fn change_props(&mut self, layers: &[usize], change: impl Fn(&mut LayerProps)) -> bool {
        self.settle_props();
        let current = self.current;
        let mut steps = Vec::new();
        let mut area = Rect::sized(0, 0, 0, 0);
        for &index in layers {
            let rect = self.rect_of(index);
            let Some(layer) = self.doc.layers.get_mut(index) else { continue };
            let before = layer.props.clone();
            change(&mut layer.props);
            if layer.props == before {
                continue;
            }
            let size = layer.pixels().dimensions();
            steps.push(Step::Layer(Change::props(index, current, before, layer.props.clone(), size)));
            area = area.union(rect);
        }
        if steps.is_empty() {
            return false;
        }
        if self.pending.is_none() {
            self.push_steps(steps);
        }
        self.touch(area);
        self.unsaved = true;
        self.drop_below();
        true
    }

    /// `steps` recorded as one undo step, while undo is on.
    fn push_steps(&mut self, mut steps: Vec<Step>) {
        if let Some(history) = &mut self.history {
            match steps.len() {
                0 => {}
                1 => history.push(steps.remove(0)),
                _ => history.push(Step::Many(steps)),
            }
        }
    }

    /// Flattens the layers under the current one into `below`, for a gesture
    /// that's about to change only the current layer. It costs one flatten of
    /// those layers, once, at the press.
    pub(crate) fn hold_below(&mut self) {
        self.hold_under();
        // A blur adjustment layer reaching far has its effect made once,
        // averaged down, for its mask's strokes to mix in ([133]).
        self.effected = self.coarse_effect(1.0);
    }

    /// The effect of the current adjustment layer on `below`, averaged
    /// down, if it's a blur whose reach past `EXACT_REACH`, or a display
    /// `scale` under 1 (a live drag, `adjust_effect`), makes that worth
    /// it; `None` draws it exactly.
    fn coarse_effect(&mut self, scale: f32) -> Option<Effected> {
        let index = self.below_of.filter(|&index| Some(index) == self.current)?;
        let layer = self.doc.layers.get(index).filter(|layer| layer.props.visible && layer.props.opacity > 0.0)?;
        let effect = layer.effect.filter(|effect| !effect.is_none())?;
        let by_reach = effect.margin().div_ceil(EXACT_REACH);
        let by_scale = (1.0 / scale.clamp(1e-3, 1.0)).floor() as u32;
        let factor = by_reach.max(by_scale);
        if factor <= 1 {
            return None;
        }
        self.hold_all();
        Effected::of(&self.below, effect, factor)
    }

    /// Flattens the layers under the lowest of a group's Move into
    /// `below` ([162]): its frames then composite from there up, not the
    /// whole stack.
    pub(crate) fn hold_group(&mut self) {
        if let Some(lowest) = self.gesture_layers().into_iter().min() {
            self.hold_under_at(lowest);
        }
    }

    /// Flattens the layers over the ones a Move moves into `above`, while
    /// the layers under them are held (`hold_below`, `hold_group`), so a
    /// frame composites only the moving layers and one picture over them
    /// ([162]). Only when every layer shown above is plain (normal blend,
    /// no adjustment layer): those composite onto clear and then over the
    /// rest as they would have one by one, to within rounding, which the
    /// release's exact redraw (`drop_below`) takes out.
    pub(crate) fn hold_above(&mut self) {
        self.above_of = None;
        let Some(top) = self.gesture_layers().into_iter().max() else { return };
        if self.below_of.is_none() || top + 1 >= self.doc.layers.len() {
            return;
        }
        let shown = |layer: &&Layer| layer.props.visible && layer.props.opacity > 0.0;
        let over = &self.doc.layers[top + 1..];
        if over.iter().filter(shown).any(|layer| layer.is_adjustment() || layer.props.blend != Blend::Normal) {
            return;
        }
        let covers = (top + 1..self.doc.layers.len())
            .filter(|&index| self.doc.layers.get(index).is_some_and(|layer| shown(&layer)))
            .fold(Rect::sized(0, 0, 0, 0), |covers, index| covers.union(self.rect_of(index)))
            .clip(self.doc.width, self.doc.height);
        if covers.is_empty() {
            return;
        }
        let size = self.size();
        let mut pixels = std::mem::take(self.above.pixels_mut());
        if pixels.dimensions() == size {
            pixels.fill(0);
        } else {
            pixels = RgbaImage::new(size.0, size.1);
        }
        zyme_format::composite_area(&self.doc.layers[top + 1..], &mut pixels, area(covers, size));
        self.above.set_pixels(pixels);
        self.above_of = Some(top + 1);
        self.above_covers = covers;
    }

    /// Flattens the layers under the current one into `below` (`hold_below`
    /// without the averaged-down effect).
    fn hold_under(&mut self) {
        if let Some(current) = self.current {
            self.hold_under_at(current);
        }
    }

    /// Holds the layers under layer `lowest` as `below`, made as frames
    /// need it (`hold_area`): at the press nothing is flattened ([180]; four
    /// 4096² layers under a brush's took 40 ms of its press).
    fn hold_under_at(&mut self, lowest: usize) {
        self.effected = None;
        let Some(current) = Some(lowest).filter(|&lowest| lowest < self.doc.layers.len()) else { return };
        let size = self.size();
        if self.below.dimensions() != size {
            self.below = RgbaImage::new(size.0, size.1);
            self.below_written = Rect::sized(0, 0, 0, 0);
        }
        self.keep_adjusted();
        // Only where those layers are: there the flatten splits into bands
        // that all have work, and everywhere else stays clear. An
        // adjustment layer among them covers the canvas.
        self.below_covers = (0..current)
            .fold(Rect::sized(0, 0, 0, 0), |covered, index| covered.union(self.rect_of(index)))
            .clip(size.0, size.1);
        self.below_held = Grid::new(size);
        self.below_of = Some(current);
    }

    /// Makes `below` whole where `rect` reaches: the tiles there not made
    /// yet are cleared and the layers under `below_of` flattened into them,
    /// together, as one area. A flatten of part of a stack is that part of
    /// the whole one's (`zyme_format::flatten_area`), so `below` made by
    /// pieces is the one made at once.
    fn hold_area(&mut self, rect: Rect) {
        let Some(current) = self.below_of.filter(|&index| index <= self.doc.layers.len()) else { return };
        let missing = self.below_held.missing(rect);
        if missing.is_empty() {
            return;
        }
        let size = self.size();
        let at = missing.iter().fold(Rect::sized(0, 0, 0, 0), |at, &(tx, ty)| at.union(self.below_held.rect(tx, ty)));
        let clear = at.intersect(self.below_written);
        if !clear.is_empty() {
            let (stride, span) = (size.0 as usize * 4, clear.x0 as usize * 4..clear.x1 as usize * 4);
            for row in self.below.chunks_exact_mut(stride).skip(clear.y0 as usize).take((clear.y1 - clear.y0) as usize)
            {
                row[span.clone()].fill(0);
            }
        }
        let covered = at.intersect(self.below_covers);
        if !covered.is_empty() {
            zyme_format::composite_area(&self.doc.layers[..current], &mut self.below, area(covered, size));
            self.below_written = self.below_written.union(covered);
        }
        let (columns, rows) = self.below_held.span(at);
        for ty in rows {
            for tx in columns.clone() {
                self.below_held.set((tx, ty), ());
            }
        }
    }

    /// Makes all of `below`: for what reads it whole (a drag's overlay, a
    /// blur adjustment's averaged-down effect).
    fn hold_all(&mut self) {
        self.hold_area(Rect::sized(0, 0, self.doc.width, self.doc.height));
    }

    /// Stops using `below`: at the end of a gesture, or when the stack changes
    /// under it. Its buffer stays for the next gesture.
    pub(crate) fn drop_below(&mut self) {
        self.below_of = None;
        self.above_of = None;
        self.end_overlay();
        // What was drawn from an averaged-down effect is drawn exactly.
        self.effected = None;
        self.exact = self.exact.union(std::mem::replace(&mut self.coarse, Rect::sized(0, 0, 0, 0)));
    }

    /// Shows the drag under way as an overlay ([179], `overlay`): the
    /// layers it moves (the current one, or a group's) drawn at the view's
    /// pixels over a picture of what's below them (the flatten `below`,
    /// held already) and under the layers above, sampled once, here. Not
    /// while the mask is viewed alone, while Mirror's twins follow a
    /// Move, or with a layer transformed the old way ([123]): those drags
    /// flatten every frame, as before. `eager`: the moving layers show as
    /// they are (a Move), so their pictures are made now too. True if it's
    /// shown so.
    pub(crate) fn hold_overlay(&mut self, eager: bool) -> bool {
        self.overlay = None;
        let moving = self.gesture_layers();
        let Some(lowest) = moving.iter().copied().min() else { return false };
        if !self.overlays || self.viewing_mask() || self.below_of != Some(lowest) {
            return false;
        }
        if moving.iter().any(|&index| !self.twins_of(index).is_empty()) {
            return false;
        }
        if !overlay::fits(&self.doc.layers, lowest, &moving) {
            return false;
        }
        // Anything left to flatten from before the press is flattened now,
        // so the drag's own changes are all the release has to.
        self.flush();
        self.hold_all();
        let started = perf::start();
        self.overlay =
            Some(Overlay::new(&self.doc.layers, (lowest, &moving), &self.below, self.size(), self.sight(), eager));
        perf::add(perf::Phase::Preview, started);
        true
    }

    /// An app's own drag of the current layer shown at the view's pixels
    /// ([452], Deck's Gwarp and its Hue and Bruise sliders), as the
    /// canvas's Move and warp are ([179]): what's below it held flat and
    /// sampled once, here, with what's above, and the layer drawn over it
    /// each frame, until `let_go_view`. Meanwhile the flatten waits: what
    /// the drag touches gathers and is flattened once, at full size, when
    /// it's let go. With nothing standing in the layer (`stand_view`), it
    /// shows its pixels through its mask, with its looks (adjust and CSS
    /// filter, and its opacity) put on at the view's size each frame, so
    /// a slider moving them redraws the view, not the canvas. Nothing for
    /// an app that never calls it; not during a gesture, or where the
    /// canvas's own drag couldn't be shown so. True if it's held.
    pub fn hold_view(&mut self) -> bool {
        if self.held_view {
            return true;
        }
        if self.gesture || self.pending.is_some() || !self.group.is_empty() {
            return false;
        }
        self.hold_below();
        if !self.hold_overlay(false) {
            self.drop_below();
            return false;
        }
        if let Some(overlay) = &mut self.overlay {
            overlay.live();
        }
        self.held_view = true;
        true
    }

    /// While the view is held (`hold_view`), `image` stands in the current
    /// layer from the next frame, stretched over canvas rectangle `rect`
    /// (an app's reduced preview of what it will draw there at the
    /// release), through the layer's looks. True if it stands.
    pub fn stand_view(&mut self, image: RgbaImage, rect: Rect) -> bool {
        let Some(index) = self.current.filter(|_| self.held_view) else { return false };
        self.stand(index, Standing { image, mask: None, rect, adjusted: false });
        true
    }

    /// The view held by `hold_view` let go: the flatten is brought up to
    /// date where the drag touched, at the next redraw. True if it was
    /// held.
    pub fn let_go_view(&mut self) -> bool {
        if !self.held_view {
            return false;
        }
        self.drop_below();
        true
    }

    /// The view is held by `hold_view`, for layer `index` among those it
    /// shows moving: a change to that layer's looks needn't drop it.
    fn holds_view_of(&self, index: usize) -> bool {
        self.held_view && self.overlay.as_ref().is_some_and(|overlay| overlay.moving().contains(&index))
    }

    /// A drag is shown as an overlay.
    pub(crate) fn overlaid(&self) -> bool {
        self.overlay.is_some()
    }

    /// The preview standing in layer `index` in a drag's overlay, and
    /// whether it's through the layer's adjustment already.
    #[cfg(test)]
    pub(crate) fn preview(&self, index: usize) -> Option<(&RgbaImage, bool)> {
        self.overlay.as_ref().and_then(|overlay| overlay.preview(index))
    }

    /// `standing` stands in layer `index` from the next frame, while its
    /// drag is shown as an overlay: its preview, where it's shown to be
    /// (`rect_of`, the handles), and past the canvas's edge (`overhang`,
    /// from `repixeled_as_at`).
    pub(crate) fn stand(&mut self, index: usize, standing: Standing) {
        if let Some(overlay) = &mut self.overlay {
            overlay.stand(index, standing);
        }
    }

    /// The overlay ends: the view goes back to the flatten, which the next
    /// redraw brings up to date where the drag went.
    pub(crate) fn end_overlay(&mut self) {
        self.overlay = None;
        self.held_view = false;
    }

    /// Stops using `above`; what was drawn from it is drawn exactly once
    /// `below` goes too, as `coarse` is.
    fn drop_above(&mut self) {
        self.above_of = None;
    }

    /// What's been flattened so far: what the view shows, on the canvas.
    pub fn flat(&self) -> &RgbaImage {
        &self.flat
    }

    /// The layers under the current one are held flat for a gesture.
    #[cfg(test)]
    pub(crate) fn holds_below(&self) -> bool {
        self.below_of.is_some()
    }

    /// The layers over a Move are held flat as one picture ([162]).
    #[cfg(test)]
    pub(crate) fn holds_above(&self) -> bool {
        self.above_of.is_some()
    }

    pub fn layer(&self) -> Option<&Layer> {
        self.current.and_then(|index| self.doc.layers.get(index))
    }

    pub fn layer_mut(&mut self) -> Option<&mut Layer> {
        self.current.and_then(|index| self.doc.layers.get_mut(index))
    }

    /// Where the current layer covers the canvas.
    pub fn layer_rect(&self) -> Rect {
        self.current.map_or(Rect::sized(0, 0, 0, 0), |index| self.rect_of(index))
    }

    /// Marks `area`, on the canvas, to be drawn again.
    pub fn touch(&mut self, area: Rect) {
        // The mask's view covers the canvas, so any change redraws it whole.
        let area = if self.viewing_mask { Rect::sized(0, 0, self.doc.width, self.doc.height) } else { area };
        self.dirty = self.dirty.union(area);
        if let Some(overlay) = &mut self.overlay {
            overlay.due = true;
        }
    }

    /// Shows the current layer's mask alone (`on`), or the piece again.
    /// True if the view changed.
    pub fn view_mask(&mut self, on: bool) -> bool {
        let changed = self.viewing_mask != on;
        // Before the switch, so both ways redraw the whole canvas.
        self.viewing_mask = true;
        if changed {
            self.touch(Rect::sized(0, 0, 0, 0));
        }
        self.viewing_mask = on;
        changed
    }

    /// The view shows the current layer's mask alone: it was asked for, and
    /// the layer has a mask.
    pub fn viewing_mask(&self) -> bool {
        self.viewing_mask && self.layer().is_some_and(|layer| layer.mask.is_some())
    }

    /// Marks `area`, in the current layer's own pixels, to be drawn again.
    pub(crate) fn touch_layer(&mut self, area: Rect) {
        let origin = self.layer().map_or((0, 0), |layer| (layer.props.x, layer.props.y));
        // An adjustment layer's mask ([133]) changes the flatten where it
        // changed and no further, but through the blurs above it.
        if let Some(current) = self.current.filter(|_| self.on_adjustment() && !self.viewing_mask) {
            let spread = reach(&self.doc.layers[current + 1..]);
            self.exact = self.exact.union(area.offset(origin.0, origin.1).grown(spread));
            return;
        }
        self.touch(area.offset(origin.0, origin.1));
        if !area.is_empty() {
            self.repixeled();
        }
    }

    /// The current layer's pixels changed: what hangs off the canvas is made
    /// again the next time it's shown, and its kept warp ends: the warp is
    /// now simply its pixels, and the next one starts a fresh lattice. (A
    /// warp drag takes the bend out for itself and keeps it again after.)
    pub(crate) fn repixeled(&mut self) {
        if let Some(current) = self.current {
            self.forget_caches(current);
        }
    }

    /// Layer `index`'s pixels changed, as `repixeled` for the current one:
    /// a group's turn or distort ([102]).
    pub(crate) fn repixeled_at(&mut self, index: usize) {
        self.forget_caches(index);
    }

    /// The current layer's kept warp, if it has one.
    pub(crate) fn bend(&self) -> Option<&Bend> {
        match self.current.and_then(|index| self.kept.get(index)) {
            Some(Some(Kept::Bend(bend))) => Some(bend),
            _ => None,
        }
    }

    /// Takes the current layer's kept warp out, for a drag to go on with.
    pub(crate) fn take_bend(&mut self) -> Option<Bend> {
        self.take_bend_at(self.current?)
    }

    /// Takes layer `index`'s kept warp out.
    pub(crate) fn take_bend_at(&mut self, index: usize) -> Option<Bend> {
        let slot = self.kept.get_mut(index)?;
        match slot.take() {
            Some(Kept::Bend(bend)) => Some(bend),
            other => {
                *slot = other;
                None
            }
        }
    }

    /// Keeps `bend` as the current layer's warp; a flat one isn't worth its
    /// copy of the pixels.
    pub(crate) fn keep_bend(&mut self, bend: Bend) {
        if let Some(current) = self.current {
            self.keep_bend_at(current, bend);
        }
    }

    /// Keeps `bend` as layer `index`'s warp, as `keep_bend`.
    pub(crate) fn keep_bend_at(&mut self, index: usize, bend: Bend) {
        if !bend.is_flat() {
            self.keep(index, Kept::Bend(bend));
        }
    }

    /// The current layer's kept pose ([90], `transform`), if it has one.
    pub(crate) fn pose(&self) -> Option<&Pose> {
        match self.current.and_then(|index| self.kept.get(index)) {
            Some(Some(Kept::Pose(pose))) => Some(pose),
            _ => None,
        }
    }

    /// Takes the current layer's kept pose out, for a turn or a distort to
    /// go on from.
    pub(crate) fn take_pose(&mut self) -> Option<Pose> {
        self.take_pose_at(self.current?)
    }

    /// Takes layer `index`'s kept pose out: a group's turn or distort goes
    /// on from each layer's ([102]).
    pub(crate) fn take_pose_at(&mut self, index: usize) -> Option<Pose> {
        let slot = self.kept.get_mut(index)?;
        match slot.take() {
            Some(Kept::Pose(pose)) => Some(pose),
            other => {
                *slot = other;
                None
            }
        }
    }

    /// Keeps `pose` as the current layer's; one that's just its pixels
    /// isn't worth its copy.
    pub(crate) fn keep_pose(&mut self, pose: Pose) {
        if let Some(current) = self.current {
            self.keep_pose_at(current, pose);
        }
    }

    /// Keeps `pose` as layer `index`'s, as `keep_pose`.
    pub(crate) fn keep_pose_at(&mut self, index: usize, pose: Pose) {
        if !pose.is_plain() {
            self.keep(index, Kept::Pose(pose));
        }
    }

    fn keep(&mut self, index: usize, kept: Kept) {
        // With poses not kept the pixels are all there is ([206]).
        if !self.keeps {
            return;
        }
        if self.kept.len() <= index {
            self.kept.resize_with(index + 1, || None);
        }
        self.kept[index] = Some(kept);
    }

    /// Ends the current layer's kept warp, or its kept pose: its pixels
    /// are now simply its pixels.
    pub(crate) fn unbend(&mut self) {
        if let Some(slot) = self.current.and_then(|index| self.kept.get_mut(index)) {
            *slot = None;
        }
    }

    /// Keeps poses and warps (`true`, the default) or keeps none, the
    /// ones kept so far dropped (`Canvas::keeping_poses`).
    pub(crate) fn set_keeps(&mut self, keeps: bool) {
        self.keeps = keeps;
        if !keeps {
            self.kept.clear();
        }
    }

    /// Poses and warps are kept (`set_keeps`).
    pub fn keeps(&self) -> bool {
        self.keeps
    }

    /// What the view shows where the canvas is clear ([485]).
    pub fn ground(&self) -> Ground {
        self.view.ground()
    }

    /// The view lays the canvas on `ground` from now on: the app's switch
    /// (`Canvas::on_ground`). Only the view changes: the pieces and what
    /// they export keep their alpha.
    pub(crate) fn set_ground(&mut self, ground: Ground) {
        self.view.set_ground(ground);
    }

    /// Turns undo on, keeping as much as `cap`, or off (`None`); either way
    /// the history so far is forgotten.
    pub(crate) fn set_undo(&mut self, cap: Option<Cap>) {
        self.history = cap.map(History::new);
        self.pending = None;
        self.deferred = false;
    }

    /// Undo's cap, while it's on.
    pub fn undo_cap(&self) -> Option<Cap> {
        self.history.as_ref().map(History::cap)
    }

    /// There's a step to undo, and no gesture under way.
    pub fn can_undo(&self) -> bool {
        self.pending.is_none() && self.history.as_ref().is_some_and(History::can_undo)
    }

    /// There's a step to redo, and no gesture under way.
    pub fn can_redo(&self) -> bool {
        self.pending.is_none() && self.history.as_ref().is_some_and(History::can_redo)
    }

    /// The bytes of pixels the history holds; none with undo off.
    #[cfg(test)]
    pub(crate) fn history_bytes(&self) -> usize {
        self.history.as_ref().map_or(0, History::bytes)
    }

    /// A gesture starts on the current layer: with undo on, it's taken as
    /// it is, for the release to compare with (`end_step`). Held for the
    /// gesture only.
    pub(crate) fn begin_step(&mut self) {
        self.begin_steps(Vec::new(), false);
    }

    /// A brush stroke starts on the current layer: as `begin_step`, but
    /// its pixels aren't copied ([180]: 12 ms of a 4096² press). A bake
    /// or a grow at the press gives the snapshot the buffer it replaces
    /// (`keep_pixels`); otherwise the stroke's own tiles hand over what it
    /// reached as the press found it, at the release (`recall`). Until
    /// then the snapshot holds no pixels, so a step from it changes none.
    pub(crate) fn begin_stroke_step(&mut self) {
        self.begin_steps(Vec::new(), true);
    }

    /// The stroke's pixels aren't in the pending snapshot yet (and the
    /// stroke under way should `recall` them).
    pub(crate) fn deferred(&self) -> bool {
        self.deferred
    }

    /// The pending snapshot takes `was`, the current layer's whole pixels as
    /// the press found them, which something has just replaced: no copy.
    fn keep_pixels(&mut self, was: RgbaImage) {
        if let Some(snapshot) = self.pending.as_mut().filter(|_| self.deferred) {
            snapshot.pixels = was;
            snapshot.within = None;
            self.deferred = false;
        }
    }

    /// The pending snapshot takes a copy of the current layer's pixels as
    /// they are, before something changes them other than the stroke.
    fn copy_pixels(&mut self) {
        if let Some(pixels) = self.layer().filter(|_| self.deferred).map(|layer| layer.pixels().clone()) {
            self.keep_pixels(pixels);
        }
    }

    /// A brush stroke's record of the pixels it reached as the press found
    /// them, `within` the current layer: the pending snapshot's pixels.
    pub(crate) fn recall(&mut self, (within, pixels): (Rect, RgbaImage)) {
        if let Some(snapshot) = self.pending.as_mut().filter(|_| self.deferred) {
            snapshot.pixels = pixels;
            snapshot.within = Some(within);
            self.deferred = false;
        }
    }

    /// A gesture starts on the group (`sources`, [102]): the current layer
    /// and the others with it, each taken as it is, as `begin_step` does.
    pub(crate) fn begin_group_step(&mut self) {
        let current = self.current;
        let others = self.sources().into_iter().filter(|&index| Some(index) != current).collect();
        self.begin_steps(others, false);
    }

    /// `deferred`: the current layer's pixels aren't copied
    /// (`begin_stroke_step`).
    fn begin_steps(&mut self, others: Vec<usize>, deferred: bool) {
        // A gesture ends an app's held view ([452]).
        if self.held_view {
            self.drop_below();
        }
        self.settle_props();
        self.gesture = true;
        self.deferred = false;
        self.group = others;
        if self.history.is_none() {
            return;
        }
        let twins: Vec<usize> =
            self.gesture_layers().into_iter().flat_map(|index| self.twins_of(index)).map(|(twin, _)| twin).collect();
        self.twin_props =
            twins.into_iter().filter_map(|index| Some((index, self.doc.layers.get(index)?.props.clone()))).collect();
        self.pending = self.current.and_then(|index| self.snapshot(index, deferred));
        self.deferred = deferred && self.pending.is_some();
        self.group_pending = self.group.iter().filter_map(|&index| self.snapshot(index, false)).collect();
    }

    /// Layer `index` as it is now, for a step to compare with. `deferred`:
    /// without its pixels, which then change nowhere unless they're given
    /// later (`keep_pixels`, `recall`).
    fn snapshot(&self, index: usize, deferred: bool) -> Option<Snapshot> {
        let layer = self.doc.layers.get(index)?;
        let (pixels, within) = if deferred {
            (RgbaImage::new(0, 0), Some(Rect::sized(0, 0, 0, 0)))
        } else {
            (layer.pixels().clone(), None)
        };
        Some(Snapshot {
            index,
            current: self.current,
            props: layer.props.clone(),
            pixels,
            mask: layer.mask.clone(),
            within,
        })
    }

    /// The layers the gesture under way works on: the current one, and a
    /// group's others.
    pub(crate) fn gesture_layers(&self) -> Vec<usize> {
        self.current.into_iter().chain(self.group.iter().copied()).collect()
    }

    /// The gesture ends: whatever it changed in its layer (or a group's
    /// layers), if anything, is one step.
    /// With Mirror on, each one's twins become it, flipped, and the whole
    /// of it is one step. True if a step was recorded.
    pub(crate) fn end_step(&mut self) -> bool {
        let mirrored = std::mem::take(&mut self.gesture);
        let layers = self.gesture_layers();
        let mut steps: Vec<Step> = self.take_step().into_iter().collect();
        for snapshot in std::mem::take(&mut self.group_pending) {
            if let Some(layer) = self.doc.layers.get(snapshot.index) {
                steps.extend(Change::between(snapshot, layer, self.current).map(Step::Layer));
            }
        }
        let props = std::mem::take(&mut self.twin_props);
        if mirrored {
            for source in layers {
                steps.extend(self.mirror_twins(source, &props));
            }
        }
        self.group.clear();
        let recorded = self.history.is_some() && !steps.is_empty();
        self.push_steps(steps);
        recorded
    }

    /// A step that changes nothing, for an app whose stroke reached the
    /// picture and left every pixel as it was ([445], Deck's, as Zyme
    /// Draw's stroke engine records every stroke that reaches its
    /// target): undo takes it back, and so takes back that stroke, and it
    /// clears what was undone, as any step does. Nothing is kept with undo
    /// off or during a gesture. True if it was.
    pub fn keep_unchanged_step(&mut self) -> bool {
        if self.pending.is_some() || self.gesture {
            return false;
        }
        let Some(history) = &mut self.history else { return false };
        history.push(Step::Many(Vec::new()));
        true
    }

    /// The gesture under way is dropped without a step: it changed nothing.
    fn cancel_step(&mut self) {
        self.pending = None;
        self.deferred = false;
        self.gesture = false;
        self.twin_props.clear();
        self.group.clear();
        self.group_pending.clear();
    }

    /// The gesture ends, and what it changed in its layer is a step, given
    /// back rather than recorded, for a step made of several (`Step::Many`).
    /// Its twins aren't mirrored: a cut or a copy to a new layer.
    fn take_step(&mut self) -> Option<Step> {
        self.gesture = false;
        self.deferred = false;
        let snapshot = self.pending.take()?;
        let layer = self.doc.layers.get(snapshot.index)?;
        Change::between(snapshot, layer, self.current).map(Step::Layer)
    }

    /// Delete through `selection`: the current layer's pixels lose their
    /// alpha as far as they're selected (`selection::clear`). One undo
    /// step. Nothing happens during a gesture, with no layer, or where the
    /// selection doesn't reach anything of it. True if it changed.
    pub(crate) fn delete_selected(&mut self, selection: &Selection) -> bool {
        if self.pending.is_some() {
            return false;
        }
        self.begin_step();
        let Some(layer) = self.layer_mut() else { return false };
        let at = (layer.props.x, layer.props.y);
        let changed = selection::clear(layer.pixels_mut(), at, selection);
        if changed.is_empty() {
            self.cancel_step();
            return false;
        }
        self.touch_layer(changed);
        self.drop_below();
        self.end_step();
        self.unsaved = true;
        true
    }

    /// Copy (or, with `cut`, cut) to a new layer: what `selection` selects
    /// of the current layer (`selection::lift`) becomes a layer directly
    /// above it, where it was, trimmed to the selection's bounds, with its
    /// blend, opacity and lineage, and is worked on. A cut also clears it
    /// from the layer. One undo step. Nothing happens during a gesture,
    /// with no layer, or where nothing of it is selected. True if it did.
    pub(crate) fn lift_selected(&mut self, selection: &Selection, cut: bool) -> bool {
        let (Some(index), None) = (self.current, &self.pending) else { return false };
        let Some(layer) = self.doc.layers.get(index) else { return false };
        let at = (layer.props.x, layer.props.y);
        let Some((pixels, rect)) = selection::lift(layer.pixels(), at, selection) else { return false };
        let mut lifted = Layer::new(format!("{} {}", layer.props.name, if cut { "cut" } else { "copy" }), pixels);
        lifted.props =
            LayerProps { name: std::mem::take(&mut lifted.props.name), x: rect.x0, y: rect.y0, ..layer.props.clone() };
        let mut steps = Vec::new();
        if cut {
            self.begin_step();
            if let Some(layer) = self.layer_mut() {
                let changed = selection::clear(layer.pixels_mut(), at, selection);
                self.touch_layer(changed);
            }
            steps.extend(self.take_step());
        }
        let above = index + 1;
        self.insert(above, lifted);
        steps.push(Step::Added { index: above, current: Some(index), layer: None });
        if let Some(history) = &mut self.history {
            history.push(if steps.len() == 1 { steps.remove(0) } else { Step::Many(steps) });
        }
        self.unsaved = true;
        true
    }

    /// Cut to a new layer, masked ([85]): the whole current layer is
    /// copied directly above it, its pixels untouched, with a mask of what
    /// `selection` selects (times the layer's own enabled mask, if it has
    /// one), and is worked on; the selected pixels are cleared from the
    /// layer, as a cut does. One undo step. Nothing happens during a
    /// gesture, with no layer, or where nothing of it is selected. True if
    /// it did.
    pub(crate) fn cut_masked(&mut self, selection: &Selection) -> bool {
        let (Some(index), None) = (self.current, &self.pending) else { return false };
        let Some(layer) = self.doc.layers.get(index) else { return false };
        let at = (layer.props.x, layer.props.y);
        if selection::lift(layer.pixels(), at, selection).is_none() {
            return false;
        }
        let mut copy = layer.clone();
        copy.props.name = format!("{} cut", layer.props.name);
        let size = layer.pixels().dimensions();
        let mut cut = mask::made(size, at, Some(selection));
        if let Some(own) = layer.mask.as_ref().filter(|own| own.enabled) {
            let own = own.covering(size.0, size.1);
            for (value, &by) in cut.pixels_mut().iter_mut().zip(own.pixels().iter()) {
                *value = zyme_format::mask_alpha(*value, by);
            }
        }
        copy.mask = Some(cut);
        self.begin_step();
        if let Some(layer) = self.layer_mut() {
            let changed = selection::clear(layer.pixels_mut(), at, selection);
            self.touch_layer(changed);
        }
        let mut steps: Vec<Step> = self.take_step().into_iter().collect();
        let above = index + 1;
        self.insert(above, copy);
        steps.push(Step::Added { index: above, current: Some(index), layer: None });
        if let Some(history) = &mut self.history {
            history.push(if steps.len() == 1 { steps.remove(0) } else { Step::Many(steps) });
        }
        self.unsaved = true;
        true
    }

    /// Whether the brushes paint the current layer's mask rather than its
    /// pixels: it has a mask, and it's been targeted (`target_mask`).
    pub fn on_mask(&self) -> bool {
        self.on_adjustment()
            || self.mask_target.is_some_and(|target| Some(target) == self.current)
                && self.layer().is_some_and(|layer| layer.mask.is_some())
    }

    /// Targets the current layer's mask (`true`), if it has one, or its
    /// pixels: the layer row's two thumbnails. True if that's what's
    /// targeted now.
    pub fn target_mask(&mut self, mask: bool) -> bool {
        if self.pending.is_some() {
            return false;
        }
        self.mask_target = if mask { self.current } else { None };
        self.on_mask() == mask
    }

    /// The current layer's mask made to cover exactly its pixels
    /// (`Mask::covering`), so a brush, a resize or a warp lines up with
    /// them; it hides the same. Recorded with the gesture it's for.
    pub(crate) fn cover_mask(&mut self) {
        let size = self.size();
        let Some(layer) = self.layer_mut() else { return };
        // An adjustment layer's mask covers the canvas from its corner
        // ([133]); an absent one is black, the effect nowhere.
        if layer.is_adjustment() {
            cover_canvas(layer, size);
            return;
        }
        let (width, height) = layer.pixels().dimensions();
        if let Some(mask) =
            layer.mask.as_mut().filter(|m| (m.x, m.y, m.pixels().dimensions()) != (0, 0, (width, height)))
        {
            *mask = mask.covering(width, height);
        }
    }

    /// One change to the current layer, outside a gesture: `change` does
    /// it and says whether it did anything. One undo step; the layer is
    /// drawn again whole, and its kept warp ends. True if it changed.
    fn change_layer(&mut self, change: impl FnOnce(&mut Layer) -> bool) -> bool {
        if self.pending.is_some() || self.layer().is_none() {
            return false;
        }
        self.begin_step();
        let changed = self.layer_mut().is_some_and(change);
        if !changed {
            self.cancel_step();
            return false;
        }
        self.touch(self.layer_rect());
        self.repixeled();
        self.drop_below();
        self.end_step();
        self.unsaved = true;
        true
    }

    /// Add mask: the current layer gets a mask of what `selection` selects,
    /// or with none, all white, unless it has one; inverted if it `hides`
    /// (Photoshop's Hide Selection and Hide All). One undo step.
    pub(crate) fn add_mask(&mut self, selection: Option<&Selection>, hides: bool) -> bool {
        let canvas = self.size();
        self.change_layer(|layer| {
            layer.mask.is_none() && {
                let (size, at) = mask_frame(layer, canvas);
                let mut made = mask::made(size, at, selection);
                if hides {
                    made.invert();
                }
                layer.mask = Some(made);
                true
            }
        })
    }

    /// Mask from selection: the current layer's mask becomes what
    /// `selection` selects of it, replacing the one it has (enabled). One
    /// undo step.
    pub(crate) fn mask_from_selection(&mut self, selection: &Selection) -> bool {
        let canvas = self.size();
        self.change_layer(|layer| {
            let (size, at) = mask_frame(layer, canvas);
            let made = mask::made(size, at, Some(selection));
            let same = layer.mask.as_ref().is_some_and(|mask| mask.same(&made));
            layer.mask = Some(made);
            !same
        })
    }

    /// Apply mask: the current layer's enabled mask is baked into its
    /// alpha, and it's gone (a disabled one just goes). One undo step. Not
    /// on an adjustment layer ([133]): its mask is where its effect is.
    pub(crate) fn apply_mask(&mut self) -> bool {
        !self.on_adjustment() && self.change_layer(Layer::apply_mask)
    }

    /// Rasterise ([164]): the current layer's per-layer adjustment (its
    /// HSL and brightness/contrast) and then its mask baked into its
    /// pixels, both gone after, so it shows the same. One undo step. Not on
    /// an adjustment layer, which has no pixels of its own. False with
    /// nothing to bake.
    pub(crate) fn rasterise(&mut self) -> bool {
        !self.on_adjustment()
            && self.change_layer(|layer| {
                let adjusted = layer.apply_adjust();
                layer.apply_mask() || adjusted
            })
    }

    /// A stroke starts on the current layer's pixels ([172]): its own
    /// adjustment (HSL, brightness/contrast) is baked into them first, as
    /// Rasterise bakes it, its mask left alone. It shows the same, and the
    /// stroke then runs as it does on a plain layer, with no adjustment to
    /// make again for every dab. Part of the gesture's step, so one undo
    /// gives back the unpainted layer with its adjustment. Not on an
    /// adjustment layer. True if there was one to bake.
    ///
    /// Since [180] the pixels kept through the adjustment for the flatten
    /// become the layer's (no copy), the ones they replace become the
    /// step's (no copy), and nothing is redrawn: the flatten made the
    /// adjustment the same way, so it shows the same
    /// (`a_bake_shows_the_same`). It cost a 4096² press about 25 ms.
    pub(crate) fn bake_adjust(&mut self) -> bool {
        if !self.gesture || self.on_adjustment() {
            return false;
        }
        let Some(was) = self.layer_mut().and_then(Layer::bake_adjust) else { return false };
        self.keep_pixels(was);
        self.repixeled();
        self.drop_below();
        self.unsaved = true;
        true
    }

    /// A whole-layer effect applied, not layered ([207], Promise's Image
    /// menu): `effect` baked into the current layer's pixels through
    /// `selection` (all of them with none), exactly as an adjustment layer
    /// of it over the layer bakes in at a merge or a flatten (`effected`),
    /// the layer's own adjustment baked first, as Rasterise does. It keeps
    /// its place and size. One undo step. Not during a gesture, on an
    /// adjustment layer, or for an effect that changes nothing. True if it
    /// baked.
    pub(crate) fn bake_effect(&mut self, effect: Effect, selection: Option<&Selection>) -> bool {
        if self.gesture || self.on_adjustment() || effect.is_none() {
            return false;
        }
        self.settle_props();
        self.change_layer(|layer| {
            layer.apply_adjust();
            let pixels = effected(layer, effect, selection);
            layer.set_pixels(pixels);
            true
        })
    }

    /// The current layer's pixels become `pixels`, in place (its corner
    /// kept): for an app holding a layer as it was while it previews an
    /// effect on it, and putting it back (Promise's Image sheets, [207]).
    /// One undo step. Not during a gesture or on an adjustment layer. True
    /// if they differ.
    pub fn set_layer_pixels(&mut self, pixels: RgbaImage) -> bool {
        if self.gesture || self.on_adjustment() {
            return false;
        }
        let old = self.layer_rect();
        let changed = self.change_layer(|layer| {
            let differ = *layer.pixels() != pixels;
            if differ {
                layer.set_pixels(pixels);
            }
            differ
        });
        if changed {
            self.touch(old);
        }
        changed
    }

    /// Delete mask: the current layer's mask goes, its pixels untouched.
    /// One undo step. Not on an adjustment layer, as `apply_mask`.
    pub(crate) fn delete_mask(&mut self) -> bool {
        !self.on_adjustment() && self.change_layer(|layer| layer.mask.take().is_some())
    }

    /// Disable or enable the current layer's mask (Shift + click on its
    /// thumbnail). One undo step.
    pub(crate) fn toggle_mask(&mut self) -> bool {
        self.change_layer(|layer| {
            layer.mask.as_mut().is_some_and(|mask| {
                mask.enabled = !mask.enabled;
                true
            })
        })
    }

    /// Invert mask: what the current layer's mask hid shows, and what
    /// showed is hidden. One undo step.
    pub(crate) fn invert_mask(&mut self) -> bool {
        self.change_layer(|layer| {
            layer.mask.as_mut().is_some_and(|mask: &mut Mask| {
                mask.invert();
                true
            })
        })
    }

    /// Flip horizontal (`across`) or vertical (`down`) ([90]): the current
    /// layer's pixels and its mask swapped across the layer's own middle,
    /// in place, exactly (nothing's resampled). A kept pose is flipped with
    /// them, so the next turn or distort still starts from the pixels
    /// before the first. One undo step, mirrored onto twins as any layer
    /// step is. True if it flipped.
    pub(crate) fn flip(&mut self, flip: Flip) -> bool {
        // An adjustment layer has nothing to flip but where its effect is
        // ([133]), and its Move and Warp don't apply either.
        if flip.is_none() || self.gesture || self.on_adjustment() {
            return false;
        }
        if self.grouped() {
            return self.flip_group(flip);
        }
        let Some(size) = self.layer().map(|layer| layer.pixels().dimensions()) else { return false };
        let pose = self.take_pose();
        let done = self.change_layer(|layer| {
            let pixels = flip.pixels(layer.pixels());
            layer.mask = layer.mask.take().map(|mask| flip.mask(&mask, size));
            layer.set_pixels(pixels);
            true
        });
        if let Some(pose) = pose {
            self.keep_pose(if done { pose.flipped(flip, size) } else { pose });
        }
        done
    }

    /// A group's flip ([102]): each of its layers flipped in place, as
    /// `flip` does, and moved across the middle of their joint bounds
    /// (`group_rect`), so the group flips as one picture. Kept poses flip
    /// with their layers. One undo step, mirrored onto twins.
    fn flip_group(&mut self, flip: Flip) -> bool {
        if self.pending.is_some() {
            return false;
        }
        let joint = self.group_rect();
        self.begin_group_step();
        for index in self.gesture_layers() {
            let old = self.rect_of(index);
            let pose = self.take_pose_at(index);
            let Some(layer) = self.doc.layers.get_mut(index) else { continue };
            let size = layer.pixels().dimensions();
            let pixels = flip.pixels(layer.pixels());
            layer.mask = layer.mask.take().map(|mask| flip.mask(&mask, size));
            layer.set_pixels(pixels);
            if flip.across {
                layer.props.x = joint.x0 + joint.x1 - old.x1;
            }
            if flip.down {
                layer.props.y = joint.y0 + joint.y1 - old.y1;
            }
            self.forget_caches(index);
            if let Some(pose) = pose {
                self.keep_pose_at(index, pose.flipped(flip, size));
            }
            self.touch(old.union(self.rect_of(index)));
        }
        self.drop_below();
        self.end_step();
        self.unsaved = true;
        true
    }

    /// Layer `index`'s link, if it's one of a group of twins (`mirror`),
    /// whether Mirror is on or not.
    pub fn twin(&self, index: usize) -> Option<Twin> {
        self.links.get(index)
    }

    /// Layer `index`'s twins, as `active_twins` for the current one.
    fn twins_of(&self, index: usize) -> Vec<(usize, Flip)> {
        if self.mirror.on { self.links.of(index, self.doc.layers.len()) } else { Vec::new() }
    }

    /// Switches Mirror on or off: not during a gesture. True if it changed.
    pub(crate) fn set_mirror_on(&mut self, on: bool) -> bool {
        if self.gesture || self.pending.is_some() || self.mirror.on == on {
            return false;
        }
        self.mirror.on = on;
        true
    }

    /// Mirror duplicate: flipped copies of the current layer across the
    /// axis (one, or three for both), each placed across the canvas's
    /// centre and put in directly above it, linked with it as twins.
    /// Mirror is switched on. One undo step; undone, the copies go and the
    /// link breaks. Nothing happens during a gesture, with no layer, or on
    /// a layer that's linked already. True if it did.
    pub(crate) fn mirror_duplicate(&mut self) -> bool {
        let (Some(index), None, false) = (self.current, &self.pending, self.gesture) else { return false };
        if index >= self.doc.layers.len() || self.links.get(index).is_some() || self.is_adjustment(index) {
            return false;
        }
        let canvas = self.size();
        let mut members = vec![(index, Flip::NONE)];
        let mut steps = Vec::new();
        for (k, &flip) in self.mirror.axis.flips().iter().enumerate() {
            let source = &self.doc.layers[index];
            let mut twin = source.clone();
            twin.props.name = match k {
                0 => format!("{} mirror", source.props.name),
                _ => format!("{} mirror {}", source.props.name, k + 1),
            };
            flip.onto(source, canvas, &mut twin);
            let at = index + 1 + k;
            steps.push(Step::Added { index: at, current: self.current, layer: None });
            self.insert(at, twin);
            members.push((at, flip));
        }
        self.links.link(&members);
        self.mirror.on = true;
        if let Some(history) = &mut self.history {
            history.push(if steps.len() == 1 { steps.remove(0) } else { Step::Many(steps) });
        }
        self.unsaved = true;
        true
    }

    /// A move under way: the twins of the current layer (and of a group's
    /// others) follow it live, placed across the centre (their pixels
    /// don't change, so it's cheap). One under the layer the flatten is
    /// held below is in that flatten, which is then let go.
    pub(crate) fn follow_twins(&mut self) {
        if !self.gesture {
            return;
        }
        let canvas = self.size();
        for source in self.gesture_layers() {
            let rect = self.rect_of(source);
            for (index, flip) in self.twins_of(source) {
                let old = self.rect_of(index);
                let Some(twin) = self.doc.layers.get_mut(index) else { continue };
                let at = flip.place(rect, canvas);
                if (twin.props.x, twin.props.y) == at {
                    continue;
                }
                (twin.props.x, twin.props.y) = at;
                if self.below_of.is_some_and(|below_of| index < below_of) {
                    self.drop_below();
                }
                // One in the flatten held over the move: it's let go, and
                // the frames composite every layer above again.
                if self.above_of.is_some_and(|above_of| index >= above_of) {
                    self.drop_above();
                }
                self.touch(old.union(self.rect_of(index)));
            }
        }
    }

    /// The gesture on layer `source` ends: each of its twins becomes it,
    /// flipped (`Flip::onto`), and, with undo on, what that changed in
    /// each is a step of its own, to go with the gesture's. `props` are
    /// the twins' at the press.
    fn mirror_twins(&mut self, source: usize, props: &[(usize, LayerProps)]) -> Vec<Step> {
        if source >= self.doc.layers.len() {
            return Vec::new();
        }
        let canvas = self.size();
        let mut steps = Vec::new();
        for (index, flip) in self.twins_of(source) {
            let old = self.rect_of(index);
            let (layer, twin) = match index.cmp(&source) {
                std::cmp::Ordering::Less => {
                    let (under, over) = self.doc.layers.split_at_mut(source);
                    (&over[0], &mut under[index])
                }
                std::cmp::Ordering::Greater => {
                    let (under, over) = self.doc.layers.split_at_mut(index);
                    (&under[source], &mut over[0])
                }
                std::cmp::Ordering::Equal => continue,
            };
            let snapshot = self.history.as_ref().map(|_| Snapshot {
                index,
                current: self.current,
                props: props
                    .iter()
                    .find_map(|(at, props)| (*at == index).then(|| props.clone()))
                    .unwrap_or_else(|| twin.props.clone()),
                pixels: twin.pixels().clone(),
                mask: twin.mask.clone(),
                within: None,
            });
            let repixeled = flip.onto(layer, canvas, twin);
            if let Some(change) = snapshot.and_then(|snapshot| Change::between(snapshot, twin, self.current)) {
                steps.push(Step::Layer(change));
            }
            if repixeled {
                self.forget_caches(index);
                self.unsaved = true;
            }
            self.touch(old.union(self.rect_of(index)));
        }
        steps
    }

    /// Puts `layer` in at `index` and works on it alone, recording nothing.
    fn insert(&mut self, index: usize, layer: Layer) {
        self.put(index, layer);
        self.picked.clear();
        self.current = Some(index);
    }

    /// Puts `layer` in at `index`, and everything kept by index (the
    /// current layer, the selection, the targeted mask, the caches, the
    /// twins' links, a grown layer) follows the layers above it up,
    /// recording nothing. It's unlinked.
    fn put(&mut self, index: usize, layer: Layer) {
        self.doc.layers.insert(index, layer);
        if index <= self.loose.len() {
            self.loose.insert(index, None);
        }
        if index <= self.kept.len() {
            self.kept.insert(index, None);
        }
        self.links.inserted(index);
        let up = |at: usize| if at >= index { at + 1 } else { at };
        self.current = self.current.map(up);
        self.mask_target = self.mask_target.map(up);
        self.picked.iter_mut().for_each(|at| *at = up(*at));
        if let Some(grown) = &mut self.grown {
            grown.index = up(grown.index);
        }
        // The cascade's slot is the top layer's, which may have moved up.
        self.landed = None;
        self.drop_below();
        self.touch(self.rect_of(index));
    }

    /// Takes layer `index` out, and everything kept by index follows the
    /// layers above it down (`put`'s other way), recording nothing. Its
    /// link breaks; the current layer, if it was this one, is none.
    fn remove(&mut self, index: usize) -> Layer {
        let area = self.rect_of(index);
        if self.current == Some(index) {
            self.view_mask(false);
        }
        let layer = self.doc.layers.remove(index);
        if index < self.loose.len() {
            self.loose.remove(index);
        }
        if index < self.kept.len() {
            self.kept.remove(index);
        }
        // A layer gone breaks its link.
        self.links.removed(index);
        let down = |at: usize| match at.cmp(&index) {
            std::cmp::Ordering::Less => Some(at),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(at - 1),
        };
        self.current = self.current.and_then(down);
        self.mask_target = self.mask_target.and_then(down);
        self.picked = self.picked.iter().filter_map(|&at| down(at)).collect();
        self.grown = self.grown.and_then(|grown| Some(Grown { index: down(grown.index)?, ..grown }));
        self.landed = None;
        self.drop_below();
        self.touch(area);
        layer
    }

    /// Delete layer: every selected layer goes ([102]), and the one under
    /// the lowest of them (or the bottom one) is worked on. One undo step;
    /// undone, they come back as they were, links aside. Nothing happens
    /// during a gesture or with no layer. True if any went.
    pub(crate) fn delete_layers(&mut self) -> bool {
        let selected = self.selected();
        if self.gesture || self.pending.is_some() || selected.is_empty() {
            return false;
        }
        self.settle_props();
        let current = self.current;
        let mut steps = vec![Step::Picked { picked: std::mem::take(&mut self.picked), forward: false }];
        for &index in selected.iter().rev() {
            let layer = self.remove(index);
            steps.push(Step::Removed { index, current, layer: Some(layer) });
        }
        self.current = below(selected[0], self.doc.layers.len());
        steps.push(Step::Picked { picked: Vec::new(), forward: true });
        self.push_steps(steps);
        self.unsaved = true;
        true
    }

    /// Duplicate layer: a copy of every selected layer, named `<layer>
    /// copy`, directly above it ([102], Photoshop's Mod + J with nothing
    /// selected). The copies are the selection after, the current layer's
    /// current. One undo step. Nothing happens during a gesture or with no
    /// layer. True if it did.
    pub(crate) fn duplicate_layers(&mut self) -> bool {
        let selected = self.selected();
        let (Some(current), false, None) = (self.current, self.gesture, &self.pending) else { return false };
        self.settle_props();
        let mut steps = vec![Step::Picked { picked: self.picked.clone(), forward: false }];
        for &index in selected.iter().rev() {
            let mut copy = self.doc.layers[index].clone();
            copy.props.name = format!("{} copy", copy.props.name);
            self.put(index + 1, copy);
            steps.push(Step::Added { index: index + 1, current: Some(current), layer: None });
        }
        // The copy of the k-th selected layer from the bottom is k + 1
        // above where that layer was.
        let copies: Vec<usize> = selected.iter().enumerate().map(|(k, &index)| index + k + 1).collect();
        let at = selected.iter().position(|&index| index == current).map_or(copies[0], |k| copies[k]);
        self.picked = copies.into_iter().filter(|&copy| copy != at).collect();
        self.make_current(at);
        steps.push(Step::Picked { picked: self.picked.clone(), forward: true });
        self.push_steps(steps);
        self.unsaved = true;
        true
    }

    /// Copy ([189], Photoshop's Mod + C): with no `selection`, every
    /// selected layer whole, bottom first, as Duplicate copies it (pixels,
    /// mask, adjust, blend, opacity, lineage), named `<layer> copy`; with
    /// one, only what it selects of the current layer, trimmed to its
    /// bounds where it was, as Copy to new layer lifts it. Nothing during
    /// a gesture or a preview, with no layer, or where nothing of the
    /// layer is selected. Records nothing: the layers are for `paste`.
    pub(crate) fn copied(&self, selection: Option<&Selection>) -> Vec<Layer> {
        let (Some(index), false, None) = (self.current, self.gesture, &self.pending) else { return Vec::new() };
        let Some(selection) = selection else {
            return self
                .selected()
                .into_iter()
                .filter_map(|index| self.doc.layers.get(index))
                .map(|layer| {
                    let mut copy = layer.clone();
                    copy.props.name = format!("{} copy", copy.props.name);
                    copy
                })
                .collect();
        };
        let Some(layer) = self.doc.layers.get(index) else { return Vec::new() };
        let at = (layer.props.x, layer.props.y);
        let Some((pixels, rect)) = selection::lift(layer.pixels(), at, selection) else { return Vec::new() };
        let mut lifted = Layer::new(format!("{} copy", layer.props.name), pixels);
        lifted.props =
            LayerProps { name: std::mem::take(&mut lifted.props.name), x: rect.x0, y: rect.y0, ..layer.props.clone() };
        vec![lifted]
    }

    /// Paste ([189], Photoshop's Mod + V): `layers` (bottom first, as
    /// `copied` gives them) go in directly above the current layer (at
    /// the bottom of an empty piece), in place, unlinked; they're the
    /// selection after, the top one current, as dropped pictures are. One
    /// undo step. Nothing happens during a gesture or with nothing to
    /// paste. True if it did.
    pub(crate) fn paste(&mut self, layers: &[Layer]) -> bool {
        if layers.is_empty() || self.gesture || self.pending.is_some() {
            return false;
        }
        self.settle_props();
        let current = self.current;
        let first = current.map_or(0, |current| current + 1);
        let mut steps = vec![Step::Picked { picked: self.picked.clone(), forward: false }];
        for (k, layer) in layers.iter().enumerate() {
            self.put(first + k, layer.clone());
            steps.push(Step::Added { index: first + k, current, layer: None });
        }
        let top = first + layers.len() - 1;
        self.picked = (first..top).collect();
        self.make_current(top);
        steps.push(Step::Picked { picked: self.picked.clone(), forward: true });
        self.push_steps(steps);
        self.unsaved = true;
        true
    }

    /// Moves layer `from` to `to` in the stack (indexes bottom first; `to`
    /// is where it ends up), Photoshop's drag in the Layers panel and its
    /// Arrange keys ([101]). It keeps its mask and its twins' link, and it's
    /// the current layer after, alone. One undo step, which keeps only the
    /// two indexes and the layer current before. Nothing happens during a
    /// gesture, for an index past the stack, or for no move. True if it
    /// moved.
    pub(crate) fn move_layer(&mut self, from: usize, to: usize) -> bool {
        let count = self.doc.layers.len();
        if self.gesture || self.pending.is_some() || from >= count || to >= count || from == to {
            return false;
        }
        self.settle_props();
        let current = self.current;
        self.reorder(from, to);
        self.choose(to);
        if let Some(history) = &mut self.history {
            history.push(Step::Moved { from, to, current });
        }
        self.unsaved = true;
        true
    }

    /// A selected layer's row dragged from `from` to `to` (indexes bottom
    /// first) ([102]): every selected layer moves with it, together, in
    /// the order they were in, so the dragged one lands at `to` as far as
    /// the stack allows. A layer that isn't selected, or alone, moves as
    /// `move_layer` does. One undo step. True if anything moved.
    pub(crate) fn move_layers(&mut self, from: usize, to: usize) -> bool {
        let selected = self.selected();
        if selected.len() < 2 || !selected.contains(&from) {
            return self.move_layer(from, to);
        }
        let count = self.doc.layers.len();
        let rest: Vec<usize> = (0..count).filter(|index| !selected.contains(index)).collect();
        let k = selected.iter().position(|&index| index == from).unwrap_or(0);
        let at = to.saturating_sub(k).min(rest.len());
        let order = rest[..at].iter().chain(&selected).chain(&rest[at..]).copied().collect();
        self.rearrange(order)
    }

    /// Moves the current layer up or down the stack, or to its top or its
    /// bottom (`move_layer`); with several selected, all of them, each as
    /// far as the others and the stack's ends allow, in their order
    /// (Photoshop's way). False with no layer, or when nothing can move.
    pub(crate) fn arrange(&mut self, arrange: Arrange) -> bool {
        let (Some(index), count) = (self.current, self.doc.layers.len()) else { return false };
        let selected = self.selected();
        if selected.len() > 1 {
            let picked = |index: &usize| selected.contains(index);
            let mut order: Vec<usize> = (0..count).collect();
            match arrange {
                Arrange::Up => {
                    for i in (0..count.saturating_sub(1)).rev() {
                        if picked(&order[i]) && !picked(&order[i + 1]) {
                            order.swap(i, i + 1);
                        }
                    }
                }
                Arrange::Down => {
                    for i in 1..count {
                        if picked(&order[i]) && !picked(&order[i - 1]) {
                            order.swap(i, i - 1);
                        }
                    }
                }
                Arrange::Top | Arrange::Bottom => {
                    let (block, rest): (Vec<usize>, Vec<usize>) = order.into_iter().partition(picked);
                    order = if arrange == Arrange::Top { [rest, block].concat() } else { [block, rest].concat() };
                }
            }
            return self.rearrange(order);
        }
        let to = match arrange {
            Arrange::Up => (index + 1).min(count.saturating_sub(1)),
            Arrange::Down => index.saturating_sub(1),
            Arrange::Top => count.saturating_sub(1),
            Arrange::Bottom => 0,
        };
        self.move_layer(index, to)
    }

    /// The stack put in `order` (the layer each place takes, by its index
    /// now, bottom first), as single moves (`reorder`), so everything kept
    /// by index follows; the current layer and the selection stay with
    /// their layers. One undo step, which keeps only the moves. Nothing
    /// happens during a gesture. True if anything moved.
    fn rearrange(&mut self, order: Vec<usize>) -> bool {
        if self.gesture || self.pending.is_some() || order.len() != self.doc.layers.len() {
            return false;
        }
        self.settle_props();
        let mut now: Vec<usize> = (0..order.len()).collect();
        let mut moves = Vec::new();
        for (to, want) in order.into_iter().enumerate() {
            let Some(from) = now.iter().position(|&index| index == want) else { return false };
            if from != to {
                let layer = now.remove(from);
                now.insert(to, layer);
                moves.push((from, to));
            }
        }
        if moves.is_empty() {
            return false;
        }
        for &(from, to) in &moves {
            self.reorder(from, to);
        }
        if let Some(history) = &mut self.history {
            history.push(Step::Order(moves));
        }
        self.unsaved = true;
        true
    }

    /// Layer `from` taken out and put back in at `to`, and everything kept
    /// by index (the current layer, the selection, the targeted mask, the
    /// caches, the twins' links, a grown layer) following the layers,
    /// recording nothing. The layers between the two indexes change places,
    /// so where any of them covers is drawn again.
    fn reorder(&mut self, from: usize, to: usize) {
        let area = (from.min(to)..=from.max(to)).fold(Rect::sized(0, 0, 0, 0), |area, i| area.union(self.rect_of(i)));
        let layer = self.doc.layers.remove(from);
        self.doc.layers.insert(to, layer);
        move_slot(&mut self.loose, from, to);
        move_slot(&mut self.kept, from, to);
        self.links.moved(from, to);
        let follow = |index| moved_index(index, from, to);
        self.current = self.current.map(follow);
        self.mask_target = self.mask_target.map(follow);
        self.picked.iter_mut().for_each(|index| *index = follow(*index));
        if let Some(grown) = &mut self.grown {
            grown.index = follow(grown.index);
        }
        // The cascade's slot is the top layer's, which may have changed.
        self.landed = None;
        self.drop_below();
        self.touch(area);
    }

    /// Merge ([103]): Merge down, Merge selected, Merge visible or Flatten
    /// image (`Merge`), as Photoshop has them. Masks are applied first and
    /// each layer goes in through its blend mode and opacity (the same
    /// compositing as the flatten, `zyme_format::composite_area`); a hidden
    /// layer merged is dropped. The merged layer is the current one, alone,
    /// its kept warp or pose and its twins' link ended. One undo step.
    /// Flatten image and Merge visible trim it to the canvas ([190]);
    /// Merge down and Merge selected keep what hangs off. Nothing happens during a gesture, with no layer, or with nothing to
    /// merge (the bottom layer merging down, fewer than two visible). True
    /// if it merged.
    pub fn merge(&mut self, merge: Merge) -> bool {
        let count = self.doc.layers.len();
        if self.gesture || self.pending.is_some() || self.current.is_none_or(|current| current >= count) {
            return false;
        }
        let selected = self.selected();
        match merge {
            Merge::Flatten => self.flatten_image(),
            Merge::Down if selected.len() < 2 => self.merge_down(),
            Merge::Down | Merge::Selected => self.merge_layers(&selected, false),
            Merge::Visible => {
                let visible: Vec<usize> = (0..count).filter(|&index| self.doc.layers[index].props.visible).collect();
                self.merge_layers(&visible, true)
            }
        }
    }

    /// Merge down: the current layer composited onto the one below it,
    /// both masks applied, and the result is that layer, covering both, its
    /// name, blend mode, opacity and lineage kept (Photoshop's way: the
    /// lower layer's own blend and opacity then apply to both). Its HSL
    /// ([122]) is baked into its pixels first, and the merged layer has
    /// none: the upper layer goes in through its own.
    ///
    /// An adjustment layer ([133]) merges down by baking its effect into
    /// the layer below, through its mask, opacity and blend, the layer
    /// growing by as far as a blur reaches; nothing merges down onto one.
    fn merge_down(&mut self) -> bool {
        let Some(upper) = self.current.filter(|&upper| upper > 0) else { return false };
        let lower = upper - 1;
        if self.is_adjustment(lower) {
            return false;
        }
        let rect = if self.is_adjustment(upper) {
            self.rect_of(lower).grown(reach(&self.doc.layers[upper..=upper]))
        } else {
            self.rect_of(lower).union(self.rect_of(upper))
        };
        let mut pixels = RgbaImage::new((rect.x1 - rect.x0) as u32, (rect.y1 - rect.y0) as u32);
        let base = &self.doc.layers[lower];
        let props = LayerProps {
            x: rect.x0,
            y: rect.y0,
            adjust: Adjust::default(),
            filter: Filter::NONE,
            ..base.props.clone()
        };
        let at = (i64::from(base.props.x - rect.x0), i64::from(base.props.y - rect.y0));
        let keep = if self.is_adjustment(upper) { self.rect_of(lower) } else { rect };
        imageops::replace(&mut pixels, &*base.shown(), at.0, at.1);
        self.composite_into(upper, &mut pixels, (rect.x0, rect.y0));
        let mut merged = Layer::new(String::new(), pixels);
        merged.props = props;
        trim_merged(&mut merged, keep);
        self.replace_merged(&[lower, upper], lower, merged)
    }

    /// Merge selected (or visible): `layers` (bottom first) composited
    /// onto nothing, bottom to top, into one layer covering them all, at
    /// the topmost one's place and with its name; normal, opaque, shown,
    /// and with no lineage. Fewer than two merge nothing.
    /// Adjustment layers among them ([133]) are baked into what's merged
    /// under them, which grows by as far as their blurs reach; with only
    /// adjustment layers, nothing merges.
    ///
    /// `to_canvas` (Merge visible, [190]) trims the result to the canvas,
    /// as Flatten image does: what hung off it is gone, not kept for later
    /// (Clip to canvas only hides it). Merge selected keeps it, a working
    /// merge mid-collage. With nothing on the canvas, the merged layer is
    /// one clear pixel at its corner.
    fn merge_layers(&mut self, layers: &[usize], to_canvas: bool) -> bool {
        let (Some(&top), true) = (layers.last(), layers.len() > 1) else { return false };
        let (adjustments, pictures): (Vec<usize>, Vec<usize>) =
            layers.iter().partition(|&&index| self.is_adjustment(index));
        if pictures.is_empty() {
            return false;
        }
        let mut keep = pictures.iter().fold(Rect::sized(0, 0, 0, 0), |rect, &index| rect.union(self.rect_of(index)));
        let spread = adjustments
            .iter()
            .fold(0i32, |spread, &index| spread.saturating_add(reach(&self.doc.layers[index..=index])));
        let mut rect = keep.grown(spread);
        if to_canvas {
            let canvas = Rect::sized(0, 0, self.doc.width, self.doc.height);
            (keep, rect) = (keep.intersect(canvas), rect.intersect(canvas));
            if rect.is_empty() {
                (keep, rect) = (Rect::sized(0, 0, 1, 1), Rect::sized(0, 0, 1, 1));
            } else if keep.is_empty() {
                keep = Rect::sized(rect.x0, rect.y0, 1, 1);
            }
        }
        let mut pixels = RgbaImage::new((rect.x1 - rect.x0) as u32, (rect.y1 - rect.y0) as u32);
        for &index in layers {
            self.composite_into(index, &mut pixels, (rect.x0, rect.y0));
        }
        let mut merged = Layer::new(self.doc.layers[top].props.name.clone(), pixels);
        (merged.props.x, merged.props.y) = (rect.x0, rect.y0);
        trim_merged(&mut merged, keep);
        self.replace_merged(layers, top, merged)
    }

    /// Layer `index` composited onto `onto`, whose corner is at `origin`
    /// on the canvas, through its mask, blend mode and opacity; a hidden
    /// one adds nothing. The layer is shifted for the composite and back.
    fn composite_into(&mut self, index: usize, onto: &mut RgbaImage, origin: (i32, i32)) {
        let Some(layer) = self.doc.layers.get_mut(index) else { return };
        let (width, height) = onto.dimensions();
        layer.props.x -= origin.0;
        layer.props.y -= origin.1;
        zyme_format::composite_area(std::slice::from_ref(layer), onto, Area { x: 0, y: 0, width, height });
        layer.props.x += origin.0;
        layer.props.y += origin.1;
    }

    /// `layers` (bottom first) give way to `merged`, which takes layer
    /// `into`'s place, one of them: the others are removed, top first, and
    /// `into` becomes `merged`, as one step (the selection taken back, the
    /// removals, and `into`'s change, so undo puts each back where it
    /// was). It's the current layer, alone, unlinked, with nothing kept.
    fn replace_merged(&mut self, layers: &[usize], into: usize, merged: Layer) -> bool {
        self.settle_props();
        self.view_mask(false);
        let current = self.current;
        let Some(mut snapshot) = self.snapshot(into, false) else { return false };
        let old = self.rect_of(into);
        let mut steps = vec![Step::Picked { picked: std::mem::take(&mut self.picked), forward: false }];
        for &index in layers.iter().rev().filter(|&&index| index != into) {
            let layer = self.remove(index);
            steps.push(Step::Removed { index, current, layer: Some(layer) });
        }
        let at = into - layers.iter().filter(|&&index| index < into).count();
        self.doc.layers[at] = merged;
        snapshot.index = at;
        steps.extend(Change::between(snapshot, &self.doc.layers[at], Some(at)).map(Step::Layer));
        self.current = Some(at);
        if self.mask_target == Some(at) {
            self.mask_target = None;
        }
        self.forget_caches(at);
        self.links.unlink(at);
        self.landed = None;
        self.drop_below();
        self.touch(old.union(self.rect_of(at)));
        steps.push(Step::Picked { picked: Vec::new(), forward: true });
        self.push_steps(steps);
        self.unsaved = true;
        true
    }

    /// Flatten image: every visible layer composited, masks applied, into
    /// one layer the canvas's size (`zyme_format::flatten`), named
    /// `FLATTENED`; the hidden ones and everything off the canvas go. Its
    /// transparency stays: the paper isn't a layer. One undo step, which
    /// keeps the whole document before.
    fn flatten_image(&mut self) -> bool {
        self.settle_props();
        self.view_mask(false);
        let flat = zyme_format::flatten(&self.doc);
        self.become_one(Layer::new(FLATTENED, flat));
        true
    }

    /// The whole document becomes `layer` alone, current, as Flatten image
    /// leaves it (the piece's own lineage kept): one undo step, which
    /// keeps the whole document before, every layer as it was. Z's Deeper
    /// ([469]) lays its upscaled crop so. Nothing happens during a gesture.
    /// True if it changed.
    pub fn replace_with(&mut self, layer: Layer) -> bool {
        if self.gesture || self.pending.is_some() {
            return false;
        }
        self.settle_props();
        self.view_mask(false);
        self.become_one(layer);
        true
    }

    /// `layer` is the whole document, one undo step.
    fn become_one(&mut self, layer: Layer) {
        let mut doc = Document::new(self.doc.width, self.doc.height);
        doc.derived_from.clone_from(&self.doc.derived_from);
        doc.layers.push(layer);
        let before = std::mem::replace(&mut self.doc, doc);
        let current = self.current.replace(0);
        let picked = std::mem::take(&mut self.picked);
        self.forget_stack();
        self.push_steps(vec![
            Step::Picked { picked, forward: false },
            Step::Whole { doc: Box::new(before), current },
            Step::Picked { picked: Vec::new(), forward: true },
        ]);
        self.unsaved = true;
    }

    /// `doc` becomes the piece, opened from `path` ([133]): the top layer
    /// current, nothing kept from before, saved (to `path`, if given) and
    /// drawn whole. The piece is new and the document its size
    /// (`Canvas::open`), so there's no history to keep.
    pub(crate) fn open(&mut self, doc: Document, path: Option<PathBuf>) {
        self.doc = doc;
        self.current = self.doc.layers.len().checked_sub(1);
        self.saved_to = path;
        self.unsaved = false;
        self.forget_stack();
    }

    /// The whole document was replaced: everything kept by layer index
    /// goes, and it's all drawn again.
    fn forget_stack(&mut self) {
        self.picked.clear();
        self.loose.clear();
        self.kept.clear();
        self.links.clear();
        self.landed = None;
        self.grown = None;
        self.mask_target = None;
        self.drop_below();
        // The other document may be another size.
        self.reframe();
    }

    /// The whole document was replaced, and `before` is what it was, with
    /// `current` its current layer then: one step, for a change no layer's
    /// step can hold. It's the one step that keeps a whole document (Canvas
    /// size needs less: `resize`).
    #[cfg(test)]
    pub(crate) fn record_whole(&mut self, before: Document, current: Option<usize>) {
        if let (Some(history), None) = (&mut self.history, &self.pending) {
            history.push(Step::Whole { doc: Box::new(before), current });
        }
    }

    /// Undoes the last step, if there is one and no gesture is under way.
    /// True when the piece changed.
    pub(crate) fn undo(&mut self) -> bool {
        self.step(false)
    }

    /// Redoes the last step undone, as `undo`.
    pub(crate) fn redo(&mut self) -> bool {
        self.step(true)
    }

    fn step(&mut self, forward: bool) -> bool {
        if self.pending.is_some() {
            return false;
        }
        self.settle_props();
        let Some(history) = &mut self.history else { return false };
        let Some(step) = (if forward { history.take_redo() } else { history.take_undo() }) else { return false };
        let applied = self.apply(step, forward);
        let Some(history) = &mut self.history else { return false };
        match applied {
            Some(step) if forward => history.redone(step),
            Some(step) => history.undone(step),
            // The piece isn't what the step left: nothing in the history
            // can be trusted to fit it any more.
            None => {
                history.clear();
                return false;
            }
        }
        true
    }

    /// Takes the piece across `step`, forward (redo) or back (undo), and
    /// gives the step back to go on the other stack; `None`, with nothing
    /// changed, if the piece isn't as the step expects. A layer whose pixels
    /// change loses its kept warp, as after any change of its pixels: the
    /// next warp starts a fresh lattice over them.
    fn apply(&mut self, step: Step, forward: bool) -> Option<Step> {
        self.drop_below();
        let step = match step {
            Step::Layer(change) => {
                let old = self.rect_of(change.index);
                let layer = self.doc.layers.get_mut(change.index)?;
                let repixeled = change.apply(layer, forward).ok()?;
                let count = self.doc.layers.len();
                self.current = change.current(forward).filter(|&current| current < count);
                if repixeled {
                    self.forget_caches(change.index);
                }
                self.touch(old.union(self.rect_of(change.index)));
                Step::Layer(change)
            }
            Step::Added { index, current, layer: Some(layer) } if forward && index <= self.doc.layers.len() => {
                self.put(index, layer);
                self.current = Some(index);
                Step::Added { index, current, layer: None }
            }
            Step::Added { index, current, layer: None } if !forward && index < self.doc.layers.len() => {
                let layer = self.remove(index);
                let count = self.doc.layers.len();
                self.current = current.filter(|&current| current < count);
                Step::Added { index, current, layer: Some(layer) }
            }
            Step::Added { .. } => return None,
            // A delete is an add the other way round.
            Step::Removed { index, current, layer: Some(layer) } if !forward && index <= self.doc.layers.len() => {
                self.put(index, layer);
                let count = self.doc.layers.len();
                self.current = current.filter(|&current| current < count);
                Step::Removed { index, current, layer: None }
            }
            Step::Removed { index, current, layer: None } if forward && index < self.doc.layers.len() => {
                let layer = self.remove(index);
                self.current = below(index, self.doc.layers.len());
                Step::Removed { index, current, layer: Some(layer) }
            }
            Step::Removed { .. } => return None,
            Step::Order(moves) if moves.iter().all(|&(from, to)| from.max(to) < self.doc.layers.len()) => {
                if forward {
                    for &(from, to) in &moves {
                        self.reorder(from, to);
                    }
                } else {
                    for &(from, to) in moves.iter().rev() {
                        self.reorder(to, from);
                    }
                }
                Step::Order(moves)
            }
            Step::Order(_) => return None,
            Step::Picked { picked, forward: way } => {
                if way == forward {
                    let count = self.doc.layers.len();
                    self.picked = picked.iter().copied().filter(|&index| index < count).collect();
                }
                Step::Picked { picked, forward: way }
            }
            Step::Moved { from, to, current } if from.max(to) < self.doc.layers.len() => {
                if forward {
                    self.reorder(from, to);
                    self.current = Some(to);
                } else {
                    self.reorder(to, from);
                    self.current = current.filter(|&current| current < self.doc.layers.len());
                }
                Step::Moved { from, to, current }
            }
            Step::Moved { .. } => return None,
            Step::Whole { mut doc, current } => {
                std::mem::swap(&mut self.doc, &mut doc);
                let current = std::mem::replace(&mut self.current, current);
                self.forget_stack();
                Step::Whole { doc, current }
            }
            Step::Effect { index, before, after } => {
                let layer = self.doc.layers.get_mut(index).filter(|layer| layer.is_adjustment())?;
                layer.effect = Some(if forward { after } else { before });
                self.current = Some(index);
                self.touch(self.bounds());
                Step::Effect { index, before, after }
            }
            Step::Canvas { before, after, shift } => {
                if forward {
                    self.reshape(after, shift);
                } else {
                    self.reshape(before, (-shift.0, -shift.1));
                }
                Step::Canvas { before, after, shift }
            }
            // In order forward, in reverse back; kept in order either way.
            // One that doesn't fit leaves the ones before it applied, and
            // the history is cleared (`step`).
            Step::Many(steps) => {
                let mut applied = Vec::with_capacity(steps.len());
                if forward {
                    for step in steps {
                        applied.push(self.apply(step, true)?);
                    }
                } else {
                    for step in steps.into_iter().rev() {
                        applied.push(self.apply(step, false)?);
                    }
                    applied.reverse();
                }
                Step::Many(applied)
            }
        };
        self.unsaved = true;
        Some(step)
    }

    /// Where layer `index` covers the canvas; empty if there's no such
    /// layer. An adjustment layer ([133]) covers the whole canvas.
    pub(crate) fn rect_of(&self, index: usize) -> Rect {
        // Where a drag's preview stands in it ([179]).
        if let Some(rect) = self.overlay.as_ref().and_then(|overlay| overlay.standing(index)) {
            return rect;
        }
        match self.doc.layers.get(index) {
            None => Rect::sized(0, 0, 0, 0),
            Some(layer) if layer.is_adjustment() => self.bounds(),
            Some(layer) => Rect::sized(layer.props.x, layer.props.y, layer.pixels().width(), layer.pixels().height()),
        }
    }

    /// Layer `index` is an adjustment layer ([133]).
    pub fn is_adjustment(&self, index: usize) -> bool {
        self.doc.layers.get(index).is_some_and(Layer::is_adjustment)
    }

    /// The current layer is an adjustment layer: Move and Warp don't
    /// apply to it, and every brush paints its mask.
    pub(crate) fn on_adjustment(&self) -> bool {
        self.layer().is_some_and(Layer::is_adjustment)
    }

    /// Layer `index` shows at (`x`, `y`) on the canvas ([129]): it's
    /// visible, and its pixel there (through its transform) is more than
    /// `PICK_ALPHA` opaque after its mask and its opacity. Read straight
    /// from the layer, so it's always as the layer is now. Where it hangs
    /// off the canvas counts too, as Move shows it there.
    pub(crate) fn shows_at(&self, index: usize, x: f32, y: f32) -> bool {
        let Some(layer) = self.doc.layers.get(index).filter(|layer| layer.props.visible) else { return false };
        let pixels = layer.pixels();
        let corner = (layer.props.x, layer.props.y);
        let (lx, ly) = layer.props.transform.to_layer(corner, pixels.dimensions()).apply((f64::from(x), f64::from(y)));
        let (lx, ly) = (lx.floor() as i64, ly.floor() as i64);
        let (Ok(px), Ok(py)) = (u32::try_from(lx), u32::try_from(ly)) else { return false };
        let Some(pixel) = pixels.get_pixel_checked(px, py) else { return false };
        let mut alpha = pixel[3];
        if let Some(mask) = layer.mask.as_ref().filter(|mask| mask.enabled) {
            alpha = zyme_format::mask_alpha(alpha, mask.at(lx, ly));
        }
        f32::from(alpha) * layer.props.opacity.clamp(0.0, 1.0) > f32::from(PICK_ALPHA)
    }

    /// The topmost layer that shows at (`x`, `y`) on the canvas
    /// (`shows_at`), by index; none where only the paper or the pasteboard
    /// is. A double-click with Move picks it ([129]); Promise asks it
    /// first, so only its picture in hand is picked ([385]).
    pub fn layer_at(&self, x: f32, y: f32) -> Option<usize> {
        (0..self.doc.layers.len()).rev().find(|&index| self.shows_at(index, x, y))
    }

    /// Layer `index`'s pixels changed: what shows of it past the edge is
    /// made again, and its kept warp ends.
    fn forget_caches(&mut self, index: usize) {
        if let Some(loose) = self.loose.get_mut(index) {
            *loose = None;
        }
        if let Some(kept) = self.kept.get_mut(index) {
            *kept = None;
        }
    }

    /// Grows the current layer to cover the canvas as well as itself, with
    /// transparent pixels, so a stroke can carry colour, or blur an edge, out
    /// into what was empty (Smudge and Blur). Its `x` and `y` shift with its
    /// corner; the flatten doesn't change. The one place a layer grows, and
    /// `trim` the one place it shrinks back. True if it grew.
    pub(crate) fn grow_to_canvas(&mut self) -> bool {
        // A layer still grown from a stroke before (one that was
        // cancelled) is trimmed first: that changes it.
        if self.grown.is_some() {
            self.copy_pixels();
        }
        self.trim();
        let (Some(index), at) = (self.current, self.layer_rect()) else { return false };
        let to = at.union(self.bounds());
        let Some(layer) = self.doc.layers.get_mut(index).filter(|_| to != at && !at.is_empty()) else { return false };
        let (width, height) = ((to.x1 - to.x0) as u32, (to.y1 - to.y0) as u32);
        let mut grown = RgbaImage::new(width, height);
        let (from, into) = ((at.x1 - at.x0) as usize * 4, width as usize * 4);
        let (dx, dy) = ((at.x0 - to.x0) as usize * 4, (at.y0 - to.y0) as usize);
        for (row, old) in grown.chunks_exact_mut(into).skip(dy).zip(layer.pixels().chunks_exact(from)) {
            row[dx..dx + from].copy_from_slice(old);
        }
        let was = std::mem::replace(layer.pixels_mut(), grown);
        recorner(layer, (to.x0, to.y0));
        self.keep_pixels(was);
        self.grown = Some(Grown { index, at });
        self.repixeled();
        true
    }

    /// Trims a layer `grow_to_canvas` grew back to what it covered before and
    /// whatever the stroke left past that, so it doesn't stay the canvas's
    /// size. A part that hung off the canvas before stays. Only transparent
    /// pixels go, so the flatten doesn't change.
    pub(crate) fn trim(&mut self) {
        let Some(Grown { index, at }) = self.grown.take() else { return };
        let Some(layer) = self.doc.layers.get_mut(index) else { return };
        let (x, y) = (layer.props.x, layer.props.y);
        let keep = at.union(opaque_bounds(layer.pixels()).offset(x, y));
        let (width, height) = ((keep.x1 - keep.x0) as u32, (keep.y1 - keep.y0) as u32);
        if (width, height) == layer.pixels().dimensions() {
            return;
        }
        let trimmed = imageops::crop_imm(layer.pixels(), (keep.x0 - x) as u32, (keep.y0 - y) as u32, width, height);
        layer.set_pixels(trimmed.to_image());
        recorner(layer, (keep.x0, keep.y0));
        if let Some(loose) = self.loose.get_mut(index) {
            *loose = None;
        }
    }

    /// The current layer's pixels changed and stand for `shown`, which is
    /// what shows of it past the canvas's edge, stretched to its size: a warp
    /// being dragged shows its preview there as it is, without making an
    /// image of the whole layer.
    pub(crate) fn repixeled_as(&mut self, shown: &RgbaImage, adjusted: bool) {
        if let Some(current) = self.current {
            self.repixeled_as_at(current, shown, adjusted);
        }
    }

    /// Layer `index`'s pixels stand for `shown`, as `repixeled_as` for the
    /// current one. `adjusted`: `shown` is through the layer's adjustment
    /// already (a Move's preview, [162]).
    pub(crate) fn repixeled_as_at(&mut self, current: usize, shown: &RgbaImage, adjusted: bool) {
        if self.loose.len() < self.doc.layers.len() {
            self.loose.resize(self.doc.layers.len(), None);
        }
        let Some(props) = self.doc.layers.get(current).map(|layer| &layer.props) else { return };
        // Through the layer's HSL and filter, as the canvas shows it ([122]).
        let image = if adjusted || props.is_plain() {
            loose_image(shown)
        } else {
            let mut adjusted = shown.clone();
            adjusted.pixels_mut().for_each(|pixel| pixel.0 = props.adjust_pixel(pixel.0));
            loose_image(&adjusted)
        };
        let looks = props.looks();
        if let Some(loose) = self.loose.get_mut(current) {
            *loose = Some((looks, image));
        }
    }

    /// The visible layers that hang off the canvas, bottom first. Off the
    /// canvas they're shown as they are, at their opacity, without their
    /// blend modes: there's no paper there to blend with, and the matte
    /// dims them anyway. A layer inside the canvas costs nothing here.
    pub fn overhang(&mut self) -> Vec<Overhang> {
        self.loose.resize(self.doc.layers.len(), None);
        let canvas = self.bounds();
        // Where each is shown to be: a drag's preview's rectangle ([179]).
        let rects: Vec<Rect> = (0..self.doc.layers.len()).map(|index| self.rect_of(index)).collect();
        self.doc
            .layers
            .iter()
            .zip(&mut self.loose)
            .zip(rects)
            .filter(|((layer, _), _)| layer.props.visible && layer.props.opacity > 0.0 && !layer.is_adjustment())
            .filter_map(|((layer, loose), at)| {
                if at.is_empty() || canvas.union(at) == canvas {
                    return None;
                }
                let looks = layer.props.looks();
                if loose.as_ref().is_none_or(|(made, _)| *made != looks) {
                    // As it shows: through its HSL, its filter and its mask.
                    *loose = Some((looks, loose_image(&layer.shown())));
                }
                let image = loose.as_ref().map(|(_, image)| image.clone())?;
                Some(Overhang { image, at, opacity: layer.props.opacity })
            })
            .collect()
    }

    /// Adds an imported image as the top layer and works on it: centred, or
    /// 36 px down and right of the layer below while that one is still where
    /// it landed, back to the centre once the cascade would carry the centre
    /// past the canvas's edge.
    pub fn place(&mut self, name: String, pixels: RgbaImage, derived_from: String) {
        let mut layer = Layer::new(name, pixels);
        let (width, height) = (layer.pixels().width(), layer.pixels().height());
        let (canvas_width, canvas_height) = (self.doc.width as i32, self.doc.height as i32);
        let centre = self
            .landed
            .filter(|landed| landed.index + 1 == self.doc.layers.len())
            .filter(|landed| {
                let below = &self.doc.layers[landed.index];
                Rect::sized(below.props.x, below.props.y, below.pixels().width(), below.pixels().height()) == landed.at
            })
            .map(|landed| (landed.centre.0 + CASCADE, landed.centre.1 + CASCADE))
            .filter(|&(x, y)| x < canvas_width && y < canvas_height)
            .unwrap_or((canvas_width / 2, canvas_height / 2));
        // Twice the centre less the size, halved, so a centred import lands
        // where it always has, odd sizes included.
        layer.props.x = (2 * centre.0 - width as i32) / 2;
        layer.props.y = (2 * centre.1 - height as i32) / 2;
        layer.props.derived_from = Some(derived_from);
        let at = Rect::sized(layer.props.x, layer.props.y, width, height);
        self.landed = Some(Landing { index: self.doc.layers.len(), centre, at });
        if let Some(history) = &mut self.history {
            history.push(Step::Added { index: self.doc.layers.len(), current: self.current, layer: None });
        }
        self.doc.layers.push(layer);
        self.current = Some(self.doc.layers.len() - 1);
        self.picked.clear();
        self.drop_below();
        self.touch(self.layer_rect());
        self.unsaved = true;
    }

    /// Pictures dropped on the canvas at canvas point `at` ([116]): each a
    /// new layer, placed as an import is (fitted, named after its file, its
    /// path as its lineage), stacked in order directly above the current
    /// layer (at the bottom of an empty piece). The first is centred on the
    /// drop point (kept on the canvas), each next one 36 px down and right
    /// of the one before, back to the drop point before its centre would
    /// leave the canvas, as imports cascade. They're the selection after,
    /// the last one current, as Duplicate leaves its copies. One undo step.
    /// Nothing happens during a gesture or with no pictures. True if it did.
    pub(crate) fn drop_layers(&mut self, pictures: Vec<Dropped>, at: (i32, i32)) -> bool {
        if pictures.is_empty() || self.gesture || self.pending.is_some() {
            return false;
        }
        self.settle_props();
        let (canvas_width, canvas_height) = (self.doc.width as i32, self.doc.height as i32);
        let at = (at.0.clamp(0, canvas_width - 1), at.1.clamp(0, canvas_height - 1));
        let current = self.current;
        let first = current.map_or(0, |current| current + 1);
        let mut steps = vec![Step::Picked { picked: self.picked.clone(), forward: false }];
        let mut centre = at;
        let mut last = None;
        for (k, Dropped { name, pixels, derived_from }) in pictures.into_iter().enumerate() {
            if k > 0 {
                centre = (centre.0 + CASCADE, centre.1 + CASCADE);
                if centre.0 >= canvas_width || centre.1 >= canvas_height {
                    centre = at;
                }
            }
            let mut layer = Layer::new(name, pixels);
            let (width, height) = (layer.pixels().width(), layer.pixels().height());
            // As `place` centres: twice the centre less the size, halved.
            layer.props.x = (2 * centre.0 - width as i32) / 2;
            layer.props.y = (2 * centre.1 - height as i32) / 2;
            layer.props.derived_from = Some(derived_from);
            let landing = Rect::sized(layer.props.x, layer.props.y, width, height);
            let index = first + k;
            self.put(index, layer);
            steps.push(Step::Added { index, current, layer: None });
            last = Some(Landing { index, centre, at: landing });
        }
        let Some(last) = last else { return false };
        self.picked = (first..last.index).collect();
        self.make_current(last.index);
        steps.push(Step::Picked { picked: self.picked.clone(), forward: true });
        // An import after cascades from the last one, while it's on top.
        self.landed = Some(last).filter(|last| last.index + 1 == self.doc.layers.len());
        self.push_steps(steps);
        self.unsaved = true;
        true
    }

    /// Where the canvas is on screen from now on, in the view's physical
    /// pixels: the next `redraw` shows it there. `Canvas` sets it from its
    /// camera before each.
    pub fn look(&mut self, sight: Sight) {
        self.sight = Some(sight);
    }

    /// Where the canvas is on screen: as `look` set it, or whole at 1:1.
    pub fn sight(&self) -> Sight {
        self.sight.unwrap_or_else(|| Sight::whole(self.size()))
    }

    /// The view, if anything changed since it was last drawn or it's seen
    /// from elsewhere (`look`): what changed flattened, then the view
    /// sampled again where that reaches, or whole for a new sight ([178]).
    pub fn redraw(&mut self) -> Option<Shown> {
        if self.overlay.is_some() {
            return self.redraw_overlay();
        }
        self.flush();
        let started = perf::start();
        let shown = self.view.show(&self.flat, self.sight());
        perf::add(perf::Phase::Paint, started);
        shown
    }

    /// What's changed since the view was last drawn, flattened, and the
    /// view's levels marked stale there.
    fn flush(&mut self) {
        // A change under a blur adjustment layer spreads as far as it
        // reaches ([133]); with none, nothing grows.
        let spread = reach(&self.doc.layers);
        let changed = self.dirty.grown(spread).union(self.exact).clip(self.doc.width, self.doc.height);
        self.dirty = Rect::sized(0, 0, 0, 0);
        self.exact = Rect::sized(0, 0, 0, 0);
        if !changed.is_empty() {
            let started = perf::start();
            self.flatten(changed);
            self.view.changed(changed);
            perf::add(perf::Phase::Flatten, started);
        }
    }

    /// A drag's frame, shown as an overlay ([179]): made again first if
    /// the canvas is seen from elsewhere (a wheel turn mid-drag), and
    /// drawn only if something moved since the last.
    fn redraw_overlay(&mut self) -> Option<Shown> {
        let sight = self.sight();
        let old = self.overlay.take()?;
        let mut overlay = if old.sight == sight {
            old
        } else {
            let lowest = old.moving().into_iter().min().unwrap_or(0);
            let moving = old.moving();
            self.hold_all();
            let live = old.is_live();
            let mut overlay = Overlay::new(&self.doc.layers, (lowest, &moving), &self.below, self.size(), sight, !live);
            if live {
                overlay.live();
            }
            overlay.carry(old);
            overlay.due = true;
            overlay
        };
        let shown = overlay.due.then(|| {
            let covers = overlay.covers();
            let frame = overlay.compose(&self.doc.layers);
            let started = perf::start();
            let shown = self.view.show_overlay(frame, covers);
            perf::add(perf::Phase::Paint, started);
            shown
        });
        self.overlay = Some(overlay);
        shown
    }

    /// Every shown layer with an HSL keeps its adjusted pixels ([122]), so
    /// a flatten reads them and a stroke on another layer costs nothing
    /// more; made once, again only when its pixels or HSL change. Not the
    /// layers a gesture is changing: they're adjusted as they're painted,
    /// only where they changed, and kept once it's over.
    fn keep_adjusted(&mut self) {
        let busy = if self.gesture { self.gesture_layers() } else { Vec::new() };
        for (index, layer) in self.doc.layers.iter_mut().enumerate() {
            if layer.props.visible && !busy.contains(&index) {
                layer.keep_adjusted();
            }
        }
    }

    /// Flattens `changed` (inside the canvas) into `flat`: from `below` and
    /// the current layer up while a gesture holds it, else every layer.
    fn flatten(&mut self, changed: Rect) {
        if self.viewing_mask() {
            self.flatten_mask(changed);
            return;
        }
        self.keep_adjusted();
        let size = self.size();
        // Held under the current layer, or under the lowest of a group's
        // Move ([162]).
        let lowest = if self.gesture { self.gesture_layers().into_iter().min() } else { None };
        match self.below_of.filter(|&below_of| Some(below_of) == self.current || Some(below_of) == lowest) {
            Some(held) => self.flatten_held(held, changed.clip(size.0, size.1)),
            None => zyme_format::flatten_area(&self.doc, &mut self.flat, area(changed, size)),
        }
    }

    /// Flattens `changed` (inside the canvas) from `below` and layer
    /// `held` (the current one, or a group's lowest) up. A blur adjustment
    /// layer ([133]) among them reads what's
    /// under it past `changed`, so `below` is laid in that far too for
    /// the flatten, and what `flat` held there is put back after. With an
    /// averaged-down effect at hand (`effected`), the current layer is
    /// mixed in from it, and the flatten goes on from the layer above.
    /// With the layers over a Move held in `above` ([162]), the flatten
    /// stops under them and lays `above` on top.
    fn flatten_held(&mut self, held: usize, changed: Rect) {
        let size = self.size();
        let from = if self.effected.is_some() { held + 1 } else { held };
        let to = self.above_of.unwrap_or(self.doc.layers.len()).max(from);
        let grown = changed.grown(reach(&self.doc.layers[from..to])).clip(size.0, size.1);
        let kept = (grown != changed).then(|| crop(&self.flat, grown));
        self.hold_area(grown);
        let stride = size.0 as usize * 4;
        let span = grown.x0 as usize * 4..grown.x1 as usize * 4;
        let rows = self.flat.chunks_exact_mut(stride).zip(self.below.chunks_exact(stride));
        for (onto, from) in rows.skip(grown.y0 as usize).take((grown.y1 - grown.y0) as usize) {
            onto[span.clone()].copy_from_slice(&from[span.clone()]);
        }
        if let (Some(effected), Some(layer)) = (&self.effected, self.doc.layers.get(held)) {
            mix_effected(&mut self.flat, layer, effected, grown);
            self.coarse = self.coarse.union(changed);
        }
        zyme_format::composite_area(&self.doc.layers[from..to], &mut self.flat, area(changed, size));
        if self.above_of.is_some() {
            zyme_format::composite_area(std::slice::from_ref(&self.above), &mut self.flat, area(changed, size));
            self.coarse = self.coarse.union(changed.intersect(self.above_covers));
        }
        if let Some(kept) = kept {
            restore(&mut self.flat, &kept, grown, changed);
        }
    }

    /// Lays `changed` (inside the canvas) of the current layer's mask into
    /// `flat` as opaque grey, wherever it falls: the mask viewed alone.
    fn flatten_mask(&mut self, changed: Rect) {
        let Some(layer) = self.current.and_then(|index| self.doc.layers.get(index)) else { return };
        let Some(mask) = &layer.mask else { return };
        let (x0, y0) = (i64::from(layer.props.x), i64::from(layer.props.y));
        let changed = changed.clip(self.doc.width, self.doc.height);
        for y in changed.y0..changed.y1 {
            for x in changed.x0..changed.x1 {
                let value = mask.at(i64::from(x) - x0, i64::from(y) - y0);
                self.flat.put_pixel(x as u32, y as u32, image::Rgba([value, value, value, 255]));
            }
        }
    }

    /// Saves in place, where it was saved before (`to` is `None`), or as a
    /// whole new `.zyme` at `to`, replacing what's there safely; the piece
    /// then belongs to `to`, so later saves go there. `.zyme` is added to a
    /// name without it. A piece saved somewhere new after being saved
    /// elsewhere records where it came from as its `derived_from`, as the
    /// Brushes does for a brush saved under a new name.
    pub fn save(&mut self, to: Option<&Path>) -> Result<PathBuf, String> {
        let written = match (to, &self.saved_to) {
            (Some(to), saved_to) => {
                let path = zyme_path(to);
                let lineage = self.doc.derived_from.clone();
                if let Some(old) = saved_to.as_ref().filter(|old| **old != path) {
                    self.doc.derived_from = Some(old.display().to_string());
                }
                zyme_format::save_as(&path, &mut self.doc)
                    .map(|()| path)
                    .inspect_err(|_| self.doc.derived_from = lineage)
            }
            (None, Some(path)) => zyme_format::save(path, &mut self.doc).map(|()| path.clone()),
            (None, None) => return Err("choose where to save".to_owned()),
        };
        let path = written.map_err(|e| e.to_string())?;
        self.saved_to = Some(path.clone());
        self.unsaved = false;
        Ok(path)
    }

    /// What the save dialog offers: where it was saved, or a new name in
    /// `folder` (the output folder) when it hasn't been.
    pub fn suggested(&self, folder: Option<&Path>) -> PathBuf {
        self.saved_to.clone().unwrap_or_else(|| {
            let name = format!("{UNTITLED}.{}", zyme_format::EXTENSION);
            folder.map_or_else(|| PathBuf::from(&name), |folder| folder.join(&name))
        })
    }
}

/// `rect` (inside it) of `image`, its rows one after another.
fn crop(image: &RgbaImage, rect: Rect) -> Vec<u8> {
    let stride = image.width() as usize * 4;
    let span = rect.x0 as usize * 4..rect.x1 as usize * 4;
    let rows = image.chunks_exact(stride).skip(rect.y0 as usize).take((rect.y1 - rect.y0) as usize);
    rows.flat_map(|row| &row[span.clone()]).copied().collect()
}

/// `kept` (`crop` of `rect`) put back into `image`, but for `inside`, which
/// `rect` holds.
fn restore(image: &mut RgbaImage, kept: &[u8], rect: Rect, inside: Rect) {
    let stride = image.width() as usize * 4;
    let width = (rect.x1 - rect.x0) as usize * 4;
    let rows = image.chunks_exact_mut(stride).skip(rect.y0 as usize).zip(kept.chunks_exact(width));
    for ((row, from), y) in rows.zip(rect.y0..rect.y1) {
        let row = &mut row[rect.x0 as usize * 4..rect.x1 as usize * 4];
        if (inside.y0..inside.y1).contains(&y) {
            let (left, right) = ((inside.x0 - rect.x0) as usize * 4, (inside.x1 - rect.x0) as usize * 4);
            row[..left].copy_from_slice(&from[..left]);
            row[right..].copy_from_slice(&from[right..]);
        } else {
            row.copy_from_slice(from);
        }
    }
}

/// The adjustment `layer`'s effect, from `effected`, mixed into `rect`
/// (inside the canvas) of `flat` through its mask, opacity and blend, as
/// a flatten mixes it ([133]), in bands of rows on threads of their own.
fn mix_effected(flat: &mut RgbaImage, layer: &Layer, effected: &Effected, rect: Rect) {
    let width = flat.width();
    let stride = width as usize * 4;
    let (dx, dy) = (i64::from(layer.props.x), i64::from(layer.props.y));
    let (blend, opacity, mask) = (layer.props.blend, layer.props.opacity, layer.mask.as_ref());
    let rows = &mut flat.as_mut()[rect.y0 as usize * stride..rect.y1 as usize * stride];
    warp::in_bands(rows, width, rect.y0 as u32, |top, rows| {
        for (y, row) in (top..).zip(rows.chunks_exact_mut(stride)) {
            let pixels = &mut row.as_chunks_mut::<4>().0[rect.x0 as usize..rect.x1 as usize];
            for (pixel, x) in pixels.iter_mut().zip(rect.x0 as u32..) {
                let value = match mask {
                    Some(mask) if mask.enabled => mask.at(i64::from(x) - dx, i64::from(y) - dy),
                    Some(_) => u8::MAX,
                    None => 0,
                };
                if value != 0 {
                    *pixel = zyme_format::mix_effect(blend, *pixel, effected.at(x, y), value, opacity);
                }
            }
        }
    });
}

/// A merged layer that grew for a blur ([133]) cut back to `keep` (on the
/// canvas) and whatever the blur spread past it: only clear pixels go.
fn trim_merged(layer: &mut Layer, keep: Rect) {
    let (x, y) = (layer.props.x, layer.props.y);
    let keep = keep.union(opaque_bounds(layer.pixels()).offset(x, y));
    let (width, height) = ((keep.x1 - keep.x0) as u32, (keep.y1 - keep.y0) as u32);
    if (width, height) == layer.pixels().dimensions() {
        return;
    }
    let trimmed = imageops::crop_imm(layer.pixels(), (keep.x0 - x) as u32, (keep.y0 - y) as u32, width, height);
    layer.set_pixels(trimmed.to_image());
    (layer.props.x, layer.props.y) = (keep.x0, keep.y0);
}

/// The size and canvas corner a new mask for `layer` covers: its pixels,
/// or for an adjustment layer ([133]) the canvas (a `canvas` in size),
/// lined up with it first (`cover_canvas`).
fn mask_frame(layer: &mut Layer, canvas: (u32, u32)) -> ((u32, u32), (i32, i32)) {
    if layer.is_adjustment() {
        recorner(layer, (0, 0));
        return (canvas, (0, 0));
    }
    (layer.pixels().dimensions(), (layer.props.x, layer.props.y))
}

/// An adjustment layer ([133]) made to line up with the canvas: its corner
/// at the canvas's (its mask moving the other way, so it stays where it
/// is) and its mask covering the canvas exactly (`Mask::covering`), black
/// if it had none. It shows the same.
fn cover_canvas(layer: &mut Layer, size: (u32, u32)) {
    recorner(layer, (0, 0));
    let mask = layer.mask.get_or_insert_with(|| Mask::new(0, 0, image::GrayImage::new(size.0, size.1), 0));
    if (mask.x, mask.y, mask.pixels().dimensions()) != (0, 0, size) {
        *mask = mask.covering(size.0, size.1);
    }
}

/// Moves `layer`'s corner to `to` while its pixels stay where they are on
/// the canvas (a grow or a trim): its mask, relative to the corner, moves
/// the other way, so it stays on the same pixels.
fn recorner(layer: &mut Layer, to: (i32, i32)) {
    let (dx, dy) = (to.0 - layer.props.x, to.1 - layer.props.y);
    if let Some(mask) = &mut layer.mask {
        mask.x -= dx;
        mask.y -= dy;
    }
    (layer.props.x, layer.props.y) = to;
}

/// `rect`, clipped to a canvas `size`, as zyme-format's `Area`; empty if
/// it's off the canvas.
fn area(rect: Rect, size: (u32, u32)) -> Area {
    let rect = rect.clip(size.0, size.1);
    let (width, height) = ((rect.x1 - rect.x0).max(0) as u32, (rect.y1 - rect.y0).max(0) as u32);
    Area { x: rect.x0 as u32, y: rect.y0 as u32, width, height }
}

/// Where `image` has pixels that aren't wholly transparent, in its own
/// pixels; empty if it has none.
fn opaque_bounds(image: &RgbaImage) -> Rect {
    let width = image.width() as usize;
    let mut bounds = Rect::sized(0, 0, 0, 0);
    for (y, row) in (0..).zip(image.as_raw().chunks_exact(width * 4)) {
        let pixels = row.as_chunks::<4>().0;
        let Some(first) = pixels.iter().position(|pixel| pixel[3] != 0) else { continue };
        let last = pixels.iter().rposition(|pixel| pixel[3] != 0).unwrap_or(first);
        bounds = bounds.union(Rect { x0: first as i32, y0: y, x1: last as i32 + 1, y1: y + 1 });
    }
    bounds
}

/// A new piece's name in the save dialog.
const UNTITLED: &str = "untitled";

/// `pixels` as an image of their own, for the view past the canvas's edge.
fn loose_image(pixels: &RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height()))
}

/// `path`, ending in `.zyme` (any case): as given if it does, else with it
/// added, so `collage.png` saves as `collage.png.zyme`.
pub fn zyme_path(path: &Path) -> PathBuf {
    if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case(zyme_format::EXTENSION)) {
        return path.to_owned();
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(zyme_format::EXTENSION);
    PathBuf::from(name)
}

/// Reads a drawn picture: a raster, or a `.zyme` piece flattened onto a
/// transparent canvas its size, since the canvas works one layer at a time.
pub fn read(path: &Path) -> Result<RgbaImage, String> {
    if zyme_io::is_piece(path) {
        return zyme_format::load(path).map(|doc| zyme_format::flatten(&doc)).map_err(|e| e.to_string());
    }
    image::open(path).map(|image| image.to_rgba8()).map_err(|e| e.to_string())
}

/// Reads a `.zyme` piece whole, to open as the piece (`Canvas::open`,
/// [133]): its layers, masks and adjustment layers as saved. A piece with
/// scaled, turned or flipped layers ([123], a Viz board) is flattened into
/// one layer, since the canvas keeps pixels only. A free function, so it
/// can run on a thread of its own.
pub fn open(path: &Path) -> Result<Document, String> {
    let doc = zyme_format::load(path).map_err(|e| e.to_string())?;
    if doc.layers.iter().all(|layer| layer.props.transform.is_identity()) {
        return Ok(doc);
    }
    Ok(flattened(&doc))
}

/// `doc` as one layer, `FLATTENED`, its size, as Flatten image leaves it.
pub(crate) fn flattened(doc: &Document) -> Document {
    let mut flat = Document::new(doc.width, doc.height);
    flat.derived_from.clone_from(&doc.derived_from);
    flat.layers.push(Layer::new(FLATTENED, zyme_format::flatten(doc)));
    flat
}

/// A picture read for a drop (`read_dropped`), fitted and ready to land
/// (`Piece::drop_layers`).
pub struct Dropped {
    pub name: String,
    pub pixels: RgbaImage,
    pub derived_from: String,
}

/// Reads the files dropped on the canvas as Import reads a picture (`read`,
/// a `.zyme` flattened to one picture), each fitted to a canvas `size`, in
/// the order dropped, and how many couldn't be read (not a picture, a
/// folder, gone). A free function, so it can run on a thread of its own.
pub fn read_dropped(paths: &[PathBuf], size: (u32, u32)) -> (Vec<Dropped>, usize) {
    let mut skipped = 0;
    let pictures = paths
        .iter()
        .filter_map(|path| {
            let read = read(path).ok().map(|pixels| Dropped {
                name: path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned()),
                pixels: fit(pixels, size),
                derived_from: path.to_string_lossy().into_owned(),
            });
            skipped += usize::from(read.is_none());
            read
        })
        .collect();
    (pictures, skipped)
}

/// Scales an imported image to land at most 65% of a canvas `size` on each
/// side, as Zyme Draw places them, keeping its proportions. A free function,
/// so a picture can be read and fitted on a thread of its own.
pub fn fit(pixels: RgbaImage, size: (u32, u32)) -> RgbaImage {
    let (width, height) = (pixels.width() as f32, pixels.height() as f32);
    let scale = (PLACED * size.0 as f32 / width).min(PLACED * size.1 as f32 / height);
    let (to_width, to_height) = ((width * scale).round().max(1.0) as u32, (height * scale).round().max(1.0) as u32);
    if (to_width, to_height) == pixels.dimensions() {
        return pixels;
    }
    imageops::resize(&pixels, to_width, to_height, FilterType::CatmullRom)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn names_end_in_zyme() {
        assert_eq!(zyme_path(Path::new("/p/collage")), Path::new("/p/collage.zyme"));
        assert_eq!(zyme_path(Path::new("/p/collage.zyme")), Path::new("/p/collage.zyme"));
        assert_eq!(zyme_path(Path::new("/p/collage.ZYME")), Path::new("/p/collage.ZYME"));
        assert_eq!(zyme_path(Path::new("/p/collage.png")), Path::new("/p/collage.png.zyme"));
        assert_eq!(Piece::new(1600, 2000).suggested(None), Path::new("untitled.zyme"));
        assert_eq!(Piece::new(1600, 2000).suggested(Some(Path::new("/z/out"))), Path::new("/z/out/untitled.zyme"));
    }

    /// The nine anchors: nothing moves at the left or top, the whole change
    /// at the right or bottom, half of it, rounded down, in the middle;
    /// growing or shrinking alike.
    #[test]
    fn an_anchor_shifts_by_its_share_of_the_change() {
        assert_eq!(Anchor::default(), Anchor::CENTRE);
        assert_eq!(Anchor::ALL[4], Anchor::CENTRE);
        for (i, anchor) in Anchor::ALL.into_iter().enumerate() {
            assert_eq!(anchor.index(), i);
            assert_eq!(Anchor::from_index(i), Some(anchor));
        }
        assert_eq!(Anchor::from_index(9), None);
        let grow = ((1600, 2000), (2401, 2600));
        assert_eq!(Anchor { column: 0, row: 0 }.shift(grow.0, grow.1), (0, 0));
        assert_eq!(Anchor::CENTRE.shift(grow.0, grow.1), (400, 300));
        assert_eq!(Anchor { column: 2, row: 2 }.shift(grow.0, grow.1), (801, 600));
        assert_eq!(Anchor { column: 1, row: 2 }.shift((1600, 2000), (1599, 1000)), (-1, -1000));
    }

    #[test]
    fn save_as_makes_a_second_copy_and_later_saves_go_to_it() {
        let dir = std::env::temp_dir().join(format!("zyme-canvas-save-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        let mut piece = Piece::new(1600, 2000);
        assert!(piece.save(None).is_err(), "nowhere yet");

        piece.place("one".to_owned(), RgbaImage::new(4, 4), "one.png".to_owned());
        let first = piece.save(Some(&dir.join("mine"))).expect("first save");
        assert_eq!(first, dir.join("mine.zyme"));
        assert!(!piece.unsaved);
        assert_eq!(piece.suggested(Some(&dir)), first);

        let second = piece.save(Some(&dir.join("other.zyme"))).expect("save as");
        assert_eq!(piece.saved_to.as_deref(), Some(second.as_path()));

        piece.place("two".to_owned(), RgbaImage::new(4, 4), "two.png".to_owned());
        assert_eq!(piece.save(None).expect("save"), second);
        assert_eq!(zyme_format::load(&second).expect("second").layers.len(), 2);
        assert_eq!(zyme_format::load(&first).expect("first").layers.len(), 1, "the first copy stays as it was");
        let lineage = zyme_format::load_manifest(&second).expect("manifest").derived_from;
        assert_eq!(lineage, Some(first.display().to_string()), "the copy says where it came from");
        assert_eq!(zyme_format::load_manifest(&first).expect("manifest").derived_from, None);

        // Saving over the first replaces it whole.
        piece.save(Some(&first)).expect("replace");
        assert_eq!(zyme_format::load(&first).expect("first").layers.len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Imports in a row cascade 36 px down and right of the one below while
    /// it hasn't moved, whatever their sizes; one after a move lands centred,
    /// and the cascade wraps to the centre before leaving the canvas.
    #[test]
    fn imports_cascade_until_one_is_moved() {
        let mut piece = Piece::new(1600, 2000);
        let centre = |piece: &Piece| {
            let layer = piece.layer().expect("placed");
            (layer.props.x + layer.pixels().width() as i32 / 2, layer.props.y + layer.pixels().height() as i32 / 2)
        };
        piece.place("a".to_owned(), RgbaImage::new(100, 100), String::new());
        assert_eq!(centre(&piece), (800, 1000));
        piece.place("b".to_owned(), RgbaImage::new(60, 200), String::new());
        assert_eq!(centre(&piece), (836, 1036));
        piece.place("c".to_owned(), RgbaImage::new(100, 100), String::new());
        assert_eq!(centre(&piece), (872, 1072));

        piece.layer_mut().expect("c").props.x += 5;
        piece.place("d".to_owned(), RgbaImage::new(100, 100), String::new());
        assert_eq!(centre(&piece), (800, 1000), "after a move, centred");

        // From the centre, x reaches the edge first: 800 + 22 × 36 = 1592,
        // and one more step would put the centre past 1600.
        for i in 0..22 {
            piece.place(format!("e{i}"), RgbaImage::new(100, 100), String::new());
        }
        assert_eq!(centre(&piece), (1592, 1792));
        piece.place("f".to_owned(), RgbaImage::new(100, 100), String::new());
        assert_eq!(centre(&piece), (800, 1000), "wrapped back to the centre");
    }

    /// A drop lands its pictures above the current layer, the first centred
    /// on the drop point and the rest cascading from it (back to the point
    /// at the canvas's edge), selects just them with the last current, and
    /// is one undo step.
    #[test]
    fn a_drop_lands_above_the_current_layer_cascading_from_the_point() {
        let mut piece = Piece::new(1600, 2000);
        piece.set_undo(Some(Cap::DEFAULT));
        let dropped = |name: &str| Dropped {
            name: name.to_owned(),
            pixels: RgbaImage::new(100, 60),
            derived_from: format!("/p/{name}.png"),
        };
        let centre = |piece: &Piece, index: usize| {
            let layer = &piece.doc.layers[index];
            (layer.props.x + layer.pixels().width() as i32 / 2, layer.props.y + layer.pixels().height() as i32 / 2)
        };
        assert!(!piece.drop_layers(Vec::new(), (10, 10)), "nothing to drop");

        assert!(piece.drop_layers(vec![dropped("first")], (300, 400)));
        assert_eq!(centre(&piece, 0), (300, 400));
        piece.place("top".to_owned(), RgbaImage::new(10, 10), String::new());
        piece.choose(0);
        let before: Vec<String> = piece.doc.layers.iter().map(|layer| layer.props.name.clone()).collect();

        assert!(piece.drop_layers(vec![dropped("a"), dropped("b"), dropped("c")], (1540, 100)));
        let names: Vec<&str> = piece.doc.layers.iter().map(|layer| layer.props.name.as_str()).collect();
        assert_eq!(names, ["first", "a", "b", "c", "top"], "above the current layer, in order");
        assert_eq!(centre(&piece, 1), (1540, 100));
        assert_eq!(centre(&piece, 2), (1576, 136), "36 px down and right");
        assert_eq!(centre(&piece, 3), (1540, 100), "back to the point past the edge");
        assert_eq!(piece.selected(), [1, 2, 3]);
        assert_eq!(piece.current(), Some(3));
        assert_eq!(piece.doc.layers[2].props.derived_from.as_deref(), Some("/p/b.png"));

        // Off the canvas, the point is kept on it.
        assert!(piece.drop_layers(vec![dropped("off")], (-500, 9000)));
        assert_eq!(centre(&piece, 4), (0, 1999));

        assert!(piece.undo());
        assert!(piece.undo(), "the three at once");
        let names: Vec<String> = piece.doc.layers.iter().map(|layer| layer.props.name.clone()).collect();
        assert_eq!(names, before);
        assert_eq!(piece.selected(), [0]);
        assert!(piece.redo());
        assert_eq!(piece.doc.layers.len(), 5);
        assert_eq!(piece.selected(), [1, 2, 3]);
    }

    /// Dropped files are read as Import reads them, fitted, in order; what
    /// can't be read is counted, not added.
    #[test]
    fn dropped_files_read_in_order_and_count_the_rest() {
        let dir = std::env::temp_dir().join(format!("zyme-canvas-drop-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        RgbaImage::new(4000, 100).save(dir.join("wide.png")).expect("png");
        RgbaImage::new(20, 30).save(dir.join("small.png")).expect("png");
        fs::write(dir.join("notes.txt"), "not a picture").expect("text");
        let mut doc = Document::new(50, 40);
        doc.layers.push(Layer::new("only", RgbaImage::new(50, 40)));
        zyme_format::save(&dir.join("piece.zyme"), &mut doc).expect("piece");
        let paths = ["wide.png", "notes.txt", "piece.zyme", "missing.png", "small.png"].map(|name| dir.join(name));

        let (pictures, skipped) = read_dropped(&paths, (1600, 2000));
        assert_eq!(skipped, 2);
        let names: Vec<&str> = pictures.iter().map(|picture| picture.name.as_str()).collect();
        assert_eq!(names, ["wide", "piece", "small"]);
        assert_eq!(pictures[0].pixels.width(), 1040, "fitted to 65% of the canvas");
        assert_eq!(pictures[1].pixels.dimensions().0, 1040, "a piece, flattened");
        assert_eq!(pictures[2].derived_from, dir.join("small.png").to_string_lossy());
        let _ = fs::remove_dir_all(&dir);
    }

    /// Whichever of the two views a redraw shows, it's the whole flatten on
    /// white, however the changes fell between them.
    #[test]
    fn each_view_shows_the_whole_flatten() {
        let mut piece = Piece::new(1600, 2000);
        piece.set_ground(Ground::White);
        let mut rng = fastrand::Rng::with_seed(58);
        let pixels = RgbaImage::from_fn(300, 200, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
        piece.place("one".to_owned(), pixels, String::new());
        let mut held = Vec::new();
        for step in 0..5 {
            let old = piece.layer_rect();
            if let Some(layer) = piece.layer_mut() {
                (layer.props.x, layer.props.y) = (40 * step, 300 + 70 * step);
            }
            piece.touch(old.union(piece.layer_rect()));
            let shown = piece.redraw().and_then(|shown| shown.image.to_rgb8()).expect("a frame");
            let flat = zyme_format::flatten(&piece.doc);
            let white = |c: u8, a: u8| ((u32::from(c) * u32::from(a) + 255 * (255 - u32::from(a)) + 127) / 255) as u8;
            let expected: Vec<slint::Rgb8Pixel> = flat
                .pixels()
                .map(|p| slint::Rgb8Pixel::new(white(p[0], p[3]), white(p[1], p[3]), white(p[2], p[3])))
                .collect();
            assert!(shown.as_slice() == expected.as_slice(), "step {step}");
            // As Slint holds the image it shows.
            held.push(shown);
        }
    }

    #[test]
    fn only_layers_that_hang_off_the_canvas_show_past_it() {
        let mut piece = Piece::new(1600, 2000);
        piece.place("inside".to_owned(), RgbaImage::from_pixel(100, 100, image::Rgba([1, 2, 3, 255])), String::new());
        piece.place("hidden".to_owned(), RgbaImage::new(100, 100), String::new());
        if let Some(layer) = piece.layer_mut() {
            (layer.props.x, layer.props.visible) = (-50, false);
        }
        piece.place("off".to_owned(), RgbaImage::from_pixel(100, 100, image::Rgba([9, 9, 9, 255])), String::new());
        if let Some(layer) = piece.layer_mut() {
            (layer.props.x, layer.props.y, layer.props.opacity) = (1600 - 40, -10, 0.5);
        }
        let shown = piece.overhang();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].at, Rect::sized(1600 - 40, -10, 100, 100));
        assert_eq!(shown[0].opacity, 0.5);
        // Made once, kept until its pixels change.
        let first = shown[0].image.clone();
        assert!(piece.overhang()[0].image == first);
        piece.touch_layer(Rect::sized(0, 0, 4, 4));
        assert!(piece.overhang()[0].image != first, "made again after a stroke");
    }

    /// [53]'s case: 4 and 8 layers of 1040×832 (alpha 200, opacity 0.8 above
    /// the first, the blend modes in turn), the current one on top or in the
    /// middle, moved a pixel a frame, without and with the layers below held
    /// flat. Times the press's hold, a whole Move frame, a frame while the last
    /// frame's image is still held, as Slint holds it (since [58] the other of
    /// the two views is painted, so nothing is copied), and the full flatten
    /// alone. Run in release:
    /// `cargo test --release -p zyme-canvas -- --ignored --nocapture timing`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn timing() {
        const MODES: [Blend; 4] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Darken];
        let runs = 30;
        let ms = |start: std::time::Instant| start.elapsed().as_secs_f64() * 1000.0 / f64::from(runs);
        let step = |piece: &mut Piece, i: u32| {
            let old = piece.layer_rect();
            if let Some(layer) = piece.layer_mut() {
                layer.props.x += if i.is_multiple_of(2) { 1 } else { -1 };
            }
            piece.touch(old.union(piece.layer_rect()));
        };
        for count in [4, 8] {
            for (place, current) in [("top", count - 1), ("middle", count / 2)] {
                let mut piece = Piece::new(1600, 2000);
                for i in 0..count {
                    let shade = [180u8, 120, 60].map(|c| c.wrapping_add(i as u8 * 17));
                    let pixels = RgbaImage::from_pixel(1040, 832, image::Rgba([shade[0], shade[1], shade[2], 200]));
                    piece.place(format!("l{i}"), pixels, String::new());
                    let layer = &mut piece.doc.layers[i];
                    layer.props.blend = MODES[i % MODES.len()];
                    layer.props.opacity = if i == 0 { 1.0 } else { 0.8 };
                }
                piece.choose(current);
                piece.redraw();
                for held_below in [false, true] {
                    let start = std::time::Instant::now();
                    for _ in 0..runs {
                        piece.hold_below();
                    }
                    let hold = ms(start);
                    if !held_below {
                        piece.drop_below();
                    }
                    let start = std::time::Instant::now();
                    for i in 0..runs {
                        step(&mut piece, i);
                        drop(piece.redraw());
                    }
                    let frame = ms(start);
                    let mut shown = piece.redraw();
                    let start = std::time::Instant::now();
                    for i in 0..runs {
                        step(&mut piece, i);
                        shown = piece.redraw().or(shown);
                    }
                    let cow = ms(start);
                    drop(shown);
                    let changed = Rect::sized(279, 584, 1042, 832);
                    let start = std::time::Instant::now();
                    for _ in 0..runs {
                        piece.flatten(changed);
                    }
                    let flatten = ms(start);
                    let label =
                        if held_below { format!("held below (hold {hold:.2} ms)") } else { "every layer".to_owned() };
                    eprintln!(
                        "{count} layers, current {place}, {label}: frame {frame:.2} ms (flatten {flatten:.2}), image held {cow:.2} ms"
                    );
                }
                piece.drop_below();
            }
        }
    }
}
