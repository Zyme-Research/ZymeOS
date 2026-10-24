//! Promise: a collage tool with no undo (`apps/promise.md`). Pictures drop in
//! blind from its input folder (`~/Zyme/Default` unless it's set elsewhere in
//! its settings, which are its entry in the central `io.json`) as layers; blur, noise, erase, smudge and warp work
//! them, each with a number of strokes per composition that runs down as
//! its button fades. Nothing can be taken back. Moving a layer, resizing it
//! with Move's handles and changing its blend mode are free.
//!
//! Pixels are worked on the CPU, a gesture at a time, and only what changed
//! is flattened again; Slint draws the result through wgpu. The canvas sits
//! on a pasteboard under a camera (Ctrl/Cmd + scroll zooms, Space or Ctrl/Cmd
//! + drag pans, `0` fits), which moves the view and never the piece.
//!
//! Every key goes through one dispatcher (`keys`), and `?` lists them.

mod brush;
mod camera;
mod keys;
mod piece;
mod rect;
mod reveal;
mod scale;
mod smudge;
mod tools;
mod warp;

use std::cell::RefCell;
use std::rc::Rc;

use std::path::Path;
use std::time::Duration;

use futures_channel::oneshot;
use image::RgbaImage;
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use zyme_format::Blend;
use zyme_io::{AppIo, Config, Draw};

use camera::{Camera, Hand, NavKey};
use keys::{Action, Context, ShiftKey};
use piece::Piece;
use rect::Rect;
use reveal::{Effect, Reveal};
use scale::Handle;
use smudge::Smudge;
use tools::{Budgets, Settings, Tool};
use warp::{Bend, Lattice};

slint::include_modules!();

/// The blend modes, in the order of the panel's buttons.
const BLENDS: [Blend; 5] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Darken, Blend::Lighten];

/// Promise's name in the central input/output config.
const SLUG: &str = "promise";

/// How often a change to the config made elsewhere is looked for: the
/// tick Files follows it on.
const TICK: Duration = Duration::from_secs(1);

/// How near a press must be to a warp node or a resize handle to take it,
/// in screen pixels, whatever the zoom (`core/app-feel.md` §3.6: handles get
/// a fat hit area).
const HANDLE_REACH: f32 = 14.0;

/// A gesture in progress.
enum Stroke {
    Reveal(Reveal),
    Smudge(Smudge),
    Move {
        from: (f32, f32),
        start: (i32, i32),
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
        /// As a warp drag's: the display scale, fixed at the press, and the
        /// source averaged down near it.
        scale: f32,
        small: Option<RgbaImage>,
        /// The rectangle under the hand, and whether the layer shows it yet.
        to: Rect,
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
        bent: bool,
        /// The lattice has moved since the layer last showed it.
        stale: bool,
    },
}

struct Studio {
    piece: Piece,
    tool: Tool,
    settings: [Settings; Tool::ALL.len()],
    budgets: Budgets,
    /// Its entry in `io.json`: where it draws from and where Save opens.
    /// `None` without a home folder.
    io: Option<AppIo>,
    draw: Draw,
    stroke: Option<Stroke>,
    importing: bool,
    /// The save dialog is open.
    asking_where: bool,
    /// New was pressed once on an unsaved piece.
    confirm_new: bool,
    /// A redraw is waiting for the next turn of the event loop.
    frame_due: bool,
    status: String,
    camera: Camera,
    hand: Hand,
    /// Shift, as Promise tracks it (`keys::ShiftKey`): never Slint's.
    shift: ShiftKey,
    /// A pan in progress: the screen point it was pressed at, and where the
    /// canvas's corner was then.
    pan: Option<((f32, f32), (f32, f32))>,
    /// A Shift + drag resize in progress.
    resize: Option<Resize>,
}

/// Shift + drag on the canvas resizing the brush (`core/app-feel.md` §3.4):
/// the screen point it was pressed at, where the ring stays, and the size
/// then. Never a stroke, so it spends nothing.
struct Resize {
    at: (f32, f32),
    from: f32,
}

/// What a key's action leaves for the window to do.
#[derive(Debug, PartialEq, Eq)]
enum Then {
    /// The studio changed: show it.
    Show,
    Import,
    /// Save, or Save As (`true`).
    Save(bool),
    /// Open (`true`) or close the Keys sheet.
    Sheet(bool),
    CloseSettings,
    Nothing,
}

/// What a pointer move during a press asks of the window.
#[derive(Debug, PartialEq, Eq)]
enum Moved {
    /// The camera moved: show it.
    Camera,
    /// A resize changed the brush's size: show it.
    Size,
    /// A tool's gesture moved, and asks for a frame.
    Frame,
    /// Nothing new to show yet.
    Nothing,
}

impl Studio {
    fn new(io: Option<AppIo>) -> Studio {
        Studio {
            piece: Piece::new(),
            tool: Tool::Move,
            settings: Tool::ALL.map(Tool::defaults),
            budgets: Budgets::full(),
            io,
            draw: Draw::new(),
            stroke: None,
            importing: false,
            asking_where: false,
            confirm_new: false,
            frame_due: false,
            status: String::new(),
            camera: Camera::new(piece::WIDTH, piece::HEIGHT),
            hand: Hand::default(),
            shift: ShiftKey::default(),
            pan: None,
            resize: None,
        }
    }

    /// A press in the view at the screen point (`x`, `y`). With a navigation
    /// key held (`control`: Ctrl/Cmd was down at the press, in case its
    /// key-down went to another window) it starts a pan, which no tool sees
    /// and which spends nothing. With Shift held (Promise's own, `shift`)
    /// and a brush in hand it starts a resize, which spends nothing either. Otherwise it's
    /// the tool's, in canvas pixels.
    fn pointer_down(&mut self, x: f32, y: f32, control: bool) {
        if self.hand.armed() || control {
            self.pan = Some(((x, y), self.camera.origin()));
            return;
        }
        if self.shift.held() && self.tool.is_brush() {
            self.resize = Some(Resize { at: (x, y), from: self.settings().size });
            return;
        }
        let (x, y) = self.camera.to_canvas(x, y);
        self.press(x, y);
    }

    fn pointer_moved(&mut self, x: f32, y: f32) -> Moved {
        if let Some((at, origin)) = self.pan {
            self.camera.pan(origin, x - at.0, y - at.1);
            return Moved::Camera;
        }
        if let Some(resize) = &self.resize {
            // 1 px dragged is 1 size unit, right grows.
            let size = (resize.from + x - resize.at.0).round().clamp(tools::MIN_SIZE, tools::MAX_SIZE);
            self.settings[self.tool as usize].size = size;
            return Moved::Size;
        }
        let (x, y) = self.camera.to_canvas(x, y);
        if self.moved(x, y) { Moved::Frame } else { Moved::Nothing }
    }

    fn pointer_up(&mut self) {
        if self.pan.take().is_none() && self.resize.take().is_none() {
            self.release();
        }
    }

    fn settings(&self) -> Settings {
        self.settings[self.tool as usize]
    }

    /// Takes `tool` in hand, unless a gesture is under way or it's spent.
    fn choose_tool(&mut self, tool: Tool) -> bool {
        if self.stroke.is_some() || self.resize.is_some() || !self.budgets.can_use(tool) {
            return false;
        }
        self.tool = tool;
        self.status = String::new();
        true
    }

    /// What the key dispatcher needs to know of the studio.
    fn context(&self, sheet: bool, settings: bool) -> Context {
        Context { sheet, settings, brush: self.tool.is_brush(), pressing: self.abandonable() }
    }

    /// Does what a key asks, as far as the studio can, and says what's left
    /// for the window. No key spends a use: the ones that reach a tool only
    /// choose it, size it or back out of it.
    fn key(&mut self, action: Action) -> Then {
        match action {
            Action::Swallow => Then::Nothing,
            Action::OpenSheet => Then::Sheet(true),
            Action::CloseSheet => Then::Sheet(false),
            Action::CloseSettings => Then::CloseSettings,
            Action::BackOut => {
                self.back_out();
                Then::Show
            }
            Action::Size(step) => {
                let settings = &mut self.settings[self.tool as usize];
                settings.size = (settings.size + step).clamp(tools::MIN_SIZE, tools::MAX_SIZE);
                Then::Show
            }
            Action::Tool(tool) => {
                if self.choose_tool(tool) {
                    Then::Show
                } else {
                    Then::Nothing
                }
            }
            Action::Import => Then::Import,
            Action::Fit => {
                self.camera.fit();
                Then::Show
            }
            // A warp being dragged has its preview standing in the layer,
            // and a save reads the layer: it waits for the release.
            Action::Save | Action::SaveAs if self.previewing() => Then::Nothing,
            Action::Save => Then::Save(false),
            Action::SaveAs => Then::Save(true),
            Action::Hand(key) => {
                self.hand.key(key, true);
                Then::Show
            }
        }
    }

    /// A press is under way and hasn't marked anything yet: a pan, a brush
    /// resize, a move or a layer resize (both free, and nothing's resampled
    /// before the release), or a warp that hasn't bent. A brush marks at its
    /// press, so its stroke never is.
    fn abandonable(&self) -> bool {
        self.pan.is_some()
            || self.resize.is_some()
            || matches!(self.stroke, Some(Stroke::Move { .. } | Stroke::Scale { .. } | Stroke::Warp { bent: false, .. }))
    }

    /// A warp or a layer resize is being dragged, so the current layer may
    /// hold its preview, not its pixels, until the release.
    fn previewing(&self) -> bool {
        matches!(self.stroke, Some(Stroke::Warp { bent: true, .. } | Stroke::Scale { .. }))
    }

    /// Esc during a press that hasn't marked: it's abandoned, and what it
    /// moved goes back where the press found it (the view, the size, the
    /// layer). The rest of the drag reaches nothing, and its release spends
    /// nothing.
    fn back_out(&mut self) {
        if !self.abandonable() {
            return;
        }
        if let Some((_, origin)) = self.pan.take() {
            self.camera.pan(origin, 0.0, 0.0);
        }
        if let Some(resize) = self.resize.take() {
            self.settings[self.tool as usize].size = resize.from;
        }
        match self.stroke.take() {
            Some(Stroke::Move { start, .. }) => {
                let old = self.piece.layer_rect();
                if let Some(layer) = self.piece.layer_mut() {
                    (layer.props.x, layer.props.y) = start;
                }
                self.piece.touch(old.union(self.piece.layer_rect()));
            }
            // A node taken but not moved: the lattice stays as it was.
            Some(Stroke::Warp { bend, .. }) => self.piece.keep_bend(bend),
            // The layer as the press found it, byte for byte, and its warp.
            Some(Stroke::Scale { start, source, bend, .. }) => self.unscale(start, source, bend),
            _ => {}
        }
        self.piece.drop_below();
    }

    /// Puts the current layer back as a resize's press found it: `source`
    /// at `start`, with its kept warp.
    fn unscale(&mut self, start: Rect, source: RgbaImage, bend: Option<Bend>) {
        let old = self.piece.layer_rect();
        if let Some(layer) = self.piece.layer_mut() {
            layer.set_pixels(source);
            (layer.props.x, layer.props.y) = (start.x0, start.y0);
        }
        self.piece.repixeled();
        if let Some(bend) = bend {
            self.piece.keep_bend(bend);
        }
        self.piece.touch(old.union(start));
    }

    /// The current tool's settings for a stroke that starts now, with the
    /// size in canvas pixels: the one place the zoom is divided out, so a
    /// stroke's footprint on screen is the ring at its press, at any zoom.
    /// The stroke keeps them to its release.
    fn stroke_settings(&self) -> Settings {
        let settings = self.settings();
        Settings { size: settings.size / self.camera.zoom(), ..settings }
    }

    fn press(&mut self, x: f32, y: f32) {
        self.confirm_new = false;
        if self.piece.layer().is_none() {
            self.status = "Import a picture first.".to_owned();
            return;
        }
        if !self.budgets.can_use(self.tool) {
            self.status = format!("{} is spent.", self.tool.name());
            return;
        }
        // Smudge and Blur reach the whole canvas: the layer grows to cover
        // it for the stroke, and is trimmed at the release.
        if self.tool.reaches_the_canvas() {
            self.piece.grow_to_canvas();
        }
        // A brush changes the layer's pixels: its kept warp ends, even if
        // this stroke happens to change none.
        if self.tool.is_brush() {
            self.piece.unbend();
        }
        let Some(layer) = self.piece.layer() else { return };
        let at = (layer.props.x, layer.props.y);
        let settings = self.stroke_settings();
        self.stroke = match self.tool {
            Tool::Move => self.grip(x, y).or(Some(Stroke::Move { from: (x, y), start: at })),
            Tool::Blur => Some(Stroke::Reveal(Reveal::begin(layer.pixels(), Effect::Blur(settings.radius), settings))),
            Tool::Noise => {
                Some(Stroke::Reveal(Reveal::begin(layer.pixels(), Effect::Noise(fastrand::u64(..)), settings)))
            }
            Tool::Erase => Some(Stroke::Reveal(Reveal::begin(layer.pixels(), Effect::Erase, settings))),
            Tool::Smudge => Some(Stroke::Smudge(Smudge::begin(settings, fastrand::u64(..)))),
            Tool::Warp => self.grab(x, y),
        };
        // Every tool changes only the current layer, so the ones under it
        // stay flat for the whole gesture.
        if self.stroke.is_some() {
            self.piece.hold_below();
        }
        if self.tool.is_brush() {
            self.drag(x, y);
        }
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
            None => Bend::new(self.piece.layer()?.pixels().clone()),
        };
        let scale = zoom.min(1.0);
        let small = warp::shrink(&bend.source, scale);
        Some(Stroke::Warp { node, bend, at, scale, small, bent: false, stale: false })
    }

    /// A Move press at (`x`, `y`) on the canvas: the handle of the current
    /// layer it takes, within 14 screen px, as a resize. Anywhere else it's
    /// a move.
    fn grip(&mut self, x: f32, y: f32) -> Option<Stroke> {
        let start = self.grips()?;
        let zoom = self.camera.zoom();
        let handle = Handle::at(start, x, y, HANDLE_REACH / zoom)?;
        let source = self.piece.layer()?.pixels().clone();
        let bend = self.piece.take_bend();
        let scale = zoom.min(1.0);
        let small = warp::shrink(&source, scale);
        Some(Stroke::Scale { handle, from: (x, y), start, source, bend, scale, small, to: start, stale: false })
    }

    /// The current layer's bounds, where its handles are, while Move is the
    /// tool: no other tool shows them or takes a press on them.
    fn grips(&self) -> Option<Rect> {
        let rect = self.piece.layer_rect();
        (self.tool == Tool::Move && self.piece.layer().is_some() && !rect.is_empty()).then_some(rect)
    }

    fn drag(&mut self, x: f32, y: f32) {
        // Shift as it is now, for a corner's aspect: it can change mid-drag.
        let keep = self.shift.held();
        let Some(stroke) = &mut self.stroke else { return };
        let Some(layer) = self.piece.layer_mut() else { return };
        let (lx, ly) = (x - layer.props.x as f32, y - layer.props.y as f32);
        match stroke {
            Stroke::Reveal(reveal) => {
                let changed = reveal.to(layer.pixels_mut(), lx, ly);
                self.piece.touch_layer(changed);
            }
            Stroke::Smudge(smudge) => {
                let changed = smudge.to(layer.pixels_mut(), lx, ly);
                self.piece.touch_layer(changed);
            }
            Stroke::Move { from, start } => {
                let to = (start.0 + (x - from.0).round() as i32, start.1 + (y - from.1).round() as i32);
                if to != (layer.props.x, layer.props.y) {
                    let old = self.piece.layer_rect();
                    if let Some(layer) = self.piece.layer_mut() {
                        (layer.props.x, layer.props.y) = to;
                    }
                    let new = self.piece.layer_rect();
                    self.piece.touch(old.union(new));
                    self.piece.unsaved = true;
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
        }
    }

    /// Shows the warp being dragged, if its lattice has moved: the layer bent
    /// at the drag's display scale (`core/app-feel.md` §3.2, preview cheap,
    /// commit once), stretched back to full size to stand in the layer so it
    /// flattens with the rest, and shown as it is past the canvas's edge.
    /// It has the full warp's mesh and bounds, so the release changes only
    /// its sharpness. Only the part in the view is drawn.
    fn preview_warp(&mut self) {
        let Some(Stroke::Warp { bend, at, scale, small, stale, .. }) = &mut self.stroke else { return };
        if !std::mem::take(stale) {
            return;
        }
        let seen = self.camera.seen().map(|[x0, y0, x1, y1]| {
            let (ax, ay) = (at.0 as f32, at.1 as f32);
            [x0 - ax, y0 - ay, x1 - ax, y1 - ay]
        });
        let (shown, (width, height), dx, dy) = warp::preview(small.as_ref().unwrap_or(&bend.source), &bend.lattice, *scale, seen);
        let old = self.piece.layer_rect();
        let Some(layer) = self.piece.layer_mut() else { return };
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
        let Some(Stroke::Scale { source, small, scale, to, stale, .. }) = &mut self.stroke else { return };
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
        let old = self.piece.layer_rect();
        let Some(layer) = self.piece.layer_mut() else { return };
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

    /// A layer resize ends: the layer as it was at the press, resampled once
    /// at full resolution to the rectangle under the hand. It spends
    /// nothing, and its kept warp ends: the resampled layer is just pixels.
    /// A drag that ends where it started leaves the layer as it was.
    fn commit_scale(&mut self, start: Rect, source: RgbaImage, bend: Option<Bend>, to: Rect) {
        if to == start {
            return self.unscale(start, source, bend);
        }
        let pixels = scale::resample(&source, (to.x1 - to.x0) as u32, (to.y1 - to.y0) as u32, None);
        let old = self.piece.layer_rect();
        if let Some(layer) = self.piece.layer_mut() {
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
    fn view_moved(&mut self) -> bool {
        match &mut self.stroke {
            Some(Stroke::Warp { stale, bent: true, .. }) => *stale = true,
            Some(Stroke::Scale { stale, .. }) => *stale = true,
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
        let old = self.piece.layer_rect();
        if let Some(layer) = self.piece.layer_mut() {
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
    fn moved(&mut self, x: f32, y: f32) -> bool {
        self.drag(x, y);
        !std::mem::replace(&mut self.frame_due, true)
    }

    /// The frame `moved` asked for: everything changed since the last one,
    /// flattened once.
    fn frame(&mut self) -> Option<slint::Image> {
        self.frame_due = false;
        self.preview_warp();
        self.preview_scale();
        self.piece.redraw()
    }

    /// Ends the gesture. A stroke that marked pixels spends one of its tool's.
    fn release(&mut self) {
        self.piece.drop_below();
        // A layer grown for the stroke goes back to what it covers.
        self.piece.trim();
        let Some(stroke) = self.stroke.take() else { return };
        let spent = match stroke {
            Stroke::Reveal(_) | Stroke::Smudge(_) => true,
            Stroke::Warp { bent, bend, at, .. } => {
                if bent {
                    self.commit_warp(bend, at);
                } else {
                    self.piece.keep_bend(bend);
                }
                bent
            }
            Stroke::Scale { start, source, bend, to, .. } => {
                self.commit_scale(start, source, bend, to);
                false
            }
            Stroke::Move { .. } => false,
        };
        if spent {
            self.budgets.spend(self.tool);
            self.piece.unsaved = true;
            self.status = match self.budgets.left(self.tool) {
                Some(0) => format!("{} is spent.", self.tool.name()),
                _ => String::new(),
            };
        }
    }

    /// The lattice to show and where its origin sits on the canvas: the one
    /// being dragged, or, while Warp is the tool and can still be used, the
    /// current layer's kept one, or an unbent one over it.
    fn lattice(&self) -> Option<(Lattice, (i32, i32))> {
        match &self.stroke {
            Some(Stroke::Warp { bend, at, .. }) => Some((bend.lattice.clone(), *at)),
            _ => match self.piece.layer() {
                Some(layer) if self.tool == Tool::Warp && self.budgets.can_use(Tool::Warp) => {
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

    /// The lattice's nodes, in canvas pixels.
    fn nodes(&self) -> Vec<Node> {
        let Some((lattice, at)) = self.lattice() else { return Vec::new() };
        lattice.nodes().iter().map(|&(x, y)| Node { x: x + at.0 as f32, y: y + at.1 as f32 }).collect()
    }

    /// The lattice's lines along the bent surface, as path commands in
    /// canvas pixels; empty when there's no lattice to show.
    fn guides(&self) -> String {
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

    /// Draws a picture from the input folder as `io.json` has it now (read
    /// again if it changed), or from `~/Zyme/Default` if that folder is
    /// missing. What it says goes on the status line: an empty folder, or
    /// the fallback.
    fn draw(&mut self) -> Result<Option<zyme_io::Drawn>, String> {
        let Some(io) = &mut self.io else { return Err("no home folder to draw from".to_owned()) };
        io.refresh();
        let Some(input) = io.input() else { return Err("no input folder".to_owned()) };
        let drawn = self.draw.draw(&input.folder).map_err(|e| format!("can't read {}: {e}", pretty(&input.folder)))?;
        self.status = match (&drawn, &input.missing) {
            (None, None) => format!("Nothing to import: put pictures in {}.", pretty(&input.folder)),
            (None, Some(missing)) => {
                format!("Nothing to import: {} is missing, and {} is empty.", pretty(missing), pretty(&input.folder))
            }
            (Some(_), Some(missing)) => format!("{} is missing: drawing from {}.", pretty(missing), pretty(&input.folder)),
            (Some(_), None) => String::new(),
        };
        Ok(drawn)
    }

    fn new_piece(&mut self) {
        if self.piece.unsaved && !self.confirm_new {
            self.confirm_new = true;
            self.status = "This piece isn't saved. New again to start over.".to_owned();
            return;
        }
        self.piece = Piece::new();
        self.budgets = Budgets::full();
        self.stroke = None;
        self.pan = None;
        self.resize = None;
        self.confirm_new = false;
        self.status = String::new();
        self.camera.fit();
    }
}

/// Puts everything but the canvas on screen.
fn show(app: &App, studio: &Studio) {
    let tools: Vec<ToolButton> = Tool::ALL
        .iter()
        .map(|&tool| {
            let left = studio.budgets.left(tool);
            ToolButton {
                name: tool.name().into(),
                key: tool.key().into(),
                left: left.map_or_else(SharedString::new, |left| left.to_string().into()),
                wear: match (left, tool.budget()) {
                    (Some(left), Some(budget)) if budget > 0 => left as f32 / budget as f32,
                    _ => 1.0,
                },
                spent: left == Some(0),
                active: tool == studio.tool,
            }
        })
        .collect();
    app.set_tools(ModelRc::new(VecModel::from(tools)));
    app.set_tool_name(studio.tool.name().into());
    app.set_brush(studio.tool.is_brush());
    app.set_blur(studio.tool == Tool::Blur);
    let settings = studio.settings();
    app.set_size(settings.size);
    app.set_softness(settings.softness);
    app.set_strength(settings.strength);
    app.set_radius(settings.radius);

    app.set_imports_left(studio.budgets.imports().to_string().into());
    app.set_can_import(studio.budgets.imports() > 0 && !studio.importing);

    let layers = &studio.piece.doc.layers;
    let rows: Vec<LayerRow> = layers
        .iter()
        .enumerate()
        .rev()
        .map(|(index, layer)| LayerRow {
            name: layer.props.name.as_str().into(),
            blend: blend_name(layer.props.blend).into(),
            current: studio.piece.current() == Some(index),
        })
        .collect();
    app.set_layers(ModelRc::new(VecModel::from(rows)));
    app.set_blend(
        studio.piece.layer().and_then(|layer| BLENDS.iter().position(|&b| b == layer.props.blend)).map_or(-1, |i| i as i32),
    );
    show_lattice(app, studio);
    show_grips(app, studio);
    app.set_status(studio.status.as_str().into());
    show_folders(app, studio);
}

/// The settings panel's folders, and where the layers' hint says Import
/// draws from.
fn show_folders(app: &App, studio: &Studio) {
    let Some(io) = &studio.io else {
        app.set_input_folder("no home folder".into());
        app.set_output_folder("no home folder".into());
        return;
    };
    let folders = io.folders();
    let input = io.input();
    app.set_input_folder(folders.input.as_deref().map(pretty).unwrap_or_default().into());
    app.set_input_note(match &input {
        Some(zyme_io::Input { folder, missing: Some(_) }) => format!("Missing: drawing from {}", pretty(folder)).into(),
        _ => SharedString::new(),
    });
    app.set_draws_from(input.map(|input| pretty(&input.folder)).unwrap_or_default().into());
    app.set_output_folder(pretty(&folders.output).into());
    app.set_output_note(if folders.output.is_dir() {
        "Save opens here.".into()
    } else {
        "Missing: Save opens in the home folder.".into()
    });
}

/// A path as shown: the home folder as `~`.
fn pretty(path: &Path) -> String {
    match std::env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(Path::to_owned)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

fn redraw(app: &App, studio: &mut Studio) {
    if let Some(image) = studio.piece.redraw() {
        app.set_canvas(image);
    }
    // A layer moved wholly off the canvas changes nothing on it, but still
    // shows past its edge.
    show_overhang(app, studio);
}

/// The layers that hang off the canvas, shown past its edge under the matte.
fn show_overhang(app: &App, studio: &mut Studio) {
    let overhang: Vec<Loose> = studio
        .piece
        .overhang()
        .into_iter()
        .map(|o| Loose {
            image: o.image,
            x: o.at.x0 as f32,
            y: o.at.y0 as f32,
            width: (o.at.x1 - o.at.x0) as f32,
            height: (o.at.y1 - o.at.y0) as f32,
            opacity: o.opacity,
        })
        .collect();
    app.set_overhang(ModelRc::new(VecModel::from(overhang)));
}

/// The warp lattice: its nodes and its lines along the surface.
fn show_lattice(app: &App, studio: &Studio) {
    app.set_nodes(ModelRc::new(VecModel::from(studio.nodes())));
    app.set_guides(studio.guides().into());
}

/// The current layer's bounds and handles, while Move is the tool, and the
/// handle being dragged (its index in `Handle::ALL`), or -1.
fn show_grips(app: &App, studio: &Studio) {
    let grips = studio.grips();
    app.set_grips(grips.is_some());
    let rect = grips.unwrap_or(Rect::sized(0, 0, 0, 0));
    app.set_bounds(Bounds { x0: rect.x0 as f32, y0: rect.y0 as f32, x1: rect.x1 as f32, y1: rect.y1 as f32 });
    let dragged = match &studio.stroke {
        Some(Stroke::Scale { handle, .. }) => Handle::ALL.iter().position(|h| h == handle),
        _ => None,
    };
    app.set_scaling(dragged.map_or(-1, |i| i as i32));
}

/// Where the camera has the canvas, and whether the hand is out.
fn show_camera(app: &App, studio: &Studio) {
    let (x, y) = studio.camera.origin();
    app.set_zoom(studio.camera.zoom());
    app.set_origin_x(x);
    app.set_origin_y(y);
    app.set_hand(studio.hand.armed());
    app.set_panning(studio.pan.is_some());
}

/// The brush's size, and where a resize holds the ring.
fn show_size(app: &App, studio: &Studio) {
    app.set_size(studio.settings().size);
    let at = studio.resize.as_ref().map(|resize| resize.at);
    app.set_resizing(at.is_some());
    let (x, y) = at.unwrap_or_default();
    app.set_ring_x(x);
    app.set_ring_y(y);
}

/// Draws the frame a move asked for on the next turn of the event loop,
/// after the moves already waiting have been handled. The borrow is taken
/// only then; if a handler holds it, the frame waits another turn.
fn ask_frame(weak: slint::Weak<App>, studio: Rc<RefCell<Studio>>) {
    slint::Timer::single_shot(Duration::ZERO, move || {
        let Some(app) = weak.upgrade() else { return };
        let Ok(mut s) = studio.try_borrow_mut() else { return ask_frame(weak, Rc::clone(&studio)) };
        if let Some(image) = s.frame() {
            app.set_canvas(image);
        }
        show_overhang(&app, &mut s);
        if matches!(s.stroke, Some(Stroke::Warp { .. })) {
            show_lattice(&app, &s);
        }
        // A move or a resize carries the handles with the layer.
        show_grips(&app, &s);
    });
}

fn blend_name(blend: Blend) -> &'static str {
    match blend {
        Blend::Normal => "normal",
        Blend::Multiply => "multiply",
        Blend::Screen => "screen",
        Blend::Darken => "darken",
        Blend::Lighten => "lighten",
    }
}

/// Draws a picture from the input folder blind, reads and scales it on a thread of
/// its own (a `.zyme` piece flattened), and drops it in as the top layer. An
/// import is spent only when the picture lands.
fn import(app: &App, studio: &Rc<RefCell<Studio>>) {
    let drawn = {
        let mut s = studio.borrow_mut();
        if s.importing || s.budgets.imports() == 0 {
            return;
        }
        match s.draw() {
            Ok(Some(drawn)) => {
                s.importing = true;
                drawn
            }
            Ok(None) => {
                show(app, &s);
                return;
            }
            Err(e) => {
                s.status = e;
                show(app, &s);
                return;
            }
        }
    };
    show(app, &studio.borrow());

    let (send, receive) = oneshot::channel();
    let path = drawn.path.clone();
    std::thread::spawn(move || {
        let read = piece::read(&path).map(piece::fit);
        let _ = send.send(read);
    });
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let read = receive.await.unwrap_or_else(|_| Err("the reader stopped".to_owned()));
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        s.importing = false;
        let name = drawn.path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        match read {
            Ok(pixels) if s.budgets.spend_import() => {
                // A fallback note from the draw stays; anything else clears.
                s.piece.place(name, pixels, drawn.derived_from);
                // The first picture of a piece starts it from a fit.
                if s.piece.doc.layers.len() == 1 {
                    s.camera.fit();
                    show_camera(&app, &s);
                }
            }
            Ok(_) => {}
            Err(e) => s.status = format!("Couldn't read {name}: {e}"),
        }
        redraw(&app, &mut s);
        show(&app, &s);
    });
}

/// Save saves in place once the piece has somewhere to go, and asks where
/// the first time, offering `untitled.zyme` in the output folder. Save As (`ask`) always asks,
/// offering where it is now; the piece then belongs to the new place.
fn save(app: &App, studio: &Rc<RefCell<Studio>>, ask: bool) {
    let suggested = {
        let mut s = studio.borrow_mut();
        if s.asking_where {
            return;
        }
        if s.piece.saved_to.is_some() && !ask {
            let result = s.piece.save(None);
            finish_save(app, &mut s, result);
            return;
        }
        s.asking_where = true;
        // A piece not yet saved opens in the output folder.
        if let Some(io) = &mut s.io {
            io.refresh();
        }
        let output = s.io.as_ref().map(AppIo::output);
        s.piece.suggested(output.as_deref())
    };
    let title = if ask { "Save the piece as" } else { "Save the piece" };
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let chosen = zyme_app::save_file(title, &suggested).await;
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        s.asking_where = false;
        let Some(path) = chosen else { return };
        let result = s.piece.save(Some(&path));
        finish_save(&app, &mut s, result);
    });
}

fn finish_save(app: &App, studio: &mut Studio, result: Result<std::path::PathBuf, String>) {
    studio.status = match result {
        Ok(path) => format!("Saved {}", path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())),
        Err(e) => format!("Couldn't save: {e}"),
    };
    show(app, studio);
}

/// Asks for a folder and sets it as the input (`input`) or the output, in
/// `io.json` at once.
fn choose_folder(app: &App, studio: &Rc<RefCell<Studio>>, input: bool) {
    let title = if input { "Promise draws from" } else { "Promise saves to" };
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let chosen = zyme_app::pick_folder(title).await;
        let (Some(app), Some(folder)) = (app.upgrade(), chosen) else { return };
        let mut s = studio.borrow_mut();
        let Some(io) = &mut s.io else { return };
        let set = if input { io.set_input(folder) } else { io.set_output(folder) };
        if let Err(e) = set {
            s.status = format!("Couldn't change the settings: {e}");
        }
        show(&app, &s);
    });
}

fn main() -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    app.set_canvas_width(piece::WIDTH as i32);
    app.set_canvas_height(piece::HEIGHT as i32);
    app.set_mod_name(keys::MOD.into());
    let rows: Vec<KeyRow> = keys::sheet().into_iter().map(|(keys, what)| KeyRow { keys: keys.into(), what: what.into() }).collect();
    app.set_key_rows(ModelRc::new(VecModel::from(rows)));
    // Joining adds Promise's entry at the defaults the first time, and makes
    // its folders.
    let (io, error) = match Config::open() {
        Some(config) => {
            let (io, error) = config.join(SLUG, true);
            (Some(io), error.map(|e| format!("Settings: {e}")))
        }
        None => (None, Some("No home folder: nothing to import.".to_owned())),
    };
    let studio = Rc::new(RefCell::new(Studio::new(io)));
    if let Some(e) = error {
        eprintln!("zyme-promise: {e}");
        studio.borrow_mut().status = e;
    }
    {
        let mut s = studio.borrow_mut();
        redraw(&app, &mut s);
        show(&app, &s);
        show_camera(&app, &s);
    }

    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_tool_chosen(move |index| {
            let (Some(app), Some(tool)) = (weak.upgrade(), Tool::from_index(index)) else { return };
            let mut s = studio.borrow_mut();
            if s.choose_tool(tool) {
                show(&app, &s);
            }
        });
    }
    {
        // Every key-down in the window, through the one dispatcher.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_dispatch(move |mut press| {
            let Some(app) = weak.upgrade() else { return false };
            let then = {
                let mut s = studio.borrow_mut();
                // Shift is winit's, never Slint's (`keys::ShiftKey`).
                press.shift = s.shift.held();
                let Some(action) = keys::dispatch(&press, s.context(app.get_keys_open(), app.get_settings_open()))
                else {
                    return false;
                };
                let then = s.key(action);
                if then == Then::Show {
                    // `0` may have moved the view under a warp being dragged.
                    if s.view_moved() {
                        ask_frame(weak.clone(), Rc::clone(&studio));
                    }
                    redraw(&app, &mut s);
                    show(&app, &s);
                    show_camera(&app, &s);
                    show_size(&app, &s);
                }
                then
            };
            match then {
                Then::Import => import(&app, &studio),
                Then::Save(ask) => save(&app, &studio, ask),
                Then::Sheet(open) => app.set_keys_open(open),
                Then::CloseSettings => app.set_settings_open(false),
                Then::Show | Then::Nothing => {}
            }
            true
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_settings_changed(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            let tool = s.tool as usize;
            let settings = &mut s.settings[tool];
            settings.size = app.get_size();
            settings.softness = app.get_softness();
            settings.strength = app.get_strength();
            settings.radius = app.get_radius();
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_pressed(move |x, y, control| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.pointer_down(x, y, control);
            redraw(&app, &mut s);
            show(&app, &s);
            show_camera(&app, &s);
            show_size(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_moved(move |x, y| {
            let moved = studio.borrow_mut().pointer_moved(x, y);
            match moved {
                Moved::Camera => {
                    if let Some(app) = weak.upgrade() {
                        show_camera(&app, &studio.borrow());
                    }
                }
                Moved::Size => {
                    if let Some(app) = weak.upgrade() {
                        show_size(&app, &studio.borrow());
                    }
                }
                Moved::Frame => ask_frame(weak.clone(), Rc::clone(&studio)),
                Moved::Nothing => {}
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.pointer_up();
            redraw(&app, &mut s);
            show(&app, &s);
            show_camera(&app, &s);
            show_size(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_zoomed(move |x, y, delta| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.camera.wheel((x, y), delta);
            if s.view_moved() {
                ask_frame(weak.clone(), Rc::clone(&studio));
            }
            show_camera(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_fit(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.camera.fit();
            if s.view_moved() {
                ask_frame(weak.clone(), Rc::clone(&studio));
            }
            show_camera(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_view_resized(move |width, height| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.camera.set_view(width, height) {
                if s.view_moved() {
                    ask_frame(weak.clone(), Rc::clone(&studio));
                }
                show_camera(&app, &s);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_nav_key(move |space, down| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.hand.key(if space { NavKey::Space } else { NavKey::Control }, down);
            show_camera(&app, &s);
        });
    }
    {
        // Shift from winit's modifier state, which sees every release that
        // Slint's key events miss (`keys::ShiftKey`).
        let studio = Rc::clone(&studio);
        app.window().on_winit_window_event(move |_, event| {
            if let WindowEvent::ModifiersChanged(modifiers) = event {
                studio.borrow_mut().shift.set(modifiers.state().shift_key());
            }
            EventResult::Propagate
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_keys_lost(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.hand.drop_keys();
            s.shift.lost();
            show_camera(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_layer_chosen(move |row| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.stroke.is_some() {
                return;
            }
            // Rows are top first; layers bottom first.
            let count = s.piece.doc.layers.len();
            if let Some(index) = usize::try_from(row).ok().filter(|&row| row < count).map(|row| count - 1 - row) {
                s.piece.choose(index);
            }
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_blend_chosen(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Some(&blend) = usize::try_from(index).ok().and_then(|i| BLENDS.get(i)) else { return };
            let mut s = studio.borrow_mut();
            s.piece.set_blend(blend);
            redraw(&app, &mut s);
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_import(move || {
            if let Some(app) = weak.upgrade() {
                import(&app, &studio);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_save(move || {
            if let Some(app) = weak.upgrade() {
                save(&app, &studio, false);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_save_as(move || {
            if let Some(app) = weak.upgrade() {
                save(&app, &studio, true);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_new_piece(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.new_piece();
            redraw(&app, &mut s);
            show(&app, &s);
            show_camera(&app, &s);
        });
    }

    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_choose_input(move || {
            if let Some(app) = weak.upgrade() {
                choose_folder(&app, &studio, true);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_choose_output(move || {
            if let Some(app) = weak.upgrade() {
                choose_folder(&app, &studio, false);
            }
        });
    }

    // A change made elsewhere (Files' menus or following a rename, another
    // Promise) shows within a second. One stat a second when nothing changed.
    let tick = slint::Timer::default();
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        tick.start(slint::TimerMode::Repeated, TICK, move || {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut s) = studio.try_borrow_mut() else { return };
            if s.io.as_mut().is_some_and(AppIo::refresh) || app.get_settings_open() {
                // Open, the panel also shows a folder that went missing or came back.
                show_folders(&app, &s);
            }
        });
    }

    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rect::Rect;

    fn studio_with_a_layer() -> Studio {
        let mut studio = Studio::new(None);
        studio.piece.place("test".to_owned(), RgbaImage::from_pixel(200, 200, image::Rgba([90, 90, 90, 255])), "test.png".to_owned());
        studio
    }

    fn stroke(studio: &mut Studio, from: (f32, f32), to: (f32, f32)) {
        studio.press(from.0, from.1);
        studio.drag((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        studio.drag(to.0, to.1);
        studio.release();
    }

    fn scratch(name: &str) -> (Config, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("zyme-promise-io-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        (Config::at(dir.join("config/io.json"), dir.join("Zyme")), dir)
    }

    #[test]
    fn draws_from_the_input_folder_as_set_and_falls_back_when_it_is_gone() {
        let (config, dir) = scratch("draw");
        let (io, error) = config.join(SLUG, true);
        assert!(error.is_none());
        let mut studio = Studio::new(Some(io));
        assert_eq!(studio.draw(), Ok(None));
        assert!(studio.status.starts_with("Nothing to import"));

        let mine = dir.join("mine");
        std::fs::create_dir_all(&mine).expect("mine");
        RgbaImage::new(2, 2).save(mine.join("a.png")).expect("png");
        // Set elsewhere: seen on the next draw.
        config.join(SLUG, true).0.set_input(mine.clone()).expect("set");
        assert_eq!(studio.draw().expect("draw").map(|d| d.path), Some(mine.join("a.png")));
        assert_eq!(studio.status, "");

        // Gone: the fallback is drawn from, and said.
        std::fs::remove_dir_all(&mine).expect("remove");
        RgbaImage::new(2, 2).save(dir.join("Zyme/Default/b.png")).expect("png");
        assert_eq!(studio.draw().expect("draw").map(|d| d.path), Some(dir.join("Zyme/Default/b.png")));
        assert!(studio.status.contains("is missing: drawing from"), "{}", studio.status);
        assert_eq!(config.read().expect("read")[SLUG].input, Some(mine), "the setting stays");
    }

    #[test]
    fn a_piece_in_the_input_folder_lands_as_one_flat_layer() {
        let (config, dir) = scratch("piece");
        let (io, _) = config.join(SLUG, true);
        let mut doc = zyme_format::Document::new(40, 50);
        doc.layers.push(zyme_format::Layer::new("red", RgbaImage::from_pixel(40, 50, image::Rgba([255, 0, 0, 255]))));
        doc.layers.push(zyme_format::Layer::new("blue", RgbaImage::from_pixel(10, 10, image::Rgba([0, 0, 255, 255]))));
        let path = dir.join("Zyme/Default/old.zyme");
        zyme_format::save_as(&path, &mut doc).expect("save");

        let mut studio = Studio::new(Some(io));
        let drawn = studio.draw().expect("draw").expect("the piece");
        assert_eq!(drawn.path, path);
        let pixels = piece::read(&drawn.path).expect("flattened");
        assert_eq!(pixels.dimensions(), (40, 50));
        assert_eq!(pixels.get_pixel(0, 0), &image::Rgba([0, 0, 255, 255]));
        assert_eq!(pixels.get_pixel(20, 20), &image::Rgba([255, 0, 0, 255]));
        studio.piece.place("old".to_owned(), piece::fit(pixels), drawn.derived_from);
        assert_eq!(studio.piece.doc.layers.len(), 1);
        assert_eq!(studio.piece.doc.layers[0].props.derived_from.as_deref(), Some(path.to_str().expect("utf-8")));
    }

    #[test]
    fn save_opens_in_the_output_folder() {
        let (config, dir) = scratch("save");
        let (mut io, _) = config.join(SLUG, true);
        assert_eq!(Piece::new().suggested(Some(&io.output())), dir.join("Zyme/promise_output/untitled.zyme"));
        io.set_output(dir.join("gone")).expect("set");
        assert_eq!(Some(io.output()), std::env::home_dir());
    }

    #[test]
    fn a_stroke_spends_one_and_a_spent_tool_does_nothing() {
        let mut studio = studio_with_a_layer();
        studio.tool = Tool::Erase;
        let budget = Tool::Erase.budget().unwrap_or_default();
        for _ in 0..budget {
            stroke(&mut studio, (800.0, 1000.0), (820.0, 1000.0));
        }
        assert_eq!(studio.budgets.left(Tool::Erase), Some(0));
        studio.press(800.0, 1000.0);
        assert!(studio.stroke.is_none());
    }

    #[test]
    fn several_moves_between_frames_flatten_once() {
        for tool in [Tool::Move, Tool::Erase, Tool::Warp] {
            let mut studio = studio_with_a_layer();
            studio.tool = tool;
            // Warp grabs its corner node; Move and Erase work from there too.
            let (x, y) = studio.piece.layer().map_or((0.0, 0.0), |layer| (layer.props.x as f32, layer.props.y as f32));
            studio.press(x, y);
            assert!(studio.stroke.is_some(), "{}", tool.name());
            studio.frame();
            let asked = (1..=5).filter(|&i| studio.moved(x + 10.0 * i as f32, y)).count();
            assert_eq!(asked, 1, "{}: one frame asked for", tool.name());
            assert!(studio.frame().is_some(), "{}: the frame draws", tool.name());
            assert!(studio.frame().is_none(), "{}: and nothing is left over", tool.name());
            assert!(studio.moved(x + 60.0, y), "{}: the next move asks again", tool.name());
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
        let mut studio = Studio::new(None);
        let mut rng = fastrand::Rng::with_seed(53);
        for (i, blend) in BLENDS.into_iter().enumerate() {
            let pixels = RgbaImage::from_fn(240, 200, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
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

    /// While a gesture holds the layers below flat, every frame is the same,
    /// byte for byte, as flattening the whole stack, on the bottom, a middle
    /// and the top layer and for every tool; and the hold ends with the
    /// gesture, or when the stack changes during it.
    #[test]
    fn frames_from_the_layers_below_are_the_whole_flatten() {
        for current in [0, 2, BLENDS.len() - 1] {
            for tool in Tool::ALL {
                let mut studio = studio_with_a_stack();
                studio.piece.choose(current);
                studio.tool = tool;
                // Warp grabs its corner node; the others work from there too.
                let (x, y) = studio.piece.layer().map_or((0.0, 0.0), |layer| (layer.props.x as f32, layer.props.y as f32));
                studio.press(x, y);
                assert!(studio.piece.holds_below(), "{} on {current}", tool.name());
                let mut drawn = 0;
                for i in 1..=4 {
                    studio.moved(x + 15.0 * i as f32, y + 9.0 * i as f32);
                    // A brush stamps only every so far, so a frame may find nothing.
                    drawn += usize::from(studio.frame().is_some());
                    let whole = zyme_format::flatten(&studio.piece.doc);
                    assert!(*studio.piece.flat() == whole, "{} on {current}: frame {i} is the whole flatten", tool.name());
                }
                assert!(drawn > 0, "{} on {current}: the gesture drew", tool.name());
                studio.release();
                assert!(!studio.piece.holds_below(), "{} on {current}: released", tool.name());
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
        studio.piece.place("new".to_owned(), RgbaImage::from_pixel(50, 50, image::Rgba([1, 2, 3, 200])), "n.png".to_owned());
        assert!(!studio.piece.holds_below(), "an import lands");
        studio.release();
        studio.press(800.0, 1000.0);
        studio.piece.choose(0);
        assert!(!studio.piece.holds_below(), "another layer is chosen");
    }

    /// `tool` in hand at `size` canvas pixels, whatever the zoom.
    fn brush(studio: &mut Studio, tool: Tool, size: f32) {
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
        brush(&mut studio, Tool::Smudge, 40.0);
        drag_stroke(&mut studio, (860.0, 1000.0), (980.0, 1000.0), 30);
        let past = (901..1000).filter(|&x| alpha_at(&studio, x, 1000) > 0).count();
        assert!(past > 20, "{past} pixels carried past the edge");
        // The stroke stayed within the layer's rows and right of its left
        // edge, so only the right edge moves, to about where it ended.
        let now = studio.piece.layer_rect();
        assert_eq!((now.x0, now.y0, now.y1), (at.x0, at.y0, at.y1), "trimmed: {now:?}");
        assert!(now.x1 > 960 && now.x1 <= 1002, "trimmed to the stroke: {now:?}");
        assert_eq!(studio.budgets.left(Tool::Smudge), Tool::Smudge.budget().map(|b| b - 1), "one stroke, one use");
    }

    /// Blur spreads an opaque layer's edge out into the margin around it.
    #[test]
    fn a_blur_spreads_the_edge_out() {
        let mut studio = studio_with_a_layer();
        brush(&mut studio, Tool::Blur, 60.0);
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
        for tool in Tool::ALL.into_iter().filter(|tool| tool.is_brush()) {
            for hanging in [false, true] {
                let mut studio = studio_with_a_layer();
                if hanging && let Some(layer) = studio.piece.layer_mut() {
                    (layer.props.x, layer.props.y) = (-120, 1900);
                }
                let at = studio.piece.layer_rect();
                let (cx, cy) = ((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0);
                brush(&mut studio, tool, 20.0);
                drag_stroke(&mut studio, (cx - 30.0, cy), (cx + 30.0, cy + 20.0), 12);
                let name = tool.name();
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
            for tool in [Tool::Smudge, Tool::Blur] {
                let mut studio = studio_with_a_stack();
                studio.piece.choose(current);
                if let Some(layer) = studio.piece.layer_mut() {
                    layer.props.x = -60;
                }
                studio.piece.touch(Rect::sized(0, 0, piece::WIDTH, piece::HEIGHT));
                studio.piece.redraw();
                brush(&mut studio, tool, 50.0);
                let at = studio.piece.layer_rect();
                let y = (at.y0 + at.y1) as f32 / 2.0;
                studio.press(at.x1 as f32 - 40.0, y);
                for i in 1..=6 {
                    studio.moved(at.x1 as f32 - 40.0 + 25.0 * i as f32, y);
                    studio.frame();
                    assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "{} frame {i}", tool.name());
                }
                studio.release();
                studio.piece.redraw();
                assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "{} released", tool.name());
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
    /// release: `cargo test --release -p zyme-promise -- --ignored --nocapture grow_timing`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn grow_timing() {
        let runs = 10;
        let ms = |start: std::time::Instant| start.elapsed().as_secs_f64() * 1000.0 / f64::from(runs);
        for (width, height) in [(piece::WIDTH, piece::HEIGHT), (1040, 832)] {
            for tool in [Tool::Blur, Tool::Smudge] {
                let (mut press, mut release) = (0.0, 0.0);
                for _ in 0..runs {
                    let mut studio = Studio::new(None);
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
                eprintln!("{} on {width} × {height}: press {press:.1} ms, release {release:.1} ms", tool.name());
            }
        }
        let canvas = RgbaImage::from_pixel(piece::WIDTH, piece::HEIGHT, image::Rgba([90, 120, 60, 255]));
        let start = std::time::Instant::now();
        for _ in 0..runs {
            drop(reveal::blur(&canvas, 20.0));
        }
        eprintln!("blur alone on the canvas: {:.1} ms", ms(start));
    }

    /// With the hand armed, by Space, by Ctrl/Cmd or by Ctrl/Cmd held at the
    /// press, a press and a drag pan the view: no tool sees them, nothing is
    /// marked or moved, nothing is spent. Released, the next press is the tool's.
    #[test]
    fn a_pan_never_spends_a_use() {
        for tool in Tool::ALL {
            for how in [Some(NavKey::Space), Some(NavKey::Control), None] {
                let mut studio = studio_with_a_layer();
                studio.camera.set_view(900.0, 800.0);
                studio.tool = tool;
                studio.piece.redraw();
                let (before, at, left) = (studio.piece.flat().clone(), studio.piece.layer_rect(), studio.budgets.left(tool));
                // The layer's corner, where Warp has a node and every tool works.
                let (x, y) = studio.camera.origin();
                let corner = (x + at.x0 as f32 * studio.camera.zoom(), y + at.y0 as f32 * studio.camera.zoom());
                if let Some(key) = how {
                    studio.hand.key(key, true);
                }
                studio.pointer_down(corner.0, corner.1, how.is_none());
                assert!(studio.stroke.is_none(), "{}: no tool took the press", tool.name());
                for i in 1..=4 {
                    assert_eq!(studio.pointer_moved(corner.0 + 20.0 * i as f32, corner.1 + 9.0 * i as f32), Moved::Camera);
                }
                studio.pointer_up();
                studio.frame();
                assert!(close(studio.camera.origin(), (x + 80.0, y + 36.0)), "{}: the view moved", tool.name());
                assert_eq!(studio.budgets.left(tool), left, "{}: nothing spent", tool.name());
                assert_eq!(studio.piece.layer_rect(), at, "{}: the layer stayed", tool.name());
                assert!(*studio.piece.flat() == before, "{}: nothing marked", tool.name());

                // Disarmed, the same press is the tool's again, in canvas pixels.
                studio.hand.drop_keys();
                let (x, y) = studio.camera.origin();
                let corner = (x + at.x0 as f32 * studio.camera.zoom(), y + at.y0 as f32 * studio.camera.zoom());
                studio.pointer_down(corner.0, corner.1, false);
                assert!(studio.stroke.is_some(), "{}: the tool takes it", tool.name());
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
        studio.tool = Tool::Move;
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
        studio.tool = Tool::Erase;
        let tool = Tool::Erase as usize;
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
            studio.tool = Tool::Erase;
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
        for tool in Tool::ALL.into_iter().filter(|tool| tool.is_brush()) {
            let mut studio = studio_with_a_layer();
            studio.camera.set_view(900.0, 800.0);
            studio.tool = tool;
            studio.piece.redraw();
            let (before, left, from) = (studio.piece.flat().clone(), studio.budgets.left(tool), studio.settings().size);
            let (x, y) = studio.camera.to_screen(800.0, 1000.0);
            studio.shift.set(true);
            studio.pointer_down(x, y, false);
            assert!(studio.stroke.is_none(), "{}: not a stroke", tool.name());
            assert_eq!(studio.pointer_moved(x + 30.0, y + 50.0), Moved::Size);
            assert_eq!(studio.settings().size, from + 30.0, "{}: right grows", tool.name());
            studio.pointer_moved(x - 1000.0, y);
            assert_eq!(studio.settings().size, tools::MIN_SIZE, "{}", tool.name());
            studio.pointer_moved(x + 1000.0, y);
            assert_eq!(studio.settings().size, tools::MAX_SIZE, "{}", tool.name());
            studio.pointer_moved(x - 12.4, y);
            studio.pointer_up();
            studio.frame();
            assert_eq!(studio.settings().size, from - 12.0, "{}: whole sizes", tool.name());
            assert!(studio.resize.is_none());
            assert_eq!(studio.budgets.left(tool), left, "{}: nothing spent", tool.name());
            assert!(*studio.piece.flat() == before, "{}: nothing marked", tool.name());
        }
    }

    /// After a Shift + drag resize, once winit reports Shift up (or focus is
    /// lost), a plain press paints.
    #[test]
    fn a_plain_press_after_a_shift_drag_resize_paints() {
        for release in [true, false] {
            let mut studio = studio_with_a_layer();
            studio.camera.set_view(900.0, 800.0);
            studio.tool = Tool::Erase;
            let (x, y) = studio.camera.to_screen(800.0, 1000.0);
            studio.shift.set(true);
            studio.pointer_down(x, y, false);
            studio.pointer_moved(x + 20.0, y);
            studio.pointer_up();
            if release { studio.shift.set(false) } else { studio.shift.lost() }
            let left = studio.budgets.left(Tool::Erase);
            studio.pointer_down(x, y, false);
            assert!(studio.resize.is_none(), "{release:?}: not a resize");
            assert!(studio.stroke.is_some(), "{release:?}: a stroke");
            studio.pointer_up();
            assert_eq!(studio.budgets.left(Tool::Erase), left.map(|left| left - 1), "{release:?}");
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
        assert_eq!(studio.key(Action::BackOut), Then::Show);
        assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x, "the layer goes back");
        assert!(studio.stroke.is_none() && !studio.piece.holds_below());
        studio.drag(900.0, 1000.0);
        studio.release();
        assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x, "the rest of the drag reaches nothing");

        studio.tool = Tool::Warp;
        let (wx, wy) = studio.piece.layer().map(|layer| (layer.props.x as f32, layer.props.y as f32)).unwrap_or_default();
        studio.press(wx, wy);
        assert!(studio.abandonable(), "a node taken but not dragged");
        studio.key(Action::BackOut);
        studio.release();
        assert_eq!(studio.budgets.left(Tool::Warp), Tool::Warp.budget());
        studio.press(wx, wy);
        studio.drag(wx - 30.0, wy);
        assert!(!studio.abandonable(), "a bent warp has marked");
        studio.release();

        let origin = studio.camera.origin();
        studio.hand.key(NavKey::Space, true);
        studio.pointer_down(300.0, 300.0, false);
        studio.pointer_moved(380.0, 340.0);
        studio.key(Action::BackOut);
        assert!(close(studio.camera.origin(), origin), "the view goes back");
        studio.pointer_moved(420.0, 340.0);
        assert!(close(studio.camera.origin(), origin));
        studio.pointer_up();
        studio.hand.drop_keys();

        studio.tool = Tool::Erase;
        let size = studio.settings().size;
        studio.shift.set(true);
        studio.pointer_down(300.0, 300.0, false);
        studio.pointer_moved(340.0, 300.0);
        studio.key(Action::BackOut);
        assert_eq!(studio.settings().size, size, "the size goes back");
        studio.pointer_up();
        studio.shift.set(false);

        let left = studio.budgets.left(Tool::Erase);
        studio.press(800.0, 1000.0);
        assert!(!studio.abandonable(), "a brush marks at its press");
        studio.key(Action::BackOut);
        assert!(studio.stroke.is_some());
        studio.release();
        assert_eq!(studio.budgets.left(Tool::Erase), left.map(|left| left - 1));
    }

    /// No key spends a use by itself: every key the dispatcher takes, with
    /// every tool in hand, mid-press or not, leaves every budget and the
    /// pixels as they were.
    #[test]
    fn no_key_spends_a_use() {
        let texts = ["v", "b", "n", "e", "s", "w", "i", "0", "?", "[", "]", "{", "}", " ", "\u{1b}", "\u{11}"];
        for tool in Tool::ALL {
            for pressing in [false, true] {
                let mut studio = studio_with_a_layer();
                studio.camera.set_view(900.0, 800.0);
                studio.tool = tool;
                if pressing {
                    let (x, y) = studio.piece.layer().map_or((0.0, 0.0), |layer| (layer.props.x as f32, layer.props.y as f32));
                    studio.press(x, y);
                }
                let left = Tool::ALL.map(|tool| studio.budgets.left(tool));
                let imports = studio.budgets.imports();
                studio.piece.redraw();
                let before = studio.piece.flat().clone();
                for text in texts {
                    for (shift, command) in [(false, false), (true, false), (false, true), (true, true)] {
                        let press = KeyPress { text: text.into(), shift, command, ..KeyPress::default() };
                        let context = studio.context(false, false);
                        if let Some(action) = keys::dispatch(&press, context) {
                            studio.key(action);
                        }
                    }
                }
                studio.hand.drop_keys();
                studio.piece.redraw();
                assert_eq!(Tool::ALL.map(|tool| studio.budgets.left(tool)), left, "{}", tool.name());
                assert_eq!(studio.budgets.imports(), imports);
                assert!(*studio.piece.flat() == before, "{}: nothing marked", tool.name());
            }
        }
    }

    #[test]
    fn moving_is_free() {
        let mut studio = studio_with_a_layer();
        let x = studio.piece.layer().map(|layer| layer.props.x);
        stroke(&mut studio, (800.0, 1000.0), (850.0, 1000.0));
        assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x.map(|x| x + 50));
        assert_eq!(studio.budgets.left(Tool::Move), None);
    }

    #[test]
    fn a_warp_spends_only_if_it_bends() {
        let mut studio = studio_with_a_layer();
        studio.tool = Tool::Warp;
        let budget = Tool::Warp.budget();
        // Far from every node: nothing happens.
        stroke(&mut studio, (100.0, 100.0), (120.0, 100.0));
        assert_eq!(studio.budgets.left(Tool::Warp), budget);
        // The top-left node of the layer, dragged out.
        let (x, y) = studio.piece.layer().map(|layer| (layer.props.x as f32, layer.props.y as f32)).unwrap_or_default();
        stroke(&mut studio, (x, y), (x - 30.0, y - 30.0));
        assert_eq!(studio.budgets.left(Tool::Warp), budget.map(|b| b - 1));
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
        studio.nodes().get(index).map(|node| (node.x, node.y)).expect("a lattice")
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
        let budget = Tool::Warp.budget();
        drag_node(&mut studio, 0, (-30.0, -20.0));
        assert_eq!(studio.budgets.left(Tool::Warp), budget.map(|b| b - 1));
        // The next press finds the corner node where the drag left it, not on
        // a fresh grid over the bent layer's new bounds.
        assert_eq!(node_at(&studio, 0), (x - 30.0, y - 20.0));
        assert_eq!(node_at(&studio, 3), (x + 300.0, y));
        drag_node(&mut studio, 3, (25.0, 15.0));
        assert_eq!(studio.budgets.left(Tool::Warp), budget.map(|b| b - 2));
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
        for brush in [Tool::Erase, Tool::Noise, Tool::Smudge, Tool::Blur] {
            let (mut studio, _, (x, y)) = studio_with_a_noisy_layer();
            drag_node(&mut studio, 5, (40.0, -30.0));
            assert!(studio.piece.bend().is_some());
            studio.tool = brush;
            stroke(&mut studio, (x + 150.0, y + 120.0), (x + 170.0, y + 130.0));
            studio.tool = Tool::Warp;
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
        studio.tool = Tool::Move;
        let (lx, ly) = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
        stroke(&mut studio, (lx + 100.0, ly + 100.0), (lx + 150.0, ly + 70.0));
        studio.piece.set_blend(Blend::Multiply);
        studio.tool = Tool::Warp;
        assert_eq!(node_at(&studio, 0), (x + 20.0, y - 50.0), "the lattice moved with the layer");
        drag_node(&mut studio, 15, (20.0, 20.0));
        let mut lattice = Lattice::new(300, 240);
        lattice.set(0, -30.0, -20.0);
        lattice.set(15, 320.0, 260.0);
        let (once, dx, dy) = warp::warp(&source, &lattice);
        let layer = studio.piece.layer().expect("a layer");
        assert!(*layer.pixels() == once);
        assert_eq!((layer.props.x, layer.props.y), (x as i32 + 50 + dx, y as i32 - 30 + dy));
        assert_eq!(studio.budgets.left(Tool::Warp), Tool::Warp.budget().map(|b| b - 2));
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
        let left = studio.budgets.left(Tool::Warp);
        let (x, y) = node_at(&studio, 10);
        studio.press(x, y);
        assert!(studio.stroke.is_some());
        studio.key(Action::BackOut);
        studio.moved(x + 50.0, y + 50.0);
        studio.release();
        stroke(&mut studio, (5.0, 5.0), (40.0, 40.0));
        assert_eq!(studio.piece.bend().map(|bend| bend.lattice.clone()), nodes);
        assert_eq!(studio.piece.layer().map(|l| l.pixels().clone()), pixels);
        assert_eq!(studio.budgets.left(Tool::Warp), left);
    }

    /// A studio with Warp in hand and the camera at `zoom`, on the canvas's
    /// middle, where the layers land.
    fn studio_at_zoom(zoom: f32) -> Studio {
        let mut studio = studio_with_a_layer();
        studio.camera.set_view(900.0, 800.0);
        studio.camera.zoom_at((450.0, 400.0), zoom);
        assert_eq!(studio.camera.zoom(), zoom);
        studio.tool = Tool::Warp;
        studio
    }

    /// A node takes a press within 14 screen pixels of it, whatever the zoom.
    #[test]
    fn a_node_is_14_screen_pixels_wide_at_any_zoom() {
        for zoom in [0.25, 1.0, 4.0] {
            let corner = |studio: &Studio| studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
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
            assert_eq!(studio.budgets.left(Tool::Warp), Tool::Warp.budget().map(|b| b - 1));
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
        let opaque = |studio: &Studio| studio.piece.layer().map_or(0, |l| l.pixels().pixels().filter(|p| p[3] > 0).count());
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

    /// The preview stands in the layer while the node is dragged, so a save
    /// then would keep it: Save waits for the release.
    #[test]
    fn save_waits_for_a_warp_to_land() {
        let mut studio = studio_at_zoom(0.4);
        let (x, y) = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
        studio.press(x, y);
        assert_eq!(studio.key(Action::Save), Then::Save(false), "a node taken but not dragged");
        studio.moved(x - 30.0, y - 30.0);
        studio.frame();
        assert_eq!(studio.key(Action::Save), Then::Nothing);
        assert_eq!(studio.key(Action::SaveAs), Then::Nothing);
        studio.release();
        assert_eq!(studio.key(Action::Save), Then::Save(false));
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
        studio.tool = Tool::Move;
        assert!(studio.guides().is_empty() && studio.nodes().is_empty());
    }


    /// A studio at `zoom` with Move in hand on a noisy 300 × 240 layer, and
    /// its pixels.
    fn studio_to_resize(zoom: f32) -> (Studio, RgbaImage) {
        let mut studio = studio_at_zoom(zoom);
        studio.tool = Tool::Move;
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
            assert!(*layer.pixels() == scale::resample(&source, w, h, None), "{handle:?}: one resample of the press's pixels");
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
        let left = Tool::ALL.map(|tool| studio.budgets.left(tool));
        let imports = studio.budgets.imports();
        for handle in Handle::ALL {
            drag_handle(&mut studio, handle, (12.0, -7.0));
        }
        assert_eq!(Tool::ALL.map(|tool| studio.budgets.left(tool)), left);
        assert_eq!(studio.budgets.imports(), imports);
    }

    /// Esc during a resize drag puts the layer back, byte for byte, where it
    /// was, with its kept warp; the rest of the drag reaches nothing.
    #[test]
    fn esc_puts_a_resized_layer_back() {
        for zoom in [0.4, 1.0] {
            let (mut studio, _) = studio_to_resize(zoom);
            studio.tool = Tool::Warp;
            drag_node(&mut studio, 5, (30.0, -20.0));
            studio.tool = Tool::Move;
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
            studio.key(Action::BackOut);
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
        for tool in Tool::ALL {
            let (mut studio, _) = studio_to_resize(1.0);
            studio.tool = tool;
            assert_eq!(studio.grips().is_some(), tool == Tool::Move, "{}", tool.name());
            let (x, y) = Handle::Right.on(studio.piece.layer_rect());
            studio.press(x, y);
            assert_eq!(matches!(studio.stroke, Some(Stroke::Scale { .. })), tool == Tool::Move, "{}", tool.name());
            studio.release();
        }
        assert!(Studio::new(None).grips().is_none(), "no layer, no handles");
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
        studio.tool = Tool::Warp;
        drag_node(&mut studio, 5, (30.0, -20.0));
        assert!(studio.piece.bend().is_some());
        studio.tool = Tool::Move;
        drag_handle(&mut studio, Handle::Bottom, (0.0, 60.0));
        assert!(studio.piece.bend().is_none(), "the resize ended it");
        studio.tool = Tool::Warp;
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
            assert_eq!(studio.key(Action::Save), Then::Nothing, "a save waits for the release");
            studio.pointer_up();
            assert_eq!(studio.piece.layer_rect(), during, "at {zoom}×: no settle-pop");
            let full = scale::resample(&source, 390, 300, None);
            assert!(studio.piece.layer().is_some_and(|l| *l.pixels() == full), "at {zoom}×: the release is full resolution");
            // At 1× and closer the preview is the resample itself, where
            // it's in the view; under 1× it's coarser.
            let [vx0, vy0, vx1, vy1] = studio.camera.seen().expect("a view");
            let seen = |x: u32, y: u32| {
                let (cx, cy) = ((during.x0 + x as i32) as f32, (during.y0 + y as i32) as f32);
                cx >= vx0 && cy >= vy0 && cx + 1.0 <= vx1 && cy + 1.0 <= vy1
            };
            let same = preview.enumerate_pixels().filter(|&(x, y, _)| seen(x, y)).all(|(x, y, p)| p == full.get_pixel(x, y));
            assert_eq!(same, zoom >= 1.0, "at {zoom}×: coarser only under 1×");
            studio.piece.redraw();
            assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc));
        }
    }

    /// [64]'s case, measured as [58]'s warp: a corner of a noisy 1000 px and
    /// 2000 px square layer dragged out, in a 1000 × 860 view at its fit and
    /// at 1×: the press, one step of the drag (the move, its frame and what
    /// hangs off the canvas) and the release. Run in release:
    /// `cargo test --release -p zyme-promise -- --ignored --nocapture scale_timing`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn scale_timing() {
        let steps = 30;
        for side in [1000, 2000] {
            for fit in [true, false] {
                let mut studio = Studio::new(None);
                studio.camera.set_view(1000.0, 860.0);
                if !fit {
                    studio.camera.zoom_at((500.0, 430.0), 1.0);
                }
                let mut rng = fastrand::Rng::with_seed(64);
                let pixels = RgbaImage::from_fn(side, side, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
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

    /// A warp drag on a noisy 1000 px and 2000 px square layer, centred, in a
    /// 1000 × 860 view (about the opening window's) at its fit and at 1×: what one step of the drag costs
    /// (the move, its frame, and what hangs off the canvas), and the release.
    /// Run in release:
    /// `cargo test --release -p zyme-promise -- --ignored --nocapture warp_timing`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn warp_timing() {
        let steps = 30;
        for side in [1000, 2000] {
            for fit in [true, false] {
                let mut studio = Studio::new(None);
                studio.camera.set_view(1000.0, 860.0);
                if !fit {
                    studio.camera.zoom_at((500.0, 430.0), 1.0);
                }
                let mut rng = fastrand::Rng::with_seed(58);
                let pixels = RgbaImage::from_fn(side, side, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
                studio.piece.place("big".to_owned(), pixels, String::new());
                studio.piece.redraw();
                drop(studio.piece.overhang());
                studio.tool = Tool::Warp;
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
}
