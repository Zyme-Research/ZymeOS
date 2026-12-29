//! ZymeOS desktop shell: desktop, top bar, taskbar and start menu.
//!
//! The UI lives in `ui/*.slint`; this file feeds it data and handles what it
//! asks for. It draws in one of two shapes:
//!
//! - one ordinary window (the default): the contained world's shape, and the
//!   quickest way to iterate on any host;
//! - `--panels` (Linux): one layer-shell surface per piece, which is how the
//!   Zyme session runs on its compositor (`panels.rs`).

mod apps;
mod arrange;
#[cfg(target_os = "linux")]
mod backlight;
#[cfg(target_os = "linux")]
mod battery;
mod desktop;
mod frost;
mod glass;
mod keys_sheet;
#[cfg(target_os = "linux")]
mod panels;
mod pins;
mod power;
#[cfg(target_os = "linux")]
mod toplevels;
#[cfg(test)]
mod ui_tests;
mod wallpaper;
#[cfg(target_os = "linux")]
mod workspaces;

use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::path::Path;
use std::pin::Pin;
use std::process::Child;
use std::rc::{Rc, Weak};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use slint::{
    ComponentHandle, Image, Model, ModelRc, PlatformError, Rgba8Pixel, SharedPixelBuffer, SharedString, Timer,
    TimerMode, VecModel,
};

use futures_core::Stream;

use apps::AppInfo;
use desktop::{Icons, Open};
use pins::{Bar, Press};
use power::{Power, Step};
use toplevels::{Window, WindowList};
use workspaces::Workspaces;
use zyme_filing::clipboard::Clipboard;
use zyme_filing::ops::Paste;
use zyme_thumbs::Thumbnailer;

slint::include_modules!();

/// How often the wallpaper looks at `settings.json` (one `stat`) and the
/// screen's size: as often as `zyme-session --follow` does.
const WALLPAPER_EVERY: Duration = Duration::from_millis(500);

/// The shell's own app_id, so the taskbar can leave its window out.
const SHELL_ID: &str = "zyme-shell";
/// What a folder on the desktop opens in, and the launcher, on `~/Zyme`.
const FILES_APP: &str = "zyme-files";
/// What the Keys sheet's Change keys… opens, and on which page ([393]).
const SETTINGS_APP: &str = "zyme-settings";
const KEYS_PAGE: [&str; 2] = ["--page", "keys"];

/// Without a compositor to ask, the shell tracks the processes it starts.
#[cfg(not(target_os = "linux"))]
mod toplevels {
    /// One window: here, one of the shell's children ([391]).
    #[derive(Debug, Clone, PartialEq)]
    pub struct Window {
        /// The child's process id.
        pub id: u64,
        pub app_id: String,
        /// Always "": the shell knows no title for a child.
        pub title: String,
        pub activated: bool,
    }

    pub struct WindowList;

    impl WindowList {
        pub fn activate(&self, _id: u64) {}
        pub fn close_all(&self, _except: &str) {}
        pub fn open(&self, _except: &str) -> usize {
            0
        }
    }

    pub fn watch(_on_change: impl Fn(Vec<Window>) + Send + 'static) -> Option<WindowList> {
        None
    }
}

/// Workspaces are the Linux session's compositor's (`workspaces.rs`); the
/// contained world has none.
#[cfg(not(target_os = "linux"))]
mod workspaces {
    pub struct Shown {
        pub current: usize,
        pub occupied: [bool; 5],
        pub windows: Vec<super::Window>,
    }

    pub struct Workspaces;

    impl Workspaces {
        pub fn switch(&self, _index: usize) {}
        pub fn activate(&self, _id: u64) {}
    }

    pub fn watch(_on_change: impl Fn(Shown) + Send + 'static) -> Option<Workspaces> {
        None
    }
}

/// An app as the start menu lists it, or as a taskbar cell; `pinned` is
/// whether it's pinned to the taskbar (there, whether the cell is the pin).
/// The look Settings keeps ([354]), as the shell's `Theme` names it.
fn shell_look(look: zyme_settings::theme::Look) -> ThemeLook {
    match look {
        zyme_settings::theme::Look::Original => ThemeLook::Original,
        zyme_settings::theme::Look::TightBevel => ThemeLook::TightBevel,
        zyme_settings::theme::Look::Custom => ThemeLook::Custom,
    }
}

/// A Custom theme's name, the ground it was made with (if recorded) and
/// the ground its pictures are tinted for.
type CustomWanted = (String, Option<[u8; 3]>, [u8; 3]);

/// One element's Custom theme picture ([479]) as the shell's `CustomTheme` holds
/// it: an empty image where the theme has none, so the element is drawn as
/// Original draws it ([490]), and the ink and wash its text takes ([482]).
fn custom_slice(pictures: Option<&zyme_app::custom_theme::Pictures>, element: &str) -> CustomThemeSlice {
    let picture = pictures.and_then(|pictures| pictures.get(element));
    let [top, right, bottom, left] =
        picture.map_or([0; 4], |picture| picture.insets.map(|inset| i32::try_from(inset).unwrap_or(i32::MAX)));
    CustomThemeSlice {
        image: picture.map(|picture| picture.image.clone()).unwrap_or_default(),
        top,
        right,
        bottom,
        left,
        light: picture.is_some_and(|picture| picture.light),
        wash: picture.is_some_and(|picture| picture.wash),
    }
}

/// Gives one surface's `CustomTheme` every picture the theme has.
fn show_custom_theme(custom_theme: &CustomTheme<'_>, pictures: Option<&zyme_app::custom_theme::Pictures>) {
    let slice = |element| custom_slice(pictures, element);
    custom_theme.set_title_bar(slice("title-bar"));
    custom_theme.set_frame(slice("frame"));
    custom_theme.set_button(slice("button"));
    custom_theme.set_button_pressed(slice("button-pressed"));
    custom_theme.set_menu(slice("menu"));
    custom_theme.set_panel(slice("panel"));
    custom_theme.set_taskbar(slice("taskbar"));
    custom_theme.set_start_key(slice("start-key"));
    custom_theme.set_task_cell(slice("task-cell"));
    custom_theme.set_top_bar(slice("top-bar"));
    custom_theme.set_app_ground(slice("app-ground"));
    custom_theme.set_side_left(slice("side-left"));
    custom_theme.set_side_right(slice("side-right"));
}

fn entry(app: &AppInfo, pinned: bool) -> AppEntry {
    AppEntry {
        id: app.id.as_str().into(),
        name: app.name.as_str().into(),
        glyph: app.glyph.as_str().into(),
        icon: app.icon.as_str().into(),
        docs: app.docs.as_deref().unwrap_or_default().into(),
        pinned,
        on_desktop: false,
    }
}

/// A window from an app without a Zyme entry still gets a cell. Its glyph
/// comes from the app_id's last segment: `org.gnome.Nautilus` reads `Na`.
fn foreign_entry(app_id: &str) -> AppEntry {
    let word = app_id.rsplit('.').next().unwrap_or(app_id);
    let mut letters = word.chars().filter(char::is_ascii_alphanumeric);
    let glyph: String = letters
        .next()
        .map(|c| c.to_ascii_uppercase())
        .into_iter()
        .chain(letters.next().map(|c| c.to_ascii_lowercase()))
        .collect();
    AppEntry {
        id: app_id.into(),
        name: word.into(),
        glyph: glyph.into(),
        icon: SharedString::new(),
        docs: SharedString::new(),
        pinned: false,
        on_desktop: false,
    }
}

/// The windows as they cross from a listener's thread to the UI's.
fn crossing(windows: &[Window]) -> ModelRc<OpenWindow> {
    let windows: Vec<OpenWindow> = windows
        .iter()
        .map(|window| OpenWindow {
            id: window.app_id.as_str().into(),
            window: window.id.to_string().into(),
            title: window.title.as_str().into(),
            focused: window.activated,
        })
        .collect();
    ModelRc::new(VecModel::from(windows))
}

/// The start menu's list: the apps whose name holds `query`, each saying
/// whether it's pinned to the taskbar and whether it's on the desktop
/// (`desktop`, the `desktop` area's `.desktop` ids, [511]).
fn matching(apps: &[AppInfo], query: &str, bar: &Bar, desktop: &[String]) -> Vec<AppEntry> {
    let query = query.to_lowercase();
    apps.iter()
        .filter(|app| app.name.to_lowercase().contains(&query))
        .map(|app| AppEntry { on_desktop: desktop.contains(&app.desktop), ..entry(app, bar.pinned(app)) })
        .collect()
}

/// The taskbar clock, in local time. A zone set in Settings ▸ Date & Time
/// shows at the next tick with no restart: chrono's `Local` checks
/// `/etc/localtime`'s mtime (the symlink's, which timedated replaces) at
/// most once a second and reads the zone again when it moved, as it does
/// `TZ` (the session sets none).
fn clock_text() -> SharedString {
    chrono::Local::now().format("%a %-d %b %H:%M").to_string().into()
}

/// Where the shell draws. Each component holds its own copy of the
/// `ShellState` global; `each` reaches all of them.
enum Surfaces {
    Window(Desktop),
    #[cfg(target_os = "linux")]
    Panels {
        placer: panels::Panels,
        wallpaper: WallpaperPanel,
        /// The wallpaper on every other display ([552]).
        backdrops: RefCell<Vec<Backdrop>>,
        bar: BarPanel,
        taskbar: TaskbarPanel,
        menu: MenuPanel,
    },
}

/// The wallpaper on one display other than the main one ([552]), for as long
/// as that display is present and isn't the main one.
#[cfg(target_os = "linux")]
struct Backdrop {
    /// Never used twice ([`wallpaper::Elsewhere::id`]).
    id: u64,
    output: panels::Output,
    panel: BackdropPanel,
}

#[cfg(target_os = "linux")]
impl Drop for Backdrop {
    /// A shown Slint window keeps itself alive, so it's hidden first; its
    /// surface goes with it.
    fn drop(&mut self) {
        if let Err(err) = self.panel.hide() {
            eprintln!("zyme-shell: could not take the wallpaper off a display: {err}");
        }
    }
}

impl Surfaces {
    fn window() -> Result<Self, PlatformError> {
        let desktop = Desktop::new()?;
        // Names the shell's window to the compositor (Wayland app_id, X11 class).
        slint::set_xdg_app_id(SHELL_ID)?;
        Ok(Self::Window(desktop))
    }

    #[cfg(target_os = "linux")]
    fn panels() -> Result<Self, PlatformError> {
        use panels::Spec;

        let placer = panels::install()?;
        let wallpaper = WallpaperPanel::new()?;
        let bar = BarPanel::new()?;
        let taskbar = TaskbarPanel::new()?;
        let menu = MenuPanel::new()?;
        // Heights come from the components, so the theme stays the one
        // source; the look ([354]) first, as the bars' heights are its.
        let look = shell_look(wallpaper::stored_look());
        for theme in [wallpaper.global::<Theme>(), bar.global(), taskbar.global(), menu.global()] {
            theme.set_look(look);
        }
        placer.place(wallpaper.window(), Spec::wallpaper());
        placer.place(menu.window(), Spec::menu());
        // Power off and Restart are the session's alone (`power.rs`).
        menu.global::<ShellState>().set_power_shown(true);
        let surfaces = Self::Panels { placer, wallpaper, backdrops: RefCell::default(), bar, taskbar, menu };
        surfaces.place_bars();
        Ok(surfaces)
    }

    /// Gives the bars' layer surfaces the heights their components have in
    /// the look now: at the start, and again when the look changes ([354]),
    /// so the windows keep clear of the bars as they stand.
    fn place_bars(&self) {
        #[cfg(target_os = "linux")]
        if let Self::Panels { placer, bar, taskbar, .. } = self {
            use panels::Spec;
            let px = |length: f32| length.round() as u32;
            placer.place(bar.window(), Spec::top_bar(px(bar.get_surface_height())));
            placer.place(taskbar.window(), Spec::taskbar(px(taskbar.get_surface_height()), px(taskbar.get_reserved())));
        }
    }

    /// Puts the panels, the wallpaper and its icons with the bars, on the
    /// output chosen as primary while it's present, else on the first
    /// present ([372]). The window shape is one window wherever it is.
    fn set_primary(&self, primary: Option<&str>) {
        match self {
            Self::Window(_) => {}
            #[cfg(target_os = "linux")]
            Self::Panels { placer, .. } => placer.set_primary(primary),
        }
    }

    /// Gives each display but the main one a wallpaper of its own, and drops
    /// those of displays that went or became the main one ([552]). A new one
    /// starts as the colour, until its picture is fitted.
    fn match_displays(&self) {
        #[cfg(target_os = "linux")]
        if let Self::Panels { placer, wallpaper, backdrops, .. } = self {
            let outputs = placer.elsewhere();
            let mut backdrops = backdrops.borrow_mut();
            backdrops.retain(|backdrop| outputs.contains(&backdrop.output));
            for output in outputs {
                if backdrops.iter().any(|backdrop| backdrop.output == output) {
                    continue;
                }
                let panel = match BackdropPanel::new() {
                    Ok(panel) => panel,
                    Err(err) => {
                        eprintln!("zyme-shell: no wallpaper on a display: {err}");
                        continue;
                    }
                };
                panel.set_colour(wallpaper.global::<ShellState>().get_wallpaper_colour());
                placer.place_on(panel.window(), panels::Spec::backdrop(), &output);
                // Kept either way: it's tried again when the outputs change.
                if let Err(err) = panel.show() {
                    eprintln!("zyme-shell: no wallpaper on a display: {err}");
                }
                backdrops.push(Backdrop { id: next_backdrop(), output, panel });
            }
        }
    }

    /// The displays other than the main one, as their wallpapers have them.
    fn elsewhere(&self) -> Vec<wallpaper::Elsewhere> {
        match self {
            Self::Window(_) => Vec::new(),
            #[cfg(target_os = "linux")]
            Self::Panels { backdrops, .. } => {
                let measure = |backdrop: &Backdrop| {
                    let size = backdrop.panel.window().size();
                    wallpaper::Elsewhere { id: backdrop.id, size: (size.width, size.height) }
                };
                backdrops.borrow().iter().map(measure).collect()
            }
        }
    }

    /// Draws the background on the displays other than the main one: `on`
    /// gives the picture and the colour for a size, or none to leave it.
    fn show_elsewhere(&self, on: impl Fn((u32, u32)) -> Option<(Image, slint::Color)>) {
        match self {
            Self::Window(_) => {}
            #[cfg(target_os = "linux")]
            Self::Panels { backdrops, .. } => {
                for Backdrop { panel, .. } in backdrops.borrow().iter() {
                    let size = panel.window().size();
                    if let Some((picture, colour)) = on((size.width, size.height)) {
                        panel.set_picture(picture);
                        panel.set_colour(colour);
                    }
                }
            }
        }
    }

    /// `hook` hears that a display came, changed or went.
    #[cfg(target_os = "linux")]
    fn on_displays(&self, hook: impl Fn() + 'static) {
        if let Self::Panels { placer, .. } = self {
            placer.on_outputs(hook);
        }
    }

    /// The wallpaper takes files dragged from other programs; `hook` hears
    /// them. The window shape takes none: winit gives no drops on Wayland.
    #[cfg(target_os = "linux")]
    fn take_drops(&self, hook: impl Fn(panels::Drag) + 'static) {
        if let Self::Panels { placer, wallpaper, .. } = self {
            placer.take_drops(wallpaper.window(), hook);
        }
    }

    /// An icon drag left the shell's hands: the wallpaper's drag becomes a
    /// real one, carrying `paths` to other programs. `away` hears whether
    /// it's off the wallpaper. The window shape keeps its drags inside, as
    /// does a drag the compositor can't take over (it then simply stays on
    /// the wallpaper).
    #[cfg(target_os = "linux")]
    fn drag_out(&self, paths: &[std::path::PathBuf], copy: bool, away: impl Fn(bool) + 'static) {
        if let Self::Panels { placer, wallpaper, .. } = self
            && !placer.drag_out(wallpaper.window(), paths, copy, away)
        {
            eprintln!("zyme-shell: the drag stays on the desktop (no press to start it from)");
        }
    }

    /// The icons' grid as the wallpaper lays it out, for placing drags.
    #[cfg(target_os = "linux")]
    fn tiles(&self) -> Option<desktop::Tiles> {
        match self {
            Self::Window(_) => None,
            Self::Panels { wallpaper, .. } => Some(desktop::Tiles {
                left: wallpaper.get_grid_left(),
                top: wallpaper.get_grid_top(),
                pitch: wallpaper.get_grid_pitch(),
                tile: wallpaper.get_grid_tile(),
            }),
        }
    }

    /// A pin's menu on the session's taskbar is taller than the bar ([307]):
    /// while it's open the surface's headroom takes input too, and gives it
    /// back to the windows under it after. The window shape has no surface
    /// of the taskbar's own.
    fn taskbar_menu(&self, open: bool) {
        match self {
            Self::Window(_) => {}
            #[cfg(target_os = "linux")]
            Self::Panels { placer, taskbar, .. } => placer.take_input(taskbar.window(), open),
        }
    }

    /// Every component's own copy of the `Theme` global, as [`each`] does
    /// the state.
    ///
    /// [`each`]: Surfaces::each
    fn each_theme(&self, apply: impl Fn(Theme<'_>)) {
        match self {
            Self::Window(desktop) => apply(desktop.global()),
            #[cfg(target_os = "linux")]
            Self::Panels { wallpaper, bar, taskbar, menu, .. } => {
                apply(wallpaper.global());
                apply(bar.global());
                apply(taskbar.global());
                apply(menu.global());
            }
        }
    }

    fn each_custom_theme(&self, apply: impl Fn(CustomTheme<'_>)) {
        match self {
            Self::Window(desktop) => apply(desktop.global()),
            #[cfg(target_os = "linux")]
            Self::Panels { wallpaper, bar, taskbar, menu, .. } => {
                apply(wallpaper.global());
                apply(bar.global());
                apply(taskbar.global());
                apply(menu.global());
            }
        }
    }

    fn each(&self, apply: impl Fn(ShellState<'_>)) {
        match self {
            Self::Window(desktop) => apply(desktop.global()),
            #[cfg(target_os = "linux")]
            Self::Panels { wallpaper, bar, taskbar, menu, .. } => {
                apply(wallpaper.global());
                apply(bar.global());
                apply(taskbar.global());
                apply(menu.global());
            }
        }
    }

    /// The wallpaper's size in physical pixels: the screen's in the panels,
    /// the window's otherwise.
    fn screen_size(&self) -> (u32, u32) {
        let size = match self {
            Self::Window(desktop) => desktop.window().size(),
            #[cfg(target_os = "linux")]
            Self::Panels { wallpaper, .. } => wallpaper.window().size(),
        };
        (size.width, size.height)
    }

    /// The bars' heights and the frost's radius in physical pixels ([304]):
    /// the theme's metrics at the wallpaper's scale factor, the same in
    /// both shapes (the panels' bars span the screen's top and foot as the
    /// window's span its own).
    fn strips(&self) -> frost::Strips {
        let (metrics, scale) = match self {
            Self::Window(desktop) => (desktop.global::<Metrics>(), desktop.window().scale_factor()),
            #[cfg(target_os = "linux")]
            Self::Panels { wallpaper, .. } => (wallpaper.global::<Metrics>(), wallpaper.window().scale_factor()),
        };
        frost::Strips::at(metrics.get_bar(), metrics.get_taskbar(), scale)
    }

    /// A handle other threads can use to reach the shell's state.
    fn hop(&self) -> Hop {
        match self {
            Self::Window(desktop) => Hop::Window(desktop.as_weak()),
            #[cfg(target_os = "linux")]
            Self::Panels { taskbar, .. } => Hop::Panel(taskbar.as_weak()),
        }
    }

    /// The panels' start menu is its own surface, shown only while it or
    /// the Keys sheet is open ([393]).
    fn show_overlay(&self, open: bool) -> Result<(), PlatformError> {
        match self {
            Self::Window(_) => Ok(()),
            #[cfg(target_os = "linux")]
            Self::Panels { menu, .. } => {
                if open {
                    menu.show()
                } else {
                    menu.hide()
                }
            }
        }
    }

    fn run(&self) -> Result<(), PlatformError> {
        match self {
            Self::Window(desktop) => desktop.run(),
            #[cfg(target_os = "linux")]
            Self::Panels { wallpaper, bar, taskbar, .. } => {
                wallpaper.show()?;
                bar.show()?;
                taskbar.show()?;
                slint::run_event_loop()
            }
        }
    }
}

/// Sends work to the UI thread, where it gets that thread's `ShellState`.
#[derive(Clone)]
enum Hop {
    Window(slint::Weak<Desktop>),
    #[cfg(target_os = "linux")]
    Panel(slint::Weak<TaskbarPanel>),
}

impl Hop {
    fn post(&self, work: impl FnOnce(ShellState<'_>) + Send + 'static) {
        // Fails only once the event loop has ended.
        let posted = match self {
            Self::Window(weak) => weak.upgrade_in_event_loop(move |desktop| work(desktop.global())),
            #[cfg(target_os = "linux")]
            Self::Panel(weak) => weak.upgrade_in_event_loop(move |taskbar| work(taskbar.global())),
        };
        posted.ok();
    }
}

/// The shell's state on the UI thread. The Slint side only asks; this decides.
struct Shell {
    surfaces: Surfaces,
    registry: Arc<Vec<AppInfo>>,
    /// The taskbar's cells, and what they're made from: the pins as stored
    /// and the windows as last heard ([307]).
    cells: Rc<VecModel<TaskItem>>,
    bar: RefCell<Bar>,
    results: Rc<VecModel<AppEntry>>,
    /// What's typed in the start menu, for listing again when a pin changes.
    query: RefCell<String>,
    /// The apps pinned to the desktop as last read ([511]), `.desktop` ids;
    /// none before the first read.
    desktop_pins: RefCell<Option<Vec<String>>>,
    /// Every process the shell started that hasn't been reaped yet.
    children: RefCell<Vec<(SharedString, Child)>>,
    /// The compositor's window list; without it the taskbar follows `children`.
    windows: Option<WindowList>,
    /// The compositor's workspaces (Wayfire's); with them the taskbar shows
    /// the current workspace's windows and focuses through them.
    workspaces: Option<Workspaces>,
    /// With no compositor to ask: the process of `children` the rule is
    /// under.
    focused: Cell<Option<u32>>,
    /// The icons on the wallpaper.
    desktop: RefCell<Icons>,
    /// Settings ▸ Background, followed; the newest request's generation;
    /// and where pictures go to be decoded and fitted.
    wallpaper: RefCell<wallpaper::Follower>,
    wallpaper_wanted: Cell<u64>,
    /// The theme's ground the windows were last given ([219]).
    ground: Cell<Option<[u8; 3]>>,
    /// The look the surfaces were last given ([354]).
    look: Cell<Option<zyme_settings::theme::Look>>,
    /// The Custom theme and ground the surfaces' pictures were last
    /// tinted for ([479]); none while the look isn't a custom theme.
    custom_theme: RefCell<Option<Option<CustomWanted>>>,
    /// The bars' opacity in percent they were last given ([243]).
    bars: Cell<Option<u8>>,
    wallpaper_worker: mpsc::Sender<wallpaper::Request>,
    /// Power off or Restart, confirmed: running while the windows close.
    ending: Timer,
    /// The session's overlay (the start menu's surface) is shown.
    overlay: Cell<bool>,
    /// The binds the open Keys sheet shows ([393]); none while it's closed.
    keys_shown: RefCell<Option<zyme_settings::keys::Keys>>,
}

impl Shell {
    fn set_start_open(&self, open: bool) {
        self.set_overlay(open, false);
    }

    /// The Keys sheet ([393]) opened, with the binds as `settings.json`
    /// holds them now (read afresh), or closed. Never with the start menu.
    fn set_keys_open(&self, open: bool) {
        if open {
            self.follow_wallpaper();
        }
        self.set_overlay(false, open);
    }

    /// The start menu, the Keys sheet or neither: each closes the other,
    /// and the session's overlay surface they share is shown while one is
    /// open.
    fn set_overlay(&self, start: bool, keys: bool) {
        if keys {
            self.show_keys();
        } else {
            self.keys_shown.replace(None);
        }
        self.surfaces.each(|state| {
            state.set_start_open(start);
            state.set_keys_open(keys);
        });
        let open = start || keys;
        if self.overlay.replace(open) && open {
            return;
        }
        if let Err(err) = self.surfaces.show_overlay(open) {
            eprintln!("zyme-shell: could not show the start menu or the Keys sheet: {err}");
        }
    }

    /// The Keys sheet's rows, from the binds as last read, given to every
    /// surface when they differ from what it shows.
    fn show_keys(&self) {
        let keys = self.wallpaper.borrow().keys();
        if self.keys_shown.borrow().as_ref() == Some(&keys) {
            return;
        }
        let [left, right] = keys_sheet::COLUMNS.map(|groups| keys_sheet::model(&keys, groups));
        self.surfaces.each(|state| {
            state.set_keys_left(left.clone());
            state.set_keys_right(right.clone());
        });
        self.keys_shown.replace(Some(keys));
    }

    /// Change keys…: the sheet closes and Settings opens at Windows & keys.
    fn change_keys(&self) {
        self.set_keys_open(false);
        self.start(&SharedString::from(SETTINGS_APP), &KEYS_PAGE);
    }

    /// Sleep, at once, or Power off or Restart, confirmed in the start menu:
    /// for those two every window is asked to close, and once none is left
    /// logind is asked (`power.rs`). Sleep closes nothing and arms no wait.
    fn power(self: &Rc<Self>, id: &str) {
        self.set_start_open(false);
        let Some(power) = Power::from_id(id) else { return };
        if !power.ends_session() {
            power.run();
            return;
        }
        if self.ending.running() {
            return;
        }
        if let Some(windows) = &self.windows {
            windows.close_all(SHELL_ID);
        }
        let since = Instant::now();
        let shell = Rc::downgrade(self);
        self.ending.start(TimerMode::Repeated, power::EVERY, move || {
            with(&shell, |shell| shell.wait_to_end(power, since));
        });
    }

    fn wait_to_end(&self, power: Power, since: Instant) {
        let open = self.windows.as_ref().map_or(0, |windows| windows.open(SHELL_ID));
        match power::step(open, since.elapsed()) {
            Step::Wait => {}
            Step::Act => {
                self.ending.stop();
                power.run();
            }
            Step::GiveUp => {
                self.ending.stop();
                eprintln!("zyme-shell: {open} window(s) stayed open, so no {}", power.verb());
            }
        }
    }

    fn launch(&self, id: &SharedString) {
        self.start::<&str>(id, &[]);
    }

    /// A double-click on the desktop. The launcher opens Files on `~/Zyme`, the Trash opens Files on the trash, a folder opens in
    /// Files, a file in its default app (`zyme_filing::opener`, as Files
    /// opens it).
    fn open_icon(&self, index: usize) {
        let opening = self.desktop.borrow().opening(index);
        if let Some(opening) = opening {
            self.open(opening);
        }
    }

    /// Open (Enter, or the icon menu): each selected icon, as a double-click.
    fn open_selected(&self) {
        let openings = self.desktop.borrow().openings();
        for opening in openings {
            self.open(opening);
        }
    }

    fn open(&self, opening: Open) {
        match opening {
            // Files makes `~/Zyme` when it isn't there, as the session does.
            Open::Launcher => match zyme_io::home() {
                Some(zyme) => self.start(&SharedString::from(FILES_APP), &[zyme.as_os_str()]),
                None => self.launch(&SharedString::from(FILES_APP)),
            },
            // The trash isn't a folder anything else can open: only Files.
            Open::Trash => self.start(&SharedString::from(FILES_APP), &["--trash"]),
            // A pinned app ([511]) opens as its taskbar pin does: started,
            // or its oldest window raised.
            Open::App(id) => self.press_pin(&SharedString::from(id)),
            Open::Folder(dir) if self.registry.iter().any(|app| app.id == FILES_APP) => {
                self.start(&SharedString::from(FILES_APP), &[dir.as_os_str()]);
            }
            Open::Folder(path) | Open::File(path) => open_path(&path),
        }
    }

    /// Hands the desktop's selection and editing state to every surface, for
    /// the icon menu and the desktop's keys. Called after anything that can
    /// change them.
    fn sync_desktop(&self) {
        let summary = self.desktop.borrow().summary();
        let selected = i32::try_from(summary.selected).unwrap_or(i32::MAX);
        // Read from the shared clipboard each time (it's one small file), so
        // a cut or copy in a zyme-files window enables Paste here.
        let can_paste = self.desktop.borrow().can_paste();
        let trash_full = self.desktop.borrow().trash_full();
        let docs = SharedString::from(self.desktop_docs());
        self.surfaces.each(|state| {
            state.set_desktop_selected(selected);
            state.set_desktop_launcher_selected(summary.launcher);
            state.set_desktop_trash_selected(summary.trash);
            state.set_desktop_apps_selected(i32::try_from(summary.apps).unwrap_or(i32::MAX));
            state.set_desktop_trash_full(trash_full);
            state.set_desktop_renaming(summary.renaming);
            state.set_desktop_can_paste(can_paste);
            state.set_desktop_docs(docs.clone());
        });
    }

    /// "Show documentation" in the icon menu ([266]): the one selected
    /// icon's entry, when it's one of Zyme's kinds of file with a page, or
    /// a pinned app with one, as the start menu offers it ([511]); ""
    /// otherwise.
    fn desktop_docs(&self) -> String {
        if let Some(app) = self.desktop.borrow().selected_app() {
            return app.docs.clone().unwrap_or_default();
        }
        let roles = || zyme_io::Config::open().and_then(|config| config.read().ok()).unwrap_or_default();
        self.desktop
            .borrow()
            .docs_entry(roles, zyme_io::home().as_deref())
            .filter(|entry| zyme_app::docs::exists(entry))
            .unwrap_or_default()
            .to_owned()
    }

    fn press_icon(&self, index: usize, toggle: bool, extend: bool) {
        self.desktop.borrow_mut().press(index, toggle, extend);
        self.sync_desktop();
    }

    fn clear_icons(&self) {
        self.desktop.borrow_mut().clear();
        self.sync_desktop();
    }

    fn select_all_icons(&self) {
        self.desktop.borrow_mut().select_all();
        self.sync_desktop();
    }

    fn step_icons(&self, by: (i32, i32), extend: bool) {
        self.desktop.borrow_mut().step(by, extend);
        self.sync_desktop();
    }

    fn begin_band(&self, keep: bool) {
        self.desktop.borrow_mut().begin_band(keep);
        self.sync_desktop();
    }

    fn band(&self, from: (i32, i32), to: (i32, i32)) {
        self.desktop.borrow_mut().band(from, to);
        self.sync_desktop();
    }

    /// Rename (F2, or the icon menu): the one selected entry's name opens
    /// for editing, starting from the name it has.
    fn start_rename(&self) {
        let started = self.desktop.borrow_mut().start_rename();
        if let Some(name) = started {
            let name = SharedString::from(name);
            self.surfaces.each(|state| state.set_desktop_rename_text(name.clone()));
            self.sync_desktop();
        }
    }

    fn cancel_rename(&self) {
        self.desktop.borrow_mut().cancel_rename();
        self.sync_desktop();
    }

    /// Move to trash (Delete, or the icon menu): the selected entries go to
    /// the platform's trash. The launcher and the Trash stay. Selected
    /// pinned apps come off the desktop ([511], Remove from desktop): taken
    /// out of `settings.json`'s `desktop` area, nothing of theirs trashed.
    fn trash_icons(&self) {
        let apps = self.desktop.borrow().selected_apps();
        if !apps.is_empty() {
            self.write_desktop_pins(&apps, false);
        }
        let trashed = self.desktop.borrow_mut().trash();
        if let Err(err) = trashed {
            eprintln!("zyme-shell: {err}");
        }
        self.sync_desktop();
    }

    /// Empty trash (the Trash's menu, confirmed): everything in the trash
    /// is deleted for good.
    fn empty_trash(&self) {
        let emptied = self.desktop.borrow_mut().empty_trash();
        if let Err(err) = emptied {
            eprintln!("zyme-shell: could not empty the trash: {err}");
        }
        self.sync_desktop();
    }

    /// The wallpaper menu's "New folder": the folder appears selected, with
    /// its name open for editing.
    fn new_folder(&self, near: arrange::Cell) {
        let made = self.desktop.borrow_mut().new_folder(near);
        match made {
            Ok(name) => {
                let name = SharedString::from(name);
                self.surfaces.each(|state| state.set_desktop_rename_text(name.clone()));
            }
            Err(err) => eprintln!("zyme-shell: could not make a folder: {err}"),
        }
        self.sync_desktop();
    }

    /// A drag let go: the icons move cells, or go into the folder (or the
    /// Trash) they were dropped on, copied when Ctrl was held.
    fn drop_icons(&self, index: usize, by: (i32, i32), over: Option<(i32, i32)>, copy: bool) {
        let how = if copy { Paste::Copy } else { Paste::Move };
        let dropped = self.desktop.borrow_mut().drop_selection(index, by, over, how);
        if let Err(err) = dropped {
            let verb = if copy { "copy" } else { "move" };
            eprintln!("zyme-shell: could not {verb}: {err}");
        }
        self.sync_desktop();
    }

    /// An icon drag passed its threshold. In the panels its files (never the
    /// launcher or the Trash) go to the compositor as a real drag, so another
    /// program's window can take them; Ctrl held now means copy, and only
    /// copy. Back over the wallpaper the drag carries on in the UI, and
    /// while it's off it the lifted icons hide.
    #[cfg(target_os = "linux")]
    fn drag_begin(self: &Rc<Self>, copy: bool) {
        let paths = self.desktop.borrow().drag_out_paths();
        if paths.is_empty() {
            return;
        }
        let shell = Rc::downgrade(self);
        let away = move |away: bool| {
            with(&shell, |shell| shell.surfaces.each(|state| state.set_desktop_drag_away(away)));
        };
        self.surfaces.drag_out(&paths, copy, away);
    }

    /// Files dragged over the wallpaper from another program: while they
    /// hover, what they'd go into (or the cell they'd land in) is lit; let
    /// go, they go there, moved or copied as the drag settled.
    #[cfg(target_os = "linux")]
    fn drag_from_outside(&self, drag: panels::Drag) {
        let Some(tiles) = self.surfaces.tiles() else { return };
        let place = |at: slint::LogicalPosition| (tiles.under(at.x, at.y), tiles.nearest(at.x, at.y));
        match drag {
            panels::Drag::Over(at) => {
                let (over, near) = place(at);
                let aim = self.desktop.borrow().aim(over, near);
                self.show_aim(aim);
            }
            panels::Drag::Left => self.show_aim(desktop::Aim::Nowhere),
            panels::Drag::Dropped { at, paths, how } => {
                self.show_aim(desktop::Aim::Nowhere);
                let (over, near) = place(at);
                let dropped = self.desktop.borrow_mut().drop_paths(&paths, over, near, how);
                if let Err(err) = dropped {
                    let verb = if how == Paste::Copy { "copy" } else { "move" };
                    eprintln!("zyme-shell: could not {verb} what was dropped: {err}");
                }
                self.sync_desktop();
            }
        }
    }

    /// Lights what a drag from another program would go into, or the cell
    /// it would land in, or nothing.
    #[cfg(target_os = "linux")]
    fn show_aim(&self, aim: desktop::Aim) {
        let none = (-1, -1, -1);
        let (target, col, row) = match aim {
            desktop::Aim::Into(index) => (i32::try_from(index).unwrap_or(-1), -1, -1),
            desktop::Aim::At(cell) => {
                (-1, i32::try_from(cell.col).unwrap_or(-1), i32::try_from(cell.row).unwrap_or(-1))
            }
            desktop::Aim::Nowhere => none,
        };
        self.surfaces.each(|state| {
            state.set_desktop_drop_target(target);
            state.set_desktop_drop_col(col);
            state.set_desktop_drop_row(row);
        });
    }

    /// Copy or Cut (Ctrl+C, Ctrl+X, or the icon menu): the selected entries
    /// go on the clipboard every Zyme process shares.
    fn clip_icons(&self, how: Paste) {
        let clipped = self.desktop.borrow().clip(how);
        if let Err(err) = clipped {
            let verb = if how == Paste::Copy { "copy" } else { "cut" };
            eprintln!("zyme-shell: could not {verb}: {err}");
        }
        self.sync_desktop();
    }

    /// Paste (Ctrl+V, or the wallpaper menu): the shared clipboard's paths
    /// come onto the desktop, nearest `near` when the menu was opened there.
    fn paste_icons(&self, near: Option<arrange::Cell>) {
        let pasted = self.desktop.borrow_mut().paste(near);
        match pasted {
            Ok(Some(note)) => eprintln!("zyme-shell: pasted; skipped {note}"),
            Ok(None) => {}
            Err(err) => eprintln!("zyme-shell: could not paste: {err}"),
        }
        self.sync_desktop();
    }

    fn rename_icon(&self, name: &str) {
        let renamed = self.desktop.borrow_mut().rename(name);
        if let Err(err) = renamed {
            eprintln!("zyme-shell: could not rename: {err}");
        }
        self.sync_desktop();
    }

    fn start<S: AsRef<OsStr>>(&self, id: &SharedString, extra: &[S]) {
        self.set_start_open(false);
        let Some(app) = self.registry.iter().find(|app| *id == app.id.as_str()) else {
            eprintln!("zyme-shell: {id} isn't installed");
            return;
        };
        match app.spawn(extra) {
            Ok(child) => {
                self.focused.set(Some(child.id()));
                self.children.borrow_mut().push((id.clone(), child));
            }
            Err(err) => {
                eprintln!("zyme-shell: could not start {id}: {err}");
                return;
            }
        }
        if self.windows.is_none() {
            self.follow_children();
        }
    }

    /// A click on a cell with a window ([391]): that window, the one the
    /// cell stands for, is raised and focused, never another of its app's.
    /// With the compositor to ask, it moves focus and reports it back;
    /// without it, the rule just moves to that process of the shell's. A
    /// click on the focused window's own cell asks again, which changes
    /// nothing.
    fn activate(&self, window: u64) {
        match (&self.workspaces, &self.windows) {
            (Some(workspaces), _) => workspaces.activate(window),
            (None, Some(windows)) => windows.activate(window),
            (None, None) => {
                let found = self.children.borrow().iter().any(|(_, child)| u64::from(child.id()) == window);
                if found {
                    self.focused.set(u32::try_from(window).ok());
                    self.follow_children();
                }
            }
        }
    }

    /// A click on a bare pin ([307]): the app is started, as the start menu
    /// starts it; were a window of it here since the cell was drawn, that
    /// (its oldest, the pin's own) is raised instead.
    fn press_pin(&self, id: &SharedString) {
        let press = self.bar.borrow().press(id);
        match press {
            Press::Raise(window) => self.activate(window),
            Press::Start => self.launch(id),
        }
    }

    /// "Pin to taskbar" or "Unpin from taskbar" ([307]): written to
    /// `settings.json`, then taken at once, as any change to it is on the
    /// next tick.
    fn set_pinned(&self, id: &SharedString, pinned: bool) {
        let Some(app) = self.registry.iter().find(|app| *id == app.id.as_str()) else {
            eprintln!("zyme-shell: {id} isn't installed");
            return;
        };
        let store = self.wallpaper.borrow().store().cloned();
        let Some(store) = store else {
            eprintln!("zyme-shell: nowhere to keep the taskbar's pins (no config folder)");
            return;
        };
        if let Err(err) = pins::set(&store, app, pinned) {
            eprintln!("zyme-shell: could not keep the taskbar's pins: {err}");
        }
        self.follow_wallpaper();
    }

    /// "Add to desktop" or "Remove from desktop" in the start menu ([511]):
    /// as for the taskbar's pins.
    fn set_on_desktop(&self, id: &SharedString, on: bool) {
        let Some(app) = self.registry.iter().find(|app| *id == app.id.as_str()) else {
            eprintln!("zyme-shell: {id} isn't installed");
            return;
        };
        self.write_desktop_pins(std::slice::from_ref(&app.desktop), on);
    }

    /// Puts these `.desktop` ids on the desktop or takes them off it in
    /// `settings.json`, then follows it at once, so the start menu and the
    /// desktop agree.
    fn write_desktop_pins(&self, desktop_ids: &[String], on: bool) {
        let store = self.wallpaper.borrow().store().cloned();
        let Some(store) = store else {
            eprintln!("zyme-shell: nowhere to keep the desktop's pins (no config folder)");
            return;
        };
        if let Err(err) = pins::set_on_desktop(&store, desktop_ids, on) {
            eprintln!("zyme-shell: could not keep the desktop's pins: {err}");
        }
        self.follow_wallpaper();
    }

    /// The desktop's pins as stored now ([511]): the icons and the start
    /// menu's list follow when they changed.
    fn follow_desktop_pins(&self) {
        let pins = self.wallpaper.borrow().desktop_pins();
        if self.desktop_pins.borrow().as_ref() == Some(&pins) {
            return;
        }
        self.desktop.borrow_mut().set_apps(desktop::pinned_apps(&self.registry, &pins));
        self.desktop_pins.replace(Some(pins));
        self.show_results();
        self.sync_desktop();
    }

    /// The windows to show changed, or the pins did: the taskbar's cells
    /// are made again, and handed over when they're not the same.
    fn show_taskbar(&self) {
        let cells = self.bar.borrow().cells(&self.registry);
        if cells.len() != self.cells.row_count() || cells.iter().zip(self.cells.iter()).any(|(a, b)| *a != b) {
            self.cells.set_vec(cells);
        }
    }

    fn show_results(&self) {
        let desktop = self.desktop_pins.borrow().clone().unwrap_or_default();
        self.results.set_vec(matching(&self.registry, &self.query.borrow(), &self.bar.borrow(), &desktop));
    }

    fn query_changed(&self, query: &str) {
        self.query.replace(query.to_owned());
        self.show_results();
    }

    /// A top-bar cell clicked: workspace `number`, from 1. Wayfire reports
    /// the switch back, and the bar follows that.
    fn switch_workspace(&self, number: i32) {
        if let (Some(workspaces), Some(index)) = (&self.workspaces, usize::try_from(number - 1).ok()) {
            workspaces.switch(index);
        }
    }

    fn workspaces_changed(&self, current: i32, occupied: ModelRc<bool>) {
        self.surfaces.each(|state| {
            state.set_workspace(current);
            state.set_occupied(occupied.clone());
        });
    }

    /// The battery read again ([200]): the cell beside the clock, or none.
    fn battery_changed(&self, shown: bool, percent: i32, charging: bool, low: bool) {
        self.surfaces.each(|state| {
            state.set_battery_shown(shown);
            state.set_battery_percent(percent);
            state.set_battery_charging(charging);
            state.set_battery_low(low);
        });
    }

    fn windows_changed(&self, windows: &ModelRc<OpenWindow>) {
        let windows = windows
            .iter()
            .map(|window| Window {
                id: window.window.parse().unwrap_or_default(),
                app_id: window.id.to_string(),
                title: window.title.to_string(),
                activated: window.focused,
            })
            .collect();
        if self.bar.borrow_mut().set_windows(windows) {
            self.show_taskbar();
        }
    }

    /// Once a second: the clock, the desktop folder's watch, and reaping
    /// apps that have exited.
    fn tick(&self) {
        self.desktop.borrow_mut().tick();
        self.sync_desktop();
        let clock = clock_text();
        self.surfaces.each(|state| state.set_clock(clock.clone()));
        self.children.borrow_mut().retain_mut(|(id, child)| match child.try_wait() {
            Ok(None) => true,
            Ok(Some(_)) => false,
            Err(err) => {
                eprintln!("zyme-shell: lost track of {id}: {err}");
                false
            }
        });
        if self.windows.is_none() {
            self.follow_children();
        }
    }

    /// On a short tick: the taskbar's pins are taken as stored ([307]); a
    /// changed theme repaints every surface at once, as
    /// does a changed opacity for the bars ([243]), and a changed background (or, for a picture, screen size, or the
    /// logo) is drawn at once when it's a colour, and sent to the worker
    /// when it's a picture to decode, the logo as glass ([238]) or the
    /// bars' strips to blur ([304]).
    fn follow_wallpaper(&self) {
        let size = self.surfaces.screen_size();
        self.wallpaper.borrow_mut().measure(self.surfaces.strips());
        self.wallpaper.borrow_mut().measure_elsewhere(self.surfaces.elsewhere());
        let polled = self.wallpaper.borrow_mut().poll(size);
        let pins = self.wallpaper.borrow().pins();
        if self.bar.borrow_mut().set_pins(pins) {
            self.show_taskbar();
            self.show_results();
        }
        self.follow_desktop_pins();
        let ground = self.wallpaper.borrow().ground();
        if self.ground.replace(Some(ground)) != Some(ground) {
            let [r, g, b] = ground;
            self.surfaces.each_theme(|theme| theme.set_ground(slint::Color::from_rgb_u8(r, g, b)));
        }
        // The look ([354]), at once on every surface, and the bars' layer
        // surfaces their new heights.
        let look = self.wallpaper.borrow().look();
        if self.look.replace(Some(look)) != Some(look) {
            self.surfaces.each_theme(|theme| theme.set_look(shell_look(look)));
            self.surfaces.place_bars();
        }
        // The custom theme's pictures ([479]), tinted once for the theme and the
        // ground, shared by every surface.
        let custom_theme = (look == zyme_settings::theme::Look::Custom)
            .then(|| self.wallpaper.borrow().custom_theme())
            .flatten()
            .map(|(name, made_with)| (name, made_with, ground));
        if self.custom_theme.borrow().as_ref() != Some(&custom_theme) {
            let colour = |[r, g, b]: [u8; 3]| slint::Color::from_rgb_u8(r, g, b);
            let pictures = custom_theme.as_ref().map(|(name, made_with, ground)| {
                zyme_app::custom_theme::pictures(name, colour(made_with.unwrap_or(*ground)), colour(*ground))
            });
            self.surfaces.each_custom_theme(|global| show_custom_theme(&global, pictures.as_deref()));
            *self.custom_theme.borrow_mut() = Some(custom_theme);
        }
        // The primary display ([372]): the panels go on it while it's
        // present, else on the first output present.
        let primary = self.wallpaper.borrow().primary();
        self.surfaces.set_primary(primary.as_deref());
        // And the wallpaper alone on each of the others ([552]).
        self.surfaces.match_displays();
        let bars = self.wallpaper.borrow().bars();
        if self.bars.replace(Some(bars)) != Some(bars) {
            self.surfaces.each(|state| state.set_bars_opacity(f32::from(bars) / 100.0));
        }
        // A bind changed in Settings while the Keys sheet is open ([393]).
        if self.keys_shown.borrow().is_some() {
            self.show_keys();
        }
        let Some(request) = polled else { return };
        self.wallpaper_wanted.set(request.generation);
        if request.heavy() {
            if self.wallpaper_worker.send(request).is_err() {
                eprintln!("zyme-shell: the wallpaper's worker has gone");
            }
        } else {
            self.show_wallpaper(request.generation, wallpaper::render(&request));
        }
    }

    /// Draws what was rendered, unless something newer was asked for since.
    fn show_wallpaper(&self, generation: u64, shown: wallpaper::Shown) {
        if generation != self.wallpaper_wanted.get() {
            return;
        }
        let colour = |[r, g, b]: [u8; 3]| slint::Color::from_rgb_u8(r, g, b);
        let image = |pixels: &zyme_thumbs::RgbaImage| match pixels.dimensions() {
            (0, _) | (_, 0) => Image::default(),
            (width, height) => {
                Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(pixels.as_raw(), width, height))
            }
        };
        let drawn = |painted: &wallpaper::Painted| match painted {
            wallpaper::Painted::Colour(rgb) => (Image::default(), colour(*rgb)),
            wallpaper::Painted::Picture { pixels, colour: rgb } => (image(pixels), colour(*rgb)),
        };
        let (picture, ground) = drawn(&shown.painted);
        // The other displays ([552]): one image for each size, shared by
        // those that show the same.
        let elsewhere: Vec<_> = shown.elsewhere.iter().map(|(_, painted)| (painted, drawn(painted))).collect();
        self.surfaces.show_elsewhere(|size| {
            let painted = shown.on(size)?;
            let own = elsewhere.iter().find(|(at, _)| std::ptr::eq(*at, painted));
            Some(own.map_or_else(|| (picture.clone(), ground), |(_, drawn)| drawn.clone()))
        });
        // The bars' frost ([304]), or none: each bar draws its ground alone.
        let (bar, taskbar) =
            shown.frost.as_ref().map(|frost| (image(&frost.top), image(&frost.bottom))).unwrap_or_default();
        self.surfaces.each(|state| {
            state.set_bar_frost(bar.clone());
            state.set_taskbar_frost(taskbar.clone());
            state.set_wallpaper(picture.clone());
            state.set_wallpaper_colour(ground);
            state.set_wallpaper_logo(shown.logo);
            state.set_wallpaper_logo_share(shown.logo_size.share());
            state.set_wallpaper_logo_look(shown.logo_look.name().into());
        });
    }

    /// The fallback taskbar: every live process the shell started stands
    /// for a window and has a cell of its own ([391]), in launch order, the
    /// rule under the one last started or clicked.
    fn follow_children(&self) {
        let focused = self.focused.get();
        let windows: Vec<Window> = self
            .children
            .borrow()
            .iter()
            .map(|(id, child)| Window {
                id: u64::from(child.id()),
                app_id: id.to_string(),
                title: String::new(),
                activated: Some(child.id()) == focused,
            })
            .collect();
        if !windows.iter().any(|window| window.activated) {
            self.focused.set(None);
        }
        if self.bar.borrow_mut().set_windows(windows) {
            self.show_taskbar();
        }
    }

    /// Hooks every surface's state up to this shell.
    fn connect(self: &Rc<Self>) {
        let cells = ModelRc::from(Rc::clone(&self.cells));
        let results = ModelRc::from(Rc::clone(&self.results));
        let clock = clock_text();
        let icons = self.desktop.borrow().rows();
        self.surfaces.each(|state| {
            state.set_taskbar(cells.clone());
            state.set_desktop(icons.clone());
            state.set_results(results.clone());
            state.set_clock(clock.clone());

            let shell = Rc::downgrade(self);
            state.on_set_start_open(move |open| with(&shell, |shell| shell.set_start_open(open)));
            let shell = Rc::downgrade(self);
            state.on_set_keys_open(move |open| with(&shell, |shell| shell.set_keys_open(open)));
            let shell = Rc::downgrade(self);
            state.on_change_keys(move || with(&shell, Shell::change_keys));
            let shell = Rc::downgrade(self);
            state.on_launch(move |id| with(&shell, |shell| shell.launch(&id)));
            let shell = Rc::downgrade(self);
            state.on_power(move |id| {
                if let Some(shell) = shell.upgrade() {
                    shell.power(&id);
                }
            });
            let shell = Rc::downgrade(self);
            state.on_desktop_press(move |index, toggle, extend| {
                with(&shell, |shell| shell.press_icon(index_of(index), toggle, extend));
            });
            let shell = Rc::downgrade(self);
            state.on_desktop_clear(move || with(&shell, Shell::clear_icons));
            let shell = Rc::downgrade(self);
            state.on_desktop_select_all(move || with(&shell, Shell::select_all_icons));
            let shell = Rc::downgrade(self);
            state.on_desktop_step(move |cols, rows, extend| {
                with(&shell, |shell| shell.step_icons((cols, rows), extend));
            });
            let shell = Rc::downgrade(self);
            state.on_desktop_open(move |index| with(&shell, |shell| shell.open_icon(index_of(index))));
            let shell = Rc::downgrade(self);
            state.on_desktop_open_selected(move || with(&shell, Shell::open_selected));
            let shell = Rc::downgrade(self);
            state.on_desktop_start_rename(move || with(&shell, Shell::start_rename));
            let shell = Rc::downgrade(self);
            state.on_desktop_trash(move || with(&shell, Shell::trash_icons));
            let shell = Rc::downgrade(self);
            state.on_desktop_empty_trash(move || with(&shell, Shell::empty_trash));
            let shell = Rc::downgrade(self);
            state.on_desktop_copy(move || with(&shell, |shell| shell.clip_icons(Paste::Copy)));
            let shell = Rc::downgrade(self);
            state.on_desktop_cut(move || with(&shell, |shell| shell.clip_icons(Paste::Move)));
            let shell = Rc::downgrade(self);
            state.on_desktop_paste(move |col, row| {
                let near = (col >= 0 && row >= 0).then(|| arrange::Cell::new(cell_of(col), cell_of(row)));
                with(&shell, |shell| shell.paste_icons(near));
            });
            let shell = Rc::downgrade(self);
            state.on_desktop_new_folder(move |col, row| {
                with(&shell, |shell| shell.new_folder(arrange::Cell::new(cell_of(col), cell_of(row))));
            });
            let shell = Rc::downgrade(self);
            state.on_desktop_grid(move |cols, rows| {
                with(&shell, |shell| shell.desktop.borrow_mut().set_grid(cell_of(cols), cell_of(rows)));
            });
            let shell = Rc::downgrade(self);
            state.on_desktop_drop(move |index, cols, rows, over_col, over_row, copy| {
                let over = (over_col >= 0 && over_row >= 0).then_some((over_col, over_row));
                with(&shell, |shell| shell.drop_icons(index_of(index), (cols, rows), over, copy));
            });
            #[cfg(target_os = "linux")]
            {
                let shell = Rc::downgrade(self);
                state.on_desktop_drag_begin(move |copy| {
                    if let Some(shell) = shell.upgrade() {
                        shell.drag_begin(copy);
                    }
                });
            }
            let shell = Rc::downgrade(self);
            state.on_desktop_band_begin(move |keep| with(&shell, |shell| shell.begin_band(keep)));
            let shell = Rc::downgrade(self);
            state.on_desktop_band(move |col0, row0, col1, row1| {
                with(&shell, |shell| shell.band((col0, row0), (col1, row1)));
            });
            let shell = Rc::downgrade(self);
            state.on_desktop_rename(move |name| with(&shell, |shell| shell.rename_icon(&name)));
            let shell = Rc::downgrade(self);
            state.on_desktop_rename_cancel(move || with(&shell, Shell::cancel_rename));
            let shell = Rc::downgrade(self);
            state.on_activate(move |window| {
                if let Ok(window) = window.parse() {
                    with(&shell, |shell| shell.activate(window));
                }
            });
            let shell = Rc::downgrade(self);
            state.on_pin_pressed(move |id| with(&shell, |shell| shell.press_pin(&id)));
            let shell = Rc::downgrade(self);
            state.on_set_pinned(move |id, pinned| with(&shell, |shell| shell.set_pinned(&id, pinned)));
            let shell = Rc::downgrade(self);
            state.on_set_on_desktop(move |id, on| with(&shell, |shell| shell.set_on_desktop(&id, on)));
            let shell = Rc::downgrade(self);
            state.on_taskbar_menu(move |open| with(&shell, |shell| shell.surfaces.taskbar_menu(open)));
            state.on_show_docs(|entry| {
                if let Err(err) = zyme_app::docs::show(&entry) {
                    eprintln!("zyme-shell: could not open Docs at {entry}: {err}");
                }
            });
            let shell = Rc::downgrade(self);
            state.on_query_changed(move |query| with(&shell, |shell| shell.query_changed(&query)));
            let shell = Rc::downgrade(self);
            state.on_windows_changed(move |windows| with(&shell, |shell| shell.windows_changed(&windows)));
            let shell = Rc::downgrade(self);
            state.on_battery_changed(move |shown, percent, charging, low| {
                with(&shell, |shell| shell.battery_changed(shown, percent, charging, low));
            });
            let shell = Rc::downgrade(self);
            state.on_switch_workspace(move |number| with(&shell, |shell| shell.switch_workspace(number)));
            let shell = Rc::downgrade(self);
            state.on_workspaces_changed(move |current, occupied| {
                with(&shell, |shell| shell.workspaces_changed(current, occupied));
            });
        });
    }
}

/// A number for a new backdrop, never given twice.
#[cfg(target_os = "linux")]
fn next_backdrop() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Slint counts in `i32`; a negative index matches no icon.
fn index_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

/// A grid count or cell from the UI; nothing is left of the first.
fn cell_of(value: i32) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

fn open_path(path: &Path) {
    if let Err(err) = zyme_filing::opener::open(path) {
        eprintln!("zyme-shell: could not open {}: {err}", path.display());
    }
}

fn with(shell: &Weak<Shell>, act: impl FnOnce(&Shell)) {
    if let Some(shell) = shell.upgrade() {
        act(&shell);
    }
}

/// The compositor owns global shortcuts, so the session binds them to
/// signals: Super+Space to `pkill -USR1 -x zyme-shell`, and the start menu
/// toggles; Super+/ to `pkill -USR2 -x zyme-shell`, and the Keys sheet
/// toggles ([393]).
#[cfg(unix)]
fn toggle_on_signals(hop: Hop) {
    use signal_hook::consts::{SIGUSR1, SIGUSR2};

    let mut signals = match signal_hook::iterator::Signals::new([SIGUSR1, SIGUSR2]) {
        Ok(signals) => signals,
        Err(err) => {
            eprintln!("zyme-shell: no start menu or Keys sheet signal: {err}");
            return;
        }
    };
    std::thread::spawn(move || {
        for signal in signals.forever() {
            if signal == SIGUSR2 {
                hop.post(|state| state.invoke_set_keys_open(!state.get_keys_open()));
            } else {
                hop.post(|state| state.invoke_set_start_open(!state.get_start_open()));
            }
        }
    });
}

/// `zyme-shell --brightness up|down`, run by the session's brightness keys
/// ([200], `backlight.rs`): one step, then out, before any surface is made.
/// Anything else after `--brightness` is refused rather than opening a shell.
#[cfg(target_os = "linux")]
fn brightness_asked() -> Option<Result<backlight::Direction, String>> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("--brightness") {
        return None;
    }
    let named = args.next().unwrap_or_default();
    Some(backlight::Direction::named(&named).ok_or_else(|| format!("--brightness takes up or down, not `{named}`")))
}

fn main() -> Result<(), PlatformError> {
    #[cfg(target_os = "linux")]
    if let Some(asked) = brightness_asked() {
        let code = match asked.and_then(backlight::run) {
            Ok(()) => 0,
            Err(err) => {
                eprintln!("zyme-shell: {err}");
                1
            }
        };
        std::process::exit(code);
    }

    let panels = std::env::args().any(|arg| arg == "--panels");
    let surfaces = if panels {
        #[cfg(target_os = "linux")]
        {
            Surfaces::panels()?
        }
        #[cfg(not(target_os = "linux"))]
        return Err("--panels needs a Linux Wayland session".into());
    } else {
        Surfaces::window()?
    };

    let registry = Arc::new(apps::discover());
    let hop = surfaces.hop();
    #[cfg(unix)]
    toggle_on_signals(hop.clone());

    // The battery beside the clock, in the session only ([200]).
    #[cfg(target_os = "linux")]
    if panels {
        let posting = hop.clone();
        battery::watch(move |reading| {
            let (shown, percent, charging, low) =
                reading.map_or((false, 0, false, false), |r| (true, i32::from(r.percent), r.charging, r.low()));
            posting.post(move |state| state.invoke_battery_changed(shown, percent, charging, low));
        });
    }

    // In the session the taskbar shows the current workspace's windows, from
    // Wayfire's IPC; elsewhere it follows the compositor's window list when
    // there is one. The window list stays for Power off's closing either way.
    // The cells are made on the UI thread, where the pins are ([307]).
    let posting = hop.clone();
    let workspaces = workspaces::watch(move |shown| {
        let current = i32::try_from(shown.current + 1).unwrap_or(1);
        let occupied = shown.occupied;
        posting.post(move |state| {
            state.invoke_windows_changed(crossing(&shown.windows));
            state.invoke_workspaces_changed(current, ModelRc::new(VecModel::from(occupied.to_vec())));
        });
    });
    let follow_windows = workspaces.is_none();
    let windows = toplevels::watch(move |windows| {
        if !follow_windows {
            return;
        }
        hop.post(move |state| state.invoke_windows_changed(crossing(&windows)));
    });

    // Thumbnails are made on worker threads and come back here.
    let (send, mut thumbnails) = futures_channel::mpsc::unbounded();
    let icons =
        Icons::new(desktop::location(), zyme_filing::ops::trash_is_empty, Clipboard::user(), Thumbnailer::new(send));

    // Pictures are decoded and fitted, glass worked out and the bars' frost
    // blurred on a thread of their own, newest request first, and come back
    // here.
    let (wallpaper_worker, wallpaper_jobs) = mpsc::channel::<wallpaper::Request>();
    let (wallpaper_done, mut wallpapers) = futures_channel::mpsc::unbounded();
    std::thread::spawn(move || {
        while let Ok(mut request) = wallpaper_jobs.recv() {
            // Only the newest of what's waiting is worth decoding.
            while let Ok(newer) = wallpaper_jobs.try_recv() {
                request = newer;
            }
            if wallpaper_done.unbounded_send((request.generation, wallpaper::render(&request))).is_err() {
                break;
            }
        }
    });

    let shell = Rc::new(Shell {
        surfaces,
        results: Rc::new(VecModel::from(matching(&registry, "", &Bar::default(), &[]))),
        registry,
        cells: Rc::default(),
        bar: RefCell::default(),
        query: RefCell::default(),
        desktop_pins: RefCell::default(),
        children: RefCell::default(),
        windows,
        workspaces,
        focused: Cell::new(None),
        desktop: RefCell::new(icons),
        wallpaper: RefCell::new(wallpaper::Follower::new(zyme_settings::Store::open())),
        wallpaper_wanted: Cell::new(0),
        ground: Cell::new(None),
        look: Cell::new(None),
        custom_theme: RefCell::new(None),
        bars: Cell::new(None),
        wallpaper_worker,
        ending: Timer::default(),
        overlay: Cell::new(false),
        keys_shown: RefCell::default(),
    });
    shell.connect();
    #[cfg(target_os = "linux")]
    {
        let dropping = Rc::downgrade(&shell);
        shell.surfaces.take_drops(move |drag| with(&dropping, |shell| shell.drag_from_outside(drag)));
        // A display that comes or goes has its wallpaper at once, not on the
        // next tick ([552]).
        let changing = Rc::downgrade(&shell);
        shell.surfaces.on_displays(move || with(&changing, Shell::follow_wallpaper));
    }

    let receiving = Rc::downgrade(&shell);
    let thumbs = slint::spawn_local(async move {
        while let Some(done) = std::future::poll_fn(|cx| Pin::new(&mut thumbnails).poll_next(cx)).await {
            with(&receiving, |shell| shell.desktop.borrow_mut().thumbnail_done(done));
        }
    });
    if let Err(err) = thumbs {
        eprintln!("zyme-shell: no desktop thumbnails: {err}");
    }

    let receiving = Rc::downgrade(&shell);
    let fitted = slint::spawn_local(async move {
        while let Some((generation, shown)) = std::future::poll_fn(|cx| Pin::new(&mut wallpapers).poll_next(cx)).await {
            with(&receiving, |shell| shell.show_wallpaper(generation, shown));
        }
    });
    if let Err(err) = fitted {
        eprintln!("zyme-shell: the wallpaper won't follow Settings: {err}");
    }
    let following = Timer::default();
    let wallpaper = Rc::downgrade(&shell);
    with(&wallpaper, Shell::follow_wallpaper);
    following.start(TimerMode::Repeated, WALLPAPER_EVERY, move || with(&wallpaper, Shell::follow_wallpaper));

    let clock = Timer::default();
    let ticking = Rc::downgrade(&shell);
    clock.start(TimerMode::Repeated, Duration::from_secs(1), move || with(&ticking, Shell::tick));

    shell.surfaces.run()
}
