//! Mirror ([89]): linked twins across the canvas's centre. With Mirror on,
//! Mirror duplicate (`Piece::mirror_duplicate`) makes a flipped copy of the
//! current layer across the axis (three, for both axes) and links them; a
//! gesture on any of them (a move, a resize, a warp, a stroke, a mask
//! command) is then mirrored onto the others, and all of it is one undo
//! step. With Mirror off they're independent layers; the links are kept,
//! so turning it back on links them again.
//!
//! The twin is kept by flipping the result, not by mirroring the gesture:
//! when a gesture on a linked layer ends, each twin becomes that layer
//! flipped, pixels and mask, placed across the axis
//! (`Piece::mirror_twins`). Every tool, present and future, is mirrored
//! the same way, exactly, with no tool knowing about Mirror, and Smudge's
//! and Noise's chance can't make the twins drift. Only a move follows live
//! (its pixels don't change, so it's just a place); the rest land on the
//! twins at the release.
//!
//! Links are the session's: never saved, so twins save as ordinary layers.
//! A twin knows its group and how it's flipped (`Flip`); two twins are
//! mirrored by the flips that differ between them. Deleting a layer (an
//! import undone, say) breaks its link, and a group left with one layer
//! is no group. An app that never turns Mirror on (Promise) pays nothing.

use image::{GrayImage, RgbaImage, imageops};
use zyme_format::{Layer, Mask};

use crate::rect::Rect;

/// Where the mirror's axis runs, always through the canvas's centre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Axis {
    /// Up and down the middle: twins left and right.
    #[default]
    Vertical,
    /// Across the middle: twins above and below.
    Horizontal,
    /// Both: four-way twins.
    Both,
}

impl Axis {
    /// In the order of the control's buttons.
    pub const ALL: [Axis; 3] = [Axis::Vertical, Axis::Horizontal, Axis::Both];

    pub fn name(self) -> &'static str {
        match self {
            Axis::Vertical => "Vertical",
            Axis::Horizontal => "Horizontal",
            Axis::Both => "Both",
        }
    }

    /// The flips Mirror duplicate makes copies with, the original being
    /// `Flip::NONE`.
    pub(crate) fn flips(self) -> &'static [Flip] {
        const ACROSS: Flip = Flip { across: true, down: false };
        const DOWN: Flip = Flip { across: false, down: true };
        const BOTH: Flip = Flip { across: true, down: true };
        match self {
            Axis::Vertical => &[ACROSS],
            Axis::Horizontal => &[DOWN],
            Axis::Both => &[ACROSS, DOWN, BOTH],
        }
    }

    /// Whether the guide runs up and down the middle, and across it.
    pub(crate) fn lines(self) -> (bool, bool) {
        (self != Axis::Horizontal, self != Axis::Vertical)
    }
}

/// How a twin is flipped: left for right (across the vertical axis), top
/// for bottom (across the horizontal one), or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flip {
    pub across: bool,
    pub down: bool,
}

impl Flip {
    pub(crate) const NONE: Flip = Flip { across: false, down: false };

    /// What takes a layer flipped as `self` to one flipped as `other`:
    /// each flip undoes itself, so it's the ones that differ.
    pub(crate) fn to(self, other: Flip) -> Flip {
        Flip { across: self.across != other.across, down: self.down != other.down }
    }

    pub(crate) fn is_none(self) -> bool {
        self == Flip::NONE
    }

    /// `pixels` flipped.
    pub(crate) fn pixels(self, pixels: &RgbaImage) -> RgbaImage {
        match (self.across, self.down) {
            (false, false) => pixels.clone(),
            (true, false) => imageops::flip_horizontal(pixels),
            (false, true) => imageops::flip_vertical(pixels),
            (true, true) => imageops::rotate180(pixels),
        }
    }

    fn gray(self, pixels: &GrayImage) -> GrayImage {
        match (self.across, self.down) {
            (false, false) => pixels.clone(),
            (true, false) => imageops::flip_horizontal(pixels),
            (false, true) => imageops::flip_vertical(pixels),
            (true, true) => imageops::rotate180(pixels),
        }
    }

    /// A mask on a layer `size` big, flipped with it: its pixels and its
    /// bounds within the layer, its default and its switch as they were.
    pub(crate) fn mask(self, mask: &Mask, size: (u32, u32)) -> Mask {
        let (width, height) = mask.pixels().dimensions();
        let x = if self.across { size.0 as i32 - mask.x - width as i32 } else { mask.x };
        let y = if self.down { size.1 as i32 - mask.y - height as i32 } else { mask.y };
        let mut flipped = Mask::new(x, y, self.gray(mask.pixels()), mask.default);
        flipped.enabled = mask.enabled;
        flipped
    }

    /// Where a layer covering `rect` lands flipped across the centre of a
    /// canvas `canvas` big: its corner.
    pub(crate) fn place(self, rect: Rect, canvas: (u32, u32)) -> (i32, i32) {
        let x = if self.across { canvas.0 as i32 - rect.x1 } else { rect.x0 };
        let y = if self.down { canvas.1 as i32 - rect.y1 } else { rect.y0 };
        (x, y)
    }

    /// `twin` made `layer` flipped across the centre of a canvas `canvas`
    /// big: its pixels, its mask and its place. Its name, blend, opacity,
    /// visibility and lineage stay its own. True if anything changed.
    pub(crate) fn onto(self, layer: &Layer, canvas: (u32, u32), twin: &mut Layer) -> bool {
        let size = layer.pixels().dimensions();
        let rect = Rect::sized(layer.props.x, layer.props.y, size.0, size.1);
        let pixels = self.pixels(layer.pixels());
        let mask = layer.mask.as_ref().map(|mask| self.mask(mask, size));
        let at = self.place(rect, canvas);
        let mut changed = false;
        if twin.pixels() != &pixels {
            twin.set_pixels(pixels);
            changed = true;
        }
        let same_mask = match (&twin.mask, &mask) {
            (None, None) => true,
            (Some(a), Some(b)) => a.same(b),
            _ => false,
        };
        if !same_mask {
            twin.mask = mask;
            changed = true;
        }
        if (twin.props.x, twin.props.y) != at {
            (twin.props.x, twin.props.y) = at;
            changed = true;
        }
        changed
    }
}

/// A linked layer: which group of twins it's in, and how it's flipped
/// within it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Twin {
    pub group: u32,
    pub flip: Flip,
}

/// Mirror's switch and its axis. Off by default: an app turns it on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mirror {
    pub on: bool,
    pub axis: Axis,
}

/// Each layer's link, by index, kept in step with the layers as they're
/// added and removed; groups left with one layer are dropped.
#[derive(Default)]
pub(crate) struct Links {
    twins: Vec<Option<Twin>>,
    next: u32,
}

impl Links {
    pub(crate) fn get(&self, index: usize) -> Option<Twin> {
        self.twins.get(index).copied().flatten()
    }

    /// The other layers in `index`'s group, with the flip that takes
    /// `index` to each, of the `count` layers there are.
    pub(crate) fn of(&self, index: usize, count: usize) -> Vec<(usize, Flip)> {
        let Some(me) = self.get(index) else { return Vec::new() };
        self.twins
            .iter()
            .enumerate()
            .take(count)
            .filter_map(|(other, twin)| {
                twin.filter(|twin| other != index && twin.group == me.group).map(|twin| (other, me.flip.to(twin.flip)))
            })
            .collect()
    }

    /// A new group of `members` (index and flip).
    pub(crate) fn link(&mut self, members: &[(usize, Flip)]) {
        let group = self.next;
        self.next = self.next.wrapping_add(1);
        for &(index, flip) in members {
            if self.twins.len() <= index {
                self.twins.resize(index + 1, None);
            }
            self.twins[index] = Some(Twin { group, flip });
        }
    }

    /// A layer went in at `index`, unlinked.
    pub(crate) fn inserted(&mut self, index: usize) {
        if index <= self.twins.len() {
            self.twins.insert(index, None);
        }
    }

    /// The layer at `from` moved to `to` in the stack, its link with it.
    pub(crate) fn moved(&mut self, from: usize, to: usize) {
        crate::piece::move_slot(&mut self.twins, from, to);
    }

    /// The layer at `index` is gone, and its link with it.
    pub(crate) fn removed(&mut self, index: usize) {
        if index < self.twins.len() {
            self.twins.remove(index);
        }
        self.prune();
    }

    /// The layer at `index` keeps its place but leaves its group: its
    /// pixels are no longer its twins' (a merge, [103]).
    pub(crate) fn unlink(&mut self, index: usize) {
        if let Some(twin) = self.twins.get_mut(index) {
            *twin = None;
        }
        self.prune();
    }

    /// Every link is gone: the document was replaced.
    pub(crate) fn clear(&mut self) {
        self.twins.clear();
    }

    /// Unlinks any layer left alone in its group.
    fn prune(&mut self) {
        let groups: Vec<u32> = self.twins.iter().flatten().map(|twin| twin.group).collect();
        for twin in &mut self.twins {
            if twin.is_some_and(|twin| groups.iter().filter(|&&group| group == twin.group).count() < 2) {
                *twin = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flips_compose_and_place_across_the_centre() {
        let across = Flip { across: true, down: false };
        let down = Flip { across: false, down: true };
        assert_eq!(across.to(down), Flip { across: true, down: true });
        assert!(across.to(across).is_none());
        // A 10 × 4 layer at (5, 2) on a 100 × 50 canvas.
        let rect = Rect::sized(5, 2, 10, 4);
        assert_eq!(across.place(rect, (100, 50)), (85, 2));
        assert_eq!(down.place(rect, (100, 50)), (5, 44));
        assert_eq!(Flip::NONE.place(rect, (100, 50)), (5, 2));
    }

    #[test]
    fn a_mask_flips_with_its_layer() {
        let pixels = GrayImage::from_fn(3, 2, |x, y| image::Luma([(x * 10 + y) as u8]));
        let mask = Mask::new(1, 0, pixels, 7);
        let flipped = Flip { across: true, down: false }.mask(&mask, (10, 4));
        assert_eq!((flipped.x, flipped.y, flipped.default), (6, 0, 7));
        assert_eq!(flipped.pixels().get_pixel(0, 1)[0], 21);
        let back = Flip { across: true, down: false }.mask(&flipped, (10, 4));
        assert!(back.same(&mask));
    }

    #[test]
    fn links_follow_the_layers_and_break_when_one_goes() {
        let mut links = Links::default();
        links.link(&[(1, Flip::NONE), (2, Flip { across: true, down: false })]);
        assert_eq!(links.of(1, 3), vec![(2, Flip { across: true, down: false })]);
        links.inserted(0);
        assert_eq!(links.of(2, 4), vec![(3, Flip { across: true, down: false })]);
        links.removed(3);
        assert!(links.get(2).is_none(), "a group of one is no group");
    }
}
