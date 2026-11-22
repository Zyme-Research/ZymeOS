//! Deck's window ([322]): the canvas on `zyme-canvas` through
//! `canvas_glue!`, the panel and the deck dock, all filled from the
//! library's `Studio`, which holds the session and the card in hand. The
//! window only passes on what the user did, runs the work the studio asks
//! for on a thread of its own, and shows what the studio says; it never
//! names a card. `zyme-deck --deal [SEED]` plays a whole session with the
//! rules alone in a terminal, and never initialises Slint.
//!
//! It opens on the opening page ([356], `zyme_deck::opening`), Zyme Draw's
//! Setup: the folders, the card faces, and Begin session, which deals the
//! opening grid. "← setup" in the panel goes back to it. Its Deck editor
//! button opens the deck editor over it ([357], `zyme_deck::editor`).
//! Once the Coda lands, the Plinth covers the canvas ([358]): the finished
//! piece, flat, with C to leaf back through its states and Enter to start
//! a new composition.
//!
//! `--screenshot FILE [--after S] [--steps N]` (Z's, Gallery's and
//! Terminal's pattern) takes N of the obvious next steps (`step`: the
//! opening page's Begin, the first pictures taken, the deck drawn, a
//! beat's first choice), waits S
//! seconds, saves the window as a PNG and quits; with
//! `QT_QPA_PLATFORM=offscreen` it needs no display.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command as Process, ExitCode};
use std::rc::Rc;
use std::time::Duration;

use image::RgbaImage;
use slint::{ComponentHandle, Image, Model, ModelRc, SharedPixelBuffer, SharedString, VecModel};
use zyme_canvas::keys::{self as canvas_keys, CanvasKey};
use zyme_deck::card::{Control, Input};
use zyme_deck::editor::Saved;
use zyme_deck::opening::{self, Field};
use zyme_deck::registry::Kit;
use zyme_deck::studio::{Face, SLUG, Studio, Work};
use zyme_deck::{faces, text};
use zyme_io::Config;

slint::include_modules!();

zyme_canvas::canvas_glue!(App, Studio);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--deal") {
        return deal(args.get(1));
    }
    let shot = match Shot::from(&args) {
        Ok(shot) => shot,
        Err(e) => {
            eprintln!("zyme-deck: {e}");
            return ExitCode::FAILURE;
        }
    };
    match run(shot) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("zyme-deck: {err}");
            ExitCode::FAILURE
        }
    }
}

/// `--deal [SEED]`: a session played at random, printed. With no seed, a
/// new one each time (and printed, so it can be dealt again).
fn deal(seed: Option<&String>) -> ExitCode {
    let seed = match seed.map(|seed| seed.parse::<u64>()) {
        None => fastrand::u64(..),
        Some(Ok(seed)) => seed,
        Some(Err(_)) => {
            eprintln!("zyme-deck: usage: zyme-deck --deal [SEED], SEED a whole number");
            return ExitCode::FAILURE;
        }
    };
    print!("{}", text::play(seed));
    ExitCode::SUCCESS
}

/// `--screenshot FILE [--after S] [--steps N]`.
struct Shot {
    path: PathBuf,
    after: Duration,
    steps: usize,
}

impl Shot {
    fn from(args: &[String]) -> Result<Option<Shot>, String> {
        let value = |flag: &str| args.iter().position(|arg| arg == flag).and_then(|at| args.get(at + 1));
        let Some(path) = value("--screenshot") else {
            return Ok(None);
        };
        let after = match value("--after") {
            Some(seconds) => seconds.parse::<f64>().map_err(|_| "--after takes seconds")?,
            None => 1.0,
        };
        let steps = match value("--steps") {
            Some(steps) => steps.parse::<usize>().map_err(|_| "--steps takes a whole number")?,
            None => 0,
        };
        Ok(Some(Shot { path: PathBuf::from(path), after: Duration::from_secs_f64(after), steps }))
    }
}

fn run(shot: Option<Shot>) -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    // Joining adds Deck's entry at the defaults the first time, and makes
    // its folders.
    let (io, error) = match Config::open() {
        Some(config) => {
            let (io, error) = config.join(SLUG, true);
            (Some(io), error.map(|e| format!("Settings: {e}")))
        }
        None => (None, None),
    };
    let mut studio = Studio::new(io, fastrand::u64(..), Kit::default());
    if let Some(e) = error {
        eprintln!("zyme-deck: {e}");
        studio.notice = e;
    }
    // Deck starts on the opening page, as Zyme Draw starts on Setup.
    studio.open_setup();
    let studio = Rc::new(RefCell::new(studio));
    wire(&app, &studio);
    show(&app, &studio.borrow());

    if let Some(shot) = shot {
        screenshot(&app, shot);
    }
    app.run()
}

/// After the steps and the wait, the window to a PNG, then quit.
fn screenshot(app: &App, shot: Shot) {
    // A try at most every this often, so the work a step asked for (a
    // grid's tiles, the pictures taken) is back before the next.
    const PACE: Duration = Duration::from_millis(1200);
    let Shot { path, after, steps } = shot;
    // Tries left: a step waiting on a worker is tried again, up to this.
    let tries = steps * 4 + 4;
    let weak = app.as_weak();
    slint::Timer::single_shot(PACE, move || pace(weak, steps, tries, path, after));

    fn pace(weak: slint::Weak<App>, steps: usize, tries: usize, path: PathBuf, after: Duration) {
        let Some(app) = weak.upgrade() else { return };
        if steps > 0 && tries > 0 {
            let left = if step(&app) { steps - 1 } else { steps };
            let finished = app.get_phase_title() == "FINISHED" && !app.get_deck_enabled();
            let steps = if finished { 0 } else { left };
            slint::Timer::single_shot(PACE, move || pace(weak, steps, tries - 1, path, after));
            return;
        }
        slint::Timer::single_shot(after, move || {
            // A snapshot paints, and painting runs timers: not from inside one.
            let _ = slint::spawn_local(async move {
                if let Some(app) = weak.upgrade() {
                    match save(&app, &path) {
                        Ok(()) => println!("{}", path.display()),
                        Err(e) => eprintln!("zyme-deck: screenshot: {e}"),
                    }
                }
                let _ = slint::quit_event_loop();
            });
        });
    }
}

fn save(app: &App, path: &std::path::Path) -> Result<(), String> {
    let shot = app.window().take_snapshot().map_err(|e| e.to_string())?;
    let pixels = RgbaImage::from_raw(shot.width(), shot.height(), shot.as_bytes().to_vec())
        .ok_or("the snapshot had the wrong size")?;
    pixels.save(path).map_err(|e| e.to_string())
}

/// The obvious next thing, through the window's own callbacks, as a
/// person would do it: a grid's first pictures taken and confirmed, a
/// choice's first button (the Coda's last, accepting it), a card's first
/// card or button, then the deck. False once the piece is finished.
fn step(app: &App) -> bool {
    if app.get_opening() {
        app.invoke_begin();
        return !app.get_opening();
    }
    if app.get_grid_open() {
        if !app.get_grid_ready() {
            app.invoke_tile_clicked(0);
            if !app.get_grid_ready() {
                app.invoke_tile_clicked(1);
            }
        }
        app.invoke_grid_confirmed();
        return true;
    }
    let choices = app.get_choices().row_count();
    if app.get_deck_enabled() {
        app.invoke_deck_pressed();
        return true;
    }
    if choices > 0 {
        if app.get_phase_title() == "FINISHED" {
            return false;
        }
        app.invoke_choice(choices as i32 - 1);
        return true;
    }
    // A card's own choice: the first card offered, or the first button.
    let rows = app.get_controls();
    if let Some(row) = rows.iter().position(|row| row.kind == 4 || row.kind == 3) {
        app.invoke_control_chosen(row as i32, 0);
        return true;
    }
    false
}

/// The work the studio asked for, done on a thread of its own, its
/// result handed back and shown. In the tests it's done at once, so a
/// session runs start to end without an event loop.
fn perform(app: &App, studio: &Rc<RefCell<Studio>>, work: Option<Work>) {
    let Some(work) = work else { return };
    if cfg!(test) {
        let done = work.run();
        let mut s = studio.borrow_mut();
        s.finish(done);
        redraw(app, &mut s.canvas);
        show(app, &s);
        return;
    }
    let (send, receive) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = send.send(work.run());
    });
    let (weak, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let Ok(done) = receive.await else { return };
        let Some(app) = weak.upgrade() else { return };
        let mut s = studio.borrow_mut();
        s.finish(done);
        redraw(&app, &mut s.canvas);
        show(&app, &s);
        show_camera(&app, &mut s.canvas);
    });
}

/// Hooks every callback up: the canvas's, the panel's, the dock's and
/// the keys'.
fn wire(app: &App, studio: &Rc<RefCell<Studio>>) {
    // The mark at about the size it's drawn (twice, for a dense screen):
    // scaled once here, smoothly, rather than 1000 px wide on every paint.
    let mark = image::load_from_memory(faces::BACK_MARK)
        .map(|mark| picture(&mark.resize(240, 240, image::imageops::FilterType::Lanczos3).to_rgba8()))
        .unwrap_or_default();
    app.set_back_mark(mark);
    {
        let s = &mut studio.borrow_mut();
        redraw(app, &mut s.canvas);
        show_camera(app, &mut s.canvas);
    }
    // Every action that may ask for work: done, shown, and the work run.
    let act = |app: &App, studio: &Rc<RefCell<Studio>>, act: &dyn Fn(&mut Studio) -> Option<Work>| {
        let work = {
            let mut s = studio.borrow_mut();
            let work = act(&mut s);
            redraw(app, &mut s.canvas);
            show(app, &s);
            show_camera(app, &mut s.canvas);
            work
        };
        perform(app, studio, work);
    };
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_deck_pressed(move || {
            let Some(app) = weak.upgrade() else { return };
            act(&app, &studio, &|s| s.draw_pressed());
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_choice(move |index| {
            let (Some(app), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else { return };
            act(&app, &studio, &|s| s.choose(index));
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_tile_clicked(move |index| {
            let (Some(app), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else { return };
            act(&app, &studio, &|s| {
                s.tile(index);
                None
            });
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_grid_confirmed(move || {
            let Some(app) = weak.upgrade() else { return };
            act(&app, &studio, &|s| s.confirm_grid());
        });
    }
    {
        // A slider dragged: live, the canvas only. The panel is shown again
        // at the release, so the slider under the hand isn't remade.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_control_slid(move |row, value| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            let Some(key) = key_of(&s, row) else { return };
            s.control(Input::Slide { key, value });
            redraw(&app, &mut s.canvas);
            show_size(&app, &s.canvas);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_control_released(move |row| {
            let Some(app) = weak.upgrade() else { return };
            let key = key_of(&studio.borrow(), row);
            let Some(key) = key else { return };
            act(&app, &studio, &|s| s.control(Input::Release { key }));
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_control_chosen(move |row, option| {
            let (Some(app), Ok(option)) = (weak.upgrade(), usize::try_from(option)) else { return };
            let key = key_of(&studio.borrow(), row);
            let Some(key) = key else { return };
            act(&app, &studio, &|s| s.control(Input::Choose { key, option }));
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_undo(move |redo| {
            let Some(app) = weak.upgrade() else { return };
            act(&app, &studio, &|s| {
                s.undo(redo);
                None
            });
        });
    }
    {
        // Every key-down in the window, through the one dispatcher.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_dispatch(move |mut press| {
            let Some(app) = weak.upgrade() else { return false };
            let command = {
                let s = studio.borrow();
                // Shift is the canvas's own, never Slint's (`zyme_canvas::keys::HeldKey`).
                press.shift = s.canvas.shift.held();
                dispatch(&key_press(press), &s)
            };
            let Some(command) = command else { return false };
            act(&app, &studio, &|s| match command {
                Command::Canvas(key) => {
                    s.canvas.key(key);
                    None
                }
                Command::Draw => s.draw_pressed(),
                Command::ClearGrid => {
                    s.clear_grid();
                    None
                }
                Command::ConfirmGrid => s.confirm_grid(),
                Command::Letter(letter) => s.control(Input::Key(letter)),
                Command::Begin => s.begin(),
                Command::NewComposition => s.new_composition(),
                Command::Leaf => {
                    s.leaf();
                    None
                }
            });
            true
        });
    }
    {
        // Open output folder, beside the Plinth: Files on the folder the
        // piece was written into.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_open_output(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(folder) = studio.borrow().saved_folder() else { return };
            let Err(e) = open_in_files(&folder) else { return };
            let mut s = studio.borrow_mut();
            s.notice = format!("Couldn't open Files: {e}");
            show(&app, &s);
        });
    }
    wire_opening(app, studio);
    wire_editor(app, studio);
    let state = app.global::<CanvasState>();
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        state.on_pressed(move |x, y, control| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.before_press();
            s.canvas.pointer_down(x, y, control);
            redraw(&app, &mut s.canvas);
            show_camera(&app, &mut s.canvas);
            show_size(&app, &s.canvas);
            show_grips(&app, &s.canvas);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        state.on_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.canvas.pointer_up();
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &mut s.canvas);
        });
    }
    {
        // A double-click with Move picks the placed picture under it.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        state.on_double_clicked(move |x, y| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            let before = s.canvas.piece.current();
            if s.canvas.double_click(x, y) {
                s.after_pick(before);
                redraw(&app, &mut s.canvas);
                show(&app, &s);
            }
        });
    }
    // The view's own callbacks (a drag's move, zoom, its size, the
    // navigation keys going up, focus loss) and Shift and Alt held.
    wire_canvas(app, studio);
}

/// The key of the panel's row `row`, as the studio shows it now.
fn key_of(studio: &Studio, row: i32) -> Option<&'static str> {
    let row = usize::try_from(row).ok()?;
    studio.panel().controls.get(row).and_then(Control::key)
}

/// What a key asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Command {
    Canvas(CanvasKey),
    /// Enter: the deck, as its button.
    Draw,
    ClearGrid,
    ConfirmGrid,
    /// A letter for the card in hand (the mask grammar's W, E, R).
    Letter(char),
    /// Enter on the opening page: Begin session, as Zyme Draw's form
    /// submits.
    Begin,
    /// Enter on the Plinth: Start a new composition.
    NewComposition,
    /// C on the Plinth: the next earlier state, or the piece again.
    Leaf,
}

/// The one dispatcher: a grid's keys while one is open, then the canvas's
/// gesture, history and navigation, then the deck's Enter and the card's
/// letters.
fn dispatch(press: &canvas_keys::KeyPress, studio: &Studio) -> Option<Command> {
    use slint::platform::Key;
    if press.typing || press.alt {
        return None;
    }
    // The deck editor has no keys, as Zyme Draw's has none: Enter there is
    // never Begin.
    if studio.editor.is_some() {
        return None;
    }
    if studio.opening.is_some() {
        return (press.is(Key::Return) && !press.repeat).then_some(Command::Begin);
    }
    if let Some(grid) = &studio.grid {
        // Esc puts the picks back. Enter takes a card's picture, never the
        // opening's two: that choice stays click-only.
        if press.is(Key::Escape) {
            return Some(Command::ClearGrid);
        }
        if press.is(Key::Return) && !grid.opening {
            return Some(Command::ConfirmGrid);
        }
        return None;
    }
    // The Plinth's keys, as Zyme Draw's: Enter starts a new composition,
    // C (with no Ctrl or Alt) leafs. The canvas under it takes none.
    if studio.plinth().is_some() {
        if press.is(Key::Return) && !press.command && !press.repeat {
            return Some(Command::NewComposition);
        }
        return (!press.command && press.text.eq_ignore_ascii_case("c")).then_some(Command::Leaf);
    }
    let brush = studio.tool().is_some_and(zyme_canvas::Kind::sized);
    if let Some(key) = canvas_keys::gesture(press, studio.canvas.pressing(), brush)
        .or_else(|| canvas_keys::history(press))
        .or_else(|| canvas_keys::navigation(press))
    {
        return Some(Command::Canvas(key));
    }
    if press.is(Key::Return) && !press.command && !press.repeat {
        return Some(Command::Draw);
    }
    let mut chars = press.text.chars();
    match (chars.next(), chars.next()) {
        (Some(letter), None) if letter.is_ascii_alphabetic() && !press.command => {
            Some(Command::Letter(letter.to_ascii_lowercase()))
        }
        _ => None,
    }
}

thread_local! {
    /// The faces decoded, by id and copy, and the grid's tiles as they
    /// were last made (by its version): decoded once, not at every show.
    static FACES: RefCell<HashMap<(&'static str, u32), Image>> = RefCell::new(HashMap::new());
    /// The set the faces in `FACES` came from: a new one empties it.
    static FACE_SET: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static TILES: RefCell<(u64, usize, Vec<Image>)> = const { RefCell::new((u64::MAX, 0, Vec::new())) };
    /// The Plinth's plate and the finished piece as they were last made, by
    /// the Plinth's version (and the plate's view): made once, not at every
    /// show.
    static PLINTH: RefCell<Option<(PlinthKey, Image)>> = const { RefCell::new(None) };
    static FINISHED: RefCell<Option<(PlinthKey, Image)>> = const { RefCell::new(None) };
}

type PlinthKey = (u64, Option<usize>);

/// `pixels` as an image, from `cache` while `key` is the one it was made
/// for.
fn cached(
    cache: &'static std::thread::LocalKey<RefCell<Option<(PlinthKey, Image)>>>,
    key: PlinthKey,
    pixels: &RgbaImage,
) -> Image {
    cache.with(|made| {
        let mut made = made.borrow_mut();
        if let Some((at, image)) = &*made
            && *at == key
        {
            return image.clone();
        }
        let image = picture(pixels);
        *made = Some((key, image.clone()));
        image
    })
}

fn picture(pixels: &RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height()))
}

/// The width a face is kept at: twice the dock's card, so it stays sharp on
/// a dense screen, scaled once, smoothly, rather than from 745 px at every
/// paint.
const FACE_WIDTH: u32 = 200;

fn small_face(bytes: &[u8]) -> Image {
    let height = FACE_WIDTH * faces::HEIGHT / faces::WIDTH;
    image::load_from_memory(bytes)
        .map(|face| picture(&face.resize(FACE_WIDTH, height, image::imageops::FilterType::Lanczos3).to_rgba8()))
        .unwrap_or_default()
}

/// A card's face, or none (its name shows on the frame): the active set's,
/// else the built-in one.
fn face(id: &'static str, variant: u32) -> Image {
    let set = FACE_SET.with(|set| set.borrow().clone());
    FACES.with(|faces| {
        faces
            .borrow_mut()
            .entry((id, variant))
            .or_insert_with(|| faces::face_in(set.as_deref(), id, variant).map(|f| small_face(&f)).unwrap_or_default())
            .clone()
    })
}

/// The faces are worn from `set` from now on.
fn wear(set: Option<&PathBuf>) {
    let changed = FACE_SET.with(|worn| {
        let mut worn = worn.borrow_mut();
        let changed = worn.as_ref() != set;
        if changed {
            *worn = set.cloned();
        }
        changed
    });
    if changed {
        FACES.with(|faces| faces.borrow_mut().clear());
    }
}

fn strings(items: &[String]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(items.iter().map(SharedString::from).collect::<Vec<_>>()))
}

/// Everything the studio says, on screen.
fn show(app: &App, studio: &Studio) {
    wear(studio.face_set.as_ref());
    show_opening(app, studio);
    show_editor(app, studio);
    let panel = studio.panel();
    app.set_phase_title(panel.title.into());
    app.set_progress(panel.progress.into());
    app.set_hint(panel.hint.into());
    let rows: Vec<ControlRow> = panel.controls.iter().map(control_row).collect();
    app.set_controls(ModelRc::new(VecModel::from(rows)));
    app.set_choices(strings(&panel.choices));
    app.set_show_undo(panel.undo);
    app.set_saved_path(panel.saved.as_ref().map(|path| path.display().to_string()).unwrap_or_default().into());
    app.set_can_undo(studio.canvas.piece.can_undo());
    app.set_can_redo(studio.canvas.piece.can_redo());
    app.set_notice(studio.notice.as_str().into());

    let dock = studio.dock();
    let shown = |face: Option<Face>| {
        face.map_or_else(|| (Image::default(), SharedString::new()), |f| (self::face(f.id, f.variant), f.name.into()))
    };
    app.set_face_shown(dock.face.is_some());
    let (image, name) = shown(dock.face);
    app.set_face(image);
    app.set_face_name(name);
    app.set_top_shown(dock.top.is_some());
    let (image, name) = shown(dock.top);
    app.set_top_face(image);
    app.set_top_name(name);
    app.set_deck_count(dock.count.into());
    app.set_deck_hint(dock.hint.into());
    app.set_deck_action(dock.action.into());
    app.set_deck_enabled(dock.enabled);
    app.set_delay_held(dock.delay_held);
    app.set_deals(dock.deals as i32);

    match studio.grid_view() {
        None => app.set_grid_open(false),
        Some(grid) => {
            app.set_grid_open(true);
            app.set_grid_title(grid.title.into());
            app.set_grid_hint(grid.hint.into());
            app.set_grid_foot(grid.foot.into());
            app.set_grid_confirm(grid.confirm.into());
            app.set_grid_ready(grid.ready);
            app.set_grid_columns(grid.columns as i32);
            app.set_grid_rows(grid.rows as i32);
            let images = TILES.with(|tiles| {
                let mut tiles = tiles.borrow_mut();
                if tiles.0 != grid.version || tiles.1 != grid.tiles.len() {
                    let made = grid.tiles.iter().map(|(thumb, _)| thumb.map(picture).unwrap_or_default()).collect();
                    *tiles = (grid.version, grid.tiles.len(), made);
                }
                tiles.2.clone()
            });
            let tiles: Vec<Tile> = images
                .into_iter()
                .zip(&grid.tiles)
                .map(|(image, (_, badge))| Tile { image, badge: (*badge).into() })
                .collect();
            app.set_tiles(ModelRc::new(VecModel::from(tiles)));
        }
    }
    show_plinth(app, studio, panel.saved.is_some());
    show_tool(app, &studio.canvas);
    if studio.tool().is_none() {
        // Nothing in hand works the canvas: no ring.
        app.global::<CanvasState>().set_brush(false);
    }
    show_grips(app, &studio.canvas);
    show_lattice(app, &studio.canvas);
}

/// The Plinth over the canvas once the Coda has landed, and the finished
/// piece's thumbnail in the panel once it's `saved`.
fn show_plinth(app: &App, studio: &Studio, saved: bool) {
    let Some(plinth) = studio.plinth() else {
        app.set_plinth_open(false);
        app.set_plinth_piece(Image::default());
        app.set_saved_thumb(Image::default());
        PLINTH.with(|made| made.borrow_mut().take());
        FINISHED.with(|made| made.borrow_mut().take());
        return;
    };
    app.set_plinth_open(true);
    app.set_plinth_caption(plinth.caption.into());
    app.set_plinth_piece(cached(&PLINTH, (plinth.version, plinth.view), plinth.plate));
    let thumb = cached(&FINISHED, (plinth.version, None), plinth.finished);
    app.set_saved_thumb(if saved { thumb } else { Image::default() });
}

/// `zyme-files` on `folder`, as Nodes opens one: the one beside this
/// executable (`/usr/bin` when installed, `target/debug` in development),
/// or else wherever `PATH` finds it. Waited for on a thread of its own, so
/// it's never left a zombie.
fn open_in_files(folder: &Path) -> io::Result<()> {
    let name = format!("zyme-files{}", std::env::consts::EXE_SUFFIX);
    let program = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)))
        .filter(|sibling| sibling.is_file())
        .unwrap_or_else(|| PathBuf::from(name));
    let mut child = Process::new(program).arg(folder).spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

fn control_row(control: &Control) -> ControlRow {
    let mut row = ControlRow::default();
    match control {
        Control::Hint(text) => row.label = text.as_str().into(),
        Control::Slider { label, value, min, max, unit, .. } => {
            row.kind = 1;
            row.label = (*label).into();
            row.value = *value;
            row.minimum = *min;
            row.maximum = *max;
            row.unit = (*unit).into();
        }
        Control::Modes { options, chosen, .. } => {
            row.kind = 2;
            row.options = strings(options);
            row.chosen = *chosen as i32;
        }
        Control::Button { label, .. } => {
            row.kind = 3;
            row.label = label.as_str().into();
        }
        Control::Cards { cards, .. } => {
            row.kind = 4;
            let names: Vec<String> = cards.iter().map(|count| format!("{} ×{}", count.name, count.count)).collect();
            row.options = strings(&names);
            let faces: Vec<Image> = cards.iter().map(|count| face(count.id, 1)).collect();
            row.faces = ModelRc::new(VecModel::from(faces));
        }
    }
    row
}

/// The opening page's callbacks: the fields, Browse, the set, Begin, the
/// guide, and "← setup" back to it.
fn wire_opening(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        // Typing: the page's state only, and whether Begin can be pressed;
        // the field under the caret is never set again.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_opening_edited(move |field, text| {
            let (Some(app), Some(field)) = (weak.upgrade(), Field::from_index(field)) else { return };
            let mut s = studio.borrow_mut();
            s.edit(field, text.into());
            app.set_can_begin(s.opening.as_ref().is_some_and(opening::Opening::can_begin));
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_opening_browse(move |field| {
            let (Some(app), Some(field)) = (weak.upgrade(), Field::from_index(field)) else { return };
            let start = {
                let mut s = studio.borrow_mut();
                let Some(page) = &mut s.opening else { return };
                let typed = match field {
                    Field::Input => &page.input,
                    Field::Output => &page.output,
                    Field::Faces => &page.faces,
                };
                let start = opening::resolve(typed, std::env::home_dir().as_deref());
                if !page.browse(field) {
                    return;
                }
                start
            };
            show(&app, &studio.borrow());
            let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
            let _ = slint::spawn_local(async move {
                let title = field.title();
                let chosen = if start.is_dir() {
                    zyme_app::pick_folder_in(title, &start).await
                } else {
                    zyme_app::pick_folder(title).await
                };
                let Some(app) = weak.upgrade() else { return };
                studio.borrow_mut().picked(chosen);
                show(&app, &studio.borrow());
            });
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_faces_left(move || {
            let Some(app) = weak.upgrade() else { return };
            studio.borrow_mut().commit_faces();
            show(&app, &studio.borrow());
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_set_chosen(move |index| {
            let (Some(app), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else { return };
            studio.borrow_mut().choose_set(index);
            show(&app, &studio.borrow());
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_begin(move || {
            let Some(app) = weak.upgrade() else { return };
            let work = {
                let mut s = studio.borrow_mut();
                let work = s.begin();
                redraw(&app, &mut s.canvas);
                show(&app, &s);
                show_camera(&app, &mut s.canvas);
                work
            };
            perform(&app, &studio, work);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_back_to_setup(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.open_setup();
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &mut s.canvas);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_guide(move || {
            let Err(e) = zyme_app::docs::show(GUIDE) else { return };
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.notice = format!("Couldn't open Docs: {e}");
            show(&app, &s);
        });
    }
}

/// The guide the opening page opens: Deck's page on it, in Docs.
const GUIDE: &str = "deck/opening";

/// The opening page, as the studio has it; none of it while a session is
/// under way.
fn show_opening(app: &App, studio: &Studio) {
    let Some(page) = &studio.opening else {
        app.set_opening(false);
        return;
    };
    let home = std::env::home_dir();
    app.set_opening(true);
    app.set_input_text(page.input.as_str().into());
    app.set_output_text(page.output.as_str().into());
    app.set_faces_text(page.faces.as_str().into());
    app.set_input_placeholder(opening::placeholder(Field::Input, home.as_deref()).into());
    app.set_output_placeholder(opening::placeholder(Field::Output, home.as_deref()).into());
    app.set_faces_placeholder(opening::placeholder(Field::Faces, home.as_deref()).into());
    app.set_input_error(page.input_error.as_deref().unwrap_or_default().into());
    app.set_output_error(page.output_error.as_deref().unwrap_or_default().into());
    app.set_picking(page.picking.map_or(-1, Field::index));
    app.set_can_begin(page.can_begin());
    app.set_sets_shown(!page.sets.is_empty());
    let labels = page.set_labels();
    let chosen = page.set_index();
    let items: Vec<ZMenuItem> = labels
        .iter()
        .enumerate()
        .map(|(index, label)| ZMenuItem {
            id: index.to_string().into(),
            label: label.into(),
            enabled: true,
            checkable: true,
            checked: index == chosen,
            ..ZMenuItem::default()
        })
        .collect();
    app.set_set_items(ModelRc::new(VecModel::from(items)));
    app.set_set_labels(strings(&labels));
    app.set_set_index(chosen as i32);
    app.set_faces_empty(page.faces_empty());
    app.set_deck_line(studio.chosen.line().into());
}

/// The deck editor, as the studio has it, while it's open.
fn show_editor(app: &App, studio: &Studio) {
    let Some(editor) = &studio.editor else {
        app.set_editor_open(false);
        return;
    };
    app.set_editor_open(true);
    let rows: Vec<PoolRow> = editor
        .rows()
        .into_iter()
        .map(|row| PoolRow {
            face: face(row.id, 1),
            name: row.name.into(),
            description: row.description.into(),
            copies: row.copies as i32,
            deck_card: row.deck_card,
            unavailable: row.unavailable,
            can_add: row.can_add,
            can_remove: row.can_remove,
        })
        .collect();
    app.set_editor_rows(ModelRc::new(VecModel::from(rows)));
    app.set_editor_count(editor.count_line().into());
    app.set_editor_count_note(editor.count_note().into());
    app.set_editor_legal(editor.legal());
    app.set_editor_notice(editor.notice().into());
    let saved: Vec<String> = editor.decks.iter().map(Saved::label).collect();
    app.set_editor_saved(strings(&saved));
    app.set_editor_name(editor.name.as_str().into());
    app.set_editor_can_save(editor.can_save());
    app.set_editor_error(editor.save_error.as_deref().unwrap_or_default().into());
}

/// The deck editor's callbacks: its door, each of its controls, and its
/// two ways out, back and Use this deck.
fn wire_editor(app: &App, studio: &Rc<RefCell<Studio>>) {
    // Each one changes the studio, then shows what it says.
    let on = |act: fn(&mut Studio)| {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        move || {
            let Some(app) = weak.upgrade() else { return };
            act(&mut studio.borrow_mut());
            show(&app, &studio.borrow());
        }
    };
    app.on_open_editor(on(|s| s.open_editor(Vec::new())));
    app.on_editor_back(on(Studio::close_editor));
    app.on_editor_use(on(Studio::use_deck));
    app.on_editor_save(on(Studio::save_deck));
    app.on_editor_house(on(|s| {
        if let Some(editor) = &mut s.editor {
            editor.house();
        }
    }));
    let at = |act: fn(&mut Studio, usize)| {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        move |index: i32| {
            let (Some(app), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else { return };
            act(&mut studio.borrow_mut(), index);
            show(&app, &studio.borrow());
        }
    };
    app.on_editor_load(at(|s, index| {
        if let Some(editor) = &mut s.editor {
            editor.load(index);
        }
    }));
    app.on_editor_delete(at(Studio::delete_deck));
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_editor_step(move |index, more| {
            let (Some(app), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else { return };
            if let Some(editor) = &mut studio.borrow_mut().editor {
                editor.step(index, more);
            }
            show(&app, &studio.borrow());
        });
    }
    {
        // Typing: the name only, and whether Save deck can be pressed; the
        // field under the caret is never set again.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_editor_name_edited(move |text| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            let Some(editor) = &mut s.editor else { return };
            editor.name = text.into();
            app.set_editor_can_save(editor.can_save());
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_editor_guide(move || {
            let Err(e) = zyme_app::docs::show(EDITOR_GUIDE) else { return };
            let Some(app) = weak.upgrade() else { return };
            // Said where the room says what went wrong.
            if let Some(editor) = &mut studio.borrow_mut().editor {
                editor.save_error = Some(format!("Couldn't open Docs: {e}"));
            }
            show(&app, &studio.borrow());
        });
    }
}

/// The guide the deck editor opens: Deck's page on it, in Docs.
const EDITOR_GUIDE: &str = "deck/editor";

#[cfg(test)]
mod tests;
