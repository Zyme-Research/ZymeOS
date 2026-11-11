//! Promise: Z's destructive companion, with no undo (`apps/promise.md`).
//! There's no layer stack: a picture in hand over a ground, the ground
//! everything already committed as one layer of pixels. Pictures come in
//! blind from its input folder (`~/Zyme` unless it's set elsewhere in its
//! settings, which are its entry in the central `io.json`) and by drops on
//! the canvas, as Z's ([203]); the next one in commits the last, as Enter
//! and Save do, and Delete throws it away. Blur,
//! noise, erase, smudge and warp work the picture in hand, and with nothing
//! in hand the brushes work the ground. Nothing can be taken back.
//!
//! The canvas is `zyme-canvas`: the camera, the layers and their flatten,
//! the brushes, warp, resizing and the gestures. The ground is a plain layer
//! of it, the canvas's size, under the picture in hand; a commit is its
//! Flatten image, which bakes the picture's blend and opacity in through
//! `zyme-format`'s compositing and crops what hangs off the canvas. Promise
//! adds its opinion on top: its tools and their letters (`tools`), the blind
//! import, the hand and the ground, its key table (`keys`) and its window
//! (`ui/app.slint`).

mod keys;
mod tools;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use std::time::Duration;

use futures_channel::oneshot;
use slint::{ComponentHandle, ModelRc, VecModel};
use zyme_canvas::piece;
use zyme_canvas::{Canvas, Merge, Pressed, Unlimited};
use zyme_format::{Blend, Layer, RgbaImage};
use zyme_io::{AppIo, Config, Draw};

use keys::{Action, Context};
use tools::Tool;

slint::include_modules!();

// The canvas on screen: `redraw`, the `show_*`, `ask_frame`, `key_press`
// and `wire_canvas`, shared with Z.
zyme_canvas::canvas_glue!(App, Studio);
zyme_canvas::studio_glue!(App, Studio, "Promise", SLUG);

/// The blend modes, in the order of the panel's buttons.
const BLENDS: [Blend; 5] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Darken, Blend::Lighten];

/// Every piece's size, in pixels: 4:5, 1600 × 2000, always. One of
/// Promise's limits (`apps/promise.md`); Z's canvas is any size.
const SIZE: (u32, u32) = (1600, 2000);

/// The ground's name: everything committed, one layer the canvas's size.
const GROUND: &str = "Ground";

/// Promise's name in the central input/output config.
const SLUG: &str = "promise";

/// How often a change to the config made elsewhere is looked for: the
/// tick Files follows it on.
const TICK: Duration = Duration::from_secs(1);

struct Studio {
    /// The piece, the camera, the tool in hand and the gesture.
    canvas: Canvas<Tool>,
    /// Its entry in `io.json`: where it draws from and where Save opens.
    /// `None` without a home folder.
    io: Option<AppIo>,
    draw: Draw,
    importing: bool,
    /// The save dialog is open.
    asking_where: bool,
    /// New was pressed once on an unsaved piece.
    confirm_new: bool,
    /// No picture has landed in this piece yet: the first starts it from a
    /// fit.
    blank: bool,
    status: String,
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

impl Studio {
    fn new(io: Option<AppIo>) -> Studio {
        let mut canvas = Canvas::new(&Tool::ALL, Unlimited, SIZE);
        lay_ground(&mut canvas);
        Studio {
            canvas,
            io,
            draw: Draw::new(),
            importing: false,
            asking_where: false,
            confirm_new: false,
            blank: true,
            status: String::new(),
        }
    }

    /// A picture is in hand: the layer over the ground.
    fn in_hand(&self) -> bool {
        self.canvas.piece.doc.layers.len() > 1
    }

    /// A press in the view at the screen point (`x`, `y`): a pan, a brush
    /// resize, or the tool's (`Canvas::pointer_down`).
    fn pointer_down(&mut self, x: f32, y: f32, control: bool) {
        if self.empty_handed(control) {
            return;
        }
        if let Some(pressed) = self.canvas.pointer_down(x, y, control) {
            self.pressed(pressed);
        }
    }

    /// A press on the canvas at (`x`, `y`), for the tool in hand.
    #[cfg(test)]
    fn press(&mut self, x: f32, y: f32) {
        if self.empty_handed(false) {
            return;
        }
        let pressed = self.canvas.press(x, y);
        self.pressed(pressed);
    }

    /// Move and Warp act on the picture in hand alone, never the ground: with
    /// nothing in hand a press of theirs (not a pan) does nothing, and says
    /// so. True if it stopped the press.
    fn empty_handed(&mut self, control: bool) -> bool {
        let tool = self.canvas.tool();
        let stopped = !self.in_hand() && matches!(tool, Tool::Move | Tool::Warp) && !control && !self.canvas.hand_out();
        if stopped {
            self.confirm_new = false;
            self.status = format!("Nothing in hand to {}.", tool.name().to_lowercase());
        }
        stopped
    }

    /// The picture in hand merged into the ground, its blend mode and
    /// opacity baked and what hangs off the canvas cropped (Flatten image),
    /// leaving nothing in hand. Not during a press. True if it committed.
    fn commit(&mut self) -> bool {
        if !self.in_hand() || !self.canvas.merge(Merge::Flatten) {
            return false;
        }
        self.canvas.piece.rename_layer(0, GROUND);
        true
    }

    /// Enter, or the Commit button: commits, and says so.
    fn enter(&mut self) {
        if self.canvas.pressing() {
            return;
        }
        self.confirm_new = false;
        self.status = if self.commit() { "Committed to the ground." } else { "Nothing in hand to commit." }.to_owned();
    }

    /// Delete: the picture in hand thrown away for good, leaving nothing in
    /// hand. Not during a press.
    fn throw_away(&mut self) {
        if self.canvas.pressing() {
            return;
        }
        self.confirm_new = false;
        if !self.in_hand() {
            self.status = "Nothing in hand to throw away.".to_owned();
        } else if self.canvas.delete_layers() {
            self.status = "Thrown away.".to_owned();
        }
    }

    /// A picture read for Import lands in hand, the one there committed
    /// first. A press still under way when it arrives is let go first, so
    /// the commit can be made.
    fn land(&mut self, name: String, pixels: RgbaImage, derived_from: String) {
        if self.canvas.pressing() {
            self.canvas.pointer_up();
        }
        if self.in_hand() && !self.commit() {
            self.status = format!("Couldn't commit the picture in hand: {name} wasn't placed.");
            return;
        }
        self.canvas.piece.place(name, pixels, derived_from);
    }

    /// Pictures dropped on the canvas ([203]), read and fitted
    /// (`piece::read_dropped`), with how many files couldn't be. Each is an
    /// import: in the order dropped, each lands in hand centred on canvas
    /// point `at`, committing the one before, so the last is in hand. None
    /// lands during a press. The status line says how many were skipped.
    /// How many landed.
    fn dropped(&mut self, pictures: Vec<piece::Dropped>, skipped: usize, at: (i32, i32)) -> usize {
        self.confirm_new = false;
        let read = pictures.len();
        let mut landed = 0;
        if !self.canvas.pressing() {
            for picture in pictures {
                if (self.in_hand() && !self.commit()) || !self.canvas.drop_layers(vec![picture], at) {
                    break;
                }
                landed += 1;
            }
        }
        let files = if skipped == 1 { "1 file".to_owned() } else { format!("{skipped} files") };
        self.status = match (landed, read, skipped) {
            (1.., _, 0) | (0, 0, 0) => String::new(),
            (1.., _, _) => format!("Skipped {files} Promise can't open."),
            (0, 0, _) => format!("Nothing added: Promise can't open the {files} dropped."),
            (0, _, _) => "Nothing added: let go of the canvas first.".to_owned(),
        };
        if landed > 0 {
            // The piece has begun where it was dropped: the next import
            // doesn't fit the view.
            self.blank = false;
        }
        landed
    }

    /// A press reached the tool: it says why nothing started. Only a missing
    /// layer stops one; a miss says nothing, and Promise's tools never run out.
    fn pressed(&mut self, pressed: Pressed) {
        self.confirm_new = false;
        if pressed == Pressed::NoLayer {
            self.status = "Import a picture first.".to_owned();
        }
    }

    fn pointer_up(&mut self) {
        if self.canvas.pointer_up() {
            self.marked();
        }
    }

    #[cfg(test)]
    fn release(&mut self) {
        if self.canvas.release() {
            self.marked();
        }
    }

    /// A gesture marked the pixels: whatever the status said is past.
    fn marked(&mut self) {
        self.status.clear();
    }

    /// Takes `tool` in hand, unless a gesture is under way.
    fn choose_tool(&mut self, tool: Tool) -> bool {
        let chosen = self.canvas.choose_tool(tool);
        if chosen {
            self.status = String::new();
        }
        chosen
    }

    /// What the key dispatcher needs to know of the studio.
    fn context(&self, sheet: bool, settings: bool) -> Context {
        Context { sheet, settings, brush: self.canvas.tool().is_brush(), pressing: self.canvas.abandonable() }
    }

    /// Does what a key asks, as far as the studio can, and says what's left
    /// for the window. No key marks: the ones that reach a tool only
    /// choose it, size it or back out of it.
    fn key(&mut self, action: Action) -> Then {
        match action {
            Action::Swallow => Then::Nothing,
            Action::OpenSheet => Then::Sheet(true),
            Action::CloseSheet => Then::Sheet(false),
            Action::CloseSettings => Then::CloseSettings,
            Action::Canvas(key) => {
                if self.canvas.key(key) {
                    Then::Show
                } else {
                    Then::Nothing
                }
            }
            Action::Tool(tool) => {
                if self.choose_tool(tool) {
                    Then::Show
                } else {
                    Then::Nothing
                }
            }
            Action::Commit => {
                self.enter();
                Then::Show
            }
            Action::ThrowAway => {
                self.throw_away();
                Then::Show
            }
            Action::Import => Then::Import,
            // Save commits first, and a commit waits for the press to be let
            // go (a warp or a resize being dragged also has its preview
            // standing in the layer): it waits for the release.
            Action::Save | Action::SaveAs if self.canvas.pressing() => Then::Nothing,
            Action::Save => Then::Save(false),
            Action::SaveAs => Then::Save(true),
        }
    }

    /// Draws a picture from the input folder as `io.json` has it now (read
    /// again if it changed), or from `~/Zyme` if that folder is
    /// missing. What it says goes on the status line: an empty folder, or
    /// the fallback.
    fn draw(&mut self) -> Result<Option<zyme_io::Drawn>, String> {
        let Some(io) = &mut self.io else { return Err("no home folder to draw from".to_owned()) };
        io.refresh();
        let Some(input) = io.input() else { return Err("no input folder".to_owned()) };
        let drawn = self
            .draw
            .draw(&input.folder, &io.config().skipped())
            .map_err(|e| format!("can't read {}: {e}", pretty(&input.folder)))?;
        self.status = match (&drawn, &input.missing) {
            (None, None) => format!("Nothing to import: put pictures in {}.", pretty(&input.folder)),
            (None, Some(missing)) => {
                format!("Nothing to import: {} is missing, and {} is empty.", pretty(missing), pretty(&input.folder))
            }
            (Some(_), Some(missing)) => {
                format!("{} is missing: drawing from {}.", pretty(missing), pretty(&input.folder))
            }
            (Some(_), None) => String::new(),
        };
        Ok(drawn)
    }

    fn new_piece(&mut self) {
        if self.canvas.piece.unsaved && !self.confirm_new {
            self.confirm_new = true;
            self.status = "This piece isn't saved. New again to start over.".to_owned();
            return;
        }
        self.canvas.clear(SIZE);
        lay_ground(&mut self.canvas);
        self.confirm_new = false;
        self.blank = true;
        self.status = String::new();
    }
}

/// A new piece's ground: one clear layer the canvas's size, worked on while
/// nothing's in hand. Laid straight into the document, so the piece isn't
/// unsaved for it.
fn lay_ground(canvas: &mut Canvas<Tool>) {
    let (width, height) = canvas.piece.size();
    canvas.piece.doc.layers.push(Layer::new(GROUND, RgbaImage::new(width, height)));
    canvas.piece.choose(0);
}

/// Save commits the picture in hand first (`apps/promise.md` §2), so the
/// piece is written as one flattened layer, the ground. Not during a press.
fn save_piece(app: &App, studio: &Rc<RefCell<Studio>>, ask: bool) {
    {
        let mut s = studio.borrow_mut();
        if s.canvas.pressing() {
            return;
        }
        if s.commit() {
            redraw(app, &mut s.canvas);
            show(app, &s);
        }
    }
    save(app, studio, ask);
}

/// Puts everything but the canvas on screen.
fn show(app: &App, studio: &Studio) {
    let tools: Vec<ToolButton> = Tool::ALL
        .iter()
        .map(|&tool| ToolButton {
            name: tool.name().into(),
            key: tool.key().into(),
            active: tool == studio.canvas.tool(),
        })
        .collect();
    app.set_tools(ModelRc::new(VecModel::from(tools)));
    app.set_tool_name(studio.canvas.tool().name().into());
    show_tool(app, &studio.canvas);
    app.set_blur(studio.canvas.tool() == Tool::Blur);
    let settings = studio.canvas.settings();
    app.set_softness(settings.softness);
    app.set_strength(settings.strength);
    app.set_radius(settings.radius);

    app.set_can_import(!studio.importing);

    // The picture in hand, over the ground: its name, blend and opacity.
    let hand = studio.canvas.piece.doc.layers.get(1);
    app.set_in_hand(hand.is_some());
    app.set_hand_name(hand.map_or("", |layer| layer.props.name.as_str()).into());
    app.set_blend(hand.and_then(|layer| BLENDS.iter().position(|&b| b == layer.props.blend)).map_or(-1, |i| i as i32));
    app.set_hand_opacity(hand.map_or(100.0, |layer| (layer.props.opacity * 100.0).round()));
    show_lattice(app, &studio.canvas);
    show_grips(app, &studio.canvas);
    app.set_status(studio.status.as_str().into());
    show_folders(app, studio);
}

/// Draws a picture from the input folder blind, reads and scales it on a
/// thread of its own (a `.zyme` piece flattened), and lands it in hand, the
/// picture there committed to the ground first.
fn import(app: &App, studio: &Rc<RefCell<Studio>>) {
    let drawn = {
        let mut s = studio.borrow_mut();
        if s.importing {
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
        let read = piece::read(&path).map(|pixels| piece::fit(pixels, SIZE));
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
            Ok(pixels) => {
                // A fallback note from the draw stays; anything else clears.
                s.land(name, pixels, drawn.derived_from);
                // The first picture of a piece starts it from a fit.
                if std::mem::take(&mut s.blank) {
                    s.canvas.camera.fit();
                    show_camera(&app, &mut s.canvas);
                }
            }
            Err(e) => s.status = format!("Couldn't read {name}: {e}"),
        }
        redraw(&app, &mut s.canvas);
        show(&app, &s);
    });
}

/// Files dropped on the canvas at the view's point (`x`, `y`) ([203]), as
/// Z's ([116]): read and fitted on a thread of their own, as Import reads a
/// picture, then landed in hand where they were let go (the point is turned
/// into canvas pixels now, through the camera as it is at the drop).
fn drop_files(app: &App, studio: &Rc<RefCell<Studio>>, x: f32, y: f32, paths: Vec<PathBuf>) {
    let at = studio.borrow().canvas.drop_point(x, y);
    let count = paths.len();
    let (send, receive) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = send.send(piece::read_dropped(&paths, SIZE));
    });
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let (pictures, skipped) = receive.await.unwrap_or_else(|_| (Vec::new(), count));
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        s.dropped(pictures, skipped, at);
        redraw(&app, &mut s.canvas);
        show(&app, &s);
        show_camera(&app, &mut s.canvas);
    });
}

fn main() -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme init read, before the window shows (`zyme_app::theme`).
    app.global::<Theme>().set_ground(zyme_app::ground());
    app.set_mod_name(zyme_canvas::keys::MOD.into());
    let rows: Vec<KeyRow> =
        keys::sheet().into_iter().map(|(keys, what)| KeyRow { keys: keys.into(), what: what.into() }).collect();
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
        redraw(&app, &mut s.canvas);
        show(&app, &s);
        show_camera(&app, &mut s.canvas);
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
                // Shift is the canvas's own, never Slint's (`zyme_canvas::keys::HeldKey`).
                press.shift = s.canvas.shift.held();
                let press = key_press(press);
                let Some(action) = keys::dispatch(&press, s.context(app.get_keys_open(), app.get_settings_open()))
                else {
                    return false;
                };
                let then = s.key(action);
                if then == Then::Show {
                    // `0` may have moved the view under a warp being dragged.
                    if s.canvas.view_moved() {
                        ask_frame(weak.clone(), Rc::clone(&studio));
                    }
                    redraw(&app, &mut s.canvas);
                    show(&app, &s);
                    show_camera(&app, &mut s.canvas);
                    show_size(&app, &s.canvas);
                }
                then
            };
            match then {
                Then::Import => import(&app, &studio),
                Then::Save(ask) => save_piece(&app, &studio, ask),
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
            let settings = s.canvas.settings_mut();
            settings.size = app.global::<CanvasState>().get_size();
            settings.softness = app.get_softness();
            settings.strength = app.get_strength();
            settings.radius = app.get_radius();
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.global::<CanvasState>().on_pressed(move |x, y, control| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.pointer_down(x, y, control);
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &mut s.canvas);
            show_size(&app, &s.canvas);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.global::<CanvasState>().on_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.pointer_up();
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &mut s.canvas);
            show_size(&app, &s.canvas);
        });
    }
    // The view's own callbacks (a drag's move, zoom, its size, the
    // navigation keys going up, focus loss) and Shift and Alt held.
    wire_canvas(&app, &studio);
    // Pictures dragged in from Files, the desktop or another program land in
    // hand where they're let go ([203]); `wire_canvas` says whether a drag
    // carries files. Always a copy.
    app.global::<CanvasState>().set_takes_drops(true);
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.global::<CanvasState>().on_files_dropped(move |x, y, data| {
            let Some(app) = weak.upgrade() else { return };
            let paths: Vec<PathBuf> =
                data.file_paths().map(|paths| paths.map(Path::to_owned).collect()).unwrap_or_default();
            if !paths.is_empty() {
                drop_files(&app, &studio, x, y, paths);
            }
        });
    }
    {
        // The blend of the picture in hand; the ground's is always Normal.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_blend_chosen(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Some(&blend) = usize::try_from(index).ok().and_then(|i| BLENDS.get(i)) else { return };
            let mut s = studio.borrow_mut();
            if !s.in_hand() || s.canvas.pressing() {
                return;
            }
            s.canvas.piece.set_blend(blend);
            redraw(&app, &mut s.canvas);
            show(&app, &s);
        });
    }
    {
        // The opacity of the picture in hand, live while it's dragged, as
        // Z's slider.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_opacity_changed(move |value| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.in_hand() && !s.canvas.pressing() && s.canvas.piece.adjust_opacity(value / 100.0) {
                redraw(&app, &mut s.canvas);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_opacity_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.canvas.piece.settle_props();
            show(&app, &s);
        });
    }
    {
        // The Commit button: what Enter does.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_commit(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.enter();
            redraw(&app, &mut s.canvas);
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
                save_piece(&app, &studio, false);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_save_as(move || {
            if let Some(app) = weak.upgrade() {
                save_piece(&app, &studio, true);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_new_piece(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.new_piece();
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &mut s.canvas);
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
    use image::RgbaImage;
    use zyme_canvas::piece::Piece;

    fn studio_with_a_layer() -> Studio {
        let mut studio = Studio::new(None);
        land(&mut studio, [90, 90, 90, 255], 200);
        studio
    }

    /// A `size`-pixel square of `colour` lands in hand, as an import does.
    fn land(studio: &mut Studio, colour: [u8; 4], size: u32) {
        studio.land("test".to_owned(), RgbaImage::from_pixel(size, size, image::Rgba(colour)), "test.png".to_owned());
    }

    /// The picture in hand put at `x` across the canvas, as Move would.
    fn hand_at(studio: &mut Studio, x: i32) {
        if let Some(layer) = studio.canvas.piece.layer_mut() {
            layer.props.x = x;
        }
        studio.canvas.piece.touch(studio.canvas.piece.bounds());
    }

    fn ground(studio: &Studio) -> &Layer {
        &studio.canvas.piece.doc.layers[0]
    }

    fn stroke(studio: &mut Studio, from: (f32, f32), to: (f32, f32)) {
        studio.press(from.0, from.1);
        studio.canvas.drag((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        studio.canvas.drag(to.0, to.1);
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
        RgbaImage::new(2, 2).save(dir.join("Zyme/b.png")).expect("png");
        assert_eq!(studio.draw().expect("draw").map(|d| d.path), Some(dir.join("Zyme/b.png")));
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
        // Its hue turned in Z ([122]): it lands as Z shows it.
        doc.layers[1].props.adjust.hue = 180.0;
        let path = dir.join("Zyme/old.zyme");
        zyme_format::save_as(&path, &mut doc).expect("save");

        let mut studio = Studio::new(Some(io));
        let drawn = studio.draw().expect("draw").expect("the piece");
        assert_eq!(drawn.path, path);
        let pixels = piece::read(&drawn.path).expect("flattened");
        assert_eq!(pixels.dimensions(), (40, 50));
        assert_eq!(pixels.get_pixel(0, 0), &image::Rgba([255, 255, 0, 255]), "blue turned to yellow");
        assert_eq!(pixels.get_pixel(20, 20), &image::Rgba([255, 0, 0, 255]));
        studio.land("old".to_owned(), piece::fit(pixels, SIZE), drawn.derived_from);
        assert_eq!(studio.canvas.piece.doc.layers.len(), 2, "the ground and the picture in hand");
        assert_eq!(
            studio.canvas.piece.doc.layers[1].props.derived_from.as_deref(),
            Some(path.to_str().expect("utf-8"))
        );
    }

    #[test]
    fn save_opens_in_the_output_folder() {
        let (config, dir) = scratch("save");
        let (mut io, _) = config.join(SLUG, true);
        assert_eq!(Piece::new(SIZE.0, SIZE.1).suggested(Some(&io.output())), dir.join("Zyme/Promise/untitled.zyme"));
        io.set_output(dir.join("gone")).expect("set");
        assert_eq!(Some(io.output()), std::env::home_dir());
    }

    /// Promise's size is one of its limits: every piece is 1600 × 2000,
    /// from the start and after New, and a picture is fitted to it.
    #[test]
    fn every_piece_is_1600_by_2000() {
        let mut studio = studio_with_a_layer();
        assert_eq!(studio.canvas.piece.size(), (1600, 2000));
        studio.canvas.piece.unsaved = false;
        studio.new_piece();
        assert_eq!(studio.canvas.piece.size(), (1600, 2000));
        assert_eq!(studio.canvas.piece.doc.layers.len(), 1, "a clear ground, nothing in hand");
        assert_eq!(ground(&studio).pixels().dimensions(), SIZE);
        assert_eq!(studio.canvas.camera.canvas(), (1600.0, 2000.0));
        let fitted = piece::fit(RgbaImage::new(4000, 4000), SIZE);
        assert_eq!(fitted.dimensions(), (1040, 1040), "65% of the narrower side");
    }

    /// No tool runs out (`apps/promise.md` §2): every brush strokes again
    /// and again, each stroke marking and the next press starting.
    #[test]
    fn every_tool_works_without_limit() {
        for tool in Tool::ALL.into_iter().filter(|tool| tool.is_brush()) {
            let mut studio = studio_with_a_layer();
            assert!(studio.choose_tool(tool));
            for _ in 0..40 {
                stroke(&mut studio, (800.0, 1000.0), (820.0, 1000.0));
            }
            assert!(studio.choose_tool(tool), "{} is still to hand", tool.name());
            studio.press(800.0, 1000.0);
            assert!(studio.canvas.stroking(), "{} starts a 41st stroke", tool.name());
            studio.release();
            assert_eq!(studio.status, "");
        }
    }

    /// No key marks by itself: every key the dispatcher takes, with every
    /// tool in hand, mid-press or not, leaves the pixels as they were.
    #[test]
    fn no_key_marks() {
        let texts = ["v", "b", "n", "e", "s", "w", "i", "0", "?", "[", "]", "{", "}", " ", "\u{1b}", "\u{11}"];
        for tool in Tool::ALL {
            for pressing in [false, true] {
                let mut studio = studio_with_a_layer();
                studio.canvas.camera.set_view(900.0, 800.0);
                studio.choose_tool(tool);
                if pressing {
                    let (x, y) = studio
                        .canvas
                        .piece
                        .layer()
                        .map_or((0.0, 0.0), |layer| (layer.props.x as f32, layer.props.y as f32));
                    studio.press(x, y);
                }
                studio.canvas.piece.redraw();
                let before = studio.canvas.piece.flat().clone();
                for text in texts {
                    for (shift, command) in [(false, false), (true, false), (false, true), (true, true)] {
                        let press =
                            zyme_canvas::keys::KeyPress { text: text.into(), shift, command, ..Default::default() };
                        let context = studio.context(false, false);
                        if let Some(action) = keys::dispatch(&press, context) {
                            studio.key(action);
                        }
                    }
                }
                studio.canvas.hand.drop_keys();
                studio.canvas.piece.redraw();
                assert!(*studio.canvas.piece.flat() == before, "{}: nothing marked", tool.name());
            }
        }
    }

    /// A studio with Warp in hand and the camera at `zoom`, on the canvas's
    /// middle, where the layers land.
    fn studio_at_zoom(zoom: f32) -> Studio {
        let mut studio = studio_with_a_layer();
        studio.canvas.camera.set_view(900.0, 800.0);
        studio.canvas.camera.zoom_at((450.0, 400.0), zoom);
        assert_eq!(studio.canvas.camera.zoom(), zoom);
        studio.choose_tool(Tool::Warp);
        studio
    }

    /// Save commits first, and a commit waits for a press to be let go
    /// (while a node is dragged its preview stands in the layer, too): Save
    /// waits for the release.
    #[test]
    fn save_waits_for_a_warp_to_land() {
        let mut studio = studio_at_zoom(0.4);
        let (x, y) = studio.canvas.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
        studio.press(x, y);
        assert_eq!(studio.key(Action::Save), Then::Nothing, "a node taken but not dragged");
        studio.canvas.moved(x - 30.0, y - 30.0);
        studio.canvas.frame();
        assert_eq!(studio.key(Action::Save), Then::Nothing);
        assert_eq!(studio.key(Action::SaveAs), Then::Nothing);
        studio.release();
        assert_eq!(studio.key(Action::Save), Then::Save(false));
    }

    /// A session of imports never holds more than the ground and the
    /// picture in hand: each import commits the last, its blend and opacity
    /// baked. Save commits and writes one flat layer with no lineage.
    #[test]
    fn imports_keep_two_layers_and_a_save_writes_one() {
        let mut studio = Studio::new(None);
        assert_eq!(studio.canvas.piece.doc.layers.len(), 1, "the ground alone");
        assert!(!studio.in_hand());
        for colour in [[255, 255, 255, 255], [255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 0, 255]] {
            land(&mut studio, colour, 200);
            assert_eq!(studio.canvas.piece.doc.layers.len(), 2);
            assert!(studio.in_hand());
            assert_eq!(studio.canvas.piece.current(), Some(1), "the picture in hand is worked");
        }
        // Black at half opacity over the green committed under it.
        assert!(studio.canvas.piece.adjust_opacity(0.5));
        studio.canvas.piece.settle_props();
        let (dir, path) = {
            let dir = std::env::temp_dir().join(format!("zyme-promise-save-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("scratch");
            let path = dir.join("piece.zyme");
            (dir, path)
        };
        // What `save_piece` does before the save itself.
        assert!(studio.commit());
        studio.canvas.piece.save(Some(&path)).expect("saved");
        let doc = piece::open(&path).expect("opened");
        assert_eq!(doc.layers.len(), 1, "one flattened layer");
        let layer = &doc.layers[0];
        assert_eq!(layer.props.name, GROUND);
        assert_eq!(layer.props.derived_from, None);
        assert_eq!(layer.pixels().dimensions(), SIZE);
        let middle = layer.pixels().get_pixel(800, 1000).0;
        assert!((126..=129).contains(&middle[1]) && middle[0] == 0 && middle[3] == 255, "baked: {middle:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Enter commits the picture in hand; with nothing in hand it says so.
    #[test]
    fn enter_commits_the_picture_in_hand() {
        let mut studio = studio_with_a_layer();
        assert_eq!(studio.key(Action::Commit), Then::Show);
        assert!(!studio.in_hand());
        assert_eq!(studio.canvas.piece.doc.layers.len(), 1);
        assert_eq!(ground(&studio).pixels().get_pixel(800, 1000).0, [90, 90, 90, 255]);
        assert_eq!(studio.status, "Committed to the ground.");
        studio.key(Action::Commit);
        assert_eq!(studio.status, "Nothing in hand to commit.");
    }

    /// Delete throws the picture in hand away for good, the ground as it
    /// was; with nothing in hand it does nothing and says so.
    #[test]
    fn delete_throws_the_picture_in_hand_away() {
        let mut studio = studio_with_a_layer();
        assert_eq!(studio.key(Action::ThrowAway), Then::Show);
        assert!(!studio.in_hand());
        assert_eq!(studio.canvas.piece.doc.layers.len(), 1);
        assert_eq!(ground(&studio).props.name, GROUND);
        assert_eq!(ground(&studio).pixels().get_pixel(800, 1000).0[3], 0, "nothing committed");
        studio.canvas.piece.redraw();
        let before = studio.canvas.piece.flat().clone();
        studio.key(Action::ThrowAway);
        assert_eq!(studio.status, "Nothing in hand to throw away.");
        assert_eq!(studio.canvas.piece.doc.layers.len(), 1);
        studio.canvas.piece.redraw();
        assert!(*studio.canvas.piece.flat() == before);
    }

    /// With nothing in hand Move and Warp have nothing to act on: a press
    /// does nothing to the ground, and the status line says so.
    #[test]
    fn move_and_warp_need_a_picture_in_hand() {
        let mut studio = studio_with_a_layer();
        assert!(studio.commit());
        for (tool, said) in [(Tool::Move, "Nothing in hand to move."), (Tool::Warp, "Nothing in hand to warp.")] {
            assert!(studio.choose_tool(tool));
            studio.press(800.0, 1000.0);
            assert!(!studio.canvas.stroking(), "{}", tool.name());
            assert_eq!(studio.status, said);
            studio.canvas.drag(900.0, 1100.0);
            studio.release();
            assert_eq!(ground(&studio).pixels().get_pixel(800, 1000).0, [90, 90, 90, 255]);
            assert_eq!((ground(&studio).props.x, ground(&studio).props.y), (0, 0));
        }
    }

    /// With nothing in hand the brushes work the ground: Smudge carries one
    /// committed picture across the seam into the other.
    #[test]
    fn a_brush_with_nothing_in_hand_smudges_across_the_seam() {
        let mut studio = Studio::new(None);
        land(&mut studio, [255, 0, 0, 255], 200);
        hand_at(&mut studio, 600);
        land(&mut studio, [0, 0, 255, 255], 200);
        hand_at(&mut studio, 800);
        assert!(studio.commit());
        let seam = |studio: &Studio| (805..860).map(|x| ground(studio).pixels().get_pixel(x, 1000).0[0]).max();
        assert_eq!(seam(&studio), Some(0), "pure blue past the seam");
        assert!(studio.choose_tool(Tool::Smudge));
        studio.press(760.0, 1000.0);
        assert!(studio.canvas.stroking());
        for step in 1..=20 {
            studio.canvas.drag(760.0 + step as f32 * 5.0, 1000.0);
        }
        studio.release();
        assert!(seam(&studio).is_some_and(|red| red > 0), "red carried into the blue");
        assert_eq!(studio.canvas.piece.doc.layers.len(), 1);
        assert_eq!(ground(&studio).pixels().dimensions(), SIZE, "the ground stays the canvas's size");
    }

    fn png(dir: &std::path::Path, name: &str, colour: [u8; 4]) -> PathBuf {
        let path = dir.join(name);
        RgbaImage::from_pixel(100, 100, image::Rgba(colour)).save(&path).expect("png");
        path
    }

    /// A PNG dragged from Files lands in hand at the drop point, its path its
    /// lineage, and the picture that was in hand is committed to the ground.
    #[test]
    fn a_dropped_png_lands_in_hand_and_commits_the_one_before() {
        let (_, dir) = scratch("drop");
        let path = png(&dir, "red.png", [255, 0, 0, 255]);
        let mut studio = studio_with_a_layer();
        let (pictures, skipped) = piece::read_dropped(std::slice::from_ref(&path), SIZE);
        assert_eq!(studio.dropped(pictures, skipped, (300, 400)), 1);
        assert_eq!(studio.canvas.piece.doc.layers.len(), 2);
        assert_eq!(ground(&studio).pixels().get_pixel(800, 1000).0, [90, 90, 90, 255], "committed");
        let hand = &studio.canvas.piece.doc.layers[1];
        assert_eq!(hand.props.name, "red");
        assert_eq!(hand.props.derived_from.as_deref(), path.to_str());
        let (width, height) = hand.pixels().dimensions();
        assert_eq!((width, height), (1040, 1040), "fitted within 65% of the canvas");
        assert_eq!((hand.props.x + width as i32 / 2, hand.props.y + height as i32 / 2), (300, 400), "centred");
        assert_eq!(studio.canvas.piece.current(), Some(1));
        assert_eq!(studio.status, "");
        assert!(path.exists(), "always a copy");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Several files land in order, each committing the one before, so the
    /// last is in hand; what Promise can't open is skipped and counted.
    #[test]
    fn several_drops_land_in_order_and_the_unreadable_are_counted() {
        let (_, dir) = scratch("drops");
        let text = dir.join("notes.txt");
        std::fs::write(&text, "not a picture").expect("text");
        let paths = [
            png(&dir, "red.png", [255, 0, 0, 255]),
            text,
            png(&dir, "blue.png", [0, 0, 255, 255]),
            dir.join("gone.png"),
        ];
        let mut studio = Studio::new(None);
        let (pictures, skipped) = piece::read_dropped(&paths, SIZE);
        assert_eq!(studio.dropped(pictures, skipped, (800, 1000)), 2);
        assert_eq!(studio.canvas.piece.doc.layers.len(), 2, "the ground and the last in hand");
        assert_eq!(studio.canvas.piece.doc.layers[1].props.name, "blue");
        assert_eq!(ground(&studio).pixels().get_pixel(800, 1000).0, [255, 0, 0, 255], "red committed under it");
        assert_eq!(studio.status, "Skipped 2 files Promise can't open.");

        let (pictures, skipped) = piece::read_dropped(&paths[1..2], SIZE);
        assert_eq!(studio.dropped(pictures, skipped, (800, 1000)), 0);
        assert_eq!(studio.status, "Nothing added: Promise can't open the 1 file dropped.");
        assert_eq!(studio.canvas.piece.doc.layers[1].props.name, "blue", "still in hand");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// None is taken mid-gesture: a drop during a press lands nothing.
    #[test]
    fn a_drop_mid_gesture_lands_nothing() {
        let (_, dir) = scratch("drop-press");
        let path = png(&dir, "red.png", [255, 0, 0, 255]);
        let mut studio = studio_with_a_layer();
        assert!(studio.choose_tool(Tool::Blur));
        studio.press(800.0, 1000.0);
        assert!(studio.canvas.pressing());
        let (pictures, skipped) = piece::read_dropped(&[path], SIZE);
        assert_eq!(studio.dropped(pictures, skipped, (300, 400)), 0);
        assert_eq!(studio.status, "Nothing added: let go of the canvas first.");
        assert_eq!(studio.canvas.piece.doc.layers[1].props.name, "test", "the one in hand stays");
        studio.release();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The edge crops: what hangs off the canvas is gone at the commit.
    #[test]
    fn the_commit_crops_what_hangs_off() {
        let mut studio = Studio::new(None);
        land(&mut studio, [255, 0, 0, 255], 200);
        hand_at(&mut studio, -100);
        assert!(studio.commit());
        let ground = ground(&studio);
        assert_eq!((ground.props.x, ground.props.y), (0, 0));
        assert_eq!(ground.pixels().dimensions(), SIZE, "nothing past the edge");
        assert_eq!(ground.pixels().get_pixel(0, 1000).0, [255, 0, 0, 255]);
        assert_eq!(ground.pixels().get_pixel(100, 1000).0[3], 0);
        assert!(studio.canvas.clip, "no Clip to canvas to turn off");
    }
}
