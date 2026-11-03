//! The composition: a `.zyme` document, which layer is being worked on, and
//! the view of it on screen. Only what a gesture changed is flattened again,
//! onto white, the paper, and during a gesture the layers under the one it
//! changes are kept flat, so only that one and those above it are composited.

use std::path::{Path, PathBuf};

use image::RgbaImage;
use image::imageops::{self, FilterType};
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
use zyme_format::{Area, Blend, Document, Layer, LayerProps, Mask};

use crate::history::{Cap, Change, History, Snapshot, Step};
use crate::mask;
use crate::mirror::{Flip, Links, Mirror, Twin};
use crate::rect::Rect;
use crate::selection::{self, Selection};
use crate::transform::Pose;
use crate::warp::Bend;

/// An import lands this large, at most, on each side of the canvas.
const PLACED: f32 = 0.65;

/// How far each import cascades, down and right, from one still where it
/// landed, so every one stays grabbable (`core/app-feel.md` §3.2).
const CASCADE: i32 = 36;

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
    /// The view, on white, twice: each redraw paints the one not shown last
    /// and shows it. Slint holds the image it shows, so painting that one
    /// would copy the whole view first; by the time a view comes round again,
    /// its image has been let go.
    views: [SharedPixelBuffer<Rgb8Pixel>; 2],
    /// The view shown last.
    shown: usize,
    /// How far behind `flat` each view is, on the canvas.
    behind: [Rect; 2],
    /// What's changed since the view was last drawn, on the canvas.
    dirty: Rect,
    /// The flatten of every layer under the current one, the canvas's size,
    /// while a gesture runs: it changes only the current layer, so a redraw
    /// copies this in and composites from the current layer up. Allocated at
    /// the first gesture and reused for every later one.
    below: RgbaImage,
    /// The layer `below` lies under, while it's kept.
    below_of: Option<usize>,
    /// Each layer's pixels as an image of their own, by index, made when the
    /// layer first hangs off the canvas and again after its pixels change:
    /// what shows of it past the edge, under the crop matte.
    loose: Vec<Option<Image>>,
    /// Where the last import landed, for the next one to cascade from.
    landed: Option<Landing>,
    /// The layer a stroke grew to cover the canvas, until it's trimmed.
    grown: Option<Grown>,
    /// Each layer's kept warp or kept pose, by index, from its first warp
    /// (or turn or distort) until something else changes its pixels
    /// (`repixeled`). In memory only, never saved.
    kept: Vec<Option<Kept>>,
    /// Undo, when the app turned it on (`Canvas::with_undo`); `None` keeps
    /// nothing and costs nothing.
    history: Option<History>,
    /// The current layer as the gesture under way found it, while undo is on.
    pending: Option<Snapshot>,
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
            views: [SharedPixelBuffer::new(width, height), SharedPixelBuffer::new(width, height)],
            shown: 0,
            behind: [Rect::sized(0, 0, 0, 0); 2],
            dirty: Rect::sized(0, 0, width, height),
            below: RgbaImage::new(0, 0),
            below_of: None,
            loose: Vec::new(),
            landed: None,
            grown: None,
            kept: Vec::new(),
            history: None,
            pending: None,
            mask_target: None,
            viewing_mask: false,
            mirror: Mirror::default(),
            links: Links::default(),
            gesture: false,
            twin_props: Vec::new(),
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
    pub fn resize(&mut self, size: (u32, u32), anchor: Anchor) -> bool {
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

    /// The flatten and the two views made again at the document's size, if
    /// it changed, and all of it drawn again.
    fn reframe(&mut self) {
        let (width, height) = self.size();
        if self.flat.dimensions() != (width, height) {
            self.flat = RgbaImage::new(width, height);
            self.views = [SharedPixelBuffer::new(width, height), SharedPixelBuffer::new(width, height)];
            self.below = RgbaImage::new(0, 0);
        }
        let all = self.bounds();
        self.behind = [all; 2];
        self.dirty = all;
    }

    /// Works on layer `index`, if there is one.
    pub fn choose(&mut self, index: usize) {
        if index < self.doc.layers.len() {
            // Another layer's mask isn't the one being viewed.
            if self.current != Some(index) {
                self.view_mask(false);
            }
            self.current = Some(index);
            self.drop_below();
        }
    }

    /// Sets the current layer's blend mode, if it's a change.
    pub fn set_blend(&mut self, blend: Blend) {
        let (area, current) = (self.layer_rect(), self.current);
        if let Some(layer) = self.layer_mut().filter(|layer| layer.props.blend != blend) {
            let before = layer.props.clone();
            layer.props.blend = blend;
            let (after, size) = (layer.props.clone(), layer.pixels().dimensions());
            // During a gesture, its own step takes the change in.
            if let (Some(history), None, Some(index)) = (&mut self.history, &self.pending, current) {
                history.push(Step::Layer(Change::props(index, current, before, after, size)));
            }
            self.touch(area);
            self.unsaved = true;
            self.drop_below();
        }
    }

    /// Flattens the layers under the current one into `below`, for a gesture
    /// that's about to change only the current layer. It costs one flatten of
    /// those layers, once, at the press.
    pub fn hold_below(&mut self) {
        let Some(current) = self.current.filter(|&current| current < self.doc.layers.len()) else { return };
        let size = self.size();
        if self.below.dimensions() == size {
            self.below.fill(0);
        } else {
            self.below = RgbaImage::new(size.0, size.1);
        }
        // Only where those layers are: there the flatten splits into bands
        // that all have work, and everywhere else stays clear.
        let under = &self.doc.layers[..current];
        let covered = under.iter().fold(Rect::sized(0, 0, 0, 0), |covered, layer| {
            covered.union(Rect::sized(layer.props.x, layer.props.y, layer.pixels().width(), layer.pixels().height()))
        });
        zyme_format::composite_area(under, &mut self.below, area(covered, size));
        self.below_of = Some(current);
    }

    /// Stops using `below`: at the end of a gesture, or when the stack changes
    /// under it. Its buffer stays for the next gesture.
    pub fn drop_below(&mut self) {
        self.below_of = None;
    }

    /// What's been flattened so far: what the view shows, on the canvas.
    pub fn flat(&self) -> &RgbaImage {
        &self.flat
    }

    /// The layers under the current one are held flat for a gesture.
    pub fn holds_below(&self) -> bool {
        self.below_of.is_some()
    }

    pub fn layer(&self) -> Option<&Layer> {
        self.current.and_then(|index| self.doc.layers.get(index))
    }

    pub fn layer_mut(&mut self) -> Option<&mut Layer> {
        self.current.and_then(|index| self.doc.layers.get_mut(index))
    }

    /// Where the current layer covers the canvas.
    pub fn layer_rect(&self) -> Rect {
        self.layer().map_or(Rect::sized(0, 0, 0, 0), |layer| {
            Rect::sized(layer.props.x, layer.props.y, layer.pixels().width(), layer.pixels().height())
        })
    }

    /// Marks `area`, on the canvas, to be drawn again.
    pub fn touch(&mut self, area: Rect) {
        // The mask's view covers the canvas, so any change redraws it whole.
        let area = if self.viewing_mask { Rect::sized(0, 0, self.doc.width, self.doc.height) } else { area };
        self.dirty = self.dirty.union(area);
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
    pub fn touch_layer(&mut self, area: Rect) {
        let origin = self.layer().map_or((0, 0), |layer| (layer.props.x, layer.props.y));
        self.touch(area.offset(origin.0, origin.1));
        if !area.is_empty() {
            self.repixeled();
        }
    }

    /// The current layer's pixels changed: what hangs off the canvas is made
    /// again the next time it's shown, and its kept warp ends: the warp is
    /// now simply its pixels, and the next one starts a fresh lattice. (A
    /// warp drag takes the bend out for itself and keeps it again after.)
    pub fn repixeled(&mut self) {
        if let Some(loose) = self.current.and_then(|index| self.loose.get_mut(index)) {
            *loose = None;
        }
        self.unbend();
    }

    /// The current layer's kept warp, if it has one.
    pub fn bend(&self) -> Option<&Bend> {
        match self.current.and_then(|index| self.kept.get(index)) {
            Some(Some(Kept::Bend(bend))) => Some(bend),
            _ => None,
        }
    }

    /// Takes the current layer's kept warp out, for a drag to go on with.
    pub fn take_bend(&mut self) -> Option<Bend> {
        let slot = self.current.and_then(|index| self.kept.get_mut(index))?;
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
    pub fn keep_bend(&mut self, bend: Bend) {
        if !bend.is_flat() {
            self.keep(Kept::Bend(bend));
        }
    }

    /// The current layer's kept pose ([90], `transform`), if it has one.
    pub fn pose(&self) -> Option<&Pose> {
        match self.current.and_then(|index| self.kept.get(index)) {
            Some(Some(Kept::Pose(pose))) => Some(pose),
            _ => None,
        }
    }

    /// Takes the current layer's kept pose out, for a turn or a distort to
    /// go on from.
    pub fn take_pose(&mut self) -> Option<Pose> {
        let slot = self.current.and_then(|index| self.kept.get_mut(index))?;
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
    pub fn keep_pose(&mut self, pose: Pose) {
        if !pose.is_plain() {
            self.keep(Kept::Pose(pose));
        }
    }

    fn keep(&mut self, kept: Kept) {
        let Some(index) = self.current else { return };
        if self.kept.len() <= index {
            self.kept.resize_with(index + 1, || None);
        }
        self.kept[index] = Some(kept);
    }

    /// Ends the current layer's kept warp, or its kept pose: its pixels
    /// are now simply its pixels.
    pub fn unbend(&mut self) {
        if let Some(slot) = self.current.and_then(|index| self.kept.get_mut(index)) {
            *slot = None;
        }
    }

    /// Turns undo on, keeping as much as `cap`, or off (`None`); either way
    /// the history so far is forgotten.
    pub fn set_undo(&mut self, cap: Option<Cap>) {
        self.history = cap.map(History::new);
        self.pending = None;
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
    pub fn history_bytes(&self) -> usize {
        self.history.as_ref().map_or(0, History::bytes)
    }

    /// A gesture starts on the current layer: with undo on, it's taken as
    /// it is, for the release to compare with (`end_step`). Held for the
    /// gesture only.
    pub(crate) fn begin_step(&mut self) {
        self.gesture = true;
        if self.history.is_none() {
            return;
        }
        let twins = self.active_twins();
        self.twin_props = twins
            .into_iter()
            .filter_map(|(index, _)| Some((index, self.doc.layers.get(index)?.props.clone())))
            .collect();
        self.pending = self.current.and_then(|index| {
            let layer = self.doc.layers.get(index)?;
            Some(Snapshot {
                index,
                current: self.current,
                props: layer.props.clone(),
                pixels: layer.pixels().clone(),
                mask: layer.mask.clone(),
            })
        });
    }

    /// The gesture ends: whatever it changed in its layer, if anything, is
    /// one step.
    /// With Mirror on, the current layer's twins become it, flipped, and
    /// the whole of it is one step.
    pub(crate) fn end_step(&mut self) {
        let mirrored = std::mem::take(&mut self.gesture);
        let mut steps: Vec<Step> = self.take_step().into_iter().collect();
        if mirrored {
            steps.extend(self.mirror_twins());
        }
        if let Some(history) = &mut self.history {
            match steps.len() {
                0 => {}
                1 => history.push(steps.remove(0)),
                _ => history.push(Step::Many(steps)),
            }
        }
    }

    /// The gesture under way is dropped without a step: it changed nothing.
    fn cancel_step(&mut self) {
        self.pending = None;
        self.gesture = false;
        self.twin_props.clear();
    }

    /// The gesture ends, and what it changed in its layer is a step, given
    /// back rather than recorded, for a step made of several (`Step::Many`).
    /// Its twins aren't mirrored: a cut or a copy to a new layer.
    fn take_step(&mut self) -> Option<Step> {
        self.gesture = false;
        let snapshot = self.pending.take()?;
        let layer = self.doc.layers.get(snapshot.index)?;
        Change::between(snapshot, layer, self.current).map(Step::Layer)
    }

    /// Delete through `selection`: the current layer's pixels lose their
    /// alpha as far as they're selected (`selection::clear`). One undo
    /// step. Nothing happens during a gesture, with no layer, or where the
    /// selection doesn't reach anything of it. True if it changed.
    pub fn delete_selected(&mut self, selection: &Selection) -> bool {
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
    pub fn lift_selected(&mut self, selection: &Selection, cut: bool) -> bool {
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
    pub fn cut_masked(&mut self, selection: &Selection) -> bool {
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
        self.mask_target.is_some_and(|target| Some(target) == self.current)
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
        let Some(layer) = self.layer_mut() else { return };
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
    pub fn add_mask(&mut self, selection: Option<&Selection>, hides: bool) -> bool {
        self.change_layer(|layer| {
            layer.mask.is_none() && {
                let mut made = mask::made(layer.pixels().dimensions(), (layer.props.x, layer.props.y), selection);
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
    pub fn mask_from_selection(&mut self, selection: &Selection) -> bool {
        self.change_layer(|layer| {
            let made = mask::made(layer.pixels().dimensions(), (layer.props.x, layer.props.y), Some(selection));
            let same = layer.mask.as_ref().is_some_and(|mask| mask.same(&made));
            layer.mask = Some(made);
            !same
        })
    }

    /// Apply mask: the current layer's enabled mask is baked into its
    /// alpha, and it's gone (a disabled one just goes). One undo step.
    pub fn apply_mask(&mut self) -> bool {
        self.change_layer(Layer::apply_mask)
    }

    /// Delete mask: the current layer's mask goes, its pixels untouched.
    /// One undo step.
    pub fn delete_mask(&mut self) -> bool {
        self.change_layer(|layer| layer.mask.take().is_some())
    }

    /// Disable or enable the current layer's mask (Shift + click on its
    /// thumbnail). One undo step.
    pub fn toggle_mask(&mut self) -> bool {
        self.change_layer(|layer| {
            layer.mask.as_mut().is_some_and(|mask| {
                mask.enabled = !mask.enabled;
                true
            })
        })
    }

    /// Invert mask: what the current layer's mask hid shows, and what
    /// showed is hidden. One undo step.
    pub fn invert_mask(&mut self) -> bool {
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
    pub fn flip(&mut self, flip: Flip) -> bool {
        if flip.is_none() || self.gesture {
            return false;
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

    /// Layer `index`'s link, if it's one of a group of twins (`mirror`),
    /// whether Mirror is on or not.
    pub fn twin(&self, index: usize) -> Option<Twin> {
        self.links.get(index)
    }

    /// The current layer's twins, with the flip that takes it to each,
    /// while Mirror is on; none while it's off.
    pub fn active_twins(&self) -> Vec<(usize, Flip)> {
        match self.current.filter(|_| self.mirror.on) {
            Some(current) => self.links.of(current, self.doc.layers.len()),
            None => Vec::new(),
        }
    }

    /// Switches Mirror on or off: not during a gesture. True if it changed.
    pub fn set_mirror_on(&mut self, on: bool) -> bool {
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
    pub fn mirror_duplicate(&mut self) -> bool {
        let (Some(index), None, false) = (self.current, &self.pending, self.gesture) else { return false };
        if index >= self.doc.layers.len() || self.links.get(index).is_some() {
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

    /// A move under way: the current layer's twins follow it live, placed
    /// across the centre (their pixels don't change, so it's cheap). One
    /// under the current layer is in the flatten held below it, which is
    /// then let go.
    pub(crate) fn follow_twins(&mut self) {
        let (Some(current), true) = (self.current, self.gesture) else { return };
        let (rect, canvas) = (self.layer_rect(), self.size());
        for (index, flip) in self.active_twins() {
            let old = self.rect_of(index);
            let Some(twin) = self.doc.layers.get_mut(index) else { continue };
            let at = flip.place(rect, canvas);
            if (twin.props.x, twin.props.y) == at {
                continue;
            }
            (twin.props.x, twin.props.y) = at;
            if index < current {
                self.drop_below();
            }
            self.touch(old.union(self.rect_of(index)));
        }
    }

    /// The gesture on the current layer ends: each of its twins becomes
    /// it, flipped (`Flip::onto`), and, with undo on, what that changed in
    /// each is a step of its own, to go with the gesture's.
    fn mirror_twins(&mut self) -> Vec<Step> {
        let props = std::mem::take(&mut self.twin_props);
        let Some(current) = self.current.filter(|&current| current < self.doc.layers.len()) else {
            return Vec::new();
        };
        let canvas = self.size();
        let mut steps = Vec::new();
        for (index, flip) in self.active_twins() {
            let old = self.rect_of(index);
            let (layer, twin) = match index.cmp(&current) {
                std::cmp::Ordering::Less => {
                    let (under, over) = self.doc.layers.split_at_mut(current);
                    (&over[0], &mut under[index])
                }
                std::cmp::Ordering::Greater => {
                    let (under, over) = self.doc.layers.split_at_mut(index);
                    (&under[current], &mut over[0])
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

    /// Puts `layer` in at `index` and works on it, recording nothing.
    fn insert(&mut self, index: usize, layer: Layer) {
        self.doc.layers.insert(index, layer);
        if index <= self.loose.len() {
            self.loose.insert(index, None);
        }
        if index <= self.kept.len() {
            self.kept.insert(index, None);
        }
        self.links.inserted(index);
        // The cascade's slot is the top layer's, which may have moved up.
        self.landed = None;
        self.current = Some(index);
        self.drop_below();
        self.touch(self.rect_of(index));
    }

    /// Moves layer `from` to `to` in the stack (indexes bottom first; `to`
    /// is where it ends up), Photoshop's drag in the Layers panel and its
    /// Arrange keys ([101]). It keeps its mask and its twins' link, and it's
    /// the current layer after. One undo step, which keeps only the two
    /// indexes and the layer current before. Nothing happens during a
    /// gesture, for an index past the stack, or for no move. True if it
    /// moved.
    pub fn move_layer(&mut self, from: usize, to: usize) -> bool {
        let count = self.doc.layers.len();
        if self.gesture || self.pending.is_some() || from >= count || to >= count || from == to {
            return false;
        }
        let current = self.current;
        self.reorder(from, to);
        self.choose(to);
        if let Some(history) = &mut self.history {
            history.push(Step::Moved { from, to, current });
        }
        self.unsaved = true;
        true
    }

    /// Moves the current layer up or down the stack, or to its top or its
    /// bottom (`move_layer`). False with no layer, or one already there.
    pub fn arrange(&mut self, arrange: Arrange) -> bool {
        let (Some(index), count) = (self.current, self.doc.layers.len()) else { return false };
        let to = match arrange {
            Arrange::Up => (index + 1).min(count.saturating_sub(1)),
            Arrange::Down => index.saturating_sub(1),
            Arrange::Top => count.saturating_sub(1),
            Arrange::Bottom => 0,
        };
        self.move_layer(index, to)
    }

    /// Layer `from` taken out and put back in at `to`, and everything kept
    /// by index (the current layer, the targeted mask, the caches, the
    /// twins' links, a grown layer) following the layers, recording
    /// nothing. The layers between the two indexes change places, so where
    /// any of them covers is drawn again.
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
        if let Some(grown) = &mut self.grown {
            grown.index = follow(grown.index);
        }
        // The cascade's slot is the top layer's, which may have changed.
        self.landed = None;
        self.drop_below();
        self.touch(area);
    }

    /// The whole document was replaced, and `before` is what it was, with
    /// `current` its current layer then: one step, for a change no layer's
    /// step can hold. It's the one step that keeps a whole document (Canvas
    /// size needs less: `resize`).
    pub fn record_whole(&mut self, before: Document, current: Option<usize>) {
        if let (Some(history), None) = (&mut self.history, &self.pending) {
            history.push(Step::Whole { doc: Box::new(before), current });
        }
    }

    /// Undoes the last step, if there is one and no gesture is under way.
    /// True when the piece changed.
    pub fn undo(&mut self) -> bool {
        self.step(false)
    }

    /// Redoes the last step undone, as `undo`.
    pub fn redo(&mut self) -> bool {
        self.step(true)
    }

    fn step(&mut self, forward: bool) -> bool {
        if self.pending.is_some() {
            return false;
        }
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
                self.doc.layers.insert(index, layer);
                if index <= self.loose.len() {
                    self.loose.insert(index, None);
                }
                if index <= self.kept.len() {
                    self.kept.insert(index, None);
                }
                self.links.inserted(index);
                self.current = Some(index);
                self.touch(self.rect_of(index));
                Step::Added { index, current, layer: None }
            }
            Step::Added { index, current, layer: None } if !forward && index < self.doc.layers.len() => {
                let area = self.rect_of(index);
                let layer = self.doc.layers.remove(index);
                if index < self.loose.len() {
                    self.loose.remove(index);
                }
                if index < self.kept.len() {
                    self.kept.remove(index);
                }
                // A layer gone breaks its link.
                self.links.removed(index);
                let count = self.doc.layers.len();
                self.current = current.filter(|&current| current < count);
                self.touch(area);
                Step::Added { index, current, layer: Some(layer) }
            }
            Step::Added { .. } => return None,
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
                self.loose.clear();
                self.kept.clear();
                self.links.clear();
                self.landed = None;
                // The other document may be another size.
                self.reframe();
                Step::Whole { doc, current }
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

    /// Where layer `index` covers the canvas; empty if there's no such layer.
    fn rect_of(&self, index: usize) -> Rect {
        self.doc.layers.get(index).map_or(Rect::sized(0, 0, 0, 0), |layer| {
            Rect::sized(layer.props.x, layer.props.y, layer.pixels().width(), layer.pixels().height())
        })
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
    pub fn grow_to_canvas(&mut self) -> bool {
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
        layer.set_pixels(grown);
        recorner(layer, (to.x0, to.y0));
        self.grown = Some(Grown { index, at });
        self.repixeled();
        true
    }

    /// Trims a layer `grow_to_canvas` grew back to what it covered before and
    /// whatever the stroke left past that, so it doesn't stay the canvas's
    /// size. A part that hung off the canvas before stays. Only transparent
    /// pixels go, so the flatten doesn't change.
    pub fn trim(&mut self) {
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
    pub fn repixeled_as(&mut self, shown: &RgbaImage) {
        let Some(current) = self.current else { return };
        if self.loose.len() < self.doc.layers.len() {
            self.loose.resize(self.doc.layers.len(), None);
        }
        let image =
            Image::from_rgba8(SharedPixelBuffer::clone_from_slice(shown.as_raw(), shown.width(), shown.height()));
        if let Some(loose) = self.loose.get_mut(current) {
            *loose = Some(image);
        }
    }

    /// The visible layers that hang off the canvas, bottom first. Off the
    /// canvas they're shown as they are, at their opacity, without their
    /// blend modes: there's no paper there to blend with, and the matte
    /// dims them anyway. A layer inside the canvas costs nothing here.
    pub fn overhang(&mut self) -> Vec<Overhang> {
        self.loose.resize(self.doc.layers.len(), None);
        let canvas = self.bounds();
        self.doc
            .layers
            .iter()
            .zip(&mut self.loose)
            .filter(|(layer, _)| layer.props.visible && layer.props.opacity > 0.0)
            .filter_map(|(layer, loose)| {
                let at = Rect::sized(layer.props.x, layer.props.y, layer.pixels().width(), layer.pixels().height());
                if at.is_empty() || canvas.union(at) == canvas {
                    return None;
                }
                let image = loose.get_or_insert_with(|| {
                    // As it shows: through its mask.
                    let pixels = layer.masked();
                    Image::from_rgba8(SharedPixelBuffer::clone_from_slice(
                        pixels.as_raw(),
                        pixels.width(),
                        pixels.height(),
                    ))
                });
                Some(Overhang { image: image.clone(), at, opacity: layer.props.opacity })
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
        self.drop_below();
        self.touch(self.layer_rect());
        self.unsaved = true;
    }

    /// The view, if anything has changed since it was last drawn.
    pub fn redraw(&mut self) -> Option<Image> {
        let changed = self.dirty.clip(self.doc.width, self.doc.height);
        self.dirty = Rect::sized(0, 0, 0, 0);
        if changed.is_empty() {
            return None;
        }
        self.flatten(changed);
        let next = 1 - self.shown;
        self.behind = self.behind.map(|behind| behind.union(changed));
        self.paint_view(next, self.behind[next]);
        self.behind[next] = Rect::sized(0, 0, 0, 0);
        self.shown = next;
        Some(Image::from_rgb8(self.views[next].clone()))
    }

    /// Flattens `changed` (inside the canvas) into `flat`: from `below` and
    /// the current layer up while a gesture holds it, else every layer.
    fn flatten(&mut self, changed: Rect) {
        if self.viewing_mask() {
            self.flatten_mask(changed);
            return;
        }
        let changed = area(changed, self.size());
        match self.below_of.filter(|&below_of| Some(below_of) == self.current) {
            Some(current) => {
                let (x0, x1) = (changed.x as usize, (changed.x + changed.width) as usize);
                let (stride, span) = (self.doc.width as usize * 4, x0 * 4..x1 * 4);
                let rows = self.flat.chunks_exact_mut(stride).zip(self.below.chunks_exact(stride));
                for (onto, from) in rows.skip(changed.y as usize).take(changed.height as usize) {
                    onto[span.clone()].copy_from_slice(&from[span.clone()]);
                }
                zyme_format::composite_area(&self.doc.layers[current..], &mut self.flat, changed);
            }
            None => zyme_format::flatten_area(&self.doc, &mut self.flat, changed),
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

    /// Lays `changed` (inside the canvas) of `flat` onto white, into view
    /// `which`.
    /// Rows don't depend on each other, so a large area is laid down in bands
    /// on threads of their own, as a flatten is.
    fn paint_view(&mut self, which: usize, changed: Rect) {
        let (width, columns) = (self.doc.width as usize, changed.x0 as usize..changed.x1 as usize);
        let (y0, y1) = (changed.y0 as usize, changed.y1 as usize);
        let view = &mut self.views[which].make_mut_slice()[y0 * width..y1 * width];
        let flat = &self.flat.as_raw()[y0 * width * 4..y1 * width * 4];
        let paint = |(view, flat): (&mut [Rgb8Pixel], &[u8])| {
            for (view, flat) in view.chunks_exact_mut(width).zip(flat.chunks_exact(width * 4)) {
                let pixels = flat[columns.start * 4..columns.end * 4].as_chunks::<4>().0;
                for (out, pixel) in view[columns.clone()].iter_mut().zip(pixels) {
                    let alpha = u32::from(pixel[3]);
                    let over_white = |c: u8| ((u32::from(c) * alpha + 255 * (255 - alpha) + 127) / 255) as u8;
                    *out = Rgb8Pixel::new(over_white(pixel[0]), over_white(pixel[1]), over_white(pixel[2]));
                }
            }
        };
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(PAINT_THREADS));
        let rows = (y1 - y0).div_ceil(threads).max(PAINT_PIXELS.div_ceil(columns.len().max(1)));
        let bands = view.chunks_mut(rows * width).zip(flat.chunks(rows * width * 4));
        if y1 - y0 <= rows {
            bands.for_each(paint);
        } else {
            std::thread::scope(|scope| {
                for band in bands {
                    scope.spawn(move || paint(band));
                }
            });
        }
    }

    /// Saves in place, where it was saved before (`to` is `None`), or as a
    /// whole new `.zyme` at `to`, replacing what's there safely; the piece
    /// then belongs to `to`, so later saves go there. `.zyme` is added to a
    /// name without it. A piece saved somewhere new after being saved
    /// elsewhere records where it came from as its `derived_from`, as the
    /// brush designer does for a brush saved under a new name.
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

/// The most threads laying the view onto white splits into.
const PAINT_THREADS: usize = 8;

/// The fewest pixels a band of that gets, so a thread is worth starting.
const PAINT_PIXELS: usize = 64 * 1024;

/// `rect`, clipped to a canvas `size`, as zyme-format's `Area`; empty if
/// it's off the canvas.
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

    /// Whichever of the two views a redraw shows, it's the whole flatten on
    /// white, however the changes fell between them.
    #[test]
    fn each_view_shows_the_whole_flatten() {
        let mut piece = Piece::new(1600, 2000);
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
            let shown = piece.redraw().and_then(|image| image.to_rgb8()).expect("a frame");
            let flat = zyme_format::flatten(&piece.doc);
            let white = |c: u8, a: u8| ((u32::from(c) * u32::from(a) + 255 * (255 - u32::from(a)) + 127) / 255) as u8;
            let expected: Vec<Rgb8Pixel> = flat
                .pixels()
                .map(|p| Rgb8Pixel::new(white(p[0], p[3]), white(p[1], p[3]), white(p[2], p[3])))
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
                let changed = Rect::sized(279, 584, 1042, 832);
                let start = std::time::Instant::now();
                for _ in 0..runs {
                    piece.paint_view(0, changed);
                }
                eprintln!("  onto white {:.2} ms", ms(start));
            }
        }
    }
}
