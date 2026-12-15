//! `gallery --bench <folder>`: a scripted walk through the room, timed.
//!
//! The walk is the same every run: the room is stepped at a fixed 1/60 s per
//! frame from a fixed pile seed, so the simulated work does not depend on how
//! fast the machine is. The run is paced to real time (a frame is not started
//! before its 1/60 s slot), so pictures stream in from the worker threads at
//! the rate they would for a player; a machine that cannot keep up simply runs
//! frames back to back.
//!
//! The frame time reported is the work one frame costs: from stepping the room
//! to the frame having reached its destination, with the GPU finished. Three
//! destinations are measured:
//! - direct: present to the window's surface (vertical sync off), then wait
//!   for the GPU;
//! - read-back: render to a texture and copy the pixels to the CPU, which is
//!   what a host that cannot share a GPU surface must do every frame;
//! - off-screen: render to a texture and wait for the GPU.
//!
//! Every frame also draws the overlay as the window does ([383]): the
//! crosshair, the hint and Gallery's own Tight bevel frame and bar, so the
//! cost of the chrome is in the numbers.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gallery_core::{Input, MemoryStore, PictureSource, Space};
use gallery_render::Renderer;
use glam::Vec3;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::args::{Args, Present};
use crate::assets;
use crate::capture::{self, Offscreen};
use crate::folder::FolderSource;
use crate::frame::Frame;
use crate::gpu::Gpu;
use crate::overlay::{Hud, Overlay};
use crate::palette::Palette;
use crate::quality::{self, Bundle};
use crate::session::Session;
use crate::upscale::{self, Upscale};
use zyme_settings::theme::Look;

/// The fixed simulated time per frame, seconds.
const STEP: f32 = 1.0 / 60.0;
/// The pile layout every benchmark run uses.
const SEED: u64 = 20_261_117;
/// Pointer travel per frame that turns the view 90° in one second.
const QUARTER_TURN: f32 = std::f32::consts::FRAC_PI_2 / 60.0 / 0.002;

/// Where the walk starts, if not at the space's spawn. The walk was laid
/// out for the room's open floor; from the hall's spawn by the west door it
/// would spend a quarter of the run with the divider filling the view and as
/// long again against the north wall and the divider's bar, which measures
/// standing nose to a wall rather than the hall. So in the hall it starts
/// by the same door wall in the south aisle, looking east, and tours the
/// floor as it does in the room ([532], `apps/gallery.md` §6).
pub fn start(space: Space) -> Option<(Vec3, f32)> {
    match space {
        Space::Room => None,
        Space::Hall => Some((Vec3::new(-17.5, 1.7, 6.5), -std::f32::consts::FRAC_PI_2)),
    }
}

/// The scripted walk: what the player does on frame `frame` of `total`. The
/// phases are fixed fractions of the run, so a shorter run is the same walk
/// cut short of nothing.
pub fn script(frame: u32, total: u32) -> Input {
    let t = frame as f32 / total.max(1) as f32;
    let idle = Input {
        captured: true,
        ..Input::default()
    };
    let walk = Input {
        move_forward: 1.0,
        ..idle
    };
    match t {
        // Stand at the spawn while the piles land, looking left then right.
        t if t < 0.05 => Input {
            look_dx: -QUARTER_TURN * 0.5,
            ..idle
        },
        t if t < 0.10 => Input {
            look_dx: QUARTER_TURN * 0.5,
            ..idle
        },
        // North through the spawn room and its piles to the far fin.
        t if t < 0.35 => walk,
        // Turn left and walk west along the north hall.
        t if t < 0.40 => Input {
            look_dx: -QUARTER_TURN,
            ..walk
        },
        t if t < 0.50 => walk,
        // About-turn, then east the length of the hall, strafing a little.
        t if t < 0.60 => Input {
            look_dx: QUARTER_TURN,
            ..idle
        },
        t if t < 0.80 => Input {
            move_right: 0.3,
            ..walk
        },
        // Turn south and walk back down the east side, looking down at the
        // floor on the way (the wood floor at a grazing angle fills the view).
        t if t < 0.85 => Input {
            look_dx: QUARTER_TURN,
            look_dy: QUARTER_TURN * 0.2,
            ..walk
        },
        t if t < 0.95 => walk,
        // Finish with a full turn on the spot.
        _ => Input {
            look_dx: QUARTER_TURN * 4.0,
            look_dy: -QUARTER_TURN * 0.2,
            ..idle
        },
    }
}

/// Nearest-rank percentile of sorted samples (`p` in 0..=100).
pub fn percentile(sorted: &[f32], p: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = ((p / 100.0) * sorted.len() as f32).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

fn summary(label: &str, samples: &[f32]) -> String {
    let mut sorted = samples.to_vec();
    sorted.sort_by(f32::total_cmp);
    let mean = sorted.iter().sum::<f32>() / sorted.len().max(1) as f32;
    format!(
        "{label:<12} p50 {:>7.3} ms   p95 {:>7.3} ms   max {:>7.3} ms   mean {:>7.3} ms",
        percentile(&sorted, 50.0),
        percentile(&sorted, 95.0),
        sorted.last().copied().unwrap_or(0.0),
        mean,
    )
}

/// The room, the renderer and the measurements of one run.
struct Run {
    session: Session,
    renderer: Renderer,
    /// The render scale's pass; `None` at full size.
    upscale: Option<Upscale>,
    /// The HUD and the frame, drawn over every frame.
    overlay: Overlay,
    device: wgpu::Device,
    queue: wgpu::Queue,
    size: (u32, u32),
    /// The Quality level measured, as it's reported, and what it comes to.
    quality: String,
    bundle: Bundle,
    frames: u32,
    done: u32,
    /// Wall time between finished frames, milliseconds.
    frame_ms: Vec<f32>,
    /// Time spent stepping the room, and encoding and submitting the draw.
    room_ms: Vec<f32>,
    draw_ms: Vec<f32>,
    /// When the run started, and when the current frame's work started.
    started: Option<Instant>,
    work_started: Instant,
    peak_texture_bytes: u64,
    peak_draw_calls: u32,
    peak_awake: usize,
}

impl Run {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        args: &Args,
        frames: u32,
        size: (u32, u32),
        adapter: &wgpu::AdapterInfo,
    ) -> Result<Self, String> {
        let folder = args.folder.clone().ok_or("--bench needs a FOLDER")?;
        let (choice, level) = quality::for_command(args.quality, adapter);
        let bundle = quality::bundle(level).with_samples(args.msaa);
        let source: Arc<dyn PictureSource> = Arc::new(FolderSource::new(
            folder,
            args.cache.clone(),
            bundle.full_edge,
        ));
        // The benchmark never touches a state file: every run starts from the
        // same fresh piles (or the same wall slots, view-only).
        let session = if args.view_only {
            Session::view_only(source, args.space.unwrap_or_default())
        } else {
            Session::arrange(
                source,
                Box::new(MemoryStore::default()),
                SEED,
                Some(args.space.unwrap_or_default()),
            )
        };
        let mut session = session;
        if let Some((eye, yaw)) = start(session.gallery.space()) {
            session.gallery.place_player(eye, yaw, 0.0);
        }
        let mut renderer = Renderer::with_options(
            device,
            queue,
            format,
            session.gallery.level(),
            &assets::LEVEL_MAPS,
            bundle.options(),
        )
        .map_err(|err| err.to_string())?;
        session.attach(&mut renderer);
        let mut run = Self {
            session,
            renderer,
            upscale: Upscale::new(device, format, bundle.scale),
            overlay: Overlay::new(device, format),
            device: device.clone(),
            queue: queue.clone(),
            size,
            quality: quality::label(choice, level),
            bundle,
            frames,
            done: 0,
            frame_ms: Vec::with_capacity(frames as usize),
            room_ms: Vec::with_capacity(frames as usize),
            draw_ms: Vec::with_capacity(frames as usize),
            started: None,
            work_started: Instant::now(),
            peak_texture_bytes: 0,
            peak_draw_calls: 0,
            peak_awake: 0,
        };
        run.load_thumbnails();
        Ok(run)
    }

    /// Wait, untimed and without stepping the room, until every thumbnail is
    /// on the GPU: the walk then starts with the piles still falling.
    fn load_thumbnails(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(300);
        let wanted = self.session.gallery.canvases().len();
        loop {
            self.session.exchange(&mut self.renderer);
            let (thumbs, _) = self.renderer.picture_texture_counts();
            if thumbs >= wanted || Instant::now() > deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn finished(&self) -> bool {
        self.done >= self.frames
    }

    /// Wait for this frame's 1/60 s slot, so the walk runs in real time.
    fn pace(&mut self) {
        let started = *self.started.get_or_insert_with(Instant::now);
        let due = started + Duration::from_secs_f32(self.done as f32 * STEP);
        if let Some(early) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(early);
        }
    }

    /// Step the room one scripted frame and draw it into `view`.
    fn draw(&mut self, view: &wgpu::TextureView) {
        self.pace();
        let input = script(self.done, self.frames);
        let start = Instant::now();
        self.work_started = start;
        self.session.frame(&input, STEP, &mut self.renderer);
        let stepped = Instant::now();
        let info = upscale::render(
            self.upscale.as_mut(),
            (&self.device, &self.queue),
            &mut self.renderer,
            view,
            self.size,
            &self.session.gallery.scene(),
        );
        let frame = Frame {
            look: Look::TightBevel,
            palette: Palette::default(),
            title: crate::zyme::TITLE.to_owned(),
            active: true,
            maximised: false,
            hover: None,
            rail_state: format!("{} pictures", self.session.gallery.canvases().len()),
            rail_place: format!("quality {}", self.quality),
        };
        self.overlay.draw(
            &self.device,
            &self.queue,
            view,
            Hud {
                hint: self.session.gallery.hint().map(gallery_core::Hint::text),
                look: Look::TightBevel,
                frame: Some(frame),
                ..Hud::plain(true, self.size.0, self.size.1, 1.0)
            },
        );
        let drawn = Instant::now();
        // The first frame compiles pipelines and is not representative.
        if self.done > 0 {
            self.room_ms
                .push(stepped.duration_since(start).as_secs_f32() * 1000.0);
            self.draw_ms
                .push(drawn.duration_since(stepped).as_secs_f32() * 1000.0);
        }
        self.peak_texture_bytes = self.peak_texture_bytes.max(self.renderer.texture_bytes());
        self.peak_draw_calls = self.peak_draw_calls.max(info.draw_calls);
        self.peak_awake = self
            .peak_awake
            .max(self.session.gallery.stats().awake_bodies);
    }

    /// The frame just drawn has reached its destination and the GPU is done.
    fn frame_done(&mut self) {
        if self.done > 0 {
            self.frame_ms
                .push(self.work_started.elapsed().as_secs_f32() * 1000.0);
        }
        self.done += 1;
    }

    fn report(&self, adapter: &wgpu::AdapterInfo, present: Present) {
        let (thumbs, fulls) = self.renderer.picture_texture_counts();
        let present = match present {
            Present::Direct => "present to the window surface (vsync off), wait for the GPU",
            Present::Readback => "render to texture, read the pixels back to the CPU",
            Present::Offscreen => "render to texture, wait for the GPU",
        };
        println!(
            "bench: {} pictures ({}), {}x{}, quality {} ({})",
            self.session.gallery.canvases().len(),
            if self.session.gallery.is_view_only() {
                "view-only, hung"
            } else {
                "arranging, fresh piles"
            },
            self.size.0,
            self.size.1,
            self.quality,
            self.bundle.describe(),
        );
        println!(
            "gpu:   {} — {:?} ({})",
            adapter.name, adapter.backend, adapter.driver_info
        );
        println!("frames: {} — {present}", self.frame_ms.len());
        println!("{}", summary("frame", &self.frame_ms));
        println!("{}", summary("  room", &self.room_ms));
        println!("{}", summary("  draw", &self.draw_ms));
        println!(
            "peak: {} draw calls, {} awake bodies, {:.1} MB of textures",
            self.peak_draw_calls,
            self.peak_awake,
            self.peak_texture_bytes as f64 / 1e6,
        );
        println!(
            "end:  {thumbs} thumbnails + {fulls} full textures on the GPU, {:.1} MB ({:.1} MB of it pictures)",
            self.renderer.texture_bytes() as f64 / 1e6,
            self.renderer.picture_texture_bytes() as f64 / 1e6,
        );
    }
}

/// Block until the GPU has finished everything submitted so far.
fn wait_for_gpu(device: &wgpu::Device) -> Result<(), String> {
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map(|_| ())
        .map_err(|err| format!("poll failed: {err}"))
}

/// The benchmark with no window: render to a texture, then either read it
/// back or just wait for the GPU.
fn run_offscreen(args: &Args, present: Present, frames: u32) -> Result<(), String> {
    let (width, height) = args.size;
    let target = Offscreen::new(width, height).map_err(|err| err.to_string())?;
    let mut run = Run::new(
        &target.device,
        &target.queue,
        capture::FORMAT,
        args,
        frames,
        args.size,
        &target.adapter_info,
    )?;
    let mut pixels = Vec::new();
    while !run.finished() {
        run.draw(&target.view);
        if present == Present::Readback {
            target
                .read_into(&mut pixels)
                .map_err(|err| err.to_string())?;
        } else {
            wait_for_gpu(&target.device)?;
        }
        run.frame_done();
    }
    run.report(&target.adapter_info, present);
    Ok(())
}

struct Direct {
    window: Arc<Window>,
    gpu: Gpu,
    run: Run,
}

struct DirectApp<'a> {
    args: &'a Args,
    frames: u32,
    state: Option<Direct>,
    error: Option<String>,
}

impl DirectApp<'_> {
    fn open(&self, event_loop: &ActiveEventLoop) -> Result<Direct, String> {
        let size = PhysicalSize::new(self.args.size.0, self.args.size.1);
        // A fixed size, so a tiling compositor floats the window instead of
        // resizing it to a tile.
        let attributes = Window::default_attributes()
            .with_title("zymeGallery — bench")
            .with_inner_size(size)
            .with_min_inner_size(size)
            .with_max_inner_size(size)
            .with_resizable(false);
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|err| format!("no window: {err}"))?,
        );
        let display = Box::new(event_loop.owned_display_handle());
        let gpu =
            Gpu::for_window(Arc::clone(&window), display, false).map_err(|err| err.to_string())?;
        let run = Run::new(
            &gpu.device,
            &gpu.queue,
            gpu.format(),
            self.args,
            self.frames,
            gpu.size(),
            &gpu.adapter_info,
        )?;
        Ok(Direct { window, gpu, run })
    }
}

impl ApplicationHandler for DirectApp<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        match self.open(event_loop) {
            Ok(state) => self.state = Some(state),
            Err(err) => {
                self.error = Some(err);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(state) = self.state.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                state.gpu.resize(size.width, size.height);
                state.run.size = state.gpu.size();
            }
            _ => {}
        }
    }

    /// One frame per turn of the event loop, as fast as it turns: redraw
    /// requests would be throttled to the display's refresh.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(state) = self.state.as_mut() else {
            return;
        };
        if state.run.finished() {
            state.run.report(&state.gpu.adapter_info, Present::Direct);
            event_loop.exit();
            return;
        }
        let Some(frame) = state.gpu.acquire() else {
            return;
        };
        state.run.draw(&frame.view);
        state.window.pre_present_notify();
        frame.present(&state.gpu.queue);
        if let Err(err) = wait_for_gpu(&state.gpu.device) {
            self.error = Some(err);
            event_loop.exit();
            return;
        }
        state.run.frame_done();
    }
}

/// Run the benchmark and print its report.
pub fn run(args: &Args, present: Present, frames: u32) -> Result<(), String> {
    if present != Present::Direct {
        return run_offscreen(args, present, frames);
    }
    let event_loop = EventLoop::new().map_err(|err| format!("no event loop: {err}"))?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = DirectApp {
        args,
        frames,
        state: None,
        error: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|err| format!("event loop failed: {err}"))?;
    match app.error {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_are_nearest_rank() {
        let sorted: Vec<f32> = (1..=100).map(|v| v as f32).collect();
        assert_eq!(percentile(&sorted, 50.0), 50.0);
        assert_eq!(percentile(&sorted, 95.0), 95.0);
        assert_eq!(percentile(&sorted, 100.0), 100.0);
        assert_eq!(percentile(&[3.0], 95.0), 3.0);
        assert_eq!(percentile(&[1.0, 2.0, 3.0, 4.0], 50.0), 2.0);
        assert_eq!(percentile(&[], 50.0), 0.0);
    }

    #[test]
    fn the_script_is_the_same_walk_at_any_length() {
        // Captured throughout, never clicking, and it does walk and turn.
        let frames = 1200;
        let inputs: Vec<Input> = (0..frames).map(|f| script(f, frames)).collect();
        assert!(
            inputs
                .iter()
                .all(|i| i.captured && !i.interact && i.scroll == 0.0)
        );
        let walking = inputs.iter().filter(|i| i.move_forward > 0.0).count();
        assert!((600..=900).contains(&walking), "{walking} walking frames");
        let turned: f32 = inputs.iter().map(|i| i.look_dx.abs()).sum::<f32>() * 0.002;
        assert!(turned > std::f32::consts::TAU, "turned {turned} rad");
        // The same phase lands on the same input in a shorter run.
        assert_eq!(script(30, 60), script(600, 1200));
        assert_eq!(script(0, 60), script(0, 1200));
    }

    #[test]
    fn the_scripted_walk_covers_the_room() {
        use gallery_core::Gallery;
        let mut gallery = Gallery::empty();
        let (mut min, mut max) = (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN));
        for frame in 0..1200 {
            gallery.frame(&script(frame, 1200), STEP);
            let p = gallery.scene().camera.position;
            min = min.min(p);
            max = max.max(p);
        }
        // From the south strip to the north hall, and well across it.
        assert!(min.z < -8.0 && max.z > 7.5, "z from {} to {}", min.z, max.z);
        assert!(max.x - min.x > 15.0, "x from {} to {}", min.x, max.x);
    }
}
