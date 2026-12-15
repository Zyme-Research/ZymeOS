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
//!
//! Exhibitions ([534]): Save exhibition… opens the description sheet
//! (`sheet`) and writes the shown space's hanging to the output folder on a
//! thread; Open exhibition… asks Files for a `.gal` and unpacks it on a
//! thread; a `.gal` on the command line opens as the window does. A visit
//! replaces the stage with a read-only one: your own room is written first
//! and, when the visit is left, read again in the space you were in, you
//! standing where you stood, as a change of Quality does. Quality changes
//! during a visit rebuild the visit.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use gallery_core::{Exhibition, Input, PictureSource, Space, StateStore};
use gallery_render::Renderer;
use glam::Vec3;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, CursorIcon, ResizeDirection, Window, WindowId};

use crate::assets;
use crate::exhibition::{self, Visit};
use crate::frame::{self, Button, Edge, Frame, Hit};
use crate::gpu::Gpu;
use crate::menu::{self, Action, Menu, Over};
use crate::overlay::{Hud, Overlay};
use crate::palette::Follower;
use crate::perf::PerfHud;
use crate::quality::{self, Bundle, Chooser};
use crate::session::{self, Session};
use crate::sheet::{self, Sheet};
use crate::store::FileStateStore;
use crate::upscale::{self, Upscale};
use crate::zyme;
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
    /// `--space`: the space to open in rather than the one last saved.
    pub space: Option<Space>,
    /// A `.gal` to visit as the window opens ([534]).
    pub exhibition: Option<PathBuf>,
    /// Where visits are unpacked (`exhibition::visits`).
    pub visits: PathBuf,
    /// The io.json the room's input comes from, `None` for `--folder`:
    /// while that input is missing the room isn't written and a notice
    /// says so, and when it's back the room is read again ([543]).
    pub zyme: Option<zyme_io::Config>,
}

/// The room as drawn at one Quality level ([309]): everything a new level
/// makes again.
struct Stage {
    session: Session,
    renderer: Renderer,
    /// The render scale's pass; `None` at full size.
    upscale: Option<Upscale>,
}

impl Stage {
    /// `session` drawn by a renderer made for `bundle`.
    fn new(gpu: &Gpu, session: Session, bundle: Bundle) -> Result<Stage, String> {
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

    /// A visit to `visit`'s exhibition, drawn for `bundle` ([534]).
    fn visit(gpu: &Gpu, visit: &Visit, bundle: Bundle) -> Result<Stage, String> {
        let source = visit.source(bundle.full_edge);
        Stage::new(gpu, Session::visit(&visit.exhibition, source), bundle)
    }
}

/// Where you were in your own room when a visit began, to come back to.
struct Home {
    space: Space,
    eye: Vec3,
    yaw: f32,
    pitch: f32,
}

/// How long a notice stays up.
const NOTICE: Duration = Duration::from_secs(5);

impl Room {
    /// The room read from where it's kept, with a renderer for `bundle`,
    /// in `space` (else `--space`, else the space last saved).
    fn stage(&self, gpu: &Gpu, bundle: Bundle, space: Option<Space>) -> Result<Stage, String> {
        let source = (self.source)(bundle.full_edge);
        let space = space.or(self.space);
        let session = match &self.state {
            Some(state) => {
                let file: Box<dyn StateStore> = Box::new(FileStateStore::new(state.clone()));
                let store: Box<dyn StateStore> = match &self.zyme {
                    Some(config) => Box::new(zyme::HeldStore::new(file, config.clone())),
                    None => file,
                };
                Session::arrange(source, store, session::time_seed(), space)
            }
            None => Session::view_only(source, space.unwrap_or_default()),
        };
        Stage::new(gpu, session, bundle)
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
    /// Closing the open menu takes the pointer back ([529], [536]); a
    /// choice that leaves the pointer free (a sheet, Files' picker) clears it.
    recapture: bool,
    /// The Save exhibition sheet, while open, and the folder it saves to
    /// ([534]).
    sheet: Option<(Sheet, PathBuf)>,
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
    /// The exhibition being visited, and where you were at home ([534]).
    visit: Option<Visit>,
    home: Option<Home>,
    /// An exhibition being chosen and unpacked, and one being written,
    /// each on a thread of its own.
    opening: Option<Receiver<Result<Option<Visit>, String>>>,
    saving: Option<Receiver<Result<PathBuf, String>>>,
    /// What just happened, said for a few seconds.
    notice: Option<(String, Instant)>,
    /// The room's input folder while it's missing, and when io.json was
    /// last looked at for it ([543]).
    input_missing: Option<PathBuf>,
    input_looked: Instant,
}

impl Running {
    fn bundle(&self) -> Bundle {
        quality::bundle(self.level).with_samples(self.msaa)
    }

    fn notify(&mut self, text: String) {
        eprintln!("[gallery] {text}");
        self.notice = Some((text, Instant::now()));
    }

    /// The stage for `bundle`: the visit's while visiting, else your own
    /// room in `space`.
    fn stage_for(&self, bundle: Bundle, space: Option<Space>) -> Result<Stage, String> {
        match &self.visit {
            Some(visit) => Stage::visit(&self.gpu, visit, bundle),
            None => self.room.stage(&self.gpu, bundle, space),
        }
    }

    /// The room's input, looked at every [`zyme::FOLLOW_EVERY`]: while
    /// it's missing a notice says so, and when it's back your room is read
    /// again from where it's kept, every picture where it hung ([543]).
    fn follow_input(&mut self, now: Instant) {
        let Some(config) = &self.room.zyme else {
            return;
        };
        if now.duration_since(self.input_looked) < zyme::FOLLOW_EVERY {
            return;
        }
        self.input_looked = now;
        let missing = zyme::input_missing(config);
        let back = self.input_missing.is_some() && missing.is_none();
        self.input_missing = missing;
        if back && self.visit.is_none() {
            self.reload_room();
        }
    }

    /// Your room read again from where it's kept, you standing where you
    /// stood. Not written first: the room shown is the empty one of a
    /// missing input, and writing it would prune the hanging.
    fn reload_room(&mut self) {
        let gallery = &self.stage.session.gallery;
        let (eye, yaw, pitch) = (
            gallery.scene().camera.position,
            gallery.player().yaw,
            gallery.player().pitch,
        );
        let space = Some(gallery.space());
        match self.room.stage(&self.gpu, self.bundle(), space) {
            Ok(mut stage) => {
                stage.session.gallery.place_player(eye, yaw, pitch);
                self.stage = stage;
            }
            Err(err) => self.notify(format!("couldn't read the room again: {err}")),
        }
    }

    /// What the HUD says: what just happened, or else, at home, that the
    /// input is missing.
    fn notice_text(&self) -> Option<String> {
        if let Some((text, _)) = &self.notice {
            return Some(text.clone());
        }
        let folder = self
            .input_missing
            .as_ref()
            .filter(|_| self.visit.is_none())?;
        Some(zyme_io::missing_notice(&zyme::shown(folder)))
    }

    /// Visit `visit` ([534]): from home, your room is written and where
    /// you stand remembered; from another visit, that one is left behind.
    fn enter(&mut self, visit: Visit) {
        let stage = match Stage::visit(&self.gpu, &visit, self.bundle()) {
            Ok(stage) => stage,
            Err(err) => {
                self.notify(format!("couldn't open the exhibition: {err}"));
                return;
            }
        };
        if self.visit.is_none() {
            self.stage.session.close(&mut self.stage.renderer);
            let gallery = &self.stage.session.gallery;
            self.home = Some(Home {
                space: gallery.space(),
                eye: gallery.scene().camera.position,
                yaw: gallery.player().yaw,
                pitch: gallery.player().pitch,
            });
        }
        let name = visit.name();
        self.stage = stage;
        // The visit before, if any, goes with its folder.
        self.visit = Some(visit);
        self.notify(format!("Visiting {name} (Esc ▸ Leave exhibition)"));
    }

    /// Back home from a visit: your room read again in the space you were
    /// in, you standing where you stood; the visit's folder goes.
    fn leave(&mut self) {
        let Some(home) = self.home.take() else {
            return;
        };
        match self.room.stage(&self.gpu, self.bundle(), Some(home.space)) {
            Ok(mut stage) => {
                stage
                    .session
                    .gallery
                    .place_player(home.eye, home.yaw, home.pitch);
                self.stage = stage;
                self.visit = None;
                self.notice = None;
            }
            Err(err) => {
                self.home = Some(home);
                self.notify(format!("couldn't go back to your room: {err}"));
            }
        }
    }

    /// Open exhibition…: Files is asked for a `.gal`, which is unpacked,
    /// on a thread; `frame` takes the visit up when it's ready.
    fn choose_exhibition(&mut self) {
        if self.opening.is_some() {
            return;
        }
        let (send, receive) = mpsc::channel();
        let visits = self.room.visits.clone();
        let start = crate::zyme::output_folder();
        std::thread::spawn(move || {
            let opened = match exhibition::pick(&start) {
                Ok(Some(file)) => Visit::open(&file, &visits).map(Some).map_err(|err| {
                    let name = file.file_name().unwrap_or_default().to_string_lossy();
                    format!("couldn't open {name}: {err}")
                }),
                Ok(None) => Ok(None),
                Err(err) => Err(format!("couldn't ask Files for an exhibition: {err}")),
            };
            let _ = send.send(opened);
        });
        self.opening = Some(receive);
    }

    /// Save exhibition… confirmed: the shown space's hanging, with
    /// `description`, written to `folder` on a thread.
    fn save_exhibition(&mut self, description: &str, folder: PathBuf) {
        let gallery = &self.stage.session.gallery;
        let exhibition = Exhibition::of(gallery, description);
        if exhibition.pictures.is_empty() {
            let space = gallery.space().name().to_lowercase();
            self.notify(format!("nothing is hung in the {space} to save"));
            return;
        }
        let Some(source) = self.stage.session.source().cloned() else {
            return;
        };
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(exhibition::save(&exhibition, source.as_ref(), &folder));
        });
        self.saving = Some(receive);
        self.notify("saving the exhibition…".to_owned());
    }

    /// The threads' answers, and the notice's time running out.
    fn follow_exhibitions(&mut self, now: Instant) {
        if let Some(receive) = &self.opening {
            match receive.try_recv() {
                Ok(opened) => {
                    self.opening = None;
                    match opened {
                        Ok(Some(visit)) => self.enter(visit),
                        Ok(None) => {}
                        Err(err) => self.notify(err),
                    }
                }
                Err(TryRecvError::Disconnected) => self.opening = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(receive) = &self.saving {
            match receive.try_recv() {
                Ok(saved) => {
                    self.saving = None;
                    match saved {
                        Ok(file) => self.notify(format!("saved {}", crate::zyme::shown(&file))),
                        Err(err) => self.notify(format!("couldn't save the exhibition: {err}")),
                    }
                }
                Err(TryRecvError::Disconnected) => self.saving = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if self
            .notice
            .as_ref()
            .is_some_and(|(_, at)| now.duration_since(*at) > NOTICE)
        {
            self.notice = None;
        }
    }

    /// A key pressed while the Save exhibition sheet is open: it has the
    /// keyboard.
    fn sheet_key(&mut self, key: PhysicalKey, text: Option<&str>) {
        let Some((sheet, _)) = self.chrome.sheet.as_mut() else {
            return;
        };
        match key {
            PhysicalKey::Code(KeyCode::Escape) => self.chrome.sheet = None,
            PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) => self.sheet_done(true),
            PhysicalKey::Code(KeyCode::Backspace) => sheet.backspace(),
            _ => {
                if let Some(text) = text {
                    sheet.type_text(text);
                }
            }
        }
    }

    /// The sheet closes, saving if `save`.
    fn sheet_done(&mut self, save: bool) {
        if let Some((sheet, folder)) = self.chrome.sheet.take()
            && save
        {
            self.save_exhibition(&sheet.text, folder);
        }
    }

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
            self.chrome.recapture = false;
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
        } else if let Some(visit) = &self.visit {
            format!("visiting {}", visit.name())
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
        if let Some((sheet, _)) = self.chrome.sheet.as_mut() {
            let layout = sheet.layout(scale, w, h);
            sheet.hover = Sheet::over(&layout, x, y);
            self.set_cursor(None);
            return;
        }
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
            if self.chrome.sheet.is_none() {
                self.capture(true);
            }
            return false;
        };
        if let Some((sheet, _)) = &self.chrome.sheet {
            // The sheet has the pointer until it's saved or cancelled.
            let (w, h) = self.size();
            let layout = sheet.layout(self.scale(), w, h);
            match Sheet::over(&layout, x, y) {
                Some(sheet::Button::Save) => self.sheet_done(true),
                Some(sheet::Button::Cancel) => self.sheet_done(false),
                None => {}
            }
            return false;
        }
        if let Some(mut menu) = self.chrome.menu.take() {
            let (w, h) = self.size();
            let layout = menu.layout(self.overlay.fonts(), self.scale(), w, h);
            let over = menu.over(&layout, x, y);
            if over == Over::Outside {
                self.menu_closed();
                return false;
            }
            return match menu.press(over) {
                Some(action) => {
                    // A choice closes it; from Escape's menu, it takes the
                    // pointer back too.
                    let close = self.act(action);
                    if !close {
                        self.menu_closed();
                    }
                    close
                }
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

    /// Opens Gallery's one menu at the crosshair; closing it takes the
    /// pointer back. During a visit the exhibition's description heads it
    /// ([534]).
    fn open_menu(&mut self) {
        let (w, h) = self.size();
        let items = menu::items(
            self.perf.visible(),
            self.chooser.choice(),
            self.stage.session.gallery.space(),
            self.visit.is_some(),
        );
        let note = self
            .visit
            .as_ref()
            .map(|visit| visit.exhibition.description.as_str());
        self.chrome.menu = Some(Menu::open((w / 2.0, h / 2.0), items).with_note(note));
        self.chrome.recapture = true;
        self.chrome.hover = None;
        self.set_cursor(None);
    }

    /// Where Gallery stands for its one menu ([536]).
    fn menu_state(&self) -> menu::State {
        if self.chrome.menu.is_some() {
            menu::State::Open
        } else if self.controls.captured {
            menu::State::Looking
        } else {
            menu::State::Free
        }
    }

    /// Escape or a right press, through `menu::State::after` ([529],
    /// [536]): Escape toggles the one menu (open, it closes and the pointer
    /// is taken back; otherwise the pointer is let go and the menu opens at
    /// the crosshair); a right press leaves everything as it was.
    fn menu_input(&mut self, input: menu::Input) {
        let (before, after) = (self.menu_state(), self.menu_state().after(input));
        if after == before {
            return;
        }
        match after {
            menu::State::Open => {
                if self.controls.captured {
                    self.capture(false);
                    if self.controls.captured {
                        return;
                    }
                }
                self.open_menu();
            }
            menu::State::Looking | menu::State::Free => {
                self.chrome.menu = None;
                self.menu_closed();
            }
        }
    }

    /// The menu has just closed (it's already taken): the pointer is taken
    /// back, unless the choice left it free.
    fn menu_closed(&mut self) {
        if std::mem::take(&mut self.chrome.recapture) && !self.controls.captured {
            self.capture(true);
        }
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
            Action::Space(space) => {
                // A visit keeps the space it was saved in.
                if self.visit.is_none() {
                    let stage = &mut self.stage;
                    stage.session.switch_space(space, &mut stage.renderer);
                }
            }
            Action::SaveExhibition => {
                // The sheet has the keyboard and the pointer stays free.
                self.chrome.recapture = false;
                if self.visit.is_none() {
                    self.controls = Controls::default();
                    let folder = crate::zyme::output_folder();
                    let sheet = Sheet::new(crate::zyme::shown(&folder));
                    self.chrome.sheet = Some((sheet, folder));
                }
            }
            Action::OpenExhibition => {
                // Files' window comes up: the pointer stays free.
                self.chrome.recapture = false;
                self.choose_exhibition();
            }
            Action::LeaveExhibition => self.leave(),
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
        let space = Some(self.stage.session.gallery.space());
        match self.stage_for(bundle, space) {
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
        self.follow_exhibitions(now);
        self.follow_input(now);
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
            sheet: self.chrome.sheet.as_ref().map(|(sheet, _)| sheet.clone()),
            notice: self.notice_text(),
            visiting: self.visit.is_some(),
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
        let stage = match room.stage(&gpu, quality::bundle(level).with_samples(self.msaa), None) {
            Ok(stage) => stage,
            Err(err) => {
                eprintln!("[gallery] {err}");
                event_loop.exit();
                return;
            }
        };
        let overlay = Overlay::new(&gpu.device, gpu.format());
        window.request_redraw();
        let input_missing = room.zyme.as_ref().and_then(zyme::input_missing);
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
            visit: None,
            home: None,
            opening: None,
            saving: None,
            notice: None,
            input_missing,
            input_looked: Instant::now(),
        });
        // A `.gal` on the command line: visited at once, your own room
        // behind it to come back to ([534]).
        if let Some(run) = self.running.as_mut()
            && let Some(file) = run.room.exhibition.take()
        {
            match Visit::open(&file, &run.room.visits) {
                Ok(visit) => run.enter(visit),
                Err(err) => {
                    let name = file.file_name().unwrap_or_default().to_string_lossy();
                    run.notify(format!("couldn't open {name}: {err}"));
                }
            }
        }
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
                if down && run.chrome.sheet.is_some() {
                    // The Save exhibition sheet has the keyboard ([534]).
                    run.sheet_key(event.physical_key, event.text.as_deref());
                    return;
                }
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyW) => run.controls.forward = down,
                    PhysicalKey::Code(KeyCode::KeyS) => run.controls.back = down,
                    PhysicalKey::Code(KeyCode::KeyA) => run.controls.left = down,
                    PhysicalKey::Code(KeyCode::KeyD) => run.controls.right = down,
                    PhysicalKey::Code(KeyCode::Space) => run.controls.jump = down,
                    PhysicalKey::Code(KeyCode::Escape) if down && !event.repeat => {
                        run.menu_input(menu::Input::Escape)
                    }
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
                    // A right-click opens nothing, anywhere ([536]): Gallery
                    // has one menu, and Escape opens it.
                    (ElementState::Pressed, MouseButton::Right) => {
                        run.menu_input(menu::Input::RightPress);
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
