//! The development window: a winit window that owns the surface and the
//! pointer, feeds the room and presents what the renderer draws.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use gallery_core::{Input, PictureSource};
use gallery_render::Renderer;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

use crate::assets;
use crate::gpu::Gpu;
use crate::overlay::{Hud, Overlay};
use crate::perf::PerfHud;
use crate::quality::{self, Bundle, Chooser};
use crate::session::{self, Session};
use crate::store::FileStateStore;
use crate::upscale::{self, Upscale};
use zyme_settings::gallery::Level;

/// Makes the picture source, for full-size copies of the longest edge it is
/// given: a named folder, or the io.json input (`zyme`).
pub type MakeSource = Box<dyn Fn(u32) -> Arc<dyn PictureSource>>;

/// What the window shows: where the pictures come from and where the room
/// is kept.
pub struct Room {
    pub source: MakeSource,
    /// The saved-state file; `None` opens the room view-only.
    pub state: Option<PathBuf>,
}

/// The room as drawn at one Quality level ([309]): everything a new level
/// makes again.
struct Stage {
    session: Session,
    renderer: Renderer,
    /// The render scale's pass; `None` at full size.
    upscale: Option<Upscale>,
}

impl Room {
    /// The room read from where it's kept, with a renderer for `bundle`.
    fn stage(&self, gpu: &Gpu, bundle: Bundle) -> Result<Stage, String> {
        let source = (self.source)(bundle.full_edge);
        let session = match &self.state {
            Some(state) => Session::arrange(
                source,
                Box::new(FileStateStore::new(state.clone())),
                session::time_seed(),
            ),
            None => Session::view_only(source),
        };
        let mut renderer = Renderer::with_options(
            &gpu.device,
            &gpu.queue,
            gpu.format(),
            session.gallery.level(),
            &assets::LEVEL_MAPS,
            bundle.options(),
        )
        .map_err(|err| format!("could not build the renderer: {err}"))?;
        session.attach(&mut renderer);
        Ok(Stage {
            session,
            renderer,
            upscale: Upscale::new(&gpu.device, gpu.format(), bundle.scale),
        })
    }
}

/// Keys and pointer travel gathered between frames.
#[derive(Default)]
struct Controls {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    jump: bool,
    look: (f32, f32),
    interact: bool,
    scroll: f32,
    captured: bool,
}

impl Controls {
    fn axis(positive: bool, negative: bool) -> f32 {
        f32::from(u8::from(positive)) - f32::from(u8::from(negative))
    }

    /// The input for this frame; per-frame deltas are taken.
    fn take(&mut self) -> Input {
        let (look_dx, look_dy) = std::mem::take(&mut self.look);
        Input {
            move_forward: Self::axis(self.forward, self.back),
            move_right: Self::axis(self.right, self.left),
            look_dx,
            look_dy,
            jump: self.jump,
            interact: std::mem::take(&mut self.interact),
            scroll: std::mem::take(&mut self.scroll),
            captured: self.captured,
        }
    }
}

struct Running {
    window: Arc<Window>,
    gpu: Gpu,
    room: Room,
    stage: Stage,
    /// The Quality choice, followed; the level it comes to on this adapter;
    /// and both as the F3 text says them ("auto: high").
    chooser: Chooser,
    level: Level,
    quality: String,
    /// `--msaa`'s samples, standing in for every level's.
    msaa: Option<u32>,
    controls: Controls,
    overlay: Overlay,
    perf: PerfHud,
    last_frame: Option<Instant>,
}

impl Running {
    fn capture(&mut self, on: bool) {
        if on {
            let grabbed = self
                .window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined));
            if let Err(err) = grabbed {
                eprintln!("[gallery] could not capture the pointer: {err}");
                return;
            }
        } else if let Err(err) = self.window.set_cursor_grab(CursorGrabMode::None) {
            eprintln!("[gallery] could not release the pointer: {err}");
        }
        self.window.set_cursor_visible(!on);
        self.controls.captured = on;
    }

    /// A new Quality choice in settings.json ([309]): if it comes to another
    /// level, the room is written, and read again with a renderer and a
    /// picture source made for that level, the player standing where they
    /// stood. A canvas in hand is put down by the save.
    fn follow_quality(&mut self, now: Instant) {
        if !self.chooser.poll(now) {
            return;
        }
        let choice = self.chooser.choice();
        let level = choice.level(&quality::facts(&self.gpu.adapter_info));
        self.quality = quality::label(choice, level);
        eprintln!("[gallery] quality {}", self.quality);
        if level == self.level {
            return;
        }
        self.stage.session.close(&mut self.stage.renderer);
        let gallery = &self.stage.session.gallery;
        let (eye, yaw, pitch) = (
            gallery.scene().camera.position,
            gallery.player().yaw,
            gallery.player().pitch,
        );
        let bundle = quality::bundle(level).with_samples(self.msaa);
        match self.room.stage(&self.gpu, bundle) {
            Ok(mut stage) => {
                stage.session.gallery.place_player(eye, yaw, pitch);
                self.stage = stage;
                self.level = level;
            }
            Err(err) => eprintln!("[gallery] quality stays as it was: {err}"),
        }
    }

    fn frame(&mut self) {
        let now = Instant::now();
        let raw_dt = self
            .last_frame
            .map_or(0.0, |last| now.duration_since(last).as_secs_f32());
        self.last_frame = Some(now);
        self.follow_quality(now);

        let input = self.controls.take();
        let stage = &mut self.stage;
        stage.session.frame(&input, raw_dt, &mut stage.renderer);

        let Some(frame) = self.gpu.acquire() else {
            return;
        };
        let (width, height) = self.gpu.size();
        let info = upscale::render(
            stage.upscale.as_mut(),
            (&self.gpu.device, &self.gpu.queue),
            &mut stage.renderer,
            &frame.view,
            (width, height),
            &stage.session.gallery.scene(),
        );
        // Sampled after the draw, with the true frame time.
        self.perf.update(
            raw_dt * 1000.0,
            stage.session.gallery.stats().substeps,
            info,
            stage.renderer.resources(),
        );
        self.overlay.draw(
            &self.gpu.device,
            &self.gpu.queue,
            &frame.view,
            Hud {
                captured: self.controls.captured,
                hint: stage.session.gallery.hint().map(gallery_core::Hint::text),
                // The F3 text, under the Quality level in use.
                perf: self
                    .perf
                    .text()
                    .map(|text| format!("quality {}\n{text}", self.quality)),
                width,
                height,
                scale: self.window.scale_factor() as f32,
            },
        );
        self.window.pre_present_notify();
        frame.present(&self.gpu.queue);
    }
}

struct App {
    size: (u32, u32),
    /// What to show and how, handed to the window when it opens.
    opening: Option<(Room, Chooser)>,
    msaa: Option<u32>,
    running: Option<Running>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some((room, chooser)) = self.opening.take() else {
            return;
        };
        let attributes = Window::default_attributes()
            .with_title(crate::zyme::TITLE)
            .with_inner_size(LogicalSize::new(self.size.0, self.size.1));
        // The Wayland app_id is the .desktop file's name, so the shell
        // matches the window to its start-menu entry.
        #[cfg(all(unix, not(target_vendor = "apple")))]
        let attributes = winit::platform::wayland::WindowAttributesExtWayland::with_name(
            attributes,
            crate::zyme::APP_ID,
            "",
        );
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(err) => {
                eprintln!("[gallery] could not create a window: {err}");
                event_loop.exit();
                return;
            }
        };
        let display = Box::new(event_loop.owned_display_handle());
        let gpu = match Gpu::for_window(Arc::clone(&window), display, true) {
            Ok(gpu) => gpu,
            Err(err) => {
                eprintln!("[gallery] could not start the GPU: {err}");
                event_loop.exit();
                return;
            }
        };
        // The level: the choice as it is now, on the adapter just found.
        let choice = chooser.choice();
        let level = choice.level(&quality::facts(&gpu.adapter_info));
        let quality = quality::label(choice, level);
        eprintln!("[gallery] quality {quality}");
        let stage = match room.stage(&gpu, quality::bundle(level).with_samples(self.msaa)) {
            Ok(stage) => stage,
            Err(err) => {
                eprintln!("[gallery] {err}");
                event_loop.exit();
                return;
            }
        };
        let overlay = Overlay::new(&gpu.device, gpu.format());
        window.request_redraw();
        self.running = Some(Running {
            window,
            gpu,
            room,
            stage,
            chooser,
            level,
            quality,
            msaa: self.msaa,
            controls: Controls::default(),
            overlay,
            perf: PerfHud::default(),
            last_frame: None,
        });
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(run) = self.running.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => {
                run.stage.session.close(&mut run.stage.renderer);
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                run.gpu.resize(size.width, size.height);
                run.window.request_redraw();
            }
            WindowEvent::Focused(false) => run.capture(false),
            WindowEvent::KeyboardInput { event, .. } => {
                let down = event.state == ElementState::Pressed;
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyW) => run.controls.forward = down,
                    PhysicalKey::Code(KeyCode::KeyS) => run.controls.back = down,
                    PhysicalKey::Code(KeyCode::KeyA) => run.controls.left = down,
                    PhysicalKey::Code(KeyCode::KeyD) => run.controls.right = down,
                    PhysicalKey::Code(KeyCode::Space) => run.controls.jump = down,
                    PhysicalKey::Code(KeyCode::Escape) if down => run.capture(false),
                    PhysicalKey::Code(KeyCode::F3) if down && !event.repeat => run.perf.toggle(),
                    _ => {}
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if run.controls.captured {
                    run.controls.interact = true;
                } else {
                    // The capturing click never reaches the game, as in the JS.
                    run.capture(true);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // DOM deltaY: a notch away from the user is about -100.
                run.controls.scroll += match delta {
                    MouseScrollDelta::LineDelta(_, y) => -y * 100.0,
                    MouseScrollDelta::PixelDelta(p) => -p.y as f32,
                };
            }
            WindowEvent::RedrawRequested => {
                run.frame();
                run.window.request_redraw();
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        let Some(run) = self.running.as_mut() else {
            return;
        };
        if let DeviceEvent::MouseMotion { delta } = event
            && run.controls.captured
        {
            run.controls.look.0 += delta.0 as f32;
            run.controls.look.1 += delta.1 as f32;
        }
    }
}

/// Open the window on `room` and run until it is closed, drawing at the
/// Quality level `chooser` holds and following it ([309]); `msaa` is
/// `--msaa`'s samples, if it was given.
pub fn run(
    size: (u32, u32),
    room: Room,
    chooser: Chooser,
    msaa: Option<u32>,
) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|err| format!("no event loop: {err}"))?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        size,
        opening: Some((room, chooser)),
        msaa,
        running: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|err| format!("event loop failed: {err}"))
}
