//! Promise: a collage tool with no undo (`apps/promise.md`). Pictures drop in
//! blind from its input folder (`~/Zyme/Default` unless it's set elsewhere in
//! its settings, which are its entry in the central `io.json`) as layers; blur, noise, erase, smudge and warp work
//! them, each with a number of strokes per composition that runs down as
//! its button fades. Nothing can be taken back. Moving a layer, resizing it
//! with Move's handles and changing its blend mode are free.
//!
//! The canvas is `zyme-canvas`: the camera, the layers and their flatten,
//! the brushes, warp, resizing and the gestures. Promise adds its opinion on
//! top: its tools and their letters (`tools`), the budgets, the blind
//! import, its key table (`keys`) and its window (`ui/app.slint`).

mod keys;
mod tools;

use std::cell::RefCell;
use std::rc::Rc;

use std::path::Path;
use std::time::Duration;

use futures_channel::oneshot;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use zyme_canvas::camera::NavKey;
use zyme_canvas::piece;
use zyme_canvas::rect::Rect;
use zyme_canvas::scale::Handle;
use zyme_canvas::{Canvas, Moved, Pressed};
use zyme_format::Blend;
use zyme_io::{AppIo, Config, Draw};

use keys::{Action, Context};
use tools::{Budgets, Tool};

slint::include_modules!();

/// The blend modes, in the order of the panel's buttons.
const BLENDS: [Blend; 5] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Darken, Blend::Lighten];

/// Promise's name in the central input/output config.
const SLUG: &str = "promise";

/// How often a change to the config made elsewhere is looked for: the
/// tick Files follows it on.
const TICK: Duration = Duration::from_secs(1);

struct Studio {
    /// The piece, the camera, the tool in hand and the gesture, with
    /// Promise's budgets on its tools.
    canvas: Canvas<Tool, Budgets>,
    /// Its entry in `io.json`: where it draws from and where Save opens.
    /// `None` without a home folder.
    io: Option<AppIo>,
    draw: Draw,
    importing: bool,
    /// The save dialog is open.
    asking_where: bool,
    /// New was pressed once on an unsaved piece.
    confirm_new: bool,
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
        Studio {
            canvas: Canvas::new(&Tool::ALL, Budgets::full()),
            io,
            draw: Draw::new(),
            importing: false,
            asking_where: false,
            confirm_new: false,
            status: String::new(),
        }
    }

    /// A press in the view at the screen point (`x`, `y`): a pan or a brush
    /// resize, which spend nothing, or the tool's (`Canvas::pointer_down`).
    fn pointer_down(&mut self, x: f32, y: f32, control: bool) {
        if let Some(pressed) = self.canvas.pointer_down(x, y, control) {
            self.pressed(pressed);
        }
    }

    /// A press on the canvas at (`x`, `y`), for the tool in hand.
    #[cfg(test)]
    fn press(&mut self, x: f32, y: f32) {
        let pressed = self.canvas.press(x, y);
        self.pressed(pressed);
    }

    /// A press reached the tool: it says why nothing started.
    fn pressed(&mut self, pressed: Pressed) {
        self.confirm_new = false;
        match pressed {
            Pressed::NoLayer => self.status = "Import a picture first.".to_owned(),
            Pressed::Spent => self.status = format!("{} is spent.", self.canvas.tool().name()),
            Pressed::Started | Pressed::Missed => {}
        }
    }

    fn pointer_up(&mut self) {
        if self.canvas.pointer_up() {
            self.spent();
        }
    }

    #[cfg(test)]
    fn release(&mut self) {
        if self.canvas.release() {
            self.spent();
        }
    }

    /// A stroke spent one of its tool's: the status says when it's the last.
    fn spent(&mut self) {
        let tool = self.canvas.tool();
        self.status = match self.canvas.budget.left(tool) {
            Some(0) => format!("{} is spent.", tool.name()),
            _ => String::new(),
        };
    }

    /// Takes `tool` in hand, unless a gesture is under way or it's spent.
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
    /// for the window. No key spends a use: the ones that reach a tool only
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
            Action::Import => Then::Import,
            // A warp or a resize being dragged has its preview standing in
            // the layer, and a save reads the layer: it waits for the release.
            Action::Save | Action::SaveAs if self.canvas.previewing() => Then::Nothing,
            Action::Save => Then::Save(false),
            Action::SaveAs => Then::Save(true),
        }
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
        if self.canvas.piece.unsaved && !self.confirm_new {
            self.confirm_new = true;
            self.status = "This piece isn't saved. New again to start over.".to_owned();
            return;
        }
        self.canvas.clear();
        self.canvas.budget = Budgets::full();
        self.confirm_new = false;
        self.status = String::new();
    }
}

/// Puts everything but the canvas on screen.
fn show(app: &App, studio: &Studio) {
    let tools: Vec<ToolButton> = Tool::ALL
        .iter()
        .map(|&tool| {
            let left = studio.canvas.budget.left(tool);
            ToolButton {
                name: tool.name().into(),
                key: tool.key().into(),
                left: left.map_or_else(SharedString::new, |left| left.to_string().into()),
                wear: match (left, tool.budget()) {
                    (Some(left), Some(budget)) if budget > 0 => left as f32 / budget as f32,
                    _ => 1.0,
                },
                spent: left == Some(0),
                active: tool == studio.canvas.tool(),
            }
        })
        .collect();
    app.set_tools(ModelRc::new(VecModel::from(tools)));
    app.set_tool_name(studio.canvas.tool().name().into());
    app.set_brush(studio.canvas.tool().is_brush());
    app.set_blur(studio.canvas.tool() == Tool::Blur);
    let settings = studio.canvas.settings();
    app.set_size(settings.size);
    app.set_softness(settings.softness);
    app.set_strength(settings.strength);
    app.set_radius(settings.radius);

    app.set_imports_left(studio.canvas.budget.imports().to_string().into());
    app.set_can_import(studio.canvas.budget.imports() > 0 && !studio.importing);

    let layers = &studio.canvas.piece.doc.layers;
    let rows: Vec<LayerRow> = layers
        .iter()
        .enumerate()
        .rev()
        .map(|(index, layer)| LayerRow {
            name: layer.props.name.as_str().into(),
            blend: blend_name(layer.props.blend).into(),
            current: studio.canvas.piece.current() == Some(index),
        })
        .collect();
    app.set_layers(ModelRc::new(VecModel::from(rows)));
    app.set_blend(
        studio.canvas.piece.layer().and_then(|layer| BLENDS.iter().position(|&b| b == layer.props.blend)).map_or(-1, |i| i as i32),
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
    if let Some(image) = studio.canvas.piece.redraw() {
        app.set_canvas(image);
    }
    // A layer moved wholly off the canvas changes nothing on it, but still
    // shows past its edge.
    show_overhang(app, studio);
}

/// The layers that hang off the canvas, shown past its edge under the matte.
fn show_overhang(app: &App, studio: &mut Studio) {
    let overhang: Vec<Loose> = studio
        .canvas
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
    let nodes: Vec<Node> = studio.canvas.nodes().into_iter().map(|(x, y)| Node { x, y }).collect();
    app.set_nodes(ModelRc::new(VecModel::from(nodes)));
    app.set_guides(studio.canvas.guides().into());
}

/// The current layer's bounds and handles, while Move is the tool, and the
/// handle being dragged (its index in `Handle::ALL`), or -1.
fn show_grips(app: &App, studio: &Studio) {
    let grips = studio.canvas.grips();
    app.set_grips(grips.is_some());
    let rect = grips.unwrap_or(Rect::sized(0, 0, 0, 0));
    app.set_bounds(Bounds { x0: rect.x0 as f32, y0: rect.y0 as f32, x1: rect.x1 as f32, y1: rect.y1 as f32 });
    let dragged = studio.canvas.scaling().and_then(|handle| Handle::ALL.iter().position(|&h| h == handle));
    app.set_scaling(dragged.map_or(-1, |i| i as i32));
}

/// Where the camera has the canvas, and whether the hand is out.
fn show_camera(app: &App, studio: &Studio) {
    let (x, y) = studio.canvas.camera.origin();
    app.set_zoom(studio.canvas.camera.zoom());
    app.set_origin_x(x);
    app.set_origin_y(y);
    app.set_hand(studio.canvas.hand.armed());
    app.set_panning(studio.canvas.panning());
}

/// The brush's size, and where a resize holds the ring.
fn show_size(app: &App, studio: &Studio) {
    app.set_size(studio.canvas.settings().size);
    let at = studio.canvas.resizing();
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
        if let Some(image) = s.canvas.frame() {
            app.set_canvas(image);
        }
        show_overhang(&app, &mut s);
        if s.canvas.warping() {
            show_lattice(&app, &s);
        }
        // A move or a resize carries the handles with the layer.
        show_grips(&app, &s);
    });
}

/// A key-down as the window built it, for the canvas's dispatcher.
fn key_press(press: KeyPress) -> zyme_canvas::keys::KeyPress {
    zyme_canvas::keys::KeyPress {
        text: press.text.into(),
        command: press.command,
        shift: press.shift,
        alt: press.alt,
        repeat: press.repeat,
        typing: press.typing,
    }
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
        if s.importing || s.canvas.budget.imports() == 0 {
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
            Ok(pixels) if s.canvas.budget.spend_import() => {
                // A fallback note from the draw stays; anything else clears.
                s.canvas.piece.place(name, pixels, drawn.derived_from);
                // The first picture of a piece starts it from a fit.
                if s.canvas.piece.doc.layers.len() == 1 {
                    s.canvas.camera.fit();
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
        if s.canvas.piece.saved_to.is_some() && !ask {
            let result = s.canvas.piece.save(None);
            finish_save(app, &mut s, result);
            return;
        }
        s.asking_where = true;
        // A piece not yet saved opens in the output folder.
        if let Some(io) = &mut s.io {
            io.refresh();
        }
        let output = s.io.as_ref().map(AppIo::output);
        s.canvas.piece.suggested(output.as_deref())
    };
    let title = if ask { "Save the piece as" } else { "Save the piece" };
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let chosen = zyme_app::save_file(title, &suggested).await;
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        s.asking_where = false;
        let Some(path) = chosen else { return };
        let result = s.canvas.piece.save(Some(&path));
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
    app.set_mod_name(zyme_canvas::keys::MOD.into());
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
                // Shift is winit's, never Slint's (`zyme_canvas::keys::ShiftKey`).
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
            let settings = s.canvas.settings_mut();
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
            let moved = studio.borrow_mut().canvas.pointer_moved(x, y);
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
            s.canvas.camera.wheel((x, y), delta);
            if s.canvas.view_moved() {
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
            s.canvas.camera.fit();
            if s.canvas.view_moved() {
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
            if s.canvas.camera.set_view(width, height) {
                if s.canvas.view_moved() {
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
            s.canvas.hand.key(if space { NavKey::Space } else { NavKey::Control }, down);
            show_camera(&app, &s);
        });
    }
    {
        // Shift from winit's modifier state, which sees every release that
        // Slint's key events miss (`zyme_canvas::keys::ShiftKey`).
        let studio = Rc::clone(&studio);
        zyme_canvas::keys::follow_winit_shift(app.window(), move |held| studio.borrow_mut().canvas.shift.set(held));
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_keys_lost(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.canvas.hand.drop_keys();
            s.canvas.shift.lost();
            show_camera(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_layer_chosen(move |row| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.canvas.stroking() {
                return;
            }
            // Rows are top first; layers bottom first.
            let count = s.canvas.piece.doc.layers.len();
            if let Some(index) = usize::try_from(row).ok().filter(|&row| row < count).map(|row| count - 1 - row) {
                s.canvas.piece.choose(index);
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
            s.canvas.piece.set_blend(blend);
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
    use image::RgbaImage;
    use zyme_canvas::piece::Piece;

    fn studio_with_a_layer() -> Studio {
        let mut studio = Studio::new(None);
        studio.canvas.piece.place("test".to_owned(), RgbaImage::from_pixel(200, 200, image::Rgba([90, 90, 90, 255])), "test.png".to_owned());
        studio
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
        studio.canvas.piece.place("old".to_owned(), piece::fit(pixels), drawn.derived_from);
        assert_eq!(studio.canvas.piece.doc.layers.len(), 1);
        assert_eq!(studio.canvas.piece.doc.layers[0].props.derived_from.as_deref(), Some(path.to_str().expect("utf-8")));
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
        studio.choose_tool(Tool::Erase);
        let budget = Tool::Erase.budget().unwrap_or_default();
        for _ in 0..budget {
            stroke(&mut studio, (800.0, 1000.0), (820.0, 1000.0));
        }
        assert_eq!(studio.canvas.budget.left(Tool::Erase), Some(0));
        studio.press(800.0, 1000.0);
        assert!(!studio.canvas.stroking());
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
                studio.canvas.camera.set_view(900.0, 800.0);
                studio.choose_tool(tool);
                if pressing {
                    let (x, y) = studio.canvas.piece.layer().map_or((0.0, 0.0), |layer| (layer.props.x as f32, layer.props.y as f32));
                    studio.press(x, y);
                }
                let left = Tool::ALL.map(|tool| studio.canvas.budget.left(tool));
                let imports = studio.canvas.budget.imports();
                studio.canvas.piece.redraw();
                let before = studio.canvas.piece.flat().clone();
                for text in texts {
                    for (shift, command) in [(false, false), (true, false), (false, true), (true, true)] {
                        let press = zyme_canvas::keys::KeyPress { text: text.into(), shift, command, ..Default::default() };
                        let context = studio.context(false, false);
                        if let Some(action) = keys::dispatch(&press, context) {
                            studio.key(action);
                        }
                    }
                }
                studio.canvas.hand.drop_keys();
                studio.canvas.piece.redraw();
                assert_eq!(Tool::ALL.map(|tool| studio.canvas.budget.left(tool)), left, "{}", tool.name());
                assert_eq!(studio.canvas.budget.imports(), imports);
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

    /// The preview stands in the layer while the node is dragged, so a save
    /// then would keep it: Save waits for the release.
    #[test]
    fn save_waits_for_a_warp_to_land() {
        let mut studio = studio_at_zoom(0.4);
        let (x, y) = studio.canvas.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
        studio.press(x, y);
        assert_eq!(studio.key(Action::Save), Then::Save(false), "a node taken but not dragged");
        studio.canvas.moved(x - 30.0, y - 30.0);
        studio.canvas.frame();
        assert_eq!(studio.key(Action::Save), Then::Nothing);
        assert_eq!(studio.key(Action::SaveAs), Then::Nothing);
        studio.release();
        assert_eq!(studio.key(Action::Save), Then::Save(false));
    }
}
