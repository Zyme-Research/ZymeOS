//! The window: a winit window that owns the surface, feeds the orb its
//! events, draws it when something changed (never on a timer), and carries
//! out what it asks for: a picture opened in Look, a picture put on the
//! shared file clipboard. Needs a display and a GPU, so nothing here is
//! tested; what it decides is in `orb.rs`, `lens.rs` and `mesh.rs`.

use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};
use zyme_filing::clipboard::{Clip, Clipboard};
use zyme_filing::ops::Paste;

use crate::bench::{self, Bench};
use crate::gpu::Gpu;
use crate::look::{Control, Saved};
use crate::mesh::{self, Layers};
use crate::orb::{Act, Button, Key, Orb};
use crate::pictures::{self, Loaded, Loader};
use crate::render::Renderer;

/// The window's title, and the start menu's name.
const TITLE: &str = "Orb";
/// The Wayland app_id: the `.desktop` file's name, so the shell matches the
/// window to its start-menu entry.
const APP_ID: &str = "zyme-orb";
/// The most layers sent to the GPU in one frame (256 KB each), so a burst of
/// arrivals is spread over a few frames.
const UPLOADS_A_FRAME: usize = 12;
/// How long a line of status stays.
const STATUS_FOR: Duration = Duration::from_secs(3);
/// One notch of a wheel, in pixels.
const NOTCH: f64 = 60.0;
/// How many frames in a row are tried again when the surface gives no texture.
const SKIPS: u32 = 3;

/// A layer has arrived: draw.
#[derive(Debug, Clone, Copy)]
struct Wake;

struct Running {
    window: Arc<Window>,
    gpu: Gpu,
    renderer: Renderer,
    orb: Orb,
    layers: Layers,
    loader: Loader,
    done: Receiver<Loaded>,
    /// Arrived and not yet sent to the GPU.
    arrived: VecDeque<Loaded>,
    /// Pictures that couldn't be read: not asked for again.
    failed: HashSet<usize>,
    status: Option<(String, Instant)>,
    modifiers: ModifiersState,
    bench: Option<Bench>,
    /// Frames in a row the surface gave no texture for.
    skipped: u32,
}

impl Running {
    fn say(&mut self, status: String) {
        self.status = Some((status, Instant::now() + STATUS_FOR));
    }

    /// Carries out what the orb asked for.
    fn act(&mut self, act: Act, pictures: &[PathBuf]) {
        let (Act::Open(picture) | Act::Copy(picture)) = act;
        let Some(path) = pictures.get(picture) else { return };
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        match act {
            // Look steps through the folder in the order shown here: by name.
            Act::Open(_) => {
                if let Err(err) = zyme_filing::look::start(path, pictures) {
                    eprintln!("[orb] could not open Look: {err}");
                    self.say("could not open Look".to_owned());
                }
            }
            Act::Copy(_) => match Clipboard::user().write(&Clip { paths: vec![path.clone()], how: Paste::Copy }) {
                Ok(()) => self.say(format!("copied {name}")),
                Err(err) => {
                    eprintln!("[orb] could not copy {}: {err}", path.display());
                    self.say("could not copy".to_owned());
                }
            },
        }
    }

    /// Draws one frame. Returns how many cells it drew.
    fn frame(&mut self) -> usize {
        if self.orb.take_reshaped() {
            self.renderer.set_cells(&self.gpu.queue, &mesh::table(&self.orb.tile));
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
            match loaded.pixels {
                Some(pixels) => {
                    if let Some(layer) = self.layers.place(loaded.picture) {
                        self.renderer.upload(&self.gpu.queue, layer, &pixels);
                        if let Some(bench) = &mut self.bench {
                            bench.loaded += 1;
                        }
                    }
                }
                None => {
                    self.failed.insert(loaded.picture);
                }
            }
        }
        if !self.arrived.is_empty() {
            self.window.request_redraw();
        }
        // What's in view and not held is asked for, nearest the middle first,
        // and no more than there's room for.
        let view = self.orb.view;
        let middle = [view.width / 2.0, view.height / 2.0];
        let mut wanted: Vec<(f32, usize)> = Vec::new();
        for (instance, picture) in self.orb.instances.iter().zip(&showing) {
            let Some(picture) = *picture else { continue };
            if self.failed.contains(&picture) || self.layers.layer(picture).is_some() {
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

        if self.status.as_ref().is_some_and(|(_, until)| Instant::now() >= *until) {
            self.status = None;
        }
        let status = self.status.as_ref().map(|(status, _)| status.as_str());
        let scene = mesh::scene(&self.orb, &mut self.layers, status);

        let Some(frame) = self.gpu.acquire() else {
            // The surface was made again: try again, a few times. A window
            // that's hidden gives none for as long as it is, and the next
            // event draws.
            self.skipped += 1;
            if self.skipped <= SKIPS {
                self.window.request_redraw();
            }
            return scene.placed.len();
        };
        self.skipped = 0;
        self.renderer.draw(&self.gpu.device, &self.gpu.queue, &frame.view, &scene);
        self.window.pre_present_notify();
        frame.present(&self.gpu.queue);
        scene.placed.len()
    }

    /// One frame of the bench: the scripted drag, the frame, and the GPU
    /// waited for. True once the run is over.
    fn bench_frame(&mut self) -> bool {
        let Some(frame) = self.bench.as_ref().map(|bench| bench.frame) else { return false };
        let began = Instant::now();
        let (dx, dy) = bench::script(frame);
        self.orb.scrolled(dx, dy);
        let cells = self.frame();
        self.gpu.wait();
        let ms = began.elapsed().as_secs_f32() * 1000.0;
        let Some(bench) = &mut self.bench else { return false };
        bench.record(ms, cells);
        bench.finished()
    }

    fn report(&self, pictures: usize) {
        let Some(bench) = &self.bench else { return };
        let (width, height) = self.gpu.size();
        let info = &self.gpu.adapter_info;
        println!("adapter: {} ({:?}, {})", info.name, info.backend, info.driver_info);
        println!("window: {width} × {height}, vsync off, no MSAA; each frame presented and the GPU waited for");
        println!(
            "pictures: {pictures} in the folder; {} put in layers during the run, {} held at its end (of {})",
            bench.loaded,
            self.layers.count(),
            self.renderer.layers(),
        );
        println!("cells: up to {} drawn a frame, in one draw", bench.cells);
        println!("frames: {}", bench.frame_ms.len());
        println!("{}", bench::summary(&bench.frame_ms));
    }
}

/// What to open.
pub struct Options {
    pub pictures: Arc<[PathBuf]>,
    /// A line to show at first (an empty folder).
    pub note: Option<String>,
    pub bench: bool,
    /// The controls are open from the start.
    pub panel: bool,
    /// Controls set from the command line, over the look it would start with.
    pub set: Vec<(Control, f32)>,
}

struct App {
    options: Options,
    wake: EventLoopProxy<Wake>,
    running: Option<Running>,
}

fn key(logical: &WinitKey) -> Option<Key> {
    Some(match logical {
        WinitKey::Named(NamedKey::Tab) => Key::Tab,
        WinitKey::Named(NamedKey::ArrowUp) => Key::Up,
        WinitKey::Named(NamedKey::ArrowDown) => Key::Down,
        WinitKey::Named(NamedKey::ArrowLeft) => Key::Left,
        WinitKey::Named(NamedKey::ArrowRight) => Key::Right,
        WinitKey::Named(NamedKey::Enter) => Key::Enter,
        WinitKey::Named(NamedKey::Escape) => Key::Escape,
        WinitKey::Named(NamedKey::Delete) => Key::Delete,
        WinitKey::Named(NamedKey::Backspace) => Key::Backspace,
        WinitKey::Named(NamedKey::Space) => Key::Text(' '),
        WinitKey::Character(text) => Key::Text(text.chars().next()?),
        _ => return None,
    })
}

impl ApplicationHandler<Wake> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        let bench = self.options.bench;
        let attributes = Window::default_attributes().with_title(TITLE);
        let attributes = if bench {
            // A fixed size, so the run is the same window on every machine (a
            // tiling compositor floats a window that can't be resized).
            attributes.with_inner_size(PhysicalSize::new(bench::SIZE.0, bench::SIZE.1)).with_resizable(false)
        } else {
            attributes.with_inner_size(LogicalSize::new(1280, 720))
        };
        #[cfg(all(unix, not(target_vendor = "apple")))]
        let attributes = winit::platform::wayland::WindowAttributesExtWayland::with_name(attributes, APP_ID, "");
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(err) => {
                eprintln!("[orb] could not create a window: {err}");
                event_loop.exit();
                return;
            }
        };
        let display = Box::new(event_loop.owned_display_handle());
        let gpu = match Gpu::for_window(Arc::clone(&window), display, !bench) {
            Ok(gpu) => gpu,
            Err(err) => {
                eprintln!("[orb] could not start the GPU: {err}");
                event_loop.exit();
                return;
            }
        };
        let renderer = Renderer::new(&gpu.device, gpu.format());
        let (width, height) = gpu.size();
        // The bench measures the source's look, whatever was last shown;
        // `--set` changes either.
        let (saved, mut look) = if bench { Saved::open(None) } else { Saved::user() };
        for &(control, value) in &self.options.set {
            look.set(control, value);
        }
        let orb = Orb::new(
            self.options.pictures.len(),
            saved,
            look,
            (width as f32, height as f32),
            window.scale_factor() as f32,
        );
        let mut orb = orb;
        if self.options.panel {
            orb.key(Key::Tab, false, false);
        }
        let (send, done) = mpsc::channel();
        let wake = self.wake.clone();
        let loader = Loader::start(Arc::clone(&self.options.pictures), pictures::thumbnail, send, move || {
            // A closed window isn't woken.
            let _ = wake.send_event(Wake);
        });
        window.request_redraw();
        let layers = Layers::new(renderer.layers());
        let status = self.options.note.take().map(|note| (note, Instant::now() + STATUS_FOR));
        self.running = Some(Running {
            window,
            gpu,
            renderer,
            orb,
            layers,
            loader,
            done,
            arrived: VecDeque::new(),
            failed: HashSet::new(),
            status,
            modifiers: ModifiersState::empty(),
            bench: bench.then(Bench::default),
            skipped: 0,
        });
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _wake: Wake) {
        if let Some(run) = &self.running {
            run.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(run) = self.running.as_mut() else {
            return;
        };
        let benching = run.bench.is_some();
        let mut redraw = false;
        match event {
            WindowEvent::CloseRequested => {
                if !benching {
                    run.orb.close();
                }
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                run.gpu.resize(size.width, size.height);
                let (width, height) = run.gpu.size();
                run.orb.resize(width as f32, height as f32, run.window.scale_factor() as f32);
                redraw = true;
            }
            WindowEvent::RedrawRequested if benching => {
                if run.bench_frame() {
                    run.report(self.options.pictures.len());
                    event_loop.exit();
                } else {
                    run.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                run.frame();
                // A line of status is taken down when its time is up.
                match &run.status {
                    Some((_, until)) => event_loop.set_control_flow(ControlFlow::WaitUntil(*until)),
                    None => event_loop.set_control_flow(ControlFlow::Wait),
                }
            }
            // The bench drives itself: the pointer and keys are left out.
            _ if benching => {}
            WindowEvent::ModifiersChanged(modifiers) => run.modifiers = modifiers.state(),
            WindowEvent::CursorMoved { position, .. } => {
                redraw = run.orb.moved(Some([position.x as f32, position.y as f32]));
            }
            WindowEvent::CursorLeft { .. } => redraw = run.orb.moved(None),
            WindowEvent::MouseInput { state, button, .. } => {
                let act = match (state, button) {
                    (ElementState::Pressed, MouseButton::Left) => run.orb.pressed(Button::Left),
                    (ElementState::Pressed, MouseButton::Right) => run.orb.pressed(Button::Right),
                    (ElementState::Released, MouseButton::Left) => run.orb.released(),
                    _ => None,
                };
                if let Some(act) = act {
                    run.act(act, &self.options.pictures);
                }
                redraw = true;
            }
            WindowEvent::MouseWheel { delta, .. } => {
                match delta {
                    MouseScrollDelta::LineDelta(x, y) => run.orb.scrolled(f64::from(x) * NOTCH, f64::from(y) * NOTCH),
                    MouseScrollDelta::PixelDelta(by) => run.orb.scrolled(by.x, by.y),
                }
                redraw = true;
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let Some(key) = key(&event.logical_key) {
                    let act = run.orb.key(key, run.modifiers.control_key(), run.modifiers.shift_key());
                    if let Some(act) = act {
                        run.act(act, &self.options.pictures);
                    }
                    redraw = true;
                }
            }
            _ => {}
        }
        if redraw {
            run.window.request_redraw();
        }
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: winit::event::StartCause) {
        // The status's time is up: draw it gone.
        if let (winit::event::StartCause::ResumeTimeReached { .. }, Some(run)) = (cause, &self.running) {
            run.window.request_redraw();
        }
    }
}

/// Opens the window and runs until it's closed (or the bench is over).
pub fn run(options: Options) -> Result<(), String> {
    let event_loop = EventLoop::<Wake>::with_user_event().build().map_err(|err| format!("no event loop: {err}"))?;
    // Drawn on demand: the loop sleeps until something happens. The bench
    // asks for its next frame itself.
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App { options, wake: event_loop.create_proxy(), running: None };
    event_loop.run_app(&mut app).map_err(|err| format!("event loop failed: {err}"))
}
