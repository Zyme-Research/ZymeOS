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
//! opening grid. "← setup" in the header goes back to it. Its Deck editor
//! button opens the deck editor over it ([357], `zyme_deck::editor`).
//! A card's page covers the canvas while it has one ([427], Searcher's):
//! a card chosen, then taken on its button or Enter, Esc putting it back.
//! The stash's return has one too ([426]): the stashed picture whole, and
//! "Bring it in", click-only, as Zyme Draw's.
//! Once the Coda lands, the Plinth covers the canvas ([358]): the finished
//! piece, flat, with C to leaf back through its states and Enter to start
//! a new composition. Over everything, the deck overlay and a face seen
//! larger ([429]), each modal, Esc backing out of the zoom first.
//!
//! `--screenshot FILE [--after S] [--steps N] [--both] [--foundry] [--open deck|zoom|deck-zoom]`
//! (Z's, Gallery's and Terminal's pattern) takes N of the obvious next
//! steps (`step`: the opening page's Begin, the first pictures taken, both
//! placed with `--both`, the deck drawn, a beat's first choice; with
//! `--foundry`, the Foundry door, the first commission, the first plate,
//! the panel's first picture and Continue to the type), then opens the deck overlay, the
//! card in the panel or the dock larger, or the overlay with its first
//! tile larger, waits S seconds, saves the window as a PNG and quits; with
//! `QT_QPA_PLATFORM=offscreen` it needs no display.
//!
//! `--bench` ([452], `bench`) times Deck's drags at the master's size on
//! its own window, as `zyme-z --bench` times Z's, and prints the table.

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
use zyme_deck::card::{self, Choice, Control, Input};
use zyme_deck::editor::Saved;
use zyme_deck::faces::Tint;
use zyme_deck::guide::Area;
use zyme_deck::opening::{self, Field};
use zyme_deck::registry::Kit;
use zyme_deck::studio::{ART_FOLDER, Arranging, DELAY_TOKEN, DeckTile, Face, SLUG, Studio, Work, Zoom};
use zyme_deck::{faces, ground, text};
use zyme_io::Config;

slint::include_modules!();

zyme_canvas::canvas_glue!(App, Studio);

/// `--bench` ([452]): Deck's gestures timed on its own window.
mod bench;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--deal") {
        return deal(args.get(1));
    }
    if args.iter().any(|arg| arg == bench::FLAG) {
        let screen = bench::Screen::choose();
        return match run_bench(screen) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("zyme-deck: {err}");
                ExitCode::FAILURE
            }
        };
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

/// `--screenshot FILE [--after S] [--steps N] [--both] [--foundry] [--open WHAT]`.
struct Shot {
    path: PathBuf,
    after: Duration,
    steps: usize,
    /// The opening's two pictures both placed, none stashed.
    both: bool,
    /// The steps go through Foundry's door rather than Begin session.
    foundry: bool,
    open: Option<String>,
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
        let open = value("--open").cloned();
        let both = args.iter().any(|arg| arg == "--both");
        let foundry = args.iter().any(|arg| arg == "--foundry");
        Ok(Some(Shot { path: PathBuf::from(path), after: Duration::from_secs_f64(after), steps, both, foundry, open }))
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
    // A screenshot opens no guide by itself, and writes nothing of one seen.
    studio.greet = shot.is_none();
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

/// `--bench`: the window wired as ever over a studio with no folders of
/// the user's, the gestures played, and the table printed at the end.
fn run_bench(screen: bench::Screen) -> Result<(), String> {
    zyme_app::init(env!("CARGO_PKG_NAME")).map_err(|e| e.to_string())?;
    let app = App::new().map_err(|e| e.to_string())?;
    let mut studio = Studio::new(None, 0, Kit::default());
    studio.greet = false;
    let studio = Rc::new(RefCell::new(studio));
    wire(&app, &studio);
    show(&app, &studio.borrow());
    let bench = bench::start(&app, &studio, screen).map_err(|e| format!("benchmark: {e}"))?;
    app.run().map_err(|e| e.to_string())?;
    bench.report();
    Ok(())
}

/// After the steps and the wait, the window to a PNG, then quit.
fn screenshot(app: &App, shot: Shot) {
    // A try at most every this often, so the work a step asked for (a
    // grid's tiles, the pictures taken) is back before the next.
    const PACE: Duration = Duration::from_millis(1200);
    // Tries left: a step waiting on a worker is tried again, up to this.
    let tries = shot.steps * 4 + 4;
    let weak = app.as_weak();
    slint::Timer::single_shot(PACE, move || pace(weak, shot, tries));

    fn pace(weak: slint::Weak<App>, mut shot: Shot, tries: usize) {
        let Some(app) = weak.upgrade() else { return };
        if shot.steps > 0 && tries > 0 {
            let stepped = if shot.foundry { step_casting(&app) } else { step_placing(&app, shot.both) };
            let left = if stepped { shot.steps - 1 } else { shot.steps };
            let finished = app.get_phase_title() == "FINISHED" && !app.get_deck_enabled();
            shot.steps = if finished { 0 } else { left };
            slint::Timer::single_shot(PACE, move || pace(weak, shot, tries - 1));
            return;
        }
        let Shot { path, after, open, .. } = shot;
        if let Some(what) = open {
            open_over(&app, &what);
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
/// page's first card taken, the stash brought in, a choice's first button (the Coda's last,
/// accepting it), a card's first button, then the deck. False once the
/// piece is finished. With `both`, the opening's second picture is placed
/// too, none stashed.
fn step_placing(app: &App, both: bool) -> bool {
    if app.get_opening() {
        app.invoke_begin();
        return !app.get_opening();
    }
    if app.get_grid_open() {
        if !app.get_grid_ready() {
            app.invoke_tile_clicked(0);
            if !app.get_grid_ready() {
                app.invoke_tile_clicked(1);
                // The stash's tile again: both placed.
                if both {
                    app.invoke_tile_clicked(1);
                }
            }
        }
        app.invoke_grid_confirmed();
        return true;
    }
    // A round held open on its result: Continue on the canvas.
    if !app.get_review_continue().is_empty() {
        app.invoke_review_continued();
        return true;
    }
    // The stash's page: brought in.
    if app.get_page_open() && app.get_page_whole() {
        app.invoke_page_confirmed();
        return true;
    }
    // A card's page: its first card chosen and taken (an empty one is
    // ended at the deck).
    if app.get_page_open() && app.get_page_cards().row_count() > 0 {
        if !app.get_page_ready() {
            app.invoke_page_tile_clicked(0);
        }
        app.invoke_page_confirmed();
        return true;
    }
    if app.get_deck_enabled() {
        app.invoke_deck_pressed();
        return true;
    }
    if app.get_phase_title() == "FINISHED" {
        return false;
    }
    // The beat's button at the panel's foot (the Coda accepted), else its
    // first choice.
    if !app.get_primary().is_empty() {
        app.invoke_primary_pressed();
        return true;
    }
    if app.get_choices().row_count() > 0 {
        app.invoke_choice(0);
        return true;
    }
    // A card's own choice: its first button.
    let rows = app.get_controls();
    if let Some(row) = rows.iter().position(|row| row.kind == 3) {
        app.invoke_control_chosen(row as i32, 0);
        return true;
    }
    false
}

/// `--foundry`'s obvious next thing: the door, the first commission, the
/// first plate, the panel grid's first picture taken, Continue to the
/// type. False past those: the Press is never pressed for you.
fn step_casting(app: &App) -> bool {
    if app.get_opening() {
        app.invoke_open_foundry();
        return !app.get_opening();
    }
    if app.get_commission_open() {
        app.invoke_commission_chosen(0);
        return true;
    }
    if app.get_plates_open() {
        app.invoke_plate_taken(0);
        return true;
    }
    if app.get_grid_open() {
        if !app.get_grid_ready() {
            app.invoke_tile_clicked(0);
        }
        app.invoke_grid_confirmed();
        return true;
    }
    if app.get_primary() == zyme_deck::studio::CONTINUE {
        app.invoke_primary_pressed();
        return true;
    }
    false
}

/// `--open`: the deck overlay (`deck`), the card in the panel (the Coda's,
/// or Skim's turned card) or else the one dealt larger (`zoom`), or the overlay with its first tile larger
/// (`deck-zoom`), through the window's own callbacks.
fn open_over(app: &App, what: &str) {
    match what {
        "deck" => app.invoke_open_deck(),
        "zoom" if app.get_panel_card_shown() => app.invoke_zoom_panel(),
        "zoom" if app.get_top_shown() => app.invoke_zoom_turned(),
        "zoom" => app.invoke_zoom_dealt(),
        "deck-zoom" => {
            app.invoke_open_deck();
            let spent = app.get_deck_spent().row_count() > 0;
            app.invoke_deck_tile_clicked(spent, 0);
        }
        _ => eprintln!("zyme-deck: --open takes deck, zoom or deck-zoom"),
    }
}

/// The work the studio asked for, done on a thread of its own, its
/// result handed back and shown. In the tests it's done at once, so a
/// session runs start to end without an event loop.
fn perform(app: &App, studio: &Rc<RefCell<Studio>>, work: Option<Work>) {
    let Some(work) = work else { return };
    // The benchmark's deals too: each gesture is played once set up.
    if cfg!(test) || bench::running() {
        let done = work.run();
        let next = {
            let mut s = studio.borrow_mut();
            let next = s.finish(done);
            redraw(app, &mut s.canvas);
            show(app, &s);
            next
        };
        // A commit's work landing deals the next card, which may ask for more.
        perform(app, studio, next);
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
        let next = {
            let mut s = studio.borrow_mut();
            let next = s.finish(done);
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &mut s.canvas);
            next
        };
        perform(&app, &studio, next);
    });
}

/// Hooks every callback up: the canvas's, the panel's, the dock's and
/// the keys'.
fn wire(app: &App, studio: &Rc<RefCell<Studio>>) {
    // The Keys sheet's rows, and the undo key as this system names it.
    let rows: Vec<KeyRow> =
        sheet().into_iter().map(|(keys, what)| KeyRow { keys: keys.into(), what: what.into() }).collect();
    app.set_key_rows(ModelRc::new(VecModel::from(rows)));
    app.set_command_key(canvas_keys::MOD.into());
    show_motion(app, &studio.borrow());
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
        // Continue on the canvas, ending a round held open on its result
        // ([438]): click-only, so Enter never reaches it.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_review_continued(move || {
            let Some(app) = weak.upgrade() else { return };
            act(&app, &studio, &|s| s.continue_review());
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
        app.on_primary_pressed(move || {
            let Some(app) = weak.upgrade() else { return };
            act(&app, &studio, &|s| s.primary());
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
        // A tile on the card's page: chosen, or put back.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_page_tile_clicked(move |index| {
            let (Some(app), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else { return };
            act(&app, &studio, &|s| {
                s.page_tile(index);
                None
            });
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_page_confirmed(move || {
            let Some(app) = weak.upgrade() else { return };
            act(&app, &studio, &|s| s.page_take());
        });
    }
    wire_over(app, studio);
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
            // Foundry's Choose panel art folder…: the folder browser first.
            if key == ART_FOLDER {
                let start = studio.borrow().foundry.as_ref().and_then(|foundry| foundry.sources.folder.clone());
                pick_folder(&app, &studio, "Panel art folder", start, Studio::panel_folder_picked);
                return;
            }
            act(&app, &studio, &|s| s.control(Input::Choose { key, option }));
        });
    }
    {
        // A colour chosen in the picker a colour row opened, as its hex.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_colour_picked(move |hex| {
            let Some(app) = weak.upgrade() else { return };
            act(&app, &studio, &|s| s.pick_colour(&hex));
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
                dispatch(&key_press(press), &s, app.get_keys_open())
            };
            let Some(command) = command else { return false };
            // The Keys sheet's own: no studio in it.
            match command {
                Command::CloseSheet => {
                    app.set_keys_open(false);
                    return true;
                }
                Command::Swallow => return true,
                _ => {}
            }
            act(&app, &studio, &|s| match command {
                // Undo and redo go through the studio: the card in hand
                // may keep its own (`Card::history`).
                Command::Canvas(CanvasKey::Undo) => {
                    s.undo(false);
                    None
                }
                Command::Canvas(CanvasKey::Redo) => {
                    s.undo(true);
                    None
                }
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
                Command::PageTake => s.page_take(),
                Command::PagePutBack => {
                    s.page_put_back();
                    None
                }
                Command::Letter(letter) => s.control(Input::Key(letter)),
                Command::Hotkey(name) => s.control(Input::Hotkey(name)),
                Command::Recolour => s.recolour(),
                Command::Redeal => s.redeal_panel(),
                Command::Refont => {
                    s.redeal_fonts();
                    None
                }
                Command::Begin => s.begin(),
                Command::NewComposition => s.new_composition(),
                Command::Leaf => {
                    s.leaf();
                    None
                }
                Command::Restart => s.restart_pressed(),
                Command::Arrange(key) => {
                    s.arrange_key(key);
                    None
                }
                Command::Deselect => {
                    s.deselect();
                    None
                }
                Command::BackOut => {
                    s.back_out();
                    None
                }
                Command::CloseSheet | Command::Swallow => None,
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
    wire_foundry(app, studio);
    let state = app.global::<CanvasState>();
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        state.on_pressed(move |x, y, control| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            // Deck's picking first: the placed picture under the press, or
            // under the mask brush's circle ([428]).
            s.press(x, y, control);
            redraw(&app, &mut s.canvas);
            show_camera(&app, &mut s.canvas);
            show_size(&app, &s.canvas);
            show_grips(&app, &s.canvas);
            show_type(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        state.on_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.release();
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &mut s.canvas);
        });
    }
    // The view's own callbacks (a drag's move, zoom, its size, the
    // navigation keys going up, focus loss) and Shift and Alt held. A
    // single press picks ([428]), so a double-click is two of them and
    // Deck takes none of its own.
    wire_canvas(app, studio);
    {
        // A drag's move, as `wire_canvas` has it, through the studio, so a
        // mask stroke begun off every picture is taken up by the first it
        // reaches (`Studio::moved`).
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        state.on_moved(move |x, y| {
            zyme_canvas::perf::event();
            let started = zyme_canvas::perf::start();
            let moved = studio.borrow_mut().moved(x, y);
            zyme_canvas::perf::add(zyme_canvas::perf::Phase::Stamp, started);
            // A card's marquee follows the drag; the frame's outline
            // (`show_outline`) never sees it.
            if let Some(app) = weak.upgrade() {
                show_marquee(&app, &studio.borrow());
                show_card_lattice(&app, &studio.borrow());
                show_type(&app, &studio.borrow());
            }
            match moved {
                zyme_canvas::Moved::Camera | zyme_canvas::Moved::Frame => ask_frame(weak.clone(), Rc::clone(&studio)),
                zyme_canvas::Moved::Size => {
                    if let Some(app) = weak.upgrade() {
                        show_size(&app, &studio.borrow().canvas);
                    }
                }
                zyme_canvas::Moved::Nothing => {}
            }
        });
    }
    {
        // The placement's layers list dragged: a row dropped on another.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_reorder_layer(move |from, to| {
            let (Some(app), Ok(from), Ok(to)) = (weak.upgrade(), usize::try_from(from), usize::try_from(to)) else {
                return;
            };
            let mut s = studio.borrow_mut();
            if s.reorder(from, to) {
                redraw(&app, &mut s.canvas);
                show(&app, &s);
                show_grips(&app, &s.canvas);
            }
        });
    }
    {
        // The opening's ground ([443]): a swatch, or Custom's picker.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_ground_swatch(move |index| {
            let Some(swatch) = usize::try_from(index).ok().and_then(|index| ground::SWATCHES.get(index)) else {
                return;
            };
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.set_ground(swatch.colour) {
                redraw(&app, &mut s.canvas);
                show(&app, &s);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_ground_picked(move |hex| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.pick_ground(&hex) {
                redraw(&app, &mut s.canvas);
                show(&app, &s);
            }
        });
    }
}

/// Foundry's callbacks ([367]): its door on the opening page (a first
/// visit opens its guide), the commission's tiles and its deal, the
/// plates on the table and a plates folder chosen when there are none.
fn wire_foundry(app: &App, studio: &Rc<RefCell<Studio>>) {
    let act = |act: fn(&mut Studio) -> Option<Work>| {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        move || {
            let Some(app) = weak.upgrade() else { return };
            act_on(&app, &studio, act);
        }
    };
    let at = |act: fn(&mut Studio, usize) -> Option<Work>| {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        move |index: i32| {
            let (Some(app), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else { return };
            let work = {
                let mut s = studio.borrow_mut();
                let work = act(&mut s, index);
                redraw(&app, &mut s.canvas);
                show(&app, &s);
                show_camera(&app, &mut s.canvas);
                work
            };
            perform(&app, &studio, work);
        }
    };
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_open_foundry(move || {
            let Some(app) = weak.upgrade() else { return };
            act_on(&app, &studio, Studio::open_foundry);
            greet(&app, &studio);
        });
    }
    app.on_commission_chosen(at(Studio::commission_chosen));
    app.on_commission_dealt(act(Studio::deal_commission));
    app.on_plate_taken(at(Studio::plate_taken));
    {
        // The type's field: its text as it's typed, and its end.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_type_edited(move |text, caret| {
            let Some(app) = weak.upgrade() else { return caret };
            let mut s = studio.borrow_mut();
            let caret = s.type_edited(&text, usize::try_from(caret).unwrap_or(0));
            show_type(&app, &s);
            i32::try_from(caret).unwrap_or(i32::MAX)
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_type_edit_done(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.end_edit();
            show(&app, &s);
        });
    }
    {
        // A double-click on a slot of the type edits it.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.global::<CanvasState>().on_double_clicked(move |x, y| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.type_double_clicked(x, y) {
                show(&app, &s);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_choose_plates_folder(move || {
            let Some(app) = weak.upgrade() else { return };
            let start = studio.borrow().foundry.as_ref().map(|foundry| foundry.plates_folder.clone());
            pick_folder(&app, &studio, "Plates folder", start, Studio::plates_folder_picked);
        });
    }
}

/// `act` done, everything shown, and the work it asked for run.
fn act_on(app: &App, studio: &Rc<RefCell<Studio>>, act: fn(&mut Studio) -> Option<Work>) {
    let work = {
        let mut s = studio.borrow_mut();
        let work = act(&mut s);
        redraw(app, &mut s.canvas);
        show(app, &s);
        show_camera(app, &mut s.canvas);
        work
    };
    perform(app, studio, work);
}

/// Zyme's folder browser, titled `title`, opened at `start` where that's a
/// folder; what it chose handed to `then`, and the work that asks for run.
fn pick_folder(
    app: &App,
    studio: &Rc<RefCell<Studio>>,
    title: &'static str,
    start: Option<PathBuf>,
    then: fn(&mut Studio, Option<PathBuf>) -> Option<Work>,
) {
    let (weak, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let chosen = match start.filter(|start| start.is_dir()) {
            Some(start) => zyme_app::pick_folder_in(title, &start).await,
            None => zyme_app::pick_folder(title).await,
        };
        let Some(app) = weak.upgrade() else { return };
        let work = {
            let mut s = studio.borrow_mut();
            let work = then(&mut s, chosen);
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &mut s.canvas);
            work
        };
        perform(&app, &studio, work);
    });
}

/// The deck overlay's and the card zoom's callbacks ([429]): the header's
/// `deck`, a click on either closing it, and the places a face opens
/// larger from (the panel's card, the dealt card, the overlay's tiles, the
/// pool's faces). Each changes the studio, then shows what it says; none
/// asks for work.
fn wire_over(app: &App, studio: &Rc<RefCell<Studio>>) {
    let on = |change: fn(&mut Studio)| {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        move || {
            let Some(app) = weak.upgrade() else { return };
            change(&mut studio.borrow_mut());
            show(&app, &studio.borrow());
        }
    };
    app.on_open_deck(on(|s| {
        s.open_deck();
    }));
    app.on_close_deck(on(Studio::close_deck));
    app.on_close_zoom(on(Studio::close_zoom));
    app.on_zoom_panel(on(|s| {
        s.zoom(Zoom::Panel);
    }));
    app.on_zoom_dealt(on(|s| {
        s.zoom(Zoom::Dealt);
    }));
    app.on_zoom_turned(on(|s| {
        s.zoom(Zoom::Turned);
    }));
    let zoom = |from: fn(usize) -> Zoom, index: i32, weak: &slint::Weak<App>, studio: &Rc<RefCell<Studio>>| {
        let (Some(app), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else { return };
        studio.borrow_mut().zoom(from(index));
        show(&app, &studio.borrow());
    };
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_deck_tile_clicked(move |spent, index| {
            zoom(if spent { Zoom::Spent } else { Zoom::Remaining }, index, &weak, &studio);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_zoom_pool(move |index| zoom(Zoom::Pool, index, &weak, &studio));
    }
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
    /// Enter on a card's page with a tile chosen: it's taken.
    PageTake,
    /// Esc on a card's page: the choice put back.
    PagePutBack,
    /// A letter for the card in hand (the mask grammar's W, E, R).
    Letter(char),
    /// One of the card in hand's own keys, by its name (`Card::hotkeys`).
    Hotkey(&'static str),
    /// N with a colour control in hand: a new random hue.
    Recolour,
    /// N on Foundry's panel grid: twelve dealt afresh.
    Redeal,
    /// N with Foundry's type set: its faces dealt again.
    Refont,
    /// Enter on the opening page: Begin session, as Zyme Draw's form
    /// submits.
    Begin,
    /// Enter on the Plinth: Start a new composition.
    NewComposition,
    /// C on the Plinth: the next earlier state, or the piece again.
    Leaf,
    /// Shift+R: the same deck dealt again at the opening grid ([430]).
    Restart,
    /// An arrow, `,` `.` or `-` `=` with a picture arrangeable ([431]).
    Arrange(Arranging),
    /// Esc with Move's handles showing: the selection dropped ([430]).
    Deselect,
    /// Esc on the Keys sheet: it closes.
    CloseSheet,
    /// Esc with the deck overlay or a zoom up ([429]): the zoom first,
    /// then the overlay.
    BackOut,
    /// Any other key while the sheet, the overlay or a zoom is up: taken,
    /// and nothing done.
    Swallow,
}

/// The letters the card in hand takes (Zyme Draw's brush grammar,
/// `sessionBindings.js`): W Arrange, E Erase, R Restore, S Soften, X Erase
/// and Restore swapped, H Soft and Hard.
const LETTERS: [char; 6] = ['w', 'e', 'r', 's', 'x', 'h'];

/// The one dispatcher: the Keys sheet's, the deck overlay's or a zoom's
/// while one is open, Shift+R anywhere
/// in a session, a grid's keys while one is open, then the card's own keys
/// and N for its colour ([438], Zyme Draw's accents, first of the shared
/// scopes), then the canvas's gesture, the arranging keys ([431]), the
/// canvas's history and navigation, then the
/// deck's Enter, the card's letters and Esc's deselect. Every key it takes
/// is on the sheet (`sheet`, held by
/// `the_keys_sheet_lists_every_key_deck_binds`), but a card's own that
/// Zyme Draw's sheet leaves out (`Hotkey::sheet`).
fn dispatch(press: &canvas_keys::KeyPress, studio: &Studio, sheet: bool) -> Option<Command> {
    use slint::platform::Key;
    // The Keys sheet, the deck overlay and a face seen larger are modal,
    // as Zyme Draw's `KeysReference`, `HistoryOverlay` and `CardZoom`
    // (each swallows every key at the capture phase): nothing acts behind
    // them, Shift+R included, and Esc closes the topmost only. The sheet
    // and the overlay each cover the header's links, so one is up at a
    // time; a zoom may lie over the overlay, and goes first.
    if sheet {
        return Some(if press.is(Key::Escape) { Command::CloseSheet } else { Command::Swallow });
    }
    if studio.zoomed().is_some() || studio.deck_open() {
        return Some(if press.is(Key::Escape) { Command::BackOut } else { Command::Swallow });
    }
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
    // Restart takes two keys, as Zyme Draw's: it lets the piece go with no
    // confirm, from anywhere in a session (a grid, a page, the Plinth), and
    // leaves plain R to Restore.
    if press.shift && !press.command && !press.repeat && press.text.eq_ignore_ascii_case("r") {
        return Some(Command::Restart);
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
        // Foundry's panel grid: N deals a fresh hand from the same pool.
        if studio.redeals() && !press.command && press.text.eq_ignore_ascii_case("n") {
            return Some(Command::Redeal);
        }
        return None;
    }
    // A card's page, as Zyme Draw's Searcher: Enter takes once a tile is
    // chosen, else it's the deck's (which only draws with nothing to
    // take); Esc puts the choice back. The canvas under it takes none.
    if studio.page_open() {
        if press.is(Key::Escape) {
            return Some(Command::PagePutBack);
        }
        if press.is(Key::Return) && !press.command && !press.repeat {
            return Some(if studio.page_choice().is_some() { Command::PageTake } else { Command::Draw });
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
    // The card's own keys come first, as Zyme Draw's accents do (`hotkeys`,
    // ahead of the brush's grammar, the arrange keys and the globals), then
    // N for a colour control; neither while the card is under review.
    if let Some(key) = studio.hotkeys().into_iter().find(|key| key.takes(&press.text, press.shift, press.command)) {
        return Some(Command::Hotkey(key.name));
    }
    if studio.has_colour() && !press.command && press.text.eq_ignore_ascii_case("n") {
        return Some(Command::Recolour);
    }
    // Foundry's type: N deals its faces again, as Zyme Draw's.
    if studio.refonts() && !press.command && press.text.eq_ignore_ascii_case("n") {
        return Some(Command::Refont);
    }
    let brush = studio.tool().is_some_and(zyme_canvas::Kind::sized);
    if let Some(key) = canvas_keys::gesture(press, studio.canvas.pressing(), brush) {
        return Some(Command::Canvas(key));
    }
    // The arranging keys, after the brush's and before the globals, as
    // Zyme Draw's: only while a picture is arrangeable.
    if let Some(key) = arranging(press).filter(|_| studio.arrangeable()) {
        return Some(Command::Arrange(key));
    }
    if let Some(key) = canvas_keys::history(press).or_else(|| canvas_keys::navigation(press)) {
        return Some(Command::Canvas(key));
    }
    if press.is(Key::Return) && !press.command && !press.repeat {
        return Some(Command::Draw);
    }
    // Esc backs out of a selection, never ends anything: Move's handles
    // put away. With none showing it isn't taken.
    if press.is(Key::Escape) {
        return studio.selected().then_some(Command::Deselect);
    }
    let mut chars = press.text.chars();
    match (chars.next(), chars.next()) {
        (Some(letter), None) if !press.command && LETTERS.contains(&letter.to_ascii_lowercase()) => {
            Some(Command::Letter(letter.to_ascii_lowercase()))
        }
        _ => None,
    }
}

/// Zyme Draw's arranging keys (`sessionBindings.js`'s `arrangeBindings`):
/// the arrows nudge 1 working pixel (10 with Shift), `,` and `.` turn 1°
/// (15°) anticlockwise and clockwise, `-` and `=` scale by 2% (10%), down
/// by `× 0.98` and up by `× 1.02` as Fabric's `scaleX *= f`. Zyme Draw
/// matches the physical keys (`code`), so their Shift characters (`<`
/// `>`, `_` `+`) are matched too, as the brush's `{` `}` are. Repeats
/// count, as a held key's do there; never with Mod.
fn arranging(press: &canvas_keys::KeyPress) -> Option<Arranging> {
    use slint::platform::Key;
    if press.command {
        return None;
    }
    let shift = press.shift;
    let nudge = if shift { 10 } else { 1 };
    let turn = if shift { 15.0 } else { 1.0 };
    let scale = if shift { 0.1 } else { 0.02 };
    let arrow = |key: Key| press.is(key);
    Some(if arrow(Key::LeftArrow) {
        Arranging::Nudge(-nudge, 0)
    } else if arrow(Key::RightArrow) {
        Arranging::Nudge(nudge, 0)
    } else if arrow(Key::UpArrow) {
        Arranging::Nudge(0, -nudge)
    } else if arrow(Key::DownArrow) {
        Arranging::Nudge(0, nudge)
    } else {
        match press.text.as_str() {
            "," | "<" => Arranging::Rotate(-turn),
            "." | ">" => Arranging::Rotate(turn),
            "-" | "_" => Arranging::Scale(1.0 - scale),
            "=" | "+" => Arranging::Scale(1.0 + scale),
            _ => return None,
        }
    })
}

/// The Keys sheet ([430]): Zyme Draw's `KeysReference`, `uiText.json`'s
/// `keys` in its sections and words, trimmed to what Deck binds (the test
/// holding the sheet to the deck that ships, [438]); Soften's S joined W,
/// E and R's row with the mode ([442]); Etch's `[ ]` and Enter came in with it
/// ([332]), each on the row the key already has, so the sheet still fits;
/// N's new hue came in with Steep ([329]), sharing a grid's Enter's row
/// to fit, and Esc's "discard a copy in hand" with Lift ([332]). The
/// sheet is one list, so each section's title is a
/// row of its own, its keys column empty; Always's keys come first, under
/// KEYS with no title, and W, E, R and S share a row, so the sheet (which
/// doesn't scroll) fits the window at its minimum size. Arranging
/// ([431]) goes between the brush's and the cards', and to fit with it,
/// as W E R do, its three rows are one, X shares H's and 0 shares
/// Ctrl + scroll's, their words Zyme Draw's joined: the sheet is 22 px
/// a row, and its four rows were 71 px past the window's minimum height.
fn sheet() -> Vec<(String, String)> {
    let row = |keys: &str, what: &str| (keys.to_owned(), what.to_owned());
    let title = |title: &str| (String::new(), title.to_uppercase());
    let command = canvas_keys::MOD;
    vec![
        row(
            "Enter",
            "The deck, from the keyboard: commit the round and turn the next card, or begin again. Never confirms the opening pick.",
        ),
        row(&format!("{command} + drag"), "Pan: grab the canvas and move it, to work closer or farther."),
        row("Hold Space + drag", "Pan, the same way. Whichever hold you reach for."),
        row(&format!("{command} + scroll  0"), "Zoom toward the cursor; reset the view, back to fit."),
        row("Shift+R", "Restart. It destroys the piece, so it takes two keys."),
        row("Esc", "Back out: deselect, put a grid pick back, discard a copy in hand, close this."),
        title("Brush in hand"),
        row("[ ]", "Brush size, steps of 5 (10 with Shift). Shift+drag on the canvas also resizes. Etch: pixel size."),
        row("W  E  R  S", "Arrange, where there is something to arrange; Erase; Restore; Soften."),
        row("X  H", "Swap Erase ↔ Restore; soft / hard."),
        row(&format!("{command}+Z"), "Undo a stroke; add Shift to redo. Never crosses a draw."),
        title("Arranging"),
        row("Arrows  , .  - =", "Nudge 1px (10 with Shift); rotate 1° (15°); scale 2% (10%)."),
        title("On certain cards"),
        row("Enter  N", "Confirm a grid pick. Etch: zoom in. A new hue on any color control."),
        title("At the Coda"),
        row("C", "Cycle through previous states of the composition"),
    ]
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
    /// The piece beside a page's choice, as it was last made, by the
    /// page's version.
    static GLANCE: RefCell<Option<((u64, usize), Image)>> = const { RefCell::new(None) };
    /// The stash on its page, as it was last made, by the page's version.
    static STASHED: RefCell<Option<((u64, usize), Image)>> = const { RefCell::new(None) };
    /// The face seen larger, by id and copy, while it's up: let go when the
    /// zoom closes.
    static ZOOMED: RefCell<Option<((&'static str, u32), Image)>> = const { RefCell::new(None) };
    /// Foundry's plates on the table, as their tiles were last made, by the
    /// read's version.
    static PLATES: RefCell<Option<(u64, Vec<Image>)>> = const { RefCell::new(None) };
    /// Foundry's type slots as they were last made, by the type's version.
    static TYPE: RefCell<Option<(u64, Vec<TypePicture>)>> = const { RefCell::new(None) };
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

/// The width a face is kept at: twice the dock's 140 px card and more than
/// the panel's 200 px Coda, so it stays sharp on a dense screen, scaled
/// once, smoothly, rather than from 745 px at every paint.
const FACE_WIDTH: u32 = 300;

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
        ZOOMED.with(|zoomed| zoomed.borrow_mut().take());
    }
}

/// A face as the zoom shows it, up to 440 px wide ([429]): decoded on
/// demand at the face's own 745 px (a set's larger face brought down to
/// it), sharp to twice 372 px, rather than kept beside the 300 px ones.
fn large_face(id: &'static str, variant: u32) -> Image {
    let set = FACE_SET.with(|set| set.borrow().clone());
    let Some(bytes) = faces::face_in(set.as_deref(), id, variant) else { return Image::default() };
    let Ok(face) = image::load_from_memory(&bytes) else { return Image::default() };
    let face = if face.width() > faces::WIDTH {
        face.resize(faces::WIDTH, faces::HEIGHT, image::imageops::FilterType::Lanczos3)
    } else {
        face
    };
    picture(&face.to_rgba8())
}

/// Zyme Draw's text face's tint, as the window draws it.
fn tint(tint: Tint) -> i32 {
    match tint {
        Tint::Plain => 0,
        Tint::Warm => 1,
        Tint::Cool => 2,
    }
}

/// A tile on the deck overlay, as the window draws it.
fn deck_card(tile: &DeckTile) -> DeckCard {
    let text = faces::text_face(tile.face.id);
    DeckCard {
        face: face(tile.face.id, tile.face.variant),
        name: tile.face.name.into(),
        kind: text.kind.into(),
        tint: tint(text.tint),
        tag: tile.tag.into(),
        count: tile.count.map(|count| format!("×{count}")).unwrap_or_default().into(),
        dimmed: tile.dimmed,
    }
}

/// The deck overlay while it's up, and the face seen larger while one is.
fn show_over(app: &App, studio: &Studio) {
    match studio.deck_view() {
        None => app.set_deck_open(false),
        Some(view) => {
            let cards = |tiles: &[DeckTile]| -> ModelRc<DeckCard> {
                ModelRc::new(VecModel::from(tiles.iter().map(deck_card).collect::<Vec<_>>()))
            };
            app.set_deck_open(true);
            app.set_deck_spent(cards(&view.spent));
            app.set_deck_spent_empty(view.spent_empty.into());
            app.set_deck_remaining(cards(&view.remaining));
            app.set_deck_remains_empty(view.remains_empty.into());
            app.set_deck_coda_somewhere(view.coda_somewhere);
        }
    }
    let Some(zoomed) = studio.zoomed() else {
        app.set_zoom_open(false);
        app.set_zoom_face(Image::default());
        ZOOMED.with(|made| made.borrow_mut().take());
        return;
    };
    let key = (zoomed.id, zoomed.variant);
    let image = ZOOMED.with(|made| {
        let mut made = made.borrow_mut();
        match &*made {
            Some((at, image)) if *at == key => image.clone(),
            _ => {
                let image = large_face(zoomed.id, zoomed.variant);
                *made = Some((key, image.clone()));
                image
            }
        }
    });
    let text = faces::text_face(zoomed.id);
    app.set_zoom_open(true);
    app.set_zoom_face(image);
    app.set_zoom_name(zoomed.name.into());
    app.set_zoom_kind(text.kind.into());
    app.set_zoom_tint(tint(text.tint));
}

fn strings(items: &[String]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(items.iter().map(SharedString::from).collect::<Vec<_>>()))
}

/// The opening's ground picker ([443]), while it shows.
fn show_ground(app: &App, studio: &Studio) {
    let Some(chosen) = studio.ground() else {
        app.set_ground_shown(false);
        return;
    };
    let rgb = |[r, g, b]: card::Rgb| slint::Color::from_rgb_u8(r, g, b);
    if app.get_ground_swatches().row_count() == 0 {
        let swatches: Vec<GroundSwatch> = ground::SWATCHES
            .iter()
            .map(|swatch| GroundSwatch { colour: rgb(swatch.colour), name: swatch.name.into() })
            .collect();
        app.set_ground_swatches(ModelRc::new(VecModel::from(swatches)));
    }
    app.set_ground_shown(true);
    app.set_ground_chosen(chosen.chosen.map_or(-1, |index| index as i32));
    app.set_ground(rgb(chosen.colour));
    app.set_ground_hex(chosen.hex.into());
}

/// Everything the studio says, on screen.
fn show(app: &App, studio: &Studio) {
    wear(studio.face_set.as_ref());
    show_opening(app, studio);
    show_editor(app, studio);
    let panel = studio.panel();
    let dock = studio.dock();
    flip_sounds(app, panel.beats, dock.deals, dock.top.is_some());
    app.set_phase_title(panel.title.into());
    app.set_panel_card_shown(panel.card.is_some());
    app.set_panel_card(panel.card.map(|card| face(card.id, card.variant)).unwrap_or_default());
    // A face with no art (Foundry's Proof) says what it is.
    app.set_panel_card_kind(panel.card.map(|card| faces::text_face(card.id).kind).unwrap_or_default().into());
    app.set_card_name(panel.name.into());
    app.set_beats(panel.beats as i32);
    let lines: Vec<PanelLine> =
        panel.lines.iter().map(|line| PanelLine { text: line.text.as_str().into(), error: line.error }).collect();
    app.set_lines(ModelRc::new(VecModel::from(lines)));
    let rows: Vec<ControlRow> = panel.controls.iter().map(control_row).collect();
    // What the colour picker opens on and reads back after each choice:
    // the colour row's colour, as the card holds it.
    if let Some(dye) = rows.iter().find(|row| row.kind == 4) {
        app.set_dye(dye.colour);
    }
    app.set_controls(ModelRc::new(VecModel::from(rows)));
    show_ground(app, studio);
    // The placement's layers list: the names alone until the pictures
    // land, and dragged to restack once two have (Zyme Draw's).
    let loaded = panel.layers.iter().all(|layer| layer.thumb.is_some());
    app.set_reorder(loaded && panel.layers.len() >= 2);
    let layers: Vec<PlacedLayer> = panel
        .layers
        .iter()
        .map(|layer| PlacedLayer {
            name: layer.name.as_str().into(),
            thumb: layer.thumb.as_deref().map(picture).unwrap_or_default(),
            loaded: layer.thumb.is_some(),
        })
        .collect();
    app.set_placed(ModelRc::new(VecModel::from(layers)));
    app.set_choices(strings(&panel.choices));
    app.set_primary(panel.primary.into());
    // Start a new composition names its key on hover, as Zyme Draw's; the
    // Coda's Accept is click-only.
    // So does Foundry's Continue to the type; the Press is click-only.
    // And the Proof's next impression or another cast.
    let keyed = studio.plinth().is_some() || studio.continues() || studio.proofed();
    app.set_primary_tip(if keyed { "Enter".into() } else { SharedString::new() });
    app.set_show_undo(panel.undo);
    app.set_saved_path(panel.saved.as_ref().map(|path| path.display().to_string()).unwrap_or_default().into());
    app.set_saved_note(panel.saved_note.as_str().into());
    let (can_undo, can_redo) = studio.can_undo();
    app.set_can_undo(can_undo);
    app.set_can_redo(can_redo);
    app.set_notice(studio.notice.as_str().into());
    // A round held open on its result: Continue in the canvas area's
    // corner, or the wait line there while a slow commit runs.
    app.set_review_continue(studio.review().unwrap_or_default().into());
    app.set_review_wait(studio.wait_note().into());

    let shown = |face: Option<Face>| {
        face.map_or_else(|| (Image::default(), SharedString::new()), |f| (self::face(f.id, f.variant), f.name.into()))
    };
    app.set_dock_shown(dock.shown);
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
    app.set_dock_notice(dock.notice.into());
    app.set_delay_held(dock.delay_held);
    app.set_delay_face(if dock.delay_held { face(DELAY_TOKEN.id, DELAY_TOKEN.variant) } else { Image::default() });
    app.set_notices(dock.notices as i32);
    app.set_deals(dock.deals as i32);

    match studio.grid_view() {
        None => app.set_grid_open(false),
        Some(grid) => {
            app.set_grid_open(true);
            app.set_grid_title(grid.title.into());
            app.set_grid_hint(grid.hint.into());
            app.set_grid_foot(grid.foot.into());
            app.set_grid_confirm(grid.confirm.into());
            // A card's grid confirms on Enter, and says so on hover; the
            // opening's is click-only.
            let opening = studio.grid.as_ref().is_some_and(|grid| grid.opening);
            app.set_grid_confirm_tip(if opening { SharedString::new() } else { "Enter".into() });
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
    show_page(app, studio);
    show_foundry(app, studio);
    show_type(app, studio);
    show_over(app, studio);
    show_plinth(app, studio, panel.saved.is_some());
    show_tool(app, &studio.canvas);
    if studio.tool().is_none() {
        // Nothing in hand works the canvas: no ring.
        app.global::<CanvasState>().set_brush(false);
    }
    show_grips(app, &studio.canvas);
    show_card_lattice(app, studio);
    show_marquee(app, studio);
}

/// The card in hand's lattice (Gwarp's) as the canvas shows its own
/// warp's, its lines along the surface and its nodes; else the canvas's.
fn show_card_lattice(app: &App, studio: &Studio) {
    let Some(guides) = studio.lattice() else { return show_lattice(app, &studio.canvas) };
    let state = app.global::<CanvasState>();
    let nodes: Vec<Node> = guides.nodes.iter().map(|&(x, y)| Node { x, y }).collect();
    state.set_nodes(ModelRc::new(VecModel::from(nodes)));
    state.set_guides(guides.lines.into());
}

/// The card in hand's marquee as the canvas's own outline (Lift's), its
/// two sets of dashes marching as the ants do; and the view sending the
/// pointer's moves with no press while the card follows them (Lift's copy
/// in hand), as it does for a polygon being clicked.
fn show_marquee(app: &App, studio: &Studio) {
    let state = app.global::<CanvasState>();
    state.set_tracing(studio.follows());
    let paths = studio.marquee().map_or_else(Default::default, |rect| dashed(rect, studio.canvas.ants_dash()));
    if state.get_outline_even() != paths[0].as_str() || state.get_outline_odd() != paths[1].as_str() {
        let [even, odd] = paths;
        state.set_outline_even(even.into());
        state.set_outline_odd(odd.into());
    }
}

/// A rectangle's outline in dashes `dash` canvas pixels long, as path
/// commands, alternate dashes in each of the two.
fn dashed([x0, y0, x1, y1]: [f32; 4], dash: u32) -> [String; 2] {
    let dash = dash.max(1) as f32;
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
    let mut paths = [String::new(), String::new()];
    let mut walked = 0.0f32;
    for pair in corners.windows(2) {
        let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
        let length = (bx - ax).hypot(by - ay);
        if length <= 0.0 {
            continue;
        }
        let at = |t: f32| (ax + (bx - ax) * t / length, ay + (by - ay) * t / length);
        let mut from = 0.0;
        while from < length {
            let n = (walked / dash).floor();
            let to = ((n + 1.0) * dash - walked + from).min(length);
            let ((sx, sy), (ex, ey)) = (at(from), at(to));
            paths[n as usize % 2].push_str(&format!("M {sx:.1} {sy:.1} L {ex:.1} {ey:.1} "));
            walked += to - from;
            from = to;
        }
    }
    paths
}

/// The Plinth over the canvas once the Coda has landed, and the finished
/// piece's thumbnail in the panel once it's `saved`.
fn show_plinth(app: &App, studio: &Studio, saved: bool) {
    let Some(plinth) = studio.plinth() else {
        app.set_plinth_open(false);
        app.set_plinth_piece(Image::default());
        PLINTH.with(|made| made.borrow_mut().take());
        // Foundry's cast, written: its thumbnail beside the path.
        match studio.cast_thumb() {
            Some((thumb, version)) => app.set_saved_thumb(cached(&FINISHED, (version, None), thumb)),
            None => {
                app.set_saved_thumb(Image::default());
                FINISHED.with(|made| made.borrow_mut().take());
            }
        }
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
            row.tip = control.tip().into();
        }
        Control::Modes { options, chosen, .. } => {
            row.kind = 2;
            let each = |part: fn(&Choice) -> &str| -> ModelRc<SharedString> {
                ModelRc::new(VecModel::from(options.iter().map(|choice| part(choice).into()).collect::<Vec<_>>()))
            };
            row.options = each(|choice| choice.name);
            row.icons = each(|choice| choice.icon);
            row.tips = each(|choice| &choice.tip);
            row.chosen = *chosen as i32;
        }
        Control::Button { label, .. } => {
            row.kind = 3;
            row.label = label.as_str().into();
            row.tip = control.tip().into();
        }
        Control::Colour { label, value: [r, g, b], .. } => {
            row.kind = 4;
            row.label = (*label).into();
            row.colour = slint::Color::from_rgb_u8(*r, *g, *b);
            row.hex = card::hex([*r, *g, *b]).into();
            row.tip = control.tip().into();
        }
        // Foundry's Run: Zyme Draw's stepper, its buttons' titles.
        Control::Stepper { label, value, min, .. } => {
            row.kind = 5;
            row.label = (*label).into();
            row.value = *value as f32;
            row.minimum = *min as f32;
            row.tips = strings(&["One impression fewer".to_owned(), "One impression more".to_owned()]);
        }
    }
    row
}

/// Foundry while it's open ([367]): the header's note, and the commission
/// or the plate deal over the canvas, the plates' tiles made once per
/// read.
fn show_foundry(app: &App, studio: &Studio) {
    app.set_foundry(studio.foundry.is_some());
    app.set_foundry_note(studio.foundry.as_ref().map(|foundry| foundry.note()).unwrap_or_default().into());
    match studio.commission_view() {
        None => app.set_commission_open(false),
        Some(all) => {
            let cards: Vec<DeckCard> = all
                .iter()
                .map(|commission| {
                    let text = faces::text_face(commission.id);
                    DeckCard {
                        face: face(commission.id, 1),
                        name: commission.name.into(),
                        kind: text.kind.into(),
                        tint: tint(text.tint),
                        ..DeckCard::default()
                    }
                })
                .collect();
            app.set_commissions(ModelRc::new(VecModel::from(cards)));
            app.set_commission_open(true);
        }
    }
    let Some(view) = studio.plates_view() else {
        app.set_plates_open(false);
        PLATES.with(|made| made.borrow_mut().take());
        return;
    };
    app.set_plates_open(true);
    app.set_plates_hint(view.hint.into());
    app.set_plates_error(view.error.into());
    app.set_plates_folder(view.folder.into());
    let images = PLATES.with(|made| {
        let mut made = made.borrow_mut();
        match &*made {
            Some((at, images)) if *at == view.version => images.clone(),
            _ => {
                let images: Vec<Image> =
                    view.thumbs.iter().map(|thumb| thumb.map(picture).unwrap_or_default()).collect();
                *made = Some((view.version, images.clone()));
                images
            }
        }
    });
    app.set_plates(ModelRc::new(VecModel::from(images)));
}

/// Foundry's type over the face while it's set ([368]): each slot's
/// picture, made once per change, the slot picked's frame and handles,
/// and the slot being edited.
fn show_type(app: &App, studio: &Studio) {
    let Some(view) = studio.type_view() else {
        app.set_type_shown(false);
        app.set_type_editing(false);
        TYPE.with(|made| made.borrow_mut().take());
        return;
    };
    app.set_type_shown(true);
    let pictures = TYPE.with(|made| {
        let mut made = made.borrow_mut();
        match &*made {
            Some((at, pictures)) if *at == view.version => pictures.clone(),
            _ => {
                let pictures: Vec<TypePicture> = view
                    .drawn
                    .iter()
                    .map(|drawn| TypePicture {
                        image: picture(&drawn.pixels),
                        x: drawn.at.0 as f32,
                        y: drawn.at.1 as f32,
                        width: drawn.pixels.width() as f32,
                        height: drawn.pixels.height() as f32,
                    })
                    .collect();
                *made = Some((view.version, pictures.clone()));
                pictures
            }
        }
    });
    app.set_type_pictures(ModelRc::new(VecModel::from(pictures)));
    let bounds = |[x0, y0, x1, y1]: [f32; 4]| Bounds { x0, y0, x1, y1 };
    app.set_type_picked(view.selected.is_some());
    app.set_type_frame(view.selected.map(bounds).unwrap_or_default());
    let handles: Vec<Node> = view.handles.iter().map(|&(x, y)| Node { x, y }).collect();
    app.set_type_handles(ModelRc::new(VecModel::from(handles)));
    match view.editing {
        None => app.set_type_editing(false),
        Some(editing) => {
            // The field's text as the face lays it: the field takes it
            // when the edit opens and, after each keystroke, when its
            // lines wrap again ([458]).
            app.set_type_edit_text(editing.text.into());
            app.set_type_edit_at(bounds(editing.bounds));
            app.set_type_edit_size(editing.size);
            let [r, g, b] = editing.ink;
            app.set_type_edit_ink(slint::Color::from_rgb_u8(r, g, b));
            app.set_type_edit_lines(editing.lines);
            app.set_type_editing(true);
        }
    }
}

/// The card's page over the canvas while it has one ([427]): its words,
/// the piece as it stands, and its cards with their ×count chips; or the
/// stash's, its picture whole ([426]).
fn show_page(app: &App, studio: &Studio) {
    let Some(page) = studio.page_view() else {
        app.set_page_open(false);
        app.set_page_glance(Image::default());
        app.set_page_picture(Image::default());
        GLANCE.with(|made| made.borrow_mut().take());
        STASHED.with(|made| made.borrow_mut().take());
        return;
    };
    app.set_page_whole(page.whole);
    let stashed = page.picture.map(|pixels| {
        STASHED.with(|made| {
            let mut made = made.borrow_mut();
            match &*made {
                Some((at, image)) if *at == page.version => image.clone(),
                _ => {
                    let image = picture(pixels);
                    *made = Some((page.version, image.clone()));
                    image
                }
            }
        })
    });
    app.set_page_picture(stashed.unwrap_or_default());
    app.set_page_open(true);
    app.set_page_title(page.title.into());
    app.set_page_hint(page.hint.into());
    app.set_page_foot(page.foot.into());
    app.set_page_confirm(page.confirm.into());
    app.set_page_ready(page.ready);
    let glance = page.glance.map(|pixels| {
        GLANCE.with(|made| {
            let mut made = made.borrow_mut();
            match &*made {
                Some((at, image)) if *at == page.version => image.clone(),
                _ => {
                    let image = picture(pixels);
                    *made = Some((page.version, image.clone()));
                    image
                }
            }
        })
    });
    app.set_page_glance_shown(glance.is_some());
    app.set_page_glance(glance.unwrap_or_default());
    let cards: Vec<PageCard> = page
        .cards
        .iter()
        .enumerate()
        .map(|(index, count)| PageCard {
            face: face(count.id, 1),
            name: count.name.into(),
            count: format!("×{}", count.count).into(),
            chosen: page.chosen == Some(index),
        })
        .collect();
    app.set_page_cards(ModelRc::new(VecModel::from(cards)));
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
            // A first session (or a first visit to the deck editor, when
            // the deck holds a card Deck can't deal) opens its guide.
            greet(&app, &studio);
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
    // The opening page's guide link, and the header's: each its own page.
    let guide = |entry: &'static str, area: Option<Area>| {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        move || {
            let Some(app) = weak.upgrade() else { return };
            open_guide(&app, &studio, entry, area);
        }
    };
    app.on_guide(guide(GUIDE, None));
    {
        // The header's `guide`: the session's page, or Foundry's in a cast.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_session_guide(move || {
            let Some(app) = weak.upgrade() else { return };
            let area = studio.borrow().guide_area();
            open_guide(&app, &studio, area.page(), Some(area));
        });
    }
}

/// The guide the opening page opens: Deck's page on it, in Docs. It never
/// opens by itself, as Zyme Draw's Setup never opens its page.
const GUIDE: &str = "deck/opening";

/// Docs started on `entry`; an area's page is then seen, and never opens
/// itself again. If Docs can't be started, the room says so where it says
/// what went wrong: the deck editor's line, or the notice.
fn open_guide(app: &App, studio: &Rc<RefCell<Studio>>, entry: &str, area: Option<Area>) {
    let started = start_docs(entry);
    let mut s = studio.borrow_mut();
    let e = match started {
        Ok(()) => {
            if let Some(area) = area {
                s.guide_shown(area);
            }
            return;
        }
        Err(e) => e,
    };
    let said = format!("Couldn't open Docs: {e}");
    match (&mut s.editor, area) {
        (Some(editor), Some(Area::Editor)) => editor.save_error = Some(said),
        _ => s.notice = said,
    }
    show(app, &s);
}

/// The guide page a first visit asked for, opened in Docs, as Zyme Draw's
/// sheet opens itself on a first session and a first deck editor.
fn greet(app: &App, studio: &Rc<RefCell<Studio>>) {
    let greeting = studio.borrow_mut().take_greeting();
    if let Some(area) = greeting {
        open_guide(app, studio, area.page(), Some(area));
    }
}

/// Whether motion is reduced, from Deck's settings file ([444]).
fn show_motion(app: &App, studio: &Studio) {
    app.set_reduced_motion(zyme_deck::sound::reduced_motion(studio.settings_file().as_deref()));
}

/// The flip's sound for each card that turns over since the window last
/// showed it, as Zyme Draw's rides each flip's mount rather than a
/// click: a deal, a card coming to lie in the panel, the deck's top card
/// turned in place. A count that falls (a new session) turns nothing.
fn flip_sounds(app: &App, beats: u64, deals: u64, top: bool) {
    let up = |now: u64, was: i32| u64::try_from(was).is_ok_and(|was| now > was);
    let turns = [up(deals, app.get_deals()), up(beats, app.get_beats()), top && !app.get_top_shown()];
    for _ in turns.into_iter().filter(|&turned| turned) {
        play_flip(&zyme_deck::sound::flip());
    }
}

/// Plays the flip through PipeWire's player, never waited on.
#[cfg(not(test))]
fn play_flip(file: &Path) {
    // The benchmark deals in silence.
    if bench::running() {
        return;
    }
    zyme_deck::sound::play(file);
}

/// The tests' player: the file noted, nothing played.
#[cfg(test)]
fn play_flip(file: &Path) {
    tests::flip_played(file);
}

/// Starts Docs on `entry`, as its own program (`zyme_app::docs::show`).
#[cfg(not(test))]
fn start_docs(entry: &str) -> io::Result<()> {
    zyme_app::docs::show(entry)
}

/// The tests' Docs: the entry noted, no program started.
#[cfg(test)]
fn start_docs(entry: &str) -> io::Result<()> {
    tests::docs_started(entry)
}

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
            kind: faces::text_face(row.id).kind.into(),
            tint: tint(faces::text_face(row.id).tint),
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
    {
        // A first visit opens its guide.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_open_editor(move || {
            let Some(app) = weak.upgrade() else { return };
            studio.borrow_mut().open_editor(Vec::new());
            show(&app, &studio.borrow());
            greet(&app, &studio);
        });
    }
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
            let Some(app) = weak.upgrade() else { return };
            open_guide(&app, &studio, Area::Editor.page(), Some(Area::Editor));
        });
    }
}

#[cfg(test)]
mod tests;
