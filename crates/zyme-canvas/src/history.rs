//! Undo, as a switch (`apps/z.md` §2): the canvas records each gesture that
//! changes the piece (a stroke, a warp drag, a resize, a move, an import, a
//! blend change) as one step, and can undo and redo them. An app turns it on
//! when it builds its canvas (`Canvas::with_undo`); off, `Piece` holds no
//! history at all, records nothing and spends no memory on it (Promise).
//!
//! A step keeps only what it changed: a layer's props, and the rectangle of
//! its pixels that differs, before and after (`Change`); an import keeps the
//! layer it added only once it's undone, taken out of the document
//! (`Step::Added`). Canvas size (`Step::Canvas`) keeps only the two sizes
//! and how far the layers moved. A cut to a new layer is both its layer's
//! change and the layer added, as one step (`Step::Many`). The one
//! exception is `Step::Whole`, for a change to the whole document, which
//! keeps the other document.
//!
//! A step is found by comparing, not by each tool reporting what it touched:
//! a gesture's press takes the current layer as it is (`Snapshot`), and its
//! release compares the layer then with it. So a stroke that grows the layer
//! to the canvas and trims it back, a warp that moves its corner, a resize,
//! and a move all record the same way, and exactly: undo then redo is the
//! layer byte for byte, its bounds and its overhang included.
//!
//! The history is bounded by a `Cap` on both its steps and its bytes; the
//! oldest go first. Undo never touches a budget: no app with budgets turns
//! it on.

use std::collections::VecDeque;

use image::RgbaImage;
use zyme_format::{Document, Layer, LayerProps};

use crate::rect::Rect;

/// How much history an app keeps: at most `steps` steps, in at most `bytes`
/// of pixels, undone and redoable together. The oldest step goes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cap {
    pub steps: usize,
    pub bytes: usize,
}

impl Cap {
    /// 100 steps in 256 MiB. A step is usually the patch a gesture touched:
    /// a brush stroke a few hundred pixels across is well under a megabyte,
    /// a warp or resize of a 1000 px layer about 8 MB (before and after).
    /// The worst, a stroke across the whole 1600 × 2000 canvas, is about
    /// 25 MB, so even then ten are kept; a working session's usual mix keeps
    /// all 100. Photoshop's default is 50 states; 256 MiB sits comfortably
    /// beside the piece itself on any machine Z runs on.
    pub const DEFAULT: Cap = Cap { steps: 100, bytes: 256 << 20 };
}

impl Default for Cap {
    fn default() -> Cap {
        Cap::DEFAULT
    }
}

/// A layer as a gesture's press found it, for its release to compare with.
/// Held for the gesture only, never in the history.
pub(crate) struct Snapshot {
    pub index: usize,
    pub current: Option<usize>,
    pub props: LayerProps,
    pub pixels: RgbaImage,
}

/// One side of a layer's change: its props, its pixels' size, and the
/// pixels it had in the changed rectangle (`at`, in its own pixels).
struct Side {
    props: LayerProps,
    size: (u32, u32),
    at: Rect,
    crop: RgbaImage,
}

/// What a step did to one layer, both ways. The two sides' pixels line up
/// through `shift`: the after side's pixel `q` is the before side's
/// `q + shift`. It's (0, 0) when the size didn't change (a move, a stroke
/// inside the layer), and otherwise where the layer's corner moved, so the
/// pixels a grown and trimmed layer kept line up where they are on the
/// canvas. Outside the two `at` rectangles, the sides' pixels are the same.
pub(crate) struct Change {
    pub index: usize,
    /// The current layer before and after.
    current: [Option<usize>; 2],
    before: Side,
    after: Side,
    shift: (i32, i32),
}

impl Change {
    /// What changed between `snapshot` and `now`, the same layer at the
    /// release; `None` if nothing did.
    pub fn between(snapshot: Snapshot, now: &Layer, current: Option<usize>) -> Option<Change> {
        let Snapshot { index, current: was, props, pixels: a } = snapshot;
        let b = now.pixels();
        let shift =
            if a.dimensions() == b.dimensions() { (0, 0) } else { (now.props.x - props.x, now.props.y - props.y) };
        let a_box = Rect::sized(0, 0, a.width(), a.height());
        let b_box = Rect::sized(shift.0, shift.1, b.width(), b.height());
        let changed = a_box.minus(b_box).union(b_box.minus(a_box)).union(differs(&a, b, shift, a_box.intersect(b_box)));
        if changed.is_empty() && props == now.props {
            return None;
        }
        let at = changed.intersect(a_box);
        let before = Side { size: a.dimensions(), crop: crop(&a, at), at, props };
        let at = changed.offset(-shift.0, -shift.1).intersect(Rect::sized(0, 0, b.width(), b.height()));
        let after = Side { size: b.dimensions(), crop: crop(b, at), at, props: now.props.clone() };
        Some(Change { index, current: [was, current], before, after, shift })
    }

    /// A change of props alone (a blend mode) to a layer `size` big.
    pub fn props(
        index: usize,
        current: Option<usize>,
        before: LayerProps,
        after: LayerProps,
        size: (u32, u32),
    ) -> Change {
        let side = |props| Side { props, size, at: Rect::sized(0, 0, 0, 0), crop: RgbaImage::new(0, 0) };
        Change { index, current: [current; 2], before: side(before), after: side(after), shift: (0, 0) }
    }

    /// Takes `layer` from one side to the other: back to before (`forward`
    /// false), or on to after. Its pixels change only where they differ.
    /// `Err` if `layer` isn't what the side it starts from left (something
    /// changed it outside the history), and then nothing changes. Ok(true)
    /// when its pixels changed.
    pub fn apply(&self, layer: &mut Layer, forward: bool) -> Result<bool, ()> {
        let (from, to, offset) = if forward {
            (&self.before, &self.after, (-self.shift.0, -self.shift.1))
        } else {
            (&self.after, &self.before, self.shift)
        };
        if layer.pixels().dimensions() != from.size {
            return Err(());
        }
        let repixeled = if from.size == to.size && offset == (0, 0) {
            if !to.at.is_empty() {
                paste(layer.pixels_mut(), &to.crop, to.at);
            }
            !to.at.is_empty()
        } else {
            let mut pixels = rebuild(layer.pixels(), to.size, offset);
            paste(&mut pixels, &to.crop, to.at);
            layer.set_pixels(pixels);
            true
        };
        layer.props = to.props.clone();
        Ok(repixeled)
    }

    /// The current layer on the side it's going to.
    pub fn current(&self, forward: bool) -> Option<usize> {
        self.current[usize::from(forward)]
    }

    fn bytes(&self) -> usize {
        self.before.crop.as_raw().len() + self.after.crop.as_raw().len()
    }
}

/// One undoable step.
pub(crate) enum Step {
    /// One layer's props and pixels.
    Layer(Change),
    /// A layer added at `index` (an import), `current` the layer worked on
    /// before. While the step is done the layer is in the document and the
    /// step holds nothing; undone, it holds the layer.
    Added { index: usize, current: Option<usize>, layer: Option<Layer> },
    /// The whole document replaced: the other one, and the layer current in
    /// it. Undo and redo swap it with the piece's.
    Whole { doc: Box<Document>, current: Option<usize> },
    /// Canvas size: the canvas went from `before` to `after`, every layer
    /// moved by `shift`. Its pixels don't change, so it keeps nothing but
    /// the numbers.
    Canvas { before: (u32, u32), after: (u32, u32), shift: (i32, i32) },
    /// Several steps as one, done in order and undone in reverse: a cut to
    /// a new layer is its layer's change and the layer it added.
    Many(Vec<Step>),
}

impl Step {
    fn bytes(&self) -> usize {
        match self {
            Step::Layer(change) => change.bytes(),
            Step::Added { layer, .. } => layer.as_ref().map_or(0, |layer| layer.pixels().as_raw().len()),
            Step::Whole { doc, .. } => doc.layers.iter().map(|layer| layer.pixels().as_raw().len()).sum(),
            Step::Canvas { .. } => 0,
            Step::Many(steps) => steps.iter().map(Step::bytes).sum(),
        }
    }
}

/// The steps done, oldest first, and the steps undone, the next to redo
/// last.
pub(crate) struct History {
    cap: Cap,
    done: VecDeque<Step>,
    undone: Vec<Step>,
}

impl History {
    pub fn new(cap: Cap) -> History {
        History { cap, done: VecDeque::new(), undone: Vec::new() }
    }

    pub fn cap(&self) -> Cap {
        self.cap
    }

    /// A new step: what was undone can't be redone any more, and the oldest
    /// steps go until the history is within its cap. A step too big for the
    /// cap on its own goes too, and with it everything before it: nothing
    /// older can be undone past a step that isn't kept.
    pub fn push(&mut self, step: Step) {
        self.undone.clear();
        self.done.push_back(step);
        while self.done.len() > self.cap.steps || self.bytes() > self.cap.bytes {
            self.done.pop_front();
        }
    }

    pub fn take_undo(&mut self) -> Option<Step> {
        self.done.pop_back()
    }

    pub fn take_redo(&mut self) -> Option<Step> {
        self.undone.pop()
    }

    /// `step` was undone: it's the next to redo.
    pub fn undone(&mut self, step: Step) {
        self.undone.push(step);
    }

    /// `step` was redone: it's the next to undo.
    pub fn redone(&mut self, step: Step) {
        self.done.push_back(step);
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// The pixels the history holds, undone steps included. An undone
    /// import's layer counts, though it's the document's own, moved here.
    pub fn bytes(&self) -> usize {
        self.done.iter().chain(&self.undone).map(Step::bytes).sum()
    }

    /// Forgets everything: the piece changed in a way no step can follow.
    pub fn clear(&mut self) {
        self.done.clear();
        self.undone.clear();
    }
}

/// The bounding box of the pixels that differ between `a` and `b` within
/// `overlap` (in `a`'s pixels; `b`'s pixel `q` lines up with `a`'s
/// `q + shift`). Rows are compared whole first, so an unchanged row costs a
/// `memcmp`.
fn differs(a: &RgbaImage, b: &RgbaImage, shift: (i32, i32), overlap: Rect) -> Rect {
    if overlap.is_empty() {
        return Rect::sized(0, 0, 0, 0);
    }
    let (aw, bw) = (a.width() as usize * 4, b.width() as usize * 4);
    let span = (overlap.x0 as usize * 4, overlap.x1 as usize * 4);
    let (sx, sy) = (shift.0 as isize * 4, shift.1 as isize);
    let mut found = Rect::sized(0, 0, 0, 0);
    for y in overlap.y0..overlap.y1 {
        let ar = &a.as_raw()[y as usize * aw..][span.0..span.1];
        let by = (y as isize - sy) as usize;
        let bx = (span.0 as isize - sx) as usize;
        let br = &b.as_raw()[by * bw..][bx..bx + (span.1 - span.0)];
        if ar == br {
            continue;
        }
        let (ap, bp) = (ar.as_chunks::<4>().0, br.as_chunks::<4>().0);
        let first = ap.iter().zip(bp).position(|(p, q)| p != q).unwrap_or(0);
        let last = ap.iter().zip(bp).rposition(|(p, q)| p != q).unwrap_or(first);
        found = found.union(Rect { x0: overlap.x0 + first as i32, y0: y, x1: overlap.x0 + last as i32 + 1, y1: y + 1 });
    }
    found
}

/// `rect` of `image`, which it lies inside; empty when `rect` is.
fn crop(image: &RgbaImage, rect: Rect) -> RgbaImage {
    if rect.is_empty() {
        return RgbaImage::new(0, 0);
    }
    let (width, height) = ((rect.x1 - rect.x0) as u32, (rect.y1 - rect.y0) as u32);
    let (stride, row) = (image.width() as usize * 4, width as usize * 4);
    let mut out = Vec::with_capacity(row * height as usize);
    for y in rect.y0..rect.y1 {
        let start = y as usize * stride + rect.x0 as usize * 4;
        out.extend_from_slice(&image.as_raw()[start..start + row]);
    }
    RgbaImage::from_raw(width, height, out).unwrap_or_default()
}

/// Lays `crop` into `image` at `at`, the rectangle it was cropped from.
fn paste(image: &mut RgbaImage, crop: &RgbaImage, at: Rect) {
    if at.is_empty() {
        return;
    }
    let (stride, row) = (image.width() as usize * 4, crop.width() as usize * 4);
    for (y, from) in (at.y0..).zip(crop.as_raw().chunks_exact(row)) {
        let start = y as usize * stride + at.x0 as usize * 4;
        (**image)[start..start + row].copy_from_slice(from);
    }
}

/// A new image `size` big, transparent, with `from`'s pixels where they
/// line up with it: its pixel `t` is `from`'s `t - offset`.
fn rebuild(from: &RgbaImage, size: (u32, u32), offset: (i32, i32)) -> RgbaImage {
    let mut out = RgbaImage::new(size.0, size.1);
    let target = Rect::sized(0, 0, size.0, size.1);
    let overlap = target.intersect(Rect::sized(offset.0, offset.1, from.width(), from.height()));
    if overlap.is_empty() {
        return out;
    }
    let (into, stride) = (size.0 as usize * 4, from.width() as usize * 4);
    let row = (overlap.x1 - overlap.x0) as usize * 4;
    for y in overlap.y0..overlap.y1 {
        let at = y as usize * into + overlap.x0 as usize * 4;
        let src = (y - offset.1) as usize * stride + (overlap.x0 - offset.0) as usize * 4;
        (*out)[at..at + row].copy_from_slice(&from.as_raw()[src..src + row]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noisy(width: u32, height: u32, seed: u64) -> RgbaImage {
        let mut rng = fastrand::Rng::with_seed(seed);
        RgbaImage::from_fn(width, height, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]))
    }

    fn layer(pixels: RgbaImage, x: i32, y: i32) -> Layer {
        let mut layer = Layer::new("l", pixels);
        (layer.props.x, layer.props.y) = (x, y);
        layer
    }

    fn snapshot(layer: &Layer) -> Snapshot {
        Snapshot { index: 0, current: Some(0), props: layer.props.clone(), pixels: layer.pixels().clone() }
    }

    /// Undo then redo of any change is the layer, byte for byte, both ways:
    /// a patch inside it, a grow and trim to new bounds, a move, a resize.
    #[test]
    fn a_change_goes_both_ways_exactly() {
        let a = layer(noisy(60, 40, 1), 10, 20);
        let mut patched = a.clone();
        for (x, y) in [(5, 5), (30, 12), (59, 39)] {
            patched.pixels_mut().put_pixel(x, y, image::Rgba([1, 2, 3, 4]));
        }
        // Grown left and down, the old pixels where they were on the canvas.
        let mut grown = layer(rebuild(a.pixels(), (75, 52), (15, 0)), -5, 20);
        grown.pixels_mut().put_pixel(2, 50, image::Rgba([9, 9, 9, 9]));
        let mut moved = a.clone();
        (moved.props.x, moved.props.y) = (-300, 900);
        let resized = layer(noisy(33, 70, 2), 0, 0);
        for b in [patched, grown, moved, resized] {
            let change = Change::between(snapshot(&a), &b, Some(0)).expect("a change");
            let mut now = b.clone();
            change.apply(&mut now, false).expect("undo");
            assert!(now.pixels() == a.pixels() && now.props == a.props, "undone");
            change.apply(&mut now, true).expect("redo");
            assert!(now.pixels() == b.pixels() && now.props == b.props, "redone");
        }
        assert!(Change::between(snapshot(&a), &a, Some(0)).is_none(), "nothing changed");
    }

    /// A step keeps only the rectangle that changed, not the layer.
    #[test]
    fn a_step_keeps_only_what_changed() {
        let a = layer(noisy(500, 500, 3), 0, 0);
        let mut b = a.clone();
        for x in 100..110 {
            b.pixels_mut().put_pixel(x, 200, image::Rgba([0, 0, 0, 0]));
        }
        let change = Change::between(snapshot(&a), &b, Some(0)).expect("a change");
        assert_eq!(change.bytes(), 2 * 10 * 4, "ten pixels, before and after");
        let mut moved = a.clone();
        moved.props.x = 40;
        assert_eq!(Change::between(snapshot(&a), &moved, Some(0)).map(|c| c.bytes()), Some(0), "a move is its props");
    }

    #[test]
    fn a_layer_not_as_the_step_left_it_is_refused() {
        let a = layer(noisy(20, 20, 4), 0, 0);
        let b = layer(noisy(25, 20, 5), 0, 0);
        let change = Change::between(snapshot(&a), &b, Some(0)).expect("a change");
        let mut other = a.clone();
        assert!(change.apply(&mut other, false).is_err());
        assert!(other.pixels() == a.pixels());
    }

    /// The oldest steps go first, to the cap on steps and on bytes; a step
    /// too big alone clears it all; a new step ends the redos.
    #[test]
    fn the_history_keeps_to_its_cap() {
        let step = |bytes: usize| {
            let size = (bytes / 4) as u32;
            let pixels = RgbaImage::new(size, 1);
            Step::Added { index: 0, current: None, layer: Some(Layer::new("l", pixels)) }
        };
        let mut history = History::new(Cap { steps: 3, bytes: 1000 });
        for _ in 0..5 {
            history.push(step(100));
        }
        assert_eq!((history.done.len(), history.bytes()), (3, 300));
        history.push(step(800));
        assert_eq!((history.done.len(), history.bytes()), (3, 1000), "to the byte");
        history.push(step(200));
        assert_eq!((history.done.len(), history.bytes()), (2, 1000), "the oldest go first");
        history.push(step(100));
        assert_eq!((history.done.len(), history.bytes()), (2, 300), "the big one went, oldest");
        history.push(step(2000));
        assert!(!history.can_undo() && history.bytes() == 0, "too big alone: nothing older can be undone");
        history.push(step(100));
        let undone = history.take_undo().expect("one");
        history.undone(undone);
        assert!(history.can_redo());
        history.push(step(100));
        assert!(!history.can_redo(), "a new step ends the redos");
    }

    #[test]
    fn minus_is_the_bounding_box_of_what_is_left() {
        let a = Rect { x0: 0, y0: 0, x1: 10, y1: 10 };
        assert!(a.minus(a).is_empty());
        assert!(a.minus(Rect { x0: -5, y0: -5, x1: 20, y1: 20 }).is_empty());
        assert_eq!(a.minus(Rect { x0: 4, y0: -5, x1: 20, y1: 20 }), Rect { x0: 0, y0: 0, x1: 4, y1: 10 });
        assert_eq!(a.minus(Rect { x0: 50, y0: 50, x1: 60, y1: 60 }), a);
        assert_eq!(a.minus(Rect { x0: 2, y0: 2, x1: 8, y1: 8 }), a, "a hole leaves the frame");
    }
}
