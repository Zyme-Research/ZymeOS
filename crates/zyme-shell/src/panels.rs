//! Layer-shell mode (`zyme-shell --panels`): the Linux session's shape.
//!
//! Each piece of the shell gets its own `wlr-layer-shell` surface: the
//! wallpaper on the background layer, the bars on the top layer with space
//! reserved so windows keep clear of them, and the start menu on the overlay
//! layer while it is open. The compositor manages the windows; the shell draws
//! around them.
//!
//! winit can't make layer surfaces, so this is a small custom Slint platform:
//! smithay-client-toolkit talks to the compositor, and Slint's FemtoVG renderer
//! draws each surface through wgpu, the same renderer the windowed mode uses.
//! Like `toplevels.rs`, it's part of the thin Linux platform layer (§4.2).
//!
//! A panel can also take files dragged onto it from other programs
//! ([`Panels::take_drops`]; only the wallpaper does): the data device
//! accepts `text/uri-list`, preferring move when the source offers it, and
//! reads the list from the source's pipe as a calloop source, so the event
//! loop never waits on another process (`core/drag-and-drop.md` §6.5).

use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::io::Read as _;
use std::os::unix::ffi::OsStringExt as _;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use raw_window_handle::{RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle};
use slint::platform::femtovg_renderer::FemtoVGWGPURenderer;
use slint::platform::{
    EventLoopProxy, Key, Platform, PointerEventButton, Renderer, WindowAdapter, WindowEvent,
};
use slint::wgpu_30::wgpu;
use slint::{EventLoopError, LogicalPosition, LogicalSize, PhysicalSize, PlatformError, SharedString};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, Region};
use smithay_client_toolkit::data_device_manager::data_device::{DataDevice, DataDeviceHandler};
use smithay_client_toolkit::data_device_manager::data_offer::{DataOfferHandler, DragOffer};
use smithay_client_toolkit::data_device_manager::data_source::DataSourceHandler;
use smithay_client_toolkit::data_device_manager::{DataDeviceManagerState, WritePipe};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle, PostAction, channel};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers};
use smithay_client_toolkit::seat::pointer::{
    CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, ThemedPointer,
};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{
    delegate_compositor, delegate_data_device, delegate_keyboard, delegate_layer, delegate_output, delegate_pointer, delegate_registry,
    delegate_seat, delegate_shm, registry_handlers,
};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::wl_data_device::WlDataDevice;
use wayland_client::protocol::wl_data_device_manager::DndAction;
use wayland_client::protocol::wl_data_source::WlDataSource;
use wayland_client::protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface::WlSurface};
use wayland_client::{Connection, Proxy, QueueHandle};
use zyme_files::ops::Paste;

/// Where a panel sits. Sizes are logical pixels.
#[derive(Clone, Copy)]
pub struct Spec {
    namespace: &'static str,
    layer: Layer,
    anchor: Anchor,
    /// 0 stretches between the anchored edges.
    height: u32,
    exclusive_zone: i32,
    keyboard: KeyboardInteractivity,
    /// When set, only this many pixels at the bottom take input; the rest of
    /// the surface lets clicks through.
    input_height: Option<u32>,
}

impl Spec {
    /// The whole output, under every window. It takes the keyboard when
    /// clicked, so the desktop's icons see Ctrl and Shift.
    pub fn wallpaper() -> Self {
        Self {
            namespace: "zyme-wallpaper",
            layer: Layer::Background,
            anchor: Anchor::all(),
            height: 0,
            exclusive_zone: -1,
            keyboard: KeyboardInteractivity::OnDemand,
            input_height: None,
        }
    }

    /// Along the top edge; windows keep clear of all of it.
    pub fn top_bar(height: u32) -> Self {
        Self {
            namespace: "zyme-bar",
            layer: Layer::Top,
            anchor: Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
            height,
            exclusive_zone: height.try_into().unwrap_or(i32::MAX),
            keyboard: KeyboardInteractivity::None,
            input_height: None,
        }
    }

    /// Along the bottom edge. Windows keep clear of the bottom `reserved`
    /// pixels, which are also the only ones taking input.
    pub fn taskbar(height: u32, reserved: u32) -> Self {
        Self {
            namespace: "zyme-taskbar",
            layer: Layer::Top,
            anchor: Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
            height,
            exclusive_zone: reserved.try_into().unwrap_or(i32::MAX),
            keyboard: KeyboardInteractivity::None,
            input_height: Some(reserved),
        }
    }

    /// Everything between the bars, above every window, holding the keyboard
    /// while it is shown.
    pub fn menu() -> Self {
        Self {
            namespace: "zyme-start-menu",
            layer: Layer::Overlay,
            anchor: Anchor::all(),
            height: 0,
            exclusive_zone: 0,
            keyboard: KeyboardInteractivity::Exclusive,
            input_height: None,
        }
    }
}

/// The handle `main` keeps to place panels before showing them.
pub struct Panels {
    shared: Rc<Shared>,
}

impl Panels {
    /// Gives a panel its place. Call before `show()`.
    pub fn place(&self, window: &slint::Window, spec: Spec) {
        if let Some(panel) = self.shared.live_panels().into_iter().find(|panel| std::ptr::eq(&panel.window, window)) {
            panel.spec.set(Some(spec));
        }
    }

    /// Lets files be dragged onto a panel from other programs: `hook` hears
    /// where the drag is and what was dropped.
    pub fn take_drops(&self, window: &slint::Window, hook: impl Fn(Drag) + 'static) {
        let Some(panel) = self.shared.live_panels().into_iter().find(|panel| std::ptr::eq(&panel.window, window)) else {
            return;
        };
        *panel.drops.borrow_mut() = Some(Box::new(hook));
        if let Some(surface) = panel.surface() {
            self.shared.wl.borrow_mut().drop_surfaces.push(surface);
        }
    }
}

/// A drag from another program over a panel that takes drops. Positions
/// are logical pixels on the panel.
pub enum Drag {
    /// Over the panel here (it just came in, or moved).
    Over(LogicalPosition),
    /// Gone again without a drop.
    Left,
    /// Let go here: these local files, to be moved or copied.
    Dropped { at: LogicalPosition, paths: Vec<PathBuf>, how: Paste },
}

type DropHook = Box<dyn Fn(Drag)>;

/// The one kind of drag the panels take: a list of files.
const URI_LIST: &str = "text/uri-list";

/// What to do with a drop, from the action the compositor settled on. The
/// panels offer move and copy and prefer move, so a source that allows
/// move (a file manager without Ctrl) moves, and one that only copies (a
/// file manager with Ctrl, a browser) copies.
fn paste_for(action: DndAction) -> Option<Paste> {
    if action.contains(DndAction::Move) {
        Some(Paste::Move)
    } else if action.contains(DndAction::Copy) {
        Some(Paste::Copy)
    } else {
        None
    }
}

/// `text/uri-list` (RFC 2483) to local paths: `#` lines are comments, and
/// only `file:` URIs on this machine count (no host, or `localhost`), with
/// `%XX` unescaped. A browser's `https://` links are left out.
fn uri_list(text: &str) -> Vec<PathBuf> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(local_path)
        .collect()
}

fn local_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file:")?;
    let path = match rest.strip_prefix("//") {
        Some(after) => {
            let at = after.find('/')?;
            let (host, path) = after.split_at(at);
            if !(host.is_empty() || host.eq_ignore_ascii_case("localhost")) {
                return None;
            }
            path
        }
        None => rest,
    };
    if !path.starts_with('/') {
        return None;
    }
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        if byte == b'%'
            && let Some(hex) = path.get(i + 1..i + 3)
            && let Ok(decoded) = u8::from_str_radix(hex, 16)
        {
            out.push(decoded);
            i += 3;
        } else {
            out.push(byte);
            i += 1;
        }
    }
    Some(PathBuf::from(OsString::from_vec(out)))
}

/// Connects to the compositor and makes this the Slint platform. Fails when
/// there is no Wayland session or no layer shell (GNOME, X11), or no GPU.
pub fn install() -> Result<Panels, PlatformError> {
    let connection = Connection::connect_to_env().map_err(|err| format!("no Wayland session: {err}"))?;
    let (globals, queue) = registry_queue_init::<Wl>(&connection).map_err(|err| format!("{err}"))?;
    let qh = queue.handle();
    let event_loop = EventLoop::<Wl>::try_new().map_err(|err| format!("{err}"))?;
    WaylandSource::new(connection.clone(), queue)
        .insert(event_loop.handle())
        .map_err(|err| format!("{err}"))?;

    // invoke_from_event_loop and quit arrive here from any thread.
    let (sender, receiver) = channel::channel::<Message>();
    event_loop
        .handle()
        .insert_source(receiver, |event, _, wl| {
            if let channel::Event::Msg(message) = event {
                wl.pending.push(match message {
                    Message::Call(call) => Pending::Call(call),
                    Message::Quit => Pending::Quit,
                });
            }
        })
        .map_err(|err| format!("{err}"))?;

    let compositor = CompositorState::bind(&globals, &qh).map_err(|err| format!("{err}"))?;
    let layer_shell = LayerShell::bind(&globals, &qh)
        .map_err(|err| format!("the compositor has no layer shell (wlr-layer-shell): {err}"))?;
    let shm = Shm::bind(&globals, &qh).map_err(|err| format!("{err}"))?;
    // Without it (no compositor lacks it in practice) nothing takes drops.
    let data_devices = DataDeviceManagerState::bind(&globals, &qh)
        .map_err(|err| eprintln!("zyme-shell: no drag and drop: {err}"))
        .ok();
    let wl = Wl {
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        compositor,
        layer_shell,
        shm,
        loop_handle: event_loop.handle(),
        keyboard: None,
        pointer: None,
        keyboard_focus: None,
        home: None,
        pending: Vec::new(),
        data_devices,
        data_device: None,
        drop_surfaces: Vec::new(),
        dragging: None,
    };

    let shared = Rc::new(Shared {
        connection,
        qh,
        wl: RefCell::new(wl),
        event_loop: RefCell::new(event_loop),
        sender,
        gpu: Gpu::new()?,
        panels: RefCell::default(),
        start: Instant::now(),
        quit: Cell::new(false),
    });
    slint::platform::set_platform(Box::new(PanelPlatform { shared: Rc::clone(&shared) }))
        .map_err(|err| format!("{err}"))?;
    Ok(Panels { shared })
}

struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

impl Gpu {
    fn new() -> Result<Self, PlatformError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .map_err(|err| format!("no GPU adapter: {err}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .map_err(|err| format!("no GPU device: {err}"))?;
        Ok(Self { instance, adapter, device, queue })
    }
}

enum Message {
    Call(Box<dyn FnOnce() + Send>),
    Quit,
}

/// Work gathered while dispatching Wayland events, done afterwards, when no
/// borrow of the Wayland state is held and Slint may call back in freely.
enum Pending {
    Configure(WlSurface, u32, u32),
    Closed(WlSurface),
    Scale(WlSurface, i32),
    Input(WlSurface, WindowEvent),
    Drag(WlSurface, Drag),
    Call(Box<dyn FnOnce() + Send>),
    Quit,
}

struct Shared {
    connection: Connection,
    qh: QueueHandle<Wl>,
    wl: RefCell<Wl>,
    event_loop: RefCell<EventLoop<'static, Wl>>,
    sender: channel::Sender<Message>,
    gpu: Gpu,
    panels: RefCell<Vec<Weak<Panel>>>,
    start: Instant,
    quit: Cell<bool>,
}

impl Shared {
    fn live_panels(&self) -> Vec<Rc<Panel>> {
        let mut panels = self.panels.borrow_mut();
        panels.retain(|panel| panel.strong_count() > 0);
        panels.iter().filter_map(Weak::upgrade).collect()
    }

    fn panel_for(&self, surface: &WlSurface) -> Option<Rc<Panel>> {
        self.live_panels().into_iter().find(|panel| panel.surface().as_ref() == Some(surface))
    }

    fn run_pending(&self) {
        loop {
            let pending = std::mem::take(&mut self.wl.borrow_mut().pending);
            if pending.is_empty() {
                return;
            }
            for item in pending {
                match item {
                    Pending::Configure(surface, width, height) => {
                        if let Some(panel) = self.panel_for(&surface) {
                            panel.configure(width, height);
                        }
                    }
                    Pending::Closed(surface) => {
                        if let Some(panel) = self.panel_for(&surface) {
                            panel.unmap();
                        }
                    }
                    Pending::Scale(surface, scale) => {
                        if let Some(panel) = self.panel_for(&surface) {
                            panel.set_scale(scale);
                        }
                    }
                    Pending::Input(surface, event) => {
                        if let Some(panel) = self.panel_for(&surface)
                            && let Err(err) = panel.window.dispatch_event_with_result(event)
                        {
                            eprintln!("zyme-shell: {err}");
                        }
                    }
                    Pending::Drag(surface, drag) => {
                        if let Some(panel) = self.panel_for(&surface)
                            && let Some(hook) = panel.drops.borrow().as_ref()
                        {
                            hook(drag);
                        }
                    }
                    Pending::Call(call) => call(),
                    Pending::Quit => self.quit.set(true),
                }
            }
        }
    }
}

struct PanelPlatform {
    shared: Rc<Shared>,
}

impl Platform for PanelPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let gpu = &self.shared.gpu;
        let renderer =
            FemtoVGWGPURenderer::new(gpu.instance.clone(), gpu.device.clone(), gpu.queue.clone())?;
        let panel = Rc::new_cyclic(|weak: &Weak<Panel>| Panel {
            window: slint::Window::new(weak.clone()),
            renderer,
            shared: Rc::clone(&self.shared),
            spec: Cell::new(None),
            mapped: RefCell::new(None),
            size: Cell::new((0, 0)),
            scale: Cell::new(1),
            dirty: Cell::new(true),
            drops: RefCell::new(None),
        });
        self.shared.panels.borrow_mut().push(Rc::downgrade(&panel));
        Ok(panel)
    }

    fn run_event_loop(&self) -> Result<(), PlatformError> {
        let shared = &self.shared;
        loop {
            shared.run_pending();
            if shared.quit.replace(false) {
                return Ok(());
            }
            slint::platform::update_timers_and_animations();
            let panels = shared.live_panels();
            for panel in &panels {
                panel.render();
            }
            let animating = panels.iter().any(|panel| panel.window.has_active_animations());
            let timeout = if animating {
                Some(Duration::from_millis(16))
            } else {
                slint::platform::duration_until_next_timer_update()
            };
            shared.connection.flush().map_err(|err| format!("lost the compositor: {err}"))?;
            let mut wl = shared.wl.borrow_mut();
            shared
                .event_loop
                .borrow_mut()
                .dispatch(timeout, &mut wl)
                .map_err(|err| format!("lost the compositor: {err}"))?;
        }
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(LoopProxy(self.shared.sender.clone())))
    }

    fn duration_since_start(&self) -> Duration {
        self.shared.start.elapsed()
    }
}

struct LoopProxy(channel::Sender<Message>);

impl EventLoopProxy for LoopProxy {
    fn quit_event_loop(&self) -> Result<(), EventLoopError> {
        self.0.send(Message::Quit).map_err(|_| EventLoopError::EventLoopTerminated)
    }

    fn invoke_from_event_loop(&self, event: Box<dyn FnOnce() + Send>) -> Result<(), EventLoopError> {
        self.0.send(Message::Call(event)).map_err(|_| EventLoopError::EventLoopTerminated)
    }
}

/// A layer surface while the panel is shown. The wgpu surface is declared
/// first so it is dropped before the Wayland surface it draws to.
struct Mapped {
    target: wgpu::Surface<'static>,
    config: Option<wgpu::SurfaceConfiguration>,
    layer: LayerSurface,
}

/// One Slint window on one layer surface.
struct Panel {
    window: slint::Window,
    renderer: FemtoVGWGPURenderer,
    shared: Rc<Shared>,
    spec: Cell<Option<Spec>>,
    mapped: RefCell<Option<Mapped>>,
    /// Logical size from the compositor's last configure.
    size: Cell<(u32, u32)>,
    scale: Cell<i32>,
    dirty: Cell<bool>,
    /// Hears drags from other programs, for a panel that takes them.
    drops: RefCell<Option<DropHook>>,
}

impl Panel {
    fn surface(&self) -> Option<WlSurface> {
        self.mapped.borrow().as_ref().map(|mapped| mapped.layer.wl_surface().clone())
    }

    fn map(&self) -> Result<(), PlatformError> {
        if self.mapped.borrow().is_some() {
            return Ok(());
        }
        let spec = self.spec.get().ok_or("a panel was shown before it was placed")?;
        let shared = &self.shared;
        let mut wl = shared.wl.borrow_mut();
        let surface = wl.compositor.create_surface(&shared.qh);
        let layer = wl
            .layer_shell
            .create_layer_surface(&shared.qh, surface, spec.layer, Some(spec.namespace), wl.home.as_ref());
        layer.set_anchor(spec.anchor);
        layer.set_size(0, spec.height);
        layer.set_exclusive_zone(spec.exclusive_zone);
        layer.set_keyboard_interactivity(spec.keyboard);
        let region = match spec.input_height {
            Some(input) => {
                let region = Region::new(&wl.compositor).map_err(|err| format!("{err}"))?;
                let top = spec.height.saturating_sub(input);
                // Wider than any output; the compositor clips it to the surface.
                region.add(0, top.try_into().unwrap_or(0), 1 << 16, input.try_into().unwrap_or(0));
                layer.set_input_region(Some(region.wl_region()));
                Some(region)
            }
            None => None,
        };
        // The first commit carries no buffer; the compositor answers with a
        // configure that gives the size (`configure`).
        layer.commit();
        drop(region);
        if self.drops.borrow().is_some() {
            wl.drop_surfaces.push(layer.wl_surface().clone());
        }
        drop(wl);

        let display = NonNull::new(shared.connection.backend().display_ptr().cast())
            .ok_or("the Wayland display has no pointer")?;
        let window = NonNull::new(layer.wl_surface().id().as_ptr().cast())
            .ok_or("the Wayland surface has no pointer")?;
        // SAFETY: both pointers come from live Wayland objects. The display
        // lives as long as `shared.connection`, which outlives every panel,
        // and `Mapped` drops the wgpu surface before the layer surface.
        let target = unsafe {
            shared.gpu.instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(RawDisplayHandle::Wayland(WaylandDisplayHandle::new(display))),
                raw_window_handle: RawWindowHandle::Wayland(WaylandWindowHandle::new(window)),
            })
        }
        .map_err(|err| format!("could not draw on a layer surface: {err}"))?;
        *self.mapped.borrow_mut() = Some(Mapped { target, config: None, layer });
        Ok(())
    }

    fn unmap(&self) {
        let Some(mapped) = self.mapped.take() else { return };
        // A surface left behind would only take drags no panel hears.
        if let Ok(mut wl) = self.shared.wl.try_borrow_mut() {
            wl.drop_surfaces.retain(|surface| surface != mapped.layer.wl_surface());
        }
    }

    fn configure(&self, width: u32, height: u32) {
        self.size.set((width, height));
        self.reconfigure();
        let scale = self.scale.get() as f32;
        for event in [
            WindowEvent::ScaleFactorChanged { scale_factor: scale },
            WindowEvent::Resized { size: LogicalSize::new(width as f32, height as f32) },
        ] {
            if let Err(err) = self.window.dispatch_event_with_result(event) {
                eprintln!("zyme-shell: {err}");
            }
        }
        self.dirty.set(true);
    }

    fn set_scale(&self, scale: i32) {
        if self.scale.replace(scale) != scale {
            let (width, height) = self.size.get();
            self.configure(width, height);
        }
    }

    /// Sizes the wgpu surface to the compositor's configure and the output's scale.
    fn reconfigure(&self) {
        let mut mapped = self.mapped.borrow_mut();
        let Some(mapped) = mapped.as_mut() else { return };
        let PhysicalSize { width, height } = self.size();
        if width == 0 || height == 0 {
            return;
        }
        let gpu = &self.shared.gpu;
        let Some(mut config) = mapped.target.get_default_config(&gpu.adapter, width, height) else {
            eprintln!("zyme-shell: the GPU can't draw on this layer surface");
            return;
        };
        let capabilities = mapped.target.get_capabilities(&gpu.adapter);
        // The formats Slint's own wgpu path prefers.
        if let Some(format) = capabilities
            .formats
            .iter()
            .find(|format| matches!(format, wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm))
        {
            config.format = *format;
        }
        // Transparent panels (taskbar headroom, the menu's backdrop) need alpha.
        if let Some(alpha) = [wgpu::CompositeAlphaMode::PreMultiplied, wgpu::CompositeAlphaMode::PostMultiplied]
            .into_iter()
            .find(|mode| capabilities.alpha_modes.contains(mode))
        {
            config.alpha_mode = alpha;
        }
        // Never block on a hidden surface: the compositor stops sending frame
        // callbacks to a wallpaper that windows cover, and FIFO would wait on them.
        if let Some(mode) = [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Immediate]
            .into_iter()
            .find(|mode| capabilities.present_modes.contains(mode))
        {
            config.present_mode = mode;
        }
        mapped.layer.wl_surface().set_buffer_scale(self.scale.get());
        mapped.target.configure(&gpu.device, &config);
        mapped.config = Some(config);
    }

    fn render(&self) {
        if !self.dirty.get() && !self.window.has_active_animations() {
            return;
        }
        let mapped = self.mapped.borrow();
        let Some(mapped) = mapped.as_ref() else { return };
        let Some(config) = &mapped.config else { return };
        match mapped.target.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.dirty.set(false);
                if let Err(err) = self.renderer.render_to_texture(&frame.texture) {
                    eprintln!("zyme-shell: {err}");
                }
                self.shared.gpu.queue.present(frame);
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                mapped.target.configure(&self.shared.gpu.device, config);
            }
            _ => {}
        }
    }
}

impl WindowAdapter for Panel {
    fn window(&self) -> &slint::Window {
        &self.window
    }

    fn set_visible(&self, visible: bool) -> Result<(), PlatformError> {
        if visible { self.map() } else {
            self.unmap();
            Ok(())
        }
    }

    fn size(&self) -> PhysicalSize {
        let (width, height) = self.size.get();
        let scale = self.scale.get().unsigned_abs();
        PhysicalSize::new(width * scale, height * scale)
    }

    fn renderer(&self) -> &dyn Renderer {
        &self.renderer
    }

    fn request_redraw(&self) {
        self.dirty.set(true);
    }
}

/// The Wayland side: sctk's state plus what its handlers gather for later.
struct Wl {
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    shm: Shm,
    loop_handle: LoopHandle<'static, Wl>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<ThemedPointer>,
    keyboard_focus: Option<WlSurface>,
    /// The output the first panel landed on. Later panels (the start menu)
    /// open there too, not wherever focus happens to be. One output for now.
    home: Option<wl_output::WlOutput>,
    pending: Vec<Pending>,
    data_devices: Option<DataDeviceManagerState>,
    /// The seat's data device, made with its pointer.
    data_device: Option<DataDevice>,
    /// The surfaces of panels that take drops.
    drop_surfaces: Vec<WlSurface>,
    /// The surface a taken drag is over now.
    dragging: Option<WlSurface>,
}

impl Wl {
    fn key(&mut self, event: &KeyEvent, make: fn(SharedString) -> WindowEvent) {
        if let (Some(surface), Some(text)) = (&self.keyboard_focus, key_text(event)) {
            self.pending.push(Pending::Input(surface.clone(), make(text)));
        }
    }
}

/// The modifiers the desktop's selection reads.
fn modifier(keysym: Keysym) -> Option<Key> {
    match keysym {
        Keysym::Shift_L => Some(Key::Shift),
        Keysym::Shift_R => Some(Key::ShiftR),
        Keysym::Control_L => Some(Key::Control),
        Keysym::Control_R => Some(Key::ControlR),
        _ => None,
    }
}

/// Slint takes keys as text: printable keys as themselves, the rest as
/// private-use characters (`slint::platform::Key`).
fn key_text(event: &KeyEvent) -> Option<SharedString> {
    let key = match event.keysym {
        Keysym::Escape => Key::Escape,
        Keysym::Return | Keysym::KP_Enter => Key::Return,
        Keysym::BackSpace => Key::Backspace,
        Keysym::Tab => Key::Tab,
        Keysym::ISO_Left_Tab => Key::Backtab,
        Keysym::Delete => Key::Delete,
        Keysym::Up => Key::UpArrow,
        Keysym::Down => Key::DownArrow,
        Keysym::Left => Key::LeftArrow,
        Keysym::Right => Key::RightArrow,
        Keysym::Home => Key::Home,
        Keysym::End => Key::End,
        Keysym::Page_Up => Key::PageUp,
        Keysym::Page_Down => Key::PageDown,
        Keysym::F2 => Key::F2,
        Keysym::Shift_L => Key::Shift,
        Keysym::Shift_R => Key::ShiftR,
        Keysym::Control_L => Key::Control,
        Keysym::Control_R => Key::ControlR,
        Keysym::Alt_L => Key::Alt,
        Keysym::Alt_R | Keysym::ISO_Level3_Shift => Key::AltGr,
        Keysym::Super_L => Key::Meta,
        Keysym::Super_R => Key::MetaR,
        // With Ctrl held, xkb turns a letter into a control character (Ctrl+C
        // is U+0003). Slint wants the letter, with Ctrl in its modifiers, as
        // winit sends it, so the desktop's Ctrl+C, X and V match.
        _ => {
            let text = event.utf8.as_deref().filter(|text| !text.is_empty())?;
            if !text.chars().any(char::is_control) {
                return Some(text.into());
            }
            let letter = event.keysym.key_char().filter(|c| !c.is_control())?;
            return Some(SharedString::from(letter.encode_utf8(&mut [0; 4]) as &str));
        }
    };
    Some(key.into())
}

fn pointer_button(button: u32) -> PointerEventButton {
    // Linux input event codes: BTN_LEFT, BTN_RIGHT, BTN_MIDDLE.
    match button {
        0x110 => PointerEventButton::Left,
        0x111 => PointerEventButton::Right,
        0x112 => PointerEventButton::Middle,
        _ => PointerEventButton::Other,
    }
}

impl CompositorHandler for Wl {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &WlSurface, factor: i32) {
        self.pending.push(Pending::Scale(surface.clone(), factor));
    }

    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: wl_output::Transform) {}

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {}

    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, output: &wl_output::WlOutput) {
        if self.home.is_none() {
            self.home = Some(output.clone());
        }
    }

    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for Wl {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for Wl {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        self.pending.push(Pending::Closed(layer.wl_surface().clone()));
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        let (width, height) = configure.new_size;
        self.pending.push(Pending::Configure(layer.wl_surface().clone(), width, height));
    }
}

impl SeatHandler for Wl {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            let repeat = Box::new(|wl: &mut Wl, _: &wl_keyboard::WlKeyboard, event: KeyEvent| {
                wl.key(&event, |text| WindowEvent::KeyPressRepeated { text });
            });
            match self.seats.get_keyboard_with_repeat(qh, &seat, None, self.loop_handle.clone(), repeat) {
                Ok(keyboard) => self.keyboard = Some(keyboard),
                Err(err) => eprintln!("zyme-shell: no keyboard: {err}"),
            }
        }
        if capability == Capability::Pointer
            && self.data_device.is_none()
            && let Some(manager) = &self.data_devices
        {
            self.data_device = Some(manager.get_data_device(qh, &seat));
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            let cursor_surface = self.compositor.create_surface(qh);
            match self.seats.get_pointer_with_theme(qh, &seat, self.shm.wl_shm(), cursor_surface, ThemeSpec::default())
            {
                Ok(pointer) => self.pointer = Some(pointer),
                Err(err) => eprintln!("zyme-shell: no pointer: {err}"),
            }
        }
    }

    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard
            && let Some(keyboard) = self.keyboard.take()
        {
            keyboard.release();
        }
        if capability == Capability::Pointer
            && let Some(pointer) = self.pointer.take()
        {
            pointer.pointer().release();
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for Wl {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &WlSurface,
        _: u32,
        _: &[u32],
        held: &[Keysym],
    ) {
        self.keyboard_focus = Some(surface.clone());
        self.pending.push(Pending::Input(surface.clone(), WindowEvent::WindowActiveChanged(true)));
        // Ctrl or Shift already down as focus arrives (a Ctrl-click on the
        // desktop): Slint only learns modifiers from their presses.
        for key in held.iter().filter_map(|&keysym| modifier(keysym)) {
            self.pending.push(Pending::Input(surface.clone(), WindowEvent::KeyPressed { text: key.into() }));
        }
    }

    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, surface: &WlSurface, _: u32) {
        self.keyboard_focus = None;
        self.pending.push(Pending::Input(surface.clone(), WindowEvent::WindowActiveChanged(false)));
        // Their releases go elsewhere now, so let go of them here.
        for key in [Key::Control, Key::ControlR, Key::Shift, Key::ShiftR] {
            self.pending.push(Pending::Input(surface.clone(), WindowEvent::KeyReleased { text: key.into() }));
        }
    }

    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.key(&event, |text| WindowEvent::KeyPressed { text });
    }

    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.key(&event, |text| WindowEvent::KeyReleased { text });
    }

    // Slint tracks modifiers from the modifier keys' own presses and releases.
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: Modifiers,
        _: u32,
    ) {
    }
}

impl PointerHandler for Wl {
    fn pointer_frame(&mut self, conn: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for event in events {
            let position = LogicalPosition::new(event.position.0 as f32, event.position.1 as f32);
            let window_event = match event.kind {
                PointerEventKind::Enter { .. } => {
                    if let Some(pointer) = &self.pointer
                        && let Err(err) = pointer.set_cursor(conn, CursorIcon::Default)
                    {
                        eprintln!("zyme-shell: no cursor: {err}");
                    }
                    WindowEvent::PointerMoved { position }
                }
                PointerEventKind::Leave { .. } => WindowEvent::PointerExited,
                PointerEventKind::Motion { .. } => WindowEvent::PointerMoved { position },
                PointerEventKind::Press { button, .. } => {
                    WindowEvent::PointerPressed { position, button: pointer_button(button) }
                }
                PointerEventKind::Release { button, .. } => {
                    WindowEvent::PointerReleased { position, button: pointer_button(button) }
                }
                // Wayland scrolls down with positive values; Slint the other way.
                PointerEventKind::Axis { horizontal, vertical, .. } => WindowEvent::PointerScrolled {
                    position,
                    delta_x: -horizontal.absolute as f32,
                    delta_y: -vertical.absolute as f32,
                },
            };
            self.pending.push(Pending::Input(event.surface.clone(), window_event));
        }
    }
}

impl Wl {
    fn drag_offer(&self) -> Option<DragOffer> {
        self.data_device.as_ref().and_then(|device| device.data().drag_offer())
    }
}

/// Drags from other programs. A panel that takes drops accepts a file list
/// and says it can move or copy, preferring move; the rest accept nothing,
/// so the source shows no-drop there.
impl DataDeviceHandler for Wl {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64, surface: &WlSurface) {
        self.dragging = None;
        let Some(offer) = self.drag_offer() else { return };
        let files = self.drop_surfaces.contains(surface)
            && offer.with_mime_types(|types| types.iter().any(|mime| mime == URI_LIST));
        offer.accept_mime_type(offer.serial, files.then(|| URI_LIST.to_owned()));
        if files {
            offer.set_actions(DndAction::Copy | DndAction::Move, DndAction::Move);
            self.dragging = Some(surface.clone());
            self.pending.push(Pending::Drag(surface.clone(), Drag::Over(LogicalPosition::new(x as f32, y as f32))));
        }
    }

    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        // After a drop the drag is already taken, and the drop reports itself.
        if let Some(surface) = self.dragging.take() {
            self.pending.push(Pending::Drag(surface, Drag::Left));
        }
    }

    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64) {
        if let Some(surface) = &self.dragging {
            self.pending.push(Pending::Drag(surface.clone(), Drag::Over(LogicalPosition::new(x as f32, y as f32))));
        }
    }

    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}

    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        let Some(surface) = self.dragging.take() else { return };
        let Some(offer) = self.drag_offer() else {
            self.pending.push(Pending::Drag(surface, Drag::Left));
            return;
        };
        let at = LogicalPosition::new(offer.x as f32, offer.y as f32);
        // No action settled (the source allows neither): nothing to finish.
        let (Some(how), Ok(pipe)) = (paste_for(offer.selected_action), offer.receive(URI_LIST.to_owned())) else {
            offer.destroy();
            self.pending.push(Pending::Drag(surface, Drag::Left));
            return;
        };
        // The source writes from its own process, so the list is read as it
        // comes, from the event loop, until the source closes the pipe.
        let mut text = Vec::new();
        let reading = surface.clone();
        let inserted = self.loop_handle.insert_source(pipe, move |(), file, wl| {
            let mut chunk = [0u8; 4096];
            let (drag, finish) = match (&**file).read(&mut chunk) {
                Ok(0) => {
                    let paths = uri_list(&String::from_utf8_lossy(&text));
                    (Drag::Dropped { at, paths, how }, true)
                }
                Ok(read) => {
                    text.extend_from_slice(chunk.get(..read).unwrap_or_default());
                    return PostAction::Continue;
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => return PostAction::Continue,
                Err(err) => {
                    eprintln!("zyme-shell: could not read the drop: {err}");
                    (Drag::Left, false)
                }
            };
            // Finishing tells the source the move or copy is ours to do.
            if finish {
                offer.finish();
            }
            offer.destroy();
            wl.pending.push(Pending::Drag(reading.clone(), drag));
            PostAction::Remove
        });
        if let Err(err) = inserted {
            eprintln!("zyme-shell: could not read the drop: {err}");
            self.pending.push(Pending::Drag(surface, Drag::Left));
        }
    }
}

impl DataOfferHandler for Wl {
    fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}

    fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
}

// The shell starts no drags yet (`core/drag-and-drop.md` §5), but
// delegate_data_device wants the source side too.
impl DataSourceHandler for Wl {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}

    fn send_request(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: String, _: WritePipe) {}

    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}

    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}

    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}

    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}

impl ShmHandler for Wl {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Wl {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(Wl);
delegate_output!(Wl);
delegate_shm!(Wl);
delegate_seat!(Wl);
delegate_keyboard!(Wl);
delegate_pointer!(Wl);
delegate_layer!(Wl);
delegate_registry!(Wl);
delegate_data_device!(Wl);

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(keysym: Keysym, utf8: Option<&str>) -> Option<SharedString> {
        key_text(&KeyEvent { time: 0, raw_code: 0, keysym, utf8: utf8.map(str::to_owned) })
    }

    #[test]
    fn uri_lists_become_local_paths() {
        let list = "# from a file manager\r\nfile:///home/a/b%20c.png\r\nfile://localhost/tmp/x\r\n\
                    https://example.com/y.png\r\nfile://elsewhere/tmp/z\r\nfile:/tmp/short\r\n\r\n\
                    file:///tmp/%E2%9C%93%zz\r\nfile:relative\r\n";
        assert_eq!(
            uri_list(list),
            [
                PathBuf::from("/home/a/b c.png"),
                PathBuf::from("/tmp/x"),
                PathBuf::from("/tmp/short"),
                PathBuf::from("/tmp/\u{2713}%zz"),
            ]
        );
        assert_eq!(uri_list(""), Vec::<PathBuf>::new());
    }

    #[test]
    fn drops_move_when_they_can_and_copy_otherwise() {
        assert_eq!(paste_for(DndAction::Move), Some(Paste::Move));
        assert_eq!(paste_for(DndAction::Copy | DndAction::Move), Some(Paste::Move));
        assert_eq!(paste_for(DndAction::Copy), Some(Paste::Copy));
        assert_eq!(paste_for(DndAction::Ask), None);
        assert_eq!(paste_for(DndAction::empty()), None);
    }

    #[test]
    fn ctrl_letters_reach_slint_as_letters() {
        assert_eq!(typed(Keysym::c, Some("c")).as_deref(), Some("c"));
        // xkb's Ctrl+C, Ctrl+V: control characters, sent on as the letter.
        assert_eq!(typed(Keysym::c, Some("\u{3}")).as_deref(), Some("c"));
        assert_eq!(typed(Keysym::v, Some("\u{16}")).as_deref(), Some("v"));
        // A release carries no text, as before.
        assert_eq!(typed(Keysym::c, None), None);
        assert_eq!(typed(Keysym::F2, None).as_deref(), Some(SharedString::from(Key::F2).as_str()));
    }
}
