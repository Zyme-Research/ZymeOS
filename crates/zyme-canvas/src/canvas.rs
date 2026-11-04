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
use crate::mask;
use crate::mirror::Flip;
use crate::outline::{self, Finish, Lasso, Marquee, Outline, Trace};
use crate::piece::{self, Anchor, Arrange, Dropped, Merge, Piece};
use crate::rect::Rect;
use crate::region::{self, Grow, Quick, Sample, Wand};
use crate::reveal::{Effect, Reveal};
use crate::scale::{self, Handle};
use crate::selection::{self, Combine, Selection};
use crate::shapes::{Frame, Grab, Placement, Stencil};
use crate::smudge::Smudge;
use crate::tool::{Budget, Kind, Tool, Unlimited};
use crate::transform::{self, Grab as Take, Pose, Quad};
use crate::warp::{self, Bend, Lattice};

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
    stroke: Option<Stroke>,
    /// A redraw is waiting for the next turn of the event loop.
    frame_due: bool,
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
    /// Erase on a mask restores (paints white) rather than conceals.
    pub restore: bool,
    /// Move turns (just outside a corner) and distorts (Mod on a corner)
    /// the layer ([90], `transform`): off unless an app turns it on, so
    /// Promise's Move stays as it was.
    pub transforms: bool,
    /// Move picks a layer by a double-click on it, and a click where no
    /// layer shows puts its handles away ([129]): off unless an app turns
    /// it on, so Promise's Move stays as it was.
    pub picks: bool,
    /// Adjustment layers ([133]): Blur, Noise and HSV layers that change
    /// what's below them where their mask is painted
    /// (`add_adjustment`, `adjust_effect`), and a `.zyme` opened with them
    /// live (`open`). Off unless an app turns it on, so Promise stays as
    /// it was.
    pub adjustments: bool,
    /// A brush stroke on the current layer's mask: the mask as opaque grey
    /// (`mask::proxy`), which the stroke works and the mask is copied
    /// back from.
    mask_stroke: Option<RgbaImage>,
    /// Move's handles are put away ([129]): a click where no layer shows
    /// hides them, the current layer staying current; a press on a
    /// selected layer's pixels, a double-click's pick, or taking Move up
    /// again brings them back.
    handles_hidden: bool,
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
pub const FEATHER: f32 = 10.0;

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
            stroke: None,
            frame_due: false,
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
            restore: false,
            transforms: false,
            picks: false,
            adjustments: false,
            mask_stroke: None,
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

    /// Starts a new, empty piece `size` pixels, refitted, with no history
    /// (undo stays on or off). The tools keep their settings; the budget is
    /// the app's to reset.
    pub fn clear(&mut self, size: (u32, u32)) {
        let (undo, mirror) = (self.piece.undo_cap(), self.piece.mirror);
        self.piece = Piece::new(size.0, size.1);
        self.piece.set_undo(undo);
        // Mirror's switch and axis stay; the links were the old piece's.
        self.piece.mirror = mirror;
        self.stroke = None;
        self.pan = None;
        self.resize = None;
        self.outline = None;
        self.placement = None;
        self.mask_stroke = None;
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
        }
        self.tool = tool;
        // Taking Move up again, from another tool or from itself, brings
        // its handles back ([129]).
        self.handles_hidden = false;
        true
    }

    /// A double-click at the screen point (`x`, `y`) with Move in hand
    /// ([129], Photoshop's and Affinity's habit): the topmost layer that
    /// shows there (`Piece::layer_at`) becomes the current layer, alone
    /// (a multi-select gives way to it), with its handles shown. Where no
    /// layer shows it does nothing: its clicks already put the handles
    /// away. The view sends it after the second click's release, so no
    /// gesture is under way. True if a layer was picked.
    pub fn double_click(&mut self, x: f32, y: f32) -> bool {
        if !self.picks || self.tool.kind() != Kind::Move || self.pressing() || self.hand_out() {
            return false;
        }
        let (x, y) = self.camera.to_canvas(x, y);
        let Some(index) = self.piece.layer_at(x, y) else { return false };
        self.piece.choose(index);
        self.handles_hidden = false;
        true
    }

    /// Move's handles are put away by a click off every layer ([129]).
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
                settings.size = (settings.size + step).clamp(brush::MIN_SIZE, brush::MAX_SIZE);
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

    /// A new adjustment layer of `effect` ([133]) directly above the
    /// current layer, current after, its mask black so it changes nothing
    /// until a brush paints it in (`Piece::add_adjustment`). One undo
    /// step. Only with adjustment layers on, and not during a press.
    pub fn add_adjustment(&mut self, effect: zyme_format::Effect) -> bool {
        self.adjustments && !self.pressing() && self.piece.add_adjustment(effect)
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
    pub fn back_out(&mut self) {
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
    pub fn stroke_settings(&self) -> Settings {
        let settings = self.settings();
        Settings { size: settings.size / self.camera.zoom(), ..settings }
    }

    /// A press at (`x`, `y`) on the canvas, for the tool in hand: the start
    /// of a gesture. Ctrl/Cmd counts as held if the hand has it.
    pub fn press(&mut self, x: f32, y: f32) -> Pressed {
        self.press_with(x, y, self.hand.control())
    }

    /// A press at (`x`, `y`) on the canvas with Mod (`command`) held or not:
    /// it matters only to a tool that makes selections.
    pub fn press_with(&mut self, x: f32, y: f32, command: bool) -> Pressed {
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
        // A brush on a targeted mask paints the mask, not the pixels; on
        // an adjustment layer it always does ([133]).
        let on_mask = kind.is_brush() && self.piece.on_mask();
        // Move works on every selected layer at once ([102]); the rest work
        // on the current layer alone.
        let group = kind == Kind::Move && self.piece.grouped();
        // With undo on, the layer as the press finds it, before it grows.
        if group {
            self.piece.begin_group_step();
        } else {
            self.piece.begin_step();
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
        let Some(layer) = self.piece.layer() else { return Pressed::NoLayer };
        let settings = self.stroke_settings();
        self.mask_stroke = layer.mask.as_ref().filter(|_| on_mask).map(|mask| mask::proxy(mask.pixels()));
        let pixels = self.mask_stroke.as_ref().unwrap_or(layer.pixels());
        // On a mask, Erase conceals (black), or restoring shows (white).
        let erase = match (on_mask, self.restore) {
            (false, _) => Effect::Erase,
            (true, false) => Effect::Flat(mask::CONCEAL),
            (true, true) => Effect::Flat(mask::REVEAL),
        };
        // On an adjustment layer's mask, Noise paints the effect in
        // (white), as a paint brush would ([133]); Blur softens the mask's
        // edge and Smudge drags it, as on any mask.
        let noise =
            if self.piece.on_adjustment() { Effect::Flat(mask::REVEAL) } else { Effect::Noise(fastrand::u64(..)) };
        self.stroke = match kind {
            Kind::Move => self.grip(x, y, command).or_else(|| {
                let starts = self.piece.gesture_layers().into_iter().map(|index| (index, self.piece.rect_of(index)));
                let starts = starts.map(|(index, rect)| (index, (rect.x0, rect.y0))).collect();
                Some(Stroke::Move { from: (x, y), starts, click: true })
            }),
            Kind::Blur => Some(Stroke::Reveal(Reveal::begin(pixels, Effect::Blur(settings.radius), settings))),
            Kind::Noise => Some(Stroke::Reveal(Reveal::begin(pixels, noise, settings))),
            Kind::Erase => Some(Stroke::Reveal(Reveal::begin(pixels, erase, settings))),
            Kind::Smudge => Some(Stroke::Smudge(Smudge::begin(settings, fastrand::u64(..)))),
            Kind::Warp => self.grab(x, y),
            Kind::Marquee | Kind::Lasso | Kind::Quick | Kind::Wand | Kind::Shape => None,
        };
        if self.stroke.is_none() {
            self.piece.end_step();
            return Pressed::Missed;
        }
        // A press on a selected layer's pixels brings Move's handles back
        // ([129]); the hidden handles took no part in what it started.
        if kind == Kind::Move && self.handles_hidden {
            self.handles_hidden = !self.piece.selected().into_iter().any(|index| self.piece.shows_at(index, x, y));
        }
        // Every tool but a group's Move changes only the current layer, so
        // the ones under it stay flat for the whole gesture.
        if !group {
            self.piece.hold_below();
        }
        if kind.is_brush() {
            self.drag(x, y);
        }
        Pressed::Started
    }

    /// A Marquee or Lasso press at (`x`, `y`) on the canvas. Shift adds,
    /// Mod subtracts, both intersect, and without either the new outline
    /// replaces the selection. A polygon or magnetic lasso already open
    /// takes it as a click instead: on its first corner it closes, anywhere
    /// else it's a new corner (which the drag moves) or anchor. Needs no
    /// layer, but for the magnetic lasso, which reads its edges; never a
    /// step.
    fn press_outline(&mut self, x: f32, y: f32, command: bool) -> Pressed {
        if !self.budget.can_use(self.tool) {
            return Pressed::Spent;
        }
        let kind = self.tool.kind();
        // An outline open from before goes on only if it's still the mode.
        let open = kind == Kind::Lasso && matches!(self.lasso.trace, Trace::Polygon | Trace::Magnetic);
        if !open {
            self.outline = None;
        }
        let scale = 1.0 / self.camera.zoom();
        let reach = HANDLE_REACH * scale;
        if let Some(outline) = &mut self.outline {
            let closes = match outline.as_magnetic() {
                Some(magnetic) => magnetic.click((x, y), reach, scale, self.lasso.magnet),
                None => outline.click(x, y, reach),
            };
            if closes {
                self.finish_outline();
                return Pressed::Started;
            }
        } else {
            let shift = self.shift.held();
            let how = self.combining(command);
            self.outline = Some(match (kind, self.lasso.trace) {
                (Kind::Marquee, _) => Outline::marquee(self.marquee.shape, (x, y), how, shift),
                (_, Trace::Freehand) => Outline::freehand((x, y), how),
                (_, Trace::Polygon) => Outline::polygon((x, y), how),
                (_, Trace::Magnetic) => {
                    let Some(layer) = self.piece.layer() else { return Pressed::NoLayer };
                    let at = (layer.props.x, layer.props.y);
                    let sample = Sample::of(layer.pixels(), at, layer.mask.as_ref(), self.piece.size());
                    let edges = Arc::new(Edges::of(&sample));
                    Outline::magnetic(Magnetic::new(edges, (x, y), scale, self.lasso.magnet), how)
                }
            });
        }
        self.stroke = Some(Stroke::Outline);
        Pressed::Started
    }

    /// A Shape press at (`x`, `y`) on the canvas: on the placement's knob
    /// it turns it, on a handle it scales it, inside it moves it; anywhere
    /// else a new shape is dragged out, replacing it. Needs no layer, and
    /// a shape to drag out (`choose_stencil`); never a step.
    fn press_shape(&mut self, x: f32, y: f32) -> Pressed {
        if !self.budget.can_use(self.tool) {
            return Pressed::Spent;
        }
        let zoom = self.camera.zoom();
        let reach = HANDLE_REACH / zoom;
        if let Some(placement) = &self.placement
            && let Some(grab) = placement.frame.grab(x, y, reach, zoom)
        {
            self.stroke = Some(Stroke::Place { grab, from: (x, y), start: placement.frame, before: None });
            return Pressed::Started;
        }
        let Some(stencil) = &self.stencil else { return Pressed::Missed };
        let start = Frame::dragged_out(stencil.aspect(), (x, y), (x, y), false);
        let before = self.placement.replace(Placement { stencil: Arc::clone(stencil), frame: start });
        self.stroke = Some(Stroke::Place { grab: Grab::Out, from: (x, y), start, before });
        Pressed::Started
    }

    /// The shape the Shape tool drags out next; a shape already placed
    /// takes it too, keeping its frame.
    pub fn choose_stencil(&mut self, stencil: Arc<Stencil>) {
        if let Some(placement) = &mut self.placement {
            placement.stencil = Arc::clone(&stencil);
        }
        self.stencil = Some(stencil);
    }

    /// The shape the Shape tool drags out next.
    pub fn stencil(&self) -> Option<&Arc<Stencil>> {
        self.stencil.as_ref()
    }

    /// The shape on the canvas, not yet committed.
    pub fn placement(&self) -> Option<&Placement> {
        self.placement.as_ref()
    }

    /// A shape is placed on the canvas: Enter commits it, Esc drops it.
    pub fn placed(&self) -> bool {
        self.placement.is_some()
    }

    /// A shape is being dragged out, moved, scaled or turned.
    pub fn placing(&self) -> bool {
        matches!(self.stroke, Some(Stroke::Place { .. }))
    }

    /// Enter: the placed shape's mask meets the selection as `how` says
    /// (Shift adds, Mod subtracts, both intersect), and it's done. Not
    /// during a press. True if there was one.
    pub fn place(&mut self, how: Combine) -> bool {
        if self.pressing() {
            return false;
        }
        let Some(placement) = self.placement.take() else { return false };
        self.select(placement.mask(self.piece.size()), how);
        true
    }

    /// A Quick or Wand press at (`x`, `y`) on the canvas. Both read the
    /// current layer, so they need one. Wand selects at the release, met
    /// with the selection as the modifiers say (as Marquee's). Quick
    /// dabs here and grows as it's dragged; it adds (Shift is its
    /// default, and Shift + drag sizes it, as every brush), and with Mod
    /// subtracts. Never a step.
    fn press_region(&mut self, x: f32, y: f32, command: bool) -> Pressed {
        if !self.budget.can_use(self.tool) {
            return Pressed::Spent;
        }
        let Some(layer) = self.piece.layer() else { return Pressed::NoLayer };
        if self.tool.kind() == Kind::Wand {
            self.stroke = Some(Stroke::Wand { at: (x, y), how: self.combining(command) });
            return Pressed::Started;
        }
        let sample = Sample::of(layer.pixels(), (layer.props.x, layer.props.y), layer.mask.as_ref(), self.piece.size());
        let mut grow = Grow::new(&sample, self.quick.tolerance, self.stroke_settings().size / 2.0);
        grow.to(x, y);
        let before = self.selection.as_ref().map(|selection| selection.mask().clone());
        // Quick only adds or subtracts: the panel's Subtract, or Alt or Mod.
        let subtract = match self.combining(command) {
            Combine::Subtract => true,
            Combine::Replace | Combine::Add | Combine::Intersect => false,
        };
        let how = if subtract { Combine::Subtract } else { Combine::Add };
        self.stroke = Some(Stroke::Quick { grow: Box::new(grow), before, how, stale: true });
        self.preview_quick();
        Pressed::Started
    }

    /// Shows the Quick stroke's region so far, if it has grown: the
    /// selection the press found met with it, as the release will (hard,
    /// before the release closes and finishes it).
    fn preview_quick(&mut self) {
        let Some(Stroke::Quick { grow, before, how, stale }) = &mut self.stroke else { return };
        if !std::mem::take(stale) {
            return;
        }
        let mut mask = before.clone().unwrap_or_else(|| GrayImage::new(grow.grown().width(), grow.grown().height()));
        selection::combine(&mut mask, grow.grown(), *how);
        self.set_selection(Selection::new(mask));
    }

    /// A Quick or Wand press is done: its mask, finished as its tool's
    /// settings say, meets the selection.
    fn finish_region(&mut self, stroke: Stroke) {
        match stroke {
            Stroke::Wand { at, how } => {
                let Some(layer) = self.piece.layer() else { return };
                let at_canvas = (at.0.floor() as i32, at.1.floor() as i32);
                let sample =
                    Sample::of(layer.pixels(), (layer.props.x, layer.props.y), layer.mask.as_ref(), self.piece.size());
                if let Some(mask) = region::wand(&sample, at_canvas, self.wand.tolerance, self.wand.contiguous) {
                    self.select(region::finish(mask, self.wand.finish), how);
                }
            }
            Stroke::Quick { grow, before, how, .. } => {
                let made = grow.mask(self.quick.finish);
                let mut mask = before.unwrap_or_else(|| GrayImage::new(made.width(), made.height()));
                selection::combine(&mut mask, &made, how);
                self.set_selection(Selection::new(mask));
            }
            _ => {}
        }
    }

    /// The outline is done: filled, finished as its tool's settings say,
    /// and met with the selection. One too small to be a selection is a
    /// click, which deselects, unless a modifier was held.
    fn finish_outline(&mut self) {
        let Some(outline) = self.outline.take() else { return };
        self.stroke = None;
        if outline.is_click(self.camera.zoom()) {
            if outline.how == Combine::Replace && self.selection.is_some() {
                self.set_selection(None);
            }
            return;
        }
        let finish: Finish = if outline.is_marquee() { self.marquee.finish } else { self.lasso.finish };
        let mask = outline.mask(self.piece.size(), finish);
        self.select(mask, outline.how);
    }

    /// Enter: the polygon or magnetic lasso being clicked closes, as a
    /// click on its start does (the magnetic one's live wire is kept, and
    /// runs on back to the start along the edges if it's near). True if
    /// there was one.
    pub fn close_outline(&mut self) -> bool {
        if self.stroke.is_some() || !self.tracing() {
            return false;
        }
        let scale = 1.0 / self.camera.zoom();
        if let Some(magnetic) = self.outline.as_mut().and_then(Outline::as_magnetic) {
            magnetic.seal(scale, self.lasso.magnet);
        }
        self.finish_outline();
        true
    }

    /// Backspace: the magnetic lasso's last anchor comes off. True if one
    /// did; with only its start left, nothing does.
    pub fn unanchor(&mut self) -> bool {
        if self.stroke.is_some() {
            return false;
        }
        let scale = 1.0 / self.camera.zoom();
        self.outline
            .as_mut()
            .and_then(Outline::as_magnetic)
            .is_some_and(|magnetic| magnetic.unanchor(scale, self.lasso.magnet))
    }

    /// A polygon or magnetic lasso is open between its clicks: Enter
    /// closes it, and the pointer's moves reach it without a press.
    pub fn tracing(&self) -> bool {
        self.outline.as_ref().is_some_and(Outline::is_open)
    }

    /// A magnetic lasso is open: Backspace takes its last anchor off.
    pub fn anchoring(&self) -> bool {
        self.outline.as_ref().is_some_and(Outline::is_magnetic)
    }

    /// Drops an outline being drawn, as Esc does, unless a press is under
    /// way: for an app whose tool's mode changed under an open polygon.
    pub fn drop_outline(&mut self) -> bool {
        if self.pressing() {
            return false;
        }
        self.outline.take().is_some()
    }

    /// The outline being drawn, as ants (`Outline::dashes`), at the ants'
    /// dash length; empty when there's none.
    pub fn outline_dashes(&self) -> [String; 2] {
        let dash = self.ants_dash() as f32;
        match (&self.outline, &self.placement) {
            (Some(outline), _) => outline.dashes(dash),
            (None, Some(placement)) => placement.dashes(dash),
            (None, None) => Default::default(),
        }
    }

    /// Whether an outline is being drawn, or a shape is placed: either
    /// shows as ants of its own.
    pub fn outlining(&self) -> bool {
        self.outline.is_some() || self.placement.is_some()
    }

    /// A Warp press at (`x`, `y`) on the canvas: the node of the current
    /// layer's lattice it takes, its kept one or a fresh one over it, as a
    /// drag. A press away from every node is nothing, costs nothing, and
    /// leaves the lattice where it is.
    fn grab(&mut self, x: f32, y: f32) -> Option<Stroke> {
        let layer = self.piece.layer()?;
        let corner = (layer.props.x, layer.props.y);
        let from = self.piece.bend().map_or((0, 0), |bend| bend.from);
        let at = (corner.0 + from.0, corner.1 + from.1);
        let zoom = self.camera.zoom();
        let reach = HANDLE_REACH / zoom;
        let (lx, ly) = (x - at.0 as f32, y - at.1 as f32);
        let node = match self.piece.bend() {
            Some(bend) => bend.lattice.nearest(lx, ly, reach),
            None => Lattice::new(layer.pixels().width(), layer.pixels().height()).nearest(lx, ly, reach),
        }?;
        let bend = match self.piece.take_bend() {
            Some(bend) => bend,
            None => {
                let layer = self.piece.layer()?;
                let mut bend = Bend::new(layer.pixels().clone());
                let (width, height) = layer.pixels().dimensions();
                bend.mask = layer.mask.as_ref().map(|mask| mask::proxy(mask.covering(width, height).pixels()));
                bend
            }
        };
        let scale = zoom.min(1.0);
        let small = warp::shrink(&bend.source, scale);
        let mask_small = bend.mask.as_ref().and_then(|mask| warp::shrink(mask, scale));
        Some(Stroke::Warp { node, bend, at, scale, small, mask_small, bent: false, stale: false })
    }

    /// A Move press at (`x`, `y`) on the canvas: the handle of the current
    /// layer it takes, within 14 screen px, as a resize. With transforms
    /// on, Mod (`command`) on a corner of the layer distorts it, and a
    /// press just outside a corner (past the handles, within `TURN_REACH`
    /// screen px) turns it. Anywhere else it's a move.
    fn grip(&mut self, x: f32, y: f32, command: bool) -> Option<Stroke> {
        let start = self.grips()?;
        let zoom = self.camera.zoom();
        let handle = Handle::at(start, x, y, HANDLE_REACH / zoom);
        if let Some(quad) = self.quad().filter(|_| self.transforms) {
            let take = if command {
                transform::corner_at(&quad, x, y, HANDLE_REACH / zoom).map(Take::Corner)
            } else {
                (handle.is_none() && transform::turns_at(&quad, x, y, transform::TURN_REACH / zoom))
                    .then_some(Take::Turn)
            };
            if let Some(take) = take {
                return self.pose_stroke(take, (x, y), quad);
            }
        }
        let handle = handle?;
        // A group's handles resize its bounds, its layers mapped onto them.
        if self.piece.grouped() {
            return self.pose_stroke(Take::Scale(handle), (x, y), transform::rect_corners(start));
        }
        let layer = self.piece.layer()?;
        let source = layer.pixels().clone();
        let mask = layer.mask.clone();
        let mask_source =
            mask.as_ref().map(|mask| mask::proxy(mask.covering(source.width(), source.height()).pixels()));
        let bend = self.piece.take_bend();
        let scale = zoom.min(1.0);
        let small = warp::shrink(&source, scale);
        let mask_small = mask_source.as_ref().and_then(|mask| warp::shrink(mask, scale));
        Some(Stroke::Scale {
            handle,
            from: (x, y),
            start,
            source,
            bend,
            mask,
            mask_source,
            mask_small,
            scale,
            small,
            to: start,
            stale: false,
        })
    }

    /// A turn or distort's press: for each layer it maps (the current one,
    /// or a group's), its kept pose, or a fresh one of its pixels and mask
    /// as they are, and the source averaged down for the drag's previews.
    fn pose_stroke(&mut self, take: Take, from: (f32, f32), quad: Quad) -> Option<Stroke> {
        let scale = self.camera.zoom().min(1.0);
        let layers = self.piece.gesture_layers();
        let mut members = Vec::with_capacity(layers.len());
        for index in layers {
            let rect = self.piece.rect_of(index);
            let kept = self.piece.take_pose_at(index);
            let bend = if kept.is_none() { self.piece.take_bend_at(index) } else { None };
            let Some(layer) = self.piece.doc.layers.get(index) else { continue };
            let at = (layer.props.x, layer.props.y);
            let mask = layer.mask.clone();
            let start = match &kept {
                Some(pose) => transform::offset(&pose.corners, at.0 as f32, at.1 as f32),
                None => transform::rect_corners(rect),
            };
            let (pose, held) = match kept {
                Some(pose) => (pose, Some(layer.pixels().clone())),
                None => {
                    let source = layer.pixels().clone();
                    let (width, height) = source.dimensions();
                    let proxy = mask.as_ref().map(|mask| mask::proxy(mask.covering(width, height).pixels()));
                    (Pose::new(source, proxy), None)
                }
            };
            let small = transform::level(&pose.source, &start, scale);
            let mask_small = pose.mask.as_ref().and_then(|mask| transform::level(mask, &start, scale));
            members.push(Posed { index, start, kept: held.is_some(), pose, held, at, mask, bend, small, mask_small });
        }
        if members.is_empty() {
            return None;
        }
        Some(Stroke::Pose(Box::new(Posing { take, from, start: quad, to: quad, members, scale, stale: false })))
    }

    /// The current layer's four corners on the canvas, while Move is in
    /// hand: where a turn or distort under way has them, or its kept
    /// pose's, or its rectangle's.
    pub fn quad(&self) -> Option<Quad> {
        if let Some(Stroke::Pose(posing)) = &self.stroke {
            return Some(posing.to);
        }
        let rect = self.grips()?;
        // A group's are its bounds' ([102]): its layers' own poses stay
        // theirs.
        if self.piece.grouped() {
            return Some(transform::rect_corners(rect));
        }
        Some(match self.piece.pose() {
            Some(pose) => transform::offset(&pose.corners, rect.x0 as f32, rect.y0 as f32),
            None => transform::rect_corners(rect),
        })
    }

    /// The corners a turn or distort acts on, for the view's cursor, while
    /// transforms are on; none otherwise.
    pub fn corners(&self) -> Vec<(f32, f32)> {
        self.quad().filter(|_| self.transforms).map(Vec::from).unwrap_or_default()
    }

    /// A Mod press at (`x`, `y`) on the canvas would distort a corner of
    /// the current layer, not pan.
    pub fn distorts_at(&self, x: f32, y: f32) -> bool {
        self.transforms
            && self.budget.can_use(self.tool)
            && self
                .quad()
                .is_some_and(|quad| transform::corner_at(&quad, x, y, HANDLE_REACH / self.camera.zoom()).is_some())
    }

    /// Mod is held with transforms on and Move in hand, so a press on a
    /// corner distorts it (the view's cursor there says so).
    pub fn corner_mod(&self) -> bool {
        self.transforms && self.tool.kind() == Kind::Move && self.hand.control() && !self.hand.space()
    }

    /// A turn is being dragged (the view's cursor shows it).
    pub fn turning(&self) -> bool {
        matches!(&self.stroke, Some(Stroke::Pose(posing)) if posing.take == Take::Turn)
    }

    /// A turn or a distort is being dragged.
    pub fn posing(&self) -> bool {
        matches!(self.stroke, Some(Stroke::Pose(_)))
    }

    /// Flip horizontal (`across`) or vertical (`down`): the current layer
    /// flipped in place (`Piece::flip`). One undo step; not during a press.
    pub fn flip(&mut self, flip: Flip) -> bool {
        !self.pressing() && self.piece.flip(flip)
    }

    /// The current layer's bounds, where its handles are, while a Move tool
    /// is in hand: no other tool shows them or takes a press on them.
    pub fn grips(&self) -> Option<Rect> {
        // A group's are around all of its layers ([102]).
        let rect = self.piece.group_rect();
        // Put away by a click off every layer, they're none ([129]).
        let shown = self.tool.kind() == Kind::Move && !self.handles_hidden;
        (shown && self.piece.layer().is_some() && !rect.is_empty()).then_some(rect)
    }

    /// The handle being dragged, if a layer resize is under way.
    pub fn scaling(&self) -> Option<Handle> {
        match &self.stroke {
            Some(Stroke::Scale { handle, .. }) => Some(*handle),
            _ => None,
        }
    }

    /// The gesture goes on to (`x`, `y`) on the canvas.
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
                placement.frame = match grab {
                    Grab::Out => Frame::dragged_out(placement.stencil.aspect(), from, (x, y), keep),
                    Grab::Move => start.moved(x - from.0, y - from.1),
                    Grab::Scale(handle) => start.scaled(handle, from, (x, y), keep),
                    Grab::Turn => start.turned(from, (x, y), keep),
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
        let Some(stroke) = &mut self.stroke else { return };
        let Some(layer) = self.piece.layer_mut() else { return };
        let (lx, ly) = (x - layer.props.x as f32, y - layer.props.y as f32);
        match stroke {
            // On a mask, the stroke works its stand-in, and what changed
            // is copied into the mask.
            Stroke::Reveal(reveal) => {
                let changed = match (&mut self.mask_stroke, &mut layer.mask) {
                    (Some(proxy), Some(mask)) => {
                        let changed = reveal.to(proxy, lx, ly);
                        mask::copy_back(proxy, mask.pixels_mut(), changed);
                        changed
                    }
                    _ => reveal.to(layer.pixels_mut(), lx, ly),
                };
                self.piece.touch_layer(changed);
            }
            Stroke::Smudge(smudge) => {
                let changed = match (&mut self.mask_stroke, &mut layer.mask) {
                    (Some(proxy), Some(mask)) => {
                        let changed = smudge.to(proxy, lx, ly);
                        mask::copy_back(proxy, mask.pixels_mut(), changed);
                        changed
                    }
                    _ => smudge.to(layer.pixels_mut(), lx, ly),
                };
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

    /// Shows the warp being dragged, if its lattice has moved: the layer bent
    /// at the drag's display scale (`core/app-feel.md` §3.2, preview cheap,
    /// commit once), stretched back to full size to stand in the layer so it
    /// flattens with the rest, and shown as it is past the canvas's edge.
    /// It has the full warp's mesh and bounds, so the release changes only
    /// its sharpness. Only the part in the view is drawn.
    fn preview_warp(&mut self) {
        let Some(Stroke::Warp { bend, at, scale, small, mask_small, stale, .. }) = &mut self.stroke else { return };
        if !std::mem::take(stale) {
            return;
        }
        let seen = self.camera.seen().map(|[x0, y0, x1, y1]| {
            let (ax, ay) = (at.0 as f32, at.1 as f32);
            [x0 - ax, y0 - ay, x1 - ax, y1 - ay]
        });
        let (shown, (width, height), dx, dy) =
            warp::preview(small.as_ref().unwrap_or(&bend.source), &bend.lattice, *scale, seen);
        // The mask bends with the pixels, through the same mesh.
        let mask = bend.mask.as_ref().map(|mask| {
            let (shown, ..) = warp::preview(mask_small.as_ref().unwrap_or(mask), &bend.lattice, *scale, seen);
            stand_in(&shown, width, height)
        });
        let old = self.piece.layer_rect();
        let Some(layer) = self.piece.layer_mut() else { return };
        set_mask(layer, mask);
        if shown.dimensions() == (width, height) {
            // At full scale the preview is the warp itself.
            layer.set_pixels(shown);
            self.piece.repixeled();
        } else {
            let reuse = std::mem::take(layer.pixels_mut());
            layer.set_pixels(warp::enlarge(&shown, width, height, reuse));
            self.piece.repixeled_as(&shown);
        }
        if let Some(layer) = self.piece.layer_mut() {
            (layer.props.x, layer.props.y) = (at.0 + dx, at.1 + dy);
        }
        self.piece.touch(old.union(self.piece.layer_rect()));
    }

    /// Shows the layer resize being dragged, if its rectangle has moved: the
    /// layer resampled at the drag's display scale, only where the view is,
    /// stretched back to the new size to stand in the layer, as a warp drag
    /// shows its preview. The rectangle is the release's, so the release
    /// changes only its sharpness.
    fn preview_scale(&mut self) {
        let Some(Stroke::Scale { source, small, mask_source, mask_small, scale, to, stale, .. }) = &mut self.stroke
        else {
            return;
        };
        if !std::mem::take(stale) {
            return;
        }
        let to = *to;
        let (width, height) = ((to.x1 - to.x0) as u32, (to.y1 - to.y0) as u32);
        let shown = |full: u32| ((full as f32 * *scale).ceil() as u32).clamp(1, full);
        let (pw, ph) = (shown(width), shown(height));
        // The view, in the preview's own pixels, a pixel wider each way.
        let window = self.camera.seen().map(|[x0, y0, x1, y1]| {
            let at = |v: f32, from: i32, size: u32, full: u32| ((v - from as f32) * size as f32 / full as f32).max(0.0);
            [
                (at(x0, to.x0, pw, width).floor() as u32).saturating_sub(1),
                (at(y0, to.y0, ph, height).floor() as u32).saturating_sub(1),
                at(x1, to.x0, pw, width).ceil() as u32 + 1,
                at(y1, to.y0, ph, height).ceil() as u32 + 1,
            ]
        });
        let preview = scale::resample(small.as_ref().unwrap_or(source), pw, ph, window);
        // The mask resamples with the pixels.
        let mask = mask_source
            .as_ref()
            .map(|mask| stand_in(&scale::resample(mask_small.as_ref().unwrap_or(mask), pw, ph, window), width, height));
        let old = self.piece.layer_rect();
        let Some(layer) = self.piece.layer_mut() else { return };
        set_mask(layer, mask);
        if (pw, ph) == (width, height) {
            layer.set_pixels(preview);
            self.piece.repixeled();
        } else {
            let reuse = std::mem::take(layer.pixels_mut());
            layer.set_pixels(warp::enlarge(&preview, width, height, reuse));
            self.piece.repixeled_as(&preview);
        }
        if let Some(layer) = self.piece.layer_mut() {
            (layer.props.x, layer.props.y) = (to.x0, to.y0);
        }
        self.piece.touch(old.union(to));
    }

    /// Shows the turn or distort being dragged, if its corners have moved:
    /// each layer mapped onto its corners at the drag's display scale, only
    /// where the view is, stretched back to full size to stand in the
    /// layer, as a resize shows its preview. The bounds are the release's.
    fn preview_pose(&mut self) {
        let Some(Stroke::Pose(posing)) = &mut self.stroke else { return };
        if !std::mem::take(&mut posing.stale) {
            return;
        }
        let scale = posing.scale;
        for (member, to) in posing.members.iter().zip(posing.quads()) {
            let rect = transform::bounds(&to);
            let (width, height) = ((rect.x1 - rect.x0) as u32, (rect.y1 - rect.y0) as u32);
            let shown = |full: u32| ((full as f32 * scale).ceil() as u32).clamp(1, full);
            let (pw, ph) = (shown(width), shown(height));
            // The view, in the preview's own pixels, a pixel wider each way.
            let window = self.camera.seen().map(|[x0, y0, x1, y1]| {
                let at =
                    |v: f32, from: i32, size: u32, full: u32| ((v - from as f32) * size as f32 / full as f32).max(0.0);
                [
                    (at(x0, rect.x0, pw, width).floor() as u32).saturating_sub(1),
                    (at(y0, rect.y0, ph, height).floor() as u32).saturating_sub(1),
                    at(x1, rect.x0, pw, width).ceil() as u32 + 1,
                    at(y1, rect.y0, ph, height).ceil() as u32 + 1,
                ]
            });
            let (preview, _) =
                transform::render(member.small.as_ref().unwrap_or(&member.pose.source), &to, scale, window);
            // The mask maps with the pixels.
            let mask = member.pose.mask.as_ref().map(|mask| {
                let (shown, _) = transform::render(member.mask_small.as_ref().unwrap_or(mask), &to, scale, window);
                stand_in(&shown, width, height)
            });
            let index = member.index;
            let old = self.piece.rect_of(index);
            let Some(layer) = self.piece.doc.layers.get_mut(index) else { continue };
            set_mask(layer, mask);
            if preview.dimensions() == (width, height) {
                layer.set_pixels(preview);
                self.piece.repixeled_at(index);
            } else {
                let reuse = std::mem::take(layer.pixels_mut());
                layer.set_pixels(warp::enlarge(&preview, width, height, reuse));
                self.piece.repixeled_as_at(index, &preview);
            }
            if let Some(layer) = self.piece.doc.layers.get_mut(index) {
                (layer.props.x, layer.props.y) = (rect.x0, rect.y0);
            }
            self.piece.touch(old.union(rect));
        }
    }

    /// A turn or distort ends: each pose's source mapped once, at full
    /// resolution, onto its corners under the hand (from the source
    /// averaged down if they shrink it), and the pose kept with them, so
    /// the next turn or distort starts from the same source and doesn't
    /// compound the blur. It spends nothing, and a kept warp ends. A drag
    /// that ends where it started leaves the layers as they were.
    fn commit_pose(&mut self, posing: Posing) {
        if posing.to == posing.start {
            return self.unpose(posing);
        }
        let quads = posing.quads();
        for (member, to) in posing.members.into_iter().zip(quads) {
            let Posed { index, pose, .. } = member;
            let mapped = |source: &RgbaImage| {
                let level = transform::level(source, &to, 1.0);
                transform::render(level.as_ref().unwrap_or(source), &to, 1.0, None)
            };
            let (pixels, rect) = mapped(&pose.source);
            let mask = pose.mask.as_ref().map(|mask| mask::read_back(&mapped(mask).0));
            let old = self.piece.rect_of(index);
            if let Some(layer) = self.piece.doc.layers.get_mut(index) {
                set_mask(layer, mask);
                layer.set_pixels(pixels);
                (layer.props.x, layer.props.y) = (rect.x0, rect.y0);
            }
            self.piece.repixeled_at(index);
            self.piece.touch(old.union(rect));
            let corners = transform::offset(&to, -rect.x0 as f32, -rect.y0 as f32);
            self.piece.keep_pose_at(index, Pose { corners, ..pose });
        }
        self.piece.unsaved = true;
    }

    /// A layer resize ends: the layer as it was at the press, resampled once
    /// at full resolution to the rectangle under the hand. It spends
    /// nothing, and its kept warp ends: the resampled layer is just pixels.
    /// A drag that ends where it started leaves the layer as it was.
    fn commit_scale(&mut self, start: Rect, sources: (RgbaImage, Option<RgbaImage>), held: Held, to: Rect) {
        let (source, mask_source) = sources;
        if to == start {
            return self.unscale(start, source, held.0, held.1);
        }
        let (width, height) = ((to.x1 - to.x0) as u32, (to.y1 - to.y0) as u32);
        let pixels = scale::resample(&source, width, height, None);
        let mask = mask_source.map(|mask| mask::read_back(&scale::resample(&mask, width, height, None)));
        let old = self.piece.layer_rect();
        if let Some(layer) = self.piece.layer_mut() {
            set_mask(layer, mask);
            layer.set_pixels(pixels);
            (layer.props.x, layer.props.y) = (to.x0, to.y0);
        }
        self.piece.repixeled();
        self.piece.touch(old.union(to));
        self.piece.unsaved = true;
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

    /// A warp drag ends: the layer is bent once at full resolution, from its
    /// source through the whole lattice, into the layer. Called at the
    /// release, before the frame that shows it. The bend is kept, with the
    /// source's corner now relative to the bent layer's.
    fn commit_warp(&mut self, mut bend: Bend, at: (i32, i32)) {
        let (pixels, dx, dy) = warp::warp(&bend.source, &bend.lattice);
        let mask = bend.mask.as_ref().map(|mask| mask::read_back(&warp::warp(mask, &bend.lattice).0));
        let old = self.piece.layer_rect();
        if let Some(layer) = self.piece.layer_mut() {
            set_mask(layer, mask);
            layer.set_pixels(pixels);
            (layer.props.x, layer.props.y) = (at.0 + dx, at.1 + dy);
        }
        self.piece.repixeled();
        self.piece.touch(old.union(self.piece.layer_rect()));
        bend.from = (-dx, -dy);
        self.piece.keep_bend(bend);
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
    /// flattened once.
    pub fn frame(&mut self) -> Option<slint::Image> {
        self.frame_due = false;
        self.preview_quick();
        self.preview_warp();
        self.preview_scale();
        self.preview_pose();
        self.piece.redraw()
    }

    /// Ends the gesture. A stroke that marked pixels (a brush stroke, or a
    /// warp that bent) leaves the piece unsaved and spends one of its tool's;
    /// true for one.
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
        self.piece.drop_below();
        // A layer grown for the stroke goes back to what it covers.
        self.piece.trim();
        self.mask_stroke = None;
        let Some(stroke) = self.stroke.take() else { return false };
        let marked = match stroke {
            Stroke::Reveal(_) | Stroke::Smudge(_) => true,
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
            // drag from there still moved the layer, as ever. The first
            // click of a double-click on a layer's pixels never hides
            // them, and the pick that follows shows them anyway.
            Stroke::Move { from, click, .. } => {
                if self.picks && click && self.piece.layer_at(from.0, from.1).is_none() {
                    self.handles_hidden = true;
                }
                false
            }
            Stroke::Outline | Stroke::Wand { .. } | Stroke::Quick { .. } | Stroke::Place { .. } => false,
        };
        self.piece.end_step();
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
                Some(layer) if self.tool.kind() == Kind::Warp && self.budget.can_use(self.tool) => {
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
            return placement.nodes(self.camera.zoom());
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
            return placement.guides(self.camera.zoom());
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

/// A mask's stand-in, previewed at a smaller size, stretched back to the
/// layer's `width` × `height` and read back as a mask.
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
mod tests {
    use super::*;
    use crate::camera::NavKey;
    use crate::outline::Shape;
    use crate::piece;
    use crate::reveal;
    use zyme_format::Blend;

    /// The blend modes Promise's panel offers, for a stack in each.
    const BLENDS: [Blend; 5] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Darken, Blend::Lighten];

    /// A budget that never runs out and counts what's spent.
    #[derive(Default)]
    struct Counted {
        spent: [u32; Kind::ALL.len()],
    }

    impl Counted {
        fn spent(&self, kind: Kind) -> u32 {
            self.spent[kind as usize]
        }
    }

    impl Budget<Kind> for Counted {
        fn can_use(&self, _: Kind) -> bool {
            true
        }

        fn spend(&mut self, kind: Kind) {
            self.spent[kind as usize] += 1;
        }
    }

    type Studio = Canvas<Kind, Counted>;

    /// The size most of these tests work at, Promise's: 4:5. The tests of
    /// any size (`sized`) run at others too.
    const SIZE: (u32, u32) = (1600, 2000);

    /// Every kind as a tool, Move in hand, nothing spent.
    fn new_studio() -> Studio {
        Canvas::new(&Kind::ALL, Counted::default(), SIZE)
    }

    fn name(kind: Kind) -> String {
        format!("{kind:?}")
    }

    fn studio_with_a_layer() -> Studio {
        let mut studio = new_studio();
        studio.piece.place(
            "test".to_owned(),
            RgbaImage::from_pixel(200, 200, image::Rgba([90, 90, 90, 255])),
            "test.png".to_owned(),
        );
        studio
    }

    fn stroke(studio: &mut Studio, from: (f32, f32), to: (f32, f32)) {
        studio.press(from.0, from.1);
        studio.drag((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        studio.drag(to.0, to.1);
        studio.release();
    }

    #[test]
    fn several_moves_between_frames_flatten_once() {
        for tool in [Kind::Move, Kind::Erase, Kind::Warp] {
            let mut studio = studio_with_a_layer();
            studio.tool = tool;
            // Warp grabs its corner node; Move and Erase work from there too.
            let (x, y) = studio.piece.layer().map_or((0.0, 0.0), |layer| (layer.props.x as f32, layer.props.y as f32));
            studio.press(x, y);
            assert!(studio.stroke.is_some(), "{}", name(tool));
            studio.frame();
            let asked = (1..=5).filter(|&i| studio.moved(x + 10.0 * i as f32, y)).count();
            assert_eq!(asked, 1, "{}: one frame asked for", name(tool));
            assert!(studio.frame().is_some(), "{}: the frame draws", name(tool));
            assert!(studio.frame().is_none(), "{}: and nothing is left over", name(tool));
            assert!(studio.moved(x + 60.0, y), "{}: the next move asks again", name(tool));
        }
        // Only the last position is drawn, and the layer is there.
        let mut studio = studio_with_a_layer();
        let x = studio.piece.layer().map(|layer| layer.props.x);
        studio.press(800.0, 1000.0);
        (1..=5).for_each(|i| _ = studio.moved(800.0 + 10.0 * i as f32, 1000.0));
        assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x.map(|x| x + 50));
    }

    /// Five noisy layers, partly transparent, in every blend mode from the
    /// bottom up, so non-`Normal` modes lie above whichever layer is worked.
    fn studio_with_a_stack() -> Studio {
        let mut studio = new_studio();
        let mut rng = fastrand::Rng::with_seed(53);
        for (i, blend) in BLENDS.into_iter().enumerate() {
            let pixels =
                RgbaImage::from_fn(240, 200, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
            studio.piece.place(format!("l{i}"), pixels, "test.png".to_owned());
            let layer = studio.piece.layer_mut().expect("placed");
            layer.props.x += 37 * i as i32 - 70;
            layer.props.y += 23 * i as i32 - 40;
            layer.props.blend = blend;
            layer.props.opacity = [1.0, 0.8, 0.6, 1.0, 0.45][i];
        }
        studio.piece.redraw();
        studio
    }

    /// A layer's hue, saturation and lightness ([122]) show in every frame
    /// as the whole flatten does, while a gesture works on that layer or
    /// on another, under it or over it; the adjusted pixels are kept for
    /// the layers a gesture isn't changing, and made again once it's over.
    #[test]
    fn frames_show_each_layer_through_its_hsl() {
        for current in [0, 2, 4] {
            for tool in [Kind::Noise, Kind::Erase, Kind::Smudge, Kind::Move, Kind::Warp] {
                let mut studio = studio_with_a_stack();
                for (index, hue) in [(1, 120.0), (2, -60.0), (4, 30.0)] {
                    studio.piece.doc.layers[index].props.adjust = zyme_format::Adjust {
                        hue,
                        saturation: -30.0,
                        lightness: 15.0,
                        brightness: 20.0,
                        contrast: -10.0,
                    };
                }
                studio.piece.touch(studio.piece.bounds());
                studio.piece.redraw();
                assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "shown through it");
                studio.piece.choose(current);
                studio.tool = tool;
                let (x, y) =
                    studio.piece.layer().map_or((0.0, 0.0), |layer| (layer.props.x as f32, layer.props.y as f32));
                studio.press(x, y);
                for i in 1..=3 {
                    studio.moved(x + 15.0 * i as f32, y + 9.0 * i as f32);
                    studio.frame();
                    let whole = zyme_format::flatten(&studio.piece.doc);
                    assert!(*studio.piece.flat() == whole, "{} on {current}: frame {i}", name(tool));
                }
                studio.release();
                studio.piece.touch(studio.piece.bounds());
                studio.piece.redraw();
                assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "after {}", name(tool));
            }
        }
    }

    /// While a gesture holds the layers below flat, every frame is the same,
    /// byte for byte, as flattening the whole stack, on the bottom, a middle
    /// and the top layer and for every tool; and the hold ends with the
    /// gesture, or when the stack changes during it.
    #[test]
    fn frames_from_the_layers_below_are_the_whole_flatten() {
        for current in [0, 2, BLENDS.len() - 1] {
            // The selection tools never touch the piece.
            for tool in Kind::ALL.into_iter().filter(|tool| !tool.makes_selection()) {
                let mut studio = studio_with_a_stack();
                studio.piece.choose(current);
                studio.tool = tool;
                // Warp grabs its corner node; the others work from there too.
                let (x, y) =
                    studio.piece.layer().map_or((0.0, 0.0), |layer| (layer.props.x as f32, layer.props.y as f32));
                studio.press(x, y);
                assert!(studio.piece.holds_below(), "{} on {current}", name(tool));
                let mut drawn = 0;
                for i in 1..=4 {
                    studio.moved(x + 15.0 * i as f32, y + 9.0 * i as f32);
                    // A brush stamps only every so far, so a frame may find nothing.
                    drawn += usize::from(studio.frame().is_some());
                    let whole = zyme_format::flatten(&studio.piece.doc);
                    assert!(
                        *studio.piece.flat() == whole,
                        "{} on {current}: frame {i} is the whole flatten",
                        name(tool)
                    );
                }
                assert!(drawn > 0, "{} on {current}: the gesture drew", name(tool));
                studio.release();
                assert!(!studio.piece.holds_below(), "{} on {current}: released", name(tool));
            }
        }
        // The stack changing mid-gesture drops the hold, and frames go on
        // flattening every layer.
        let mut studio = studio_with_a_stack();
        studio.piece.choose(1);
        studio.press(800.0, 1000.0);
        studio.piece.set_blend(Blend::Lighten);
        assert!(!studio.piece.holds_below());
        studio.moved(830.0, 1010.0);
        studio.frame();
        assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc));
        studio.release();
        studio.press(800.0, 1000.0);
        studio.piece.place(
            "new".to_owned(),
            RgbaImage::from_pixel(50, 50, image::Rgba([1, 2, 3, 200])),
            "n.png".to_owned(),
        );
        assert!(!studio.piece.holds_below(), "an import lands");
        studio.release();
        studio.press(800.0, 1000.0);
        studio.piece.choose(0);
        assert!(!studio.piece.holds_below(), "another layer is chosen");
    }

    /// `tool` in hand at `size` canvas pixels, whatever the zoom.
    fn brush(studio: &mut Studio, tool: Kind, size: f32) {
        studio.tool = tool;
        studio.settings[tool as usize].size = size * studio.camera.zoom();
    }

    /// A stroke from `from` to `to` in canvas pixels, in `steps` moves.
    fn drag_stroke(studio: &mut Studio, from: (f32, f32), to: (f32, f32), steps: u32) {
        studio.press(from.0, from.1);
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            studio.drag(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        }
        studio.release();
    }

    /// The current layer's alpha at (`x`, `y`) on the canvas; 0 off it.
    fn alpha_at(studio: &Studio, x: i32, y: i32) -> u8 {
        let Some(layer) = studio.piece.layer() else { return 0 };
        let (lx, ly) = (x - layer.props.x, y - layer.props.y);
        let pixels = layer.pixels();
        if lx < 0 || ly < 0 || lx >= pixels.width() as i32 || ly >= pixels.height() as i32 {
            return 0;
        }
        pixels.get_pixel(lx as u32, ly as u32)[3]
    }

    /// Smudge carries colour past the layer's edge, into what was empty, and
    /// the layer is trimmed to what it covered and what the stroke left.
    #[test]
    fn a_smudge_reaches_past_the_layer() {
        // The layer covers 700..900 × 900..1100.
        let mut studio = studio_with_a_layer();
        let at = studio.piece.layer_rect();
        brush(&mut studio, Kind::Smudge, 40.0);
        drag_stroke(&mut studio, (860.0, 1000.0), (980.0, 1000.0), 30);
        let past = (901..1000).filter(|&x| alpha_at(&studio, x, 1000) > 0).count();
        assert!(past > 20, "{past} pixels carried past the edge");
        // The stroke stayed within the layer's rows and right of its left
        // edge, so only the right edge moves, to about where it ended.
        let now = studio.piece.layer_rect();
        assert_eq!((now.x0, now.y0, now.y1), (at.x0, at.y0, at.y1), "trimmed: {now:?}");
        assert!(now.x1 > 960 && now.x1 <= 1002, "trimmed to the stroke: {now:?}");
        assert_eq!(studio.budget.spent(Kind::Smudge), 1, "one stroke, one use");
    }

    /// Blur spreads an opaque layer's edge out into the margin around it.
    #[test]
    fn a_blur_spreads_the_edge_out() {
        let mut studio = studio_with_a_layer();
        brush(&mut studio, Kind::Blur, 60.0);
        drag_stroke(&mut studio, (900.0, 960.0), (900.0, 1040.0), 10);
        let just_outside = alpha_at(&studio, 903, 1000);
        assert!(just_outside > 0 && just_outside < 255, "alpha {just_outside} just past the edge");
        assert!(studio.piece.layer_rect().x1 > 903);
    }

    /// A stroke that stays inside the layer leaves it its size and place,
    /// and so does Noise or Erase going past it; on a layer hanging off the
    /// canvas too, which keeps its part off it.
    #[test]
    fn a_layer_keeps_its_bounds_unless_a_stroke_leaves_it() {
        for tool in Kind::ALL.into_iter().filter(|tool| tool.is_brush()) {
            for hanging in [false, true] {
                let mut studio = studio_with_a_layer();
                if hanging && let Some(layer) = studio.piece.layer_mut() {
                    (layer.props.x, layer.props.y) = (-120, 1900);
                }
                let at = studio.piece.layer_rect();
                let (cx, cy) = ((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0);
                brush(&mut studio, tool, 20.0);
                drag_stroke(&mut studio, (cx - 30.0, cy), (cx + 30.0, cy + 20.0), 12);
                let name = name(tool);
                assert_eq!(studio.piece.layer_rect(), at, "{name} inside, hanging {hanging}");
                assert_eq!(studio.piece.layer().map(|layer| layer.pixels().dimensions()), Some((200, 200)));
                if !tool.reaches_the_canvas() {
                    drag_stroke(&mut studio, (cx, cy), (cx + 300.0, cy + 260.0), 20);
                    assert_eq!(studio.piece.layer_rect(), at, "{name} past the edge, hanging {hanging}");
                }
            }
        }
    }

    /// Through a stroke that grows the layer and the trim at its release,
    /// what's on the canvas is the saved piece's flatten, and a layer that
    /// hangs off shows past the edge at its own place and size.
    #[test]
    fn growing_and_trimming_show_what_is_saved() {
        for current in [0, 2] {
            for tool in [Kind::Smudge, Kind::Blur] {
                let mut studio = studio_with_a_stack();
                studio.piece.choose(current);
                if let Some(layer) = studio.piece.layer_mut() {
                    layer.props.x = -60;
                }
                studio.piece.touch(Rect::sized(0, 0, SIZE.0, SIZE.1));
                studio.piece.redraw();
                brush(&mut studio, tool, 50.0);
                let at = studio.piece.layer_rect();
                let y = (at.y0 + at.y1) as f32 / 2.0;
                studio.press(at.x1 as f32 - 40.0, y);
                for i in 1..=6 {
                    studio.moved(at.x1 as f32 - 40.0 + 25.0 * i as f32, y);
                    studio.frame();
                    assert!(
                        *studio.piece.flat() == zyme_format::flatten(&studio.piece.doc),
                        "{} frame {i}",
                        name(tool)
                    );
                }
                studio.release();
                studio.piece.redraw();
                assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "{} released", name(tool));
                let rect = studio.piece.layer_rect();
                assert_eq!(rect.x0, -60, "the part off the canvas stays");
                let shown = studio.piece.overhang();
                assert!(shown.iter().any(|o| o.at == rect && o.image.size().width == (rect.x1 - rect.x0) as u32));
            }
        }
    }

    /// [62]'s case: the press and the release of a stroke that grows the
    /// layer to the canvas, Blur and Smudge, on a 1600 × 2000 layer and on a
    /// 1040 × 832 one grown to 1600 × 2000, and Blur's effect alone. Run in
    /// release: `cargo test --release -p zyme-canvas -- --ignored --nocapture grow_timing`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn grow_timing() {
        let runs = 10;
        let ms = |start: std::time::Instant| start.elapsed().as_secs_f64() * 1000.0 / f64::from(runs);
        for (width, height) in [(SIZE.0, SIZE.1), (1040, 832)] {
            for tool in [Kind::Blur, Kind::Smudge] {
                let (mut press, mut release) = (0.0, 0.0);
                for _ in 0..runs {
                    let mut studio = new_studio();
                    let pixels = RgbaImage::from_pixel(width, height, image::Rgba([90, 120, 60, 255]));
                    studio.piece.place("big".to_owned(), pixels, String::new());
                    studio.piece.redraw();
                    brush(&mut studio, tool, 300.0);
                    let start = std::time::Instant::now();
                    studio.press(800.0, 1000.0);
                    press += ms(start);
                    studio.drag(900.0, 1000.0);
                    let start = std::time::Instant::now();
                    studio.release();
                    release += ms(start);
                }
                eprintln!("{} on {width} × {height}: press {press:.1} ms, release {release:.1} ms", name(tool));
            }
        }
        let canvas = RgbaImage::from_pixel(SIZE.0, SIZE.1, image::Rgba([90, 120, 60, 255]));
        let start = std::time::Instant::now();
        for _ in 0..runs {
            drop(reveal::blur(&canvas, 20.0));
        }
        eprintln!("blur alone on the canvas: {:.1} ms", ms(start));
    }

    /// With the hand armed, by Space, by Ctrl/Cmd or by Ctrl/Cmd held at the
    /// press, a press and a drag pan the view: no tool sees them, nothing is
    /// marked or moved, nothing is spent. Released, the next press is the tool's.
    /// To a selection tool Ctrl/Cmd is Mod, so only Space pans
    /// (`mod_subtracts_and_space_still_pans`).
    #[test]
    fn a_pan_never_spends_a_use() {
        for tool in Kind::ALL {
            for how in [Some(NavKey::Space), Some(NavKey::Control), None] {
                if tool.makes_selection() && how != Some(NavKey::Space) {
                    continue;
                }
                let mut studio = studio_with_a_layer();
                studio.camera.set_view(900.0, 800.0);
                studio.tool = tool;
                // Shape drags out the shape it has.
                studio.choose_stencil(Arc::new(Stencil::primitive(crate::shapes::Primitive::Circle)));
                studio.piece.redraw();
                let (before, at, left) =
                    (studio.piece.flat().clone(), studio.piece.layer_rect(), studio.budget.spent(tool));
                // The layer's corner, where Warp has a node and every tool works.
                let (x, y) = studio.camera.origin();
                let corner = (x + at.x0 as f32 * studio.camera.zoom(), y + at.y0 as f32 * studio.camera.zoom());
                if let Some(key) = how {
                    studio.hand.key(key, true);
                }
                studio.pointer_down(corner.0, corner.1, how.is_none());
                assert!(studio.stroke.is_none(), "{}: no tool took the press", name(tool));
                for i in 1..=4 {
                    assert_eq!(
                        studio.pointer_moved(corner.0 + 20.0 * i as f32, corner.1 + 9.0 * i as f32),
                        Moved::Camera
                    );
                }
                studio.pointer_up();
                studio.frame();
                assert!(close(studio.camera.origin(), (x + 80.0, y + 36.0)), "{}: the view moved", name(tool));
                assert_eq!(studio.budget.spent(tool), left, "{}: nothing spent", name(tool));
                assert_eq!(studio.piece.layer_rect(), at, "{}: the layer stayed", name(tool));
                assert!(*studio.piece.flat() == before, "{}: nothing marked", name(tool));

                // Disarmed, the same press is the tool's again, in canvas pixels.
                studio.hand.drop_keys();
                let (x, y) = studio.camera.origin();
                let corner = (x + at.x0 as f32 * studio.camera.zoom(), y + at.y0 as f32 * studio.camera.zoom());
                studio.pointer_down(corner.0, corner.1, false);
                assert!(studio.stroke.is_some(), "{}: the tool takes it", name(tool));
                studio.pointer_up();
            }
        }
    }

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
    }

    /// A press off the canvas still reaches the tool: a move or a stroke can
    /// start in the void.
    #[test]
    fn a_stroke_can_start_off_the_canvas() {
        let mut studio = studio_with_a_layer();
        studio.camera.set_view(900.0, 800.0);
        studio.tool = Kind::Move;
        let x = studio.piece.layer().map(|layer| layer.props.x);
        // Left of the canvas, in the void.
        let (ox, oy) = studio.camera.origin();
        studio.pointer_down(ox - 40.0, oy + 300.0, false);
        studio.pointer_moved(ox - 40.0 - 36.0, oy + 300.0);
        studio.pointer_up();
        // 36 screen pixels at 0.36 is 100 canvas pixels.
        assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x.map(|x| x - 100));
    }

    /// The same size on screen at two zooms gives canvas sizes in the ratio
    /// of the zooms, and the stroke's footprint in the piece is the ring's:
    /// a dab of Erase clears a run as wide as the size, divided by the zoom.
    #[test]
    fn a_size_is_on_the_screen_whatever_the_zoom() {
        let mut studio = studio_with_a_layer();
        studio.camera.set_view(900.0, 800.0);
        studio.tool = Kind::Erase;
        let tool = Kind::Erase as usize;
        studio.settings[tool].size = 40.0;
        studio.settings[tool].softness = 0.0;
        let (centre, zoom) = (studio.camera.to_screen(800.0, 1000.0), studio.camera.zoom());
        let near = studio.stroke_settings().size;
        studio.camera.zoom_at(centre, zoom * 2.0);
        let far = studio.stroke_settings().size;
        assert!((near / far - 2.0).abs() < 1e-4, "{near} at {zoom}, {far} at twice that");
        assert!((near - 40.0 / zoom).abs() < 1e-3);
        assert_eq!(studio.settings().size, 40.0, "the panel's size doesn't move");

        for zoom in [1.0, 2.0] {
            let mut studio = studio_with_a_layer();
            studio.camera.set_view(900.0, 800.0);
            studio.tool = Kind::Erase;
            studio.settings[tool].size = 40.0;
            studio.settings[tool].softness = 0.0;
            studio.camera.zoom_at(studio.camera.to_screen(800.0, 1000.0), zoom);
            let (x, y) = studio.camera.to_screen(800.0, 1000.0);
            studio.pointer_down(x, y, false);
            studio.pointer_up();
            let layer = studio.piece.layer().expect("a layer");
            let row = (1000 - layer.props.y) as u32;
            let cleared = (0..layer.pixels().width()).filter(|&x| layer.pixels().get_pixel(x, row)[3] < 255).count();
            let wide = 40.0 / zoom;
            assert!((cleared as f32 - wide).abs() <= 2.0, "at {zoom}: {cleared} cleared, the ring is {wide}");
        }
    }

    /// Shift + drag with a brush resizes it, 1 px to 1 size unit within
    /// 6–300: no stroke, nothing marked, nothing spent, the panel following.
    #[test]
    fn shift_drag_resizes_and_spends_nothing() {
        for tool in Kind::ALL.into_iter().filter(|tool| tool.is_brush()) {
            let mut studio = studio_with_a_layer();
            studio.camera.set_view(900.0, 800.0);
            studio.tool = tool;
            studio.piece.redraw();
            let (before, left, from) = (studio.piece.flat().clone(), studio.budget.spent(tool), studio.settings().size);
            let (x, y) = studio.camera.to_screen(800.0, 1000.0);
            studio.shift.set(true);
            studio.pointer_down(x, y, false);
            assert!(studio.stroke.is_none(), "{}: not a stroke", name(tool));
            assert_eq!(studio.pointer_moved(x + 30.0, y + 50.0), Moved::Size);
            assert_eq!(studio.settings().size, from + 30.0, "{}: right grows", name(tool));
            studio.pointer_moved(x - 1000.0, y);
            assert_eq!(studio.settings().size, brush::MIN_SIZE, "{}", name(tool));
            studio.pointer_moved(x + 1000.0, y);
            assert_eq!(studio.settings().size, brush::MAX_SIZE, "{}", name(tool));
            studio.pointer_moved(x - 12.4, y);
            studio.pointer_up();
            studio.frame();
            assert_eq!(studio.settings().size, from - 12.0, "{}: whole sizes", name(tool));
            assert!(studio.resize.is_none());
            assert_eq!(studio.budget.spent(tool), left, "{}: nothing spent", name(tool));
            assert!(*studio.piece.flat() == before, "{}: nothing marked", name(tool));
        }
    }

    /// After a Shift + drag resize, once winit reports Shift up (or focus is
    /// lost), a plain press paints.
    #[test]
    fn a_plain_press_after_a_shift_drag_resize_paints() {
        for release in [true, false] {
            let mut studio = studio_with_a_layer();
            studio.camera.set_view(900.0, 800.0);
            studio.tool = Kind::Erase;
            let (x, y) = studio.camera.to_screen(800.0, 1000.0);
            studio.shift.set(true);
            studio.pointer_down(x, y, false);
            studio.pointer_moved(x + 20.0, y);
            studio.pointer_up();
            if release {
                studio.shift.set(false)
            } else {
                studio.shift.lost()
            }
            let left = studio.budget.spent(Kind::Erase);
            studio.pointer_down(x, y, false);
            assert!(studio.resize.is_none(), "{release:?}: not a resize");
            assert!(studio.stroke.is_some(), "{release:?}: a stroke");
            studio.pointer_up();
            assert_eq!(studio.budget.spent(Kind::Erase), left + 1, "{release:?}");
        }
    }

    /// Esc backs out of a press that hasn't marked and puts back what it
    /// moved: a move, a warp node not yet dragged, a pan, a resize. A brush
    /// has marked at its press, so its stroke goes on. Nothing is spent.
    #[test]
    fn esc_abandons_a_press_that_has_not_marked() {
        let mut studio = studio_with_a_layer();
        studio.camera.set_view(900.0, 800.0);
        let x = studio.piece.layer().map(|layer| layer.props.x);
        studio.press(800.0, 1000.0);
        studio.drag(860.0, 1000.0);
        assert!(studio.abandonable());
        assert!(studio.key(CanvasKey::BackOut));
        assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x, "the layer goes back");
        assert!(studio.stroke.is_none() && !studio.piece.holds_below());
        studio.drag(900.0, 1000.0);
        studio.release();
        assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x, "the rest of the drag reaches nothing");

        studio.tool = Kind::Warp;
        let (wx, wy) =
            studio.piece.layer().map(|layer| (layer.props.x as f32, layer.props.y as f32)).unwrap_or_default();
        studio.press(wx, wy);
        assert!(studio.abandonable(), "a node taken but not dragged");
        studio.key(CanvasKey::BackOut);
        studio.release();
        assert_eq!(studio.budget.spent(Kind::Warp), 0);
        studio.press(wx, wy);
        studio.drag(wx - 30.0, wy);
        assert!(!studio.abandonable(), "a bent warp has marked");
        studio.release();

        let origin = studio.camera.origin();
        studio.hand.key(NavKey::Space, true);
        studio.pointer_down(300.0, 300.0, false);
        studio.pointer_moved(380.0, 340.0);
        studio.key(CanvasKey::BackOut);
        assert!(close(studio.camera.origin(), origin), "the view goes back");
        studio.pointer_moved(420.0, 340.0);
        assert!(close(studio.camera.origin(), origin));
        studio.pointer_up();
        studio.hand.drop_keys();

        studio.tool = Kind::Erase;
        let size = studio.settings().size;
        studio.shift.set(true);
        studio.pointer_down(300.0, 300.0, false);
        studio.pointer_moved(340.0, 300.0);
        studio.key(CanvasKey::BackOut);
        assert_eq!(studio.settings().size, size, "the size goes back");
        studio.pointer_up();
        studio.shift.set(false);

        let left = studio.budget.spent(Kind::Erase);
        studio.press(800.0, 1000.0);
        assert!(!studio.abandonable(), "a brush marks at its press");
        studio.key(CanvasKey::BackOut);
        assert!(studio.stroke.is_some());
        studio.release();
        assert_eq!(studio.budget.spent(Kind::Erase), left + 1);
    }

    #[test]
    fn moving_is_free() {
        let mut studio = studio_with_a_layer();
        let x = studio.piece.layer().map(|layer| layer.props.x);
        stroke(&mut studio, (800.0, 1000.0), (850.0, 1000.0));
        assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x.map(|x| x + 50));
        assert_eq!(studio.budget.spent(Kind::Move), 0);
    }

    #[test]
    fn a_warp_spends_only_if_it_bends() {
        let mut studio = studio_with_a_layer();
        studio.tool = Kind::Warp;
        let budget = 0;
        // Far from every node: nothing happens.
        stroke(&mut studio, (100.0, 100.0), (120.0, 100.0));
        assert_eq!(studio.budget.spent(Kind::Warp), budget);
        // The top-left node of the layer, dragged out.
        let (x, y) = studio.piece.layer().map(|layer| (layer.props.x as f32, layer.props.y as f32)).unwrap_or_default();
        stroke(&mut studio, (x, y), (x - 30.0, y - 30.0));
        assert_eq!(studio.budget.spent(Kind::Warp), budget + 1);
        assert!(studio.piece.layer().is_some_and(|layer| layer.pixels().width() > 200));
    }

    /// A studio at 1× with Warp in hand on a noisy 300 × 240 layer, which it
    /// returns as it was, with its corner on the canvas.
    fn studio_with_a_noisy_layer() -> (Studio, RgbaImage, (f32, f32)) {
        let mut studio = studio_at_zoom(1.0);
        let mut rng = fastrand::Rng::with_seed(63);
        let pixels = RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
        studio.piece.place("noisy".to_owned(), pixels.clone(), String::new());
        let corner = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
        (studio, pixels, corner)
    }

    /// Where node `index` of the lattice shown is, on the canvas.
    fn node_at(studio: &Studio, index: usize) -> (f32, f32) {
        studio.nodes().get(index).copied().expect("a lattice")
    }

    /// Drags node `index` by (`dx`, `dy`), a frame between each step as the
    /// window has it.
    fn drag_node(studio: &mut Studio, index: usize, (dx, dy): (f32, f32)) {
        let (x, y) = node_at(studio, index);
        studio.press(x, y);
        assert!(matches!(studio.stroke, Some(Stroke::Warp { node, .. }) if node == index), "node {index} taken");
        for step in 1..=3 {
            let t = step as f32 / 3.0;
            studio.moved(x + dx * t, y + dy * t);
            studio.frame();
        }
        studio.release();
    }

    /// Two drags of different nodes leave both bends, the second starting
    /// from where the first left the lattice; the result is one warp of the
    /// layer as it was through the final lattice, not a warp of a warp; and
    /// each drag spends one.
    #[test]
    fn warp_keeps_its_lattice_between_drags() {
        let (mut studio, source, (x, y)) = studio_with_a_noisy_layer();
        let budget = 0;
        drag_node(&mut studio, 0, (-30.0, -20.0));
        assert_eq!(studio.budget.spent(Kind::Warp), budget + 1);
        // The next press finds the corner node where the drag left it, not on
        // a fresh grid over the bent layer's new bounds.
        assert_eq!(node_at(&studio, 0), (x - 30.0, y - 20.0));
        assert_eq!(node_at(&studio, 3), (x + 300.0, y));
        drag_node(&mut studio, 3, (25.0, 15.0));
        assert_eq!(studio.budget.spent(Kind::Warp), budget + 2);
        assert_eq!(node_at(&studio, 0), (x - 30.0, y - 20.0), "the second drag kept the first's bend");

        let mut both = Lattice::new(300, 240);
        both.set(0, -30.0, -20.0);
        both.set(3, 325.0, 15.0);
        let (once, dx, dy) = warp::warp(&source, &both);
        let layer = studio.piece.layer().expect("a layer");
        assert!(*layer.pixels() == once, "two drags are one warp of the source through the final lattice");
        assert_eq!((layer.props.x, layer.props.y), (x as i32 + dx, y as i32 + dy));
        let mut second = Lattice::new(300, 240);
        second.set(3, 325.0, 15.0);
        assert!(warp::warp(&source, &second).0 != once, "the first bend is still there");

        // Warping the first result again would compound: it isn't what was made.
        let mut first = Lattice::new(300, 240);
        first.set(0, -30.0, -20.0);
        let (bent, ..) = warp::warp(&source, &first);
        let mut on = Lattice::new(bent.width(), bent.height());
        on.set(3, bent.width() as f32 + 25.0, 15.0);
        assert!(warp::warp(&bent, &on).0 != once);
    }

    /// A brush stroke (Smudge and Blur grow the layer, the others don't)
    /// between two warps ends the lattice: the next Warp press starts a
    /// fresh one over the layer's new bounds.
    #[test]
    fn a_brush_stroke_ends_the_lattice() {
        for brush in [Kind::Erase, Kind::Noise, Kind::Smudge, Kind::Blur] {
            let (mut studio, _, (x, y)) = studio_with_a_noisy_layer();
            drag_node(&mut studio, 5, (40.0, -30.0));
            assert!(studio.piece.bend().is_some());
            studio.tool = brush;
            stroke(&mut studio, (x + 150.0, y + 120.0), (x + 170.0, y + 130.0));
            studio.tool = Kind::Warp;
            assert!(studio.piece.bend().is_none(), "{brush:?} ended the lattice");
            let rect = studio.piece.layer_rect();
            assert_eq!(node_at(&studio, 0), (rect.x0 as f32, rect.y0 as f32), "{brush:?}");
            assert_eq!(node_at(&studio, 15), (rect.x1 as f32, rect.y1 as f32), "{brush:?}");
            // And the next warp bends the layer's pixels as they are now.
            let now = studio.piece.layer().map(|l| l.pixels().clone()).expect("a layer");
            drag_node(&mut studio, 0, (-10.0, -10.0));
            let mut lattice = Lattice::new(now.width(), now.height());
            lattice.set(0, -10.0, -10.0);
            assert!(studio.piece.layer().is_some_and(|l| *l.pixels() == warp::warp(&now, &lattice).0), "{brush:?}");
        }
    }

    /// Moving the layer and changing its blend mode keep the lattice: it
    /// lives in the layer's own coordinates and moves with it.
    #[test]
    fn moving_the_layer_keeps_the_lattice() {
        let (mut studio, source, (x, y)) = studio_with_a_noisy_layer();
        drag_node(&mut studio, 0, (-30.0, -20.0));
        studio.tool = Kind::Move;
        let (lx, ly) = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
        stroke(&mut studio, (lx + 100.0, ly + 100.0), (lx + 150.0, ly + 70.0));
        studio.piece.set_blend(Blend::Multiply);
        studio.tool = Kind::Warp;
        assert_eq!(node_at(&studio, 0), (x + 20.0, y - 50.0), "the lattice moved with the layer");
        drag_node(&mut studio, 15, (20.0, 20.0));
        let mut lattice = Lattice::new(300, 240);
        lattice.set(0, -30.0, -20.0);
        lattice.set(15, 320.0, 260.0);
        let (once, dx, dy) = warp::warp(&source, &lattice);
        let layer = studio.piece.layer().expect("a layer");
        assert!(*layer.pixels() == once);
        assert_eq!((layer.props.x, layer.props.y), (x as i32 + 50 + dx, y as i32 - 30 + dy));
        assert_eq!(studio.budget.spent(Kind::Warp), 2);
    }

    /// Esc on a node taken but not moved, or a press away from every node,
    /// spends nothing and leaves the lattice as it was.
    #[test]
    fn backing_out_of_a_warp_leaves_the_lattice() {
        let (mut studio, ..) = studio_with_a_noisy_layer();
        drag_node(&mut studio, 5, (40.0, -30.0));
        let nodes = studio.piece.bend().map(|bend| bend.lattice.clone());
        assert!(nodes.is_some(), "the first drag's lattice is kept");
        let pixels = studio.piece.layer().map(|l| l.pixels().clone());
        let left = studio.budget.spent(Kind::Warp);
        let (x, y) = node_at(&studio, 10);
        studio.press(x, y);
        assert!(studio.stroke.is_some());
        studio.key(CanvasKey::BackOut);
        studio.moved(x + 50.0, y + 50.0);
        studio.release();
        stroke(&mut studio, (5.0, 5.0), (40.0, 40.0));
        assert_eq!(studio.piece.bend().map(|bend| bend.lattice.clone()), nodes);
        assert_eq!(studio.piece.layer().map(|l| l.pixels().clone()), pixels);
        assert_eq!(studio.budget.spent(Kind::Warp), left);
    }

    /// A studio with Warp in hand and the camera at `zoom`, on the canvas's
    /// middle, where the layers land.
    fn studio_at_zoom(zoom: f32) -> Studio {
        let mut studio = studio_with_a_layer();
        studio.camera.set_view(900.0, 800.0);
        studio.camera.zoom_at((450.0, 400.0), zoom);
        assert_eq!(studio.camera.zoom(), zoom);
        studio.tool = Kind::Warp;
        studio
    }

    /// A node takes a press within 14 screen pixels of it, whatever the zoom.
    #[test]
    fn a_node_is_14_screen_pixels_wide_at_any_zoom() {
        for zoom in [0.25, 1.0, 4.0] {
            let corner = |studio: &Studio| {
                studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default()
            };
            for (screen, takes) in [(13.0, true), (15.0, false)] {
                let mut studio = studio_at_zoom(zoom);
                let (x, y) = corner(&studio);
                studio.press(x - screen / zoom, y);
                assert_eq!(studio.stroke.is_some(), takes, "{screen} screen px at {zoom}×");
            }
        }
    }

    /// While a node is dragged the layer shows a preview at the press's zoom,
    /// already the shape and the place the release gives it; the release
    /// makes it once at full resolution, the same as warping the layer as it
    /// was, and spends one.
    #[test]
    fn a_warp_previews_at_the_zoom_and_commits_the_full_warp() {
        for zoom in [0.3, 1.0, 2.0] {
            let mut studio = studio_at_zoom(zoom);
            let mut rng = fastrand::Rng::with_seed(58);
            let pixels = RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
            studio.piece.place("noisy".to_owned(), pixels, String::new());
            let before = studio.piece.layer().map(|l| l.pixels().clone()).expect("a layer");
            let (x, y) = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
            studio.press(x + 100.0, y);
            assert!(studio.stroke.is_some(), "the top row's second node");
            for i in 1..=3 {
                studio.moved(x + 100.0 + 20.0 * i as f32, y - 25.0 * i as f32);
                assert!(studio.frame().is_some());
            }
            let during = studio.piece.layer_rect();
            let preview = studio.piece.layer().map(|l| l.pixels().clone()).expect("a layer");
            studio.release();

            let mut lattice = Lattice::new(before.width(), before.height());
            lattice.set(1, 160.0, -75.0);
            let (full, dx, dy) = warp::warp(&before, &lattice);
            let layer = studio.piece.layer().expect("a layer");
            assert!(*layer.pixels() == full, "at {zoom}×: the release is the full warp");
            assert_eq!(during, studio.piece.layer_rect(), "at {zoom}×: no settle-pop");
            assert_eq!((layer.props.x, layer.props.y), (x as i32 + dx, y as i32 + dy));
            assert_eq!(preview == full, zoom >= 1.0, "at {zoom}×: coarser only under 1×");
            assert_eq!(studio.budget.spent(Kind::Warp), 1);
        }
    }

    /// A big layer at a close zoom: only what's in the view is drawn while
    /// the node is dragged, and the release is the whole warp. A zoom
    /// during the drag draws it again for the new view.
    #[test]
    fn a_warp_previews_only_the_view() {
        let mut studio = studio_at_zoom(2.0);
        let pixels = RgbaImage::from_pixel(1000, 1000, image::Rgba([200, 60, 30, 255]));
        studio.piece.place("big".to_owned(), pixels, String::new());
        let before = studio.piece.layer().map(|l| l.pixels().clone()).expect("a layer");
        let at = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
        // A middle node of the layer, near the middle of the canvas and the view.
        let (x, y) = (at.0 + 333.3, at.1 + 333.3);
        studio.press(x, y);
        assert!(studio.stroke.is_some());
        studio.moved(x + 10.0, y + 10.0);
        studio.frame();
        let opaque =
            |studio: &Studio| studio.piece.layer().map_or(0, |l| l.pixels().pixels().filter(|p| p[3] > 0).count());
        let seen = opaque(&studio);
        assert!(seen > 0 && seen < 400_000, "{seen} pixels drawn of a million");
        assert!(studio.view_moved(), "a zoom out asks for a frame");
        studio.camera.zoom_at((450.0, 400.0), 0.5);
        studio.frame();
        assert!(opaque(&studio) > 900_000, "all of it in view now");
        studio.release();
        let mut lattice = Lattice::new(1000, 1000);
        lattice.set(5, x + 10.0 - at.0, y + 10.0 - at.1);
        let (full, ..) = warp::warp(&before, &lattice);
        assert!(studio.piece.layer().is_some_and(|l| *l.pixels() == full), "the release is the whole warp");
    }

    /// The lattice's lines follow the bent surface through every node.
    #[test]
    fn the_lattice_is_drawn_along_the_surface() {
        let mut studio = studio_at_zoom(1.0);
        assert_eq!(studio.guides().matches('M').count(), 2 * (warp::CELLS + 1));
        let (x, y) = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
        studio.press(x, y);
        studio.moved(x - 40.0, y - 20.0);
        let guides = studio.guides();
        assert!(guides.starts_with(&format!("M {:.1} {:.1} ", x - 40.0, y - 20.0)), "{guides}");
        studio.release();
        studio.tool = Kind::Move;
        assert!(studio.guides().is_empty() && studio.nodes().is_empty());
    }

    /// A studio at `zoom` with Move in hand on a noisy 300 × 240 layer, and
    /// its pixels.
    fn studio_to_resize(zoom: f32) -> (Studio, RgbaImage) {
        let mut studio = studio_at_zoom(zoom);
        studio.tool = Kind::Move;
        let mut rng = fastrand::Rng::with_seed(64);
        let pixels = RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
        studio.piece.place("noisy".to_owned(), pixels.clone(), String::new());
        (studio, pixels)
    }

    /// Drags `handle` of the current layer by (`dx`, `dy`) canvas pixels, a
    /// frame between each step as the window has it, through the screen.
    fn drag_handle(studio: &mut Studio, handle: Handle, (dx, dy): (f32, f32)) {
        let (x, y) = handle.on(studio.piece.layer_rect());
        let zoom = studio.camera.zoom();
        let (sx, sy) = studio.camera.to_screen(x, y);
        studio.pointer_down(sx, sy, false);
        assert!(matches!(studio.stroke, Some(Stroke::Scale { handle: h, .. }) if h == handle), "{handle:?} taken");
        for step in 1..=3 {
            let t = step as f32 / 3.0;
            studio.pointer_moved(sx + dx * zoom * t, sy + dy * zoom * t);
            studio.frame();
        }
        studio.pointer_up();
    }

    /// Each corner and each edge gives the rectangle under the hand, with the
    /// opposite corner or edge where it was, and the layer resampled to it.
    #[test]
    fn a_handle_resizes_with_the_opposite_side_fixed() {
        let cases = [
            (Handle::BottomRight, (60.0, -40.0), (0, 0, 60, -40)),
            (Handle::TopLeft, (-30.0, 20.0), (-30, 20, 0, 0)),
            (Handle::TopRight, (45.0, -15.0), (0, -15, 45, 0)),
            (Handle::BottomLeft, (25.0, 35.0), (25, 0, 0, 35)),
            (Handle::Right, (-120.0, 77.0), (0, 0, -120, 0)),
            (Handle::Left, (-50.0, -9.0), (-50, 0, 0, 0)),
            (Handle::Top, (33.0, 40.0), (0, 40, 0, 0)),
            (Handle::Bottom, (-8.0, 90.0), (0, 0, 0, 90)),
        ];
        for (handle, by, (dx0, dy0, dx1, dy1)) in cases {
            let (mut studio, source) = studio_to_resize(1.0);
            let at = studio.piece.layer_rect();
            drag_handle(&mut studio, handle, by);
            let now = studio.piece.layer_rect();
            assert_eq!(now, Rect { x0: at.x0 + dx0, y0: at.y0 + dy0, x1: at.x1 + dx1, y1: at.y1 + dy1 }, "{handle:?}");
            let (w, h) = ((now.x1 - now.x0) as u32, (now.y1 - now.y0) as u32);
            let layer = studio.piece.layer().expect("a layer");
            assert!(
                *layer.pixels() == scale::resample(&source, w, h, None),
                "{handle:?}: one resample of the press's pixels"
            );
            assert!(studio.piece.unsaved);
        }
    }

    /// Shift keeps a corner's aspect, and dragging past the opposite side
    /// clamps at 1 px rather than flipping the layer.
    #[test]
    fn shift_keeps_the_aspect_and_a_resize_never_flips() {
        let (mut studio, _) = studio_to_resize(0.5);
        let at = studio.piece.layer_rect();
        studio.shift.set(true);
        drag_handle(&mut studio, Handle::BottomRight, (150.0, 10.0));
        let now = studio.piece.layer_rect();
        let (w, h) = (now.x1 - now.x0, now.y1 - now.y0);
        assert!((w * 240 - h * 300).abs() <= 300, "{w} × {h} keeps 5:4");
        assert!(w > 300, "it grew: {w}");
        assert_eq!((now.x0, now.y0), (at.x0, at.y0), "the opposite corner stays");

        studio.shift.set(false);
        let at = studio.piece.layer_rect();
        drag_handle(&mut studio, Handle::Left, (5000.0, 0.0));
        let now = studio.piece.layer_rect();
        assert_eq!(now, Rect { x0: at.x1 - 1, ..at }, "clamped at 1 px, the right edge fixed");
        assert_eq!(studio.piece.layer().map(|l| l.pixels().dimensions()), Some((1, (at.y1 - at.y0) as u32)));
    }

    /// A resize, however many, spends nothing.
    #[test]
    fn a_resize_spends_nothing() {
        let (mut studio, _) = studio_to_resize(1.0);
        let left = Kind::ALL.map(|tool| studio.budget.spent(tool));
        for handle in Handle::ALL {
            drag_handle(&mut studio, handle, (12.0, -7.0));
        }
        assert_eq!(Kind::ALL.map(|tool| studio.budget.spent(tool)), left);
    }

    /// Esc during a resize drag puts the layer back, byte for byte, where it
    /// was, with its kept warp; the rest of the drag reaches nothing.
    #[test]
    fn esc_puts_a_resized_layer_back() {
        for zoom in [0.4, 1.0] {
            let (mut studio, _) = studio_to_resize(zoom);
            studio.tool = Kind::Warp;
            drag_node(&mut studio, 5, (30.0, -20.0));
            studio.tool = Kind::Move;
            let (pixels, at) = (studio.piece.layer().map(|l| l.pixels().clone()), studio.piece.layer_rect());
            let bend = studio.piece.bend().map(|bend| bend.lattice.clone());
            assert!(bend.is_some());
            let (x, y) = Handle::BottomRight.on(at);
            let (sx, sy) = studio.camera.to_screen(x, y);
            studio.pointer_down(sx, sy, false);
            studio.pointer_moved(sx + 80.0, sy + 50.0);
            studio.frame();
            assert_ne!(studio.piece.layer_rect(), at, "the preview shows the new size");
            assert!(studio.abandonable());
            studio.key(CanvasKey::BackOut);
            studio.pointer_moved(sx + 120.0, sy + 90.0);
            studio.pointer_up();
            studio.frame();
            assert_eq!(studio.piece.layer_rect(), at, "at {zoom}×");
            assert_eq!(studio.piece.layer().map(|l| l.pixels().clone()), pixels, "at {zoom}×: byte for byte");
            assert_eq!(studio.piece.bend().map(|bend| bend.lattice.clone()), bend, "at {zoom}×: the lattice stays");
            studio.piece.redraw();
            assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc));
        }
    }

    /// The handles are Move's alone: with any other tool there are none, and
    /// a press where one would be is that tool's.
    #[test]
    fn the_handles_are_only_moves() {
        for tool in Kind::ALL {
            let (mut studio, _) = studio_to_resize(1.0);
            studio.tool = tool;
            assert_eq!(studio.grips().is_some(), tool == Kind::Move, "{}", name(tool));
            let (x, y) = Handle::Right.on(studio.piece.layer_rect());
            studio.press(x, y);
            assert_eq!(matches!(studio.stroke, Some(Stroke::Scale { .. })), tool == Kind::Move, "{}", name(tool));
            studio.release();
        }
        assert!(new_studio().grips().is_none(), "no layer, no handles");
        // A press away from them still moves the layer.
        let (mut studio, _) = studio_to_resize(1.0);
        let at = studio.piece.layer_rect();
        stroke(&mut studio, (at.x0 as f32 + 150.0, at.y0 as f32 + 120.0), (at.x0 as f32 + 190.0, at.y0 as f32 + 100.0));
        assert_eq!(studio.piece.layer_rect(), at.offset(40, -20));
    }

    /// A handle takes a press within 14 screen pixels of it, whatever the zoom.
    #[test]
    fn a_handle_is_14_screen_pixels_wide_at_any_zoom() {
        for zoom in [0.25, 1.0, 4.0] {
            for (screen, takes) in [(13.0, true), (15.0, false)] {
                let (mut studio, _) = studio_to_resize(zoom);
                let (x, y) = Handle::Top.on(studio.piece.layer_rect());
                studio.press(x, y - screen / zoom);
                let scaling = matches!(studio.stroke, Some(Stroke::Scale { .. }));
                assert_eq!(scaling, takes, "{screen} screen px at {zoom}×");
            }
        }
    }

    /// A resize ends a kept warp lattice: the next Warp press starts a fresh
    /// one over the resampled layer.
    #[test]
    fn a_resize_ends_the_lattice() {
        let (mut studio, _) = studio_to_resize(1.0);
        studio.tool = Kind::Warp;
        drag_node(&mut studio, 5, (30.0, -20.0));
        assert!(studio.piece.bend().is_some());
        studio.tool = Kind::Move;
        drag_handle(&mut studio, Handle::Bottom, (0.0, 60.0));
        assert!(studio.piece.bend().is_none(), "the resize ended it");
        studio.tool = Kind::Warp;
        let rect = studio.piece.layer_rect();
        assert_eq!(node_at(&studio, 0), (rect.x0 as f32, rect.y0 as f32));
        assert_eq!(node_at(&studio, 15), (rect.x1 as f32, rect.y1 as f32));
    }

    /// While a handle is dragged the layer shows the press's pixels at the
    /// press's zoom, at the rectangle the release gives it: the release
    /// changes only the sharpness, and a save waits for it.
    #[test]
    fn a_resize_previews_at_the_zoom_and_commits_full_resolution() {
        for zoom in [0.3, 1.0, 2.0] {
            let (mut studio, source) = studio_to_resize(zoom);
            let at = studio.piece.layer_rect();
            let (sx, sy) = studio.camera.to_screen(at.x1 as f32, at.y1 as f32);
            studio.pointer_down(sx, sy, false);
            studio.pointer_moved(sx + 90.0 * zoom, sy + 60.0 * zoom);
            assert!(studio.frame().is_some());
            let during = studio.piece.layer_rect();
            assert_eq!(during, Rect { x1: at.x1 + 90, y1: at.y1 + 60, ..at }, "at {zoom}×");
            let preview = studio.piece.layer().map(|l| l.pixels().clone()).expect("a layer");
            assert!(studio.previewing(), "a save waits for the release");
            studio.pointer_up();
            assert_eq!(studio.piece.layer_rect(), during, "at {zoom}×: no settle-pop");
            let full = scale::resample(&source, 390, 300, None);
            assert!(
                studio.piece.layer().is_some_and(|l| *l.pixels() == full),
                "at {zoom}×: the release is full resolution"
            );
            // At 1× and closer the preview is the resample itself, where
            // it's in the view; under 1× it's coarser.
            let [vx0, vy0, vx1, vy1] = studio.camera.seen().expect("a view");
            let seen = |x: u32, y: u32| {
                let (cx, cy) = ((during.x0 + x as i32) as f32, (during.y0 + y as i32) as f32);
                cx >= vx0 && cy >= vy0 && cx + 1.0 <= vx1 && cy + 1.0 <= vy1
            };
            let same =
                preview.enumerate_pixels().filter(|&(x, y, _)| seen(x, y)).all(|(x, y, p)| p == full.get_pixel(x, y));
            assert_eq!(same, zoom >= 1.0, "at {zoom}×: coarser only under 1×");
            studio.piece.redraw();
            assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc));
        }
    }

    /// [64]'s case, measured as [58]'s warp: a corner of a noisy 1000 px and
    /// 2000 px square layer dragged out, in a 1000 × 860 view at its fit and
    /// at 1×: the press, one step of the drag (the move, its frame and what
    /// hangs off the canvas) and the release. Run in release:
    /// `cargo test --release -p zyme-canvas -- --ignored --nocapture scale_timing`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn scale_timing() {
        let steps = 30;
        for side in [1000, 2000] {
            for fit in [true, false] {
                let mut studio = new_studio();
                studio.camera.set_view(1000.0, 860.0);
                if !fit {
                    studio.camera.zoom_at((500.0, 430.0), 1.0);
                }
                let mut rng = fastrand::Rng::with_seed(64);
                let pixels =
                    RgbaImage::from_fn(side, side, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
                studio.piece.place("big".to_owned(), pixels, String::new());
                studio.piece.redraw();
                drop(studio.piece.overhang());
                let at = studio.piece.layer_rect();
                let start = std::time::Instant::now();
                studio.press(at.x1 as f32, at.y1 as f32);
                let press = start.elapsed().as_secs_f64() * 1000.0;
                assert!(matches!(studio.stroke, Some(Stroke::Scale { .. })));
                let mut shown = studio.frame();
                let start = std::time::Instant::now();
                for i in 1..=steps {
                    studio.moved(at.x1 as f32 + 4.0 * i as f32, at.y1 as f32 + 3.0 * i as f32);
                    shown = studio.frame().or(shown);
                    drop(studio.piece.overhang());
                }
                let step = start.elapsed().as_secs_f64() * 1000.0 / f64::from(steps);
                let start = std::time::Instant::now();
                studio.release();
                shown = studio.frame().or(shown);
                drop(studio.piece.overhang());
                let release = start.elapsed().as_secs_f64() * 1000.0;
                drop(shown);
                eprintln!(
                    "{side} px at zoom {:.2}: press {press:.1} ms, drag step {step:.1} ms, release {release:.1} ms",
                    studio.camera.zoom()
                );
            }
        }
    }

    /// Every layer's props and pixels: the piece, for comparing byte for
    /// byte.
    type State = Vec<(zyme_format::LayerProps, RgbaImage)>;

    fn state(studio: &Studio) -> State {
        studio.piece.doc.layers.iter().map(|layer| (layer.props.clone(), layer.pixels().clone())).collect()
    }

    /// A named gesture on a studio.
    type Gesture = (&'static str, Box<dyn Fn(&mut Studio)>);

    /// `new_studio` with undo on.
    fn undoable(cap: Cap) -> Studio {
        new_studio().with_undo(cap)
    }

    /// One of every gesture that changes the piece, on a stack with a layer
    /// hanging off the canvas: an import, each brush (Blur and Smudge grow
    /// the layer past its edge and trim it back), two warp drags, a resize,
    /// a move and a blend change. Undone one by one, the piece is what it
    /// was before each, byte for byte, its bounds and overhang included, and
    /// the view is the whole flatten; redone, what it was after. Nothing is
    /// spent or given back by either.
    #[test]
    fn every_gesture_undoes_and_redoes_exactly() {
        let mut studio = undoable(Cap::DEFAULT);
        studio.camera.set_view(900.0, 800.0);
        studio.camera.zoom_at((450.0, 400.0), 1.0);
        let mut rng = fastrand::Rng::with_seed(68);
        let mut states = vec![state(&studio)];
        let mut noisy = |w: u32, h: u32| {
            RgbaImage::from_fn(w, h, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]))
        };
        studio.piece.place("low".to_owned(), noisy(400, 300), String::new());
        states.push(state(&studio));
        studio.piece.place("hanging".to_owned(), noisy(300, 240), String::new());
        if let Some(layer) = studio.piece.layer_mut() {
            (layer.props.x, layer.props.y) = (-120, 700);
        }
        // Placed and put off the edge as one: an app never moves a layer by
        // hand, so the move is folded into the import here.
        studio.piece.set_undo(Some(Cap::DEFAULT));
        let mut states = vec![state(&studio)];
        let gestures: [Gesture; 11] = [
            (
                "erase",
                Box::new(|s| {
                    brush(s, Kind::Erase, 30.0);
                    drag_stroke(s, (-50.0, 800.0), (60.0, 840.0), 10)
                }),
            ),
            (
                "noise",
                Box::new(|s| {
                    brush(s, Kind::Noise, 40.0);
                    drag_stroke(s, (0.0, 760.0), (100.0, 820.0), 10)
                }),
            ),
            (
                "blur",
                Box::new(|s| {
                    brush(s, Kind::Blur, 50.0);
                    drag_stroke(s, (150.0, 800.0), (260.0, 820.0), 12)
                }),
            ),
            (
                "smudge",
                Box::new(|s| {
                    brush(s, Kind::Smudge, 40.0);
                    drag_stroke(s, (140.0, 760.0), (240.0, 700.0), 20)
                }),
            ),
            (
                "warp",
                Box::new(|s| {
                    s.tool = Kind::Warp;
                    drag_node(s, 5, (40.0, -30.0))
                }),
            ),
            (
                "warp again",
                Box::new(|s| {
                    s.tool = Kind::Warp;
                    drag_node(s, 0, (-30.0, -20.0))
                }),
            ),
            (
                "resize",
                Box::new(|s| {
                    s.tool = Kind::Move;
                    drag_handle(s, Handle::BottomRight, (60.0, 25.0))
                }),
            ),
            (
                "move",
                Box::new(|s| {
                    s.tool = Kind::Move;
                    let r = s.piece.layer_rect();
                    let (x, y) = ((r.x0 + r.x1) as f32 / 2.0, (r.y0 + r.y1) as f32 / 2.0);
                    stroke(s, (x, y), (x + 70.0, y - 45.0));
                }),
            ),
            ("blend", Box::new(|s| s.piece.set_blend(Blend::Multiply))),
            (
                "import",
                Box::new(|s| {
                    s.piece.place(
                        "top".to_owned(),
                        RgbaImage::from_pixel(90, 70, image::Rgba([200, 30, 60, 180])),
                        String::new(),
                    )
                }),
            ),
            (
                "erase the bottom",
                Box::new(|s| {
                    s.piece.choose(0);
                    brush(s, Kind::Erase, 40.0);
                    drag_stroke(s, (700.0, 900.0), (800.0, 1000.0), 10)
                }),
            ),
        ];
        for (name, gesture) in &gestures {
            gesture(&mut studio);
            let now = state(&studio);
            assert!(now != *states.last().expect("a state"), "{name} changed the piece");
            states.push(now);
        }
        let spent = Kind::ALL.map(|kind| studio.budget.spent(kind));
        let shown = |studio: &mut Studio| {
            studio.piece.redraw();
            *studio.piece.flat() == zyme_format::flatten(&studio.piece.doc)
        };
        for (i, (name, _)) in gestures.iter().enumerate().rev() {
            assert!(studio.key(CanvasKey::Undo), "{name} undoes");
            assert!(state(&studio) == states[i], "{name} undone, byte for byte");
            assert!(shown(&mut studio), "{name} undone: the view is the flatten");
            if i == gestures.len() - 1 {
                assert_eq!(studio.piece.current(), Some(0), "the layer it worked is current");
            }
        }
        assert!(!studio.undo(), "the import and its move came before undo was on");
        for (i, (name, _)) in gestures.iter().enumerate() {
            assert!(studio.key(CanvasKey::Redo), "{name} redoes");
            assert!(state(&studio) == states[i + 1], "{name} redone, byte for byte");
            assert!(shown(&mut studio), "{name} redone: the view is the flatten");
        }
        assert!(!studio.redo());
        assert_eq!(Kind::ALL.map(|kind| studio.budget.spent(kind)), spent, "undo never touches the budget");
        // The hanging layer still shows past the edge at its own bounds.
        studio.piece.choose(1);
        let rect = studio.piece.layer_rect();
        assert!(studio.piece.overhang().iter().any(|o| o.at == rect));
    }

    /// With undo off, as Promise has it, nothing is recorded and nothing
    /// is held: Mod + Z does nothing.
    #[test]
    fn with_undo_off_nothing_is_kept() {
        let mut studio = studio_with_a_layer();
        brush(&mut studio, Kind::Blur, 60.0);
        drag_stroke(&mut studio, (750.0, 950.0), (850.0, 1050.0), 10);
        studio.piece.set_blend(Blend::Screen);
        assert_eq!(studio.piece.history_bytes(), 0);
        let before = state(&studio);
        assert!(!studio.key(CanvasKey::Undo) && !studio.key(CanvasKey::Redo));
        assert!(state(&studio) == before);
        studio.clear(SIZE);
        assert!(studio.piece.undo_cap().is_none(), "New keeps it off");
    }

    /// A long session stays within the cap, the oldest steps going first,
    /// and what's kept still undoes exactly.
    #[test]
    fn a_long_session_stays_within_the_cap() {
        let cap = Cap { steps: 1000, bytes: 3 << 20 };
        let mut studio = undoable(cap);
        studio.piece.place(
            "test".to_owned(),
            RgbaImage::from_pixel(600, 600, image::Rgba([90, 120, 60, 255])),
            String::new(),
        );
        let mut states = vec![state(&studio)];
        for i in 0..80 {
            let tool = [Kind::Blur, Kind::Erase, Kind::Noise, Kind::Smudge][i % 4];
            brush(&mut studio, tool, 60.0);
            let y = 750.0 + (i % 20) as f32 * 25.0;
            drag_stroke(&mut studio, (550.0, y), (1050.0, y + 10.0), 12);
            assert!(studio.piece.history_bytes() <= cap.bytes, "stroke {i}: {} bytes", studio.piece.history_bytes());
            states.push(state(&studio));
        }
        let mut undone = 0;
        while studio.undo() {
            undone += 1;
            assert!(state(&studio) == states[states.len() - 1 - undone]);
        }
        assert!(undone > 3 && undone < 80, "{undone} kept of 80");
    }

    /// A new gesture after an undo ends the redos, and undo waits for a
    /// press to end.
    #[test]
    fn a_new_gesture_ends_the_redos_and_undo_waits_for_the_release() {
        let mut studio = undoable(Cap::DEFAULT);
        studio.piece.place(
            "test".to_owned(),
            RgbaImage::from_pixel(200, 200, image::Rgba([90, 90, 90, 255])),
            String::new(),
        );
        stroke(&mut studio, (800.0, 1000.0), (850.0, 1000.0));
        stroke(&mut studio, (850.0, 1000.0), (870.0, 1010.0));
        assert!(studio.undo());
        assert!(studio.piece.can_redo());
        stroke(&mut studio, (820.0, 1000.0), (800.0, 900.0));
        assert!(!studio.piece.can_redo(), "a new gesture ends the redos");
        studio.press(800.0, 900.0);
        studio.drag(810.0, 900.0);
        assert!(!studio.undo(), "not mid-gesture");
        studio.release();
        assert!(studio.undo());
        // A move back to where it started, or a press that misses, is no
        // step, so the redo is still there.
        stroke(&mut studio, (800.0, 1000.0), (800.0, 1000.0));
        studio.tool = Kind::Warp;
        stroke(&mut studio, (5.0, 5.0), (40.0, 40.0));
        assert!(studio.piece.can_redo(), "nothing changed, nothing recorded");
    }

    /// What undo adds to a stroke across the whole canvas on a 1600 × 2000
    /// layer (the press's copy of the layer, the release's comparison and
    /// crops), against the same stroke with undo off. Run in release:
    /// `cargo test --release -p zyme-canvas -- --ignored --nocapture undo_timing`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn undo_timing() {
        let runs = 10;
        for on in [false, true] {
            let mut studio = if on { undoable(Cap::DEFAULT) } else { new_studio() };
            let mut rng = fastrand::Rng::with_seed(68);
            let pixels =
                RgbaImage::from_fn(SIZE.0, SIZE.1, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
            studio.piece.place("big".to_owned(), pixels, String::new());
            brush(&mut studio, Kind::Erase, 80.0);
            let (mut press, mut release, mut undo) = (0.0, 0.0, 0.0);
            for i in 0..runs {
                let y = 200.0 + 150.0 * i as f32;
                let start = std::time::Instant::now();
                studio.press(100.0, y);
                press += start.elapsed().as_secs_f64() * 1000.0;
                studio.drag(1500.0, y + 40.0);
                let start = std::time::Instant::now();
                studio.release();
                release += start.elapsed().as_secs_f64() * 1000.0;
            }
            let start = std::time::Instant::now();
            for _ in 0..runs {
                studio.undo();
            }
            undo += start.elapsed().as_secs_f64() * 1000.0;
            let n = f64::from(runs);
            eprintln!(
                "undo {}: press {:.1} ms, release {:.1} ms, undo {:.1} ms; {} MB held",
                if on { "on" } else { "off" },
                press / n,
                release / n,
                undo / n,
                studio.piece.history_bytes() >> 20
            );
        }
    }

    /// Undoing a warp drag drops the kept lattice: the next warp starts a
    /// fresh one over the layer as it's back to. Undoing a move keeps it.
    #[test]
    fn undo_and_the_kept_lattice() {
        let (studio, ..) = studio_with_a_noisy_layer();
        let mut studio = studio.with_undo(Cap::DEFAULT);
        drag_node(&mut studio, 5, (40.0, -30.0));
        drag_node(&mut studio, 0, (-20.0, -20.0));
        studio.tool = Kind::Move;
        let r = studio.piece.layer_rect();
        stroke(&mut studio, (r.x0 as f32 + 100.0, r.y0 as f32 + 100.0), (r.x0 as f32 + 130.0, r.y0 as f32 + 90.0));
        let kept = studio.piece.bend().map(|bend| bend.lattice.clone());
        assert!(studio.undo(), "the move");
        assert_eq!(studio.piece.bend().map(|bend| bend.lattice.clone()), kept, "a move's undo keeps it");
        assert!(studio.undo(), "the second warp");
        assert!(studio.piece.bend().is_none(), "the lattice is dropped");
        studio.tool = Kind::Warp;
        let rect = studio.piece.layer_rect();
        assert_eq!(node_at(&studio, 0), (rect.x0 as f32, rect.y0 as f32));
        assert_eq!(node_at(&studio, 15), (rect.x1 as f32, rect.y1 as f32));
    }

    /// A whole-document change (Canvas size, [79]) is one step that swaps
    /// the document back and forth.
    #[test]
    fn a_whole_document_change_is_one_step() {
        let mut studio = undoable(Cap::DEFAULT);
        studio.piece.place(
            "test".to_owned(),
            RgbaImage::from_pixel(200, 200, image::Rgba([90, 90, 90, 255])),
            String::new(),
        );
        let before = state(&studio);
        let (doc, current) = (studio.piece.doc.clone(), studio.piece.current());
        studio.piece.doc.layers.clear();
        studio.piece.choose(0);
        studio.piece.record_whole(doc, current);
        let after = state(&studio);
        assert!(studio.undo());
        assert!(state(&studio) == before);
        assert!(studio.redo());
        assert!(state(&studio) == after);
    }

    /// A warp drag on a noisy 1000 px and 2000 px square layer, centred, in a
    /// 1000 × 860 view (about the opening window's) at its fit and at 1×: what one step of the drag costs
    /// (the move, its frame, and what hangs off the canvas), and the release.
    /// Run in release:
    /// `cargo test --release -p zyme-canvas -- --ignored --nocapture warp_timing`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn warp_timing() {
        let steps = 30;
        for side in [1000, 2000] {
            for fit in [true, false] {
                let mut studio = new_studio();
                studio.camera.set_view(1000.0, 860.0);
                if !fit {
                    studio.camera.zoom_at((500.0, 430.0), 1.0);
                }
                let mut rng = fastrand::Rng::with_seed(58);
                let pixels =
                    RgbaImage::from_fn(side, side, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
                studio.piece.place("big".to_owned(), pixels, String::new());
                studio.piece.redraw();
                drop(studio.piece.overhang());
                studio.tool = Kind::Warp;
                let (x, y) = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
                let start = std::time::Instant::now();
                studio.press(x, y);
                let press = start.elapsed().as_secs_f64() * 1000.0;
                assert!(studio.stroke.is_some());
                let mut shown = studio.frame();
                let start = std::time::Instant::now();
                for i in 1..=steps {
                    studio.moved(x - 2.0 * i as f32, y - 3.0 * i as f32);
                    shown = studio.frame().or(shown);
                    drop(studio.piece.overhang());
                }
                let step = start.elapsed().as_secs_f64() * 1000.0 / f64::from(steps);
                let start = std::time::Instant::now();
                studio.release();
                shown = studio.frame().or(shown);
                drop(studio.piece.overhang());
                let release = start.elapsed().as_secs_f64() * 1000.0;
                drop(shown);
                eprintln!(
                    "{side} px at zoom {:.2}: press {press:.1} ms, drag step {step:.1} ms, release {release:.1} ms",
                    studio.camera.zoom()
                );
            }
        }
    }

    /// The sizes the tests of any size run at: Promise's 4:5, landscape and
    /// portrait the other way, and an odd small one.
    const SIZES: [(u32, u32); 4] = [(1600, 2000), (2400, 1600), (1200, 2400), (777, 333)];

    /// A studio `size` pixels, undo on, the camera fitted in a 900 × 800 view.
    fn sized(size: (u32, u32)) -> Studio {
        let mut studio = Canvas::new(&Kind::ALL, Counted::default(), size).with_undo(Cap::DEFAULT);
        studio.camera.set_view(900.0, 800.0);
        studio
    }

    /// The view as shown: its size and its pixels, on white.
    fn shown(studio: &mut Studio) -> (u32, u32, bool) {
        let image = studio.piece.redraw().and_then(|image| image.to_rgb8()).expect("a frame");
        let flat = zyme_format::flatten(&studio.piece.doc);
        let white = |c: u8, a: u8| ((u32::from(c) * u32::from(a) + 255 * (255 - u32::from(a)) + 127) / 255) as u8;
        let same =
            image.as_slice().iter().zip(flat.pixels()).all(|(shown, p)| {
                (shown.r, shown.g, shown.b) == (white(p[0], p[3]), white(p[1], p[3]), white(p[2], p[3]))
            });
        (image.width(), image.height(), same && *studio.piece.flat() == flat)
    }

    /// At every size, a picture lands centred and fitted within 65% of it,
    /// the view is the piece's size and its flatten, the camera fits it, a
    /// Blur reaches the whole canvas, what hangs off its edge shows past it,
    /// and Save writes the piece at its own size.
    #[test]
    fn any_size_places_draws_reaches_and_saves() {
        let dir = std::env::temp_dir().join(format!("zyme-canvas-sizes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        for size in SIZES {
            let (width, height) = size;
            let mut studio = sized(size);
            assert_eq!(studio.piece.size(), size);
            assert!(
                close(studio.camera.to_screen(width as f32 / 2.0, height as f32 / 2.0), (450.0, 400.0)),
                "{size:?} centred"
            );
            let picture = piece::fit(RgbaImage::from_pixel(5000, 3000, image::Rgba([40, 90, 160, 255])), size);
            let (pw, ph) = picture.dimensions();
            assert!(
                pw as f32 <= 0.65 * width as f32 + 0.5 && ph as f32 <= 0.65 * height as f32 + 0.5,
                "{size:?}: {pw} × {ph}"
            );
            assert!(
                pw as f32 >= 0.65 * width as f32 - 1.0 || ph as f32 >= 0.65 * height as f32 - 1.0,
                "{size:?}: as large as fits"
            );
            studio.piece.place("picture".to_owned(), picture, String::new());
            let at = studio.piece.layer_rect();
            // Centred, to the pixel an odd size allows.
            assert!(
                (at.x0 + at.x1 - width as i32).abs() <= 2 && (at.y0 + at.y1 - height as i32).abs() <= 2,
                "{size:?}: {at:?}"
            );
            assert_eq!(shown(&mut studio), (width, height, true), "{size:?}: the view");

            // Blur grows the layer to cover the whole canvas for the stroke.
            brush(&mut studio, Kind::Blur, 40.0);
            studio.press(at.x0 as f32 + 10.0, at.y0 as f32 + 10.0);
            assert_eq!(studio.piece.layer_rect(), at.union(studio.piece.bounds()), "{size:?}: Blur reaches the canvas");
            studio.drag(at.x0 as f32 - 30.0, at.y0 as f32 + 10.0);
            studio.release();
            assert_eq!(shown(&mut studio), (width, height, true), "{size:?}: after the blur");

            // Off the right edge, it hangs off and shows past it.
            if let Some(layer) = studio.piece.layer_mut() {
                layer.props.x = width as i32 - 40;
            }
            studio.piece.touch(studio.piece.bounds());
            let rect = studio.piece.layer_rect();
            assert!(studio.piece.overhang().iter().any(|o| o.at == rect), "{size:?}: overhang");
            assert_eq!(shown(&mut studio), (width, height, true), "{size:?}: hanging");

            let path = studio.piece.save(Some(&dir.join(format!("{width}x{height}")))).expect("saved");
            let doc = zyme_format::load(&path).expect("loaded");
            assert_eq!((doc.width, doc.height), size, "saved at its size");
            assert_eq!(zyme_format::flatten(&doc), zyme_format::flatten(&studio.piece.doc));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Canvas size, at every size, grown and shrunk around each of the nine
    /// anchors: the layers keep their pixels and move with the anchor (what
    /// falls past the new edge hangs off), the view and the camera follow,
    /// and it's one undo step that puts back the size, the fit, the view and
    /// every layer exactly, and redoes as exactly.
    #[test]
    fn canvas_size_grows_and_shrinks_around_each_anchor() {
        for size in SIZES {
            for to in [(size.0 + 301, size.1 + 120), (size.0 / 2, size.1 * 2 / 3), (size.1, size.0)] {
                for anchor in piece::Anchor::ALL {
                    let mut studio = sized(size);
                    let mut rng = fastrand::Rng::with_seed(79);
                    let mut noisy = |w: u32, h: u32| {
                        RgbaImage::from_fn(w, h, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]))
                    };
                    studio.piece.place("low".to_owned(), noisy(size.0 / 2, size.1 / 3), String::new());
                    studio.piece.place("hanging".to_owned(), noisy(200, 150), String::new());
                    if let Some(layer) = studio.piece.layer_mut() {
                        (layer.props.x, layer.props.y) = (-60, size.1 as i32 - 100);
                    }
                    studio.piece.touch(studio.piece.bounds());
                    shown(&mut studio);
                    // The imports came before: only Canvas size is a step.
                    studio.piece.set_undo(Some(Cap::DEFAULT));
                    let (before, fit) = (state(&studio), (studio.camera.zoom(), studio.camera.origin()));
                    let label = format!("{size:?} to {to:?} at {anchor:?}");

                    assert!(studio.resize_canvas(to, anchor), "{label}");
                    assert_eq!(studio.piece.size(), to, "{label}");
                    let along = |part: u8, from: u32, to: u32| match part {
                        0 => 0,
                        1 => (to as i32 - from as i32).div_euclid(2),
                        _ => to as i32 - from as i32,
                    };
                    let (dx, dy) = (along(anchor.column, size.0, to.0), along(anchor.row, size.1, to.1));
                    let after = state(&studio);
                    for ((was, pixels), (now, kept)) in before.iter().zip(&after) {
                        assert!(pixels == kept, "{label}: pixels kept");
                        assert_eq!((now.x, now.y), (was.x + dx, was.y + dy), "{label}: moved with the anchor");
                    }
                    assert_eq!(studio.camera.canvas(), (to.0 as f32, to.1 as f32), "{label}");
                    assert!(
                        close(studio.camera.to_screen(to.0 as f32 / 2.0, to.1 as f32 / 2.0), (450.0, 400.0)),
                        "{label}: refitted"
                    );
                    assert_eq!(shown(&mut studio), (to.0, to.1, true), "{label}: the view");
                    let canvas = studio.piece.bounds();
                    let hanging = studio
                        .piece
                        .doc
                        .layers
                        .iter()
                        .filter(|layer| {
                            let at = Rect::sized(
                                layer.props.x,
                                layer.props.y,
                                layer.pixels().width(),
                                layer.pixels().height(),
                            );
                            canvas.union(at) != canvas
                        })
                        .count();
                    assert_eq!(studio.piece.overhang().len(), hanging, "{label}: what falls off hangs off");
                    assert!(studio.piece.unsaved);

                    assert!(studio.undo(), "{label}: undoes");
                    assert!(state(&studio) == before, "{label}: undone, byte for byte");
                    assert_eq!(studio.piece.size(), size);
                    assert_eq!((studio.camera.zoom(), studio.camera.origin()), fit, "{label}: the old fit");
                    assert_eq!(shown(&mut studio), (size.0, size.1, true), "{label}: undone view");
                    assert!(!studio.undo(), "{label}: one step");
                    assert!(studio.redo(), "{label}: redoes");
                    assert!(state(&studio) == after, "{label}: redone, byte for byte");
                    assert_eq!(studio.camera.canvas(), (to.0 as f32, to.1 as f32));
                    assert_eq!(shown(&mut studio), (to.0, to.1, true), "{label}: redone view");
                    assert_eq!(studio.piece.history_bytes(), 0, "{label}: it keeps no pixels");
                }
            }
        }
    }

    /// Canvas size waits for a press to end, and the same size is no change.
    #[test]
    fn canvas_size_waits_for_the_press() {
        let mut studio = sized((1600, 2000));
        studio.piece.place(
            "test".to_owned(),
            RgbaImage::from_pixel(200, 200, image::Rgba([90, 90, 90, 255])),
            String::new(),
        );
        assert!(!studio.resize_canvas((1600, 2000), piece::Anchor::CENTRE), "the same size");
        studio.press(800.0, 1000.0);
        assert!(!studio.resize_canvas((2000, 2000), piece::Anchor::CENTRE), "not mid-drag");
        studio.release();
        assert!(studio.resize_canvas((2000, 2000), piece::Anchor::CENTRE));
        assert_eq!(studio.piece.size(), (2000, 2000));
        // New at another size starts there, refitted, with no history.
        studio.clear((2560, 1440));
        assert_eq!((studio.piece.size(), studio.camera.canvas()), ((2560, 1440), (2560.0, 1440.0)));
        assert!(!studio.piece.can_undo());
    }

    /// Every layer's props and pixels, and which is current: the piece as
    /// undo must put it back.
    fn layers(studio: &Studio) -> (Vec<(zyme_format::LayerProps, RgbaImage)>, Option<usize>) {
        let layers =
            studio.piece.doc.layers.iter().map(|layer| (layer.props.clone(), layer.pixels().clone())).collect();
        (layers, studio.piece.current())
    }

    /// A stack of three with the middle one current, and undo on.
    fn selecting() -> Studio {
        let mut studio = studio_with_a_stack().with_undo(Cap::DEFAULT);
        studio.piece.choose(2);
        studio
    }

    /// The canvas's mask with `rect` selected, white.
    fn mask(rect: Rect) -> GrayImage {
        GrayImage::from_fn(SIZE.0, SIZE.1, |x, y| {
            let inside = (rect.x0..rect.x1).contains(&(x as i32)) && (rect.y0..rect.y1).contains(&(y as i32));
            image::Luma([if inside { 255 } else { 0 }])
        })
    }

    /// Select all, Deselect, Invert and Feather change the selection and
    /// nothing else: no step, no change to the piece.
    #[test]
    fn selection_operations_change_only_the_selection() {
        let mut studio = selecting();
        let before = layers(&studio);
        assert!(studio.selection().is_none());
        assert!(studio.selecting(SelectKey::All));
        assert_eq!(studio.selection().map(Selection::bounds), Some(studio.piece.bounds()));
        assert!(studio.selecting(SelectKey::Invert));
        assert!(studio.selection().is_none(), "everything inverted is nothing");
        assert!(studio.selecting(SelectKey::Invert), "nothing inverted is everything");
        assert!(studio.selection().is_some());
        assert!(studio.selecting(SelectKey::Deselect));
        assert!(!studio.selecting(SelectKey::Deselect), "nothing to deselect");
        assert!(!studio.selecting(SelectKey::Feather), "nothing to feather");
        let rect = Rect::sized(700, 900, 200, 160);
        assert!(studio.select(mask(rect), Combine::Replace));
        studio.feather = 6.0;
        assert!(studio.selecting(SelectKey::Feather));
        let soft = studio.selection().expect("feathered");
        assert!(soft.at(700, 980) > 0 && soft.at(700, 980) < 255, "the edge is soft");
        assert_eq!(soft.at(800, 980), 255);
        assert!(!studio.select(GrayImage::new(10, 10), Combine::Replace), "another size");
        assert!(layers(&studio) == before, "the piece is untouched");
        assert!(!studio.piece.can_undo(), "no step");
    }

    /// Delete, Copy and Cut each work on the current layer only, are one
    /// step each, and undo and redo byte for byte; with nothing selected,
    /// only Copy does anything (it duplicates the layer). The selection runs off
    /// the layer's left edge, so the new layer is trimmed to both.
    #[test]
    fn delete_copy_and_cut_are_one_step_each() {
        for key in [SelectKey::Delete, SelectKey::Copy, SelectKey::Cut] {
            let mut studio = selecting();
            if key == SelectKey::Copy {
                // With nothing selected, Copy duplicates the layer ([102]).
                assert!(studio.selecting(key), "Copy: nothing selected duplicates");
                assert!(studio.undo());
            } else {
                assert!(!studio.selecting(key), "{key:?}: nothing selected");
            }
            let source = studio.piece.layer_rect();
            let rect = Rect { x0: source.x0 - 20, y0: source.y0 + 30, x1: source.x0 + 60, y1: source.y0 + 80 };
            studio.select(mask(rect), Combine::Replace);
            let before = layers(&studio);
            assert!(studio.selecting(key), "{key:?}");
            let after = layers(&studio);
            assert!(studio.piece.unsaved);
            let count = before.0.len();
            let inside = (source.x0 + 10, source.y0 + 50);
            assert!(before.0[..2] == after.0[..2], "{key:?}: the layers below untouched");
            match key {
                SelectKey::Delete => {
                    assert_eq!(after.0.len(), count);
                    assert_eq!(alpha_at(&studio, inside.0, inside.1), 0, "cleared");
                }
                _ => {
                    assert_eq!(after.0.len(), count + 1, "{key:?}: a layer added");
                    assert_eq!(after.1, Some(3), "{key:?}: directly above, and worked on");
                    assert_eq!(studio.piece.layer_rect(), rect.intersect(source), "{key:?}: trimmed, where it was");
                    let (copied, from) = (&after.0[3], &before.0[2]);
                    assert_eq!((copied.0.blend, copied.0.opacity), (from.0.blend, from.0.opacity));
                    let (lx, ly) = ((inside.0 - source.x0) as u32, (inside.1 - source.y0) as u32);
                    let (cx, cy) =
                        ((inside.0 - rect.intersect(source).x0) as u32, (inside.1 - rect.intersect(source).y0) as u32);
                    assert_eq!(copied.1.get_pixel(cx, cy), from.1.get_pixel(lx, ly), "{key:?}: the pixels themselves");
                    let left = after.0[2].1.get_pixel(lx, ly)[3];
                    assert_eq!(
                        left == 0,
                        key == SelectKey::Cut || from.1.get_pixel(lx, ly)[3] == 0,
                        "{key:?}: cut clears, copy keeps"
                    );
                }
            }
            assert!(studio.undo(), "{key:?}: undoes");
            assert!(layers(&studio) == before, "{key:?}: undone, byte for byte");
            assert!(!studio.piece.can_undo(), "{key:?}: one step");
            assert!(studio.redo(), "{key:?}: redoes");
            assert!(layers(&studio) == after, "{key:?}: redone, byte for byte");
            assert!(studio.selection().is_some(), "{key:?}: the selection stays");
        }
    }

    /// Nothing selected of the layer is nothing done; a selection doesn't
    /// outlive New or a Canvas size.
    #[test]
    fn the_selection_ends_with_the_canvas() {
        let mut studio = selecting();
        studio.select(mask(Rect::sized(0, 0, 10, 10)), Combine::Replace);
        for key in [SelectKey::Delete, SelectKey::Copy, SelectKey::Cut] {
            assert!(!studio.selecting(key), "{key:?}: nothing of the layer");
        }
        assert!(!studio.piece.can_undo());
        let changes = studio.selection_changes();
        assert!(studio.resize_canvas((1800, 2000), piece::Anchor::CENTRE));
        assert!(studio.selection().is_none(), "Canvas size drops it");
        assert_ne!(studio.selection_changes(), changes, "and the ants know");
        studio.selecting(SelectKey::All);
        studio.clear(SIZE);
        assert!(studio.selection().is_none(), "New drops it");
        studio.selecting(SelectKey::All);
        assert_eq!(studio.pointer_down(10.0, 10.0, true), None, "a pan");
        assert!(!studio.selecting(SelectKey::Deselect), "not during a press");
    }

    /// Photoshop's modifiers and modes ([96]): Alt subtracts and Shift +
    /// Alt intersects, as Mod and Shift + Mod do; with none held, the
    /// panel's mode decides, and a click no longer deselects under Add.
    #[test]
    fn alt_and_the_panel_mode_meet_the_selection() {
        let mut studio = outlining(Kind::Marquee);
        let (a, b) = (on_screen(&studio, 100.0, 100.0), on_screen(&studio, 300.0, 300.0));
        outline_drag(&mut studio, a, b, false, false);
        let whole = selected(&studio);
        let (c, d) = (on_screen(&studio, 200.0, 100.0), on_screen(&studio, 300.0, 300.0));
        studio.alt.set(true);
        outline_drag(&mut studio, c, d, false, false);
        let left = selected(&studio);
        assert!(left > 0 && left < whole * 3 / 5, "Alt subtracts: {left} of {whole}");
        outline_drag(&mut studio, a, b, false, false);
        studio.alt.set(false);
        outline_drag(&mut studio, a, b, false, false);
        studio.alt.set(true);
        outline_drag(&mut studio, c, d, true, false);
        studio.alt.set(false);
        assert!(selected(&studio) < whole * 3 / 5, "Shift + Alt intersects");
        studio.combine = Combine::Add;
        outline_drag(&mut studio, a, b, false, false);
        assert_eq!(selected(&studio), whole, "the panel's Add, with nothing held");
        studio.pointer_down(a.0 + 400.0, a.1 + 400.0, false);
        studio.pointer_up();
        assert!(studio.selection().is_some(), "a click under Add keeps it");
        studio.combine = Combine::Subtract;
        studio.shift.set(true);
        outline_drag(&mut studio, c, d, true, false);
        assert_eq!(selected(&studio), whole, "Shift held overrides the panel");
    }

    /// Reselect brings back what Deselect dropped, once.
    #[test]
    fn reselect_brings_back_the_dropped_selection() {
        let mut studio = selecting();
        assert!(!studio.selecting(SelectKey::Reselect), "nothing dropped");
        studio.select(mask(Rect::sized(40, 60, 100, 80)), Combine::Replace);
        let before = studio.selection().map(|s| s.mask().clone());
        assert!(studio.selecting(SelectKey::Deselect));
        assert!(studio.selecting(SelectKey::Reselect));
        assert_eq!(studio.selection().map(|s| s.mask().clone()), before);
        assert!(!studio.selecting(SelectKey::Reselect), "only once");
    }

    /// A layer's alpha or its mask loads as a selection where the layer
    /// sits, met as asked ([96]).
    #[test]
    fn a_layer_or_its_mask_loads_as_a_selection() {
        let mut studio = selecting();
        let rect = studio.piece.layer_rect();
        let index = studio.piece.current().expect("a layer");
        assert!(!studio.load_selection(index, true, Combine::Replace), "no mask to load");
        assert!(studio.load_selection(index, false, Combine::Replace));
        let loaded = studio.selection().expect("the layer's alpha").bounds();
        assert_eq!(rect.intersect(loaded), loaded, "inside the layer");
        let half = Rect { x1: (rect.x0 + rect.x1) / 2, ..rect };
        studio.select(mask(half), Combine::Replace);
        assert!(studio.mask_op(mask::MaskOp::AddHidden), "hides the selection");
        let layer = studio.piece.layer().expect("a layer");
        assert_eq!(layer.mask.as_ref().map(|m| m.at(0, 0)), Some(0), "hidden inside the selection");
        studio.selecting(SelectKey::Deselect);
        assert!(studio.load_selection(index, true, Combine::Replace));
        let from_mask = studio.selection().expect("the mask");
        assert_eq!((from_mask.at(half.x0 + 1, half.y0 + 1), from_mask.at(half.x1 + 1, half.y0 + 1)), (0, 255));
        assert!(studio.load_selection(index, true, Combine::Subtract));
        assert!(studio.selection().is_none(), "the mask taken from itself is nothing");
    }

    /// Viewing a mask alone draws it as grey over the whole canvas, and
    /// choosing another layer ends it.
    #[test]
    fn a_mask_is_viewed_alone() {
        let mut studio = selecting();
        assert!(studio.piece.add_mask(None, true), "all black");
        studio.piece.redraw();
        assert!(studio.piece.view_mask(true));
        assert!(studio.piece.viewing_mask());
        studio.piece.redraw().expect("redrawn whole");
        assert_eq!(studio.piece.flat().get_pixel(0, 0).0, [0, 0, 0, 255], "the mask's outside is its default, black");
        assert!(studio.piece.view_mask(false));
        studio.piece.redraw().expect("redrawn whole");
        assert_ne!(studio.piece.flat().get_pixel(0, 0).0, [0, 0, 0, 255], "the piece again");
        studio.piece.view_mask(true);
        studio.piece.choose(0);
        assert!(!studio.piece.viewing_mask(), "another layer ends it");
    }

    /// A selection tool's drag on the screen from `from` to `to` (screen
    /// pixels), across and then down, with Shift (`shift`) and Mod
    /// (`command`) at the press: a marquee from corner to corner, a freehand
    /// lasso a right triangle.
    fn outline_drag(studio: &mut Studio, from: (f32, f32), to: (f32, f32), shift: bool, command: bool) {
        studio.shift.set(shift);
        studio.pointer_down(from.0, from.1, command);
        let turn = (to.0, from.1);
        for (a, b) in [(from, turn), (turn, to)] {
            for i in 1..=8 {
                let t = i as f32 / 8.0;
                studio.pointer_moved(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            }
        }
        studio.pointer_up();
        studio.shift.set(false);
    }

    /// The screen point of the canvas point (`x`, `y`).
    fn on_screen(studio: &Studio, x: f32, y: f32) -> (f32, f32) {
        let (ox, oy) = studio.camera.origin();
        (ox + x * studio.camera.zoom(), oy + y * studio.camera.zoom())
    }

    /// How many canvas pixels are selected at least half.
    fn selected(studio: &Studio) -> usize {
        studio.selection().map_or(0, |selection| selection.mask().iter().filter(|&&m| m >= 128).count())
    }

    /// A studio at zoom 1 with a stack, undo on, for the selection tools.
    fn outlining(tool: Kind) -> Studio {
        let mut studio = selecting();
        studio.camera.set_view(900.0, 800.0);
        studio.camera.zoom_at((450.0, 400.0), 1.0);
        studio.tool = tool;
        studio
    }

    /// Marquee in each shape and freehand Lasso replace, add to (Shift),
    /// subtract from (Mod) and intersect with (both) the selection, touching
    /// nothing of the piece and making no step.
    #[test]
    fn each_dragged_outline_replaces_adds_and_subtracts() {
        for (tool, shape) in
            [(Kind::Marquee, Shape::Rectangle), (Kind::Marquee, Shape::Ellipse), (Kind::Lasso, Shape::Rectangle)]
        {
            let mut studio = outlining(tool);
            studio.marquee.shape = shape;
            studio.marquee.finish.anti_alias = false;
            studio.lasso.finish.anti_alias = false;
            let before = layers(&studio);
            let zoom = studio.camera.zoom();
            let (a, b) = (on_screen(&studio, 100.0, 100.0), on_screen(&studio, 500.0, 400.0));
            outline_drag(&mut studio, a, b, false, false);
            let one = selected(&studio);
            assert!(one > 0, "{tool:?} {shape:?}: something selected");
            let selection = studio.selection().expect("selected");
            match (tool, shape) {
                (Kind::Marquee, Shape::Rectangle) => {
                    assert_eq!(selection.bounds(), Rect { x0: 100, y0: 100, x1: 500, y1: 400 })
                }
                (Kind::Marquee, Shape::Ellipse) => {
                    assert_eq!(selection.at(300, 250), 255, "the middle");
                    assert_eq!(selection.at(105, 105), 0, "the box's corner");
                }
                // Across, down, and straight back.
                _ => {
                    assert_eq!(selection.at(450, 150), 255, "inside");
                    assert_eq!(selection.at(150, 350), 0, "past the closing line");
                }
            }
            let (c, d) = (on_screen(&studio, 400.0, 300.0), on_screen(&studio, 800.0, 700.0));
            outline_drag(&mut studio, c, d, true, false);
            let added = selected(&studio);
            assert!(added > one, "{tool:?} {shape:?}: Shift adds");
            outline_drag(&mut studio, c, d, false, true);
            let taken = selected(&studio);
            assert!(taken < added && taken <= one, "{tool:?} {shape:?}: Mod subtracts ({taken} of {added})");
            outline_drag(&mut studio, a, b, false, false);
            outline_drag(&mut studio, c, d, true, true);
            assert!(selected(&studio) < one, "{tool:?} {shape:?}: both intersect");
            assert!(layers(&studio) == before, "{tool:?} {shape:?}: the piece untouched");
            assert!(!studio.piece.can_undo(), "{tool:?} {shape:?}: no step");
            assert!((studio.camera.zoom() - zoom).abs() < f32::EPSILON, "Mod didn't pan or zoom");
        }
    }

    /// A freehand lasso follows the drag and closes straight back.
    #[test]
    fn a_freehand_lasso_follows_the_drag() {
        let mut studio = outlining(Kind::Lasso);
        studio.lasso.finish.anti_alias = false;
        let points = [(200.0, 200.0), (600.0, 200.0), (600.0, 600.0)];
        let screen: Vec<(f32, f32)> = points.iter().map(|&(x, y)| on_screen(&studio, x, y)).collect();
        studio.pointer_down(screen[0].0, screen[0].1, false);
        for pair in screen.windows(2) {
            for i in 1..=20 {
                let t = i as f32 / 20.0;
                studio.pointer_moved(pair[0].0 + (pair[1].0 - pair[0].0) * t, pair[0].1 + (pair[1].1 - pair[0].1) * t);
            }
        }
        assert!(
            studio.outlining() && studio.outline_dashes().iter().any(|set| !set.is_empty()),
            "it shows as it's drawn"
        );
        studio.pointer_up();
        assert!(!studio.outlining());
        let area = selected(&studio) as f32;
        assert!((area - 80_000.0).abs() < 1000.0, "half of 400 × 400: {area}");
        let selection = studio.selection().expect("selected");
        assert_eq!(selection.at(550, 250), 255);
        assert_eq!(selection.at(250, 550), 0, "past the closing line");
    }

    /// A polygon lasso: clicks add corners, a click on the first closes it,
    /// Enter closes it, Esc cancels it; between clicks it follows the
    /// pointer, and Mod at its first click subtracts.
    #[test]
    fn a_polygon_lasso_closes_on_its_first_corner_or_enter() {
        let mut studio = outlining(Kind::Lasso);
        studio.lasso.trace = Trace::Polygon;
        studio.lasso.finish.anti_alias = false;
        let corners = [(100.0, 100.0), (500.0, 100.0), (500.0, 500.0), (100.0, 500.0)];
        let click = |studio: &mut Studio, (x, y): (f32, f32), command: bool| {
            let (sx, sy) = on_screen(studio, x, y);
            studio.pointer_down(sx, sy, command);
            studio.pointer_up();
        };
        for &corner in &corners {
            click(&mut studio, corner, false);
            assert!(studio.tracing(), "open between clicks");
            assert!(studio.abandonable(), "Esc can cancel it");
        }
        let (hx, hy) = on_screen(&studio, 300.0, 600.0);
        assert_eq!(studio.pointer_moved(hx, hy), Moved::Frame, "the pointer reaches it without a press");
        assert!(studio.outline_dashes().iter().any(|set| set.contains("600.0")));
        click(&mut studio, (104.0, 97.0), false);
        assert!(!studio.tracing(), "closed on its first corner");
        assert_eq!(selected(&studio), 400 * 400);

        // Enter closes; Mod at the first click subtracts.
        for &corner in &[(200.0, 200.0), (300.0, 200.0), (300.0, 300.0)] {
            click(&mut studio, corner, corner == (200.0, 200.0));
        }
        assert!(studio.key(CanvasKey::Close));
        assert!(!studio.tracing());
        assert!(selected(&studio) < 400 * 400 && selected(&studio) > 400 * 400 - 6000, "a triangle taken out");

        // Esc cancels, and the selection stays.
        let before = selected(&studio);
        for &corner in &corners[..3] {
            click(&mut studio, corner, false);
        }
        assert!(studio.key(CanvasKey::BackOut));
        assert!(!studio.tracing() && !studio.outlining());
        assert_eq!(selected(&studio), before);
        assert!(!studio.key(CanvasKey::Close), "nothing to close");

        // Another tool, or the other mode, drops an open one.
        click(&mut studio, (10.0, 10.0), false);
        assert!(studio.tracing());
        assert!(studio.choose_tool(Kind::Marquee));
        assert!(!studio.outlining());
    }

    /// A drag under 6 screen px a side is a click: without a modifier it
    /// deselects, with one it does nothing; at a lower zoom the same canvas
    /// drag is smaller on screen.
    #[test]
    fn a_small_drag_is_a_click_that_deselects() {
        for tool in [Kind::Marquee, Kind::Lasso] {
            let mut studio = outlining(tool);
            studio.selecting(SelectKey::All);
            let a = on_screen(&studio, 300.0, 300.0);
            outline_drag(&mut studio, a, (a.0 + 5.0, a.1 + 4.0), true, false);
            assert!(studio.selection().is_some(), "{tool:?}: Shift + click does nothing");
            outline_drag(&mut studio, a, (a.0 + 5.0, a.1 + 4.0), false, true);
            assert!(studio.selection().is_some(), "{tool:?}: Mod + click does nothing");
            outline_drag(&mut studio, a, (a.0 + 5.0, a.1 + 5.0), false, false);
            assert!(studio.selection().is_none(), "{tool:?}: a click deselects");
            studio.marquee.shape = Shape::Rectangle;
            outline_drag(&mut studio, a, (a.0 + 7.0, a.1 + 3.0), false, false);
            assert!(studio.selection().is_some(), "{tool:?}: 7 px across is a drag");
        }
    }

    /// Mod with a selection tool subtracts and never pans; Space still pans;
    /// and the hand shows only for Space.
    #[test]
    fn mod_subtracts_and_space_still_pans() {
        let mut studio = outlining(Kind::Marquee);
        studio.hand.key(NavKey::Control, true);
        assert!(!studio.hand_out(), "no grab cursor for Mod");
        assert_eq!(studio.pointer_down(10.0, 10.0, true), Some(Pressed::Started));
        assert!(!studio.panning());
        studio.pointer_up();
        studio.hand.key(NavKey::Control, false);
        studio.hand.key(NavKey::Space, true);
        assert!(studio.hand_out());
        assert_eq!(studio.pointer_down(10.0, 10.0, false), None);
        assert!(studio.panning());
        studio.pointer_up();
        studio.hand.key(NavKey::Space, false);
        studio.tool = Kind::Blur;
        studio.hand.key(NavKey::Control, true);
        assert!(studio.hand_out(), "Mod is the hand to every other tool");
    }

    /// Esc during a marquee's drag cancels it; the selection is as it was.
    #[test]
    fn esc_cancels_a_marquee_drag() {
        let mut studio = outlining(Kind::Marquee);
        studio.pointer_down(100.0, 100.0, false);
        studio.pointer_moved(300.0, 300.0);
        assert!(studio.abandonable());
        studio.back_out();
        assert!(!studio.pressing() && !studio.outlining());
        studio.pointer_moved(400.0, 400.0);
        studio.pointer_up();
        assert!(studio.selection().is_none());
    }

    /// The tools need no layer, and their feather reaches the mask; the
    /// selection's operations work on what they make.
    #[test]
    fn the_operations_work_on_what_the_tools_make() {
        let mut empty = Canvas::new(&Kind::ALL, Counted::default(), SIZE);
        empty.tool = Kind::Marquee;
        assert_eq!(empty.press(10.0, 10.0), Pressed::Started, "no layer needed");
        empty.drag(400.0, 400.0);
        empty.release();
        assert!(empty.selection().is_some());

        let mut studio = outlining(Kind::Marquee);
        studio.marquee.finish.feather = 5.0;
        let source = studio.piece.layer_rect();
        let (a, b) = (
            on_screen(&studio, source.x0 as f32 + 20.0, source.y0 as f32 + 20.0),
            on_screen(&studio, source.x0 as f32 + 120.0, source.y0 as f32 + 90.0),
        );
        outline_drag(&mut studio, a, b, false, false);
        let edge = studio.selection().map_or(0, |s| s.at(source.x0 + 20, source.y0 + 50));
        assert!(edge > 0 && edge < 255, "feathered: {edge}");
        let count = studio.piece.doc.layers.len();
        assert!(studio.selecting(SelectKey::Copy));
        assert_eq!(studio.piece.doc.layers.len(), count + 1, "copied up");
        studio.piece.choose(2);
        assert!(studio.selecting(SelectKey::Delete));
        assert!(studio.selecting(SelectKey::Invert));
        assert!(studio.selecting(SelectKey::Feather));
        assert!(studio.selecting(SelectKey::Cut));
        assert!(studio.undo() && studio.undo() && studio.undo());
    }

    /// A layer's props, pixels and mask (its place, default, switch and
    /// pixels), for comparing byte for byte.
    type Masked = Vec<(zyme_format::LayerProps, RgbaImage, Option<(i32, i32, u8, bool, GrayImage)>)>;

    fn masked(studio: &Studio) -> Masked {
        studio
            .piece
            .doc
            .layers
            .iter()
            .map(|layer| {
                let mask = layer.mask.as_ref().map(|m| (m.x, m.y, m.default, m.enabled, m.pixels().clone()));
                (layer.props.clone(), layer.pixels().clone(), mask)
            })
            .collect()
    }

    /// The single 200 × 200 layer (700..900 × 900..1100) with undo on, a
    /// mask hiding its right half (from a selection), and the mask
    /// targeted.
    fn masked_studio() -> Studio {
        let mut studio = studio_with_a_layer();
        studio.piece.set_undo(Some(Cap::DEFAULT));
        assert!(studio.select(mask(Rect { x0: 0, y0: 0, x1: 800, y1: 2000 }), Combine::Replace));
        let selection = studio.selection.take();
        assert!(studio.piece.add_mask(selection.as_ref(), false));
        assert!(studio.piece.target_mask(true));
        // Undo starts here, with nothing to undo.
        studio.piece.set_undo(Some(Cap::DEFAULT));
        studio
    }

    /// The current layer's mask at (`x`, `y`) on the canvas.
    fn mask_at(studio: &Studio, x: i32, y: i32) -> u8 {
        let Some(layer) = studio.piece.layer() else { return 0 };
        layer.mask.as_ref().map_or(255, |m| m.at(i64::from(x - layer.props.x), i64::from(y - layer.props.y)))
    }

    /// While the mask is targeted every brush paints the mask, never the
    /// pixels: Erase conceals and, restoring, shows; Blur softens its edge;
    /// Smudge smears it; Noise roughens it. Each is one step that undoes.
    #[test]
    fn every_brush_paints_a_targeted_mask() {
        let mut studio = masked_studio();
        let pixels = studio.piece.layer().map(|layer| layer.pixels().clone());
        assert_eq!((mask_at(&studio, 750, 1000), mask_at(&studio, 850, 1000)), (255, 0));

        brush(&mut studio, Kind::Erase, 30.0);
        drag_stroke(&mut studio, (720.0, 950.0), (760.0, 950.0), 6);
        assert_eq!(mask_at(&studio, 740, 950), 0, "erase conceals");
        assert_eq!(zyme_format::flatten(&studio.piece.doc).get_pixel(740, 950)[3], 0);
        studio.restore = true;
        drag_stroke(&mut studio, (840.0, 1050.0), (880.0, 1050.0), 6);
        assert_eq!(mask_at(&studio, 860, 1050), 255, "restore shows");
        studio.restore = false;

        let before = mask_at(&studio, 795, 1000);
        brush(&mut studio, Kind::Blur, 60.0);
        drag_stroke(&mut studio, (800.0, 980.0), (800.0, 1020.0), 6);
        let (inside, outside) = (mask_at(&studio, 795, 1000), mask_at(&studio, 805, 1000));
        assert!(inside < before && outside > 0, "blur softens the edge: {inside}, {outside}");

        let edge = mask_at(&studio, 815, 1080);
        brush(&mut studio, Kind::Smudge, 40.0);
        drag_stroke(&mut studio, (770.0, 1080.0), (840.0, 1080.0), 30);
        assert!(mask_at(&studio, 815, 1080) > edge, "smudge smears white into the black");

        let mask_before = studio.piece.layer().and_then(|layer| layer.mask.clone());
        brush(&mut studio, Kind::Noise, 60.0);
        drag_stroke(&mut studio, (730.0, 1040.0), (770.0, 1040.0), 6);
        let mask_after = studio.piece.layer().and_then(|layer| layer.mask.clone());
        assert!(mask_before.zip(mask_after).is_some_and(|(a, b)| !a.same(&b)), "noise roughens");

        assert!(studio.piece.layer().map(|layer| layer.pixels().clone()) == pixels, "the pixels are untouched");
        studio.piece.redraw();
        assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "the view is the flatten");
        for _ in 0..5 {
            assert!(studio.undo());
        }
        assert_eq!((mask_at(&studio, 740, 950), mask_at(&studio, 850, 1000)), (255, 0), "all undone");
        assert!(studio.piece.on_mask(), "undo leaves the mask targeted");
        // Back on the pixels, Erase erases them.
        assert!(studio.piece.target_mask(false));
        brush(&mut studio, Kind::Erase, 30.0);
        drag_stroke(&mut studio, (720.0, 950.0), (760.0, 950.0), 6);
        assert_eq!(alpha_at(&studio, 740, 950), 0);
        assert_eq!(mask_at(&studio, 740, 950), 255);
    }

    /// Every mask command, a mask stroke, and Move, resize and warp carrying
    /// the mask: each one step, undone and redone byte for byte (the mask
    /// included), with the view the whole flatten.
    #[test]
    fn mask_commands_and_carried_masks_undo_exactly() {
        let mut studio = studio_with_a_layer();
        studio.camera.set_view(900.0, 800.0);
        studio.camera.zoom_at((450.0, 400.0), 1.0);
        studio.piece.set_undo(Some(Cap::DEFAULT));
        let mut states = vec![masked(&studio)];
        let gestures: [Gesture; 14] = [
            ("add", Box::new(|s| assert!(s.piece.add_mask(None, false)))),
            ("from selection", Box::new(|s| assert!(s.piece.mask_from_selection(&mask_selection())))),
            ("disable", Box::new(|s| assert!(s.piece.toggle_mask()))),
            ("enable", Box::new(|s| assert!(s.piece.toggle_mask()))),
            ("invert", Box::new(|s| assert!(s.piece.invert_mask()))),
            (
                "paint",
                Box::new(|s| {
                    assert!(s.piece.target_mask(true));
                    brush(s, Kind::Erase, 30.0);
                    drag_stroke(s, (720.0, 950.0), (880.0, 950.0), 8);
                    s.piece.target_mask(false);
                }),
            ),
            (
                "move",
                Box::new(|s| {
                    s.tool = Kind::Move;
                    stroke(s, (800.0, 1000.0), (870.0, 955.0));
                }),
            ),
            (
                "resize",
                Box::new(|s| {
                    s.tool = Kind::Move;
                    drag_handle(s, Handle::BottomRight, (60.0, 25.0))
                }),
            ),
            (
                "warp",
                Box::new(|s| {
                    s.tool = Kind::Warp;
                    drag_node(s, 5, (40.0, -30.0))
                }),
            ),
            (
                "warp again",
                Box::new(|s| {
                    s.tool = Kind::Warp;
                    drag_node(s, 0, (-30.0, -20.0))
                }),
            ),
            (
                "smudge the pixels",
                Box::new(|s| {
                    brush(s, Kind::Smudge, 40.0);
                    let r = s.piece.layer_rect();
                    drag_stroke(s, (r.x0 as f32 + 20.0, r.y0 as f32 + 30.0), (r.x0 as f32 - 60.0, r.y0 as f32), 20)
                }),
            ),
            ("apply", Box::new(|s| assert!(s.piece.apply_mask()))),
            ("add again", Box::new(|s| assert!(s.piece.add_mask(None, false)))),
            ("delete", Box::new(|s| assert!(s.piece.delete_mask()))),
        ];
        for (name, gesture) in &gestures {
            gesture(&mut studio);
            let now = masked(&studio);
            assert!(now != *states.last().expect("a state"), "{name} changed the piece");
            if let Some(layer) = studio.piece.layer().filter(|layer| layer.mask.is_some())
                && *name != "smudge the pixels"
            {
                let mask = layer.mask.as_ref().map(|m| (m.x, m.y, m.pixels().dimensions()));
                assert_eq!(mask, Some((0, 0, layer.pixels().dimensions())), "{name}: the mask covers the layer");
            }
            states.push(now);
        }
        let shown = |studio: &mut Studio| {
            studio.piece.redraw();
            *studio.piece.flat() == zyme_format::flatten(&studio.piece.doc)
        };
        for (i, (name, _)) in gestures.iter().enumerate().rev() {
            assert!(studio.undo(), "{name} undoes");
            assert!(masked(&studio) == states[i], "{name} undone, byte for byte");
            assert!(shown(&mut studio), "{name} undone: the view is the flatten");
        }
        assert!(!studio.undo());
        for (i, (name, _)) in gestures.iter().enumerate() {
            assert!(studio.redo(), "{name} redoes");
            assert!(masked(&studio) == states[i + 1], "{name} redone, byte for byte");
            assert!(shown(&mut studio), "{name} redone: the view is the flatten");
        }
    }

    /// The selection the mask tests cut with: the canvas's left half.
    fn mask_selection() -> Selection {
        Selection::new(mask(Rect { x0: 0, y0: 0, x1: 800, y1: 2000 })).expect("a selection")
    }

    /// A resize and a warp carry the mask: what it hid is still hidden
    /// where the pixels went.
    #[test]
    fn resize_and_warp_carry_the_mask() {
        let mut studio = masked_studio();
        studio.camera.set_view(900.0, 800.0);
        studio.camera.zoom_at((450.0, 400.0), 1.0);
        studio.tool = Kind::Move;
        drag_handle(&mut studio, Handle::Right, (200.0, 0.0));
        // 400 wide now: the left half (700..900) shows, the right is hidden.
        let flat = zyme_format::flatten(&studio.piece.doc);
        assert_eq!((flat.get_pixel(850, 1000)[3], flat.get_pixel(950, 1000)[3]), (255, 0));
        studio.tool = Kind::Warp;
        drag_node(&mut studio, 4, (0.0, 0.0));
        drag_node(&mut studio, 6, (0.0, 30.0));
        let layer = studio.piece.layer().expect("a layer");
        let mask = layer.mask.as_ref().expect("a mask");
        assert_eq!((mask.x, mask.y, mask.pixels().dimensions()), (0, 0, layer.pixels().dimensions()));
        let flat = zyme_format::flatten(&studio.piece.doc);
        assert_eq!((flat.get_pixel(800, 950)[3], flat.get_pixel(1000, 950)[3]), (255, 0));
        // A move takes the mask along, relative to the layer.
        studio.tool = Kind::Move;
        stroke(&mut studio, (800.0, 1000.0), (700.0, 1000.0));
        let flat = zyme_format::flatten(&studio.piece.doc);
        assert_eq!((flat.get_pixel(700, 950)[3], flat.get_pixel(900, 950)[3]), (255, 0));
    }

    /// Cut to a new layer, masked: the whole layer copied with a mask of
    /// the selection, the source cleared there, the view the same; one
    /// step.
    #[test]
    fn a_masked_cut_copies_the_layer_with_a_mask() {
        let mut studio = studio_with_a_layer();
        studio.piece.set_undo(Some(Cap::DEFAULT));
        let source = studio.piece.layer().map(|layer| layer.pixels().clone());
        let flat = zyme_format::flatten(&studio.piece.doc);
        assert!(studio.piece.cut_masked(&mask_selection()));
        assert_eq!(studio.piece.doc.layers.len(), 2);
        let copy = studio.piece.layer().expect("the copy is current");
        assert!(Some(copy.pixels()) == source.as_ref(), "the whole layer, its pixels untouched");
        assert_eq!(mask_at(&studio, 750, 1000), 255);
        assert_eq!(mask_at(&studio, 850, 1000), 0);
        assert_eq!(studio.piece.doc.layers[0].pixels().get_pixel(50, 100)[3], 0, "cut from the source");
        assert!(zyme_format::flatten(&studio.piece.doc) == flat, "the picture looks the same");
        assert!(studio.undo());
        assert_eq!(studio.piece.doc.layers.len(), 1);
        assert!(studio.piece.layer().map(|layer| layer.pixels().clone()) == source);
        // Nothing of the layer selected: nothing happens.
        assert!(!studio.piece.cut_masked(&Selection::new(mask(Rect { x0: 0, y0: 0, x1: 10, y1: 10 })).expect("sel")));
    }

    /// A masked layer saves and loads back the same, and the view is its
    /// flatten.
    #[test]
    fn a_masked_layer_saves_and_reopens() {
        let mut studio = masked_studio();
        brush(&mut studio, Kind::Blur, 60.0);
        drag_stroke(&mut studio, (800.0, 980.0), (800.0, 1020.0), 6);
        let dir = std::env::temp_dir().join(format!("zyme-canvas-mask-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        let saved = studio.piece.save(Some(&dir.join("masked.zyme"))).expect("save");
        let loaded = zyme_format::load(&saved).expect("load");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(loaded == studio.piece.doc, "reopens identically");
        studio.piece.redraw();
        assert!(*studio.piece.flat() == zyme_format::flatten(&loaded));
    }

    /// A studio with one layer, a 300 px picture of a red disc (radius
    /// 100) on blue, at zoom 1, and the region tool `tool` in hand. The
    /// disc's centre on the canvas.
    fn regional(tool: Kind) -> (Studio, (f32, f32)) {
        let mut studio = new_studio();
        studio.camera.set_view(900.0, 800.0);
        studio.camera.zoom_at((450.0, 400.0), 1.0);
        let picture = RgbaImage::from_fn(300, 300, |x, y| {
            let inside = (x as f32 - 150.0).hypot(y as f32 - 150.0) < 100.0;
            image::Rgba(if inside { [210, 40, 30, 255] } else { [30, 60, 200, 255] })
        });
        studio.piece.place("disc".to_owned(), picture, "disc.png".to_owned());
        studio.tool = tool;
        let rect = studio.piece.layer_rect();
        (studio, (rect.x0 as f32 + 150.0, rect.y0 as f32 + 150.0))
    }

    /// A magnetic lasso ([84]) traced roughly round the disc, up to 6 px
    /// off its edge, closes onto it at a click on its start; Backspace
    /// takes an anchor off, Enter closes, Esc cancels, Mod at the first
    /// click subtracts, and with no layer it can't start.
    #[test]
    fn a_magnetic_lasso_closes_onto_the_disc() {
        let (mut studio, centre) = regional(Kind::Lasso);
        studio.lasso.trace = Trace::Magnetic;
        studio.lasso.finish.anti_alias = false;
        let at = |studio: &Studio, angle: f32, off: f32| {
            on_screen(studio, centre.0 + (100.0 + off) * angle.cos(), centre.1 + (100.0 + off) * angle.sin())
        };
        let click = |studio: &mut Studio, (x, y): (f32, f32), command: bool| {
            assert!(studio.pointer_down(x, y, command).is_some());
            studio.pointer_up();
        };
        // Round once, wobbling in and out, a point every few pixels.
        let trace = |studio: &mut Studio, turn: f32, command: bool| {
            let start = at(studio, 0.0, 4.0);
            click(studio, start, command);
            assert!(studio.tracing() && studio.anchoring(), "open between clicks");
            for i in 1..200 {
                let angle = turn * i as f32 / 200.0;
                let (x, y) = at(studio, angle, 6.0 * (angle * 11.0).sin());
                studio.pointer_moved(x, y);
            }
        };
        trace(&mut studio, std::f32::consts::TAU, false);
        assert!(studio.outline_dashes().iter().any(|set| !set.is_empty()), "it shows as it's traced");
        // Backspace takes the last anchor off, and the trace goes on.
        assert!(studio.key(CanvasKey::Unanchor));
        let (x, y) = at(&studio, -0.05, -3.0);
        studio.pointer_moved(x, y);
        let start = at(&studio, 0.0, 2.0);
        click(&mut studio, start, false);
        assert!(!studio.tracing(), "closed on its start");
        let (hit, stray) = disc_score(&studio, centre);
        assert!(hit > 0.999 && stray == 0, "{hit} of the disc, {stray} stray");

        // Mod at the first click subtracts; Enter closes half a turn.
        trace(&mut studio, std::f32::consts::PI, true);
        assert!(studio.key(CanvasKey::Close));
        assert!(!studio.tracing());
        let (hit, _) = disc_score(&studio, centre);
        assert!((0.4..0.6).contains(&hit), "half the disc taken out: {hit}");

        // Esc cancels, and the selection stays; Backspace with only the
        // start does nothing.
        let before = selected(&studio);
        let start = at(&studio, 0.0, 0.0);
        click(&mut studio, start, false);
        assert!(!studio.key(CanvasKey::Unanchor), "only the start");
        assert!(studio.abandonable());
        assert!(studio.key(CanvasKey::BackOut));
        assert!(!studio.outlining());
        assert_eq!(selected(&studio), before);

        // It reads the current layer, so it needs one.
        let mut empty = new_studio();
        empty.camera.set_view(900.0, 800.0);
        empty.tool = Kind::Lasso;
        empty.lasso.trace = Trace::Magnetic;
        assert_eq!(empty.pointer_down(450.0, 400.0, false), Some(Pressed::NoLayer));
        assert!(!empty.outlining());
    }

    /// How much of the disc (well inside) is selected, and how many
    /// selected pixels lie well outside it.
    fn disc_score(studio: &Studio, centre: (f32, f32)) -> (f32, usize) {
        let Some(selection) = studio.selection() else { return (0.0, 0) };
        let (mut inside, mut hit, mut stray) = (0, 0, 0);
        for (x, y, m) in selection.mask().enumerate_pixels() {
            let d = (x as f32 + 0.5 - centre.0).hypot(y as f32 + 0.5 - centre.1);
            if d < 98.0 {
                inside += 1;
                hit += usize::from(m[0] >= 128);
            } else if d > 102.0 {
                stray += usize::from(m[0] >= 128);
            }
        }
        (hit as f32 / inside as f32, stray)
    }

    /// Wand: a click on the disc selects it and stops at its edge; Shift
    /// adds the background, Mod takes the disc back out; nothing is a step
    /// and the piece is untouched. It needs a layer.
    #[test]
    fn the_wand_selects_by_colour_from_a_click() {
        let (mut studio, centre) = regional(Kind::Wand);
        studio.piece.set_undo(Some(Cap::DEFAULT));
        studio.piece.redraw();
        let flat = studio.piece.flat().clone();
        assert_eq!(studio.press_with(centre.0, centre.1, false), Pressed::Started);
        assert!(studio.selection().is_none(), "it selects at the release");
        studio.release();
        let (hit, stray) = disc_score(&studio, centre);
        assert!(hit > 0.999 && stray == 0, "the disc: {hit}, {stray}");

        studio.shift.set(true);
        studio.press_with(centre.0 + 130.0, centre.1, false);
        studio.release();
        studio.shift.set(false);
        let added = selected(&studio);
        assert!(added > 300 * 300 - 100, "Shift adds the background ({added})");
        assert_eq!(
            studio.selection().map(|s| s.at(centre.0 as i32 + 400, centre.1 as i32)),
            Some(0),
            "the empty canvas isn't the layer's blue"
        );

        studio.press_with(centre.0, centre.1, true);
        studio.release();
        let (hit, _) = disc_score(&studio, centre);
        assert!(hit < 0.001, "Mod subtracts the disc");
        assert!(!studio.undo(), "never a step");
        studio.piece.redraw();
        assert!(*studio.piece.flat() == flat, "the piece is untouched");

        // Not contiguous, a click on the empty canvas takes all of it, but
        // a tolerance of 0 doesn't reach the layer.
        let finish = Finish { anti_alias: false, feather: 0.0 };
        studio.wand = Wand { contiguous: false, tolerance: 0, finish };
        studio.press_with(5.0, 5.0, false);
        studio.release();
        assert_eq!(selected(&studio), 1600 * 2000 - 300 * 300);

        let mut empty = new_studio();
        empty.tool = Kind::Wand;
        assert_eq!(empty.press_with(10.0, 10.0, false), Pressed::NoLayer);
    }

    /// Quick: a short stroke inside the disc fills it, the selection
    /// following the stroke live; Mod subtracts; Esc puts the selection
    /// back as the press found it; Shift + drag sizes the brush, `[ ]` too.
    #[test]
    fn quick_selection_grows_live_and_finishes_at_the_release() {
        let (mut studio, centre) = regional(Kind::Quick);
        studio.settings_mut().size = 16.0;
        assert_eq!(studio.press_with(centre.0 - 20.0, centre.1, false), Pressed::Started);
        assert!(studio.selection().is_some(), "live from the first dab");
        assert!(studio.moved(centre.0 + 20.0, centre.1 + 10.0));
        studio.frame();
        assert!(studio.selection().is_some());
        studio.release();
        let (hit, stray) = disc_score(&studio, centre);
        assert!(hit > 0.999 && stray == 0, "the disc: {hit}, {stray}");
        let soft = studio.selection().is_some_and(|s| s.mask().iter().any(|&m| m > 0 && m < 255));
        assert!(soft, "anti-aliased");

        // Mod: a stroke on the disc takes it out again.
        studio.press_with(centre.0, centre.1, true);
        studio.release();
        assert_eq!(selected(&studio), 0, "subtracted (the anti-aliased rim is under half)");

        // Esc mid-stroke puts the selection back.
        studio.press_with(centre.0, centre.1, false);
        studio.release();
        let before = selected(&studio);
        studio.press_with(centre.0 + 130.0, centre.1 + 130.0, false);
        assert!(selected(&studio) > before, "the background shows live");
        assert!(studio.abandonable());
        assert!(studio.key(CanvasKey::BackOut));
        assert_eq!(selected(&studio), before, "Esc puts it back");
        assert!(!studio.pressing());
        studio.release();
        assert_eq!(selected(&studio), before, "the release after Esc does nothing");

        // Its size is a brush's.
        let size = studio.settings().size;
        studio.shift.set(true);
        assert_eq!(studio.pointer_down(300.0, 300.0, false), None, "Shift + drag sizes it");
        studio.pointer_moved(320.0, 300.0);
        studio.pointer_up();
        studio.shift.set(false);
        assert_eq!(studio.settings().size, size + 20.0);
        assert!(studio.key(CanvasKey::Size(-5.0)));
        assert_eq!(studio.settings().size, size + 15.0);
    }

    /// Both read the current layer only: the layer above the disc changes
    /// nothing of what they select from it.
    #[test]
    fn region_tools_read_the_current_layer() {
        let (mut studio, centre) = regional(Kind::Wand);
        studio.piece.place(
            "cover".to_owned(),
            RgbaImage::from_pixel(400, 400, image::Rgba([0, 255, 0, 255])),
            "c.png".to_owned(),
        );
        studio.piece.choose(0);
        studio.press_with(centre.0, centre.1, false);
        studio.release();
        let (hit, stray) = disc_score(&studio, centre);
        assert!(hit > 0.999 && stray == 0, "the disc under the cover: {hit}, {stray}");
    }

    /// A Shape gesture: dragged out, moved, scaled by a handle, turned by
    /// its knob, then committed by Enter's key as each `Combine`; Esc
    /// puts a drag back, or drops the shape; a click keeps the one there
    /// was; another tool drops it. Never a step, never a layer needed.
    #[test]
    fn a_shape_is_dragged_out_transformed_and_committed() {
        let mut studio = new_studio();
        studio.tool = Kind::Shape;
        assert_eq!(studio.press(100.0, 100.0), Pressed::Missed, "no shape chosen");
        studio.choose_stencil(Arc::new(Stencil::primitive(crate::shapes::Primitive::Rectangle)));
        let zoom = studio.camera.zoom();
        assert_eq!(studio.press(100.0, 100.0), Pressed::Started, "no layer needed");
        studio.drag(300.0, 200.0);
        assert!(studio.placing() && studio.outlining());
        studio.release();
        let frame = studio.placement().expect("placed").frame;
        assert_eq!((frame.centre, frame.size), ((200.0, 150.0), (200.0, 100.0)));
        assert!(studio.abandonable(), "Esc can drop it");
        assert_eq!(studio.nodes().len(), 9, "eight handles and the knob");
        assert!(studio.outline_dashes().iter().all(|set| !set.is_empty()));
        // Moved from inside.
        studio.press(200.0, 150.0);
        studio.drag(220.0, 160.0);
        studio.release();
        assert_eq!(studio.placement().expect("placed").frame.centre, (220.0, 160.0));
        // Scaled by its right edge's handle.
        let (hx, hy) = studio.placement().expect("placed").frame.handle(Handle::Right);
        studio.press(hx, hy);
        studio.drag(hx + 40.0, hy);
        studio.release();
        assert_eq!(studio.placement().expect("placed").frame.size, (240.0, 100.0));
        // Turned by its knob, a quarter, and Esc mid-drag puts it back.
        let before = studio.placement().expect("placed").frame;
        let (kx, ky) = before.knob(zoom);
        studio.press(kx, ky);
        let reach = (ky - before.centre.1).abs();
        studio.drag(before.centre.0 + reach, before.centre.1);
        assert!((studio.placement().expect("placed").frame.angle - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
        studio.back_out();
        assert_eq!(studio.placement().expect("still placed").frame, before);
        // A click outside it keeps it.
        studio.press(20.0, 20.0);
        studio.release();
        assert_eq!(studio.placement().expect("kept").frame, before);
        // Enter: it replaces the selection, and is done.
        assert!(studio.key(CanvasKey::Place(Combine::Replace)));
        assert!(studio.placement().is_none() && !studio.outlining());
        let selection = studio.selection().expect("selected");
        assert_eq!(selection.at(220, 160), 255);
        assert_eq!(selection.at(95, 160), 0);
        let selected =
            |studio: &Studio| studio.selection().map_or(0, |s| s.mask().iter().filter(|&&v| v > 127).count());
        let whole = selected(&studio);
        assert_eq!(whole, 240 * 100);
        // Another, subtracted.
        studio.press(100.0, 110.0);
        studio.drag(200.0, 210.0);
        studio.release();
        studio.key(CanvasKey::Place(Combine::Subtract));
        assert!(selected(&studio) < whole);
        // Esc with no press drops a shape; another tool drops one too.
        studio.press(10.0, 10.0);
        studio.drag(60.0, 60.0);
        studio.release();
        studio.back_out();
        assert!(studio.placement().is_none());
        studio.press(10.0, 10.0);
        studio.drag(60.0, 60.0);
        studio.release();
        assert!(studio.choose_tool(Kind::Marquee) && studio.placement().is_none());
        assert!(!studio.piece.can_undo(), "no step");
    }

    /// Every layer whole: props, pixels and mask.
    type Whole = Vec<(zyme_format::LayerProps, RgbaImage, Option<zyme_format::Mask>)>;

    fn whole(studio: &Studio) -> Whole {
        let layers = &studio.piece.doc.layers;
        layers.iter().map(|layer| (layer.props.clone(), layer.pixels().clone(), layer.mask.clone())).collect()
    }

    /// Each pair of linked layers is exactly mirrored: the pixels as they
    /// show (through the mask) and the raw pixels, flipped pixel for pixel,
    /// and the corner across the canvas's centre. Checked by hand, not
    /// through `Flip`.
    fn mirrored(studio: &Studio) -> Result<(), String> {
        let piece = &studio.piece;
        let (width, height) = (piece.size().0 as i32, piece.size().1 as i32);
        for (a, one) in piece.doc.layers.iter().enumerate() {
            let Some(me) = piece.twin(a) else { continue };
            for (b, other) in piece.doc.layers.iter().enumerate() {
                let Some(them) = piece.twin(b).filter(|them| b != a && them.group == me.group) else { continue };
                let flip = me.flip.to(them.flip);
                let (w, h) = one.pixels().dimensions();
                if other.pixels().dimensions() != (w, h) {
                    return Err(format!("{a} and {b}: sizes differ"));
                }
                let x = if flip.across { width - one.props.x - w as i32 } else { one.props.x };
                let y = if flip.down { height - one.props.y - h as i32 } else { one.props.y };
                if (other.props.x, other.props.y) != (x, y) {
                    return Err(format!("{a} and {b}: {:?}, not {:?}", (other.props.x, other.props.y), (x, y)));
                }
                let (shown, twin_shown) = (one.masked(), other.masked());
                for (px, py, pixel) in one.pixels().enumerate_pixels() {
                    let fx = if flip.across { w - 1 - px } else { px };
                    let fy = if flip.down { h - 1 - py } else { py };
                    if other.pixels().get_pixel(fx, fy) != pixel
                        || twin_shown.get_pixel(fx, fy) != shown.get_pixel(px, py)
                    {
                        return Err(format!("{a} and {b}: ({px}, {py}) isn't mirrored"));
                    }
                }
            }
        }
        Ok(())
    }

    /// A noisy, masked, off-centre layer, mirror-duplicated across `axis`
    /// with undo on, at 1×.
    fn mirror_studio(axis: crate::mirror::Axis) -> Studio {
        let mut studio = undoable(Cap::DEFAULT);
        studio.camera.set_view(900.0, 800.0);
        studio.camera.zoom_at((450.0, 400.0), 1.0);
        let mut rng = fastrand::Rng::with_seed(89);
        let pixels = RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
        studio.piece.place("noisy".to_owned(), pixels, String::new());
        if let Some(layer) = studio.piece.layer_mut() {
            (layer.props.x, layer.props.y) = (200, 300);
        }
        let half = Selection::new(mask(Rect { x0: 0, y0: 0, x1: 330, y1: 2000 }));
        assert!(studio.piece.add_mask(half.as_ref(), false));
        studio.piece.set_undo(Some(Cap::DEFAULT));
        studio.piece.mirror.axis = axis;
        assert!(!studio.piece.mirror.on);
        assert!(studio.mirror_duplicate(), "{axis:?}");
        studio
    }

    /// Mirror duplicate across each axis makes linked twins (three for
    /// both), Mirror on; a move, a corner resize, a warp drag and a brush
    /// stroke, on the original or a twin, keep every twin exactly
    /// mirrored; each is one undo step that takes all the twins back
    /// together; and with Mirror off they're independent, until it's on
    /// again and the next gesture mirrors them.
    #[test]
    fn mirror_twins_stay_mirrored_and_undo_together() {
        use crate::mirror::Axis;
        for axis in Axis::ALL {
            let mut studio = mirror_studio(axis);
            let count = 1 + axis.flips().len();
            assert_eq!(studio.piece.doc.layers.len(), count, "{axis:?}");
            assert!(studio.piece.mirror.on, "duplicating turns Mirror on");
            assert!((0..count).all(|i| studio.piece.twin(i).is_some()));
            assert_eq!(mirrored(&studio), Ok(()), "{axis:?}: duplicated");
            assert!(!studio.mirror_duplicate(), "a linked layer isn't duplicated again");
            let mut states = vec![whole(&studio)];
            let gestures: [Gesture; 4] = [
                (
                    "move",
                    Box::new(|s| {
                        s.piece.choose(0);
                        s.tool = Kind::Move;
                        drag_stroke(s, (350.0, 420.0), (391.0, 377.0), 4);
                    }),
                ),
                (
                    "corner resize",
                    Box::new(|s| {
                        s.piece.choose(1);
                        s.tool = Kind::Move;
                        drag_handle(s, Handle::BottomRight, (47.0, -31.0));
                    }),
                ),
                (
                    "warp",
                    Box::new(|s| {
                        s.piece.choose(0);
                        s.tool = Kind::Warp;
                        drag_node(s, 4, (25.0, -18.0));
                    }),
                ),
                (
                    "stroke",
                    Box::new(|s| {
                        let last = s.piece.doc.layers.len() - 1;
                        s.piece.choose(last);
                        brush(s, Kind::Erase, 40.0);
                        let rect = s.piece.layer_rect();
                        let (x, y) = (rect.x0 as f32, rect.y0 as f32);
                        drag_stroke(s, (x + 20.0, y + 30.0), (x + 160.0, y + 90.0), 12);
                    }),
                ),
            ];
            for (what, gesture) in &gestures {
                gesture(&mut studio);
                assert_eq!(mirrored(&studio), Ok(()), "{axis:?}: {what}");
                assert_ne!(states.last(), Some(&whole(&studio)), "{axis:?}: {what} changed something");
                states.push(whole(&studio));
            }
            // Each gesture is one step, every twin with it.
            states.pop();
            for (what, _) in gestures.iter().rev() {
                assert!(studio.undo(), "{axis:?}: undo {what}");
                assert_eq!(Some(&whole(&studio)), states.last(), "{axis:?}: {what} undone");
                states.pop();
            }
            assert!(studio.redo() && mirrored(&studio).is_ok(), "{axis:?}: redone");
            assert!(studio.undo());

            // Off, they're independent: a move leaves the twins.
            assert!(studio.set_mirror(false));
            assert!(studio.mirror_guide() == (false, false));
            studio.piece.choose(0);
            studio.tool = Kind::Move;
            let twins: Whole = whole(&studio)[1..].to_vec();
            drag_stroke(&mut studio, (350.0, 420.0), (300.0, 400.0), 3);
            assert_eq!(whole(&studio)[1..].to_vec(), twins, "{axis:?}: independent");
            assert!(mirrored(&studio).is_err());
            // On again, the link holds: the next gesture mirrors them.
            assert!(studio.set_mirror(true));
            assert_eq!(studio.mirror_guide(), axis.lines());
            drag_stroke(&mut studio, (300.0, 400.0), (310.0, 405.0), 2);
            assert_eq!(mirrored(&studio), Ok(()), "{axis:?}: linked again");

            // Undoing the duplicate deletes the twins, and the link breaks.
            while studio.undo() {}
            assert_eq!(studio.piece.doc.layers.len(), 1);
            assert!(studio.piece.twin(0).is_none(), "{axis:?}: the link broke");
        }
    }

    /// A move's twins follow it live, before the release; Esc puts them
    /// back with it. With undo off (Promise's way) Mirror still works.
    #[test]
    fn a_move_mirrors_live_and_backs_out_with_its_twins() {
        let mut studio = mirror_studio(crate::mirror::Axis::Vertical);
        studio.piece.choose(0);
        studio.tool = Kind::Move;
        let before = whole(&studio);
        studio.press(350.0, 420.0);
        studio.drag(330.0, 400.0);
        studio.frame();
        assert_eq!(mirrored(&studio), Ok(()), "live");
        studio.back_out();
        studio.release();
        assert_eq!(whole(&studio), before, "backed out, twins too");
        assert!(!studio.piece.can_redo());

        let mut plain = new_studio();
        plain.piece.place(
            "plain".to_owned(),
            RgbaImage::from_pixel(50, 40, image::Rgba([9, 8, 7, 255])),
            String::new(),
        );
        assert!(plain.mirror_duplicate());
        plain.tool = Kind::Erase;
        drag_stroke(&mut plain, (790.0, 1000.0), (810.0, 1000.0), 2);
        assert_eq!(mirrored(&plain), Ok(()), "undo off");
    }

    /// An opaque noisy 300 × 240 layer with Move in hand, transforms on and
    /// undo on, the camera at `zoom`: opaque, so a quarter turn can be
    /// compared with the pixels turned.
    fn transforming(zoom: f32) -> (Studio, RgbaImage) {
        let mut studio = studio_at_zoom(zoom);
        studio.tool = Kind::Move;
        studio.transforms = true;
        let mut rng = fastrand::Rng::with_seed(90);
        let pixels = RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
        studio.piece.place("noisy".to_owned(), pixels.clone(), String::new());
        studio.piece.set_undo(Some(Cap::DEFAULT));
        (studio, pixels)
    }

    /// Turns the current layer by `degrees` (clockwise on screen), from a
    /// press 20 screen px out past its top right corner, round its centre,
    /// a frame between each step, through the screen; Shift held if `snap`.
    fn turn(studio: &mut Studio, degrees: f32, snap: bool) {
        let quad = studio.quad().expect("corners");
        let (cx, cy) = transform::centre(&quad);
        let (kx, ky) = quad[1];
        let length = (kx - cx).hypot(ky - cy);
        let reach = length + 20.0 / studio.camera.zoom();
        let start = (ky - cy).atan2(kx - cx);
        let at = |s: &Studio, angle: f32| s.camera.to_screen(cx + reach * angle.cos(), cy + reach * angle.sin());
        studio.shift.set(snap);
        let (sx, sy) = at(studio, start);
        studio.pointer_down(sx, sy, false);
        assert!(studio.turning(), "a press just outside the corner turns");
        for step in 1..=3 {
            let (x, y) = at(studio, start + (degrees * step as f32 / 3.0).to_radians());
            studio.pointer_moved(x, y);
            studio.frame();
        }
        studio.pointer_up();
        studio.shift.set(false);
    }

    /// Mod + drags `corner` of the current layer by (`dx`, `dy`) canvas
    /// pixels, through the screen; Shift held if `skew`.
    fn distort(studio: &mut Studio, corner: usize, (dx, dy): (f32, f32), skew: bool) {
        let (x, y) = studio.quad().expect("corners")[corner];
        let zoom = studio.camera.zoom();
        let (sx, sy) = studio.camera.to_screen(x, y);
        studio.shift.set(skew);
        studio.pointer_down(sx, sy, true);
        assert!(studio.posing() && !studio.panning(), "Mod on a corner distorts, not pans");
        for step in 1..=3 {
            let t = step as f32 / 3.0;
            studio.pointer_moved(sx + dx * zoom * t, sy + dy * zoom * t);
            studio.frame();
        }
        studio.pointer_up();
        studio.shift.set(false);
    }

    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-2 && (a.1 - b.1).abs() < 1e-2
    }

    fn within_one(a: &RgbaImage, b: &RgbaImage) -> bool {
        a.dimensions() == b.dimensions()
            && a.pixels().zip(b.pixels()).all(|(a, b)| a.0.iter().zip(b.0).all(|(a, b)| a.abs_diff(b) <= 1))
    }

    /// A quarter turn (Shift snapping it there) turns the layer about its
    /// centre and maps its pixels once: they're the pixels turned. Two
    /// eighth turns come to the same, since the second starts from the
    /// pose the first kept, not from its result. Each is one undo step,
    /// and undo puts the layer back byte for byte and drops the pose.
    #[test]
    fn a_turn_maps_the_pixels_once_and_undoes() {
        let (mut studio, source) = transforming(1.0);
        let before = state(&studio);
        let at = studio.piece.layer_rect();
        turn(&mut studio, 88.0, true);
        let now = studio.piece.layer_rect();
        assert_eq!(now, Rect::sized(at.x0 + 30, at.y0 - 30, 240, 300), "about the centre");
        let turned = image::imageops::rotate90(&source);
        assert!(within_one(studio.piece.layer().expect("a layer").pixels(), &turned), "the pixels turned");
        assert!(studio.piece.pose().is_some(), "the pose is kept");
        assert!(studio.piece.unsaved);
        let after = state(&studio);
        assert!(studio.undo());
        assert_eq!(state(&studio), before, "undone");
        assert!(studio.piece.pose().is_none(), "undo drops the pose");
        assert!(studio.redo());
        assert_eq!(state(&studio), after, "redone");

        let (mut twice, _) = transforming(1.0);
        turn(&mut twice, 44.0, true);
        assert_eq!(twice.piece.layer_rect().x1 - twice.piece.layer_rect().x0, 382, "45°: the diagonal's width");
        turn(&mut twice, 47.0, true);
        assert_eq!(twice.piece.layer_rect(), now);
        assert!(within_one(twice.piece.layer().expect("a layer").pixels(), &turned), "no blur compounded");
        assert!(twice.undo());
        assert!(twice.undo());
        assert_eq!(twice.piece.layer().map(|layer| layer.pixels().clone()), Some(source));
    }

    /// Mod + drag on each corner moves that corner alone; the layer covers
    /// the new quad, and its corners are where they were dragged. Shift
    /// keeps the corner on an edge. Each is one undo step.
    #[test]
    fn each_corner_distorts_alone_and_undoes() {
        for corner in 0..4 {
            let (mut studio, _) = transforming(0.5);
            let before = state(&studio);
            let start = studio.quad().expect("corners");
            distort(&mut studio, corner, (37.0, -23.0), false);
            let quad = studio.quad().expect("corners");
            for i in 0..4 {
                let expected = if i == corner { (start[i].0 + 37.0, start[i].1 - 23.0) } else { start[i] };
                assert!(near(quad[i], expected), "corner {corner}: {quad:?}");
            }
            assert_eq!(studio.piece.layer_rect(), transform::bounds(&quad), "corner {corner}");
            assert_eq!(studio.nodes(), Vec::from(quad), "the kept corners show");
            assert!(studio.undo());
            assert_eq!(state(&studio), before, "corner {corner} undone");
        }
        let (mut studio, _) = transforming(1.0);
        let start = studio.quad().expect("corners");
        distort(&mut studio, 2, (40.0, 6.0), true);
        let quad = studio.quad().expect("corners");
        assert!(near(quad[2], (start[2].0 + 40.0, start[2].1)), "skewed along the bottom edge: {quad:?}");
    }

    /// A turn previews at the zoom and the release keeps its rectangle,
    /// only sharper; a distort past folding stops at the last good quad.
    #[test]
    fn a_turn_previews_with_the_releases_bounds() {
        let (mut studio, _) = transforming(0.5);
        let quad = studio.quad().expect("corners");
        let (cx, cy) = transform::centre(&quad);
        let (kx, ky) = quad[0];
        let (sx, sy) = studio.camera.to_screen(kx - 20.0, ky - 20.0);
        studio.pointer_down(sx, sy, false);
        assert!(studio.turning());
        let (ex, ey) = studio.camera.to_screen(cx - 300.0, cy + 40.0);
        studio.pointer_moved(ex, ey);
        studio.frame();
        assert!(studio.previewing());
        let shown = studio.piece.layer_rect();
        studio.pointer_up();
        assert_eq!(studio.piece.layer_rect(), shown);

        let (mut studio, _) = transforming(1.0);
        distort(&mut studio, 0, (400.0, 300.0), false);
        assert!(transform::convex(&studio.quad().expect("corners")), "never folds");
    }

    /// Esc during a turn or a distort puts the layer back as the press
    /// found it, its kept pose with it.
    #[test]
    fn esc_puts_a_turned_layer_back() {
        let (mut studio, _) = transforming(1.0);
        turn(&mut studio, 30.0, false);
        let (before, pose) = (state(&studio), studio.piece.pose().map(|pose| pose.corners));
        for command in [false, true] {
            let quad = studio.quad().expect("corners");
            let (x, y) = if command { quad[3] } else { (quad[1].0 + 12.0, quad[1].1 - 12.0) };
            let (sx, sy) = studio.camera.to_screen(x, y);
            studio.pointer_down(sx, sy, command);
            assert!(studio.posing(), "{command}");
            studio.pointer_moved(sx + 60.0, sy + 25.0);
            studio.frame();
            studio.key(CanvasKey::BackOut);
            studio.pointer_up();
            assert_eq!(state(&studio), before, "{command}");
            assert_eq!(studio.piece.pose().map(|pose| pose.corners), pose);
        }
    }

    /// Flip horizontal and vertical swap the pixels and the mask exactly,
    /// in place; twice is as before; each is one undo step. A turned
    /// layer's pose flips with it, so the next turn still starts from it.
    #[test]
    fn flips_are_exact_and_undo() {
        let (mut studio, source) = transforming(1.0);
        let half = Selection::new(mask(Rect { x0: 0, y0: 0, x1: 800, y1: 2000 }));
        assert!(studio.piece.add_mask(half.as_ref(), false));
        let at = studio.piece.layer_rect();
        let mask_before = studio.piece.layer().and_then(|layer| layer.mask.clone()).expect("a mask");
        let before = whole(&studio);
        assert!(studio.flip(Flip { across: true, down: false }));
        let layer = studio.piece.layer().expect("a layer");
        assert_eq!(*layer.pixels(), image::imageops::flip_horizontal(&source));
        let (w, h) = layer.pixels().dimensions();
        let flipped = layer.mask.as_ref().expect("a mask").covering(w, h);
        let original = mask_before.covering(w, h);
        assert_eq!(*flipped.pixels(), image::imageops::flip_horizontal(original.pixels()), "the mask with it");
        assert_eq!(studio.piece.layer_rect(), at, "in place");
        assert!(studio.flip(Flip { across: false, down: true }));
        assert_eq!(*studio.piece.layer().expect("a layer").pixels(), image::imageops::rotate180(&source));
        assert!(studio.undo());
        assert!(studio.undo());
        assert_eq!(whole(&studio), before);
        assert!(studio.redo());
        assert!(studio.flip(Flip { across: true, down: false }));
        assert_eq!(*studio.piece.layer().expect("a layer").pixels(), source, "twice is as before");

        let (mut studio, _) = transforming(1.0);
        turn(&mut studio, 30.0, false);
        let corners = studio.piece.pose().expect("a pose").corners;
        let (w, _) = studio.piece.layer().expect("a layer").pixels().dimensions();
        assert!(studio.flip(Flip { across: true, down: false }));
        let mirrored = studio.piece.pose().expect("the pose flips").corners;
        assert!(near(mirrored[0], (w as f32 - corners[0].0, corners[0].1)));
        assert!(!studio.flip(Flip::NONE), "no flip, no step");
    }

    /// A turn or distort ends a kept warp lattice, as undo does; a brush
    /// stroke, a resize or a warp ends a kept pose. Without transforms (an
    /// app that never turns them on), Move only moves and resizes: a
    /// press past a corner is a move, and Mod on a corner pans.
    #[test]
    fn transforms_and_the_kept_lattice() {
        let (mut studio, _) = transforming(1.0);
        studio.tool = Kind::Warp;
        drag_node(&mut studio, 5, (20.0, 12.0));
        assert!(studio.piece.bend().is_some());
        studio.tool = Kind::Move;
        turn(&mut studio, 20.0, false);
        assert!(studio.piece.bend().is_none(), "the turn ended the lattice");
        assert!(studio.piece.pose().is_some());
        drag_handle(&mut studio, Handle::Right, (30.0, 0.0));
        assert!(studio.piece.pose().is_none(), "a resize ends the pose");
        turn(&mut studio, 20.0, false);
        studio.tool = Kind::Warp;
        drag_node(&mut studio, 5, (20.0, 12.0));
        assert!(studio.piece.pose().is_none(), "a warp ends the pose");

        let (mut plain, _) = transforming(1.0);
        plain.transforms = false;
        let quad = plain.quad().expect("corners");
        let (sx, sy) = plain.camera.to_screen(quad[1].0 + 15.0, quad[1].1 - 15.0);
        plain.pointer_down(sx, sy, false);
        assert!(matches!(plain.stroke, Some(Stroke::Move { .. })), "a move");
        plain.pointer_up();
        let (sx, sy) = plain.camera.to_screen(quad[3].0, quad[3].1);
        plain.pointer_down(sx, sy, true);
        assert!(plain.panning(), "Mod pans");
        plain.pointer_up();
        assert!(plain.corners().is_empty());

        // With them on, Mod away from a corner still pans.
        let (mut studio, _) = transforming(1.0);
        let (x, y) = studio.camera.to_screen(quad[0].0 + 80.0, quad[0].1 + 80.0);
        studio.pointer_down(x, y, true);
        assert!(studio.panning());
        studio.pointer_up();
    }

    /// With Mirror on, a turn, a distort and a flip on a linked layer land
    /// on its twins, mirrored, and undo with them.
    #[test]
    fn transforms_keep_twins_mirrored() {
        let mut studio = mirror_studio(crate::mirror::Axis::Both);
        studio.transforms = true;
        studio.tool = Kind::Move;
        let before = whole(&studio);
        turn(&mut studio, 25.0, false);
        assert_eq!(mirrored(&studio), Ok(()), "turned");
        distort(&mut studio, 2, (30.0, 20.0), false);
        assert_eq!(mirrored(&studio), Ok(()), "distorted");
        assert!(studio.flip(Flip { across: false, down: true }));
        assert_eq!(mirrored(&studio), Ok(()), "flipped");
        for _ in 0..3 {
            assert!(studio.undo());
        }
        assert_eq!(whole(&studio), before);
    }

    /// Three layers, named a, b and c bottom to top, with undo on; b has a
    /// mask, targeted, and is the current layer.
    fn stacked() -> Studio {
        let mut studio = undoable(Cap::DEFAULT);
        for (name, shade) in [("a", 40), ("b", 120), ("c", 200)] {
            let pixels = RgbaImage::from_pixel(120, 90, image::Rgba([shade, shade, shade, 255]));
            studio.piece.place(name.to_owned(), pixels, String::new());
        }
        studio.piece.choose(1);
        assert!(studio.piece.add_mask(None, false));
        assert!(studio.piece.target_mask(true));
        // Undo starts here, with nothing to undo.
        studio.piece.set_undo(Some(Cap::DEFAULT));
        studio
    }

    fn names(studio: &Studio) -> Vec<&str> {
        studio.piece.doc.layers.iter().map(|layer| layer.props.name.as_str()).collect()
    }

    /// Arrange ([101]): the current layer moves up, down, to the top and to
    /// the bottom, keeping its mask, its mask targeted and its place as the
    /// current layer; each is one undo step, undone and redone exactly, and
    /// a move to where it is already does nothing and records nothing.
    #[test]
    fn arrange_moves_the_current_layer_one_step_each() {
        let mut studio = stacked();
        let before = whole(&studio);
        let current = |studio: &Studio| studio.piece.layer().map(|layer| layer.props.name.clone());
        let moves = [
            (Arrange::Up, ["a", "c", "b"]),
            (Arrange::Bottom, ["b", "a", "c"]),
            (Arrange::Top, ["a", "c", "b"]),
            (Arrange::Down, ["a", "b", "c"]),
            (Arrange::Down, ["b", "a", "c"]),
        ];
        let mut states = vec![whole(&studio)];
        for (arrange, order) in moves {
            assert!(studio.key(CanvasKey::Arrange(arrange)), "{arrange:?}");
            assert_eq!(names(&studio), order, "{arrange:?}");
            assert_eq!(current(&studio).as_deref(), Some("b"), "{arrange:?}: still the current layer");
            assert!(studio.piece.layer().is_some_and(|layer| layer.mask.is_some()), "{arrange:?}: its mask");
            assert!(studio.piece.on_mask(), "{arrange:?}: its mask still targeted");
            states.push(whole(&studio));
        }
        assert!(!studio.arrange(Arrange::Bottom), "at the bottom already");
        assert!(!studio.arrange(Arrange::Down));
        for state in states.iter().rev().skip(1) {
            assert!(studio.undo());
            assert_eq!(&whole(&studio), state);
            assert_eq!(current(&studio).as_deref(), Some("b"));
        }
        assert!(!studio.undo(), "one step each, and no more");
        assert_eq!(whole(&studio), before);
        for state in states.iter().skip(1) {
            assert!(studio.redo());
            assert_eq!(&whole(&studio), state);
        }
        // The flatten follows the order: b on top covers the others where
        // all three cascaded imports overlap.
        let (x, y) = (SIZE.0 / 2 + 30, SIZE.1 / 2 + 30);
        assert!(studio.arrange(Arrange::Top));
        studio.frame();
        assert_eq!(studio.piece.flat().get_pixel(x, y)[0], 120);
        assert!(studio.undo());
        studio.frame();
        assert_eq!(studio.piece.flat().get_pixel(x, y)[0], 200, "c on top again");
    }

    /// A drag in the layer list (`move_layer`) moves any layer, current or
    /// not, to any place, and the moved layer is the current one after;
    /// undone, the old current layer is again. Not during a press, and not
    /// past the stack.
    #[test]
    fn a_dragged_layer_lands_where_it_is_dropped() {
        let mut studio = stacked();
        assert!(studio.move_layer(2, 0));
        assert_eq!(names(&studio), ["c", "a", "b"]);
        assert_eq!(studio.piece.current(), Some(0));
        assert!(!studio.piece.on_mask(), "c has no mask to target");
        assert!(studio.undo());
        assert_eq!(names(&studio), ["a", "b", "c"]);
        assert_eq!(studio.piece.current(), Some(1));
        assert!(studio.piece.on_mask(), "b's mask is targeted again");
        assert!(!studio.move_layer(1, 1), "no move");
        assert!(!studio.move_layer(0, 3), "past the stack");
        assert!(!studio.move_layer(3, 0));
        studio.tool = Kind::Erase;
        studio.press(50.0, 50.0);
        assert!(!studio.move_layer(0, 2), "not during a press");
        studio.release();
    }

    /// Twins ([89]) keep their link through a reorder, and Mirror still
    /// mirrors a gesture on one onto the other after it.
    #[test]
    fn twins_stay_linked_when_reordered() {
        let mut studio = mirror_studio(crate::mirror::Axis::Vertical);
        let pixels = RgbaImage::from_pixel(50, 50, image::Rgba([10, 200, 10, 255]));
        studio.piece.place("plain".to_owned(), pixels, String::new());
        assert!(studio.move_layer(2, 0));
        assert!(studio.piece.twin(0).is_none(), "the plain layer isn't linked");
        assert!(studio.piece.twin(1).is_some() && studio.piece.twin(2).is_some());
        studio.piece.choose(2);
        assert!(studio.arrange(Arrange::Bottom));
        assert!(studio.piece.twin(0).is_some() && studio.piece.twin(2).is_some());
        assert!(studio.piece.twin(1).is_none());
        studio.piece.choose(0);
        studio.tool = Kind::Move;
        drag_stroke(&mut studio, (350.0, 420.0), (391.0, 377.0), 4);
        assert_eq!(mirrored(&studio), Ok(()), "moved after the reorder");
    }

    /// Two noisy 300 × 240 layers apart, n0 at (400, 600) and n1 at (900,
    /// 1000), both selected with n0 current, Move in hand with transforms
    /// on, undo on with nothing to undo, at 0.5×: their joint bounds are
    /// (400, 600)–(1200, 1240).
    fn grouped() -> (Studio, [RgbaImage; 2]) {
        let mut studio = undoable(Cap::DEFAULT);
        studio.camera.set_view(900.0, 800.0);
        studio.camera.zoom_at((450.0, 400.0), 0.5);
        studio.tool = Kind::Move;
        studio.transforms = true;
        let mut rng = fastrand::Rng::with_seed(102);
        let mut noisy = || RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
        let pixels = [noisy(), noisy()];
        for (i, (pixels, at)) in pixels.iter().zip([(400, 600), (900, 1000)]).enumerate() {
            studio.piece.place(format!("n{i}"), pixels.clone(), String::new());
            if let Some(layer) = studio.piece.layer_mut() {
                (layer.props.x, layer.props.y) = at;
            }
        }
        studio.piece.set_undo(Some(Cap::DEFAULT));
        assert!(studio.piece.pick(0), "Mod + click adds n0");
        assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![0, 1], Some(0)));
        assert!(studio.piece.grouped());
        assert_eq!(studio.grips(), Some(Rect { x0: 400, y0: 600, x1: 1200, y1: 1240 }), "the joint bounds");
        (studio, pixels)
    }

    fn corners(studio: &Studio) -> Vec<(i32, i32)> {
        studio.piece.doc.layers.iter().map(|layer| (layer.props.x, layer.props.y)).collect()
    }

    /// One undo step takes `studio` back to `before`, and redo to where it
    /// was.
    fn one_step(studio: &mut Studio, before: &Whole, what: &str) {
        let after = whole(studio);
        assert!(studio.undo(), "{what}: undoes");
        assert_eq!(&whole(studio), before, "{what}: undone exactly");
        assert!(!studio.undo(), "{what}: one step");
        assert!(studio.redo(), "{what}: redoes");
        assert_eq!(whole(studio), after, "{what}: redone exactly");
        assert!(studio.undo());
    }

    /// The Layers panel's clicks ([102]): Mod + click adds a layer to the
    /// selection and makes it current, or takes it out (the topmost left
    /// is then current, and the last one stays); Shift + click selects the
    /// range from the current layer, which stays current; a plain click
    /// selects one. The selection follows the layers through a reorder.
    #[test]
    fn layers_are_picked_by_mod_and_shift_click() {
        let mut studio = stacked();
        assert_eq!(studio.piece.selected(), [1]);
        assert!(studio.piece.pick(2));
        assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![1, 2], Some(2)));
        assert!(studio.piece.pick(1), "out again");
        assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![2], Some(2)));
        assert!(!studio.piece.pick(2), "the last one stays");
        assert!(studio.piece.pick(0));
        assert!(studio.piece.pick(0), "the current one out: the topmost left is current");
        assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![2], Some(2)));
        assert!(studio.piece.pick_range(0));
        assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![0, 1, 2], Some(2)));
        assert!(studio.piece.pick_range(1), "from the same anchor");
        assert_eq!(studio.piece.selected(), [1, 2]);
        assert!(studio.move_layer(1, 0), "a selected row dragged takes the others along");
        assert_eq!(names(&studio), ["b", "c", "a"]);
        assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![0, 1], Some(1)));
        studio.piece.choose(2);
        assert_eq!(studio.piece.selected(), [2], "a plain click selects one");
        assert!(!studio.piece.grouped());
    }

    /// Move, flip, turn, distort and the handles act on the group about
    /// its joint bounds ([102]), each one undo step for both layers, and
    /// Esc puts a group's move back. The painting tools stay on the
    /// current layer.
    #[test]
    fn a_group_moves_flips_and_transforms_together() {
        let (mut studio, pixels) = grouped();
        let before = whole(&studio);

        drag_stroke(&mut studio, (550.0, 720.0), (650.0, 770.0), 4);
        assert_eq!(corners(&studio), [(500, 650), (1000, 1050)], "moved together");
        one_step(&mut studio, &before, "move");

        studio.press(550.0, 720.0);
        studio.drag(700.0, 720.0);
        studio.back_out();
        studio.release();
        assert_eq!(whole(&studio), before, "Esc puts both back");
        assert!(!studio.piece.can_undo());

        assert!(studio.flip(Flip { across: true, down: false }));
        assert_eq!(corners(&studio), [(900, 600), (400, 1000)], "across the joint bounds' middle");
        for (layer, pixels) in studio.piece.doc.layers.iter().zip(&pixels) {
            assert_eq!(layer.pixels(), &image::imageops::flip_horizontal(pixels), "each flipped in place");
        }
        one_step(&mut studio, &before, "flip");

        // A quarter turn about the joint centre (800, 920): each layer's
        // centre turns with it, and each lies on its side.
        turn(&mut studio, 90.0, true);
        let centres: Vec<(i32, i32)> = studio
            .piece
            .doc
            .layers
            .iter()
            .map(|layer| {
                let (w, h) = layer.pixels().dimensions();
                assert!(w.abs_diff(240) <= 3 && h.abs_diff(300) <= 3, "on its side: {w} × {h}");
                (layer.props.x + w as i32 / 2, layer.props.y + h as i32 / 2)
            })
            .collect();
        for (centre, want) in centres.iter().zip([(1000, 670), (600, 1170)]) {
            assert!(centre.0.abs_diff(want.0) <= 3 && centre.1.abs_diff(want.1) <= 3, "{centre:?}, not {want:?}");
        }
        assert!(studio.piece.pose().is_some(), "each keeps its pose");
        one_step(&mut studio, &before, "turn");

        distort(&mut studio, 2, (120.0, 80.0), false);
        assert!(whole(&studio) != before, "distorted");
        assert!(studio.piece.doc.layers.iter().all(|layer| layer.pixels().dimensions() != (300, 240)));
        one_step(&mut studio, &before, "distort");

        // The right handle half as wide again: each layer stretches, and
        // n1 moves out with its share.
        drag_stroke(&mut studio, (1200.0, 920.0), (1600.0, 920.0), 4);
        let sized: Vec<(i32, i32, u32, u32)> = studio
            .piece
            .doc
            .layers
            .iter()
            .map(|layer| (layer.props.x, layer.props.y, layer.pixels().width(), layer.pixels().height()))
            .collect();
        for (got, want) in sized.iter().zip([(400, 600, 450, 240), (1150, 1000, 450, 240)]) {
            let near = |a: i32, b: i32| a.abs_diff(b) <= 1;
            assert!(
                near(got.0, want.0) && near(got.1, want.1) && near(got.2 as i32, want.2) && got.3 == want.3,
                "{got:?}, not {want:?}"
            );
        }
        one_step(&mut studio, &before, "resize");

        studio.tool = Kind::Erase;
        studio.press(550.0, 720.0);
        studio.drag(560.0, 730.0);
        studio.release();
        assert_eq!(studio.piece.doc.layers[1].pixels(), &pixels[1], "a brush paints the current layer alone");
        assert!(studio.piece.doc.layers[0].pixels() != &pixels[0]);
    }

    /// Adjust ([122], [131]): the values go live onto the current layer
    /// alone, whatever else is selected; letting go is one undo step and
    /// putting them back records none; Merge down bakes the lower layer's
    /// adjustment into its pixels, the upper going in through its own,
    /// and the piece shows the same.
    #[test]
    fn adjust_is_live_on_the_current_layer() {
        use zyme_format::Adjust;
        let mut studio = stacked();
        assert!(studio.piece.pick(2));
        let before = whole(&studio);
        let hsl = Adjust::hsl;
        let of = |studio: &Studio| studio.piece.doc.layers.iter().map(|l| l.props.adjust).collect::<Vec<_>>();

        assert!(studio.piece.adjust_layer(hsl(40.0, 10.0, -20.0)));
        assert!(studio.piece.adjust_layer(hsl(400.0, 10.0, -30.0)));
        assert!(!studio.piece.adjust_layer(hsl(180.0, 10.0, -30.0)), "clamped: the same");
        studio.piece.settle_props();
        let set = hsl(180.0, 10.0, -30.0);
        assert_eq!(of(&studio), [Adjust::default(), Adjust::default(), set], "the current layer alone");
        one_step(&mut studio, &before, "adjust");

        assert!(studio.piece.adjust_layer(hsl(0.0, 0.0, 50.0)));
        assert!(studio.piece.revert_props());
        assert_eq!(whole(&studio), before, "Cancel puts it back");
        assert!(!studio.undo(), "and records nothing");

        // Merge down: the lower layer's HSL baked in.
        studio.piece.choose(2);
        let layers = &mut studio.piece.doc.layers;
        layers[1].props.adjust = Adjust { brightness: 30.0, contrast: 45.0, ..hsl(0.0, 0.0, -50.0) };
        layers[2].props.adjust = Adjust { contrast: -20.0, ..hsl(0.0, 0.0, 40.0) };
        layers[2].props.x += 30;
        let look = looks(&studio);
        assert!(studio.merge(Merge::Down));
        assert_eq!(studio.piece.doc.layers[1].props.adjust, Adjust::default(), "baked in");
        assert!(looks(&studio) == look, "the piece shows the same");
    }

    /// Hide, show, opacity, blend, duplicate and delete act on every
    /// selected layer ([102]), each one undo step; the eye on a row that
    /// isn't selected acts on that one alone.
    #[test]
    fn layer_commands_act_on_the_selection() {
        let mut studio = stacked();
        assert!(studio.piece.pick(2));
        let before = whole(&studio);
        let visible = |studio: &Studio| studio.piece.doc.layers.iter().map(|l| l.props.visible).collect::<Vec<_>>();

        assert!(studio.piece.toggle_visible(1));
        assert_eq!(visible(&studio), [true, false, false]);
        one_step(&mut studio, &before, "hide");
        assert!(studio.piece.toggle_visible(0));
        assert_eq!(visible(&studio), [false, true, true], "not selected: alone");
        one_step(&mut studio, &before, "hide one");

        assert!(studio.piece.adjust_opacity(0.5));
        assert!(studio.piece.adjust_opacity(0.3));
        studio.piece.settle_props();
        let opacity: Vec<f32> = studio.piece.doc.layers.iter().map(|l| l.props.opacity).collect();
        assert_eq!(opacity, [1.0, 0.3, 0.3]);
        one_step(&mut studio, &before, "opacity");

        studio.piece.set_blend(Blend::Screen);
        let blends: Vec<Blend> = studio.piece.doc.layers.iter().map(|l| l.props.blend).collect();
        assert_eq!(blends, [Blend::Normal, Blend::Screen, Blend::Screen]);
        one_step(&mut studio, &before, "blend");

        assert!(studio.selecting(SelectKey::Copy), "Mod + J with nothing selected duplicates");
        assert_eq!(names(&studio), ["a", "b", "b copy", "c", "c copy"]);
        assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![2, 4], Some(4)), "the copies");
        assert!(studio.piece.doc.layers[2].mask.is_some(), "with its mask");
        one_step(&mut studio, &before, "duplicate");
        assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![1, 2], Some(2)), "undone, as selected");

        assert!(studio.delete_layers());
        assert_eq!(names(&studio), ["a"]);
        assert_eq!(studio.piece.current(), Some(0));
        one_step(&mut studio, &before, "delete");
        assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![1, 2], Some(2)), "undone, as selected");

        studio.piece.pick_range(0);
        assert!(studio.delete_layers());
        assert!(studio.piece.doc.layers.is_empty() && studio.piece.current().is_none(), "all of them");
        assert!(!studio.delete_layers());
        assert!(studio.undo());
        assert_eq!(whole(&studio), before);
    }

    /// Arrange with several selected ([102]) moves each as far as the
    /// others and the ends allow, keeping their order; a drag of a
    /// selected row moves the block. One undo step each.
    #[test]
    fn selected_layers_arrange_together() {
        let mut studio = stacked();
        let pixels = RgbaImage::from_pixel(60, 60, image::Rgba([90, 90, 90, 255]));
        studio.piece.place("d".to_owned(), pixels, String::new());
        studio.piece.set_undo(Some(Cap::DEFAULT));
        studio.piece.choose(0);
        assert!(studio.piece.pick(2));
        let before = whole(&studio);
        assert!(studio.arrange(Arrange::Up));
        assert_eq!(names(&studio), ["b", "a", "d", "c"]);
        assert_eq!(studio.piece.selected(), [1, 3], "the selection follows");
        assert_eq!(studio.piece.layer().map(|l| l.props.name.as_str()), Some("c"));
        one_step(&mut studio, &before, "up");
        assert!(studio.arrange(Arrange::Top));
        assert_eq!(names(&studio), ["b", "d", "a", "c"]);
        assert!(!studio.arrange(Arrange::Up), "at the top already");
        assert!(studio.arrange(Arrange::Bottom));
        assert_eq!(names(&studio), ["a", "c", "b", "d"]);
        assert!(studio.undo() && studio.undo());
        assert_eq!(whole(&studio), before);
        assert!(studio.move_layer(0, 3), "a's row dragged to the top");
        assert_eq!(names(&studio), ["b", "d", "a", "c"]);
        one_step(&mut studio, &before, "drag");
    }

    /// With Mirror on, a group's move and turn keep each twin mirrored
    /// ([89]): a selected twin of another selected layer follows it by
    /// mirroring rather than moving on its own.
    #[test]
    fn a_group_keeps_its_twins_mirrored() {
        let mut studio = mirror_studio(crate::mirror::Axis::Vertical);
        let pixels = RgbaImage::from_pixel(50, 50, image::Rgba([10, 200, 10, 255]));
        studio.piece.place("plain".to_owned(), pixels, String::new());
        studio.piece.set_undo(Some(Cap::DEFAULT));
        studio.transforms = true;
        studio.piece.choose(0);
        assert!(studio.piece.pick_range(2));
        assert_eq!(studio.piece.sources(), [0, 2], "the twin follows its source");
        let before = whole(&studio);
        let plain = corners(&studio)[2];
        studio.tool = Kind::Move;
        drag_stroke(&mut studio, (790.0, 1000.0), (750.0, 1040.0), 4);
        assert_eq!(corners(&studio)[2], (plain.0 - 40, plain.1 + 40), "the plain layer moved");
        assert_eq!(mirrored(&studio), Ok(()), "moved");
        one_step(&mut studio, &before, "move");
        turn(&mut studio, 30.0, true);
        assert_eq!(mirrored(&studio), Ok(()), "turned");
        one_step(&mut studio, &before, "turn");
    }

    /// The piece as it shows: every visible layer flattened.
    fn looks(studio: &Studio) -> RgbaImage {
        zyme_format::flatten(&studio.piece.doc)
    }

    /// Merge down ([103]): the current layer goes into the one below
    /// through its blend mode, opacity and mask, the lower one's mask
    /// applied first; the result is the lower layer, covering both, with
    /// its name, blend, opacity and lineage, and the piece shows the same.
    /// A hidden upper layer is dropped. One undo step, exactly.
    #[test]
    fn merge_down_blends_the_layer_into_the_one_below() {
        let mut studio = undoable(Cap::DEFAULT);
        let lower = RgbaImage::from_fn(200, 160, |x, y| image::Rgba([(x % 256) as u8, (y % 256) as u8, 90, 255]));
        studio.piece.place("lower".to_owned(), lower, "paper.png".to_owned());
        let upper = RgbaImage::from_fn(150, 150, |x, _| image::Rgba([200, 60, 30, (x * 255 / 150) as u8]));
        studio.piece.place("upper".to_owned(), upper, "ink.png".to_owned());
        let layers = &mut studio.piece.doc.layers;
        (layers[0].props.x, layers[0].props.y) = (300, 400);
        (layers[1].props.x, layers[1].props.y) = (420, 380);
        layers[1].props.blend = Blend::Multiply;
        layers[1].props.opacity = 0.6;
        // Each hides a band of itself.
        let band =
            |width, height| GrayImage::from_fn(width, height, |x, _| image::Luma([if x < 40 { 0 } else { 255 }]));
        layers[0].mask = Some(zyme_format::Mask::new(0, 0, band(200, 160), 255));
        layers[1].mask = Some(zyme_format::Mask::new(10, 0, band(60, 150), 255));
        studio.piece.set_undo(Some(Cap::DEFAULT));
        let (before, look) = (whole(&studio), looks(&studio));

        assert!(studio.merge(Merge::Down));
        assert_eq!(names(&studio), ["lower"]);
        assert_eq!(studio.piece.current(), Some(0));
        let merged = &studio.piece.doc.layers[0];
        assert!(merged.mask.is_none(), "the masks applied");
        assert_eq!((merged.props.x, merged.props.y), (300, 380));
        assert_eq!(merged.pixels().dimensions(), (270, 180), "covering both");
        assert_eq!(merged.props.derived_from.as_deref(), Some("paper.png"), "the lower layer's lineage");
        assert_eq!(merged.pixels().get_pixel(10, 30)[3], 0, "where the lower mask hid it");
        assert!(looks(&studio) == look, "the piece shows the same");
        one_step(&mut studio, &before, "merge down");

        // The lower layer's own blend and opacity stay, and apply to both.
        studio.piece.doc.layers[0].props.blend = Blend::Screen;
        studio.piece.doc.layers[0].props.opacity = 0.4;
        assert!(studio.merge(Merge::Down));
        let props = &studio.piece.doc.layers[0].props;
        assert_eq!((props.name.as_str(), props.blend, props.opacity), ("lower", Blend::Screen, 0.4));
        assert!(studio.undo());

        // A hidden upper layer is dropped: the lower one, its mask applied.
        studio.piece.doc.layers[0].props = before[0].0.clone();
        studio.piece.doc.layers[1].props.visible = false;
        let masked = studio.piece.doc.layers[0].masked().into_owned();
        assert!(studio.merge(Merge::Down));
        let merged = &studio.piece.doc.layers[0];
        let kept = image::imageops::crop_imm(merged.pixels(), 0, 20, 200, 160).to_image();
        assert!(kept == masked, "only the lower layer's pixels");
        assert_eq!(merged.pixels().get_pixel(250, 10)[3], 0, "nothing of the upper");
        assert!(studio.undo());

        studio.piece.choose(0);
        assert!(!studio.merge(Merge::Down), "nothing below the bottom layer");
        assert!(!studio.merge(Merge::Visible), "one visible layer");
    }

    /// Merge selected ([103]): the selected layers become one at the
    /// topmost one's place, with its name, normal and opaque, through their
    /// blends, opacities and masks; Mod + E does it with several selected.
    /// Merge visible merges the visible ones and leaves a hidden one as it
    /// is. Each is one undo step, the selection back with it.
    #[test]
    fn merge_selected_and_visible_make_one_layer() {
        let mut studio = stacked();
        studio.piece.doc.layers[2].props.blend = Blend::Multiply;
        studio.piece.doc.layers[2].props.opacity = 0.5;
        studio.piece.doc.layers[1].mask.as_mut().expect("b's mask").pixels_mut().fill(120);
        studio.piece.choose(1);
        assert!(studio.piece.pick(2));
        let before = whole(&studio);

        // b and c onto nothing, at their joint bounds, as the flatten has them.
        let (b, c) = (studio.piece.doc.layers[1].clone(), studio.piece.doc.layers[2].clone());
        let rect = studio.piece.rect_of(1).union(studio.piece.rect_of(2));
        let mut alone = zyme_format::Document::new((rect.x1 - rect.x0) as u32, (rect.y1 - rect.y0) as u32);
        alone.layers = vec![b, c];
        for layer in &mut alone.layers {
            layer.props.x -= rect.x0;
            layer.props.y -= rect.y0;
        }
        let expected = zyme_format::flatten(&alone);

        assert!(studio.key(CanvasKey::Merge(Merge::Down)), "Mod + E with several");
        assert_eq!(names(&studio), ["a", "c"]);
        assert_eq!((studio.piece.current(), studio.piece.selected()), (Some(1), vec![1]));
        let merged = &studio.piece.doc.layers[1];
        assert!(*merged.pixels() == expected);
        assert_eq!((merged.props.x, merged.props.y), (rect.x0, rect.y0));
        assert_eq!((merged.props.blend, merged.props.opacity, merged.props.visible), (Blend::Normal, 1.0, true));
        assert!(merged.mask.is_none() && merged.props.derived_from.is_none(), "no mask, lineage severed");
        one_step(&mut studio, &before, "merge selected");
        assert_eq!((studio.piece.current(), studio.piece.selected()), (Some(2), vec![1, 2]), "undone, as selected");

        // Two not side by side: the merged layer lands at the topmost's place.
        studio.piece.choose(0);
        assert!(studio.piece.pick(2));
        assert!(studio.merge(Merge::Selected));
        assert_eq!(names(&studio), ["b", "c"]);
        assert!(studio.undo());

        // Merge visible with b hidden: a and c merge, b stays as it was.
        studio.piece.choose(1);
        assert!(studio.piece.toggle_visible(1));
        let hidden = studio.piece.doc.layers[1].clone();
        let look = looks(&studio);
        assert!(studio.merge(Merge::Visible));
        assert_eq!(names(&studio), ["b", "c"]);
        assert!(studio.piece.doc.layers[0] == hidden, "the hidden layer untouched");
        assert_eq!(studio.piece.current(), Some(1));
        assert!(looks(&studio) == look);
        assert!(studio.undo());
        assert!(studio.piece.toggle_visible(2));
        assert!(!studio.merge(Merge::Visible), "one visible layer");
        assert!(!studio.merge(Merge::Selected), "one selected");
    }

    /// Flatten image ([103]): one layer the canvas's size, what the piece
    /// shows, masks applied, hidden layers and what hangs off the canvas
    /// gone, its transparency kept. One undo step, the selection back.
    #[test]
    fn flatten_image_leaves_one_layer_the_canvas_size() {
        let mut studio = stacked();
        studio.piece.doc.layers[1].mask.as_mut().expect("b's mask").pixels_mut().fill(0);
        studio.piece.doc.layers[0].props.visible = false;
        studio.piece.doc.layers[2].props.x = -50;
        studio.piece.choose(1);
        assert!(studio.piece.pick(2));
        let (before, look) = (whole(&studio), looks(&studio));
        assert!(studio.merge(Merge::Flatten));
        assert_eq!(names(&studio), [crate::piece::FLATTENED]);
        assert_eq!((studio.piece.current(), studio.piece.selected()), (Some(0), vec![0]));
        let flat = &studio.piece.doc.layers[0];
        assert_eq!((flat.props.x, flat.props.y, flat.pixels().dimensions()), (0, 0, SIZE));
        assert!(*flat.pixels() == look && flat.mask.is_none());
        let a = before[0].0.clone();
        assert_eq!(flat.pixels().get_pixel(a.x as u32 + 1, a.y as u32 + 1)[3], 0, "hidden a is gone, b masked out");
        assert_eq!(flat.pixels().get_pixel(SIZE.0 - 1, SIZE.1 - 1)[3], 0, "the paper stays clear");
        one_step(&mut studio, &before, "flatten");
        assert_eq!((studio.piece.current(), studio.piece.selected()), (Some(2), vec![1, 2]), "undone, as selected");
        studio.piece.doc.layers.clear();
        studio.piece.choose(0);
        assert!(!studio.merge(Merge::Flatten), "no layer");
    }

    /// A merge ends the twins' link and the kept pose of the layers it
    /// merges ([103]): the merged layer follows nothing.
    #[test]
    fn a_merge_ends_twins_and_kept_poses() {
        let mut studio = mirror_studio(crate::mirror::Axis::Vertical);
        studio.transforms = true;
        studio.tool = Kind::Move;
        turn(&mut studio, 25.0, false);
        assert!(studio.piece.pose().is_some() && studio.piece.twin(0).is_some());
        let current = studio.piece.current().expect("a twin");
        studio.piece.choose(current.max(1));
        assert!(studio.merge(Merge::Down));
        assert_eq!(studio.piece.doc.layers.len(), 1);
        assert!(studio.piece.twin(0).is_none(), "unlinked");
        assert!(studio.piece.pose().is_none(), "its pose ended");
    }

    /// Four layers over the same 400 px square at (100, 100), bottom up: an
    /// opaque one; one opaque on its left quarter and faint (alpha 20,
    /// under `PICK_ALPHA`) elsewhere; one hidden; one masked out wholly.
    /// And an opaque 100 px one at (700, 700) on top, current.
    fn picking() -> Studio {
        let mut studio = new_studio();
        studio.picks = true;
        let square = |name: &str, pixels: RgbaImage, studio: &mut Studio| {
            studio.piece.place(name.to_owned(), pixels, String::new());
            let layer = studio.piece.layer_mut().expect("placed");
            (layer.props.x, layer.props.y) = (100, 100);
        };
        square("opaque", RgbaImage::from_pixel(400, 400, image::Rgba([40, 40, 40, 255])), &mut studio);
        let faint = RgbaImage::from_fn(400, 400, |x, _| image::Rgba([90, 90, 90, if x < 100 { 255 } else { 20 }]));
        square("faint", faint, &mut studio);
        square("hidden", RgbaImage::from_pixel(400, 400, image::Rgba([0, 0, 0, 255])), &mut studio);
        studio.piece.layer_mut().expect("placed").props.visible = false;
        square("masked", RgbaImage::from_pixel(400, 400, image::Rgba([0, 0, 0, 255])), &mut studio);
        studio.piece.layer_mut().expect("placed").mask = Some(zyme_format::Mask::new(0, 0, GrayImage::new(0, 0), 0));
        studio.piece.place(
            "top".to_owned(),
            RgbaImage::from_pixel(100, 100, image::Rgba([200, 0, 0, 255])),
            String::new(),
        );
        let layer = studio.piece.layer_mut().expect("placed");
        (layer.props.x, layer.props.y) = (700, 700);
        studio.camera.set_view(900.0, 800.0);
        studio.camera.fit();
        studio
    }

    fn click(studio: &mut Studio, (x, y): (f32, f32)) {
        studio.press(x, y);
        studio.release();
    }

    fn double_click(studio: &mut Studio, (x, y): (f32, f32)) -> bool {
        click(studio, (x, y));
        click(studio, (x, y));
        let (sx, sy) = studio.camera.to_screen(x, y);
        studio.double_click(sx, sy)
    }

    /// Picking ([129]): the topmost layer that shows at a point, past a
    /// hidden one, one masked out and one too faint there.
    #[test]
    fn the_topmost_layer_that_shows_is_picked() {
        let studio = picking();
        assert_eq!(studio.piece.layer_at(150.0, 150.0), Some(1), "the faint layer's opaque quarter");
        assert_eq!(studio.piece.layer_at(300.0, 300.0), Some(0), "through its faint part, the hidden and the masked");
        assert_eq!(studio.piece.layer_at(750.0, 750.0), Some(4));
        assert_eq!(studio.piece.layer_at(600.0, 300.0), None, "the paper");
        assert_eq!(studio.piece.layer_at(-50.0, 300.0), None, "the pasteboard");
        // A layer at a low opacity lets the pick through too.
        let mut studio = picking();
        studio.piece.doc.layers[1].props.opacity = 0.05;
        assert_eq!(studio.piece.layer_at(150.0, 150.0), Some(0));
    }

    /// A double-click with Move makes the layer under it current, with its
    /// handles, out of a multi-select too; on nothing it picks nothing.
    /// No other tool picks.
    #[test]
    fn a_double_click_picks_the_layer_under_it() {
        let mut studio = picking();
        assert!(studio.piece.pick(1), "a multi-select of two");
        assert!(double_click(&mut studio, (300.0, 300.0)));
        assert_eq!((studio.piece.current(), studio.piece.selected()), (Some(0), vec![0]));
        assert_eq!(studio.grips(), Some(Rect::sized(100, 100, 400, 400)), "its handles show at once");
        assert!(!double_click(&mut studio, (600.0, 300.0)), "nothing there");
        assert_eq!(studio.piece.current(), Some(0), "the current layer stays");
        assert!(studio.handles_hidden(), "its clicks put the handles away");
        assert!(double_click(&mut studio, (750.0, 750.0)));
        assert!(!studio.handles_hidden(), "a pick shows them");
        assert_eq!(studio.piece.layer_rect(), Rect::sized(700, 700, 100, 100), "the clicks moved nothing");
        studio.tool = Kind::Erase;
        let (x, y) = studio.camera.to_screen(150.0, 150.0);
        assert!(!studio.double_click(x, y), "Move's alone");
        assert_eq!(studio.piece.current(), Some(4));
    }

    /// A click where no layer shows hides the handles, the layer staying
    /// current; a click on a layer that isn't current doesn't (the first
    /// of a double-click). A press on the current layer's pixels, or
    /// taking Move up again, brings them back, and a drag from nowhere
    /// still moves the layer.
    #[test]
    fn a_click_off_every_layer_hides_the_handles() {
        let mut studio = picking();
        click(&mut studio, (300.0, 300.0));
        assert!(!studio.handles_hidden(), "a layer shows there, if not the current one");
        for at in [(600.0, 300.0), (-80.0, -80.0)] {
            click(&mut studio, at);
            assert!(studio.handles_hidden(), "{at:?}: the paper and the pasteboard hide them");
            assert!(studio.grips().is_none() && studio.nodes().is_empty() && studio.corners().is_empty());
            assert_eq!(studio.piece.current(), Some(4), "the layer stays current");
            click(&mut studio, (750.0, 750.0));
            assert!(!studio.handles_hidden(), "a press on its pixels brings them back");
        }
        click(&mut studio, (600.0, 300.0));
        assert!(studio.choose_tool(Kind::Move), "Move again");
        assert!(!studio.handles_hidden());
        // A drag from the paper moves the layer, handles and all.
        stroke(&mut studio, (600.0, 300.0), (640.0, 300.0));
        assert!(!studio.handles_hidden(), "a drag isn't a click");
        assert_eq!(studio.piece.layer_rect(), Rect::sized(740, 700, 100, 100));
        // Hidden, a press where a handle was is a move, not a resize.
        click(&mut studio, (600.0, 300.0));
        stroke(&mut studio, (740.0, 700.0), (750.0, 700.0));
        assert_eq!(studio.piece.layer_rect(), Rect::sized(750, 700, 100, 100), "moved, not resized");
        // Without `picks` (Promise), Move is as it was.
        let mut studio = picking();
        studio.picks = false;
        click(&mut studio, (600.0, 300.0));
        assert!(!studio.handles_hidden());
        assert!(!double_click(&mut studio, (300.0, 300.0)));
        assert_eq!(studio.piece.current(), Some(4));
    }

    /// A studio for adjustment layers ([133]): 400 × 300, undo on,
    /// adjustment layers on, two picture layers (a gradient under a smaller
    /// patch), the top one current.
    fn adjusting() -> Studio {
        let mut studio = Canvas::new(&Kind::ALL, Counted::default(), (400, 300)).with_undo(Cap::DEFAULT);
        studio.adjustments = true;
        let gradient = RgbaImage::from_fn(400, 300, |x, y| {
            image::Rgba([(x * 255 / 400) as u8, (y * 255 / 300) as u8, ((x + y) % 256) as u8, 255])
        });
        studio.piece.place("base".to_owned(), gradient, String::new());
        let patch = RgbaImage::from_fn(120, 80, |x, _| image::Rgba([250, 20, 40, if x < 60 { 255 } else { 160 }]));
        studio.piece.place("patch".to_owned(), patch, String::new());
        studio.piece.redraw();
        studio
    }

    /// The view is the whole flatten, exactly.
    fn shows_the_flatten(studio: &mut Studio) -> bool {
        studio.piece.redraw();
        *studio.piece.flat() == zyme_format::flatten(&studio.piece.doc)
    }

    /// A brush of `tool`, `size` canvas pixels across, hard, at `strength`.
    fn mask_brush(studio: &mut Studio, tool: Kind, size: f32, strength: f32) {
        studio.tool = tool;
        let zoom = studio.camera.zoom();
        let settings = &mut studio.settings[tool as usize];
        (settings.size, settings.softness, settings.strength) = (size * zoom, 0.0, strength);
    }

    /// The current layer's mask, whole.
    fn mask_of(studio: &Studio) -> GrayImage {
        studio.piece.layer().and_then(|layer| layer.mask.as_ref()).map(|mask| mask.pixels().clone()).unwrap_or_default()
    }

    const BLUR: zyme_format::Effect = zyme_format::Effect::Blur { radius: 6.0 };
    const NOISE: zyme_format::Effect = zyme_format::Effect::Noise { amount: 0.6, size: 1, seed: 11 };
    const HSV: zyme_format::Effect = zyme_format::Effect::Hsv { hue: 120.0, saturation: -40.0, lightness: 10.0 };

    /// Each type lands above the current layer, current after, named for
    /// its type, its mask black over the canvas: the view doesn't change.
    /// One undo step each. With adjustment layers off, nothing is added.
    #[test]
    fn each_type_is_added_above_the_current_layer_empty() {
        let mut off = adjusting();
        off.adjustments = false;
        assert!(!off.add_adjustment(BLUR), "off unless the app turns it on");
        let mut studio = adjusting();
        let before = studio.piece.flat().clone();
        studio.piece.choose(0);
        for (effect, name) in [(BLUR, "Blur"), (NOISE, "Noise"), (HSV, "Hue/Saturation")] {
            let below = studio.piece.current().expect("a layer");
            assert!(studio.add_adjustment(effect));
            let layer = studio.piece.layer().expect("current");
            assert_eq!(studio.piece.current(), Some(below + 1), "{name}: above the current layer");
            assert_eq!((layer.props.name.as_str(), layer.effect), (name, Some(effect)));
            assert_eq!(studio.effect(), Some(effect));
            let mask = layer.mask.as_ref().expect("a mask");
            assert_eq!(mask.pixels().dimensions(), (400, 300));
            assert!(mask.pixels().iter().all(|&v| v == 0), "{name}: empty");
            assert!(shows_the_flatten(&mut studio));
            assert!(*studio.piece.flat() == before, "{name}: nothing changes until it's painted");
        }
        assert_eq!(studio.piece.doc.layers.len(), 5);
        assert_eq!(studio.piece.doc.layers[4].props.name, "patch", "the top layer stays on top");
        assert!(studio.undo() && studio.undo() && studio.undo());
        assert_eq!(studio.piece.doc.layers.len(), 2);
        assert!(studio.redo());
        assert_eq!(studio.effect(), Some(BLUR));
    }

    /// The brushes paint an adjustment layer's mask: Noise paints the
    /// effect in (white) and Erase takes it out (black); painting in and
    /// erasing all of it out leaves the mask black again. The pixels
    /// below never change, the view is the flatten after every stroke,
    /// and undo takes a stroke back.
    #[test]
    fn brushes_paint_the_effect_in_and_erase_it_out() {
        for effect in [BLUR, NOISE, HSV] {
            let mut studio = adjusting();
            let pictures: Vec<RgbaImage> = studio.piece.doc.layers.iter().map(|l| l.pixels().clone()).collect();
            assert!(studio.add_adjustment(effect));
            mask_brush(&mut studio, Kind::Noise, 40.0, 1.0);
            drag_stroke(&mut studio, (100.0, 150.0), (300.0, 150.0), 8);
            let mask = mask_of(&studio);
            assert_eq!(mask.get_pixel(200, 150)[0], 255, "{effect:?}: painted in");
            assert_eq!(mask.get_pixel(200, 50)[0], 0, "{effect:?}: only where it was painted");
            assert!(shows_the_flatten(&mut studio), "{effect:?}");
            let with = studio.piece.flat().get_pixel(200, 150).0;
            if let Some(layer) = studio.piece.layer_mut() {
                layer.props.visible = false;
            }
            assert!(zyme_format::flatten(&studio.piece.doc).get_pixel(200, 150).0 != with, "{effect:?} shows");
            if let Some(layer) = studio.piece.layer_mut() {
                layer.props.visible = true;
            }
            // Undo takes the stroke back, redo brings it.
            assert!(studio.undo());
            assert!(mask_of(&studio).iter().all(|&v| v == 0), "{effect:?}: undone");
            assert!(studio.redo());
            assert!(mask_of(&studio) == mask);
            mask_brush(&mut studio, Kind::Erase, 70.0, 1.0);
            drag_stroke(&mut studio, (90.0, 150.0), (310.0, 150.0), 8);
            assert!(mask_of(&studio).iter().all(|&v| v == 0), "{effect:?}: erased out, all black");
            assert!(shows_the_flatten(&mut studio));
            let after: Vec<RgbaImage> =
                studio.piece.doc.layers.iter().filter(|l| !l.is_adjustment()).map(|l| l.pixels().clone()).collect();
            assert!(after == pictures, "{effect:?}: the pixels below never change");
        }
    }

    /// Blur softens an adjustment layer's mask and Smudge drags it, as on
    /// any mask; Move and Warp don't apply, and show no handles.
    #[test]
    fn blur_and_smudge_work_the_mask_and_move_and_warp_do_not_apply() {
        let mut studio = adjusting();
        assert!(studio.add_adjustment(HSV));
        mask_brush(&mut studio, Kind::Noise, 60.0, 1.0);
        drag_stroke(&mut studio, (200.0, 150.0), (201.0, 150.0), 1);
        let painted = mask_of(&studio);
        mask_brush(&mut studio, Kind::Blur, 120.0, 1.0);
        drag_stroke(&mut studio, (200.0, 150.0), (201.0, 150.0), 1);
        let edge = mask_of(&studio).get_pixel(232, 150)[0];
        assert!(edge > 0 && edge < 255, "softened: {edge}");
        mask_brush(&mut studio, Kind::Smudge, 60.0, 1.0);
        drag_stroke(&mut studio, (200.0, 150.0), (260.0, 150.0), 12);
        assert!(mask_of(&studio).get_pixel(250, 150)[0] > painted.get_pixel(250, 150)[0], "dragged along");
        assert!(shows_the_flatten(&mut studio));
        let before = masked(&studio);
        for tool in [Kind::Move, Kind::Warp] {
            studio.tool = tool;
            assert_eq!(studio.grips(), None, "{tool:?}: no handles");
            assert!(studio.nodes().is_empty(), "{tool:?}: no lattice");
            assert_eq!(studio.press(200.0, 150.0), Pressed::Missed, "{tool:?}");
            studio.drag(260.0, 200.0);
            studio.release();
        }
        assert!(masked(&studio) == before, "nothing moved");
    }

    /// Settings dragged live: a blur's drawn from what's below averaged
    /// down while it moves, and the release (`settle_props`) draws it
    /// exactly, the same as the flatten, as one undo step. HSV and noise
    /// are drawn exactly as they move.
    #[test]
    fn live_edits_equal_the_flatten_on_release() {
        for (effect, then) in [
            (BLUR, [zyme_format::Effect::Blur { radius: 30.0 }, zyme_format::Effect::Blur { radius: 90.0 }]),
            (HSV, [zyme_format::Effect::Hsv { hue: -60.0, saturation: 30.0, lightness: 0.0 }, HSV]),
            (NOISE, [zyme_format::Effect::Noise { amount: 0.2, size: 3, seed: 2 }, NOISE]),
        ] {
            let mut studio = adjusting();
            // Zoomed out, as on a large canvas: the display scale is a third.
            studio.camera.zoom_at((0.0, 0.0), 0.3);
            assert!(studio.add_adjustment(effect));
            mask_brush(&mut studio, Kind::Noise, 160.0, 1.0);
            drag_stroke(&mut studio, (80.0, 150.0), (320.0, 150.0), 6);
            assert!(shows_the_flatten(&mut studio));
            for (i, live) in then.into_iter().enumerate() {
                let changed = studio.adjust_effect(live);
                assert!(changed || live == effect, "{live:?}");
                studio.piece.redraw();
                if !matches!(live, zyme_format::Effect::Blur { .. }) {
                    assert!(shows_the_flatten(&mut studio), "{live:?} is exact as it moves");
                } else if i == 1 {
                    assert!(*studio.piece.flat() != zyme_format::flatten(&studio.piece.doc), "a cheap preview");
                }
            }
            assert!(!studio.adjust_effect(BLUR) || matches!(effect, zyme_format::Effect::Blur { .. }));
            studio.piece.settle_props();
            assert!(shows_the_flatten(&mut studio), "{effect:?}: exact on release");
            let settled = studio.effect();
            assert!(studio.undo());
            assert_eq!(studio.effect(), Some(effect), "one step back to where it started");
            assert!(shows_the_flatten(&mut studio));
            assert!(studio.redo());
            assert_eq!(studio.effect(), settled);
        }
    }

    /// A blur reaching past `EXACT_REACH` is mixed in from its averaged-down
    /// effect while its mask is painted, and drawn exactly at the release;
    /// one within it is exact all along. Painting a layer under a blur
    /// redraws as far as the blur spreads it.
    #[test]
    fn the_redraw_stays_exact_around_blurs() {
        for radius in [6.0, 80.0] {
            let mut studio = adjusting();
            assert!(studio.add_adjustment(zyme_format::Effect::Blur { radius }));
            mask_brush(&mut studio, Kind::Noise, 50.0, 1.0);
            studio.press(120.0, 140.0);
            for x in [150.0, 200.0, 250.0] {
                studio.drag(x, 140.0);
                studio.piece.redraw();
                if radius < piece::EXACT_REACH as f32 {
                    assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "exact as it paints");
                }
            }
            studio.release();
            assert!(shows_the_flatten(&mut studio), "radius {radius}: exact after the release");
            // A layer under the blur, painted: the change spreads.
            studio.piece.choose(1);
            mask_brush(&mut studio, Kind::Erase, 30.0, 1.0);
            drag_stroke(&mut studio, (180.0, 140.0), (220.0, 150.0), 4);
            assert!(shows_the_flatten(&mut studio), "radius {radius}: under the blur");
            // And one above it.
            assert!(studio.add_adjustment(HSV));
            studio.piece.choose(2);
            mask_brush(&mut studio, Kind::Noise, 30.0, 1.0);
            drag_stroke(&mut studio, (100.0, 100.0), (140.0, 120.0), 4);
            assert!(shows_the_flatten(&mut studio), "radius {radius}: a blur's mask under another layer");
        }
    }

    /// An adjustment layer moves up and down the stack as any layer does,
    /// changing what it reaches, and is deleted; the view is the flatten
    /// each time, and undo puts each back.
    #[test]
    fn adjustment_layers_reorder_and_delete() {
        let mut studio = adjusting();
        studio.piece.choose(0);
        assert!(studio.add_adjustment(HSV));
        mask_brush(&mut studio, Kind::Noise, 400.0, 1.0);
        drag_stroke(&mut studio, (200.0, 150.0), (201.0, 150.0), 1);
        assert!(shows_the_flatten(&mut studio));
        let under = studio.piece.flat().clone();
        assert!(studio.piece.arrange(Arrange::Up), "above the patch");
        assert_eq!(studio.piece.current(), Some(2));
        assert!(studio.piece.is_adjustment(2));
        assert!(shows_the_flatten(&mut studio));
        assert!(*studio.piece.flat() != under, "the patch is changed too now");
        assert!(studio.move_layer(2, 0), "to the bottom: nothing under it");
        assert!(shows_the_flatten(&mut studio));
        assert!(studio.undo() && studio.undo());
        assert!(shows_the_flatten(&mut studio));
        assert!(*studio.piece.flat() == under);
        assert!(studio.delete_layers());
        assert_eq!(studio.piece.doc.layers.len(), 2);
        assert!(shows_the_flatten(&mut studio));
        assert!(studio.undo());
        assert!(studio.piece.is_adjustment(1));
        assert!(shows_the_flatten(&mut studio));
        assert!(*studio.piece.flat() == under);
    }

    /// Merge down bakes an adjustment layer into the layer below, and
    /// Merge visible and Flatten image bake it into what's under it: each
    /// leaves the view as it was. Nothing merges down onto one.
    #[test]
    fn merging_bakes_an_adjustment_layer_in() {
        for merge in [Merge::Down, Merge::Visible, Merge::Flatten] {
            let mut studio = adjusting();
            studio.piece.choose(0);
            assert!(studio.add_adjustment(zyme_format::Effect::Hsv { hue: 90.0, saturation: 0.0, lightness: 0.0 }));
            mask_brush(&mut studio, Kind::Noise, 120.0, 1.0);
            drag_stroke(&mut studio, (150.0, 150.0), (250.0, 150.0), 4);
            let shown = zyme_format::flatten(&studio.piece.doc);
            assert!(studio.piece.merge(merge), "{merge:?}");
            assert!(studio.piece.doc.layers.iter().all(|layer| !layer.is_adjustment()), "{merge:?}: baked in");
            assert!(zyme_format::flatten(&studio.piece.doc) == shown, "{merge:?}: shows the same");
            assert!(shows_the_flatten(&mut studio));
        }
        // A blur merged down onto the patch alone blurs it outward, the
        // layer growing as far as the blur spread it, and no further.
        let mut studio = adjusting();
        assert!(studio.add_adjustment(BLUR));
        mask_brush(&mut studio, Kind::Noise, 400.0, 1.0);
        drag_stroke(&mut studio, (200.0, 150.0), (201.0, 150.0), 1);
        let patch = studio.piece.rect_of(1);
        assert!(studio.piece.merge(Merge::Down));
        let merged = studio.piece.rect_of(1);
        assert!(merged.x0 < patch.x0 && merged.x1 > patch.x1, "a blur spreads the layer below: {merged:?}");
        assert!(merged.x0 >= patch.x0 - 6 && merged.x1 <= patch.x1 + 6, "as far as it reaches: {merged:?}");
        assert!(studio.piece.layer().is_some_and(|layer| layer.props.name == "patch" && !layer.is_adjustment()));
        assert!(shows_the_flatten(&mut studio));
        studio.piece.choose(1);
        assert!(studio.add_adjustment(HSV));
        studio.piece.choose(1);
        assert!(studio.piece.arrange(Arrange::Up));
        assert!(!studio.piece.merge(Merge::Down), "nothing merges down onto an adjustment layer");
    }

    /// A piece with adjustment layers saves and reopens the same: each
    /// layer's effect, mask and props, and the view. With adjustment layers
    /// off, it opens flattened, and isn't tied to the file.
    #[test]
    fn adjustment_layers_save_and_reopen() {
        let dir = std::env::temp_dir().join(format!("zyme-canvas-adjust-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut studio = adjusting();
        for (effect, at) in [(BLUR, 120.0), (NOISE, 200.0), (HSV, 280.0)] {
            assert!(studio.add_adjustment(effect));
            mask_brush(&mut studio, Kind::Noise, 70.0, 0.8);
            drag_stroke(&mut studio, (at, 60.0), (at, 240.0), 6);
        }
        if let Some(layer) = studio.piece.layer_mut() {
            (layer.props.opacity, layer.props.blend) = (0.7, Blend::Multiply);
        }
        assert!(shows_the_flatten(&mut studio));
        let shown = studio.piece.flat().clone();
        let path = studio.piece.save(Some(&dir.join("adjusted"))).expect("saved");
        let doc = piece::open(&path).expect("read");
        let mut reopened = Canvas::new(&Kind::ALL, Counted::default(), (10, 10)).with_undo(Cap::DEFAULT);
        reopened.adjustments = true;
        reopened.open(doc, path.clone());
        assert_eq!(reopened.piece.size(), (400, 300));
        assert_eq!(reopened.piece.current(), Some(4), "the top layer current");
        assert_eq!(reopened.piece.saved_to.as_deref(), Some(path.as_path()));
        let effects = |studio: &Studio| studio.piece.doc.layers.iter().map(|layer| layer.effect).collect::<Vec<_>>();
        assert_eq!(effects(&reopened), effects(&studio));
        let seen = |studio: &Studio| {
            studio
                .piece
                .doc
                .layers
                .iter()
                .map(|layer| {
                    let mask = layer.mask.as_ref().map(|mask| mask.covering(400, 300).pixels().clone());
                    (layer.props.clone(), layer.pixels().clone(), mask)
                })
                .collect::<Vec<_>>()
        };
        assert!(seen(&reopened) == seen(&studio), "the same layers");
        assert!(shows_the_flatten(&mut reopened));
        assert!(*reopened.piece.flat() == shown, "and shows the same");
        // Painted again and saved back where it came from.
        mask_brush(&mut reopened, Kind::Erase, 400.0, 1.0);
        drag_stroke(&mut reopened, (200.0, 150.0), (201.0, 150.0), 1);
        assert_eq!(reopened.piece.save(None).expect("saved back"), path);
        let again = piece::open(&path).expect("read again");
        assert!(again.layers[4].mask.as_ref().is_some_and(|mask| mask.pixels().iter().all(|&v| v == 0)));
        let mut off = Canvas::new(&Kind::ALL, Counted::default(), (10, 10));
        off.open(piece::open(&path).expect("read"), path.clone());
        assert_eq!(off.piece.doc.layers.len(), 1, "flattened with adjustment layers off");
        assert_eq!(off.piece.saved_to, None);
        assert!(shows_the_flatten(&mut off));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Times an adjustment layer covering a 4096² canvas ([133]): a Blur
    /// (radius 8, 24, 100 and 400) and an HSV layer, over one picture
    /// layer. For each: the full flatten, the press's hold (and the
    /// averaged-down effect, past `EXACT_REACH`), a frame of its mask
    /// painted with a 600 px brush moving 40 px, the release's exact
    /// redraw, and a settings drag's frame and its settle. Run in release:
    /// `cargo test --release -p zyme-canvas -- --ignored --nocapture adjustment_timing`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn adjustment_timing() {
        let ms = |start: std::time::Instant| start.elapsed().as_secs_f64() * 1000.0;
        let side = 4096;
        for effect in [
            zyme_format::Effect::Blur { radius: 8.0 },
            zyme_format::Effect::Blur { radius: 24.0 },
            zyme_format::Effect::Blur { radius: 100.0 },
            zyme_format::Effect::Blur { radius: 400.0 },
            HSV,
        ] {
            let mut studio = Canvas::new(&Kind::ALL, Counted::default(), (side, side)).with_undo(Cap::DEFAULT);
            studio.adjustments = true;
            let picture = RgbaImage::from_fn(side, side, |x, y| {
                image::Rgba([(x % 256) as u8, (y % 256) as u8, ((x ^ y) % 256) as u8, 255])
            });
            studio.piece.place("picture".to_owned(), picture, String::new());
            studio.camera.zoom_at((0.0, 0.0), 0.25);
            studio.piece.redraw();
            assert!(studio.add_adjustment(effect));
            if let Some(mask) = studio.piece.layer_mut().and_then(|layer| layer.mask.as_mut()) {
                mask.pixels_mut().fill(255);
            }
            studio.piece.touch(studio.piece.bounds());
            let start = std::time::Instant::now();
            studio.piece.redraw();
            let full = ms(start);
            mask_brush(&mut studio, Kind::Erase, 600.0, 1.0);
            let start = std::time::Instant::now();
            studio.press(1000.0, 2000.0);
            studio.piece.redraw();
            let press = ms(start);
            let frames = 20;
            let start = std::time::Instant::now();
            for i in 1..=frames {
                studio.drag(1000.0 + 40.0 * i as f32, 2000.0);
                studio.piece.redraw();
            }
            let frame = ms(start) / f64::from(frames);
            studio.release();
            let start = std::time::Instant::now();
            studio.piece.redraw();
            let release = ms(start);
            let drags = 10;
            let start = std::time::Instant::now();
            for i in 1..=drags {
                let live = match effect {
                    zyme_format::Effect::Blur { radius } => zyme_format::Effect::Blur { radius: radius + i as f32 },
                    _ => zyme_format::Effect::Hsv { hue: 10.0 * i as f32, saturation: 0.0, lightness: 0.0 },
                };
                studio.adjust_effect(live);
                studio.piece.redraw();
            }
            let drag = ms(start) / f64::from(drags);
            let start = std::time::Instant::now();
            studio.piece.settle_props();
            studio.piece.redraw();
            let settle = ms(start);
            eprintln!(
                "{effect:?}: flatten {full:.0} ms, press {press:.0} ms, painting {frame:.1} ms a frame, release {release:.0} ms; settings drag {drag:.1} ms a frame, settle {settle:.0} ms"
            );
        }
    }
}
