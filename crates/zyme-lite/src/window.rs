//! Zyme Lite's window ([404], `apps/lite.md`): [`Lite`] on screen, its
//! worker on a thread of its own ([`crate::app::work`]). At open it checks
//! the engine's files and either goes straight to Start or asks to
//! download them; Start draws two pictures from the input folder, blends,
//! saves into the output folder and goes again until Stop; Threads is kept
//! in the session's settings (`zyme_settings::lite`). Its folders are its
//! own entry in `io.json` (`lite`), followed within a second, as Matte's.
//!
//! Only `zyme-lite` with no arguments comes here: the headless commands
//! never start Slint.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use futures_core::Stream;
use image::RgbImage;
use slint::{ComponentHandle, Rgb8Pixel, SharedPixelBuffer, SharedString};
use zyme_io::{AppIo, Config, Input};
use zyme_lite::{Backend, models, threads};
use zyme_settings::Store;

use crate::SLUG;
use crate::app::{self, Event, Job, Lite, Phase};

slint::include_modules!();

/// How often a change to the folders made elsewhere is looked for.
const TICK: Duration = Duration::from_secs(1);

/// The three licences the models come under, as the release carries them
/// ([410]'s bundle, `blendbench/tools/onnx_release/`), readable before
/// anything is downloaded.
const LICENCES: [(&str, &str); 3] = [
    (
        "STABLE DIFFUSION 1.5 · CREATIVEML OPEN RAIL-M",
        include_str!("../../../blendbench/tools/onnx_release/licence-sd15.txt"),
    ),
    ("LCM LORA · CREATIVEML OPEN RAIL++-M", include_str!("../../../blendbench/tools/onnx_release/licence-lcm-lora.md")),
    ("TAESD · MIT", include_str!("../../../blendbench/tools/onnx_release/licence-taesd.txt")),
];

/// What a key leaves for the window to do.
#[derive(Debug, PartialEq, Eq)]
enum Then {
    StartOrStop,
    CloseLicence,
    Nothing,
}

/// The keys: Mod + Return starts or stops, as Matte's cuts; Esc closes a
/// licence.
fn key(text: &str, command: bool, licence_open: bool) -> Then {
    match (text, command) {
        ("\u{1b}", _) if licence_open => Then::CloseLicence,
        ("\n" | "\r", true) => Then::StartOrStop,
        _ => Then::Nothing,
    }
}

/// The window's side of things.
struct Window {
    lite: Lite,
    io: Option<AppIo>,
    settings: Option<Store>,
    jobs: mpsc::Sender<Job>,
    stop: Arc<AtomicBool>,
    models: PathBuf,
    /// This machine's default thread count.
    default_threads: usize,
    memory: Option<(String, bool)>,
}

impl Window {
    fn send(&self, job: Option<Job>) {
        if let Some(job) = job {
            let _ = self.jobs.send(job);
        }
    }

    /// Saves a change to Lite's area of the settings; a store that can't be
    /// written only means the choice isn't kept.
    fn save(&self, change: impl FnOnce(&mut zyme_settings::Settings)) {
        if let Some(store) = &self.settings
            && let Err(e) = store.change(change)
        {
            eprintln!("zyme-lite: settings.json: {e}");
        }
    }
}

type Shared = Rc<RefCell<Window>>;

/// A path for the window: `~` for the home folder.
fn pretty(path: &Path) -> String {
    match std::env::home_dir().and_then(|home| path.strip_prefix(&home).ok().map(Path::to_owned)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

fn picture(pixels: &RgbImage) -> slint::Image {
    let buffer = SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height());
    slint::Image::from_rgb8(buffer)
}

/// The folders as `io.json` has them now.
fn folders(io: Option<&AppIo>) -> (String, String) {
    let Some(io) = io else { return ("no home folder".into(), "no home folder".into()) };
    let input = match io.input() {
        None => "not set".to_owned(),
        Some(Input { missing: Some(chosen), .. }) => format!("{} (missing)", pretty(&chosen)),
        Some(input) => pretty(&input.folder),
    };
    (input, pretty(&io.export_folder()))
}

/// Where Start draws from: the input folder as set, or why there's none.
/// A missing folder is said and nothing is drawn: Lite doesn't take
/// zyme-io's fallback (`~/Zyme`) in its place ([539]).
fn draw_from(io: &AppIo) -> Result<PathBuf, String> {
    match io.input() {
        None => Err("No input folder is set: link one in Nodes.".into()),
        Some(Input { missing: Some(chosen), .. }) => Err(app::missing_input(&pretty(&chosen))),
        Some(input) => Ok(input.folder),
    }
}

/// Puts the state on screen.
fn show(app: &App, w: &Window) {
    let lite = &w.lite;
    app.set_phase(match lite.phase {
        Phase::Checking => 0,
        Phase::Prompt(_) => 1,
        Phase::Fetching(_) => 2,
        Phase::Failed { .. } => 3,
        Phase::Ready => 4,
        Phase::Removing => 5,
    });
    let (heading, words) = lite.words(&pretty(&w.models));
    app.set_heading(heading.into());
    app.set_words(words.into());
    app.set_primary_text(lite.primary_text().into());
    app.set_secondary_text(if lite.offers_fallback() { "Use candle instead" } else { "" }.into());
    let (name, bytes, fraction) = app::progress_lines(match &lite.phase {
        Phase::Fetching(progress) => progress.as_ref(),
        _ => None,
    });
    app.set_file_name(name.into());
    app.set_file_bytes(bytes.into());
    app.set_fraction(fraction);
    app.set_stopping_download(lite.stopping_download);
    app.set_running(lite.running);
    app.set_stopping(lite.stopping);
    app.set_can_start(lite.can_start());
    app.set_count(i32::try_from(lite.count).unwrap_or(i32::MAX));
    app.set_status(lite.status.as_str().into());
    app.set_picture_name(lite.last.as_deref().map(pretty).unwrap_or_default().into());
    app.set_threads(lite.threads as f32);
    app.set_threads_note(lite.threads_note(w.default_threads).into());
    app.set_engine(app::engine_line(lite.engine).into());
    let (input, output) = folders(w.io.as_ref());
    app.set_input_folder(input.into());
    app.set_output_folder(output.into());
    let (memory, alarm) = w.memory.clone().unwrap_or_default();
    app.set_memory(memory.into());
    app.set_memory_alarm(alarm);
    let models = match lite.phase {
        Phase::Ready => format!("In {}: kept between pictures, checked against their pins.", pretty(&w.models)),
        _ => format!("Kept in {}.", pretty(&w.models)),
    };
    app.set_models(models.into());
    app.set_can_remove(lite.can_remove());
}

/// Start: the folders as they are now, the count as chosen.
fn start_run(app: &App, shared: &Shared) {
    let mut w = shared.borrow_mut();
    let Some(io) = &w.io else {
        w.lite.status = "No home folder: nowhere to draw from or save into.".into();
        show(app, &w);
        return;
    };
    let input = match draw_from(io) {
        Ok(input) => input,
        Err(said) => {
            w.lite.status = said;
            show(app, &w);
            return;
        }
    };
    let (output, skip) = (io.export_folder(), io.config().skipped());
    let job = w.lite.start(input, output, skip);
    w.send(job);
    show(app, &w);
}

fn stop_run(app: &App, shared: &Shared) {
    let mut w = shared.borrow_mut();
    if w.lite.stop() {
        w.stop.store(true, Ordering::SeqCst);
    }
    show(app, &w);
}

/// Wires a callback that changes the state, then shows it.
fn on(app: &App, shared: &Shared, act: fn(&App, &Shared)) -> impl Fn() + 'static {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    move || {
        if let Some(app) = weak.upgrade() {
            act(&app, &shared);
        }
    }
}

/// This machine's memory, where the platform says (`MemTotal`, Linux).
fn ram() -> Option<u64> {
    let meminfo = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = meminfo.lines().find_map(|line| line.strip_prefix("MemTotal:"))?;
    let kib: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kib * 1024)
}

/// Opens the window and runs it until it's closed.
pub fn run() -> ExitCode {
    match window() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("zyme-lite: {e}");
            ExitCode::FAILURE
        }
    }
}

fn window() -> Result<(), slint::PlatformError> {
    // The thread count first, on the main thread, before Qt, the worker or
    // an engine exist: candle takes its count from RAYON_NUM_THREADS, and
    // the environment is written here once, while nothing else can read it
    // ([414]). A Threads changed later reaches candle at the next open;
    // ONNX Runtime takes it at each load.
    let settings = Store::open();
    let saved = settings.as_ref().and_then(|store| store.read().ok());
    let chosen = saved.as_ref().and_then(zyme_settings::lite::threads);
    let count = threads::resolve(chosen);
    threads::hold_candle_to(count);
    let engine = match saved.as_ref().is_some_and(zyme_settings::lite::uses_candle) {
        true => Backend::Candle,
        false => app::default_engine(),
    };

    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    app.set_mod_name(if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" }.into());
    let most = std::thread::available_parallelism().map_or(8, usize::from).max(count);
    app.set_threads_most(most as f32);

    let mut lite = Lite::new(engine, count);
    // Joining adds Lite's entry at the defaults the first time (~/Zyme in,
    // ~/Lite out), and makes its folders.
    let io = match Config::open() {
        Some(config) => {
            let (io, error) = config.join(SLUG, true);
            if let Some(e) = error {
                lite.status = format!("Settings: {e}");
            }
            Some(io)
        }
        None => {
            lite.status = "No home folder: nowhere to draw from or save into.".into();
            None
        }
    };
    let Some(models) = models::models_dir() else {
        return Err(slint::PlatformError::Other("no data folder for the models".into()));
    };

    let (jobs, queue) = mpsc::channel::<Job>();
    let (events, mut heard) = futures_channel::mpsc::unbounded::<Event>();
    let stop = Arc::new(AtomicBool::new(false));
    {
        let (stop, models) = (Arc::clone(&stop), models.clone());
        std::thread::spawn(move || {
            app::work(&queue, &stop, &models, |event| {
                let _ = events.unbounded_send(event);
            });
        });
    }
    let first = lite.open();
    let w = Window {
        lite,
        io,
        settings,
        jobs,
        stop,
        models,
        default_threads: threads::default_for(threads::physical_cores()),
        memory: app::memory_words(ram()),
    };
    w.send(Some(first));
    let shared = Rc::new(RefCell::new(w));
    show(&app, &shared.borrow());

    {
        let (weak, shared) = (app.as_weak(), Rc::clone(&shared));
        let _ = slint::spawn_local(async move {
            while let Some(event) = std::future::poll_fn(|cx| Pin::new(&mut heard).poll_next(cx)).await {
                let Some(app) = weak.upgrade() else { return };
                let mut w = shared.borrow_mut();
                if let Event::Made { picture: made, .. } = &event {
                    app.set_picture(picture(made));
                    app.set_has_picture(true);
                }
                let next = w.lite.heard(event);
                if next.is_some() {
                    // Removed: back to the default engine, saved so.
                    w.save(|settings| zyme_settings::lite::set_uses_candle(settings, false));
                    app.set_has_picture(false);
                }
                w.send(next);
                show(&app, &w);
            }
        });
    }

    app.on_primary(on(&app, &shared, |app, shared| {
        let mut w = shared.borrow_mut();
        let job = w.lite.download();
        w.send(job);
        app.set_licence(-1);
        show(app, &w);
    }));
    app.on_secondary(on(&app, &shared, |app, shared| {
        let mut w = shared.borrow_mut();
        let job = w.lite.take_fallback();
        if job.is_some() {
            w.save(|settings| zyme_settings::lite::set_uses_candle(settings, true));
        }
        w.send(job);
        show(app, &w);
    }));
    app.on_stop_download(on(&app, &shared, |app, shared| {
        let mut w = shared.borrow_mut();
        if w.lite.stop_download() {
            w.stop.store(true, Ordering::SeqCst);
        }
        show(app, &w);
    }));
    app.on_start_run(on(&app, &shared, start_run));
    app.on_stop_run(on(&app, &shared, stop_run));
    app.on_remove(on(&app, &shared, |app, shared| {
        let mut w = shared.borrow_mut();
        let job = w.lite.remove();
        w.send(job);
        show(app, &w);
    }));
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(&shared));
        app.on_threads_changed(move |value| {
            let Some(app) = weak.upgrade() else { return };
            let mut w = shared.borrow_mut();
            let count = (value.round() as usize).max(1);
            if count == w.lite.threads {
                return;
            }
            w.lite.threads = count;
            w.save(|settings| zyme_settings::lite::set_threads(settings, Some(count)));
            show(&app, &w);
        });
    }
    {
        let weak = app.as_weak();
        app.on_show_licence(move |index| {
            let Some(app) = weak.upgrade() else { return };
            show_licence(&app, index);
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(&shared));
        app.on_dispatch(move |text, command, _shift| {
            let Some(app) = weak.upgrade() else { return false };
            match key(&text, command, app.get_licence() >= 0) {
                Then::StartOrStop if app.get_running() => stop_run(&app, &shared),
                Then::StartOrStop => start_run(&app, &shared),
                Then::CloseLicence => show_licence(&app, -1),
                Then::Nothing => return false,
            }
            true
        });
    }

    // A change to the folders made elsewhere (Nodes, Files) shows within a
    // second. One stat a second when nothing changed.
    let tick = slint::Timer::default();
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(&shared));
        tick.start(slint::TimerMode::Repeated, TICK, move || {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut w) = shared.try_borrow_mut() else { return };
            if w.io.as_mut().is_some_and(AppIo::refresh) {
                show(&app, &w);
            }
        });
    }

    app.run()
}

/// Opens licence `index` over the window, or closes it (-1).
fn show_licence(app: &App, index: i32) {
    match usize::try_from(index).ok().and_then(|index| LICENCES.get(index)) {
        Some((title, text)) => {
            app.set_licence_title(SharedString::from(*title));
            app.set_licence_text(SharedString::from(*text));
            app.set_licence(index);
        }
        None => app.set_licence(-1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zyme_lite::models::OnDisk;

    #[test]
    fn a_missing_input_folder_is_said_not_swapped_for_zyme() {
        let dir = std::env::temp_dir().join(format!("zyme-lite-input-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let config = Config::at(dir.join("config/zyme/io.json"), dir.join("Zyme"));
        let (mut io, error) = config.join(SLUG, true);
        assert!(error.is_none(), "{error:?}");
        assert_eq!(draw_from(&io), Ok(dir.join("Zyme")), "the default, there");
        io.set_input(dir.join("gone")).expect("set");
        let said = draw_from(&io).expect_err("nothing drawn");
        assert!(said.contains("gone") && said.contains("missing"), "{said}");
        let (input, _) = folders(Some(&io));
        assert!(input.ends_with("gone (missing)"), "{input}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keys_follow_mattes() {
        assert_eq!(key("\n", true, false), Then::StartOrStop);
        assert_eq!(key("\r", true, false), Then::StartOrStop);
        assert_eq!(key("\n", false, false), Then::Nothing, "Return alone isn't Start");
        assert_eq!(key("\u{1b}", false, true), Then::CloseLicence);
        assert_eq!(key("\u{1b}", false, false), Then::Nothing);
    }

    #[test]
    fn the_licences_are_the_releases_three() {
        assert!(LICENCES[0].1.contains("CreativeML Open RAIL-M"));
        assert!(LICENCES[1].1.contains("RAIL++-M"));
        assert!(LICENCES[2].1.contains("MIT License"));
    }

    fn window_for(lite: Lite) -> Window {
        let (jobs, _queue) = mpsc::channel();
        Window {
            lite,
            io: None,
            settings: None,
            jobs,
            stop: Arc::new(AtomicBool::new(false)),
            models: PathBuf::from("/m/zyme/lite/models"),
            default_threads: 4,
            memory: Some(("This machine has 3.7 GB of memory, and a blend holds about 5 GB: Zyme Lite won't run well here (it needs 6 GB). You can still try.".into(), true)),
        }
    }

    /// The window stops at its minimum size and nothing is cut off there
    /// (`core/app-feel.md` §3.15), in each of its phases, with a licence
    /// open over it.
    #[test]
    fn nothing_is_cut_off_at_the_minimum_size() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let mut w = window_for(Lite::new(Backend::Ort, 4));
        show(&app, &w);
        assert_eq!(app.get_phase(), 0);
        zyme_app::testing::assert_fits_at_minimum(&app);
        let missing =
            OnDisk { missing: vec!["unet.onnx"], to_fetch: 4_074_047_154, total: 4_074_047_154, ..OnDisk::default() };
        w.lite.heard(Event::Checked(Ok(missing)));
        show(&app, &w);
        assert_eq!(app.get_phase(), 1);
        assert!(app.get_words().contains("4.1 GB") && app.get_words().contains("/m/zyme/lite/models"));
        zyme_app::testing::assert_fits_at_minimum(&app);
        show_licence(&app, 0);
        assert!(app.get_licence_text().contains("RAIL-M"));
        zyme_app::testing::assert_fits_at_minimum(&app);
        show_licence(&app, -1);
        w.lite.download();
        let progress = models::Progress {
            name: "unet.onnx.data",
            bytes: 3_438_084_480,
            file_done: 812_000_000,
            done: 900_000_000,
            total: 4_074_047_154,
        };
        w.lite.heard(Event::Progress(progress));
        show(&app, &w);
        assert_eq!(app.get_phase(), 2);
        assert_eq!(app.get_file_name(), "unet.onnx.data");
        assert!(app.get_file_bytes().starts_with("812 of 3438 MB"), "{}", app.get_file_bytes());
        zyme_app::testing::assert_fits_at_minimum(&app);
        let refused = zyme_lite::Error::Refused {
            file: "unet.onnx".into(),
            url: "https://github.com/x".into(),
            reason: "GitHub answered 404".into(),
        };
        w.lite.heard(Event::Fetched(Err(refused)));
        show(&app, &w);
        assert_eq!((app.get_phase(), app.get_secondary_text().as_str()), (3, "Use candle instead"));
        zyme_app::testing::assert_fits_at_minimum(&app);
        w.lite.heard(Event::Checked(Ok(OnDisk::default())));
        w.lite.phase = Phase::Ready;
        w.lite.status = "Saved a picture with a very long name that runs past the top bar and then some more".into();
        show(&app, &w);
        assert!(app.get_can_start());
        app.set_picture(picture(&RgbImage::new(64, 64)));
        app.set_has_picture(true);
        app.set_confirm_remove(true);
        zyme_app::testing::assert_fits_at_minimum(&app);
    }
}
