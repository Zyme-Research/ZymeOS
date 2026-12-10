//! The Upscaler's window ([408], `apps/upscaler.md`): [`Queue`] on screen.
//! Pictures come in by Import (I, at random from the input folder), Open
//! image… (Mod + O), Open folder… (Mod + Shift + O) or a drop, and wait as
//! tiles, where a click takes one out; Upscale (Mod + Return) sends every
//! waiting one to the worker thread, which runs them one after another,
//! each tile marked while it runs and showing its before/after when done,
//! its result already written; a finished one's right-click menu shows the
//! result in Files (Show in output folder, [418]). Its folders are its own entry in `io.json`
//! (`upscaler`), followed within a second, as Matte's.
//!
//! Only `zyme-upscaler` with no arguments comes here: `--run` never starts
//! Slint.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use futures_core::Stream;
use image::RgbaImage;
use slint::{ComponentHandle, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use zyme_io::{AppIo, Config};
use zyme_upscaler::{Scale, Upscaler, default_tile};

use crate::SLUG;
use crate::queue::{Event, Job, Look, Queue, State, TILES, pretty};

slint::include_modules!();

/// What Open image… offers: the rasters the input folder draws, and a
/// `.zyme` piece, flattened.
const OPENS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "zyme"];

/// How often a change to the config made elsewhere is looked for: the tick
/// Files follows it on.
const TICK: Duration = Duration::from_secs(1);

/// What a key leaves for the window to do.
#[derive(Debug, PartialEq, Eq)]
enum Then {
    Import,
    OpenImage,
    OpenFolder,
    Upscale,
    NotNow,
    Nothing,
}

/// The keys, Matte's: I imports, Mod + O opens a picture, Mod + Shift + O a
/// folder, Mod + Return upscales what waits, Esc answers the warning no.
/// Clear is click only.
fn key(text: &str, command: bool, shift: bool, warning: bool) -> Then {
    match (text.to_lowercase().as_str(), command, shift) {
        ("\u{1b}", _, _) if warning => Then::NotNow,
        ("o", true, false) => Then::OpenImage,
        ("o", true, true) => Then::OpenFolder,
        ("\n" | "\r", true, _) => Then::Upscale,
        ("i", false, false) => Then::Import,
        _ => Then::Nothing,
    }
}

/// The window's side of things: the queue, the looker's and the worker's
/// channels, and the tiles as shown.
struct Window {
    queue: Queue,
    looks: mpsc::Sender<Look>,
    jobs: mpsc::Sender<Job>,
    tiles: Rc<VecModel<Tile>>,
    /// Each tile's revision as shown.
    shown: Vec<u64>,
}

impl Window {
    fn look(&self, looks: Vec<Look>) {
        for look in looks {
            let _ = self.looks.send(look);
        }
    }

    fn send(&self, jobs: Vec<Job>) {
        for job in jobs {
            let _ = self.jobs.send(job);
        }
    }
}

/// A picture for the window.
fn image(pixels: &RgbaImage) -> slint::Image {
    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height());
    slint::Image::from_rgba8(buffer)
}

/// What a tile says under its picture.
fn note(state: &State, size: Option<(u32, u32)>, scale: Scale) -> String {
    let sized = |(width, height): (u32, u32)| format!("{width} × {height}");
    match state {
        State::Waiting => match size {
            Some(size) => {
                let (width, height) = zyme_upscaler::tile::result_size(size.0, size.1, scale);
                format!("WAITING · {} → {width} × {height}", sized(size))
            }
            None => "WAITING".to_owned(),
        },
        State::Queued => "QUEUED".to_owned(),
        State::Running => "UPSCALING…".to_owned(),
        State::Done { size: result, .. } => match size {
            Some(size) => format!("{} → {}", sized(size), sized(*result)),
            None => sized(*result),
        },
        State::Failed(_) => "COULDN'T UPSCALE".to_owned(),
    }
}

/// Puts the queue on screen: the tiles that changed, the counts, the
/// controls and the status line.
fn show(app: &App, w: &mut Window) {
    let queue = &w.queue;
    // A waiting tile's note follows the scale, so all are redrawn on a
    // change; a shorter queue is redrawn whole.
    let scale_changed = app.get_scale() != i32::from(queue.scale == Scale::X4);
    if queue.items.len() < w.shown.len() || scale_changed {
        w.tiles.set_vec(Vec::new());
        w.shown.clear();
    }
    for (index, item) in queue.items.iter().enumerate() {
        if w.shown.get(index) == Some(&item.revision) {
            continue;
        }
        let tile = Tile {
            picture: item.shown.as_ref().map(image).unwrap_or_default(),
            has_picture: item.shown.is_some(),
            name: item.name.as_str().into(),
            note: note(&item.state, item.size, queue.scale).into(),
            waiting: item.state == State::Waiting,
            running: item.state == State::Running,
            done: matches!(item.state, State::Done { .. }),
            failed: matches!(item.state, State::Failed(_)),
        };
        if index < w.shown.len() {
            w.tiles.set_row_data(index, tile);
            w.shown[index] = item.revision;
        } else {
            w.tiles.push(tile);
            w.shown.push(item.revision);
        }
    }
    app.set_count(queue.items.len() as i32);
    app.set_waiting(queue.waiting() as i32);
    app.set_busy(queue.busy() as i32);
    app.set_can_upscale(queue.can_upscale());
    app.set_can_clear(queue.can_clear());
    app.set_scale(i32::from(queue.scale == Scale::X4));
    app.set_denoise(queue.denoise);
    app.set_tile_size(TILES.iter().position(|&tile| tile == queue.tile).unwrap_or(0) as i32);
    app.set_status(queue.status.as_str().into());
    app.set_engine(queue.engine_line().into());
    app.set_engine_note(queue.engine_note().into());
    app.set_warning(queue.warning.as_deref().unwrap_or_default().into());
    show_folders(app, &queue.io);
}

/// Where results go, and where Import draws from.
fn show_folders(app: &App, io: &Option<AppIo>) {
    let Some(io) = io else {
        app.set_output_folder("no home folder".into());
        app.set_output_note("Nothing can be written without one.".into());
        app.set_output_alarm(true);
        return;
    };
    let folders = io.folders();
    app.set_draws_from(
        io.input().map_or_else(|| "an input folder, once one is set".to_owned(), |input| pretty(&input.folder)).into(),
    );
    app.set_output_folder(pretty(&io.export_folder()).into());
    let (alarm, note) = match &folders.output {
        Some(output) if output.is_dir() => {
            (false, "Each result is written here as a PNG, named <picture>-<time>-x2 or -x4, recording its source.")
        }
        Some(_) => (true, "Missing: the next Upscale makes it again."),
        None => (true, "Not set: results go into the home folder. Set it in Nodes or from Files."),
    };
    app.set_output_alarm(alarm);
    app.set_output_note(note.into());
}

type Shared = Rc<RefCell<Window>>;

/// Takes in `paths`: they wait for Upscale, and the looker reads them.
fn take(app: &App, shared: &Shared, paths: &[PathBuf]) {
    let mut w = shared.borrow_mut();
    let looks = w.queue.add(paths);
    w.look(looks);
    show(app, &mut w);
}

fn import(app: &App, shared: &Shared) {
    let mut w = shared.borrow_mut();
    let looks = w.queue.import();
    w.look(looks);
    show(app, &mut w);
}

/// Upscale, or the warning answered: what's sent goes to the worker.
fn send(app: &App, shared: &Shared, act: fn(&mut Queue) -> Vec<Job>) {
    let mut w = shared.borrow_mut();
    let jobs = act(&mut w.queue);
    w.send(jobs);
    show(app, &mut w);
}

/// Open image… or Open folder…: Files' picker, then taken in.
fn open(app: &App, shared: &Shared, folder: bool) {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    let _ = slint::spawn_local(async move {
        let picked = if folder {
            zyme_app::pick_folder("Upscaler upscales every picture in").await
        } else {
            zyme_app::pick_file("Open an image", "Images", &OPENS).await
        };
        let (Some(app), Some(path)) = (weak.upgrade(), picked) else { return };
        take(&app, &shared, &[path]);
    });
}

/// The Docs entry the tiles' right-click menu opens (`ZDocs`).
const DOCS: &str = "upscaler/index";

/// Starts Files on `path` (`zyme-files <path>`): a file's folder with the
/// file selected, or a folder. A thread waits for it to close, so it's never
/// left a zombie. Fails only if Files can't be started. *As Files' own "Open
/// in Orb" starts Orb, kept here rather than in `zyme-app`: one caller.*
fn start_files(path: &Path) -> std::io::Result<()> {
    let mut child = std::process::Command::new(files_program()).arg(path).spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// `zyme-files` beside this program's executable (`/usr/bin` when
/// installed, `target/debug` in development), or else wherever `PATH`
/// finds it.
fn files_program() -> PathBuf {
    let name = format!("zyme-files{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)))
        .filter(|sibling| sibling.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

/// What a tile's right-click menu chose, for the tile at `index`.
fn menu_chosen(queue: &mut Queue, index: usize, id: &str, start: impl FnOnce(&Path) -> std::io::Result<()>) {
    match id {
        "show-in-folder" => queue.show_in_folder(index, start),
        "show-documentation" => {
            if let Err(e) = zyme_app::docs::show(DOCS) {
                queue.status = format!("Couldn't open Docs: {e}");
            }
        }
        _ => {}
    }
}

/// Wires a callback that only needs the window and the queue.
fn on(app: &App, shared: &Shared, act: fn(&App, &Shared)) -> impl Fn() + 'static {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    move || {
        if let Some(app) = weak.upgrade() {
            act(&app, &shared);
        }
    }
}

/// Wires a callback that changes the queue, then shows it.
fn change<T: 'static>(app: &App, shared: &Shared, act: fn(&mut Queue, T)) -> impl Fn(T) + 'static {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    move |value| {
        let Some(app) = weak.upgrade() else { return };
        let mut w = shared.borrow_mut();
        act(&mut w.queue, value);
        show(&app, &mut w);
    }
}

/// Opens the window and runs it until it's closed.
pub fn run() -> ExitCode {
    match window() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("zyme-upscaler: {e}");
            ExitCode::FAILURE
        }
    }
}

fn window() -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    app.set_mod_name(if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" }.into());
    app.set_auto_tile(format!("Auto ({})", default_tile()).into());
    // Joining adds the Upscaler's entry at the defaults the first time, and
    // makes its folders.
    let (io, error) = match Config::open() {
        Some(config) => {
            let (io, error) = config.join(SLUG, true);
            (Some(io), error.map(|e| format!("Settings: {e}")))
        }
        None => (None, Some("No home folder: nothing to import or write into.".to_owned())),
    };
    let mut queue = Queue::new(io);
    if let Some(e) = error {
        eprintln!("zyme-upscaler: {e}");
        queue.status = e;
    }

    // The worker: one thread, one picture after another, the model loaded
    // first so the engine is named at once, its word coming back to the UI
    // thread through `heard`. The looker beside it reads the waiting
    // pictures' small copies and sizes, so they show while a run goes on.
    let (jobs, queued) = mpsc::channel::<Job>();
    let (looks, looking) = mpsc::channel::<Look>();
    let (events, mut heard) = futures_channel::mpsc::unbounded::<Event>();
    {
        let (batch, events) = (Arc::clone(&queue.batch), events.clone());
        std::thread::spawn(move || {
            crate::queue::look(&looking, &batch, |event| {
                let _ = events.unbounded_send(event);
            });
        });
    }
    {
        let (batch, denoise) = (Arc::clone(&queue.batch), queue.denoise);
        std::thread::spawn(move || {
            let open = |denoise| {
                // On ONNX Runtime ([459]), the threads by its default.
                Upscaler::open(zyme_upscaler::Options { denoise, ..Default::default() })
            };
            crate::queue::work(&queued, &batch, denoise, open, |event| {
                let _ = events.unbounded_send(event);
            });
        });
    }

    let tiles = Rc::new(VecModel::<Tile>::default());
    app.set_tiles(ModelRc::from(Rc::clone(&tiles)));
    let shared = Rc::new(RefCell::new(Window { queue, looks, jobs, tiles, shown: Vec::new() }));
    show(&app, &mut shared.borrow_mut());

    {
        let (weak, shared) = (app.as_weak(), Rc::clone(&shared));
        let _ = slint::spawn_local(async move {
            while let Some(event) = std::future::poll_fn(|cx| Pin::new(&mut heard).poll_next(cx)).await {
                let Some(app) = weak.upgrade() else { return };
                let mut w = shared.borrow_mut();
                w.queue.heard(event);
                show(&app, &mut w);
            }
        });
    }

    app.on_import(on(&app, &shared, import));
    app.on_open_image(on(&app, &shared, |app, shared| open(app, shared, false)));
    app.on_open_folder(on(&app, &shared, |app, shared| open(app, shared, true)));
    app.on_upscale(on(&app, &shared, |app, shared| send(app, shared, Queue::upscale)));
    app.on_go_on(on(&app, &shared, |app, shared| send(app, shared, Queue::go_on)));
    app.on_not_now(on(&app, &shared, |app, shared| {
        let mut w = shared.borrow_mut();
        w.queue.not_now();
        show(app, &mut w);
    }));
    app.on_clear(on(&app, &shared, |app, shared| {
        let mut w = shared.borrow_mut();
        w.queue.clear();
        show(app, &mut w);
    }));
    app.on_tile_clicked(change(&app, &shared, |queue, index: i32| {
        if let Ok(index) = usize::try_from(index) {
            queue.remove(index);
        }
    }));
    // A finished tile's right-click menu (only a finished one has it, as
    // `Queue::result` has a file only for one).
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(&shared));
        app.on_tile_menu_chosen(move |index, id| {
            let (Some(app), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else { return };
            let mut w = shared.borrow_mut();
            menu_chosen(&mut w.queue, index, &id, start_files);
            show(&app, &mut w);
        });
    }
    app.on_scale_chosen(change(&app, &shared, |queue, index: i32| {
        queue.scale = if index == 1 { Scale::X4 } else { Scale::X2 };
    }));
    app.on_denoise_changed(change(&app, &shared, |queue, denoise: f32| {
        // Two places are as fine as the slider is worth; the record says
        // what was run.
        queue.denoise = ((denoise * 100.0).round() / 100.0).clamp(0.0, 1.0);
    }));
    app.on_tile_chosen(change(&app, &shared, |queue, index: i32| {
        queue.tile = usize::try_from(index).ok().and_then(|index| TILES.get(index).copied()).flatten();
    }));
    app.on_carries_files(|data| data.has_file_paths());
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(&shared));
        app.on_files_dropped(move |data| {
            let Some(app) = weak.upgrade() else { return };
            let paths: Vec<PathBuf> =
                data.file_paths().map(|paths| paths.map(Path::to_owned).collect()).unwrap_or_default();
            if !paths.is_empty() {
                take(&app, &shared, &paths);
            }
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(&shared));
        app.on_dispatch(move |text, command, shift| {
            let Some(app) = weak.upgrade() else { return false };
            match key(&text, command, shift, !app.get_warning().is_empty()) {
                Then::Import => import(&app, &shared),
                Then::OpenImage => open(&app, &shared, false),
                Then::OpenFolder => open(&app, &shared, true),
                Then::Upscale => send(&app, &shared, Queue::upscale),
                Then::NotNow => app.invoke_not_now(),
                Then::Nothing => return false,
            }
            true
        });
    }

    // A change made elsewhere (Files' menus, Nodes, a rename followed)
    // shows within a second. One stat a second when nothing changed.
    let tick = slint::Timer::default();
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(&shared));
        tick.start(slint::TimerMode::Repeated, TICK, move || {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut w) = shared.try_borrow_mut() else { return };
            if w.queue.io.as_mut().is_some_and(AppIo::refresh) {
                show_folders(&app, &w.queue.io);
            }
        });
    }

    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queue::Finished;
    use crate::queue::Unloaded;

    fn window_for(app: &App, queue: Queue) -> Window {
        let (jobs, _queued) = mpsc::channel();
        let (looks, _looking) = mpsc::channel();
        let tiles = Rc::new(VecModel::<Tile>::default());
        app.set_tiles(ModelRc::from(Rc::clone(&tiles)));
        Window { queue, looks, jobs, tiles, shown: Vec::new() }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-upscaler-window-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[test]
    fn keys_follow_mattes() {
        assert_eq!(key("i", false, false, false), Then::Import);
        assert_eq!(key("I", false, true, false), Then::Nothing, "Shift + I isn't Import");
        assert_eq!(key("o", true, false, false), Then::OpenImage);
        assert_eq!(key("O", true, true, false), Then::OpenFolder);
        assert_eq!(key("\n", true, false, false), Then::Upscale);
        assert_eq!(key("\n", false, false, false), Then::Nothing, "Return alone isn't Upscale");
        assert_eq!(key("\u{1b}", false, false, true), Then::NotNow);
        assert_eq!(key("\u{1b}", false, false, false), Then::Nothing);
    }

    #[test]
    fn the_grid_shows_each_tile_as_it_changes() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let dir = scratch("grid");
        let config = Config::at(dir.join("io.json"), dir.join("Zyme"));
        let mut w = window_for(&app, Queue::new(Some(config.join(SLUG, true).0)));
        let picture = RgbaImage::from_pixel(40, 30, image::Rgba([200, 20, 20, 255]));
        for name in ["a.png", "b.png"] {
            picture.save(dir.join(name)).expect("a picture");
        }
        let looks = w.queue.add(&[dir.join("a.png"), dir.join("b.png")]);
        show(&app, &mut w);
        let tile = |w: &Window, index: usize| w.tiles.row_data(index).expect("a tile");
        assert_eq!((app.get_count(), app.get_waiting(), w.tiles.row_count()), (2, 2, 2));
        assert_eq!(tile(&w, 0).note, "WAITING");
        assert!(app.get_can_upscale() && app.get_engine() == "loading the model…");
        w.queue.heard(Event::Looked {
            batch: 0,
            id: looks[0].id,
            picture: Some((crate::queue::small(&picture), (40, 30))),
        });
        w.queue.heard(Event::Engine(Ok(())));
        show(&app, &mut w);
        assert!(tile(&w, 0).has_picture && tile(&w, 0).waiting);
        assert_eq!(tile(&w, 0).note, "WAITING · 40 × 30 → 80 × 60");
        assert_eq!(app.get_engine(), "on ONNX Runtime");
        // 4× chosen: the waiting notes follow.
        w.queue.scale = Scale::X4;
        show(&app, &mut w);
        assert_eq!(tile(&w, 0).note, "WAITING · 40 × 30 → 160 × 120");

        let jobs = w.queue.upscale();
        assert_eq!(jobs.len(), 2);
        w.queue.heard(Event::Started { batch: 0, id: jobs[0].id });
        show(&app, &mut w);
        assert!(tile(&w, 0).running && tile(&w, 0).note == "UPSCALING…");
        assert_eq!(tile(&w, 1).note, "QUEUED");
        assert!(!app.get_can_upscale() && !app.get_can_clear() && app.get_busy() == 2);
        let done =
            Finished { file: dir.join("Upscaler/a-x4.png"), size: (160, 120), preview: RgbaImage::new(160, 120) };
        w.queue.heard(Event::Done { batch: 0, id: jobs[0].id, result: Ok(done) });
        w.queue.heard(Event::Started { batch: 0, id: jobs[1].id });
        w.queue.heard(Event::Done { batch: 0, id: jobs[1].id, result: Err("it's empty".to_owned()) });
        show(&app, &mut w);
        assert!(tile(&w, 0).done && tile(&w, 0).note == "40 × 30 → 160 × 120");
        assert!(tile(&w, 1).failed && tile(&w, 1).note == "COULDN'T UPSCALE");
        assert_eq!(app.get_status(), "Couldn't upscale b: it's empty");
        assert!(app.get_can_clear());
        w.queue.clear();
        show(&app, &mut w);
        assert_eq!((app.get_count(), w.tiles.row_count()), (0, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A finished tile's menu: Show in output folder hands its result to
    /// Files (a stand-in here, so nothing is started), and an id it doesn't
    /// know does nothing.
    #[test]
    fn the_tile_menu_shows_the_result() {
        let dir = scratch("menu");
        let config = Config::at(dir.join("io.json"), dir.join("Zyme"));
        let mut queue = Queue::new(Some(config.join(SLUG, true).0));
        RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255])).save(dir.join("a.png")).expect("a picture");
        queue.add(&[dir.join("a.png")]);
        let jobs = queue.upscale();
        let file = dir.join("Upscaler/a-x2.png");
        std::fs::create_dir_all(dir.join("Upscaler")).expect("the output folder");
        std::fs::write(&file, b"a result").expect("a result");
        let done = Finished { file: file.clone(), size: (8, 8), preview: RgbaImage::new(8, 8) };
        queue.heard(Event::Started { batch: 0, id: jobs[0].id });
        queue.heard(Event::Done { batch: 0, id: jobs[0].id, result: Ok(done) });
        let handed = RefCell::new(Vec::new());
        let start = |path: &Path| {
            handed.borrow_mut().push(path.to_owned());
            Ok(())
        };
        menu_chosen(&mut queue, 0, "something-else", start);
        assert!(handed.borrow().is_empty());
        menu_chosen(&mut queue, 0, "show-in-folder", start);
        assert_eq!(handed.borrow().as_slice(), [file]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The window stops at its minimum size and nothing is cut off there
    /// (`core/app-feel.md` §3.15): empty, with more tiles than the grid
    /// holds, without ONNX Runtime, and with the warning up.
    #[test]
    fn nothing_is_cut_off_at_the_minimum_size() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let mut w = window_for(&app, Queue::new(None));
        show(&app, &mut w);
        zyme_app::testing::assert_fits_at_minimum(&app);

        let dir = scratch("minimum");
        let picture = RgbaImage::from_pixel(40, 30, image::Rgba([200, 20, 20, 255]));
        let paths: Vec<_> = (0..14)
            .map(|index| dir.join(format!("a picture with a long name that runs past its tile {index}.png")))
            .collect();
        for path in &paths {
            picture.save(path).expect("a picture");
        }
        w.queue.add(&paths);
        w.queue.heard(Event::Engine(Err(Unloaded::NoRuntime(
            "the Upscaler can't run here: ONNX Runtime can't be loaded (libonnxruntime.so.1: cannot open shared \
             object file). On Zyme OS it comes with the zyme-onnxruntime package"
                .to_owned(),
        ))));
        w.queue.status = "Upscaling 3 of 14… with a status line long enough to run past the top bar".into();
        show(&app, &mut w);
        zyme_app::testing::assert_fits_at_minimum(&app);
        w.queue.warning = Some(
            "Very large results, over 8192 px on a side: one becomes 20000 × 12000 (about 5 min); two \
             becomes 16000 × 16000 (about 6 min); three becomes 9000 × 9000 (about 2 min), and 4 more."
                .to_owned(),
        );
        show(&app, &mut w);
        zyme_app::testing::assert_fits_at_minimum(&app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// At each window width the tiles stretch so a line fills the grid: the
    /// last tile's right edge is the grid's, less the 12px gap, and the
    /// column count is the one the 196px tile gave before the stretch
    /// ([524]).
    fn assert_lines_fill_the_grid(app: &App) {
        use i_slint_backend_testing::ElementHandle;
        use slint::LogicalSize;
        for width in [720.0, 913.0, 1180.0, 1600.0] {
            app.window().set_size(LogicalSize::new(width, 800.0));
            let grid = ElementHandle::find_by_element_id(app, "App::grid").next().expect("the grid");
            let room = grid.size().width - 16.0;
            let right = grid.absolute_position().x + grid.size().width - 12.0;
            let cells: Vec<_> = ElementHandle::find_by_element_id(app, "App::cell").collect();
            let top = cells.iter().map(|cell| cell.absolute_position().y).fold(f32::INFINITY, f32::min);
            let line: Vec<_> = cells.iter().filter(|cell| cell.absolute_position().y == top).collect();
            assert_eq!(line.len(), (room / 196.0).floor().max(1.0) as usize, "columns as before at {width}");
            let edge = line.iter().map(|cell| cell.absolute_position().x + cell.size().width).fold(0.0, f32::max);
            assert!((edge - right).abs() < 0.5, "the line ends at {edge}, the grid at {right}, {width} wide");
            assert!(line.iter().all(|cell| cell.size().width >= 184.0), "no tile under its size at {width}");
        }
    }

    #[test]
    fn a_line_of_tiles_fills_the_grid_at_every_width() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let mut w = window_for(&app, Queue::new(None));
        let dir = scratch("fill");
        let picture = RgbaImage::from_pixel(40, 30, image::Rgba([200, 20, 20, 255]));
        let paths: Vec<_> = (0..12).map(|index| dir.join(format!("{index}.png"))).collect();
        for path in &paths {
            picture.save(path).expect("a picture");
        }
        w.queue.add(&paths);
        show(&app, &mut w);
        assert_lines_fill_the_grid(&app);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
