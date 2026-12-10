//! Matte's window (`apps/matte.md`): [`Review`] on screen. Pictures come in
//! by Import (I, at random from the input folder), Open image… (Mod + O),
//! Open folder… (Mod + Shift + O) or a drop, and wait in the queue, shown
//! uncut, where a click takes one out ([249]); Cut (Mod + Return) sends
//! every waiting one to the worker thread, which cuts them one after
//! another, each tile showing as it's done; a click leaves a cutout out of
//! the export; Export (Mod + E) writes the kept ones on a thread of its
//! own. Its folders are its own entry in `io.json` (`matte`),
//! followed within a second, as Shotgun's.
//!
//! Only `zyme-matte` with no arguments comes here: `--run` never starts
//! Slint.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use futures_channel::oneshot;
use futures_core::Stream;
use image::RgbaImage;
use slint::{ComponentHandle, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use zyme_io::{AppIo, Config};

use crate::SLUG;
use crate::review::{Event, Exported, Job, Review, State, Target, pretty};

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
    Cut,
    Export,
    CloseSettings,
    Nothing,
}

/// The keys: I imports, Mod + O opens a picture, Mod + Shift + O a folder,
/// Mod + Return cuts what waits, Mod + E exports, Esc closes Settings. Clear is click only: it throws
/// the cuts away.
fn key(text: &str, command: bool, shift: bool, settings: bool) -> Then {
    match (text.to_lowercase().as_str(), command, shift) {
        ("\u{1b}", _, _) if settings => Then::CloseSettings,
        ("o", true, false) => Then::OpenImage,
        ("o", true, true) => Then::OpenFolder,
        ("\n" | "\r", true, _) => Then::Cut,
        ("e", true, _) => Then::Export,
        ("i", false, false) => Then::Import,
        _ => Then::Nothing,
    }
}

/// The window's side of things: the review, the looker's and the worker's
/// queues, and the tiles as shown.
struct Window {
    review: Review,
    looks: mpsc::Sender<Job>,
    jobs: mpsc::Sender<Job>,
    tiles: Rc<VecModel<Tile>>,
    /// Each tile's revision as shown.
    shown: Vec<u64>,
}

impl Window {
    /// Hands the looker what was taken in, for the waiting tiles.
    fn look(&self, looks: Vec<Job>) {
        for job in looks {
            let _ = self.looks.send(job);
        }
    }

    /// Hands the worker what to cut.
    fn queue(&self, jobs: Vec<Job>) {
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

/// Puts the review on screen: the tiles that changed, the counts, the
/// options and the status line.
fn show(app: &App, w: &mut Window) {
    let review = &w.review;
    if review.items.len() < w.shown.len() {
        w.tiles.set_vec(Vec::new());
        w.shown.clear();
    }
    for (index, item) in review.items.iter().enumerate() {
        if w.shown.get(index) == Some(&item.revision) {
            continue;
        }
        let (note, uncut) = match &item.state {
            State::Waiting => ("WAITING", true),
            State::Cutting => ("CUTTING…", true),
            State::Cut(_) => ("NO SUBJECT", false),
            State::Failed(_) => ("COULDN'T CUT", false),
        };
        let tile = Tile {
            picture: item.shown.as_ref().map(image).unwrap_or_default(),
            has_picture: item.shown.is_some(),
            name: item.name.as_str().into(),
            note: note.into(),
            kept: item.kept,
            uncut,
            waiting: matches!(item.state, State::Waiting),
        };
        if index < w.shown.len() {
            w.tiles.set_row_data(index, tile);
            w.shown[index] = item.revision;
        } else {
            w.tiles.push(tile);
            w.shown.push(item.revision);
        }
    }
    app.set_count(review.items.len() as i32);
    app.set_kept(review.kept().len() as i32);
    app.set_waiting(review.waiting() as i32);
    app.set_can_cut(review.can_cut());
    app.set_trim(review.trim);
    app.set_write_mask(review.mask);
    app.set_edge(f32::from(review.edge));
    app.set_to_library(review.target == Target::Library);
    app.set_can_export(review.can_export());
    app.set_can_clear(!review.items.is_empty());
    app.set_status(review.status.as_str().into());
    show_destination(app, &mut w.review);
    show_folders(app, &w.review);
}

/// Where Export writes, or why it can't yet.
fn show_destination(app: &App, review: &mut Review) {
    match review.folder() {
        Ok(folder) => {
            app.set_destination(pretty(&folder).into());
            app.set_destination_alarm(false);
        }
        Err(e) => {
            app.set_destination(e.into());
            app.set_destination_alarm(true);
        }
    }
}

/// The settings panel's folders, and where the hint says pictures come from.
fn show_folders(app: &App, review: &Review) {
    let Some(io) = &review.io else {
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
        Some(output) if output.is_dir() => (false, "Export writes the cutouts here, unless a library is chosen."),
        Some(_) => (true, "Missing: Export makes it again."),
        None => (true, "Not set: Export writes into the home folder, unless a library is chosen."),
    };
    app.set_output_alarm(alarm);
    app.set_output_note(note.into());
}

type Shared = Rc<RefCell<Window>>;

/// Takes in `paths`: they wait for Cut, and the looker reads their small
/// copies.
fn take(app: &App, shared: &Shared, paths: &[PathBuf]) {
    let mut w = shared.borrow_mut();
    let looks = w.review.add(paths);
    w.look(looks);
    show(app, &mut w);
}

fn import(app: &App, shared: &Shared) {
    let mut w = shared.borrow_mut();
    let looks = w.review.import();
    w.look(looks);
    show(app, &mut w);
}

/// Cut: every waiting picture to the worker.
fn cut(app: &App, shared: &Shared) {
    let mut w = shared.borrow_mut();
    let jobs = w.review.cut();
    w.queue(jobs);
    show(app, &mut w);
}

/// Open image… or Open folder…: Files' picker, then taken in.
fn open(app: &App, shared: &Shared, folder: bool) {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    let _ = slint::spawn_local(async move {
        let picked = if folder {
            zyme_app::pick_folder("Matte cuts out every picture in").await
        } else {
            zyme_app::pick_file("Open an image", "Images", &OPENS).await
        };
        let (Some(app), Some(path)) = (weak.upgrade(), picked) else { return };
        take(&app, &shared, &[path]);
    });
}

/// Export: writes the kept cutouts on a thread of its own.
fn export(app: &App, shared: &Shared) {
    let job = {
        let mut w = shared.borrow_mut();
        let job = w.review.export(zyme_io::stamp_now());
        show(app, &mut w);
        let Some(job) = job else { return };
        job
    };
    let (send, receive) = oneshot::channel();
    let folder = job.folder.clone();
    std::thread::spawn(move || {
        let _ = send.send(job.run());
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    let _ = slint::spawn_local(async move {
        let done = receive
            .await
            .unwrap_or_else(|_| Exported { failed: vec!["the writer stopped".to_owned()], ..Exported::default() });
        let Some(app) = weak.upgrade() else { return };
        let mut w = shared.borrow_mut();
        w.review.exported(&folder, &done);
        show(&app, &mut w);
    });
}

/// Asks for a folder and sets it as the input (`input`) or the output, in
/// `io.json` at once.
fn choose_folder(app: &App, shared: &Shared, input: bool) {
    let title = if input { "Matte draws from" } else { "Matte exports to" };
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    let _ = slint::spawn_local(async move {
        let chosen = zyme_app::pick_folder(title).await;
        let (Some(app), Some(folder)) = (weak.upgrade(), chosen) else { return };
        let mut w = shared.borrow_mut();
        let Some(io) = &mut w.review.io else { return };
        let set = if input { io.set_input(folder) } else { io.set_output(folder) };
        if let Err(e) = set {
            w.review.status = format!("Couldn't change the settings: {e}");
        }
        show(&app, &mut w);
    });
}

/// Wires a callback that only needs the window and the review.
fn on(app: &App, shared: &Shared, act: fn(&App, &Shared)) -> impl Fn() + 'static {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    move || {
        if let Some(app) = weak.upgrade() {
            act(&app, &shared);
        }
    }
}

/// Wires a callback that changes the review, then shows it.
fn change<T: 'static>(app: &App, shared: &Shared, act: fn(&mut Review, T)) -> impl Fn(T) + 'static {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    move |value| {
        let Some(app) = weak.upgrade() else { return };
        let mut w = shared.borrow_mut();
        act(&mut w.review, value);
        show(&app, &mut w);
    }
}

/// Opens the window and runs it until it's closed.
pub fn run() -> ExitCode {
    match window() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("zyme-matte: {e}");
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
    // Joining adds Matte's entry at the defaults the first time, and makes
    // its folders.
    let (io, error) = match Config::open() {
        Some(config) => {
            let (io, error) = config.join(SLUG, true);
            (Some(io), error.map(|e| format!("Settings: {e}")))
        }
        None => (None, Some("No home folder: nothing to import or export.".to_owned())),
    };
    let mut review = Review::new(io);
    if let Some(e) = error {
        eprintln!("zyme-matte: {e}");
        review.status = e;
    }

    // The worker: one thread, one picture after another, its word coming
    // back to the UI thread through `heard`. The looker beside it reads the
    // waiting pictures' small copies, so they show while a Cut runs.
    let (jobs, queue) = mpsc::channel::<Job>();
    let (looks, looking) = mpsc::channel::<Job>();
    let (events, mut heard) = futures_channel::mpsc::unbounded::<Event>();
    {
        let (batch, events) = (Arc::clone(&review.batch), events.clone());
        std::thread::spawn(move || {
            crate::review::look(&looking, &batch, |event| {
                let _ = events.unbounded_send(event);
            });
        });
    }
    let batch = Arc::clone(&review.batch);
    std::thread::spawn(move || {
        crate::review::work(&queue, &batch, |event| {
            let _ = events.unbounded_send(event);
        });
    });

    let tiles = Rc::new(VecModel::<Tile>::default());
    app.set_tiles(ModelRc::from(Rc::clone(&tiles)));
    let shared = Rc::new(RefCell::new(Window { review, looks, jobs, tiles, shown: Vec::new() }));
    show(&app, &mut shared.borrow_mut());

    {
        let (weak, shared) = (app.as_weak(), Rc::clone(&shared));
        let _ = slint::spawn_local(async move {
            while let Some(event) = std::future::poll_fn(|cx| Pin::new(&mut heard).poll_next(cx)).await {
                let Some(app) = weak.upgrade() else { return };
                let mut w = shared.borrow_mut();
                w.review.heard(event);
                show(&app, &mut w);
            }
        });
    }

    app.on_import(on(&app, &shared, import));
    app.on_open_image(on(&app, &shared, |app, shared| open(app, shared, false)));
    app.on_open_folder(on(&app, &shared, |app, shared| open(app, shared, true)));
    app.on_cut(on(&app, &shared, cut));
    app.on_export(on(&app, &shared, export));
    app.on_clear(on(&app, &shared, |app, shared| {
        let mut w = shared.borrow_mut();
        w.review.clear();
        show(app, &mut w);
    }));
    app.on_choose_input(on(&app, &shared, |app, shared| choose_folder(app, shared, true)));
    app.on_choose_output(on(&app, &shared, |app, shared| choose_folder(app, shared, false)));
    app.on_tile_clicked(change(&app, &shared, |review, index: i32| {
        if let Ok(index) = usize::try_from(index) {
            review.click(index);
        }
    }));
    app.on_trim_chosen(change(&app, &shared, |review, trim| {
        review.set_trim(trim);
    }));
    app.on_mask_chosen(change(&app, &shared, |review, mask| review.mask = mask));
    app.on_edge_changed(change(&app, &shared, |review, edge: f32| {
        review.set_edge(edge.round().clamp(0.0, 254.0) as u8);
    }));
    app.on_target_chosen(change(&app, &shared, |review, library: bool| {
        review.target = if library { Target::Library } else { Target::Output };
    }));
    app.on_library_edited(change(&app, &shared, |review, name: SharedString| review.library = name.into()));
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
            match key(&text, command, shift, app.get_settings_open()) {
                Then::Import => import(&app, &shared),
                Then::OpenImage => open(&app, &shared, false),
                Then::OpenFolder => open(&app, &shared, true),
                Then::Cut => cut(&app, &shared),
                Then::Export => export(&app, &shared),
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
        let (weak, shared) = (app.as_weak(), Rc::clone(&shared));
        tick.start(slint::TimerMode::Repeated, TICK, move || {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut w) = shared.try_borrow_mut() else { return };
            if w.review.io.as_mut().is_some_and(AppIo::refresh) || app.get_settings_open() {
                show_destination(&app, &mut w.review);
                show_folders(&app, &w.review);
            }
        });
    }

    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_follow_shotguns() {
        assert_eq!(key("i", false, false, false), Then::Import);
        assert_eq!(key("I", false, true, false), Then::Nothing, "Shift + I isn't Import");
        assert_eq!(key("o", true, false, false), Then::OpenImage);
        assert_eq!(key("O", true, true, false), Then::OpenFolder);
        assert_eq!(key("e", true, false, false), Then::Export);
        assert_eq!(key("\n", true, false, false), Then::Cut);
        assert_eq!(key("\n", false, false, false), Then::Nothing, "Return alone isn't Cut");
        assert_eq!(key("\u{1b}", false, false, true), Then::CloseSettings);
        assert_eq!(key("\u{1b}", false, false, false), Then::Nothing);
        assert_eq!(key("x", false, false, false), Then::Nothing);
    }

    #[test]
    fn the_grid_shows_each_tile_as_it_changes() {
        use crate::review::Cutout;
        use image::{GrayImage, Luma};

        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let (jobs, _queue) = mpsc::channel();
        let (looks, _looking) = mpsc::channel();
        let tiles = Rc::new(VecModel::<Tile>::default());
        app.set_tiles(ModelRc::from(Rc::clone(&tiles)));
        let mut w = Window { review: Review::new(None), looks, jobs, tiles, shown: Vec::new() };
        let dir = std::env::temp_dir().join(format!("zyme-matte-window-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch");
        let picture = RgbaImage::from_pixel(40, 30, image::Rgba([200, 20, 20, 255]));
        for name in ["a.png", "b.png"] {
            picture.save(dir.join(name)).expect("a picture");
        }
        let looks = w.review.add(&[dir.join("a.png"), dir.join("b.png")]);
        show(&app, &mut w);
        assert_eq!((app.get_count(), app.get_kept(), app.get_waiting(), w.tiles.row_count()), (2, 0, 2, 2));
        let tile = |w: &Window, index: usize| w.tiles.row_data(index).expect("a tile");
        assert_eq!(tile(&w, 0).note, "WAITING");
        assert!(tile(&w, 0).waiting && !tile(&w, 0).has_picture, "not read yet");
        assert!(!app.get_can_export() && app.get_can_cut());
        // The looker's small copy shows, uncut.
        let small = crate::review::uncut(&looks[0].path).expect("read");
        w.review.heard(Event::Looked { batch: 0, id: looks[0].id, picture: Some(small) });
        show(&app, &mut w);
        assert!(tile(&w, 0).has_picture && tile(&w, 0).uncut && tile(&w, 0).waiting);

        let cuts = w.review.cut();
        show(&app, &mut w);
        assert_eq!(tile(&w, 0).note, "CUTTING…");
        assert!(tile(&w, 0).uncut && !tile(&w, 0).waiting);
        assert!(!app.get_can_cut(), "nothing waits");
        let mask = GrayImage::from_pixel(40, 30, Luma([255]));
        for job in &cuts {
            w.review.heard(Event::Cut { batch: 0, id: job.id, result: Ok(Cutout::new(&picture, mask.clone())) });
        }
        w.review.toggle(1);
        show(&app, &mut w);
        assert!(tile(&w, 0).has_picture && tile(&w, 0).kept && !tile(&w, 0).uncut);
        assert_eq!(tile(&w, 0).name, "a");
        assert!(!tile(&w, 1).kept, "left out");
        assert_eq!((app.get_count(), app.get_kept()), (2, 1));
        assert!(app.get_can_export() && app.get_can_clear());
        assert!(app.get_destination_alarm(), "no home folder here");
        assert_eq!(cuts.len(), 2);

        w.review.clear();
        show(&app, &mut w);
        assert_eq!((app.get_count(), w.tiles.row_count()), (0, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The window stops at its minimum size and nothing is cut off there
    /// (`core/app-feel.md` §3.15): empty, with Settings open, exporting to
    /// a library, and with more tiles than the grid holds.
    #[test]
    fn nothing_is_cut_off_at_the_minimum_size() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let (jobs, _queue) = mpsc::channel();
        let (looks, _looking) = mpsc::channel();
        let tiles = Rc::new(VecModel::<Tile>::default());
        app.set_tiles(ModelRc::from(Rc::clone(&tiles)));
        let mut w = Window { review: Review::new(None), looks, jobs, tiles, shown: Vec::new() };
        show(&app, &mut w);
        zyme_app::testing::assert_fits_at_minimum(&app);
        app.set_settings_open(true);
        zyme_app::testing::assert_fits_at_minimum(&app);
        app.set_settings_open(false);

        let dir = std::env::temp_dir().join(format!("zyme-matte-minimum-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch");
        let picture = RgbaImage::from_pixel(40, 30, image::Rgba([200, 20, 20, 255]));
        let paths: Vec<_> = (0..14)
            .map(|index| dir.join(format!("a picture with a long name that runs past its tile {index}.png")))
            .collect();
        for path in &paths {
            picture.save(path).expect("a picture");
        }
        w.review.add(&paths);
        w.review.status = "Exported 14 cutouts into a folder with a very long name, and then some more to say".into();
        show(&app, &mut w);
        app.set_to_library(true);
        zyme_app::testing::assert_fits_at_minimum(&app);
        app.set_settings_open(true);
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
        let (jobs, _queue) = mpsc::channel();
        let (looks, _looking) = mpsc::channel();
        let tiles = Rc::new(VecModel::<Tile>::default());
        app.set_tiles(ModelRc::from(Rc::clone(&tiles)));
        let mut w = Window { review: Review::new(None), looks, jobs, tiles, shown: Vec::new() };
        let dir = std::env::temp_dir().join(format!("zyme-matte-fill-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch");
        let picture = RgbaImage::from_pixel(40, 30, image::Rgba([200, 20, 20, 255]));
        let paths: Vec<_> = (0..12).map(|index| dir.join(format!("{index}.png"))).collect();
        for path in &paths {
            picture.save(path).expect("a picture");
        }
        w.review.add(&paths);
        show(&app, &mut w);
        assert_lines_fill_the_grid(&app);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
