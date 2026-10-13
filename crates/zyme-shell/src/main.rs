//! Zyme OS desktop shell: top bar, taskbar and start menu.
//!
//! The UI lives in `ui/*.slint`; this file feeds it data and handles what it
//! asks for. For now everything draws inside one ordinary window, which is
//! both the contained world's shape and the quickest way to iterate on a host.

mod apps;
#[cfg(target_os = "linux")]
mod toplevels;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use slint::{Model, ModelRc, SharedString, Timer, TimerMode, VecModel};

use apps::AppInfo;
use toplevels::{Window, WindowList};

slint::include_modules!();

/// The shell's own app_id, so the taskbar can leave its window out.
const SHELL_ID: &str = "zyme-shell";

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

/// The fallback taskbar: one cell per app with at least one live process the
/// shell started. Nothing is pinned.
#[derive(Default)]
struct Running {
    cells: Rc<VecModel<AppEntry>>,
    processes: HashMap<SharedString, usize>,
}

impl Running {
    fn started(&mut self, app: AppEntry) {
        let count = self.processes.entry(app.id.clone()).or_default();
        *count += 1;
        if *count == 1 {
            self.cells.push(app);
        }
    }

    fn exited(&mut self, id: &SharedString) {
        let Some(count) = self.processes.get_mut(id) else { return };
        *count -= 1;
        if *count > 0 {
            return;
        }
        self.processes.remove(id);
        if let Some(index) = self.cells.iter().position(|cell| cell.id == *id) {
            self.cells.remove(index);
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let desktop = Desktop::new()?;
    // Names the shell's window to the compositor (Wayland app_id, X11 class).
    slint::set_xdg_app_id(SHELL_ID)?;
    let registry = Arc::new(apps::discover());

    // The taskbar follows the compositor's window list when there is one.
    let weak = desktop.as_weak();
    let apps = Arc::clone(&registry);
    let windows: Rc<Option<WindowList>> = Rc::new(toplevels::watch(move |windows| {
        let (cells, focused) = taskbar(&apps, &windows);
        // Fails only once the event loop has ended.
        weak.upgrade_in_event_loop(move |desktop| {
            desktop.set_running(ModelRc::new(VecModel::from(cells)));
            desktop.set_focused(focused);
        })
        .ok();
    }));

    let running = Rc::new(RefCell::new(Running::default()));
    if windows.is_none() {
        desktop.set_running(ModelRc::from(Rc::clone(&running.borrow().cells)));
    }

    let results = Rc::new(VecModel::from(matching(&registry, "")));
    desktop.set_results(ModelRc::from(Rc::clone(&results)));
    let apps = Arc::clone(&registry);
    desktop.on_query_changed(move |query| results.set_vec(matching(&apps, &query)));

    let weak = desktop.as_weak();
    let tracked = Rc::clone(&running);
    let follow_processes = windows.is_none();
    desktop.on_launch(move |id| {
        let Some(app) = registry.iter().find(|app| id == app.id.as_str()) else { return };
        let mut child = match app.spawn() {
            Ok(child) => child,
            Err(err) => {
                eprintln!("zyme-shell: could not start {id}: {err}");
                return;
            }
        };
        if follow_processes {
            tracked.borrow_mut().started(entry(app));
            if let Some(desktop) = weak.upgrade() {
                desktop.set_focused(id.clone());
            }
        }
        // Reap the process off the UI thread. Without the window list, its
        // exit is also what takes its cell off the taskbar.
        let weak = weak.clone();
        std::thread::spawn(move || {
            if let Err(err) = child.wait() {
                eprintln!("zyme-shell: lost track of {id}: {err}");
            }
            if follow_processes {
                weak.upgrade_in_event_loop(move |desktop| desktop.invoke_exited(id)).ok();
            }
        });
    });

    let weak = desktop.as_weak();
    desktop.on_exited(move |id| {
        running.borrow_mut().exited(&id);
        if let Some(desktop) = weak.upgrade()
            && desktop.get_focused() == id
        {
            desktop.set_focused(SharedString::new());
        }
    });

    // With the window list, the compositor moves focus and reports it back;
    // without it, the rule just moves.
    let weak = desktop.as_weak();
    desktop.on_activate(move |id| match windows.as_ref() {
        Some(list) => list.activate(&id),
        None => {
            if let Some(desktop) = weak.upgrade() {
                desktop.set_focused(id);
            }
        }
    });

    desktop.set_clock(clock_text());
    let clock = Timer::default();
    let weak = desktop.as_weak();
    clock.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        if let Some(desktop) = weak.upgrade() {
            desktop.set_clock(clock_text());
        }
    });

    desktop.run()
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
