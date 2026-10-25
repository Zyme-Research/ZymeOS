//! Z: the master canvas app (`apps/z.md`). Every tool the canvas has, with no
//! limits attached: Move (with its resize handles), Blur, Noise, Erase,
//! Smudge and Warp, the five blend modes, undo and redo (the canvas's switch,
//! on here: Mod + Z, Mod + Shift + Z), and pictures brought in two ways,
//! at random from its input folder (Import, I, as Promise does) or chosen
//! (Open image…, Mod + O, through Files' picker). Save and Save As write
//! `.zyme` with each layer's lineage. Its folders are its own entry in the
//! central `io.json` (`z`).
//!
//! The canvas is `zyme-canvas` (`Canvas<Kind>`, no budget): the camera, the
//! layers and their flatten, the brushes, warp, resizing, the keys and the
//! gestures; on screen it's `@zyme/canvas.slint`, filled by
//! `canvas_glue!`, both shared with Promise so the feel can't drift. Z adds
//! its window (`ui/app.slint`), its letters (`tools`) and its key table
//! (`keys`).

mod keys;
mod tools;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use futures_channel::oneshot;
use image::RgbaImage;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use zyme_canvas::{Canvas, Cap, Kind, Pressed, piece};
use zyme_format::Blend;
use zyme_io::{AppIo, Config, Draw, Drawn};

use keys::{Action, Context};

slint::include_modules!();

// The canvas on screen: `redraw`, the `show_*`, `ask_frame`, `key_press`
// and `wire_canvas`, shared with Promise.
zyme_canvas::canvas_glue!(App, Studio);

/// The blend modes, in the order of the panel's buttons.
const BLENDS: [Blend; 5] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Darken, Blend::Lighten];

/// Z's name in the central input/output config.
const SLUG: &str = "z";

/// What Open image… offers: what the canvas reads (`piece::read`), a
/// `.zyme` piece flattened.
const OPENS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "zyme"];

/// How often a change to the config made elsewhere is looked for: the
/// tick Files follows it on.
const TICK: Duration = Duration::from_secs(1);

struct Studio {
    /// The piece, the camera, the tool in hand and the gesture. No budget,
    /// and undo on.
    canvas: Canvas<Kind>,
    /// Its entry in `io.json`: where Import draws from and where Save opens.
    /// `None` without a home folder.
    io: Option<AppIo>,
    draw: Draw,
    /// A picture is being chosen or read: one at a time.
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
    Open,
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
            canvas: Canvas::new(&tools::ALL, zyme_canvas::Unlimited).with_undo(Cap::DEFAULT),
            io,
            draw: Draw::new(),
            importing: false,
            asking_where: false,
            confirm_new: false,
            status: String::new(),
        }
    }

    /// A press in the view at the screen point (`x`, `y`): a pan, a brush
    /// resize, or the tool's (`Canvas::pointer_down`).
    fn pointer_down(&mut self, x: f32, y: f32, control: bool) {
        if let Some(pressed) = self.canvas.pointer_down(x, y, control) {
            self.pressed(pressed);
        }
    }

    /// A press on the canvas at (`x`, `y`), for the tool in hand.
    #[cfg(test)]
    fn press(&mut self, x: f32, y: f32) -> Pressed {
        let pressed = self.canvas.press(x, y);
        self.pressed(pressed);
        pressed
    }

    /// A press reached the tool: it says why nothing started. Nothing is
    /// ever spent here.
    fn pressed(&mut self, pressed: Pressed) {
        self.confirm_new = false;
        self.status = match pressed {
            Pressed::NoLayer => "Import or open a picture first.".to_owned(),
            Pressed::Started | Pressed::Missed | Pressed::Spent => String::new(),
        };
    }

    /// Takes `tool` in hand, unless a gesture is under way.
    fn choose_tool(&mut self, tool: Kind) -> bool {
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
    /// for the window.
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
            Action::Open => Then::Open,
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
    fn draw(&mut self) -> Result<Option<Drawn>, String> {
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

    /// A picture read from `from` (drawn or chosen) lands as the top layer,
    /// named after its file, its path as its lineage. True when it's the
    /// first of the piece, which starts it from a fit.
    fn land(&mut self, from: &Drawn, read: Result<RgbaImage, String>) -> bool {
        self.importing = false;
        let name = from.path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        match read {
            Ok(pixels) => {
                // A fallback note from the draw stays; anything else clears.
                self.canvas.piece.place(name, pixels, from.derived_from.clone());
                if self.canvas.piece.doc.layers.len() == 1 {
                    self.canvas.camera.fit();
                    return true;
                }
            }
            Err(e) => self.status = format!("Couldn't read {name}: {e}"),
        }
        false
    }

    fn new_piece(&mut self) {
        if self.canvas.piece.unsaved && !self.confirm_new {
            self.confirm_new = true;
            self.status = "This piece isn't saved. New again to start over.".to_owned();
            return;
        }
        self.canvas.clear();
        self.confirm_new = false;
        self.status = String::new();
    }
}

/// What a chosen file records as its lineage: its path, as a drawn one does.
fn chosen(path: PathBuf) -> Drawn {
    let derived_from = path.to_string_lossy().into_owned();
    Drawn { path, derived_from }
}

/// Puts everything but the canvas on screen.
fn show(app: &App, studio: &Studio) {
    let tools: Vec<ToolButton> = tools::ALL
        .iter()
        .map(|&tool| ToolButton {
            name: tools::name(tool).into(),
            key: tools::key(tool).into(),
            active: tool == studio.canvas.tool(),
        })
        .collect();
    app.set_tools(ModelRc::new(VecModel::from(tools)));
    app.set_tool_name(tools::name(studio.canvas.tool()).into());
    show_tool(app, &studio.canvas);
    app.set_blur(studio.canvas.tool() == Kind::Blur);
    let settings = studio.canvas.settings();
    app.set_softness(settings.softness);
    app.set_strength(settings.strength);
    app.set_radius(settings.radius);
    app.set_can_import(!studio.importing);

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
    show_lattice(app, &studio.canvas);
    show_grips(app, &studio.canvas);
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

fn blend_name(blend: Blend) -> &'static str {
    match blend {
        Blend::Normal => "normal",
        Blend::Multiply => "multiply",
        Blend::Screen => "screen",
        Blend::Darken => "darken",
        Blend::Lighten => "lighten",
    }
}

/// Import: draws a picture from the input folder at random, then loads it.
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
    load(app, studio, drawn);
}

/// Open image…: asks Files' picker for a picture, then loads it.
fn open_image(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        let mut s = studio.borrow_mut();
        if s.importing {
            return;
        }
        s.importing = true;
        show(app, &s);
    }
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let picked = zyme_app::pick_file("Open an image", "Images", &OPENS).await;
        let Some(app) = app.upgrade() else { return };
        match picked {
            Some(path) => load(&app, &studio, chosen(path)),
            None => {
                let mut s = studio.borrow_mut();
                s.importing = false;
                show(&app, &s);
            }
        }
    });
}

/// Reads and scales a picture on a thread of its own (a `.zyme` piece
/// flattened), and drops it in as the top layer.
fn load(app: &App, studio: &Rc<RefCell<Studio>>, from: Drawn) {
    let (send, receive) = oneshot::channel();
    let path = from.path.clone();
    std::thread::spawn(move || {
        let read = piece::read(&path).map(piece::fit);
        let _ = send.send(read);
    });
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let read = receive.await.unwrap_or_else(|_| Err("the reader stopped".to_owned()));
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        if s.land(&from, read) {
            show_camera(&app, &s.canvas);
        }
        redraw(&app, &mut s.canvas);
        show(&app, &s);
    });
}

/// Save saves in place once the piece has somewhere to go, and asks where
/// the first time, offering `untitled.zyme` in the output folder. Save As
/// (`ask`) always asks, offering where it is now; the piece then belongs to
/// the new place.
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

fn finish_save(app: &App, studio: &mut Studio, result: Result<PathBuf, String>) {
    studio.status = match result {
        Ok(path) => format!("Saved {}", path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())),
        Err(e) => format!("Couldn't save: {e}"),
    };
    show(app, studio);
}

/// Asks for a folder and sets it as the input (`input`) or the output, in
/// `io.json` at once.
fn choose_folder(app: &App, studio: &Rc<RefCell<Studio>>, input: bool) {
    let title = if input { "Z draws from" } else { "Z saves to" };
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
    let state = app.global::<CanvasState>();
    state.set_canvas_width(piece::WIDTH as i32);
    state.set_canvas_height(piece::HEIGHT as i32);
    app.set_mod_name(zyme_canvas::keys::MOD.into());
    let rows: Vec<KeyRow> = keys::sheet().into_iter().map(|(keys, what)| KeyRow { keys: keys.into(), what: what.into() }).collect();
    app.set_key_rows(ModelRc::new(VecModel::from(rows)));
    // Joining adds Z's entry at the defaults the first time, and makes its
    // folders.
    let (io, error) = match Config::open() {
        Some(config) => {
            let (io, error) = config.join(SLUG, true);
            (Some(io), error.map(|e| format!("Settings: {e}")))
        }
        None => (None, Some("No home folder: nothing to import.".to_owned())),
    };
    let studio = Rc::new(RefCell::new(Studio::new(io)));
    if let Some(e) = error {
        eprintln!("zyme-z: {e}");
        studio.borrow_mut().status = e;
    }
    {
        let mut s = studio.borrow_mut();
        redraw(&app, &mut s.canvas);
        show(&app, &s);
        show_camera(&app, &s.canvas);
    }

    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_tool_chosen(move |index| {
            let (Some(app), Some(tool)) = (weak.upgrade(), tools::from_index(index)) else { return };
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
                    redraw(&app, &mut s.canvas);
                    show(&app, &s);
                    show_camera(&app, &s.canvas);
                    show_size(&app, &s.canvas);
                }
                then
            };
            match then {
                Then::Import => import(&app, &studio),
                Then::Open => open_image(&app, &studio),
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
            let size = app.global::<CanvasState>().get_size();
            let settings = s.canvas.settings_mut();
            settings.size = size;
            settings.softness = app.get_softness();
            settings.strength = app.get_strength();
            settings.radius = app.get_radius();
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        state.on_pressed(move |x, y, control| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.pointer_down(x, y, control);
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &s.canvas);
            show_size(&app, &s.canvas);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        state.on_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.canvas.pointer_up();
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &s.canvas);
            show_size(&app, &s.canvas);
        });
    }
    // The view's own callbacks (a drag's move, zoom, its size, the
    // navigation keys going up, focus loss) and Shift from winit.
    wire_canvas(&app, &studio);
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
        app.on_open_image(move || {
            if let Some(app) = weak.upgrade() {
                open_image(&app, &studio);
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
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &s.canvas);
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
    // Z) shows within a second. One stat a second when nothing changed.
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
mod tests;
