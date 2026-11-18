//! Shotgun: scatters square crops of an image into its output folder
//! (`apps/shotgun.md`). Load a picture (at random from the input folder with
//! Import, I, or chosen with Open image…, Mod + O; a `.zyme` flattened),
//! **Fire** to lay square "bullet holes" over it, **Reroll** to shoot again,
//! and **Export** to write every hole's crop, resampled to one square size,
//! as a PNG straight into the output folder. Nothing is written until you
//! export.
//!
//! The holes scatter uniformly over the whole picture, or cluster around a
//! point clicked on it (aimed, with a choke). Each blast comes from one seed
//! (`blast::fire`), so what's on screen is what's exported, and changing a
//! setting re-lays the same shot. Its folders are its own entry in the
//! central `io.json` (`shotgun`).
//!
//! The picture is a plain Slint `Image` with the holes as rectangles over
//! it: there's nothing to paint, so it doesn't need `zyme-canvas`.
//!
//! With arguments it's headless (`run`, `zyme-shotgun --run <file|folder|->`
//! and the window's settings as flags) and never starts Slint: the window's
//! code is linked in but sits idle, as Matte's does under `--run`.

mod blast;
mod run;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use blast::{Aim, Hole};
use futures_channel::oneshot;
use image::RgbaImage;
use slint::{ComponentHandle, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use zyme_io::{AppIo, Config, Draw, Drawn};

slint::include_modules!();

/// Shotgun's name in the central input/output config.
const SLUG: &str = "shotgun";

/// What Open image… offers: the rasters the input folder draws, and a
/// `.zyme` piece, flattened.
const OPENS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "zyme"];

/// How often a change to the config made elsewhere is looked for: the tick
/// Files follows it on.
const TICK: Duration = Duration::from_secs(1);

/// The picture being shot.
struct Source {
    pixels: Arc<RgbaImage>,
    /// Its file's name without the extension: the start of every crop's name.
    name: String,
    /// Where it was read from: what every crop records it was made from.
    path: PathBuf,
}

/// Everything Shotgun knows, with no window.
struct Studio {
    source: Option<Source>,
    aim: Aim,
    /// The side every crop is exported at.
    size: u32,
    /// The blast's seed: the holes on screen and the crops exported both
    /// come from it.
    seed: u64,
    /// Fire has been pressed for this picture: the holes show.
    fired: bool,
    holes: Vec<Hole>,
    rng: fastrand::Rng,
    /// Its entry in `io.json`. `None` without a home folder.
    io: Option<AppIo>,
    draw: Draw,
    /// A picture is being chosen or read: one at a time.
    loading: bool,
    /// A blast is being written.
    exporting: bool,
    status: String,
}

/// What a key leaves for the window to do.
#[derive(Debug, PartialEq, Eq)]
enum Then {
    /// The studio changed: show it.
    Show,
    Import,
    Open,
    Export,
    CloseSettings,
    Nothing,
}

/// What an export needs, sent to a worker thread.
struct Job {
    pixels: Arc<RgbaImage>,
    holes: Vec<Hole>,
    size: u32,
    folder: PathBuf,
    name: String,
    stamp: String,
    /// The picture shot, recorded as each crop's source.
    from: PathBuf,
}

impl Job {
    /// Writes the crops, then records each one's source in the folder's
    /// `.zyme-library.json` (`blast::record`). The crops are there even if
    /// the record can't be written: that's said, not a failure.
    fn run(&self) -> Result<Exported, String> {
        let written = blast::export(&self.pixels, &self.holes, self.size, &self.folder, &self.name, &self.stamp)?;
        let unrecorded = blast::record(&self.folder, &self.from, &written, &self.holes).err().map(|e| e.to_string());
        Ok(Exported { written, unrecorded })
    }
}

/// What an export wrote.
#[derive(Debug, Clone)]
struct Exported {
    written: Vec<PathBuf>,
    /// Why where the crops came from couldn't be recorded, if it couldn't.
    unrecorded: Option<String>,
}

impl Studio {
    fn new(io: Option<AppIo>, rng: fastrand::Rng) -> Studio {
        Studio {
            source: None,
            aim: Aim::default(),
            size: blast::SIZE,
            seed: 0,
            fired: false,
            holes: Vec::new(),
            rng,
            io,
            draw: Draw::new(),
            loading: false,
            exporting: false,
            status: String::new(),
        }
    }

    /// Lays the blast again from its seed, if it's been fired.
    fn relay(&mut self) {
        self.holes = match (&self.source, self.fired) {
            (Some(source), true) => blast::fire(source.pixels.width(), source.pixels.height(), &self.aim, self.seed),
            _ => Vec::new(),
        };
    }

    /// Fire: shows the blast the seed lays.
    fn fire(&mut self) -> bool {
        if self.source.is_none() {
            // Nothing to shoot: only the status line changes.
            self.status = "Import or open a picture first.".to_owned();
            return true;
        }
        self.fired = true;
        self.status = String::new();
        self.relay();
        true
    }

    /// Reroll: a new seed, fired.
    fn reroll(&mut self) -> bool {
        if self.source.is_none() {
            return self.fire();
        }
        self.seed = self.rng.u64(..);
        self.fire()
    }

    /// A click on the picture at (`x`, `y`) in its pixels: a new blast
    /// aimed there.
    fn aim_at(&mut self, x: f32, y: f32) -> bool {
        let Some(source) = &self.source else { return false };
        let (width, height) = (source.pixels.width() as f32, source.pixels.height() as f32);
        self.aim.at = Some((x.clamp(0.0, width), y.clamp(0.0, height)));
        self.reroll()
    }

    /// Back to scattering over the whole picture, the same seed.
    fn scatter(&mut self) -> bool {
        if self.aim.at.is_none() {
            return false;
        }
        self.aim.at = None;
        self.relay();
        true
    }

    /// The sliders moved: the same shot, laid with the new settings.
    fn set_aim(&mut self, count: f32, min_size: f32, max_size: f32, choke: f32) {
        self.aim.count = (count.round() as u32).clamp(1, blast::MAX_COUNT);
        self.aim.min_size = min_size;
        self.aim.max_size = max_size;
        self.aim.choke = choke;
        self.relay();
    }

    fn key(&mut self, text: &str, command: bool, settings: bool) -> Then {
        let show = |changed: bool| if changed { Then::Show } else { Then::Nothing };
        match (text.to_lowercase().as_str(), command) {
            ("\u{1b}", _) if settings => Then::CloseSettings,
            ("\u{1b}", _) => show(self.scatter()),
            ("o", true) => Then::Open,
            ("e", true) => Then::Export,
            ("i", false) => Then::Import,
            ("f", false) => show(self.fire()),
            ("r", false) => show(self.reroll()),
            _ => Then::Nothing,
        }
    }

    /// Draws a picture from the input folder as `io.json` has it now, or
    /// from `~/Zyme` if that folder is missing, saying so on the
    /// status line, as Z does.
    fn draw(&mut self) -> Result<Option<Drawn>, String> {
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

    /// A picture read from `from` becomes the one being shot: a new seed,
    /// not fired yet, scattered over the whole picture.
    fn land(&mut self, from: &Path, read: Result<RgbaImage, String>) -> bool {
        self.loading = false;
        let name = from.file_stem().map_or_else(|| "shot".to_owned(), |stem| stem.to_string_lossy().into_owned());
        match read {
            Ok(pixels) if pixels.width() > 0 && pixels.height() > 0 => {
                self.source = Some(Source { pixels: Arc::new(pixels), name, path: from.to_owned() });
                self.seed = self.rng.u64(..);
                self.fired = false;
                self.aim.at = None;
                self.holes.clear();
                true
            }
            Ok(_) => {
                self.status = format!("{name} is empty.");
                false
            }
            Err(e) => {
                self.status = format!("Couldn't read {name}: {e}");
                false
            }
        }
    }

    /// The output folder as set (made if it's missing when the blast is
    /// written, never swapped for the home folder), or Home when it's
    /// unlinked.
    fn output(&mut self) -> Option<PathBuf> {
        let io = self.io.as_mut()?;
        io.refresh();
        Some(io.export_folder())
    }

    fn can_export(&self) -> bool {
        self.fired && !self.holes.is_empty() && !self.exporting && self.source.is_some()
    }

    /// Export: what the worker needs to write the blast on screen, at
    /// `stamp`.
    fn export(&mut self, stamp: String) -> Option<Job> {
        if !self.can_export() {
            if !self.fired {
                self.status = "Fire first: nothing is written until there's a blast.".to_owned();
            }
            return None;
        }
        let Some(folder) = self.output() else {
            self.status = "No home folder to export to.".to_owned();
            return None;
        };
        let source = self.source.as_ref()?;
        self.exporting = true;
        self.status = format!("Exporting {}…", self.holes.len());
        Some(Job {
            pixels: Arc::clone(&source.pixels),
            holes: self.holes.clone(),
            size: self.size,
            folder,
            name: source.name.clone(),
            stamp,
            from: source.path.clone(),
        })
    }

    fn exported(&mut self, folder: &Path, result: Result<Exported, String>) {
        self.exporting = false;
        self.status = match result {
            Ok(Exported { written, unrecorded: None }) => format!("Exported {} to {}", written.len(), pretty(folder)),
            Ok(Exported { written, unrecorded: Some(e) }) => {
                format!("Exported {} to {} (where they came from wasn't recorded: {e})", written.len(), pretty(folder))
            }
            Err(e) => format!("Couldn't export: {e}"),
        };
    }
}

/// Reads a picture: a raster, or a `.zyme` piece flattened.
fn read(path: &Path) -> Result<RgbaImage, String> {
    if zyme_io::is_piece(path) {
        return zyme_format::load(path).map(|doc| zyme_format::flatten(&doc)).map_err(|e| e.to_string());
    }
    image::open(path).map(|image| image.to_rgba8()).map_err(|e| e.to_string())
}

/// A path as shown: the home folder as `~`.
fn pretty(path: &Path) -> String {
    match std::env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(Path::to_owned)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// Puts the studio on screen, all but the picture's pixels.
fn show(app: &App, studio: &Studio) {
    let holes: Vec<HoleBox> = studio
        .holes
        .iter()
        .enumerate()
        .map(|(index, hole)| HoleBox {
            x: hole.x as f32,
            y: hole.y as f32,
            side: hole.side as f32,
            number: format!("{:02}", index + 1).into(),
        })
        .collect();
    app.set_holes(ModelRc::new(VecModel::from(holes)));
    app.set_fired(studio.fired);
    app.set_has_picture(studio.source.is_some());
    if let Some(source) = &studio.source {
        app.set_source_name(source.name.as_str().into());
        app.set_picture_width(source.pixels.width() as i32);
        app.set_picture_height(source.pixels.height() as i32);
    }
    match studio.aim.at {
        Some((x, y)) => {
            app.set_aimed(true);
            app.set_aim_x(x);
            app.set_aim_y(y);
        }
        None => app.set_aimed(false),
    }
    app.set_size_index(blast::SIZES.iter().position(|&size| size == studio.size).map_or(-1, |i| i as i32));
    app.set_can_load(!studio.loading);
    app.set_can_export(studio.can_export());
    app.set_status(studio.status.as_str().into());
    show_folders(app, studio);
}

/// The settings panel's folders, and where the hints say pictures come from
/// and crops go.
fn show_folders(app: &App, studio: &Studio) {
    let Some(io) = &studio.io else {
        app.set_input_folder("no home folder".into());
        app.set_output_folder("no home folder".into());
        return;
    };
    let folders = io.folders();
    let input = io.input();
    // An input or output unlinked in Nodes reads as not set (17 November
    // 2026), and Choose… sets it again.
    app.set_input_folder(folders.input.as_deref().map_or_else(|| "not set".to_owned(), pretty).into());
    app.set_input_note(match &input {
        Some(zyme_io::Input { folder, missing: Some(_) }) => format!("Missing: drawing from {}", pretty(folder)).into(),
        None if io.takes_input() => "Not set: Import has nothing to draw from.".into(),
        _ => SharedString::new(),
    });
    app.set_draws_from(
        input.map_or_else(|| "an input folder, once one is set".to_owned(), |input| pretty(&input.folder)).into(),
    );
    app.set_output_folder(folders.output.as_deref().map_or_else(|| "not set".to_owned(), pretty).into());
    let (alarm, note) = match &folders.output {
        Some(output) if output.is_dir() => (false, "Export writes the crops here."),
        Some(_) => (true, "Missing: Export makes it again."),
        None => (true, "Not set: Export writes the crops into the home folder."),
    };
    app.set_output_alarm(alarm);
    app.set_output_note(note.into());
}

/// The picture's pixels for the window.
fn show_picture(app: &App, pixels: &RgbaImage) {
    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height());
    app.set_picture(slint::Image::from_rgba8(buffer));
}

/// Import: draws a picture from the input folder at random, then loads it.
fn import(app: &App, studio: &Rc<RefCell<Studio>>) {
    let drawn = {
        let mut s = studio.borrow_mut();
        if s.loading {
            return;
        }
        match s.draw() {
            Ok(Some(drawn)) => {
                s.loading = true;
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
    load(app, studio, drawn.path);
}

/// Open image…: asks Files' picker for a picture, then loads it.
fn open_image(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        let mut s = studio.borrow_mut();
        if s.loading {
            return;
        }
        s.loading = true;
        show(app, &s);
    }
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let picked = zyme_app::pick_file("Open an image", "Images", &OPENS).await;
        let Some(app) = app.upgrade() else { return };
        match picked {
            Some(path) => load(&app, &studio, path),
            None => {
                let mut s = studio.borrow_mut();
                s.loading = false;
                show(&app, &s);
            }
        }
    });
}

/// Reads a picture on a thread of its own, and makes it the one being shot.
fn load(app: &App, studio: &Rc<RefCell<Studio>>, path: PathBuf) {
    let (send, receive) = oneshot::channel();
    let from = path.clone();
    std::thread::spawn(move || {
        let _ = send.send(read(&from));
    });
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let read = receive.await.unwrap_or_else(|_| Err("the reader stopped".to_owned()));
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        if s.land(&path, read)
            && let Some(source) = &s.source
        {
            show_picture(&app, &source.pixels);
        }
        show(&app, &s);
    });
}

/// Export: writes the blast on a thread of its own.
fn export(app: &App, studio: &Rc<RefCell<Studio>>) {
    let job = {
        let mut s = studio.borrow_mut();
        let job = s.export(zyme_io::stamp_now());
        show(app, &s);
        let Some(job) = job else { return };
        job
    };
    let (send, receive) = oneshot::channel();
    let folder = job.folder.clone();
    std::thread::spawn(move || {
        let _ = send.send(job.run());
    });
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let result = receive.await.unwrap_or_else(|_| Err("the writer stopped".to_owned()));
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        s.exported(&folder, result);
        show(&app, &s);
    });
}

/// Asks for a folder and sets it as the input (`input`) or the output, in
/// `io.json` at once.
fn choose_folder(app: &App, studio: &Rc<RefCell<Studio>>, input: bool) {
    let title = if input { "Shotgun draws from" } else { "Shotgun exports to" };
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

/// Wires a callback that only needs the window and the studio.
fn on(app: &App, studio: &Rc<RefCell<Studio>>, act: fn(&App, &Rc<RefCell<Studio>>)) -> impl Fn() + 'static {
    let (weak, studio) = (app.as_weak(), Rc::clone(studio));
    move || {
        if let Some(app) = weak.upgrade() {
            act(&app, &studio);
        }
    }
}

/// Wires a callback that changes the studio and shows it if it changed.
fn change(app: &App, studio: &Rc<RefCell<Studio>>, act: fn(&mut Studio) -> bool) -> impl Fn() + 'static {
    let (weak, studio) = (app.as_weak(), Rc::clone(studio));
    move || {
        let Some(app) = weak.upgrade() else { return };
        let mut s = studio.borrow_mut();
        act(&mut s);
        show(&app, &s);
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        return run::headless(args);
    }
    match window() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("zyme-shotgun: {e}");
            ExitCode::FAILURE
        }
    }
}

/// No arguments: the window.
fn window() -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    app.set_mod_name(if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" }.into());
    app.set_sizes(ModelRc::new(VecModel::from(blast::SIZES.iter().map(|&size| size as i32).collect::<Vec<_>>())));
    let aim = Aim::default();
    app.set_count(aim.count as f32);
    app.set_min_size(aim.min_size);
    app.set_max_size(aim.max_size);
    app.set_choke(aim.choke);
    // Joining adds Shotgun's entry at the defaults the first time, and
    // makes its folders.
    let (io, error) = match Config::open() {
        Some(config) => {
            let (io, error) = config.join(SLUG, true);
            (Some(io), error.map(|e| format!("Settings: {e}")))
        }
        None => (None, Some("No home folder: nothing to import.".to_owned())),
    };
    let studio = Rc::new(RefCell::new(Studio::new(io, fastrand::Rng::new())));
    if let Some(e) = error {
        eprintln!("zyme-shotgun: {e}");
        studio.borrow_mut().status = e;
    }
    show(&app, &studio.borrow());

    app.on_import(on(&app, &studio, import));
    app.on_open_image(on(&app, &studio, open_image));
    app.on_export(on(&app, &studio, export));
    app.on_fire(change(&app, &studio, Studio::fire));
    app.on_reroll(change(&app, &studio, Studio::reroll));
    app.on_scatter(change(&app, &studio, Studio::scatter));
    app.on_choose_input(on(&app, &studio, |app, studio| choose_folder(app, studio, true)));
    app.on_choose_output(on(&app, &studio, |app, studio| choose_folder(app, studio, false)));
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_aim(move |x, y| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.aim_at(x, y);
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_settings_changed(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.set_aim(app.get_count(), app.get_min_size(), app.get_max_size(), app.get_choke());
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_size_chosen(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Some(&size) = usize::try_from(index).ok().and_then(|i| blast::SIZES.get(i)) else { return };
            let mut s = studio.borrow_mut();
            s.size = size;
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_dispatch(move |text, command| {
            let Some(app) = weak.upgrade() else { return false };
            let then = studio.borrow_mut().key(&text, command, app.get_settings_open());
            match then {
                Then::Show => show(&app, &studio.borrow()),
                Then::Import => import(&app, &studio),
                Then::Open => open_image(&app, &studio),
                Then::Export => export(&app, &studio),
                Then::CloseSettings => app.set_settings_open(false),
                Then::Nothing => return false,
            }
            true
        });
    }

    // A change made elsewhere (Files' menus, Nodes, a rename followed)
    // shows within a second. One stat a second when nothing changed.
    let tick = slint::Timer::default();
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        tick.start(slint::TimerMode::Repeated, TICK, move || {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut s) = studio.try_borrow_mut() else { return };
            if s.io.as_mut().is_some_and(AppIo::refresh) || app.get_settings_open() {
                show_folders(&app, &s);
            }
        });
    }

    app.run()
}

#[cfg(test)]
mod tests;
