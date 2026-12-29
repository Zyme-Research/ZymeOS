//! The gesture state machine: the piece under the camera, the tool in hand
//! and the gesture under way. A press in the view is a pan (with a
//! navigation key held), a brush resize (Shift with a brush), or the tool's;
//! a move goes on with it; the release ends it; Esc backs out of a press
//! that hasn't marked. Every tool changes only the current layer.
//!
//! An app wires its window to `pointer_down`, `pointer_moved`,
//! `pointer_up`, `frame` and `key`, and reads back what to draw (`grips`,
//! `nodes`, `guides`, `resizing`, `panning`). Its tool set is its own (`T`),
//! and so is its limit (`B`, `Unlimited` for none).
//!
//! The gesture boundaries are `press` and `release`: nothing changes the
//! piece's pixels outside a gesture except what an app does to it directly
//! (an import, a blend mode). Undo hooks there: with it on
//! (`Canvas::with_undo`), the press takes the layer as it is and the release
//! records what changed as one step (`history`); the piece records an
//! import and a blend change itself.
//!
//! The canvas also holds the selection (`selection`): a mask it keeps for
//! the app, which tools hand masks to (`select`) and whose operations
//! (`selecting`) go through the piece as undo steps where they change
//! pixels. Marquee and Lasso make selections by hand (`outline`): their
//! press needs no layer, never touches the piece, and ends by handing a
//! mask to `select`; a polygon or magnetic lasso stays open between
//! presses until it's closed (a click on its first corner, or Enter) or
//! cancelled (Esc). The magnetic one reads the current layer's edges
//! (`magnetic`), taken at its first click, and Backspace takes its last
//! anchor off.
//! Quick and Wand make selections from the current layer (`region`):
//! Wand at its release, Quick dab by dab, the selection following the
//! stroke live and finished at the release. Neither touches the piece.

use std::path::PathBuf;
use std::sync::Arc;

use image::{GrayImage, RgbaImage};
use zyme_format::Document;

use crate::brush::{self, Settings};
use crate::camera::{Camera, Hand};
use crate::history::Cap;
use crate::keys::{CanvasKey, HeldKey, SelectKey};
use crate::magnetic::{Edges, Magnetic};
use crate::mask::{self, Greys};
use crate::mirror::Flip;
use crate::outline::{self, Finish, Lasso, Marquee, Outline, Trace};
use crate::perf;
use crate::piece::{self, Anchor, Arrange, Dropped, Merge, Piece};
use crate::rect::Rect;
use crate::region::{self, Grow, Quick, Sample, Wand};
use crate::reveal::{Effect, Reveal};
use crate::scale::{self, Handle};
use crate::selection::{self, Combine, Selection};
use crate::shapes::{Frame, Framing, Grab, Placement, Stencil};
use crate::smudge::Smudge;
use crate::tool::{Budget, Kind, Tool, Unlimited};
use crate::transform::{self, Grab as Take, Pose, Quad};
use crate::view::{Ground, Shown, Sight};
use crate::warp::{self, Bend, Lattice};

mod outlines;
mod poses;
mod previews;
mod regions;
mod stencils;

/// How near a press must be to a warp node or a resize handle to take it,
/// in screen pixels, whatever the zoom (`core/app-feel.md` §3.6: handles get
/// a fat hit area).
pub const HANDLE_REACH: f32 = 14.0;

/// A gesture in progress.
enum Stroke {
    Reveal(Reveal),
    Smudge(Smudge),
    /// Move's press: the press, on the canvas, and each layer it moves
    /// (the current one, or a group's, [102]) with its corner then; and
    /// whether it's still a click, the pointer never `outline::CLICK`
    /// screen px from the press ([129]).
    Move {
        from: (f32, f32),
        starts: Vec<(usize, (i32, i32))>,
        click: bool,
    },
    /// Move's press on one of the current layer's handles: a resize, free.
    Scale {
        handle: Handle,
        /// The press, on the canvas, and the layer's rectangle then.
        from: (f32, f32),
        start: Rect,
        /// The layer's pixels at the press: the drag previews from them and
        /// the release resamples them, once; Esc puts them back.
        source: RgbaImage,
        /// The layer's kept warp, taken out for the drag: a resize ends it,
        /// a back-out puts it back.
        bend: Option<Bend>,
        /// The layer's mask as the press found it, for a back-out, and as
        /// opaque grey covering `source` (`mask::proxy`), whole and
        /// averaged down as `small` is: resampled with the pixels.
        mask: Option<zyme_format::Mask>,
        mask_source: Option<RgbaImage>,
        mask_small: Option<RgbaImage>,
        /// As a warp drag's: the display scale, fixed at the press, and the
        /// source averaged down near it.
        scale: f32,
        small: Option<RgbaImage>,
        /// The layer has an adjustment ([162]): `small` is the source
        /// through it, made once at the press (and averaged down, where
        /// that gains), so a frame never adjusts the layer again. The
        /// release resamples `source`, as without.
        adjusted: bool,
        /// The rectangle under the hand, and whether the layer shows it yet.
        to: Rect,
        stale: bool,
    },
    /// Move's press just outside a corner (a turn) or Mod on one (a
    /// distort), with transforms on ([90]): the four corners follow the
    /// drag, and the release maps the pixels onto them once.
    Pose(Box<Posing>),
    /// A Marquee or Lasso press: the outline (`Canvas::outline`) follows
    /// the drag. A polygon lasso's press places its newest corner.
    Outline,
    /// A Shape press: what it took of the placement (or a new one dragged
    /// out), where, and the frame then; a new one keeps the placement it
    /// replaced, which a click or Esc puts back.
    Place {
        grab: Grab,
        from: (f32, f32),
        start: Frame,
        before: Option<Placement>,
    },
    /// A Wand press, on the canvas: it selects at the release.
    Wand {
        at: (f32, f32),
        how: Combine,
    },
    /// A Quick stroke: the region grown so far, the selection as the
    /// press found it (the live preview is it met with the region, and
    /// Esc puts it back), and whether the preview is behind.
    Quick {
        grow: Box<Grow>,
        before: Option<GrayImage>,
        how: Combine,
        stale: bool,
    },
    Warp {
        node: usize,
        /// The layer's warp, taken out of the piece for the drag: its pixels
        /// before its first warp, which every step of the drag is warped
        /// from, so it's bent once, not over and over, and the lattice the
        /// drag goes on bending. Kept again at the release.
        bend: Bend,
        /// Where the source's corner sits on the canvas: the lattice's origin.
        at: (i32, i32),
        /// The display scale the drag previews at, the zoom at the press (at
        /// most 1), and the source averaged down near it (`None` at a scale
        /// that doesn't gain from it, where the source is sampled). Fixed for
        /// the gesture: only the release is at full resolution.
        scale: f32,
        small: Option<RgbaImage>,
        /// The bend's mask averaged down, as `small` is.
        mask_small: Option<RgbaImage>,
        bent: bool,
        /// The lattice has moved since the layer last showed it.
        stale: bool,
    },
}

/// A turn or a distort under way ([90], `transform`): of the current
/// layer, or of a group's layers about their joint bounds, which a group's
/// handles resize too ([102]).
struct Posing {
    take: Take,
    /// The press, on the canvas, and the corners then and now, on the
    /// canvas: the layer's, or the group's bounds'.
    from: (f32, f32),
    start: Quad,
    to: Quad,
    /// The layers it maps, the current one first.
    members: Vec<Posed>,
    /// As a resize's: the display scale, fixed at the press.
    scale: f32,
    stale: bool,
}

/// One layer a turn or distort maps.
struct Posed {
    index: usize,
    /// Its own corners at the press, on the canvas: where the start's map
    /// takes them is where it lands.
    start: Quad,
    /// What the corners map: the layer's kept pose, or its pixels as the
    /// press found them. The drag previews from it and the release maps
    /// it once; its corners are as the press found them, for a back-out.
    pose: Pose,
    /// The pose was kept (so it goes back, on a back-out), and the layer's
    /// pixels then, which aren't the pose's source.
    kept: bool,
    held: Option<RgbaImage>,
    /// The layer's corner, its mask and its kept warp at the press, for a
    /// back-out.
    at: (i32, i32),
    mask: Option<zyme_format::Mask>,
    bend: Option<Bend>,
    /// The source (and its mask) averaged down near the display scale.
    small: Option<RgbaImage>,
    mask_small: Option<RgbaImage>,
    /// As a resize's ([162]): the layer has an adjustment, and `small` is
    /// the source through it.
    adjusted: bool,
}

impl Posing {
    /// Where each layer's corners are now, in `members`' order: the
    /// corners under the hand for a layer alone, and for a group each
    /// layer's own taken through the same map as the bounds' (a turn, a
    /// distort or a resize of the bounds, so the group moves as one
    /// picture).
    fn quads(&self) -> Vec<Quad> {
        if let [_] = self.members.as_slice() {
            return vec![self.to];
        }
        let map = transform::Homography::square_to(&self.start)
            .and_then(|start| start.inverse())
            .zip(transform::Homography::square_to(&self.to));
        self.members
            .iter()
            .map(|member| match &map {
                Some((back, on)) => member.start.map(|(x, y)| {
                    back.apply(f64::from(x), f64::from(y))
                        .and_then(|(u, v)| on.apply(u, v))
                        .map_or((x, y), |(x, y)| (x as f32, y as f32))
                }),
                None => member.start,
            })
            .collect()
    }
}

/// Shift + drag on the canvas resizing the brush (`core/app-feel.md` §3.4):
/// the screen point it was pressed at, where the ring stays, and the size
/// then. Never a stroke, so it spends nothing.
struct Resize {
    at: (f32, f32),
    from: f32,
}

/// What a press that reached the tool came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    /// A gesture started.
    Started,
    /// There's no layer to work on.
    NoLayer,
    /// The budget says the tool can't be used.
    Spent,
    /// Nothing to take: a warp press away from every node.
    Missed,
}

/// What a pointer move during a press asks of the window.
#[derive(Debug, PartialEq, Eq)]
pub enum Moved {
    /// The camera moved: show it.
    Camera,
    /// A resize changed the brush's size: show it.
    Size,
    /// A tool's gesture moved, and asks for a frame.
    Frame,
    /// Nothing new to show yet.
    Nothing,
}

pub struct Canvas<T: Tool, B: Budget<T> = Unlimited> {
    pub piece: Piece,
    pub camera: Camera,
    /// The navigation keys held.
    pub hand: Hand,
    /// Shift and Alt, as the app feeds them from the window's key events
    /// and winit (`keys::HeldKey`).
    pub shift: HeldKey,
    pub alt: HeldKey,
    /// The app's limit on its tools.
    pub budget: B,
    tool: T,
    /// The app's tools and each one's settings, side by side.
    tools: Vec<T>,
    settings: Vec<Settings>,
    /// Each tool's brush tip ([185]): a Brushes mask, or `None`
    /// for the round falloff. Only the kinds that take one use it.
    tips: Vec<Option<Arc<Stencil>>>,
    /// The tip last scaled for a stroke, kept for the next stroke of the
    /// same tip at the same size (the zoom unchanged): scaling a large
    /// tip is millions of pixels.
    scaled: Option<(Arc<Stencil>, Arc<brush::Scaled>)>,
    stroke: Option<Stroke>,
    /// A redraw is waiting for the next turn of the event loop.
    frame_due: bool,
    /// The screen's physical pixels per logical one, as the window has it
    /// (`set_scale`): the view is sampled at the screen's own pixels.
    scale: f32,
    /// A pan in progress: the screen point it was pressed at, and where the
    /// canvas's corner was then.
    pan: Option<((f32, f32), (f32, f32))>,
    /// A Shift + drag resize in progress.
    resize: Option<Resize>,
    /// What's selected, the canvas's size; `None` is nothing. Not the
    /// piece's: never saved, and changing it isn't an undo step.
    selection: Option<Selection>,
    /// The selection a Deselect dropped, for Reselect.
    dropped: Option<Selection>,
    /// How a selection tool's mask meets the selection with no modifier
    /// held: the mode an app's panel picks, as Photoshop's options bar
    /// does ([96]). Replace until it's changed.
    pub combine: Combine,
    /// How many times the selection has changed, so the view remakes its
    /// ants only when it has.
    selection_changes: u32,
    /// Feather's radius, in canvas pixels (`SelectKey::Feather`).
    pub feather: f32,
    /// The selection tools' settings: Marquee's shape and Lasso's way of
    /// tracing, and how each finishes the mask it makes.
    pub marquee: Marquee,
    pub lasso: Lasso,
    /// The region tools' settings: each one's tolerance and finish, and
    /// whether Wand keeps to what's joined to the click.
    pub quick: Quick,
    pub wand: Wand,
    /// The outline being drawn by Marquee or Lasso: during its press, or
    /// between a polygon's clicks.
    outline: Option<Outline>,
    /// The shape the Shape tool drags out next ([88]), chosen by the app.
    stencil: Option<Arc<Stencil>>,
    /// The shape on the canvas, being moved, scaled and turned, until it's
    /// committed to the selection (`place`) or dropped (Esc).
    placement: Option<Placement>,
    /// The placement is a frame laid by the app (`lay_frame`), and how it
    /// may change (`Framing`): its corners keep its aspect, it has no edge
    /// handles, and a press off it drags no new shape out.
    framed: Option<Framing>,
    /// The mask Brush's two greys ([153], `Greys`): it paints the
    /// foreground; X swaps them and Shift + D resets them in Z's keys.
    pub greys: Greys,
    /// Move turns (just outside a corner) and distorts (Mod on a corner)
    /// the layer ([90], `transform`): off unless an app turns it on. Z and
    /// Promise do ([206]); whether a pose is kept between them is
    /// `keeping_poses`.
    pub transforms: bool,
    /// Move's handles and frame, and Warp's lattice, show on the current
    /// layer ([555]). On unless an app turns it off while they have nothing
    /// to act on: Impress does over Promise's ground, and once a round's
    /// picture is handed in.
    pub handles: bool,
    /// Adjustment layers ([133]): Blur, Noise and HSV layers that change
    /// what's below them where their mask is painted
    /// (`add_adjustment`, `adjust_effect`), and a `.zyme` opened with them
    /// live (`open`). Off unless an app turns it on, so Promise stays as
    /// it was.
    pub adjustments: bool,
    /// A brush stroke on the pixels reaches only inside the selection
    /// ([208]): where nothing is selected it leaves the pixels as the press
    /// found them, and on a feathered edge it reaches as far as it's
    /// selected (`selection::confine`). Off unless an app turns it on, so
    /// Z's brushes stay as they were; Promise's are confined.
    pub confined: bool,
    /// Every brush stroke that reaches the picture is an undo step, even
    /// one that changed no pixel (a blur over one flat colour), as Zyme
    /// Draw's stroke engine records every stroke that reaches its target
    /// ([445]). Off unless an app turns it on, so Z's and Promise's history
    /// keeps only what changed.
    pub steps_every_stroke: bool,
    /// Clip to canvas ([150], `clip`): layer pixels past the canvas's edge
    /// are hidden (on, the default) or shown dimmed under the matte (off).
    /// One state for every tool, Move's included; display only, so nothing
    /// saved or exported changes with it.
    pub clip: bool,
    /// Noise's grain, in canvas pixels a side: one offset to each square
    /// this size ([434]). 1, white noise as fine as the picture, unless an
    /// app changes it; Deck's is 3, a working pixel of Zyme Draw's on its
    /// master (`dust.jsx`).
    pub grain: u32,
    /// The mask Brush feathers the mask it paints instead of laying its
    /// grey, while an app sets this ([442], Deck's Soften, `brushCore.js`'s
    /// `soften` op): under the stroke the mask is taken towards its own
    /// blur, the blur's sigma half the dab's radius. Off, the Brush lays
    /// its grey, unless an app changes it; Z and Promise never do.
    pub soften: bool,
    /// The copy Blur and Noise make their effect from, when an app keeps
    /// one (`keep_source`, [434]); without, each stroke's is made from the
    /// layer as its press finds it.
    source: Option<Source>,
    /// A brush stroke on the current layer's mask: the mask as opaque grey
    /// (`mask::proxy`), which the stroke works and the mask is copied
    /// back from.
    mask_stroke: Option<RgbaImage>,
    /// A confined stroke's layer as the press found it (`confined`), put
    /// back wherever the stroke reaches outside the selection.
    held_outside: Option<RgbaImage>,
    /// Where a brush stroke meets the picture, on the canvas: the current
    /// layer's bounds as the press found them (before Smudge and Blur grow
    /// it), a blur's spread past them too. Wherever the press lands, the
    /// stroke works from the first dab that reaches them ([246]).
    meets: Rect,
    /// A dab of the brush stroke under way has reached `meets`: only then
    /// does its release spend a use and leave the piece unsaved.
    touched: bool,
    /// Move's handles are put away ([129]): a click where no layer shows
    /// hides them, the current layer staying current; a double-click's
    /// pick, or taking Move up again, brings them back. Put away, Move
    /// does nothing ([385]): no press of it moves, resizes, turns or
    /// distorts, and none is an undo step.
    handles_hidden: bool,
}

/// A layer as `Canvas::keep_source` found it ([434]): which one, where, its
/// pixels, and the grain's seed, the same for every stroke from it.
struct Source {
    index: usize,
    corner: (i32, i32),
    pixels: Arc<RgbaImage>,
    seed: u64,
}

/// How a selection tool's mask meets the selection, from the modifiers at
/// its press: Shift adds, Alt or Mod (`subtract`) subtracts, both
/// intersect, as Photoshop's do ([96]); neither is the panel's mode
/// (`sticky`).
pub fn combining(shift: bool, subtract: bool, sticky: Combine) -> Combine {
    match (shift, subtract) {
        (false, false) => sticky,
        (true, false) => Combine::Add,
        (false, true) => Combine::Subtract,
        (true, true) => Combine::Intersect,
    }
}

/// Feather's radius until an app changes it, in canvas pixels.
pub(crate) const FEATHER: f32 = 10.0;

impl<T: Tool, B: Budget<T>> Canvas<T, B> {
    /// An empty piece `size` pixels (width, height) with `tools` (the first
    /// in hand, each at its defaults) and `budget` on them. The size is the
    /// app's to choose.
    ///
    /// # Panics
    /// With no tools.
    pub fn new(tools: &[T], budget: B, size: (u32, u32)) -> Canvas<T, B> {
        let tool = *tools.first().expect("a canvas needs at least one tool");
        Canvas {
            piece: Piece::new(size.0, size.1),
            camera: Camera::new(size.0, size.1),
            hand: Hand::default(),
            shift: HeldKey::default(),
            alt: HeldKey::default(),
            budget,
            tool,
            tools: tools.to_vec(),
            settings: tools.iter().map(|tool| tool.defaults()).collect(),
            tips: vec![None; tools.len()],
            scaled: None,
            stroke: None,
            frame_due: false,
            scale: 1.0,
            pan: None,
            resize: None,
            selection: None,
            dropped: None,
            combine: Combine::Replace,
            selection_changes: 0,
            feather: FEATHER,
            marquee: Marquee::default(),
            lasso: Lasso::default(),
            quick: Quick::default(),
            wand: Wand::default(),
            outline: None,
            stencil: None,
            placement: None,
            framed: None,
            greys: Greys::DEFAULT,
            transforms: false,
            handles: true,
            adjustments: false,
            confined: false,
            steps_every_stroke: false,
            clip: true,
            grain: 1,
            soften: false,
            source: None,
            mask_stroke: None,
            held_outside: None,
            meets: Rect::sized(0, 0, 0, 0),
            touched: false,
            handles_hidden: false,
        }
    }

    /// Turns undo on, keeping as much history as `cap`: the switch an app
    /// throws when it builds its canvas. Without it the canvas records
    /// nothing and spends no memory on it. Undo never touches the budget,
    /// so an app with one leaves it off.
    pub fn with_undo(mut self, cap: Cap) -> Canvas<T, B> {
        self.piece.set_undo(Some(cap));
        self
    }

    /// Keeps each layer's pose and warp lattice between transforms
    /// (`true`, the default and Z's) or keeps none (`false`, Promise's,
    /// [206]): the switch an app throws when it builds its canvas, beside
    /// undo. Kept, a turn, distort or warp maps from the layer's pixels
    /// before its first one, so repeated transforms don't compound blur
    /// and a warp's lattice can be dragged again. Not kept, every release
    /// resamples the pixels as they are: a turn there and back leaves the
    /// picture softer, as a resize does, and a second warp starts from
    /// the warped pixels with a straight lattice. Esc during a drag puts
    /// the layer back either way.
    pub fn keeping_poses(mut self, keep: bool) -> Canvas<T, B> {
        self.piece.set_keeps(keep);
        self
    }

    /// What the view shows where the canvas is clear ([485]): the
    /// checkerboard (`Ground::Checker`, the default and Z's), or white for
    /// an app whose pieces lie on a ground of their own and keep the look
    /// they had (Deck, Promise). The switch an app throws when it builds
    /// its canvas; a new piece keeps it.
    pub fn on_ground(mut self, ground: Ground) -> Canvas<T, B> {
        self.piece.set_ground(ground);
        self
    }

    /// Starts a new piece from `doc` (`clear`, then `doc`'s layers, the top
    /// one current): Z's New on Paper ([485]). Unsaved changes none, tied
    /// to no file, with no history.
    pub fn start(&mut self, doc: Document) {
        self.clear((doc.width, doc.height));
        self.piece.open(doc, None);
    }

    /// Keeps a copy of the current layer's pixels as they are now, for Blur
    /// and Noise to make their effect from until `drop_source` (or a new
    /// piece, `clear` and `open`) ([434], Deck's at each Blur and Dust card,
    /// Zyme Draw's reveal from the master): every stroke mixes the layer as
    /// it stands towards that copy's blur or grain, so blur over blur
    /// covers and doesn't compound, and Noise lays one grain, its seed
    /// drawn here, however many strokes cross. A stroke uses it only on
    /// the layer it was kept from, at the same place and size and not on
    /// its mask; anywhere else it's the press's pixels, as without. Costs a
    /// copy of the layer (2400 × 3000 is 28.8 MB). False, and nothing kept,
    /// with no layer or during a press.
    pub fn keep_source(&mut self) -> bool {
        if self.pressing() {
            return false;
        }
        let (Some(index), Some(layer)) = (self.piece.current(), self.piece.layer()) else { return false };
        let corner = (layer.props.x, layer.props.y);
        let pixels = Arc::new(layer.pixels().clone());
        self.source = Some(Source { index, corner, pixels, seed: fastrand::u64(..) });
        true
    }

    /// The kept copy let go (`keep_source`): each stroke's effect is made
    /// from the layer as its press finds it again.
    pub fn drop_source(&mut self) {
        self.source = None;
    }

    /// A copy is kept for the reveal brushes (`keep_source`).
    pub fn keeps_source(&self) -> bool {
        self.source.is_some()
    }

    /// Starts a new, empty piece `size` pixels, refitted, with no history
    /// (undo stays on or off, and so does keeping poses). The tools keep their settings; the budget is
    /// the app's to reset.
    pub fn clear(&mut self, size: (u32, u32)) {
        let (undo, mirror, keeps, ground) =
            (self.piece.undo_cap(), self.piece.mirror, self.piece.keeps(), self.piece.ground());
        self.piece = Piece::new(size.0, size.1);
        self.piece.set_undo(undo);
        self.piece.set_keeps(keeps);
        self.piece.set_ground(ground);
        // Mirror's switch and axis stay; the links were the old piece's.
        self.piece.mirror = mirror;
        self.stroke = None;
        self.pan = None;
        self.resize = None;
        self.outline = None;
        self.placement = None;
        self.framed = None;
        self.mask_stroke = None;
        self.held_outside = None;
        // The kept source was the old piece's.
        self.source = None;
        self.handles_hidden = false;
        self.camera.set_canvas(size.0, size.1);
        self.camera.fit();
        self.set_selection(None);
    }

    /// Canvas size: the canvas becomes `size`, held at `anchor`, the layers
    /// keeping their pixels and their places relative to it
    /// (`Piece::resize`), and the camera refits. One undo step, with undo
    /// on. Not while a press is under way: the app lets a drag land first,
    /// as a save waits. True if it changed.
    pub fn resize_canvas(&mut self, size: (u32, u32), anchor: Anchor) -> bool {
        if self.pressing() || !self.piece.resize(size, anchor) {
            return false;
        }
        // A shape placed on the old canvas is dropped with it.
        self.placement = None;
        self.framed = None;
        self.follow_size();
        true
    }

    /// The camera takes the piece's size if it's another, and refits; a
    /// selection made for another size is dropped.
    fn follow_size(&mut self) {
        let (width, height) = self.piece.size();
        self.camera.set_canvas(width, height);
        if self.selection.as_ref().is_some_and(|selection| selection.size() != (width, height)) {
            self.set_selection(None);
            self.outline = None;
        }
    }

    pub fn tool(&self) -> T {
        self.tool
    }

    fn slot(&self, tool: T) -> usize {
        self.tools.iter().position(|&t| t == tool).unwrap_or_default()
    }

    /// The tool in hand's settings, with the size in screen pixels.
    pub fn settings(&self) -> Settings {
        self.settings[self.slot(self.tool)]
    }

    /// The tool in hand's settings, to change from a panel.
    pub fn settings_mut(&mut self) -> &mut Settings {
        let slot = self.slot(self.tool);
        &mut self.settings[slot]
    }

    /// `tool`'s settings, to set from an app's own saved state while
    /// another tool is in hand (a brush's spacing, flow and dynamics,
    /// [185], [286]).
    pub fn settings_of_mut(&mut self, tool: T) -> &mut Settings {
        let slot = self.slot(tool);
        &mut self.settings[slot]
    }

    /// The tool in hand's brush tip ([185]): a Brushes mask, or
    /// `None` for the round falloff (always, for a kind that takes none).
    pub fn tip(&self) -> Option<&Arc<Stencil>> {
        self.tips[self.slot(self.tool)].as_ref().filter(|_| self.tool.kind().takes_tip())
    }

    /// Gives `tool` a brush tip, or the round falloff (`None`). It's
    /// scaled to the brush's size at each press, never per dab, and white
    /// is full effect (`core/brush-format.md`). A stroke under way keeps
    /// the tip it started with.
    pub fn set_tip(&mut self, tool: T, tip: Option<Arc<Stencil>>) {
        let slot = self.slot(tool);
        self.tips[slot] = tip;
    }

    /// The tip in hand at `size` layer pixels, scaled once for the stroke
    /// or the one kept from the last stroke at that size.
    fn scaled_tip(&mut self, size: f32) -> Option<Arc<brush::Scaled>> {
        let tip = Arc::clone(self.tip()?);
        let size = size.max(1.0);
        if let Some((kept, scaled)) = &self.scaled
            && Arc::ptr_eq(kept, &tip)
            && scaled.size == size
        {
            return Some(Arc::clone(scaled));
        }
        let scaled = Arc::new(brush::Scaled::new(&tip, size));
        self.scaled = Some((tip, Arc::clone(&scaled)));
        Some(scaled)
    }

    /// A press in the view at the screen point (`x`, `y`). With a navigation
    /// key held (`control`: Ctrl/Cmd was down at the press, in case its
    /// key-down went to another window) it starts a pan, which no tool sees
    /// and which spends nothing. With Shift held (winit's, `shift`) and a
    /// brush in hand it starts a resize, which spends nothing either; both
    /// are `None`. Otherwise it's the tool's, in canvas pixels. A tool that
    /// makes selections takes Ctrl/Cmd as Mod (subtract), not as the hand;
    /// Space still pans.
    pub fn pointer_down(&mut self, x: f32, y: f32, control: bool) -> Option<Pressed> {
        let command = control || self.hand.control();
        // Mod on one of the layer's corners distorts it, not pans.
        let corner = command && !self.hand.space() && {
            let (cx, cy) = self.camera.to_canvas(x, y);
            self.distorts_at(cx, cy)
        };
        if self.hand.space() || (command && !self.tool.kind().makes_selection() && !corner) {
            self.pan = Some(((x, y), self.camera.origin()));
            return None;
        }
        if self.shift.held() && self.tool.kind().sized() {
            self.resize = Some(Resize { at: (x, y), from: self.settings().size });
            return None;
        }
        let (x, y) = self.camera.to_canvas(x, y);
        Some(self.press_with(x, y, command))
    }

    /// The hand is out: a press now would pan (the view's grab cursor).
    /// Ctrl/Cmd is Mod to a tool that makes selections, so only Space is,
    /// then.
    pub fn hand_out(&self) -> bool {
        self.hand.space() || (self.hand.control() && !self.tool.kind().makes_selection())
    }

    pub fn pointer_moved(&mut self, x: f32, y: f32) -> Moved {
        if let Some((at, origin)) = self.pan {
            self.camera.pan(origin, x - at.0, y - at.1);
            return Moved::Camera;
        }
        if let Some(resize) = &self.resize {
            // 1 px dragged is 1 size unit, right grows.
            let size = (resize.from + x - resize.at.0).round().clamp(brush::MIN_SIZE, brush::MAX_SIZE);
            self.settings_mut().size = size;
            return Moved::Size;
        }
        let (x, y) = self.camera.to_canvas(x, y);
        if self.moved(x, y) { Moved::Frame } else { Moved::Nothing }
    }

    /// The press ends. True when it was a gesture that marked pixels, which
    /// spent one of its tool's (`release`).
    pub fn pointer_up(&mut self) -> bool {
        if self.pan.take().is_none() && self.resize.take().is_none() {
            return self.release();
        }
        false
    }

    /// Takes `tool` in hand, unless a gesture is under way, it isn't one of
    /// the app's, or the budget says it can't be used.
    pub fn choose_tool(&mut self, tool: T) -> bool {
        if self.stroke.is_some() || self.resize.is_some() || !self.tools.contains(&tool) || !self.budget.can_use(tool) {
            return false;
        }
        // A polygon left open is the old tool's: it's dropped.
        if tool != self.tool {
            self.outline = None;
            self.placement = None;
            self.framed = None;
        }
        self.tool = tool;
        // Taking Move up again, from another tool or from itself, brings
        // its handles back ([129]).
        self.handles_hidden = false;
        true
    }

    /// Takes the mask Brush in hand with `fore` as its foreground grey
    /// (0 hides, 255 shows) and the opposite behind it (`Greys::with_fore`),
    /// for an app that puts it in hand for the user: Z's new adjustment
    /// layer, white to paint the effect in ([153], [155]). False, the greys
    /// unchanged, if the app has no Brush or it can't be taken up now.
    pub fn take_brush(&mut self, fore: u8) -> bool {
        let Some(&brush) = self.tools.iter().find(|tool| tool.kind() == Kind::Brush) else { return false };
        let taken = self.choose_tool(brush);
        if taken {
            self.greys = Greys::with_fore(fore);
        }
        taken
    }

    /// A double-click at the screen point (`x`, `y`) with Move in hand
    /// ([129], Photoshop's and Affinity's habit): the topmost layer that
    /// shows there (`Piece::layer_at`) becomes the current layer, alone
    /// (a multi-select gives way to it), with its handles shown. Where no
    /// layer shows it does nothing: its clicks already put the handles
    /// away. The view sends it after the second click's release, so no
    /// gesture is under way. True if a layer was picked.
    pub fn double_click(&mut self, x: f32, y: f32) -> bool {
        if self.tool.kind() != Kind::Move || self.pressing() || self.hand_out() {
            return false;
        }
        let (x, y) = self.camera.to_canvas(x, y);
        let Some(index) = self.piece.layer_at(x, y) else { return false };
        self.piece.choose(index);
        self.handles_hidden = false;
        true
    }

    /// Move's handles are put away by a click off every layer ([129]):
    /// Move does nothing until a double-click on a layer shows them again
    /// ([385]).
    pub fn handles_hidden(&self) -> bool {
        self.handles_hidden
    }

    /// Does what a key asks of the canvas. No key spends a use: the ones that
    /// reach a tool only size it or back out of it. True when there's
    /// something new to show.
    pub fn key(&mut self, key: CanvasKey) -> bool {
        match key {
            CanvasKey::Swallow => return false,
            CanvasKey::BackOut => self.back_out(),
            CanvasKey::Size(step) => {
                let settings = self.settings_mut();
                settings.size = brush::stepped(settings.size, step);
            }
            CanvasKey::Fit => self.camera.fit(),
            CanvasKey::Hand(key) => self.hand.key(key, true),
            CanvasKey::Undo => return self.undo(),
            CanvasKey::Redo => return self.redo(),
            CanvasKey::Select(key) => return self.selecting(key),
            CanvasKey::Close => return self.close_outline(),
            CanvasKey::Unanchor => return self.unanchor(),
            CanvasKey::Arrange(arrange) => return self.arrange(arrange),
            CanvasKey::Merge(merge) => return self.merge(merge),
            // Enter with no modifier is the panel's mode.
            CanvasKey::Place(Combine::Replace) => return self.place(self.combine),
            CanvasKey::Place(how) => return self.place(how),
        }
        true
    }

    /// What's selected, if anything.
    pub fn selection(&self) -> Option<&Selection> {
        self.selection.as_ref()
    }

    /// How many times the selection has changed: the view's ants are
    /// remade when it moves on.
    pub fn selection_changes(&self) -> u32 {
        self.selection_changes
    }

    fn set_selection(&mut self, selection: Option<Selection>) {
        self.selection = selection;
        self.selection_changes = self.selection_changes.wrapping_add(1);
    }

    /// How a selection tool pressed now meets the selection: Shift and Alt
    /// as winit has them, Mod as `command`, else the panel's mode.
    fn combining(&self, command: bool) -> Combine {
        combining(self.shift.held(), command || self.alt.held(), self.combine)
    }

    /// Loads layer `index` as a selection, met with the one there is as
    /// `how` says: its mask (`mask`), or its pixels' alpha, wherever they
    /// fall on the canvas (Photoshop's Ctrl/Cmd + click on a thumbnail,
    /// [96]). A disabled mask loads all the same. Not during a press. True
    /// if the selection changed.
    pub fn load_selection(&mut self, index: usize, mask: bool, how: Combine) -> bool {
        let Some(layer) = self.piece.doc.layers.get(index) else { return false };
        let (x0, y0) = (i64::from(layer.props.x), i64::from(layer.props.y));
        let (width, height) = self.piece.size();
        let pixels = layer.pixels();
        let loaded = match (mask, &layer.mask) {
            (true, Some(mask)) => {
                GrayImage::from_fn(width, height, |x, y| image::Luma([mask.at(i64::from(x) - x0, i64::from(y) - y0)]))
            }
            (true, None) => return false,
            (false, _) => GrayImage::from_fn(width, height, |x, y| {
                let (lx, ly) = (i64::from(x) - x0, i64::from(y) - y0);
                let inside =
                    (0..i64::from(pixels.width())).contains(&lx) && (0..i64::from(pixels.height())).contains(&ly);
                image::Luma([if inside { pixels.get_pixel(lx as u32, ly as u32)[3] } else { 0 }])
            }),
        };
        self.select(loaded, how)
    }

    /// A tool made `mask` (the canvas's size, white selected): it meets
    /// the selection there is as `how` says (none counts as nothing
    /// selected). Not during a press, or for a mask of another size. True
    /// if the selection changed.
    pub fn select(&mut self, mask: GrayImage, how: Combine) -> bool {
        if self.pressing() || mask.dimensions() != self.piece.size() {
            return false;
        }
        let selection = match (self.selection.take(), how) {
            (Some(selection), how) => selection.combined(mask, how),
            (None, Combine::Replace | Combine::Add) => Selection::new(mask),
            (None, Combine::Subtract | Combine::Intersect) => None,
        };
        self.set_selection(selection);
        true
    }

    /// Does the selection operation `key` asks for. Not during a press.
    /// True when there's something new to show: the selection, or the
    /// piece (a delete, a copy or a cut, each one undo step).
    pub fn selecting(&mut self, key: SelectKey) -> bool {
        if self.pressing() {
            return false;
        }
        match key {
            SelectKey::All => {
                self.set_selection(Selection::all(self.piece.size()));
                true
            }
            SelectKey::Deselect => {
                self.selection.is_some() && {
                    self.dropped = self.selection.take();
                    self.set_selection(None);
                    true
                }
            }
            // The selection the last Deselect dropped comes back.
            SelectKey::Reselect => match self.dropped.take() {
                Some(dropped) if dropped.size() == self.piece.size() => {
                    self.set_selection(Some(dropped));
                    true
                }
                _ => false,
            },
            // Nothing selected inverts to everything.
            SelectKey::Invert => {
                let inverted = match &self.selection {
                    Some(selection) => selection.inverted(),
                    None => Selection::all(self.piece.size()),
                };
                self.set_selection(inverted);
                true
            }
            SelectKey::Feather => match &self.selection {
                Some(selection) => {
                    let feathered = selection.feathered(self.feather);
                    self.set_selection(feathered);
                    true
                }
                None => false,
            },
            SelectKey::Delete => self.selection.as_ref().is_some_and(|selection| self.piece.delete_selected(selection)),
            // With nothing selected, Copy duplicates the selected layers,
            // as Photoshop's Mod + J does ([102]).
            SelectKey::Copy if self.selection.is_none() => self.piece.duplicate_layers(),
            SelectKey::Copy | SelectKey::Cut => self
                .selection
                .as_ref()
                .is_some_and(|selection| self.piece.lift_selected(selection, key == SelectKey::Cut)),
        }
    }

    /// Does a command on the current layer's mask (`MaskOp`), one undo step.
    /// Not during a press. True if it changed anything: false with no
    /// layer, no mask to act on (or one already there, for Add), or no
    /// selection for Mask from selection.
    pub fn mask_op(&mut self, op: mask::MaskOp) -> bool {
        if self.pressing() {
            return false;
        }
        let piece = &mut self.piece;
        match op {
            mask::MaskOp::Add => piece.add_mask(self.selection.as_ref(), false),
            mask::MaskOp::AddHidden => piece.add_mask(self.selection.as_ref(), true),
            mask::MaskOp::FromSelection => {
                self.selection.as_ref().is_some_and(|selection| piece.mask_from_selection(selection))
            }
            mask::MaskOp::Apply => piece.apply_mask(),
            mask::MaskOp::Delete => piece.delete_mask(),
            mask::MaskOp::Toggle => piece.toggle_mask(),
            mask::MaskOp::Invert => piece.invert_mask(),
        }
    }

    /// Rasterise (`Piece::rasterise`, [164]): the current layer's
    /// adjustment and mask baked into its pixels, one undo step. Not during
    /// a press. True if there was anything to bake.
    pub fn rasterise(&mut self) -> bool {
        !self.pressing() && self.piece.rasterise()
    }

    /// A whole-layer effect applied, not layered (`Piece::bake_effect`,
    /// [207]): `effect` baked into the current layer's pixels, through the
    /// selection if there is one, as an adjustment layer of it would bake
    /// in at a merge. One undo step. Needs no `adjustments`: no adjustment
    /// layer is made. Not during a press. True if it baked.
    pub fn bake_effect(&mut self, effect: zyme_format::Effect) -> bool {
        !self.pressing() && self.piece.bake_effect(effect, self.selection.as_ref())
    }

    /// A new adjustment layer of `effect` ([133]) directly above the
    /// current layer, current after, over the whole canvas ([155]): its
    /// mask white, or with a selection the selection, which is then
    /// dropped (Reselect brings it back), as Photoshop's. `hides` (Hide
    /// all, Alt + click) inverts it, so it changes nothing until a brush
    /// paints it in (`Piece::add_adjustment`). One undo step. Only with
    /// adjustment layers on, and not during a press.
    pub fn add_adjustment(&mut self, effect: zyme_format::Effect, hides: bool) -> bool {
        let added =
            self.adjustments && !self.pressing() && self.piece.add_adjustment(effect, self.selection.as_ref(), hides);
        if added && self.selection.is_some() {
            self.dropped = self.selection.take();
            self.set_selection(None);
        }
        added
    }

    /// The current adjustment layer's effect becomes `effect` (the same
    /// type) live, as its settings' sliders move: drawn cheaply near the
    /// display scale while it changes, and exactly, as one undo step, when
    /// the slider's let go (`Piece::settle_props`). Only with adjustment
    /// layers on, and not during a press. True if it changed.
    pub fn adjust_effect(&mut self, effect: zyme_format::Effect) -> bool {
        self.adjustments && !self.pressing() && self.piece.adjust_effect(effect, self.camera.zoom().min(1.0))
    }

    /// The current layer's effect, if it's an adjustment layer ([133]).
    pub fn effect(&self) -> Option<zyme_format::Effect> {
        self.piece.layer().and_then(|layer| layer.effect)
    }

    /// Opens `doc`, read from `path` (`piece::open`), as the piece: its
    /// layers, masks and (with adjustment layers on) adjustment layers
    /// whole, the top layer current, refitted, with no history; saving
    /// writes back to `path`. With adjustment layers off, a piece that has
    /// any opens flattened into one layer, as Promise reads one, and
    /// isn't tied to `path`, so a save can't overwrite its layers.
    pub fn open(&mut self, doc: Document, path: PathBuf) {
        let flattened = !self.adjustments && doc.layers.iter().any(zyme_format::Layer::is_adjustment);
        let doc = if flattened { piece::flattened(&doc) } else { doc };
        self.clear((doc.width, doc.height));
        self.piece.open(doc, (!flattened).then_some(path));
    }

    /// Mirror duplicate (`Piece::mirror_duplicate`): flipped, linked
    /// copies of the current layer across the axis, one undo step, and
    /// Mirror on. Not during a press.
    pub fn mirror_duplicate(&mut self) -> bool {
        !self.pressing() && self.piece.mirror_duplicate()
    }

    /// Moves layer `from` to `to` in the stack, and the other selected
    /// layers with it if it's one of them (`Piece::move_layers`): a layer
    /// row dragged up or down the list. One undo step; not during a press.
    pub fn move_layer(&mut self, from: usize, to: usize) -> bool {
        !self.pressing() && self.piece.move_layers(from, to)
    }

    /// Deletes the selected layers (`Piece::delete_layers`). One undo
    /// step; not during a press.
    pub fn delete_layers(&mut self) -> bool {
        !self.pressing() && self.piece.delete_layers()
    }

    /// Duplicates the selected layers (`Piece::duplicate_layers`). One
    /// undo step; not during a press.
    pub fn duplicate_layers(&mut self) -> bool {
        !self.pressing() && self.piece.duplicate_layers()
    }

    /// Copy ([189]): the selected layers whole, or with a selection what
    /// it selects of the current layer (`Piece::copied`), for the app to
    /// keep and `paste`. Empty during a press or with nothing to copy.
    pub fn copy(&self) -> Vec<zyme_format::Layer> {
        if self.pressing() { Vec::new() } else { self.piece.copied(self.selection.as_ref()) }
    }

    /// Paste ([189]): `layers` as new layers above the current one, in
    /// place (`Piece::paste`). One undo step; not during a press.
    pub fn paste(&mut self, layers: &[zyme_format::Layer]) -> bool {
        !self.pressing() && self.piece.paste(layers)
    }

    /// The canvas point (whole pixels) under the view's point (`x`, `y`),
    /// where a drop there lands (`drop_layers`).
    pub fn drop_point(&self, x: f32, y: f32) -> (i32, i32) {
        let (x, y) = self.camera.to_canvas(x, y);
        (x.floor() as i32, y.floor() as i32)
    }

    /// Pictures dropped on the view land as new layers at canvas point
    /// `at` (`Piece::drop_layers`, [116]). One undo step; not during a
    /// press.
    pub fn drop_layers(&mut self, pictures: Vec<Dropped>, at: (i32, i32)) -> bool {
        !self.pressing() && self.piece.drop_layers(pictures, at)
    }

    /// Moves the current layer up, down, to the top or to the bottom of the
    /// stack (`Piece::arrange`). One undo step; not during a press.
    pub fn arrange(&mut self, arrange: Arrange) -> bool {
        !self.pressing() && self.piece.arrange(arrange)
    }

    /// Merge down, Merge selected, Merge visible or Flatten image
    /// (`Piece::merge`, [103]). One undo step; not during a press.
    pub fn merge(&mut self, merge: Merge) -> bool {
        !self.pressing() && self.piece.merge(merge)
    }

    /// The whole document becomes `layer` alone (`Piece::replace_with`,
    /// Z's Deeper, [469]). One undo step; not during a press.
    pub fn replace_with(&mut self, layer: zyme_format::Layer) -> bool {
        !self.pressing() && self.piece.replace_with(layer)
    }

    /// Switches Mirror on or off. Not during a press. True if it changed.
    pub fn set_mirror(&mut self, on: bool) -> bool {
        !self.pressing() && self.piece.set_mirror_on(on)
    }

    /// Mirror's guide while it's on: whether a line runs up and down the
    /// canvas's middle, and whether one runs across it.
    pub fn mirror_guide(&self) -> (bool, bool) {
        let mirror = self.piece.mirror;
        if mirror.on { mirror.axis.lines() } else { (false, false) }
    }

    /// Cut to a new layer, masked (`Piece::cut_masked`): Z's Cut. Not
    /// during a press, or with nothing selected.
    pub fn cut_masked(&mut self) -> bool {
        !self.pressing() && self.selection.as_ref().is_some_and(|selection| self.piece.cut_masked(selection))
    }

    /// What Export as PNG writes: the selection's part of the current
    /// layer, or with nothing selected the whole layer, trimmed to what
    /// shows at the layer's own resolution (`selection::part`). `None`
    /// with no layer or nothing showing.
    pub fn part(&self) -> Option<RgbaImage> {
        let layer = self.piece.layer()?;
        selection::part(&layer.shown(), (layer.props.x, layer.props.y), self.selection.as_ref())
    }

    /// The marching ants at the zoom now: the dash length, in canvas
    /// pixels, and the two sets of dashes as path commands in canvas
    /// pixels (`Selection::ants`); empty with nothing selected.
    pub fn ants(&self) -> (u32, [String; 2]) {
        let dash = selection::dash(self.camera.zoom());
        (dash, self.selection.as_ref().map(|selection| selection.ants(dash)).unwrap_or_default())
    }

    /// The ants' dash length at the zoom now (`ants`), for the view to
    /// know whether the ones it has still fit.
    pub fn ants_dash(&self) -> u32 {
        selection::dash(self.camera.zoom())
    }

    /// Undoes the last step, unless undo is off, there's none, or a press
    /// is under way (a gesture, a pan or a brush resize). True when the
    /// piece changed. Nothing is spent or given back.
    pub fn undo(&mut self) -> bool {
        let undone = !self.pressing() && self.piece.undo();
        // Undoing a Canvas size puts the camera back on the old size.
        self.follow_size();
        undone
    }

    /// Redoes the last step undone, as `undo`.
    pub fn redo(&mut self) -> bool {
        let redone = !self.pressing() && self.piece.redo();
        self.follow_size();
        redone
    }

    /// A press of any kind is under way (a gesture, a pan or a brush
    /// resize).
    pub fn pressing(&self) -> bool {
        self.stroke.is_some() || self.pan.is_some() || self.resize.is_some()
    }

    /// A gesture of the tool's is under way (not a pan or a brush resize).
    pub fn stroking(&self) -> bool {
        self.stroke.is_some()
    }

    /// A warp node is being dragged.
    pub fn warping(&self) -> bool {
        matches!(self.stroke, Some(Stroke::Warp { .. }))
    }

    /// A pan is under way.
    pub fn panning(&self) -> bool {
        self.pan.is_some()
    }

    /// A Shift + drag brush resize is under way: where it holds the ring, on
    /// the screen.
    pub fn resizing(&self) -> Option<(f32, f32)> {
        self.resize.as_ref().map(|resize| resize.at)
    }

    /// A press is under way and hasn't marked anything yet: a pan, a brush
    /// resize, a move or a layer resize (both free, and nothing's resampled
    /// before the release), or a warp that hasn't bent. A brush marks at its
    /// press, so its stroke never is.
    pub fn abandonable(&self) -> bool {
        self.pan.is_some()
            || self.resize.is_some()
            || self.outline.is_some()
            || self.placement.is_some()
            || matches!(
                self.stroke,
                Some(
                    Stroke::Move { .. }
                        | Stroke::Scale { .. }
                        | Stroke::Pose(_)
                        | Stroke::Warp { bent: false, .. }
                        | Stroke::Wand { .. }
                        | Stroke::Quick { .. }
                )
            )
    }

    /// A warp or a layer resize is being dragged, so the current layer may
    /// hold its preview, not its pixels, until the release: a save waits.
    pub fn previewing(&self) -> bool {
        matches!(self.stroke, Some(Stroke::Warp { bent: true, .. } | Stroke::Scale { .. } | Stroke::Pose(_)))
    }

    /// Esc during a press that hasn't marked: it's abandoned, and what it
    /// moved goes back where the press found it (the view, the size, the
    /// layer). The rest of the drag reaches nothing, and its release spends
    /// nothing. An outline being drawn (a polygon's too) is cancelled, and
    /// the selection stays as it was.
    pub(crate) fn back_out(&mut self) {
        if !self.abandonable() {
            return;
        }
        if self.outline.take().is_some() && matches!(self.stroke, Some(Stroke::Outline)) {
            self.stroke = None;
            return;
        }
        // A shape's press goes back to how it found the placement; with
        // no press, the placement is dropped.
        match self.stroke.take() {
            Some(Stroke::Place { grab: Grab::Out, before, .. }) => return self.placement = before,
            Some(Stroke::Place { start, .. }) => {
                if let Some(placement) = &mut self.placement {
                    placement.frame = start;
                }
                return;
            }
            other => self.stroke = other,
        }
        if self.stroke.is_none() && self.pan.is_none() && self.resize.is_none() && self.placement.take().is_some() {
            return;
        }
        // A region tool's press touched nothing of the piece; Quick's
        // preview goes back to the selection the press found.
        match self.stroke.take() {
            Some(Stroke::Wand { .. }) => return,
            Some(Stroke::Quick { before, .. }) => return self.set_selection(before.and_then(Selection::new)),
            other => self.stroke = other,
        }
        if let Some((_, origin)) = self.pan.take() {
            self.camera.pan(origin, 0.0, 0.0);
        }
        if let Some(resize) = self.resize.take() {
            self.settings_mut().size = resize.from;
        }
        // The layers go back as they were, not as a preview showed them.
        self.piece.end_overlay();
        self.recall();
        self.held_outside = None;
        match self.stroke.take() {
            Some(Stroke::Move { starts, .. }) => {
                for (index, start) in starts {
                    let old = self.piece.rect_of(index);
                    if let Some(layer) = self.piece.doc.layers.get_mut(index) {
                        (layer.props.x, layer.props.y) = start;
                    }
                    self.piece.touch(old.union(self.piece.rect_of(index)));
                }
                // Twins that followed go back with it.
                self.piece.follow_twins();
            }
            // A node taken but not moved: the lattice stays as it was.
            Some(Stroke::Warp { bend, .. }) => self.piece.keep_bend(bend),
            // The layer as the press found it, byte for byte, and its warp.
            Some(Stroke::Scale { start, source, bend, mask, .. }) => self.unscale(start, source, bend, mask),
            Some(Stroke::Pose(posing)) => self.unpose(*posing),
            _ => {}
        }
        self.piece.drop_below();
        // Put back as it was, so a step only if something didn't go back.
        self.piece.end_step();
    }

    /// Puts the current layer back as a resize's press found it: `source`
    /// at `start`, with its mask and its kept warp.
    fn unscale(&mut self, start: Rect, source: RgbaImage, bend: Option<Bend>, mask: Option<zyme_format::Mask>) {
        let old = self.piece.layer_rect();
        if let Some(layer) = self.piece.layer_mut() {
            layer.set_pixels(source);
            layer.mask = mask;
            (layer.props.x, layer.props.y) = (start.x0, start.y0);
        }
        self.piece.repixeled();
        if let Some(bend) = bend {
            self.piece.keep_bend(bend);
        }
        self.piece.touch(old.union(start));
    }

    /// Puts the layers back as a turn's or distort's press found them:
    /// their pixels, masks and corners, and their kept poses or warps.
    fn unpose(&mut self, posing: Posing) {
        for member in posing.members {
            let Posed { index, pose, kept, held, at, mask, bend, .. } = member;
            let old = self.piece.rect_of(index);
            let pixels = match held {
                Some(pixels) => pixels,
                None => pose.source.clone(),
            };
            let back = Rect::sized(at.0, at.1, pixels.width(), pixels.height());
            if let Some(layer) = self.piece.doc.layers.get_mut(index) {
                layer.set_pixels(pixels);
                layer.mask = mask;
                (layer.props.x, layer.props.y) = at;
            }
            self.piece.repixeled_at(index);
            if kept {
                self.piece.keep_pose_at(index, pose);
            } else if let Some(bend) = bend {
                self.piece.keep_bend_at(index, bend);
            }
            self.piece.touch(old.union(back));
        }
    }

    /// The current tool's settings for a stroke that starts now, with the
    /// size in canvas pixels: the one place the zoom is divided out, so a
    /// stroke's footprint on screen is the ring at its press, at any zoom.
    /// The stroke keeps them to its release.
    pub(crate) fn stroke_settings(&self) -> Settings {
        let settings = self.settings();
        Settings { size: settings.size / self.camera.zoom(), ..settings }
    }

    /// A press at (`x`, `y`) in canvas pixels, for the tool in hand: the
    /// start of a gesture. Not screen points: the window's pointer goes
    /// through `pointer_down`, which turns it with `Camera::to_canvas`
    /// first. Ctrl/Cmd counts as held if the hand has it.
    pub fn press(&mut self, x: f32, y: f32) -> Pressed {
        self.press_with(x, y, self.hand.control())
    }

    /// A press at (`x`, `y`) in canvas pixels with Mod (`command`) held or
    /// not: it matters only to a tool that makes selections.
    pub(crate) fn press_with(&mut self, x: f32, y: f32, command: bool) -> Pressed {
        match self.tool.kind() {
            Kind::Marquee | Kind::Lasso => return self.press_outline(x, y, command),
            Kind::Quick | Kind::Wand => return self.press_region(x, y, command),
            Kind::Shape => return self.press_shape(x, y),
            _ => {}
        }
        if self.piece.layer().is_none() {
            return Pressed::NoLayer;
        }
        if !self.budget.can_use(self.tool) {
            return Pressed::Spent;
        }
        let kind = self.tool.kind();
        // Move and Warp don't apply to an adjustment layer ([133]).
        if self.piece.on_adjustment() && matches!(kind, Kind::Move | Kind::Warp) {
            return Pressed::Missed;
        }
        // With its handles put away, Move does nothing ([385], the
        // author's ruling of 23 November 2026): it's the tool in hand when
        // nothing is happening, so a click or a drag then neither moves a
        // layer nor makes an undo step. Only a double-click on a layer
        // shows them again (`double_click`); a pan never reaches here.
        if kind == Kind::Move && self.handles_hidden {
            return Pressed::Missed;
        }
        // The mask Brush paints a targeted mask and nothing else ([153]).
        if kind == Kind::Brush && !self.piece.on_mask() {
            return Pressed::Missed;
        }
        // A brush on a targeted mask paints the mask, not the pixels; on
        // an adjustment layer it always does ([133]).
        let on_mask = kind.is_brush() && self.piece.on_mask();
        // Move works on every selected layer at once ([102]); the rest work
        // on the current layer alone.
        let group = kind == Kind::Move && self.piece.grouped();
        // With undo on, the layer as the press finds it, before it grows.
        if group {
            self.piece.begin_group_step();
        } else if kind.is_brush() {
            // A brush keeps what it changes itself, as it reaches it ([180]).
            self.piece.begin_stroke_step();
        } else {
            self.piece.begin_step();
        }
        // Where the stroke meets the picture, before a grow covers the
        // canvas: a press off it still works once a dab reaches it ([246]).
        self.meets = self.piece.layer_rect();
        self.touched = false;
        // A brush on the pixels paints what shows: the layer's own
        // adjustment goes into them first, so the stroke never runs on an
        // adjusted layer ([172]). A mask stroke leaves it live.
        if kind.is_brush() && !on_mask {
            self.piece.bake_adjust();
        }
        if on_mask {
            // The mask lines up with the pixels; it never needs the canvas.
            self.piece.cover_mask();
        } else if kind.reaches_the_canvas() {
            // Smudge and Blur reach the whole canvas: the layer grows to
            // cover it for the stroke, and is trimmed at the release.
            self.piece.grow_to_canvas();
        }
        // A brush changes the layer's pixels: its kept warp ends, even if
        // this stroke happens to change none.
        if kind.is_brush() {
            self.piece.unbend();
        }
        let settings = self.stroke_settings();
        let tip = if kind.takes_tip() { self.scaled_tip(settings.size) } else { None };
        let Some(layer) = self.piece.layer() else { return Pressed::NoLayer };
        self.mask_stroke = layer.mask.as_ref().filter(|_| on_mask).map(|mask| mask::proxy(mask.pixels()));
        let pixels = self.mask_stroke.as_ref().unwrap_or(layer.pixels());
        // Confined, a stroke on the pixels keeps inside the selection: what
        // it reaches outside goes back to the pixels as they are now.
        let confines = self.confined && kind.is_brush() && !on_mask && self.selection.is_some();
        self.held_outside = confines.then(|| layer.pixels().clone());
        // On a mask Erase hides, as black does ([153]); off one it takes
        // the pixels' alpha away.
        let erase = if on_mask { Effect::Flat(mask::CONCEAL) } else { Effect::Erase };
        // The kept source ([434]), if it's this layer's as it lies now.
        let current = self.piece.current();
        let source = self.source.as_ref().filter(|source| {
            !on_mask
                && Some(source.index) == current
                && source.corner == (layer.props.x, layer.props.y)
                && source.pixels.dimensions() == layer.pixels().dimensions()
        });
        // Noise's grain: the kept source's, or a new one for the stroke.
        let cell = self.grain;
        let grain = || Effect::Noise { seed: source.map_or_else(|| fastrand::u64(..), |source| source.seed), cell };
        let source = source.map(|source| Arc::clone(&source.pixels));
        // A revealing brush's stroke, its dynamics' randomness seeded here
        // ([286]), as Smudge's jitter is.
        let reveal = |pixels: &RgbaImage, effect: Effect| {
            Stroke::Reveal(Reveal::begin(pixels, effect, settings, tip.clone(), fastrand::u64(..), source.clone()))
        };
        self.stroke = match kind {
            Kind::Move => self.grip(x, y, command).or_else(|| {
                let starts = self.piece.gesture_layers().into_iter().map(|index| (index, self.piece.rect_of(index)));
                let starts = starts.map(|(index, rect)| (index, (rect.x0, rect.y0))).collect();
                Some(Stroke::Move { from: (x, y), starts, click: true })
            }),
            Kind::Blur => Some(reveal(pixels, Effect::Blur(settings.radius))),
            // Noise lays grain, on a mask as on pixels ([153]): a texture
            // of its own, never the way to paint a mask back.
            Kind::Noise => Some(reveal(pixels, grain())),
            Kind::Erase => Some(reveal(pixels, erase)),
            // Or, while an app softens ([442]), its blur, half the dab's
            // radius, on a mask only.
            Kind::Brush if self.soften && on_mask => {
                Some(reveal(pixels, Effect::Soften((settings.size / 4.0).max(1.0))))
            }
            Kind::Brush => Some(reveal(pixels, Effect::Flat(self.greys.paint()))),
            Kind::Smudge => Some(Stroke::Smudge(Smudge::begin(settings, pixels.dimensions(), fastrand::u64(..)))),
            Kind::Warp => self.grab(x, y),
            Kind::Marquee | Kind::Lasso | Kind::Quick | Kind::Wand | Kind::Shape => None,
        };
        if self.stroke.is_none() {
            self.piece.end_step();
            return Pressed::Missed;
        }
        // A blur reaches as far past the picture as it spreads its edge.
        if let Some(Stroke::Reveal(reveal)) = &self.stroke {
            self.meets = self.meets.grown(reveal.spread());
        }
        // Every tool but a group's Move changes only the current layer, so
        // the ones under it stay flat for the whole gesture; a group's Move
        // keeps those under its lowest layer flat ([162]). A Move keeps the
        // ones over what it moves flat too, as one picture laid on top.
        if group {
            self.piece.hold_group();
        } else {
            self.piece.hold_below();
        }
        // A Move, resize, turn, distort or warp is shown at the view's
        // pixels over pictures of what's below and above it, and flattened
        // once at the release ([179]); where it can't be, its frames
        // flatten from `below`, with what's above as one picture.
        let eager = matches!(self.stroke, Some(Stroke::Move { .. }));
        let overlaid = matches!(kind, Kind::Move | Kind::Warp) && self.piece.hold_overlay(eager);
        if kind == Kind::Move && !overlaid {
            self.piece.hold_above();
        }
        if kind.is_brush() {
            self.drag(x, y);
        }
        Pressed::Started
    }

    /// A brush stroke's step gets the pixels it reached, as the press found
    /// them, from the stroke's own tiles (`Piece::begin_stroke_step`). Not
    /// a stroke on a mask: that works the mask's stand-in, and the pixels
    /// never change.
    fn recall(&mut self) {
        if self.mask_stroke.is_some() || !self.piece.deferred() {
            return;
        }
        let Some(layer) = self.piece.layer() else { return };
        let original = match &self.stroke {
            Some(Stroke::Reveal(reveal)) => reveal.original(layer.pixels()),
            Some(Stroke::Smudge(smudge)) => smudge.original(layer.pixels()),
            _ => return,
        };
        self.piece.recall(original);
    }

    /// The gesture goes on to (`x`, `y`) in canvas pixels, as `press` takes
    /// them (`pointer_moved` turns a screen point first).
    pub fn drag(&mut self, x: f32, y: f32) {
        // Shift as it is now, for a corner's aspect: it can change mid-drag.
        let keep = self.shift.held();
        // An outline follows the drag, or between a polygon's clicks the
        // pointer, and the piece doesn't move.
        if matches!(self.stroke, Some(Stroke::Outline) | None) {
            let step = 1.0 / self.camera.zoom();
            let pressed = self.stroke.is_some();
            if let Some(outline) = &mut self.outline {
                // The magnetic lasso follows the pointer pressed or not.
                if let Some(magnetic) = outline.as_magnetic() {
                    magnetic.follow((x, y), step, self.lasso.magnet);
                } else if pressed {
                    outline.to(x, y, keep, step);
                } else {
                    outline.hover(x, y);
                }
            }
            return;
        }
        if let Some(Stroke::Place { grab, from, start, .. }) = &self.stroke {
            let (grab, from, start) = (*grab, *from, *start);
            if let Some(placement) = &mut self.placement {
                placement.frame = match (grab, &self.framed) {
                    (Grab::Scale(handle), Some(framing)) => {
                        placement.frame.framed(&start, handle, from, (x, y), framing)
                    }
                    (Grab::Out, _) => Frame::dragged_out(placement.stencil.aspect(), from, (x, y), keep),
                    (Grab::Move, _) => start.moved(x - from.0, y - from.1),
                    (Grab::Scale(handle), None) => start.scaled(handle, from, (x, y), keep),
                    (Grab::Turn, _) => start.turned(from, (x, y), keep),
                };
            }
            return;
        }
        match &mut self.stroke {
            Some(Stroke::Quick { grow, stale, .. }) => {
                *stale |= grow.to(x, y);
                return;
            }
            Some(Stroke::Wand { .. }) => return,
            _ => {}
        }
        if matches!(self.stroke, Some(Stroke::Reveal(_))) {
            return self.reveal(Some((x, y)));
        }
        let Some(stroke) = &mut self.stroke else { return };
        let Some(layer) = self.piece.layer_mut() else { return };
        let origin = (layer.props.x, layer.props.y);
        let (lx, ly) = (x - origin.0 as f32, y - origin.1 as f32);
        match stroke {
            Stroke::Reveal(_) => {}
            // On a mask, the stroke works its stand-in, and what changed
            // is copied into the mask.
            Stroke::Smudge(smudge) => {
                let changed = match (&mut self.mask_stroke, &mut layer.mask) {
                    (Some(proxy), Some(mask)) => {
                        let changed = smudge.to(proxy, lx, ly);
                        mask::copy_back(proxy, mask.pixels_mut(), changed);
                        changed
                    }
                    _ => {
                        let changed = smudge.to(layer.pixels_mut(), lx, ly);
                        confine(layer, self.held_outside.as_ref(), self.selection.as_ref(), changed);
                        changed
                    }
                };
                self.touched |= !changed.offset(origin.0, origin.1).intersect(self.meets).is_empty();
                self.piece.touch_layer(changed);
            }
            // Every layer it moves, by the same amount.
            Stroke::Move { from, starts, click } => {
                let reach = outline::CLICK / self.camera.zoom();
                if (x - from.0).abs() >= reach || (y - from.1).abs() >= reach {
                    *click = false;
                }
                let by = ((x - from.0).round() as i32, (y - from.1).round() as i32);
                let mut moved = false;
                for &(index, start) in starts.iter() {
                    let to = (start.0 + by.0, start.1 + by.1);
                    let old = self.piece.rect_of(index);
                    let Some(layer) = self.piece.doc.layers.get_mut(index) else { continue };
                    if to != (layer.props.x, layer.props.y) {
                        (layer.props.x, layer.props.y) = to;
                        self.piece.touch(old.union(self.piece.rect_of(index)));
                        moved = true;
                    }
                }
                if moved {
                    self.piece.unsaved = true;
                    // With Mirror on, the twins move with them, live.
                    self.piece.follow_twins();
                }
            }
            // Only the corners move here; the frame draws them.
            Stroke::Pose(posing) => {
                let now = match posing.take {
                    Take::Turn => Some(transform::turned(&posing.start, posing.from, (x, y), keep)),
                    Take::Corner(corner) => {
                        let (dx, dy) = (x - posing.from.0, y - posing.from.1);
                        transform::distorted(&posing.start, corner, dx, dy, keep)
                    }
                    Take::Scale(handle) => {
                        let start = transform::bounds(&posing.start);
                        let (dx, dy) = (x - posing.from.0, y - posing.from.1);
                        Some(transform::rect_corners(handle.drag(start, dx, dy, keep)))
                    }
                };
                if let Some(now) = now.filter(|now| *now != posing.to) {
                    (posing.to, posing.stale) = (now, true);
                }
            }
            // Only the rectangle moves here; the frame draws it.
            Stroke::Scale { handle, from, start, to, stale, .. } => {
                let now = handle.drag(*start, x - from.0, y - from.1, keep);
                if now != *to {
                    (*to, *stale) = (now, true);
                }
            }
            // Only the node moves here; the frame draws the bend, once for
            // every move that came before it.
            Stroke::Warp { node, bend, at, bent, stale, .. } => {
                bend.lattice.set(*node, x - at.0 as f32, y - at.1 as f32);
                (*bent, *stale) = (true, true);
            }
            Stroke::Outline | Stroke::Wand { .. } | Stroke::Quick { .. } | Stroke::Place { .. } => {}
        }
    }

    /// A revealing brush's stroke goes on to `to` in canvas pixels, or
    /// with `None` lays its last stretch: its dabs follow a curve through
    /// the pointer's samples, a sample behind, so the release has one
    /// stretch still to lay ([286]). On a mask, the stroke works its
    /// stand-in, and what changed is copied into the mask.
    fn reveal(&mut self, to: Option<(f32, f32)>) {
        let Some(Stroke::Reveal(reveal)) = &mut self.stroke else { return };
        let Some(layer) = self.piece.layer_mut() else { return };
        let origin = (layer.props.x, layer.props.y);
        let mut step = |pixels: &mut RgbaImage| match to {
            Some((x, y)) => reveal.to(pixels, x - origin.0 as f32, y - origin.1 as f32),
            None => reveal.finish(pixels),
        };
        let changed = match (&mut self.mask_stroke, &mut layer.mask) {
            (Some(proxy), Some(mask)) => {
                let changed = step(proxy);
                mask::copy_back(proxy, mask.pixels_mut(), changed);
                changed
            }
            _ => {
                let changed = step(layer.pixels_mut());
                confine(layer, self.held_outside.as_ref(), self.selection.as_ref(), changed);
                changed
            }
        };
        self.touched |= !changed.offset(origin.0, origin.1).intersect(self.meets).is_empty();
        self.piece.touch_layer(changed);
    }

    /// The camera moved: a warp or a layer resize being dragged draws only
    /// what's in the view, so it's drawn again for the new one. True when
    /// that asks for a frame.
    pub fn view_moved(&mut self) -> bool {
        match &mut self.stroke {
            Some(Stroke::Warp { stale, bent: true, .. }) => *stale = true,
            Some(Stroke::Scale { stale, .. }) => *stale = true,
            Some(Stroke::Pose(posing)) => posing.stale = true,
            _ => return false,
        }
        !std::mem::replace(&mut self.frame_due, true)
    }

    /// A pointer move during a gesture. Moving the layer or stamping is cheap
    /// and happens for every move, so strokes stay continuous; flattening
    /// what changed is not (tens of milliseconds), and the moves come faster
    /// than that. So the flatten waits for the next turn of the event loop
    /// and runs once for every move that arrived before it, drawing only the
    /// last position. True for the first move since the last frame, when the
    /// caller asks for that frame.
    pub fn moved(&mut self, x: f32, y: f32) -> bool {
        self.drag(x, y);
        !std::mem::replace(&mut self.frame_due, true)
    }

    /// The frame `moved` asked for: everything changed since the last one,
    /// flattened once, and the view as the camera has it now ([178]).
    pub fn frame(&mut self) -> Option<Shown> {
        self.frame_due = false;
        let started = perf::start();
        self.preview_quick();
        self.preview_warp();
        self.preview_scale();
        self.preview_pose();
        perf::add(perf::Phase::Preview, started);
        self.redraw()
    }

    /// What changed flattened and the view as the camera has it, without a
    /// frame's previews: for a redraw outside a drag (a key's, an undo's,
    /// the camera's).
    pub fn redraw(&mut self) -> Option<Shown> {
        if let Some(sight) = self.sight() {
            self.piece.look(sight);
        }
        self.piece.redraw()
    }

    /// The screen's physical pixels per logical one (the window's scale
    /// factor), for the view's own pixels.
    pub fn set_scale(&mut self, scale: f32) {
        if scale > 0.0 {
            self.scale = scale;
        }
    }

    /// Where the camera has the canvas, in the view's physical pixels, once
    /// the view has a size.
    pub fn sight(&self) -> Option<Sight> {
        let (width, height) = self.camera.view();
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        let (x, y) = self.camera.origin();
        let scale = self.scale;
        Some(Sight {
            origin: (x * scale, y * scale),
            zoom: self.camera.zoom() * scale,
            size: ((width * scale).round() as u32, (height * scale).round() as u32),
        })
    }

    /// What's under way, as the timing log names it (`perf`): a pan, a
    /// brush's size, a layer's resize, turn or move, a warp, or else the
    /// tool in hand, lower case.
    pub fn doing(&self) -> String {
        let named = match &self.stroke {
            _ if self.pan.is_some() => "pan",
            _ if self.resize.is_some() => "brush size",
            Some(Stroke::Scale { .. }) => "resize",
            Some(Stroke::Pose(_)) => "turn",
            Some(Stroke::Move { .. }) => "move",
            Some(Stroke::Warp { .. }) => "warp",
            _ => return format!("{:?}", self.tool.kind()).to_lowercase(),
        };
        named.to_owned()
    }

    /// Ends the gesture; it takes no point, the last `drag` is where it
    /// ends. A stroke that marked pixels (a brush stroke that reached the
    /// picture, wherever it was pressed, or a warp that bent) leaves the
    /// piece unsaved and spends one of its tool's; true for one.
    pub fn release(&mut self) -> bool {
        // An outline's press touched nothing of the piece: a marquee or a
        // freehand is done; a polygon stays open for its next click.
        if matches!(self.stroke, Some(Stroke::Outline)) {
            self.stroke = None;
            if !self.tracing() {
                self.finish_outline();
            }
            return false;
        }
        // Nor did a shape's: a new one too small to see is a click, which
        // leaves the placement there was.
        if let Some(Stroke::Place { grab, before, .. }) = self.stroke.take_if(|s| matches!(s, Stroke::Place { .. })) {
            let zoom = self.camera.zoom();
            let small = self.placement.as_ref().is_none_or(|placement| {
                let (width, height) = placement.frame.size;
                width * zoom < outline::CLICK && height * zoom < outline::CLICK
            });
            if grab == Grab::Out && small {
                self.placement = before;
            }
            return false;
        }
        // Nor did a region tool's.
        if matches!(self.stroke, Some(Stroke::Wand { .. } | Stroke::Quick { .. })) {
            if let Some(stroke) = self.stroke.take() {
                self.finish_region(stroke);
            }
            return false;
        }
        // A revealing brush's last stretch, up to where the pointer is.
        self.reveal(None);
        self.recall();
        self.piece.drop_below();
        // A layer grown for the stroke goes back to what it covers.
        self.piece.trim();
        self.mask_stroke = None;
        self.held_outside = None;
        let Some(stroke) = self.stroke.take() else { return false };
        let marked = match stroke {
            // A stroke whose dabs never reached the picture changed nothing,
            // and spends nothing ([246]).
            Stroke::Reveal(_) | Stroke::Smudge(_) => std::mem::take(&mut self.touched),
            Stroke::Warp { bent, bend, at, .. } => {
                if bent {
                    self.commit_warp(bend, at);
                } else {
                    self.piece.keep_bend(bend);
                }
                bent
            }
            Stroke::Scale { start, source, bend, mask, mask_source, to, .. } => {
                self.commit_scale(start, (source, mask_source), (bend, mask), to);
                false
            }
            Stroke::Pose(posing) => {
                self.commit_pose(*posing);
                false
            }
            // A click where no layer shows puts Move's handles away
            // ([129]); the current layer stays current. Only a click: a
            // drag from there moves the layer while they show. The first
            // click of a double-click on a layer's pixels never hides
            // them, and the pick that follows shows them anyway.
            Stroke::Move { from, click, .. } => {
                if click && self.piece.layer_at(from.0, from.1).is_none() {
                    self.handles_hidden = true;
                }
                false
            }
            Stroke::Outline | Stroke::Wand { .. } | Stroke::Quick { .. } | Stroke::Place { .. } => false,
        };
        let recorded = self.piece.end_step();
        // A brush stroke that reached the picture and changed nothing is
        // still a step, for an app that records every stroke.
        if marked && !recorded && self.steps_every_stroke {
            self.piece.keep_unchanged_step();
        }
        if marked {
            self.budget.spend(self.tool);
            self.piece.unsaved = true;
        }
        marked
    }

    /// The lattice to show and where its origin sits on the canvas: the one
    /// being dragged, or, while a Warp tool is in hand and can still be used,
    /// the current layer's kept one, or an unbent one over it.
    fn lattice(&self) -> Option<(Lattice, (i32, i32))> {
        match &self.stroke {
            Some(Stroke::Warp { bend, at, .. }) => Some((bend.lattice.clone(), *at)),
            _ => match self.piece.layer().filter(|layer| !layer.is_adjustment()) {
                Some(layer) if self.handles && self.tool.kind() == Kind::Warp && self.budget.can_use(self.tool) => {
                    let corner = (layer.props.x, layer.props.y);
                    Some(match self.piece.bend() {
                        Some(bend) => (bend.lattice.clone(), (corner.0 + bend.from.0, corner.1 + bend.from.1)),
                        None => (Lattice::new(layer.pixels().width(), layer.pixels().height()), corner),
                    })
                }
                _ => None,
            },
        }
    }

    /// The corners to show as nodes and an outline, with Move in hand:
    /// those a turn or distort is dragging, or the kept pose's (a layer
    /// that's only its rectangle shows its handles alone).
    fn posed(&self) -> Option<Quad> {
        let shows = self.posing() || (self.transforms && !self.piece.grouped() && self.piece.pose().is_some());
        self.quad().filter(|_| shows)
    }

    /// The lattice's nodes, in canvas pixels; none when there's no lattice to
    /// show.
    pub fn nodes(&self) -> Vec<(f32, f32)> {
        if let Some(placement) = &self.placement {
            let mut nodes = placement.nodes(self.camera.zoom());
            // A frame has no edge handles: its corners, then the knob, if
            // it turns.
            if let Some(framing) = &self.framed {
                let knob = nodes.pop().filter(|_| !framing.upright);
                let corners = Handle::ALL.into_iter().zip(nodes).filter(|(handle, _)| handle.is_corner());
                nodes = corners.map(|(_, node)| node).chain(knob).collect();
            }
            return nodes;
        }
        if let Some(quad) = self.posed() {
            return Vec::from(quad);
        }
        let Some((lattice, at)) = self.lattice() else { return Vec::new() };
        lattice.nodes().iter().map(|&(x, y)| (x + at.0 as f32, y + at.1 as f32)).collect()
    }

    /// The lattice's lines along the bent surface, as path commands in
    /// canvas pixels; empty when there's no lattice to show.
    pub fn guides(&self) -> String {
        if let Some(placement) = &self.placement {
            let knob = !self.framed.is_some_and(|framing| framing.upright);
            return placement.guides(self.camera.zoom(), knob);
        }
        if let Some(quad) = self.posed() {
            let mut path = String::new();
            for (i, (x, y)) in quad.into_iter().chain([quad[0]]).enumerate() {
                let command = if i == 0 { 'M' } else { 'L' };
                path.push_str(&format!("{command} {x:.1} {y:.1} "));
            }
            return path;
        }
        let Some((lattice, at)) = self.lattice() else { return String::new() };
        let mut path = String::new();
        for line in lattice.guides() {
            for (i, (x, y)) in line.into_iter().enumerate() {
                let command = if i == 0 { 'M' } else { 'L' };
                path.push_str(&format!("{command} {:.1} {:.1} ", x + at.0 as f32, y + at.1 as f32));
            }
        }
        path
    }
}

/// What a layer resize's back-out puts back besides its pixels: the kept
/// warp and the mask as the press found them.
type Held = (Option<Bend>, Option<zyme_format::Mask>);

/// A confined stroke's step ([208], `Canvas::confined`): what it changed
/// of `layer` (`changed`, in the layer's pixels) kept inside `selection`,
/// the rest put back from `held`, the layer as the press found it. Nothing
/// when the stroke isn't confined.
fn confine(layer: &mut zyme_format::Layer, held: Option<&RgbaImage>, selection: Option<&Selection>, changed: Rect) {
    let (Some(held), Some(selection)) = (held, selection) else { return };
    let at = (layer.props.x, layer.props.y);
    selection::confine(layer.pixels_mut(), held, at, selection, changed);
}

/// A mask's stand-in, previewed at a smaller size, stretched back to the
/// layer's `width` × `height` and read back as a mask.
/// `source` through `layer`'s adjustment, as a flatten shows it, if it has
/// one: made once at a Move's press for its previews ([162]). `own`: the
/// source is the layer's pixels, whose kept adjusted pixels it copies.
fn through_adjust(layer: &zyme_format::Layer, source: &RgbaImage, own: bool) -> Option<RgbaImage> {
    if layer.props.is_plain() {
        return None;
    }
    if own {
        return Some(layer.adjusted().into_owned());
    }
    let mut stand = zyme_format::Layer::new(String::new(), source.clone());
    (stand.props.adjust, stand.props.filter) = layer.props.looks();
    Some(stand.adjusted().into_owned())
}

/// A Move's preview into `layer`: `preview` as its pixels, through its
/// adjustment already (`adjusted`, [162]) or not.
fn show_preview(layer: &mut zyme_format::Layer, preview: RgbaImage, adjusted: bool) {
    if adjusted {
        layer.set_adjusted_pixels(preview);
    } else {
        layer.set_pixels(preview);
    }
}

fn stand_in(preview: &RgbaImage, width: u32, height: u32) -> image::GrayImage {
    if preview.dimensions() == (width, height) {
        return mask::read_back(preview);
    }
    mask::read_back(&warp::enlarge(preview, width, height, RgbaImage::new(0, 0)))
}

/// `layer`'s mask's pixels become `pixels`, covering the layer's from its
/// corner; nothing without either.
fn set_mask(layer: &mut zyme_format::Layer, pixels: Option<image::GrayImage>) {
    if let (Some(mask), Some(pixels)) = (&mut layer.mask, pixels) {
        mask.set_pixels(pixels);
        (mask.x, mask.y) = (0, 0);
    }
}

#[cfg(test)]
mod tests;
