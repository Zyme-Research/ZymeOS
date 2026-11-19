//! The taskbar's cells, pins first ([307]).
//!
//! An app is pinned from the start menu's right-click and unpinned from
//! there or from its pin's; the pins are `settings.json`'s `taskbar` area
//! (`zyme_settings::taskbar`), a list of `.desktop` ids in the order
//! pinned, which the shell follows on the tick it follows the wallpaper on.
//!
//! [`Bar`] holds the pins as stored and the windows as the compositor (or,
//! with none to ask, the shell's own children) last gave them, and says
//! what the taskbar shows: the pinned apps that are installed, each open or
//! not, then one cell per app with a window and no pin. A pinned app's
//! oldest window is its pin's; any further window of it gets an ordinary
//! cell after the pins, as an unpinned app's do. A pin whose app isn't
//! installed isn't shown and stays in the list.

use std::io;

use zyme_settings::Store;
use zyme_settings::taskbar::{AREA, Taskbar};

use crate::apps::AppInfo;
use crate::toplevels::Window;
use crate::{SHELL_ID, TaskItem, entry, foreign_entry};

/// Which of an app's windows a cell stands for: a pin its oldest, an
/// ordinary cell its newest (the only one, for an app with no pin).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Oldest,
    Newest,
}

/// What a click on a pin does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// The app has no window here: start it, as the start menu does.
    Start,
    /// It has one: raise that, rather than start a second.
    Raise,
}

/// The pins and the windows the taskbar is drawn from.
#[derive(Debug, Default)]
pub struct Bar {
    pins: Vec<String>,
    windows: Vec<Window>,
}

impl Bar {
    /// The pins as stored now. Returns whether they changed.
    pub fn set_pins(&mut self, pins: Vec<String>) -> bool {
        let changed = self.pins != pins;
        self.pins = pins;
        changed
    }

    /// The windows to show now, oldest first. Returns whether they changed.
    pub fn set_windows(&mut self, windows: Vec<Window>) -> bool {
        let changed = self.windows != windows;
        self.windows = windows;
        changed
    }

    /// Whether `app` is pinned.
    pub fn pinned(&self, app: &AppInfo) -> bool {
        self.pins.contains(&app.desktop)
    }

    /// The pinned apps that are installed, in the order pinned.
    fn shown<'a>(&self, registry: &'a [AppInfo]) -> Vec<&'a AppInfo> {
        let mut shown: Vec<&AppInfo> = Vec::new();
        for pin in &self.pins {
            if let Some(app) = registry.iter().find(|app| app.desktop == *pin)
                && !shown.iter().any(|earlier| earlier.id == app.id)
            {
                shown.push(app);
            }
        }
        shown
    }

    /// The taskbar's cells: the pins, then the windows no pin stands for.
    pub fn cells(&self, registry: &[AppInfo]) -> Vec<TaskItem> {
        let windows = || self.windows.iter().filter(|window| !window.app_id.is_empty() && window.app_id != SHELL_ID);
        let pinned = self.shown(registry);
        let mut cells: Vec<TaskItem> = pinned
            .iter()
            .map(|app| {
                let own = windows().find(|window| window.app_id == app.id);
                TaskItem { app: entry(app, true), open: own.is_some(), focused: own.is_some_and(|w| w.activated) }
            })
            .collect();
        let pins = cells.len();
        // The pinned apps whose oldest window, the pin's own, has gone by.
        let mut met: Vec<&str> = Vec::new();
        for window in windows() {
            let id = window.app_id.as_str();
            if pinned.iter().any(|app| app.id == id) && !met.contains(&id) {
                met.push(id);
                continue;
            }
            match cells[pins..].iter_mut().find(|cell| cell.app.id == id) {
                Some(cell) => cell.focused |= window.activated,
                None => {
                    let known = registry.iter().find(|app| app.id == id);
                    let app = known.map_or_else(|| foreign_entry(id), |app| entry(app, false));
                    cells.push(TaskItem { app, open: true, focused: window.activated });
                }
            }
        }
        cells
    }

    /// A click on the pin of the app with this id.
    pub fn press(&self, id: &str) -> Press {
        if self.windows.iter().any(|window| window.app_id == id) { Press::Raise } else { Press::Start }
    }
}

/// Pins `app` to the taskbar, after the others, or unpins it: the `taskbar`
/// area read afresh, changed and written whole, as every area is. Returns
/// whether anything was written (pinning a pinned app writes nothing).
pub fn set(store: &Store, app: &AppInfo, pinned: bool) -> io::Result<bool> {
    let mut refused = None;
    let wrote = store.change(|settings| {
        let mut taskbar = Taskbar::read(settings);
        if pinned {
            taskbar.pin(&app.desktop);
        } else {
            taskbar.unpin(&app.desktop);
        }
        refused = settings.set_area(AREA, &taskbar).err();
    })?;
    refused.map_or(Ok(wrote), |err| Err(io::Error::other(err)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A Zyme app as its `.desktop` file gives it: `zyme-<slug>`.
    pub(crate) fn installed(slug: &str, name: &str, glyph: &str) -> AppInfo {
        let text = format!("[Desktop Entry]\nType=Application\nName={name}\nExec=zyme-{slug}\nX-Zyme-Glyph={glyph}\n");
        crate::apps::parse(&format!("zyme-{slug}"), &text).expect("a Zyme app")
    }

    fn window(app_id: &str, activated: bool) -> Window {
        Window { app_id: app_id.to_owned(), activated }
    }

    fn registry() -> Vec<AppInfo> {
        vec![installed("files", "Files", "Fi"), installed("look", "Look", "Lo"), installed("z", "Z", "Zz")]
    }

    /// Each cell as `glyph`, `*` for a pin, then `-` closed, `o` open or
    /// `f` focused.
    fn drawn(bar: &Bar, registry: &[AppInfo]) -> Vec<String> {
        bar.cells(registry)
            .iter()
            .map(|cell| {
                let state = if cell.focused {
                    'f'
                } else if cell.open {
                    'o'
                } else {
                    '-'
                };
                format!("{}{}{state}", cell.app.glyph, if cell.app.pinned { "*" } else { "" })
            })
            .collect()
    }

    #[test]
    fn with_no_pins_there_is_one_cell_per_app_without_the_shell() {
        let mut bar = Bar::default();
        bar.set_windows(vec![
            window("foot", false),
            window(SHELL_ID, false),
            window("org.gnome.Nautilus", true),
            window("", false),
            window("foot", false),
        ]);
        assert_eq!(drawn(&bar, &[]), ["Foo", "Naf"]);
        assert!(drawn(&Bar::default(), &registry()).is_empty(), "nothing is pinned by default");
    }

    #[test]
    fn pins_come_first_in_the_order_pinned_open_or_not() {
        let registry = registry();
        let mut bar = Bar::default();
        assert!(bar.set_pins(vec!["zyme-z".to_owned(), "zyme-files".to_owned()]));
        assert!(!bar.set_pins(vec!["zyme-z".to_owned(), "zyme-files".to_owned()]), "the same again is no change");
        assert_eq!(drawn(&bar, &registry), ["Zz*-", "Fi*-"], "pinned, no windows");

        // Look opens, then Files: Files shows as its pin, Look after the pins.
        assert!(bar.set_windows(vec![window("zyme-look", false), window("zyme-files", true)]));
        assert_eq!(drawn(&bar, &registry), ["Zz*-", "Fi*f", "Loo"]);
        assert!(bar.pinned(&registry[0]) && !bar.pinned(&registry[1]));
    }

    #[test]
    fn a_pinned_apps_second_window_gets_an_ordinary_cell() {
        let registry = registry();
        let mut bar = Bar::default();
        bar.set_pins(vec!["zyme-files".to_owned()]);
        bar.set_windows(vec![window("zyme-files", false), window("zyme-z", false), window("zyme-files", true)]);
        assert_eq!(drawn(&bar, &registry), ["Fi*o", "Zzo", "Fif"], "the pin is the oldest; focus is on the second");
        bar.set_windows(vec![window("zyme-files", true), window("zyme-files", false), window("zyme-files", false)]);
        assert_eq!(drawn(&bar, &registry), ["Fi*f", "Fio"], "one cell for the rest, as for any app");
    }

    #[test]
    fn a_pin_whose_app_is_not_installed_is_not_shown() {
        let registry = registry();
        let mut bar = Bar::default();
        bar.set_pins(vec!["zyme-gone".to_owned(), "zyme-z".to_owned(), "zyme-z".to_owned()]);
        assert_eq!(drawn(&bar, &registry), ["Zz*-"], "and one named twice is shown once");
        // Its window, were one open, is an ordinary cell: nothing is pinned to it.
        bar.set_windows(vec![window("zyme-gone", false)]);
        assert_eq!(drawn(&bar, &registry), ["Zz*-", "Zyo"]);
    }

    #[test]
    fn a_pin_starts_its_app_or_raises_the_window_it_has() {
        let mut bar = Bar::default();
        bar.set_pins(vec!["zyme-z".to_owned()]);
        assert_eq!(bar.press("zyme-z"), Press::Start);
        bar.set_windows(vec![window("zyme-look", true)]);
        assert_eq!(bar.press("zyme-z"), Press::Start, "another app's window isn't its own");
        bar.set_windows(vec![window("zyme-look", true), window("zyme-z", false)]);
        assert_eq!(bar.press("zyme-z"), Press::Raise);
    }
}
