//! The window: a Zyme window (`ui/app.slint`, Slint on Qt through
//! `zyme_app::init`, with the title bar, theme, look and transparency every
//! app has) whose wall is drawn by wgpu off-screen and handed to Slint as a
//! picture each frame ([`Wall`], Brushes' pattern). It feeds the
//! orb what Slint reports, draws when something changed (never on a timer;
//! while the wall orbits, a frame every [`DRIFT_EVERY`]), shows the panel
//! and the menu from the orb's state, and carries out what it asks for: a
//! picture opened in Look, a picture put on the shared file clipboard, a
//! folder taken. When the folder changes (`folder.rs` watches it on a thread
//! of its own) the pictures are swapped in place: the view stays, the layers
//! already made follow their pictures, and the loader starts again on the
//! new list; a picture saved over in place keeps its layer, showing what it
//! was until its new thumbnail is made and replaces it. Needs a display and
//! a GPU, so nothing here is tested but the window's layout; what it decides
//! is in `orb.rs`, `panel.rs`, `lens.rs` and `mesh.rs`.

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, Timer, TimerMode, VecModel};
use zyme_filing::clipboard::{Clip, Clipboard};
use zyme_filing::ops::Paste;

use crate::bench::{self, Bench};
use crate::folder::{self, Source, Update};
use crate::gpu::{Gpu, GpuError, Target};
use crate::look::{Control, Saved};
use crate::mesh::{self, Layers, Scene, Table};
use crate::orb::{Act, Button, Key, Orb};
use crate::panel;
use crate::pictures::{self, Loaded, Loader};
use crate::render::Renderer;
use crate::{App, ControlRow, Theme};

/// The most layers sent to the GPU in one frame (256 KB each), so a burst of
/// arrivals is spread over a few frames.
const UPLOADS_A_FRAME: usize = 12;
/// How long a line of status stays.
const STATUS_FOR: Duration = Duration::from_secs(3);
/// The least time between two frames the pointer or the keys ask for: a
/// burst of pointer events is one frame, at most 120 a second.
const FRAME_GAP: Duration = Duration::from_millis(8);
/// A frame of drift while the wall orbits: 60 a second.
pub const DRIFT_EVERY: Duration = Duration::from_millis(16);
/// While the window is minimised the drift looks this often whether it's
/// back, and moves nothing.
const MINIMISED_EVERY: Duration = Duration::from_millis(250);

/// The wall as wgpu draws it: the renderer, the texture it draws into, and
/// the two pictures Slint is handed in turn (one shown while the other is
/// filled, so neither is copied).
pub struct Wall {
    pub gpu: Gpu,
    renderer: Renderer,
    target: Option<Target>,
    frames: [SharedPixelBuffer<Rgba8Pixel>; 2],
    next: usize,
}

impl Wall {
    pub fn new() -> Result<Self, GpuError> {
        let gpu = Gpu::new()?;
        let renderer = Renderer::new(&gpu.device, crate::gpu::FORMAT);
        let frames = [SharedPixelBuffer::new(1, 1), SharedPixelBuffer::new(1, 1)];
        Ok(Wall { gpu, renderer, target: None, frames, next: 0 })
    }

    /// How many pictures the texture array holds.
    pub fn layers(&self) -> u32 {
        self.renderer.layers()
    }

    pub fn set_cells(&mut self, table: &Table) {
        self.renderer.set_cells(&self.gpu.queue, table);
    }

    pub fn upload(&self, layer: u32, pixels: &image::RgbaImage) {
        self.renderer.upload(&self.gpu.queue, layer, pixels);
    }

    /// `scene` drawn at `size` (physical pixels) and read back, as a picture
    /// for Slint. Opaque, so taken as premultiplied: Qt draws it as it is.
    pub fn draw(&mut self, scene: &Scene, size: (u32, u32)) -> Result<slint::Image, GpuError> {
        let size = (size.0.max(1), size.1.max(1));
        let target = match self.target.take() {
            Some(target) if target.size == size => target,
            _ => {
                self.frames = [SharedPixelBuffer::new(size.0, size.1), SharedPixelBuffer::new(size.0, size.1)];
                Target::new(&self.gpu.device, size)
            }
        };
        self.renderer.draw(&self.gpu.device, &self.gpu.queue, &target.view, scene);
        // The other picture is Slint's until this one replaces it, so this
        // one is ours alone and is written in place.
        let frame = &mut self.frames[self.next];
        self.next = 1 - self.next;
        let read = target.read(&self.gpu.device, &self.gpu.queue, frame.make_mut_bytes());
        self.target = Some(target);
        read?;
        Ok(slint::Image::from_rgba8_premultiplied(frame.clone()))
    }
}

/// Starts the loader on `pictures`, waking the window as each layer arrives.
fn loader(pictures: &Arc<[PathBuf]>, app: &slint::Weak<App>) -> (Loader, Receiver<Loaded>) {
    let (send, done) = mpsc::channel();
    let wake = waker(app);
    let loader = Loader::start(Arc::clone(pictures), pictures::thumbnail, send, wake);
    (loader, done)
}

/// Something another thread can call to ask the window for a frame.
fn waker(app: &slint::Weak<App>) -> impl Fn() + Send + Clone + 'static {
    let app = app.clone();
    move || {
        // A closed window isn't woken.
        let _ = app.upgrade_in_event_loop(|app| app.invoke_wake());
    }
}

/// A key as Slint names it, as the orb hears it.
fn key(text: &str) -> Option<Key> {
    use slint::platform::Key as Named;
    let c = text.chars().next()?;
    let named = |key: Named| char::from(key) == c;
    Some(if named(Named::Tab) {
        Key::Tab
    } else if named(Named::UpArrow) {
        Key::Up
    } else if named(Named::DownArrow) {
        Key::Down
    } else if named(Named::LeftArrow) {
        Key::Left
    } else if named(Named::RightArrow) {
        Key::Right
    } else if named(Named::Return) {
        Key::Enter
    } else if named(Named::Escape) {
        Key::Escape
    } else if named(Named::Delete) {
        Key::Delete
    } else if named(Named::Backspace) {
        Key::Backspace
    } else if c.is_control() || ('\u{f700}'..='\u{f8ff}').contains(&c) {
        // Another named key (a function key, Shift on its own).
        return None;
    } else {
        Key::Text(c)
    })
}

/// The control rows as the panel's sliders take them.
pub fn control_rows(orb: &Orb) -> Vec<ControlRow> {
    panel::rows(&orb.look)
        .into_iter()
        .map(|row| ControlRow {
            label: row.label.into(),
            value: row.value,
            minimum: row.minimum,
            maximum: row.maximum,
            integer: row.integer,
        })
        .collect()
}

/// What to open.
pub struct Options {
    pub pictures: Arc<[PathBuf]>,
    /// A line to show at first (an empty folder).
    pub note: Option<String>,
    /// Where the pictures came from, followed while the window is open;
    /// `None` keeps them as they are.
    pub follow: Option<Source>,
    /// The folder the pictures are from, as the panel's Folder row shows it.
    pub folder: Option<PathBuf>,
    pub bench: bool,
    /// The controls are open from the start.
    pub panel: bool,
    /// Controls set from the command line, over the look it would start with.
    pub set: Vec<(Control, f32)>,
}

struct Running {
    app: slint::Weak<App>,
    wall: Wall,
    orb: Orb,
    pictures: Arc<[PathBuf]>,
    layers: Layers,
    loader: Loader,
    done: Receiver<Loaded>,
    /// Arrived and not yet sent to the GPU.
    arrived: VecDeque<Loaded>,
    /// Pictures that couldn't be read: not asked for again until their
    /// file is saved over.
    failed: HashSet<usize>,
    /// Pictures held in a layer whose file was saved over: asked for again,
    /// the old layer shown until the new one replaces it.
    stale: HashSet<usize>,
    status: Option<(String, Instant)>,
    /// What the folder's watcher has seen change, and where a folder chosen
    /// in the panel is sent (when the folder is followed).
    updates: Option<Receiver<Update>>,
    choose: Option<Sender<PathBuf>>,
    bench: Option<Bench>,
    /// When the last frame was drawn, and when the last frame of drift was
    /// (`None` when it wasn't orbiting, so the first frame of drift moves
    /// nothing).
    drawn: Option<Instant>,
    drifted: Option<Instant>,
    /// The panel's rows and the presets' names, as Slint was last given them.
    controls: Rc<VecModel<ControlRow>>,
    presets: Vec<String>,
}

impl Running {
    fn say(&mut self, status: String) {
        self.status = Some((status, Instant::now() + STATUS_FOR));
    }

    /// The window's scale factor.
    fn scale(app: &App) -> f32 {
        app.window().scale_factor()
    }

    /// A point of the wall from Slint's logical pixels to the texture's.
    fn point(app: &App, x: f32, y: f32) -> [f32; 2] {
        let scale = Self::scale(app);
        [x * scale, y * scale]
    }

    /// Carries out what the orb asked for. A folder chosen goes to the
    /// folder's thread (`choose`), which shows it and writes io.json.
    fn act(&mut self, act: Act) {
        let (Act::Open(picture) | Act::Copy(picture)) = act else {
            if let (Act::Folder(folder), Some(choose)) = (act, &self.choose) {
                let _ = choose.send(folder);
            }
            return;
        };
        let Some(path) = self.pictures.get(picture).cloned() else { return };
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        match act {
            // Look steps through the folder in the order shown here: by name.
            Act::Open(_) => {
                if let Err(err) = zyme_filing::look::start(&path, &self.pictures) {
                    eprintln!("[orb] could not open Look: {err}");
                    self.say("could not open Look".to_owned());
                }
            }
            Act::Folder(_) => {}
            Act::Copy(_) => match Clipboard::user().write(&Clip { paths: vec![path.clone()], how: Paste::Copy }) {
                Ok(()) => self.say(format!("copied {name}")),
                Err(err) => {
                    eprintln!("[orb] could not copy {}: {err}", path.display());
                    self.say("could not copy".to_owned());
                }
            },
        }
    }

    /// Shows what the folder's watcher has seen change, if anything has:
    /// what's held follows its picture to its new index, what's gone is let
    /// go, and the loader starts again on the new list (the old one's
    /// workers stop once their current thumbnail is made; what they made is
    /// dropped and asked for again).
    fn follow(&mut self) {
        let Some(updates) = &self.updates else { return };
        // Each update is the whole list: the last is what's there now.
        // What was saved over is said once, so it's gathered from them all.
        let mut last: Option<Update> = None;
        for mut update in updates.try_iter() {
            if let Some(last) = last {
                update.moved |= last.moved;
                update.changed.extend(last.changed);
            }
            last = Some(update);
        }
        let Some(update) = last else { return };
        let new: Arc<[PathBuf]> = update.pictures.into();
        let old = std::mem::replace(&mut self.pictures, Arc::clone(&new));
        let to = folder::remap(&old, &new);
        let to = |picture: usize| to.get(picture).copied().flatten();
        (self.loader, self.done) = loader(&new, &self.app);
        self.arrived.clear();
        self.layers.remap(to);
        self.failed = self.failed.iter().filter_map(|&picture| to(picture)).collect();
        self.stale = self.stale.iter().filter_map(|&picture| to(picture)).collect();
        // Saved over: tried again (a file that failed half-written too), and
        // made again if it's held.
        for picture in update.changed.iter().filter_map(|path| new.binary_search(path).ok()) {
            self.failed.remove(&picture);
            self.stale.insert(picture);
        }
        let had_menu = self.orb.menu.is_some();
        self.orb.repictured(new.len(), to);
        if had_menu
            && self.orb.menu.is_none()
            && let Some(app) = self.app.upgrade()
        {
            app.invoke_close_menu();
        }
        self.orb.set_folder(update.folder.as_deref());
        let name = update.folder.as_deref().and_then(|folder| folder.file_name());
        let name = name.map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        match &update.folder {
            Some(folder) => eprintln!("[orb] {} pictures from {}", new.len(), folder.display()),
            None => eprintln!("[orb] the input was unlinked: no pictures"),
        }
        if update.folder.is_none() {
            self.say("no folder to show".to_owned());
        } else if let Some(note) = update.folder.as_deref().and_then(folder::missing_note) {
            self.say(note);
        } else if new.is_empty() {
            self.say(format!("no pictures in {name}"));
        } else if update.unsaved {
            self.say(format!("showing {name}, but io.json could not be written"));
        } else if update.moved {
            self.say(format!("showing {name}"));
        }
    }

    /// Draws one frame and hands it to Slint. Returns how many cells it drew.
    fn frame(&mut self, app: &App) -> usize {
        // The wall's size in pixels: the cells are placed in pixels of the
        // texture they're drawn into, which is drawn at this size.
        let scale = Self::scale(app);
        let size = (
            ((app.get_wall_width() * scale).round() as u32).max(1),
            ((app.get_wall_height() * scale).round() as u32).max(1),
        );
        if size != (self.orb.view.width as u32, self.orb.view.height as u32) || scale != self.orb.scale {
            self.orb.resize(size.0 as f32, size.1 as f32, scale);
        }
        if self.orb.take_reshaped() {
            self.wall.set_cells(&mesh::table(&self.orb.tile));
        }
        // Which picture each cell in view shows; those held are marked in view.
        self.layers.begin();
        let showing: Vec<Option<usize>> =
            self.orb.instances.iter().map(|instance| self.orb.picture(instance)).collect();
        for &picture in showing.iter().flatten() {
            self.layers.layer(picture);
        }
        // What has arrived goes to the GPU, a few a frame.
        self.arrived.extend(self.done.try_iter());
        for loaded in self.arrived.drain(..self.arrived.len().min(UPLOADS_A_FRAME)).collect::<Vec<_>>() {
            self.loader.taken(loaded.picture);
            self.stale.remove(&loaded.picture);
            match loaded.pixels {
                Some(pixels) => {
                    if let Some(layer) = self.layers.place(loaded.picture) {
                        self.wall.upload(layer, &pixels);
                        if let Some(bench) = &mut self.bench {
                            bench.loaded += 1;
                        }
                    }
                }
                // A layer already held keeps what it showed.
                None => {
                    self.failed.insert(loaded.picture);
                }
            }
        }
        // What's in view and not held is asked for, nearest the middle first,
        // and no more than there's room for.
        let view = self.orb.view;
        let middle = [view.width / 2.0, view.height / 2.0];
        let mut wanted: Vec<(f32, usize)> = Vec::new();
        for (instance, picture) in self.orb.instances.iter().zip(&showing) {
            let Some(picture) = *picture else { continue };
            let held = self.layers.layer(picture).is_some();
            if self.failed.contains(&picture) || (held && !self.stale.contains(&picture)) {
                continue;
            }
            let centre = self.orb.tile.cells.get(instance.cell as usize).map_or([0.0; 2], |cell| cell.centroid);
            let at = [(centre[0] + instance.offset[0]) * view.scale(), (centre[1] + instance.offset[1]) * view.scale()];
            wanted.push(((at[0] - middle[0]).hypot(at[1] - middle[1]), picture));
        }
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut seen = HashSet::new();
        let wanted: Vec<usize> =
            wanted.into_iter().map(|(_, picture)| picture).filter(|picture| seen.insert(*picture)).collect();
        self.loader.want(&wanted[..wanted.len().min(self.layers.room())]);

        let scene = mesh::scene(&self.orb, &mut self.layers);
        match self.wall.draw(&scene, size) {
            Ok(picture) => app.set_wall(picture),
            Err(err) => eprintln!("[orb] could not draw: {err}"),
        }
        self.drawn = Some(Instant::now());
        scene.placed.len()
    }

    /// The panel, the status and the rail as the orb has them now.
    fn sync(&mut self, app: &App) {
        if self.status.as_ref().is_some_and(|(_, until)| Instant::now() >= *until) {
            self.status = None;
        }
        let panel = &self.orb.panel;
        app.set_panel_open(panel.open);
        app.set_selected(i32::try_from(panel.selected).unwrap_or(-1));
        app.set_folder(panel.folder.as_str().into());
        app.set_typing(panel.typing);
        app.set_refused(panel.refused);
        app.set_naming(panel.naming);
        app.set_status(self.status.as_ref().map(|(status, _)| status.as_str()).unwrap_or_default().into());
        app.set_rail_steady(self.orb.rail_state().into());
        app.set_rail_folder(self.orb.rail_place().into());
        for (index, row) in control_rows(&self.orb).into_iter().enumerate() {
            if self.controls.row_data(index).as_ref() != Some(&row) {
                self.controls.set_row_data(index, row);
            }
        }
        let names = self.orb.preset_names();
        if names != self.presets {
            self.presets = names.iter().map(|&name| name.to_owned()).collect();
            let names: Vec<SharedString> = names.into_iter().map(SharedString::from).collect();
            app.set_presets(ModelRc::new(VecModel::from(names)));
        }
    }

    /// One frame of the bench: the scripted drag, the frame (the GPU waited
    /// for, as the read-back does), timed. True once the run is over.
    fn bench_frame(&mut self, app: &App) -> bool {
        let Some(frame) = self.bench.as_ref().map(|bench| bench.frame) else { return false };
        let began = Instant::now();
        let (dx, dy) = bench::script(frame);
        self.orb.scrolled(dx, dy);
        let cells = self.frame(app);
        let ms = began.elapsed().as_secs_f32() * 1000.0;
        let Some(bench) = &mut self.bench else { return false };
        bench.record(ms, cells, began);
        bench.finished()
    }

    fn report(&self) {
        let Some(bench) = &self.bench else { return };
        let (width, height) = (self.orb.view.width as u32, self.orb.view.height as u32);
        let info = &self.wall.gpu.adapter_info;
        println!("adapter: {} ({:?}, {})", info.name, info.backend, info.driver_info);
        println!(
            "wall: {width} × {height}, drawn off-screen, read back and handed to Slint each frame; no MSAA; \
             each frame's GPU work waited for"
        );
        println!(
            "pictures: {} in the folder; {} put in layers during the run, {} held at its end (of {})",
            self.pictures.len(),
            bench.loaded,
            self.layers.count(),
            self.wall.layers(),
        );
        println!("cells: up to {} drawn a frame, in one draw", bench.cells);
        println!("frames: {}", bench.frame_ms.len());
        println!("{}", bench::summary("frame", &bench.frame_ms));
        println!("{}", bench::summary("frame to frame", &bench.between_ms));
    }
}

/// The running window's state and its frame timer.
struct Shared {
    run: RefCell<Running>,
    /// The next frame.
    timer: Timer,
    /// A line of status coming down.
    status: Timer,
}

/// Asks for a frame: at once, or as soon as [`FRAME_GAP`] has passed since
/// the last. Asked again before it's drawn, it's still one frame.
fn ask(shared: &Rc<Shared>) {
    if shared.timer.running() {
        return;
    }
    let wait = shared.run.borrow().drawn.map_or(Duration::ZERO, |drawn| FRAME_GAP.saturating_sub(drawn.elapsed()));
    start(shared, wait);
}

fn start(shared: &Rc<Shared>, wait: Duration) {
    let weak = Rc::downgrade(shared);
    shared.timer.start(TimerMode::SingleShot, wait, move || {
        if let Some(shared) = weak.upgrade() {
            tick(&shared);
        }
    });
}

/// A frame: the drift, the folder's news, the draw, the panel; and the next
/// frame asked for if the wall is orbiting or pictures are still arriving.
fn tick(shared: &Rc<Shared>) {
    let mut run = shared.run.borrow_mut();
    let Some(app) = run.app.upgrade() else { return };
    if run.bench.is_some() {
        if run.bench_frame(&app) {
            run.report();
            let _ = slint::quit_event_loop();
        } else {
            drop(run);
            start(shared, Duration::ZERO);
        }
        return;
    }
    // Orbiting, the wall drifts by the time since the last frame of drift.
    // Minimised, it waits, and moves nothing when it's back.
    let now = Instant::now();
    let minimised = app.window().is_minimized();
    let dt = run.drifted.map_or(0.0, |then| now.duration_since(then).as_secs_f64());
    let orbiting = if minimised { run.orb.orbiting() } else { run.orb.drift(dt) };
    run.drifted = (orbiting && !minimised).then_some(now);
    run.frame(&app);
    run.sync(&app);
    let more = !run.arrived.is_empty();
    let status = run.status.as_ref().map(|(_, until)| until.saturating_duration_since(Instant::now()));
    drop(run);
    if orbiting {
        start(shared, if minimised { MINIMISED_EVERY } else { DRIFT_EVERY.saturating_sub(now.elapsed()) });
    } else if more {
        start(shared, FRAME_GAP);
    }
    // A line of status is taken down when its time is up.
    if let Some(left) = status {
        let weak = Rc::downgrade(shared);
        shared.status.start(TimerMode::SingleShot, left, move || {
            if let Some(shared) = weak.upgrade() {
                ask(&shared);
            }
        });
    }
}

/// `with` the running state, then the panel shown as it is; a frame is
/// asked for if `with` says the wall changed.
fn change(weak: &std::rc::Weak<Shared>, with: impl FnOnce(&mut Running, &App) -> bool) {
    let Some(shared) = weak.upgrade() else { return };
    let draw = {
        let mut run = shared.run.borrow_mut();
        let Some(app) = run.app.upgrade() else { return };
        let draw = with(&mut run, &app);
        run.sync(&app);
        draw
    };
    if draw {
        ask(&shared);
    }
}

/// The window made and filled, not yet shown: what `run` and `--screenshot`
/// share.
pub struct Made {
    pub app: App,
    pub wall: Wall,
    pub orb: Orb,
}

/// The window, the wall's GPU and the orb, with the look last shown (`user`;
/// otherwise the source's, for the bench and a screenshot) and `set` over
/// it, and the panel open if `panel`.
pub fn make(
    pictures: usize,
    folder: Option<&std::path::Path>,
    user: bool,
    set: &[(Control, f32)],
    panel: bool,
) -> Result<Made, String> {
    zyme_app::init(env!("CARGO_PKG_NAME")).map_err(|err| format!("no window: {err}"))?;
    let app = App::new().map_err(|err| format!("no window: {err}"))?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`), and the windows' transparency the same way.
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    let wall = Wall::new().map_err(|err| format!("could not start the GPU: {err}"))?;
    let (saved, mut look) = if user { Saved::user() } else { Saved::open(None) };
    for &(control, value) in set {
        look.set(control, value);
    }
    let scale = app.window().scale_factor();
    // The first frame takes the wall's real size.
    let mut orb = Orb::new(pictures, saved, look, (1280.0 * scale, 720.0 * scale), scale);
    orb.set_folder(folder);
    if panel {
        orb.key(Key::Tab, false, false);
    }
    Ok(Made { app, wall, orb })
}

/// Opens the window and runs until it's closed (or the bench is over).
pub fn run(options: Options) -> Result<(), String> {
    let mut options = options;
    let Made { app, wall, mut orb } =
        make(options.pictures.len(), options.folder.as_deref(), !options.bench, &options.set, options.panel)?;
    let weak_app = app.as_weak();
    if options.bench {
        // A fixed wall, so the run is the same on every machine (and a
        // tiling compositor floats a window that can't be resized).
        let scale = app.window().scale_factor();
        app.set_fixed_width(bench::SIZE.0 as f32 / scale);
        app.set_fixed_height(bench::SIZE.1 as f32 / scale);
        orb.resize(bench::SIZE.0 as f32, bench::SIZE.1 as f32, scale);
    }
    let (choose, updates) = match options.follow.take() {
        Some(source) => {
            let (send, updates) = mpsc::channel();
            let (choose, choices) = mpsc::channel();
            folder::watch(source, choices, send, waker(&weak_app));
            (Some(choose), Some(updates))
        }
        None => (None, None),
    };
    let (loader, done) = loader(&options.pictures, &weak_app);
    let controls = Rc::new(VecModel::from(control_rows(&orb)));
    app.set_controls(ModelRc::from(Rc::clone(&controls)));
    let layers = Layers::new(wall.layers());
    let status = options.note.take().map(|note| (note, Instant::now() + STATUS_FOR));
    let shared = Rc::new(Shared {
        run: RefCell::new(Running {
            app: weak_app,
            wall,
            orb,
            pictures: Arc::clone(&options.pictures),
            layers,
            loader,
            done,
            arrived: VecDeque::new(),
            failed: HashSet::new(),
            stale: HashSet::new(),
            status,
            updates,
            choose,
            bench: options.bench.then(Bench::default),
            drawn: None,
            drifted: None,
            controls,
            presets: Vec::new(),
        }),
        timer: Timer::default(),
        status: Timer::default(),
    });
    connect(&app, &shared, options.bench);
    {
        let mut run = shared.run.borrow_mut();
        run.sync(&app);
    }
    ask(&shared);
    app.run().map_err(|err| format!("the window failed: {err}"))?;
    let run = shared.run.borrow();
    if run.bench.is_none() {
        run.orb.close();
    }
    Ok(())
}

/// Slint's callbacks, each carried to the orb.
fn connect(app: &App, shared: &Rc<Shared>, bench: bool) {
    let weak = Rc::downgrade(shared);
    // Something arrived from another thread: a layer, or the folder's news.
    app.on_wake({
        let weak = weak.clone();
        move || {
            change(&weak, |run, _| {
                run.follow();
                true
            })
        }
    });
    app.on_resized({
        let weak = weak.clone();
        move || change(&weak, |_, _| true)
    });
    // The bench drives itself: the pointer and keys are left out.
    if bench {
        return;
    }
    app.on_pointer_moved({
        let weak = weak.clone();
        move |x, y| change(&weak, |run, app| run.orb.moved(Some(Running::point(app, x, y))))
    });
    app.on_pointer_left({
        let weak = weak.clone();
        move || change(&weak, |run, _| run.orb.moved(None))
    });
    app.on_pointer_down({
        let weak = weak.clone();
        move |right, x, y| {
            let mut opened = false;
            change(&weak, |run, app| {
                run.orb.moved(Some(Running::point(app, x, y)));
                let had = run.orb.menu.is_some();
                run.orb.pressed(if right { Button::Right } else { Button::Left });
                opened = !had && run.orb.menu.is_some();
                true
            });
            // The menu at the pointer, once nothing is borrowed: opening it
            // moves the keys to it.
            if opened && let Some(app) = weak.upgrade().and_then(|shared| shared.run.borrow().app.upgrade()) {
                app.invoke_open_menu(x, y);
            }
        }
    });
    app.on_pointer_up({
        let weak = weak.clone();
        move || {
            change(&weak, |run, _| {
                if let Some(act) = run.orb.released() {
                    run.act(act);
                }
                true
            })
        }
    });
    app.on_pointer_cancelled({
        let weak = weak.clone();
        move || {
            change(&weak, |run, _| {
                run.orb.cancel();
                true
            })
        }
    });
    app.on_scrolled({
        let weak = weak.clone();
        move |dx, dy| {
            change(&weak, |run, app| {
                let scale = f64::from(Running::scale(app));
                run.orb.scrolled(f64::from(dx) * scale, f64::from(dy) * scale);
                true
            })
        }
    });
    app.on_key({
        let weak = weak.clone();
        move |text, ctrl, shift| {
            let Some(key) = key(&text) else { return false };
            change(&weak, |run, _| {
                if let Some(act) = run.orb.key(key, ctrl, shift) {
                    run.act(act);
                }
                true
            });
            true
        }
    });
    app.on_menu_closed({
        let weak = weak.clone();
        move || {
            change(&weak, |run, _| {
                run.orb.menu_closed();
                true
            })
        }
    });
    app.on_menu_chosen({
        let weak = weak.clone();
        move |id| {
            change(&weak, |run, _| {
                if let Some(act) = run.orb.menu_chosen(&id) {
                    run.act(act);
                }
                false
            })
        }
    });
    app.on_control_changed({
        let weak = weak.clone();
        move |row, value| {
            change(&weak, |run, _| {
                run.orb.control(usize::try_from(row).unwrap_or(usize::MAX), value);
                true
            })
        }
    });
    // Let go, the slider stops holding the drift.
    app.on_control_released({
        let weak = weak.clone();
        move || {
            change(&weak, |run, _| {
                run.orb.control_released();
                true
            })
        }
    });
    app.on_row_pressed({
        let weak = weak.clone();
        move |row| {
            change(&weak, |run, _| {
                run.orb.choose_row(usize::try_from(row).unwrap_or(usize::MAX));
                false
            })
        }
    });
    app.on_preset_pressed({
        let weak = weak.clone();
        move |index| {
            change(&weak, |run, _| {
                run.orb.preset_pressed(usize::try_from(index).unwrap_or(usize::MAX));
                true
            })
        }
    });
    app.on_folder_began({
        let weak = weak.clone();
        move || {
            change(&weak, |run, _| {
                run.orb.begin_typing();
                false
            })
        }
    });
    // A folder taken arrives from the folder's thread, through `wake`.
    app.on_folder_accepted({
        let weak = weak.clone();
        move |text| {
            change(&weak, |run, _| {
                if let Some(act) = run.orb.take_path(&text) {
                    run.act(act);
                }
                false
            })
        }
    });
    app.on_folder_edited({
        let weak = weak.clone();
        move || {
            change(&weak, |run, _| {
                run.orb.path_edited();
                false
            })
        }
    });
    app.on_folder_left({
        let weak = weak.clone();
        move || {
            change(&weak, |run, _| {
                if run.orb.panel.typing {
                    run.orb.stop_typing();
                }
                false
            })
        }
    });
    app.on_name_accepted({
        let weak = weak.clone();
        move |text| {
            change(&weak, |run, _| {
                run.orb.name_preset(&text);
                false
            })
        }
    });
    app.on_name_left({
        let weak = weak.clone();
        move || {
            change(&weak, |run, _| {
                if run.orb.panel.naming {
                    run.orb.stop_typing();
                }
                false
            })
        }
    });
    app.on_panel_pressed(move || {
        change(&weak, |run, _| {
            run.orb.stop_typing();
            false
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window made headless, with no event loop and no display, its
    /// panel open with a few presets and a refused path (the most it shows).
    fn window() -> App {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let (saved, look) = Saved::open(None);
        let orb = Orb::new(0, saved, look, (1280.0, 720.0), 1.0);
        app.set_controls(ModelRc::new(VecModel::from(control_rows(&orb))));
        let presets: Vec<SharedString> = ["deep", "flat", "slow drift"].map(SharedString::from).to_vec();
        app.set_presets(ModelRc::new(VecModel::from(presets)));
        app.set_folder("~/Pictures/a folder with a long name/and more".into());
        app.set_panel_open(true);
        app.set_typing(true);
        app.set_refused(true);
        app.set_naming(true);
        app.set_status("copied a picture with a long name.png".into());
        app.set_rail_steady("12345 pictures · a preset's long name".into());
        app.set_rail_folder("and more".into());
        app
    }

    #[test]
    fn the_window_opens_and_shows() {
        let app = window();
        app.show().expect("show");
        assert!(app.window().is_visible());
        assert!(app.get_wall_width() > 0.0 && app.get_wall_height() > 0.0, "the wall has a size to be drawn at");
        app.hide().expect("hide");
    }

    /// The window stops at its minimum size and nothing is cut off there
    /// (`core/app-feel.md` §3.15): the panel, at its fullest, included.
    #[test]
    fn nothing_is_cut_off_at_the_minimum_size() {
        let app = window();
        zyme_app::testing::assert_fits_at_minimum(&app);
        app.set_panel_open(false);
        zyme_app::testing::assert_fits_at_minimum(&app);
    }

    /// The window on Qt in each look, the wall drawn by the GPU and the
    /// panel open (`zyme_app::testing::render_each_look`, to
    /// `$ZYME_LOOK_SHOT/look-354-orb-*.png` with a status, and
    /// `look-354-orb-at-rest-*.png` without); the pictures are
    /// `$ZYME_ORB_PICTURES`'s, plain cells without. By hand, with
    /// `QT_QPA_PLATFORM=offscreen`.
    #[test]
    #[ignore = "renders on Qt with a GPU, by hand"]
    fn the_window_rendered_in_each_look() {
        if std::env::var("ZYME_LOOK_SHOT").is_err() {
            return;
        }
        let folder = std::env::var_os("ZYME_ORB_PICTURES").map(PathBuf::from);
        let pictures = folder.as_deref().map(folder::list).unwrap_or_default();
        let mut made = make(pictures.len(), folder.as_deref(), false, &[], true).expect("window");
        made.app.window().set_size(slint::LogicalSize::new(1280.0, 720.0));
        made.app.show().expect("show");
        made.orb.saved.presets.insert("deep".to_owned(), made.orb.look);
        crate::shot::fill(&mut made, &pictures).expect("drawn");
        made.app.set_status("copied 0042.jpg".into());
        zyme_app::testing::render_each_look(&made.app, "orb");
        // And with nothing just done: Tight bevel's rail says what it
        // holds when no status is in its place ([365]).
        made.app.set_status("".into());
        zyme_app::testing::render_each_look(&made.app, "orb-at-rest");
    }

    #[test]
    fn keys_are_named_as_the_orb_hears_them() {
        use slint::platform::Key as Named;
        let named = |name: Named| key(&SharedString::from(name));
        assert_eq!(named(Named::Tab), Some(Key::Tab));
        assert_eq!(named(Named::UpArrow), Some(Key::Up));
        assert_eq!(named(Named::DownArrow), Some(Key::Down));
        assert_eq!(named(Named::LeftArrow), Some(Key::Left));
        assert_eq!(named(Named::RightArrow), Some(Key::Right));
        assert_eq!(named(Named::Return), Some(Key::Enter));
        assert_eq!(named(Named::Escape), Some(Key::Escape));
        assert_eq!(named(Named::Delete), Some(Key::Delete));
        assert_eq!(named(Named::Backspace), Some(Key::Backspace));
        assert_eq!(named(Named::F5), None);
        assert_eq!(named(Named::Shift), None);
        assert_eq!(key("s"), Some(Key::Text('s')));
        assert_eq!(key("O"), Some(Key::Text('O')));
        assert_eq!(key(""), None);
    }
}
