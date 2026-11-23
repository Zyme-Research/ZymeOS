//! The development window: a winit window that owns the surface and the
//! pointer, feeds the room and presents what the renderer draws.
//!
//! Since [383] it also wears the desktop's frame: while Settings' OWN TITLE
//! BARS is on (its default the look's) the window asks for no decorations
//! and draws `AppWindow`'s bar and frame itself in the overlay (`frame`),
//! following the look and the theme live (`palette::Follower`). A press on
//! the bar moves the window, on an edge or corner resizes it, a double-click
//! on the bar maximises, and the buttons minimise, maximise and close,
//! through winit's own calls. While the pointer is held for mouse-look the
//! frame takes no input. Off, Wayfire's bar is on it, as before.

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
use winit::window::{CursorGrabMode, CursorIcon, ResizeDirection, Window, WindowId};

use crate::assets;
use crate::frame::{self, Button, Edge, Frame, Hit};
use crate::gpu::Gpu;
use crate::menu::{self, Action, Menu, Over};
use crate::overlay::{Hud, Overlay};
use crate::palette::Follower;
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

/// The frame's own state: where the pointer is over it, and what it has
/// been asked.
#[derive(Default)]
struct Chrome {
    /// Whether Gallery draws its frame: Settings' switch as the window
    /// opened, as every app's bar is fixed as it opens.
    own: bool,
    focused: bool,
    /// The pointer, window pixels, while it's over the window.
    pointer: Option<(f32, f32)>,
    hover: Option<Button>,
    /// The button a press went down on: it acts on release over it.
    pressed: Option<Button>,
    /// The last press on the bar, for a double-click.
    last_bar_press: Option<Instant>,
    cursor: Option<CursorIcon>,
    menu: Option<Menu>,
}

fn direction(edge: Edge) -> (ResizeDirection, CursorIcon) {
    match edge {
        Edge::North => (ResizeDirection::North, CursorIcon::NsResize),
        Edge::South => (ResizeDirection::South, CursorIcon::NsResize),
        Edge::East => (ResizeDirection::East, CursorIcon::EwResize),
        Edge::West => (ResizeDirection::West, CursorIcon::EwResize),
        Edge::NorthWest => (ResizeDirection::NorthWest, CursorIcon::NwseResize),
        Edge::SouthEast => (ResizeDirection::SouthEast, CursorIcon::NwseResize),
        Edge::NorthEast => (ResizeDirection::NorthEast, CursorIcon::NeswResize),
        Edge::SouthWest => (ResizeDirection::SouthWest, CursorIcon::NeswResize),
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
    /// The look and the theme, followed ([383]).
    style: Follower,
    chrome: Chrome,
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
            self.chrome.menu = None;
            self.chrome.hover = None;
            self.set_cursor(None);
        } else if let Err(err) = self.window.set_cursor_grab(CursorGrabMode::None) {
            eprintln!("[gallery] could not release the pointer: {err}");
        }
        self.window.set_cursor_visible(!on);
        self.controls.captured = on;
    }

    /// The frame as it is now, while Gallery draws one.
    fn frame_view(&self) -> Option<Frame> {
        if !self.chrome.own || self.window.fullscreen().is_some() {
            return None;
        }
        let style = self.style.style();
        let gallery = &self.stage.session.gallery;
        let count = gallery.canvases().len();
        let rail_state = if gallery.held().is_some() {
            "carrying a picture".to_owned()
        } else if count == 1 {
            "1 picture".to_owned()
        } else {
            format!("{count} pictures")
        };
        Some(Frame {
            look: style.look,
            palette: style.palette,
            title: crate::zyme::TITLE.to_owned(),
            active: self.chrome.focused,
            maximised: self.window.is_maximized(),
            hover: self.chrome.hover,
            rail_state,
            rail_place: format!("quality {}", self.quality),
        })
    }

    fn size(&self) -> (f32, f32) {
        let (w, h) = self.gpu.size();
        (w as f32, h as f32)
    }

    fn scale(&self) -> f32 {
        self.window.scale_factor() as f32
    }

    fn set_cursor(&mut self, icon: Option<CursorIcon>) {
        if self.chrome.cursor != icon {
            self.window.set_cursor(icon.unwrap_or(CursorIcon::Default));
            self.chrome.cursor = icon;
        }
    }

    /// What the frame has under `(x, y)`, or the room's body with no frame.
    fn hit(&self, x: f32, y: f32) -> Hit {
        let (w, h) = self.size();
        self.frame_view()
            .map_or(Hit::Body, |frame| frame.hit(x, y, w, h, self.scale()))
    }

    /// The pointer moved over the window while it's free.
    fn pointer_moved(&mut self, x: f32, y: f32) {
        self.chrome.pointer = Some((x, y));
        if self.controls.captured {
            return;
        }
        let (w, h) = self.size();
        let scale = self.scale();
        if let Some(menu) = self.chrome.menu.as_mut() {
            let layout = menu.layout(self.overlay.fonts(), scale, w, h);
            let over = menu.over(&layout, x, y);
            menu.hover(over);
            self.set_cursor(None);
            return;
        }
        let hit = self.hit(x, y);
        self.chrome.hover = match hit {
            Hit::Button(button) => Some(button),
            _ => None,
        };
        self.set_cursor(match hit {
            Hit::Edge(edge) => Some(direction(edge).1),
            _ => None,
        });
    }

    /// A left press while the pointer is free. Returns whether the window
    /// is to close.
    fn left_press(&mut self) -> bool {
        let Some((x, y)) = self.chrome.pointer else {
            self.capture(true);
            return false;
        };
        if let Some(mut menu) = self.chrome.menu.take() {
            let (w, h) = self.size();
            let layout = menu.layout(self.overlay.fonts(), self.scale(), w, h);
            let over = menu.over(&layout, x, y);
            if over == Over::Outside {
                return false;
            }
            return match menu.press(over) {
                Some(action) => self.act(action),
                None => {
                    // A submenu opened, or padding: it stays open.
                    self.chrome.menu = Some(menu);
                    false
                }
            };
        }
        match self.hit(x, y) {
            Hit::Body => self.capture(true),
            Hit::Bar => {
                let now = Instant::now();
                let double = self.chrome.last_bar_press.is_some_and(|last| {
                    now.duration_since(last).as_millis() < frame::DOUBLE_CLICK_MS
                });
                if double {
                    self.chrome.last_bar_press = None;
                    self.window.set_maximized(!self.window.is_maximized());
                } else {
                    self.chrome.last_bar_press = Some(now);
                    if let Err(err) = self.window.drag_window() {
                        eprintln!("[gallery] could not move the window: {err}");
                    }
                }
            }
            Hit::Button(button) => self.chrome.pressed = Some(button),
            Hit::Edge(edge) => {
                if let Err(err) = self.window.drag_resize_window(direction(edge).0) {
                    eprintln!("[gallery] could not resize the window: {err}");
                }
            }
        }
        false
    }

    /// A left release: a button acts when the press went down on it and
    /// the pointer is still over it. Returns whether the window is to close.
    fn left_release(&mut self) -> bool {
        let Some(button) = self.chrome.pressed.take() else {
            return false;
        };
        let Some((x, y)) = self.chrome.pointer else {
            return false;
        };
        if self.hit(x, y) != Hit::Button(button) {
            return false;
        }
        match button {
            Button::Minimise => self.window.set_minimized(true),
            Button::Maximise => self.window.set_maximized(!self.window.is_maximized()),
            Button::Close => return true,
        }
        false
    }

    /// A right press while the pointer is free: the menu, over the room.
    fn right_press(&mut self) {
        let Some((x, y)) = self.chrome.pointer else {
            return;
        };
        if self.hit(x, y) != Hit::Body && self.chrome.menu.is_none() {
            return;
        }
        let items = menu::items(self.perf.visible(), self.chooser.choice());
        self.chrome.menu = Some(Menu::open((x, y), items));
        self.chrome.hover = None;
        self.set_cursor(None);
    }

    /// Does a menu item's action. Returns whether the window is to close.
    fn act(&mut self, action: Action) -> bool {
        match action {
            Action::Look => self.capture(true),
            Action::FrameTimes => self.perf.toggle(),
            Action::Quality(choice) => {
                if self.chooser.choose(choice) {
                    self.apply_quality();
                }
            }
            Action::Close => return true,
        }
        false
    }

    /// A new Quality choice in settings.json ([309]).
    fn follow_quality(&mut self, now: Instant) {
        if self.chooser.poll(now) {
            self.apply_quality();
        }
    }

    /// The choice as it is now: if it comes to another level, the room is
    /// written, and read again with a renderer and a picture source made
    /// for that level, the player standing where they stood. A canvas in
    /// hand is put down by the save.
    fn apply_quality(&mut self) {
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
        self.style.poll(now);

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
        let style = self.style.style();
        let hud = Hud {
            captured: self.controls.captured,
            hint: self
                .stage
                .session
                .gallery
                .hint()
                .map(gallery_core::Hint::text),
            // The F3 text, under the Quality level in use.
            perf: self
                .perf
                .text()
                .map(|text| format!("quality {}\n{text}", self.quality)),
            width,
            height,
            scale: self.scale(),
            look: style.look,
            palette: style.palette,
            frame: self.frame_view(),
            menu: self.chrome.menu.clone(),
        };
        self.overlay
            .draw(&self.gpu.device, &self.gpu.queue, &frame.view, hud);
        self.window.pre_present_notify();
        frame.present(&self.gpu.queue);
    }

    /// Writes the room and ends the run.
    fn close(&mut self, event_loop: &ActiveEventLoop) {
        self.stage.session.close(&mut self.stage.renderer);
        event_loop.exit();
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
        // The look and whether to draw the frame, as Settings keeps them.
        let style = Follower::user();
        let own = style.style().own_bar;
        let attributes = Window::default_attributes()
            .with_title(crate::zyme::TITLE)
            .with_inner_size(LogicalSize::new(self.size.0, self.size.1))
            .with_decorations(!own);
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
            style,
            chrome: Chrome {
                own,
                focused: true,
                ..Chrome::default()
            },
        });
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(run) = self.running.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => run.close(event_loop),
            WindowEvent::Resized(size) => {
                run.gpu.resize(size.width, size.height);
                run.window.request_redraw();
            }
            WindowEvent::Focused(focused) => {
                run.chrome.focused = focused;
                if !focused {
                    run.capture(false);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                run.pointer_moved(position.x as f32, position.y as f32);
            }
            WindowEvent::CursorLeft { .. } => {
                run.chrome.pointer = None;
                run.chrome.hover = None;
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let down = event.state == ElementState::Pressed;
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyW) => run.controls.forward = down,
                    PhysicalKey::Code(KeyCode::KeyS) => run.controls.back = down,
                    PhysicalKey::Code(KeyCode::KeyA) => run.controls.left = down,
                    PhysicalKey::Code(KeyCode::KeyD) => run.controls.right = down,
                    PhysicalKey::Code(KeyCode::Space) => run.controls.jump = down,
                    PhysicalKey::Code(KeyCode::Escape) if down && run.chrome.menu.is_some() => {
                        run.chrome.menu = None;
                    }
                    PhysicalKey::Code(KeyCode::Escape) if down => run.capture(false),
                    PhysicalKey::Code(KeyCode::F3) if down && !event.repeat => run.perf.toggle(),
                    _ => {}
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let close = match (state, button) {
                    // Held for mouse-look, every click is the game's, and the
                    // frame takes none.
                    (ElementState::Pressed, MouseButton::Left) if run.controls.captured => {
                        run.controls.interact = true;
                        false
                    }
                    (ElementState::Pressed, MouseButton::Left) => run.left_press(),
                    (ElementState::Released, MouseButton::Left) => run.left_release(),
                    (ElementState::Pressed, MouseButton::Right) if !run.controls.captured => {
                        run.right_press();
                        false
                    }
                    _ => false,
                };
                if close {
                    run.close(event_loop);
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
