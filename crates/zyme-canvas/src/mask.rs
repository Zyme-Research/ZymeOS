//! Layer masks ([85]) as the canvas works them. The mask itself is
//! `zyme_format::Mask` (greyscale, white shows, its own bounds and a value
//! outside them, relative to the layer's corner), saved in `.zyme` and
//! multiplied into the layer's alpha by every flatten.
//!
//! The canvas keeps no second kind of mask: whenever it paints, resizes or
//! warps one, it first makes it cover exactly the layer's pixels
//! (`Mask::covering`, which hides the same), so it lines up with them
//! pixel for pixel. Outside the layer's pixels a mask hides nothing that
//! shows.
//!
//! Every brush paints a mask through a stand-in: the mask as opaque grey
//! pixels (`proxy`), which Blur softens, Smudge smears and Noise grains
//! just as they do a picture's colour, which Erase takes towards black
//! (hides), and onto which the mask Brush lays its foreground grey
//! (`Greys`, [153]: black hides, white shows; `Effect::Flat`). Resize and
//! warp carry it the same way, through the same resample and mesh as the
//! pixels. What the stand-in becomes is read back as the mask
//! (`read_back`).

use image::{GrayImage, Luma, Rgba, RgbaImage};
use zyme_format::Mask;

use crate::rect::Rect;
use crate::selection::Selection;

/// The commands on the current layer's mask (`Canvas::mask_op`), each one
/// undo step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskOp {
    /// A mask of the selection, or all white with none, if it has none.
    Add,
    /// A mask of the selection, replacing the one it has.
    FromSelection,
    /// Baked into the layer's alpha, and gone.
    Apply,
    /// Gone, the pixels untouched.
    Delete,
    /// Disabled, or enabled again.
    Toggle,
    /// Black for white.
    Invert,
    /// A mask hiding the selection, or all black with none, if it has
    /// none (Photoshop's Alt + click on Add mask, [96]).
    AddHidden,
}

/// Black on a mask: hidden.
pub(crate) const CONCEAL: Rgba<u8> = Rgba([0, 0, 0, 255]);

/// The mask Brush's two greys ([153]), as Photoshop's foreground and
/// background colours: it paints `fore`; an app's X swaps them and D
/// resets them to black over white (`DEFAULT`). 0 hides, 255 shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Greys {
    pub fore: u8,
    pub back: u8,
}

impl Greys {
    /// Black to paint, white behind: what Z's Shift + D resets to.
    pub const DEFAULT: Greys = Greys { fore: 0, back: 255 };

    /// `fore` to paint with its opposite behind it: white over black,
    /// black over white.
    pub fn with_fore(fore: u8) -> Greys {
        Greys { fore, back: 255 - fore }
    }

    /// The two the other way round: X.
    pub fn swapped(self) -> Greys {
        Greys { fore: self.back, back: self.fore }
    }

    /// The foreground as the stand-in's opaque grey.
    pub(crate) fn paint(self) -> Rgba<u8> {
        Rgba([self.fore, self.fore, self.fore, 255])
    }
}

impl Default for Greys {
    fn default() -> Greys {
        Greys::DEFAULT
    }
}

/// The mask as opaque grey pixels, for a brush, a resample or a warp.
pub(crate) fn proxy(mask: &GrayImage) -> RgbaImage {
    RgbaImage::from_fn(mask.width(), mask.height(), |x, y| {
        let value = mask.get_pixel(x, y)[0];
        Rgba([value, value, value, 255])
    })
}

/// A stand-in back as a mask: its grey. Where it went transparent (past
/// a warped layer's edge) its colour is gone, and the mask is black there,
/// where the layer has nothing to show anyway.
pub(crate) fn read_back(proxy: &RgbaImage) -> GrayImage {
    GrayImage::from_fn(proxy.width(), proxy.height(), |x, y| Luma([proxy.get_pixel(x, y)[0]]))
}

/// Copies `area` (in both images' pixels, the same size) of a stand-in
/// into the mask.
pub(crate) fn copy_back(proxy: &RgbaImage, mask: &mut GrayImage, area: Rect) {
    let area = area.clip(mask.width(), mask.height());
    for y in area.y0..area.y1 {
        for x in area.x0..area.x1 {
            mask.put_pixel(x as u32, y as u32, Luma([proxy.get_pixel(x as u32, y as u32)[0]]));
        }
    }
}

/// A mask for a layer whose pixels are `size` big with their corner at
/// `at` on the canvas: what `selection` selects there, or with none, all
/// white. Off the canvas nothing is selected, so a mask from a selection
/// hides everything outside its bounds.
pub(crate) fn made(size: (u32, u32), at: (i32, i32), selection: Option<&Selection>) -> Mask {
    match selection {
        Some(selection) => {
            let pixels =
                GrayImage::from_fn(size.0, size.1, |x, y| Luma([selection.at(at.0 + x as i32, at.1 + y as i32)]));
            Mask::new(0, 0, pixels, 0)
        }
        None => Mask::new(0, 0, GrayImage::from_pixel(size.0, size.1, Luma([255])), 255),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proxy_reads_back_as_the_mask() {
        let mask = GrayImage::from_fn(5, 4, |x, y| Luma([(x * 40 + y * 9) as u8]));
        assert_eq!(read_back(&proxy(&mask)), mask);
        let mut copy = GrayImage::new(5, 4);
        copy_back(&proxy(&mask), &mut copy, Rect::sized(1, 1, 2, 9));
        assert_eq!(copy.get_pixel(2, 3)[0], mask.get_pixel(2, 3)[0]);
        assert_eq!(copy.get_pixel(0, 0)[0], 0);
    }

    #[test]
    fn a_mask_is_made_from_the_selection_or_all_white() {
        let mut selected = GrayImage::new(10, 10);
        selected.put_pixel(4, 5, Luma([200]));
        let selection = Selection::new(selected).expect("a selection");
        let mask = made((3, 3), (3, 4), Some(&selection));
        assert_eq!((mask.at(1, 1), mask.at(0, 0), mask.default), (200, 0, 0));
        let white = made((3, 3), (-50, 0), None);
        assert_eq!((white.at(2, 2), white.default), (255, 255));
    }
}
