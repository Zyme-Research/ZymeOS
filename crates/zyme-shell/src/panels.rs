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
//!
//! The desktop's icons can also leave the wallpaper ([`Panels::drag_out`]):
//! once an icon drag passes its threshold, the shell starts a real Wayland
//! drag of the files, so other programs can take them. Back over the
//! wallpaper, the shell hears its own drag and feeds it to Slint as pointer
//! motion, so the in-surface drag carries on as if nothing happened.
//!
//! Every panel but the backdrops goes on one output, the home ([372]): the one Settings ▸
//! Displays chose as primary (`displays.primary`, handed in through
//! [`Panels::set_primary`]) while it's present, else the first present, in
//! the order the compositor announced them ([`home`]). The outputs and their
//! names are the `wl_output`s smithay-client-toolkit tracks (`name` from
//! `wl_output` v4 or `xdg-output`); one that is turned off leaves the
//! layout and is gone from them. A layer surface can't change output, so
//! when the home moves (a new primary, the primary unplugged or back) each
//! shown panel's surface is made again on the new one.
//!
//! Every other output gets a backdrop ([552]): the wallpaper alone, a panel
//! that stays on the one output it was made for ([`Panels::place_on`]).
//! `main` makes and drops them to match [`Panels::elsewhere`] whenever the
//! outputs or the home change.

use std::cell::{Cell, RefCell};
use std::io::Read as _;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use raw_window_handle::{RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle};
use slint::platform::femtovg_renderer::FemtoVGWGPURenderer;
use slint::platform::{EventLoopProxy, Key, Platform, PointerEventButton, Renderer, WindowAdapter, WindowEvent};
use slint::wgpu_30::wgpu;
use slint::{EventLoopError, LogicalPosition, LogicalSize, PhysicalSize, PlatformError, SharedString};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, Region};
use smithay_client_toolkit::data_device_manager::data_device::{DataDevice, DataDeviceHandler};
use smithay_client_toolkit::data_device_manager::data_offer::{DataOfferHandler, DragOffer};
use smithay_client_toolkit::data_device_manager::data_source::{DataSourceHandler, DragSource};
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
    delegate_compositor, delegate_data_device, delegate_keyboard, delegate_layer, delegate_output, delegate_pointer,
    delegate_registry, delegate_seat, delegate_shm, registry_handlers,
};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::wl_data_device::WlDataDevice;
use wayland_client::protocol::wl_data_device_manager::DndAction;
use wayland_client::protocol::wl_data_source::WlDataSource;
use wayland_client::protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface::WlSurface};
use wayland_client::{Connection, Proxy, QueueHandle};
use zyme_filing::ops::Paste;
use zyme_io::{file_uri, uri_list};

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

    /// The wallpaper on an output other than the home: the whole output,
    /// under every window, with nothing on it to type or click at. It still
    /// takes the pointer, so the cursor over it is the shell's.
    pub fn backdrop() -> Self {
        Self { namespace: "zyme-backdrop", keyboard: KeyboardInteractivity::None, ..Self::wallpaper() }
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

/// An output present now, other than the home. One unplugged and plugged in
/// again is another output.
#[derive(Debug, Clone, PartialEq)]
pub struct Output(wl_output::WlOutput);

impl Panels {
    /// Gives a panel its place: before `show()`, or again while it's shown
    /// (a change of look gives the bars new heights, [354]), which the
    /// compositor then answers with a configure of the new size.
    pub fn place(&self, window: &slint::Window, spec: Spec) {
        if let Some(panel) = self.shared.live_panels().into_iter().find(|panel| std::ptr::eq(&panel.window, window)) {
            panel.spec.set(Some(spec));
            panel.replace();
        }
    }

    /// Gives a panel its place on `output` for good: it doesn't follow the
    /// home. Before `show()`.
    pub fn place_on(&self, window: &slint::Window, spec: Spec, output: &Output) {
        if let Some(panel) = self.shared.live_panels().into_iter().find(|panel| std::ptr::eq(&panel.window, window)) {
            *panel.pinned.borrow_mut() = Some(output.0.clone());
            panel.spec.set(Some(spec));
        }
    }

    /// The outputs present that need a backdrop: all but the home
    /// ([`others`]).
    pub fn elsewhere(&self) -> Vec<Output> {
        let wl = self.shared.wl.borrow();
        others(wl.home.as_ref(), &wl.present()).into_iter().map(Output).collect()
    }

    /// `hook` hears that the outputs changed (one came, changed or went),
    /// once the panels are on their home.
    pub fn on_outputs(&self, hook: impl Fn() + 'static) {
        *self.shared.outputs_changed.borrow_mut() = Some(Rc::new(hook));
    }

    /// The output chosen as primary (`displays.primary`), or none. The
    /// panels move to it when it's present, at once; the same name again
    /// does nothing.
    pub fn set_primary(&self, primary: Option<&str>) {
        let mut wl = self.shared.wl.borrow_mut();
        if wl.primary.as_deref() == primary {
            return;
        }
        wl.primary = primary.map(str::to_owned);
        drop(wl);
        self.shared.rehome();
    }

    /// Lets all of a panel's surface take input (`whole`), or again only
    /// the part its place gives it: the taskbar's headroom, which lets
    /// clicks through to the windows under it, takes them while a pin's
    /// menu stands in it ([307]).
    pub fn take_input(&self, window: &slint::Window, whole: bool) {
        if let Some(panel) = self.shared.live_panels().into_iter().find(|panel| std::ptr::eq(&panel.window, window)) {
            panel.take_input(whole);
        }
    }

    /// Lets files be dragged onto a panel from other programs: `hook` hears
    /// where the drag is and what was dropped.
    pub fn take_drops(&self, window: &slint::Window, hook: impl Fn(Drag) + 'static) {
        let Some(panel) = self.shared.live_panels().into_iter().find(|panel| std::ptr::eq(&panel.window, window))
        else {
            return;
        };
        *panel.drops.borrow_mut() = Some(Box::new(hook));
        if let Some(surface) = panel.surface() {
            self.shared.wl.borrow_mut().drop_surfaces.push(surface);
        }
    }

    /// Hands a drag on `window` to the compositor as a real drag of `paths`,
    /// so other programs can take them: copy only when `copy` (Ctrl was held
    /// as the drag began), otherwise move or copy, the receiver's choice. It
    /// needs the left press that began the drag to have been on `window`,
    /// and its button still down. `away` hears whether the drag is off the
    /// window (true) or back over it (false); it hears false once more when
    /// the drag ends. Returns whether the drag started.
    ///
    /// Over `window` again, the drag reaches Slint as pointer motion and a
    /// release, so Slint's own drag goes on and ends as before. Taken
    /// anywhere else, the receiver does the move or copy, and Slint's drag
    /// is called off (the icons go back until the folder's watch sees them
    /// gone). Called off, the same.
    pub fn drag_out(
        &self,
        window: &slint::Window,
        paths: &[PathBuf],
        copy: bool,
        away: impl Fn(bool) + 'static,
    ) -> bool {
        let Some(panel) = self.shared.live_panels().into_iter().find(|panel| std::ptr::eq(&panel.window, window))
        else {
            return false;
        };
        let Some(origin) = panel.surface() else { return false };
        let mut wl = self.shared.wl.borrow_mut();
        let Some(serial) = wl.press.as_ref().filter(|(surface, _)| *surface == origin).map(|&(_, serial)| serial)
        else {
            return false;
        };
        // One drag at a time: a leftover one is let go first.
        wl.end_outgoing(false);
        let (Some(manager), Some(device)) = (&wl.data_devices, &wl.data_device) else { return false };
        let source = manager.create_drag_and_drop_source(&self.shared.qh, [URI_LIST], drag_actions(copy));
        // No drag image yet: over other windows, only the cursor shows.
        source.start_drag(device, &origin, None, serial);
        let uris = paths.iter().map(|path| file_uri(path) + "\r\n").collect();
        wl.outgoing = Some(Outgoing { source, uris, origin, over: None, landed_home: false });
        drop(wl);
        *self.shared.away.borrow_mut() = Some(Box::new(away));
        true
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
/// Hears whether the shell's own drag is off the wallpaper (`Panels::drag_out`).
type AwayHook = Box<dyn Fn(bool)>;

/// The drag the shell started itself, while it lasts.
struct Outgoing {
    /// Dropping it destroys the `wl_data_source` (smithay-client-toolkit
    /// 0.19.2's `DragSource` does that in its `Drop`), so it is kept until
    /// the drag ends and dropped then.
    source: DragSource,
    /// The files, as the `text/uri-list` handed to whoever takes them.
    uris: String,
    /// The wallpaper's surface, where the drag began.
    origin: WlSurface,
    /// Where the drag is over the origin, while it's over it.
    over: Option<LogicalPosition>,
    /// It was let go over the origin: Slint has had its release.
    landed_home: bool,
}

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

/// What the shell's own drag offers. Ctrl held as it began means copy, and
/// only copy: wlroots tells no client about keys during a Wayland drag, so
/// the choice is made at the start (`core/drag-and-drop.md` §2). Otherwise
/// move, or copy for receivers that only copy.
fn drag_actions(copy: bool) -> DndAction {
    if copy { DndAction::Copy } else { DndAction::Move | DndAction::Copy }
}

/// The output the panels go on, by name, from the one chosen as primary
/// and the outputs present in the order the compositor announced them:
/// the primary while it's present, else the first present (what Settings
/// shows as primary then), and none with none present. A primary that
/// comes back is chosen again.
pub fn home<'a>(primary: Option<&str>, present: &[&'a str]) -> Option<&'a str> {
    primary
        .and_then(|primary| present.iter().copied().find(|name| *name == primary))
        .or_else(|| present.first().copied())
}

/// The outputs that get a backdrop ([552]), from the home and the outputs
/// present: every one but the home, which has the wallpaper itself. None
/// while there's no home yet: the wallpaper hasn't landed, and any of them
/// may be the one it lands on.
pub fn others<T: PartialEq + Clone>(home: Option<&T>, present: &[T]) -> Vec<T> {
    let Some(home) = home else { return Vec::new() };
    present.iter().filter(|output| *output != home).cloned().collect()
}

/// Connects to the compositor and makes this the Slint platform. Fails when
/// there is no Wayland session or no layer shell (GNOME, X11), or no GPU.
pub fn install() -> Result<Panels, PlatformError> {
    let connection = Connection::connect_to_env().map_err(|err| format!("no Wayland session: {err}"))?;
    let (globals, mut queue) = registry_queue_init::<Wl>(&connection).map_err(|err| format!("{err}"))?;
    let qh = queue.handle();
    let event_loop = EventLoop::<Wl>::try_new().map_err(|err| format!("{err}"))?;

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
    let mut wl = Wl {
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
        primary: None,
        pending: Vec::new(),
        data_devices,
        data_device: None,
        drop_surfaces: Vec::new(),
        dragging: None,
        press: None,
        outgoing: None,
        modifiers: Modifiers::default(),
        told: Told::default(),
    };
    // One round trip so the outputs' names are known before the first
    // panel maps: the home is worked out below (no panel yet), and the
    // first panel maps there at once, not moved there after.
    queue.roundtrip(&mut wl).map_err(|err| format!("lost the compositor: {err}"))?;
    wl.pending.clear();
    WaylandSource::new(connection.clone(), queue).insert(event_loop.handle()).map_err(|err| format!("{err}"))?;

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
        away: RefCell::new(None),
        outputs_changed: RefCell::new(None),
    });
    shared.rehome();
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
    /// The shell's own drag went off its origin (true) or came back (false).
    Away(bool),
    /// The outputs changed: the panels go on their home again.
    Rehome,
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
    /// Hears whether the shell's own drag is off its origin.
    away: RefCell<Option<AwayHook>>,
    /// Hears that the outputs changed ([`Panels::on_outputs`]).
    outputs_changed: RefCell<Option<Rc<dyn Fn()>>>,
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

    /// Works the home out from the primary and the outputs present, and
    /// makes each shown panel's surface again there if it's elsewhere (or
    /// was closed with its output). With no output named (a compositor
    /// without `wl_output` v4 or `xdg-output`) the panels stay where the
    /// compositor put them.
    fn rehome(&self) {
        let home = {
            let mut wl = self.wl.borrow_mut();
            let present = wl.present();
            // An output that went is no place to make a surface: until
            // another is home, the compositor chooses.
            if wl.home.as_ref().is_some_and(|home| !present.contains(home)) {
                wl.home = None;
            }
            let present: Vec<(wl_output::WlOutput, String)> = present
                .into_iter()
                .filter_map(|output| {
                    let name = wl.outputs.info(&output)?.name?;
                    Some((output, name))
                })
                .collect();
            let names: Vec<&str> = present.iter().map(|(_, name)| name.as_str()).collect();
            let Some(chosen) = home(wl.primary.as_deref(), &names) else { return };
            let home = present.iter().find(|(_, name)| name == chosen).map(|(output, _)| output.clone());
            wl.home.clone_from(&home);
            home
        };
        for panel in self.live_panels() {
            panel.go_home(home.as_ref());
        }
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
                    Pending::Away(away) => {
                        if let Some(hook) = self.away.borrow().as_ref() {
                            hook(away);
                        }
                    }
                    Pending::Rehome => {
                        self.rehome();
                        let hook = self.outputs_changed.borrow().clone();
                        if let Some(hook) = hook {
                            hook();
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
        let renderer = FemtoVGWGPURenderer::new(gpu.instance.clone(), gpu.device.clone(), gpu.queue.clone())?;
        let panel = Rc::new_cyclic(|weak: &Weak<Panel>| Panel {
            window: slint::Window::new(weak.clone()),
            renderer,
            shared: Rc::clone(&self.shared),
            spec: Cell::new(None),
            pinned: RefCell::new(None),
            shown: Cell::new(false),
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
            // A panel still waiting for a frame (its draw failed, or a redraw was
            // asked for while drawing) tries again a frame from now, like an animation.
            let busy = panels.iter().any(|panel| panel.window.has_active_animations() || panel.wants_frame());
            let timeout = sleep_for(slint::platform::duration_until_next_timer_update(), busy);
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

/// One frame at 60 Hz: how soon the loop looks again while something moves.
const FRAME: Duration = Duration::from_millis(16);

/// How long the event loop may sleep: until Slint's next timer is due (the
/// clock, the desktop's folder poll), and no longer than a frame while it is
/// `busy` animating or redrawing. With neither, until the compositor speaks.
fn sleep_for(next_timer: Option<Duration>, busy: bool) -> Option<Duration> {
    let frame = busy.then_some(FRAME);
    match (next_timer, frame) {
        (Some(timer), Some(frame)) => Some(timer.min(frame)),
        (timer, frame) => timer.or(frame),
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
    /// The output it was made on: the home then, or the compositor's
    /// choice with none.
    output: Option<wl_output::WlOutput>,
}

/// One Slint window on one layer surface.
struct Panel {
    window: slint::Window,
    renderer: FemtoVGWGPURenderer,
    shared: Rc<Shared>,
    spec: Cell<Option<Spec>>,
    /// The one output it stays on (a backdrop); none for the rest, which
    /// go on the home.
    pinned: RefCell<Option<wl_output::WlOutput>>,
    /// Slint has it shown. It stays shown while its surface is made again
    /// on another output, or waits for one after its output went.
    shown: Cell<bool>,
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
        let output = self.pinned.borrow().clone().or_else(|| wl.home.clone());
        let surface = wl.compositor.create_surface(&shared.qh);
        let layer =
            wl.layer_shell.create_layer_surface(&shared.qh, surface, spec.layer, Some(spec.namespace), output.as_ref());
        // A new surface starts at scale 1 as smithay-client-toolkit sees
        // it; the output it enters says otherwise if it should.
        self.scale.set(1);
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
        let window =
            NonNull::new(layer.wl_surface().id().as_ptr().cast()).ok_or("the Wayland surface has no pointer")?;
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
        *self.mapped.borrow_mut() = Some(Mapped { target, config: None, layer, output });
        Ok(())
    }

    /// Makes a shown panel's surface again on `home` when it's on another
    /// output or has none (its output went); a hidden one maps there when
    /// shown. A backdrop's home is its own output: it never moves, and once
    /// that has gone it waits to be dropped.
    fn go_home(&self, home: Option<&wl_output::WlOutput>) {
        if !self.shown.get() {
            return;
        }
        let pinned = self.pinned.borrow().clone();
        if pinned.as_ref().is_some_and(|output| !self.shared.wl.borrow().present().contains(output)) {
            self.unmap();
            return;
        }
        let home = pinned.as_ref().or(home);
        if self.mapped.borrow().as_ref().is_some_and(|mapped| mapped.output.as_ref() == home) {
            return;
        }
        self.unmap();
        if let Err(err) = self.map() {
            eprintln!("zyme-shell: could not move a panel to its display: {err}");
        }
    }

    /// Moves a shown panel to its place's height, exclusive zone and input
    /// part; a panel not yet shown takes them as it maps.
    fn replace(&self) {
        let Some(spec) = self.spec.get() else { return };
        let mapped = self.mapped.borrow();
        let Some(mapped) = mapped.as_ref() else { return };
        mapped.layer.set_size(0, spec.height);
        mapped.layer.set_exclusive_zone(spec.exclusive_zone);
        // Kept until the commit, as `map` keeps it.
        let region = match spec.input_height {
            Some(input) => match Region::new(&self.shared.wl.borrow().compositor) {
                Ok(region) => {
                    let top = spec.height.saturating_sub(input);
                    region.add(0, top.try_into().unwrap_or(0), 1 << 16, input.try_into().unwrap_or(0));
                    mapped.layer.set_input_region(Some(region.wl_region()));
                    Some(region)
                }
                Err(err) => {
                    eprintln!("zyme-shell: could not move a panel's input to its new height: {err}");
                    None
                }
            },
            None => None,
        };
        mapped.layer.commit();
        drop(region);
    }

    /// Lets the whole surface take input (`whole`), or again only the part
    /// its place gives it. For a panel that is shown and whose place holds
    /// input to a part; any other is left alone.
    fn take_input(&self, whole: bool) {
        let Some((spec, input)) = self.spec.get().and_then(|spec| Some((spec, spec.input_height?))) else { return };
        let mapped = self.mapped.borrow();
        let Some(mapped) = mapped.as_ref() else { return };
        // Kept until the commit, as `map` keeps it.
        let region = if whole {
            mapped.layer.set_input_region(None);
            None
        } else {
            let region = match Region::new(&self.shared.wl.borrow().compositor) {
                Ok(region) => region,
                Err(err) => {
                    eprintln!("zyme-shell: could not give the taskbar's headroom back: {err}");
                    return;
                }
            };
            let top = spec.height.saturating_sub(input);
            region.add(0, top.try_into().unwrap_or(0), 1 << 16, input.try_into().unwrap_or(0));
            mapped.layer.set_input_region(Some(region.wl_region()));
            Some(region)
        };
        mapped.layer.commit();
        drop(region);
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

    /// A scale heard before the surface's first configure is only kept: the
    /// size is still the last surface's, and drawing at it would give the
    /// compositor a frame it hasn't asked for, which ends the connection.
    fn set_scale(&self, scale: i32) {
        let configured = self.mapped.borrow().as_ref().is_some_and(|mapped| mapped.config.is_some());
        if self.scale.replace(scale) != scale && configured {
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
        // Transparent panels (taskbar headroom, the menu's backdrop, the bars
        // made see-through in Settings, [243]) need alpha.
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

    /// Whether the panel is shown and still has a frame to draw.
    fn wants_frame(&self) -> bool {
        self.dirty.get() && self.mapped.borrow().as_ref().is_some_and(|mapped| mapped.config.is_some())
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
        self.shown.set(visible);
        if visible {
            self.map()
        } else {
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
    /// The output every panel but the backdrops goes on ([`home`]): the primary while it's
    /// present, else the first. With no output named, the one the first
    /// panel landed on, so the start menu opens there too, not wherever
    /// focus happens to be.
    home: Option<wl_output::WlOutput>,
    /// The output chosen as primary in Settings, by name.
    primary: Option<String>,
    pending: Vec<Pending>,
    data_devices: Option<DataDeviceManagerState>,
    /// The seat's data device, made with its pointer.
    data_device: Option<DataDevice>,
    /// The surfaces of panels that take drops.
    drop_surfaces: Vec<WlSurface>,
    /// The surface a taken drag is over now.
    dragging: Option<WlSurface>,
    /// The last left press, on which surface and with what serial: a drag
    /// the shell starts needs it.
    press: Option<(WlSurface, u32)>,
    /// The drag the shell started, while it lasts.
    outgoing: Option<Outgoing>,
    /// The keyboard's modifiers as the compositor last said.
    modifiers: Modifiers,
    /// Which of them Slint has been told are down.
    told: Told,
}

/// The modifiers Slint has been told are down. Slint learns them only from
/// key presses and releases, so this is what keeps it in step.
#[derive(Default)]
struct Told {
    ctrl: bool,
    shift: bool,
}

impl Wl {
    /// The outputs present, in the order the compositor announced them,
    /// once it has described each.
    fn present(&self) -> Vec<wl_output::WlOutput> {
        self.outputs.outputs().filter(|output| self.outputs.info(output).is_some()).collect()
    }

    fn key(&mut self, event: &KeyEvent, make: fn(SharedString) -> WindowEvent) {
        if let (Some(surface), Some(text)) = (&self.keyboard_focus, key_text(event)) {
            let window_event = make(text);
            let down = !matches!(window_event, WindowEvent::KeyReleased { .. });
            match event.keysym {
                Keysym::Control_L | Keysym::Control_R => self.told.ctrl = down,
                Keysym::Shift_L | Keysym::Shift_R => self.told.shift = down,
                _ => {}
            }
            self.pending.push(Pending::Input(surface.clone(), window_event));
        }
    }

    /// Tells Slint about any Ctrl or Shift that changed without its key
    /// reaching the shell: released during a drag (wlroots shows no keys to
    /// anyone then), or one of a pair let go while the other stays down.
    fn sync_modifiers(&mut self) {
        let Some(surface) = self.keyboard_focus.clone() else { return };
        let (ctrl, shift) = (self.modifiers.ctrl, self.modifiers.shift);
        let mut send = |keys: [Key; 2], down: bool| {
            let events: Vec<WindowEvent> = if down {
                vec![WindowEvent::KeyPressed { text: keys[0].into() }]
            } else {
                keys.into_iter().map(|key| WindowEvent::KeyReleased { text: key.into() }).collect()
            };
            for event in events {
                self.pending.push(Pending::Input(surface.clone(), event));
            }
        };
        if ctrl != self.told.ctrl {
            send([Key::Control, Key::ControlR], ctrl);
        }
        if shift != self.told.shift {
            send([Key::Shift, Key::ShiftR], shift);
        }
        self.told = Told { ctrl, shift };
    }

    /// The shell's own drag is over. Unless it was let go over the origin,
    /// where Slint had its release, Slint's drag is called off and the icons
    /// go back; whoever took it did the move or copy. `cancel` false lets
    /// Slint's drag go on undisturbed (the compositor never started ours).
    fn end_outgoing(&mut self, cancel: bool) {
        let Some(outgoing) = self.outgoing.take() else { return };
        if cancel && !outgoing.landed_home {
            self.pending.push(Pending::Input(outgoing.origin.clone(), WindowEvent::PointerExited));
        }
        self.pending.push(Pending::Away(false));
        // Destroys the wl_data_source.
        drop(outgoing.source);
        self.sync_modifiers();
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

/// Linux's input event code for the left button.
const BTN_LEFT: u32 = 0x110;

fn pointer_button(button: u32) -> PointerEventButton {
    // Linux input event codes: BTN_LEFT, BTN_RIGHT, BTN_MIDDLE.
    match button {
        BTN_LEFT => PointerEventButton::Left,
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

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.pending.push(Pending::Rehome);
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.pending.push(Pending::Rehome);
    }

    /// The panels on it are closed by the compositor too; they go home again.
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.pending.push(Pending::Rehome);
    }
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

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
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
        self.told = Told::default();
        for key in held.iter().filter_map(|&keysym| modifier(keysym)) {
            match key {
                Key::Control | Key::ControlR => self.told.ctrl = true,
                _ => self.told.shift = true,
            }
            self.pending.push(Pending::Input(surface.clone(), WindowEvent::KeyPressed { text: key.into() }));
        }
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &WlSurface,
        _: u32,
    ) {
        self.keyboard_focus = None;
        self.pending.push(Pending::Input(surface.clone(), WindowEvent::WindowActiveChanged(false)));
        // Their releases go elsewhere now, so let go of them here.
        for key in [Key::Control, Key::ControlR, Key::Shift, Key::ShiftR] {
            self.pending.push(Pending::Input(surface.clone(), WindowEvent::KeyReleased { text: key.into() }));
        }
        self.told = Told::default();
    }

    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(&event, |text| WindowEvent::KeyPressed { text });
    }

    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(&event, |text| WindowEvent::KeyReleased { text });
    }

    // Slint tracks modifiers from the modifier keys' own presses and
    // releases; this catches the changes whose keys never reached the shell.
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        modifiers: Modifiers,
        _: u32,
    ) {
        self.modifiers = modifiers;
        self.sync_modifiers();
    }
}

impl PointerHandler for Wl {
    fn pointer_frame(
        &mut self,
        conn: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            match event.kind {
                PointerEventKind::Press { serial, button: BTN_LEFT, .. } => {
                    // A press while the shell's drag lingers (its taker never
                    // finished): that drag is long over for the user.
                    self.end_outgoing(true);
                    self.press = Some((event.surface.clone(), serial));
                }
                // During a real drag the compositor keeps the button to
                // itself, so a release here means ours never started: Slint's
                // drag simply goes on to its own release.
                PointerEventKind::Release { .. } => self.end_outgoing(false),
                _ => {}
            }
            let position = LogicalPosition::new(event.position.0 as f32, event.position.1 as f32);
            let window_event = match event.kind {
                PointerEventKind::Enter { .. } => {
                    if let Some(pointer) = &self.pointer
                        && let Err(err) = pointer.set_cursor(conn, CursorIcon::Default)
                    {
                        eprintln!("zyme-shell: no cursor: {err}");
                    }
                    // The pointer comes back as the shell's drag ends, before
                    // the taker says it's done; Slint's drag waits for that.
                    if self.outgoing.is_some() {
                        continue;
                    }
                    WindowEvent::PointerMoved { position }
                }
                // The compositor takes the pointer as the shell's drag
                // starts. Slint must not hear it go: that would call its
                // drag off, which carries on over the wallpaper.
                PointerEventKind::Leave { .. } if self.outgoing.is_some() => continue,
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
///
/// The shell's own drag comes through here too, and never reaches the
/// drop hooks: over its origin it is Slint's pointer, and every other panel
/// (the bars) refuses it, so a drop there calls it off.
impl DataDeviceHandler for Wl {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64, surface: &WlSurface) {
        self.dragging = None;
        let Some(offer) = self.drag_offer() else { return };
        if let Some(outgoing) = &mut self.outgoing {
            let home = outgoing.origin == *surface;
            offer.accept_mime_type(offer.serial, home.then(|| URI_LIST.to_owned()));
            if home {
                offer.set_actions(DndAction::Copy | DndAction::Move, DndAction::Move);
                let at = LogicalPosition::new(x as f32, y as f32);
                outgoing.over = Some(at);
                self.pending.push(Pending::Away(false));
                self.pending.push(Pending::Input(surface.clone(), WindowEvent::PointerMoved { position: at }));
            }
            return;
        }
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
        if let Some(outgoing) = &mut self.outgoing {
            // Off the wallpaper the lifted icons hide; after a drop there
            // they're already down.
            if outgoing.over.take().is_some() && !outgoing.landed_home {
                self.pending.push(Pending::Away(true));
            }
            return;
        }
        // After a drop the drag is already taken, and the drop reports itself.
        if let Some(surface) = self.dragging.take() {
            self.pending.push(Pending::Drag(surface, Drag::Left));
        }
    }

    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64) {
        if let Some(outgoing) = &mut self.outgoing {
            if outgoing.over.is_some() {
                let at = LogicalPosition::new(x as f32, y as f32);
                outgoing.over = Some(at);
                self.pending.push(Pending::Input(outgoing.origin.clone(), WindowEvent::PointerMoved { position: at }));
            }
            return;
        }
        if let Some(surface) = &self.dragging {
            self.pending.push(Pending::Drag(surface.clone(), Drag::Over(LogicalPosition::new(x as f32, y as f32))));
        }
    }

    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}

    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        // The shell's own drag let go over the wallpaper: Slint gets the
        // release it's waiting for and does today's in-surface drop. The
        // list isn't read; finishing just tells the compositor it's done.
        if let Some(outgoing) = &mut self.outgoing {
            if let Some(at) = outgoing.over {
                outgoing.landed_home = true;
                self.pending.push(Pending::Input(
                    outgoing.origin.clone(),
                    WindowEvent::PointerReleased { position: at, button: PointerEventButton::Left },
                ));
                if let Some(offer) = self.drag_offer() {
                    offer.finish();
                    offer.destroy();
                }
            }
            return;
        }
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

impl Wl {
    /// Whether `source` is the shell's drag now running.
    fn is_outgoing(&self, source: &WlDataSource) -> bool {
        self.outgoing.as_ref().is_some_and(|outgoing| outgoing.source.inner() == source)
    }
}

/// The shell's own drag, as its source. On a finished move the shell does
/// nothing: the taker moved the files, and the desktop folder's watch sees
/// them gone within a second.
impl DataSourceHandler for Wl {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}

    fn send_request(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        source: &WlDataSource,
        mime: String,
        mut pipe: WritePipe,
    ) {
        use std::io::Write as _;
        if mime != URI_LIST || !self.is_outgoing(source) {
            return;
        }
        if let Some(outgoing) = &self.outgoing
            // A few paths fit the pipe's buffer, so this doesn't wait on the
            // taker in practice.
            && let Err(err) = pipe.write_all(outgoing.uris.as_bytes())
        {
            eprintln!("zyme-shell: could not hand over the dragged files: {err}");
        }
    }

    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if self.is_outgoing(source) {
            self.end_outgoing(true);
        }
    }

    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}

    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if self.is_outgoing(source) {
            self.end_outgoing(true);
        }
    }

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
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt as _;
    use std::path::Path;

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
    fn dragged_files_become_uris_that_read_back_as_the_same_paths() {
        assert_eq!(file_uri(Path::new("/home/user/Desktop/a.txt")), "file:///home/user/Desktop/a.txt");
        assert_eq!(file_uri(Path::new("/tmp/f two.txt")), "file:///tmp/f%20two.txt");
        assert_eq!(file_uri(Path::new("/tmp/100%#?\u{2713}")), "file:///tmp/100%25%23%3F%E2%9C%93");
        let odd = PathBuf::from(OsString::from_vec(b"/tmp/\xffraw\r\nname".to_vec()));
        let list: String = [Path::new("/tmp/f two.txt"), Path::new("/tmp/100%#?"), odd.as_path()]
            .iter()
            .map(|path| file_uri(path) + "\r\n")
            .collect();
        assert_eq!(uri_list(&list), [PathBuf::from("/tmp/f two.txt"), PathBuf::from("/tmp/100%#?"), odd]);
    }

    #[test]
    fn ctrl_as_the_drag_begins_offers_copy_only() {
        assert_eq!(drag_actions(true), DndAction::Copy);
        assert_eq!(drag_actions(false), DndAction::Move | DndAction::Copy);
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
    fn the_loop_wakes_for_the_next_timer() {
        let second = Duration::from_secs(1);
        assert_eq!(sleep_for(Some(second), false), Some(second));
        assert_eq!(sleep_for(Some(Duration::ZERO), false), Some(Duration::ZERO));
    }

    #[test]
    fn the_loop_wakes_within_a_frame_while_busy() {
        assert_eq!(sleep_for(Some(Duration::from_secs(1)), true), Some(FRAME));
        assert_eq!(sleep_for(None, true), Some(FRAME));
        // A timer due sooner than the next frame still fires on time.
        let soon = Duration::from_millis(3);
        assert_eq!(sleep_for(Some(soon), true), Some(soon));
    }

    #[test]
    fn with_nothing_to_do_the_loop_waits_for_the_compositor() {
        assert_eq!(sleep_for(None, false), None);
    }

    #[test]
    fn the_panels_go_on_the_primary_while_it_is_present() {
        assert_eq!(home(Some("HDMI-A-1"), &["eDP-1", "HDMI-A-1"]), Some("HDMI-A-1"));
        assert_eq!(home(Some("eDP-1"), &["eDP-1", "HDMI-A-1"]), Some("eDP-1"));
    }

    #[test]
    fn with_no_primary_or_it_gone_the_panels_go_on_the_first_present() {
        assert_eq!(home(None, &["eDP-1", "HDMI-A-1"]), Some("eDP-1"), "none chosen");
        assert_eq!(home(Some("HDMI-A-1"), &["eDP-1"]), Some("eDP-1"), "the primary unplugged or off");
        assert_eq!(home(Some("DP-2"), &["HDMI-A-1", "eDP-1"]), Some("HDMI-A-1"), "the compositor's order");
        assert_eq!(home(Some("eDP-1"), &[]), None, "no output at all");
        assert_eq!(home(None, &[]), None);
    }

    #[test]
    fn a_primary_that_comes_back_is_home_again() {
        let primary = Some("HDMI-A-1");
        let seen: Vec<Option<&str>> = [&["eDP-1", "HDMI-A-1"][..], &["eDP-1"], &["eDP-1", "HDMI-A-1"]]
            .into_iter()
            .map(|present| home(primary, present))
            .collect();
        assert_eq!(seen, [Some("HDMI-A-1"), Some("eDP-1"), Some("HDMI-A-1")]);
    }

    #[test]
    fn every_output_but_the_home_gets_a_backdrop() {
        assert_eq!(others(Some(&"DP-1"), &["DP-1", "DP-2", "HDMI-A-1"]), ["DP-2", "HDMI-A-1"]);
        assert_eq!(others(Some(&"DP-1"), &["DP-1"]), [""; 0], "one display: the wallpaper alone");
        assert_eq!(others(Some(&"DP-1"), &[]), [""; 0], "none left");
        assert_eq!(others(None, &["DP-1", "DP-2"]), [""; 0], "the wallpaper hasn't landed yet");
    }

    #[test]
    fn the_backdrops_follow_the_home_as_outputs_come_and_go() {
        let backdrops =
            |primary: Option<&str>, present: &[&'static str]| others(home(primary, present).as_ref(), present);
        let both = ["eDP-1", "HDMI-A-1"];
        assert_eq!(backdrops(None, &both), ["HDMI-A-1"]);
        assert_eq!(backdrops(Some("HDMI-A-1"), &both), ["eDP-1"], "a new primary: they change places");
        assert_eq!(backdrops(Some("HDMI-A-1"), &["eDP-1"]), [""; 0], "the primary unplugged: the other is home");
        assert_eq!(backdrops(Some("HDMI-A-1"), &["eDP-1", "HDMI-A-1"]), ["eDP-1"], "and back");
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
