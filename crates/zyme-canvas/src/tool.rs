//! What the canvas can do with a press, and how an app hangs its own tool
//! set and its limits on that. The canvas knows twelve kinds of gesture
//! (six that work the pixels, the mask Brush, five that make selections);
//! an app
//! names its tools, gives them keys, and maps each to a kind (`Tool`). An app
//! that limits its tools says so through a `Budget`, which the canvas asks
//! before a gesture starts and tells when one has marked. Without one
//! (`Unlimited`) nothing runs out (`apps/z.md` §2: the base has no opinions).

use crate::brush::Settings;

/// The kinds of gesture the canvas knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Moves the current layer; on one of its handles, resizes it.
    Move,
    Blur,
    Noise,
    Erase,
    /// Paints a targeted mask with its foreground grey (`Greys`, [153]):
    /// black hides, white shows. It works nothing else, so off a mask a
    /// press of it misses.
    Brush,
    Smudge,
    /// Drags a node of the current layer's warp lattice.
    Warp,
    /// Drags a rectangle or an ellipse to select (`outline`).
    Marquee,
    /// Traces an outline to select, freehand or point by point (`outline`).
    Lasso,
    /// A brush whose dabs grow a selection over similar colour, stopping
    /// at strong edges (`region`).
    Quick,
    /// A click selects by colour (`region`).
    Wand,
    /// Drags out a mask shape, moved, scaled and turned with handles,
    /// and committed as a selection (`shapes`).
    Shape,
}

impl Kind {
    pub const ALL: [Kind; 12] = [
        Kind::Move,
        Kind::Blur,
        Kind::Noise,
        Kind::Erase,
        Kind::Brush,
        Kind::Smudge,
        Kind::Warp,
        Kind::Marquee,
        Kind::Lasso,
        Kind::Quick,
        Kind::Wand,
        Kind::Shape,
    ];

    /// It makes a selection rather than working the pixels: it needs no
    /// layer, marks nothing, and Mod at its press subtracts instead of
    /// panning.
    pub fn makes_selection(self) -> bool {
        matches!(self, Kind::Marquee | Kind::Lasso | Kind::Quick | Kind::Wand | Kind::Shape)
    }

    /// It's a brush that works the pixels (or a targeted mask).
    pub fn is_brush(self) -> bool {
        matches!(self, Kind::Blur | Kind::Noise | Kind::Erase | Kind::Brush | Kind::Smudge)
    }

    /// It takes a brush tip ([185]): the round falloff or a brush
    /// designer's mask. The brushes that reveal; Smudge stays round.
    pub fn takes_tip(self) -> bool {
        matches!(self, Kind::Blur | Kind::Noise | Kind::Erase | Kind::Brush)
    }

    /// It has a size, a ring, `[ ]` and Shift + drag: every brush, and
    /// Quick, a brush that selects.
    pub fn sized(self) -> bool {
        self.is_brush() || self == Kind::Quick
    }

    /// The largest it goes, in screen pixels: `MAX_SIZE`, but Smudge,
    /// which keeps a lower top ([400], `SMUDGE_MAX_SIZE`).
    pub fn largest(self) -> f32 {
        if self == Kind::Smudge { crate::brush::SMUDGE_MAX_SIZE } else { crate::brush::MAX_SIZE }
    }

    /// A stroke of it can reach past the layer's edge, anywhere on the
    /// canvas, so the layer grows to cover the canvas for it. Noise and Erase
    /// don't: grain on transparent pixels and erasing nothing change nothing.
    pub fn reaches_the_canvas(self) -> bool {
        matches!(self, Kind::Blur | Kind::Smudge)
    }

    /// Zyme Draw's defaults, with sizes in screen pixels
    /// (`core/app-feel.md` §3.3: open each tool at the size it's used at).
    /// The sizes are what each tool was opened at in canvas pixels before
    /// the camera (300, 300, 120, 200), seen at the fit zoom of the opening
    /// window (about 0.38): the footprints the tools were tuned at by using
    /// them, so a first stroke covers as much of the picture as it did.
    /// Zyme Draw's own (180, 180, 60, 120) cover more of a page this size.
    ///
    /// Noise opens at 0.15, Zyme Draw's own, since its grain is one canvas
    /// pixel again ([128]). [59]'s 4 × 4 cells at 0.11 showed on screen at
    /// fit at about 0.10 (the screen keeps about 92% of them); pixel grain
    /// keeps about two thirds (`reveal::noise`), so 0.15 shows the same
    /// 0.10 there, and at 1:1 a grain a pixel wide reads fainter than a
    /// block at the same amplitude, so a first stroke looks about as strong.
    pub(crate) fn defaults(self) -> Settings {
        let (size, strength) = match self {
            Kind::Blur => (115.0, 0.7),
            Kind::Noise => (115.0, 0.15),
            Kind::Erase => (45.0, 1.0),
            // The mask's own brush opens as Erase does, its counterpart.
            Kind::Brush => (45.0, 1.0),
            Kind::Smudge => (75.0, 0.6),
            // Quick's dab: small enough to keep to a part of a subject at
            // the fit zoom, as Photoshop's opens at about this on screen.
            Kind::Quick => (30.0, 0.0),
            Kind::Move | Kind::Warp | Kind::Marquee | Kind::Lasso | Kind::Wand | Kind::Shape => (0.0, 0.0),
        };
        Settings::plain(size, 0.5, strength, 20.0)
    }
}

/// One of an app's tools: what the canvas does with a press of it.
pub trait Tool: Copy + PartialEq + std::fmt::Debug + 'static {
    fn kind(self) -> Kind;

    /// The settings it opens with: its kind's, unless the app has its own.
    fn defaults(self) -> Settings {
        self.kind().defaults()
    }
}

/// The kinds are a tool set of their own, for an app that adds nothing to
/// them.
impl Tool for Kind {
    fn kind(self) -> Kind {
        self
    }
}

/// An app's limit on its tools. The canvas asks `can_use` before it takes a
/// tool in hand or starts a gesture with it (and before it shows a warp
/// lattice), and calls `spend` once at the release of a gesture that marked
/// pixels: a brush stroke, or a warp that bent. Moving, resizing a layer,
/// panning and resizing the brush never spend.
pub trait Budget<T> {
    fn can_use(&self, tool: T) -> bool;
    fn spend(&mut self, tool: T);
}

/// No limits.
#[derive(Debug, Default, Clone, Copy)]
pub struct Unlimited;

impl<T> Budget<T> for Unlimited {
    fn can_use(&self, _: T) -> bool {
        true
    }

    fn spend(&mut self, _: T) {}
}
