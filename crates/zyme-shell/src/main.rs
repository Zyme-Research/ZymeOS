//! Zyme OS desktop shell: top bar, taskbar and start menu.
//!
//! The UI lives in `ui/*.slint`; this file feeds it data and handles what it
//! asks for. It draws in one of two shapes:
//!
//! - one ordinary window (the default): the contained world's shape, and the
//!   quickest way to iterate on any host;
//! - `--panels` (Linux): one layer-shell surface per piece, which is how the
//!   Zyme session runs on its compositor (`panels.rs`).

mod apps;
#[cfg(target_os = "linux")]
mod panels;
#[cfg(target_os = "linux")]
mod toplevels;

use std::cell::RefCell;
use std::process::Child;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, PlatformError, SharedString, Timer, TimerMode, VecModel};

use apps::AppInfo;
use toplevels::{Window, WindowList};

slint::include_modules!();

/// The shell's own app_id, so the taskbar can leave its window out.
const SHELL_ID: &str = "zyme-shell";
/// What the Pool's folder on the desktop opens: the library, on the Pool.
const POOL_APP: &str = "zyme-library";

/// Without a compositor to ask, the shell tracks the processes it starts.
#[cfg(not(target_os = "linux"))]
mod toplevels {
    pub struct Window {
        pub app_id: String,
        pub activated: bool,
    }

    pub struct WindowList;

    impl WindowList {
        pub fn activate(&self, _app_id: &str) {}
    }

    pub fn watch(_on_change: impl Fn(Vec<Window>) + Send + 'static) -> Option<WindowList> {
        None
    }
}

fn entry(app: &AppInfo) -> AppEntry {
    AppEntry {
        id: app.id.as_str().into(),
        name: app.name.as_str().into(),
        glyph: app.glyph.as_str().into(),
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
    AppEntry { id: app_id.into(), name: word.into(), glyph: glyph.into() }
}

/// One cell per app with an open window, in order of its first window, and
/// the id of the app holding focus.
fn taskbar(registry: &[AppInfo], windows: &[Window]) -> (Vec<AppEntry>, SharedString) {
    let mut cells: Vec<AppEntry> = Vec::new();
    let mut focused = SharedString::new();
    for window in windows.iter().filter(|window| !window.app_id.is_empty() && window.app_id != SHELL_ID) {
        if window.activated {
            focused = window.app_id.as_str().into();
        }
        if cells.iter().any(|cell| cell.id == window.app_id.as_str()) {
            continue;
        }
        let known = registry.iter().find(|app| app.id == window.app_id);
        cells.push(known.map_or_else(|| foreign_entry(&window.app_id), entry));
    }
    (cells, focused)
}

fn matching(apps: &[AppInfo], query: &str) -> Vec<AppEntry> {
    let query = query.to_lowercase();
    apps.iter()
        .filter(|app| app.name.to_lowercase().contains(&query))
        .map(entry)
        .collect()
}

fn clock_text() -> SharedString {
    chrono::Local::now().format("%a %-d %b %H:%M").to_string().into()
}

/// Where the shell draws. Each component holds its own copy of the
/// `ShellState` global; `each` reaches all of them.
enum Surfaces {
    Window(Desktop),
    #[cfg(target_os = "linux")]
    Panels {
        wallpaper: WallpaperPanel,
        bar: BarPanel,
        taskbar: TaskbarPanel,
        menu: MenuPanel,
    },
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
        // Heights come from the components, so the theme stays the one source.
        let px = |length: f32| length.round() as u32;
        placer.place(wallpaper.window(), Spec::wallpaper());
        placer.place(bar.window(), Spec::top_bar(px(bar.get_surface_height())));
        placer.place(
            taskbar.window(),
            Spec::taskbar(px(taskbar.get_surface_height()), px(taskbar.get_reserved())),
        );
        placer.place(menu.window(), Spec::menu());
        Ok(Self::Panels { wallpaper, bar, taskbar, menu })
    }

    fn each(&self, apply: impl Fn(ShellState<'_>)) {
        match self {
            Self::Window(desktop) => apply(desktop.global()),
            #[cfg(target_os = "linux")]
            Self::Panels { wallpaper, bar, taskbar, menu } => {
                apply(wallpaper.global());
                apply(bar.global());
                apply(taskbar.global());
                apply(menu.global());
            }
        }
    }

    /// A handle other threads can use to reach the shell's state.
    fn hop(&self) -> Hop {
        match self {
            Self::Window(desktop) => Hop::Window(desktop.as_weak()),
            #[cfg(target_os = "linux")]
            Self::Panels { taskbar, .. } => Hop::Panel(taskbar.as_weak()),
        }
    }

    /// The panels' start menu is its own surface, shown only while open.
    fn show_start(&self, open: bool) -> Result<(), PlatformError> {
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
    running: Rc<VecModel<AppEntry>>,
    results: Rc<VecModel<AppEntry>>,
    /// Every process the shell started that hasn't been reaped yet.
    children: RefCell<Vec<(SharedString, Child)>>,
    /// The compositor's window list; without it the taskbar follows `children`.
    windows: Option<WindowList>,
    focused: RefCell<SharedString>,
}

impl Shell {
    fn set_focused(&self, id: &SharedString) {
        self.focused.replace(id.clone());
        self.surfaces.each(|state| state.set_focused(id.clone()));
    }

    fn set_start_open(&self, open: bool) {
        self.surfaces.each(|state| state.set_start_open(open));
        if let Err(err) = self.surfaces.show_start(open) {
            eprintln!("zyme-shell: could not show the start menu: {err}");
        }
    }

    fn launch(&self, id: &SharedString) {
        self.start(id, &[]);
    }

    /// The Pool's folder on the desktop opens the library on the Pool.
    fn open_pool(&self) {
        self.start(&SharedString::from(POOL_APP), &["--pool"]);
    }

    fn start(&self, id: &SharedString, extra: &[&str]) {
        self.set_start_open(false);
        let Some(app) = self.registry.iter().find(|app| *id == app.id.as_str()) else {
            eprintln!("zyme-shell: {id} isn't installed");
            return;
        };
        match app.spawn(extra) {
            Ok(child) => self.children.borrow_mut().push((id.clone(), child)),
            Err(err) => {
                eprintln!("zyme-shell: could not start {id}: {err}");
                return;
            }
        }
        if self.windows.is_none() {
            self.follow_children();
            self.set_focused(id);
        }
    }

    // With the window list, the compositor moves focus and reports it back;
    // without it, the rule just moves.
    fn activate(&self, id: &SharedString) {
        match &self.windows {
            Some(windows) => windows.activate(id),
            None => self.set_focused(id),
        }
    }

    fn windows_changed(&self, cells: ModelRc<AppEntry>, focused: &SharedString) {
        self.running.set_vec(cells.iter().collect::<Vec<_>>());
        self.set_focused(focused);
    }

    /// Once a second: the clock, and reaping apps that have exited.
    fn tick(&self) {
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

    /// The fallback taskbar: one cell per app with a live process the shell
    /// started, in launch order.
    fn follow_children(&self) {
        let mut cells: Vec<AppEntry> = Vec::new();
        for (id, _) in self.children.borrow().iter() {
            if cells.iter().any(|cell| cell.id == *id) {
                continue;
            }
            if let Some(app) = self.registry.iter().find(|app| *id == app.id.as_str()) {
                cells.push(entry(app));
            }
        }
        let focused = self.focused.borrow().clone();
        if !cells.iter().any(|cell| cell.id == focused) {
            self.set_focused(&SharedString::new());
        }
        if cells.len() != self.running.row_count() || cells.iter().zip(self.running.iter()).any(|(a, b)| *a != b) {
            self.running.set_vec(cells);
        }
    }

    /// Hooks every surface's state up to this shell.
    fn connect(self: &Rc<Self>) {
        let running = ModelRc::from(Rc::clone(&self.running));
        let results = ModelRc::from(Rc::clone(&self.results));
        let clock = clock_text();
        self.surfaces.each(|state| {
            state.set_running(running.clone());
            state.set_results(results.clone());
            state.set_clock(clock.clone());

            let shell = Rc::downgrade(self);
            state.on_set_start_open(move |open| with(&shell, |shell| shell.set_start_open(open)));
            let shell = Rc::downgrade(self);
            state.on_launch(move |id| with(&shell, |shell| shell.launch(&id)));
            let shell = Rc::downgrade(self);
            state.on_open_pool(move || with(&shell, Shell::open_pool));
            let shell = Rc::downgrade(self);
            state.on_activate(move |id| with(&shell, |shell| shell.activate(&id)));
            let shell = Rc::downgrade(self);
            state.on_query_changed(move |query| {
                with(&shell, |shell| shell.results.set_vec(matching(&shell.registry, &query)));
            });
            let shell = Rc::downgrade(self);
            state.on_windows_changed(move |cells, focused| {
                with(&shell, |shell| shell.windows_changed(cells, &focused));
            });
        });
    }
}

fn with(shell: &Weak<Shell>, act: impl FnOnce(&Shell)) {
    if let Some(shell) = shell.upgrade() {
        act(&shell);
    }
}

/// The compositor owns global shortcuts, so the session binds one (Ctrl+Space,
/// say) to `pkill -USR1 -x zyme-shell`, and the start menu toggles.
#[cfg(unix)]
fn toggle_start_on_signal(hop: Hop) {
    let mut signals = match signal_hook::iterator::Signals::new([signal_hook::consts::SIGUSR1]) {
        Ok(signals) => signals,
        Err(err) => {
            eprintln!("zyme-shell: no start menu signal: {err}");
            return;
        }
    };
    std::thread::spawn(move || {
        for _ in signals.forever() {
            hop.post(|state| state.invoke_set_start_open(!state.get_start_open()));
        }
    });
}

fn main() -> Result<(), PlatformError> {
    let surfaces = if std::env::args().any(|arg| arg == "--panels") {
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
    toggle_start_on_signal(hop.clone());

    // The taskbar follows the compositor's window list when there is one.
    let apps = Arc::clone(&registry);
    let windows = toplevels::watch(move |windows| {
        let (cells, focused) = taskbar(&apps, &windows);
        hop.post(move |state| state.invoke_windows_changed(ModelRc::new(VecModel::from(cells)), focused));
    });

    let shell = Rc::new(Shell {
        surfaces,
        results: Rc::new(VecModel::from(matching(&registry, ""))),
        registry,
        running: Rc::default(),
        children: RefCell::default(),
        windows,
        focused: RefCell::default(),
    });
    shell.connect();

    let clock = Timer::default();
    let ticking = Rc::downgrade(&shell);
    clock.start(TimerMode::Repeated, Duration::from_secs(1), move || with(&ticking, Shell::tick));

    shell.surfaces.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(app_id: &str, activated: bool) -> Window {
        Window { app_id: app_id.to_owned(), activated }
    }

    #[test]
    fn one_cell_per_app_without_the_shell() {
        let windows = [
            window("foot", false),
            window(SHELL_ID, false),
            window("org.gnome.Nautilus", true),
            window("foot", false),
        ];
        let (cells, focused) = taskbar(&[], &windows);
        let glyphs: Vec<_> = cells.iter().map(|cell| cell.glyph.as_str()).collect();
        assert_eq!(glyphs, ["Fo", "Na"]);
        assert_eq!(focused, "org.gnome.Nautilus");
    }
}
