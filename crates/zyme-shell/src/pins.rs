//! The taskbar's cells, pins first ([307]), one for each window ([391]).
//!
//! An app is pinned from the start menu's right-click and unpinned from
//! there or from its pin's; the pins are `settings.json`'s `taskbar` area
//! (`zyme_settings::taskbar`), a list of `.desktop` ids in the order
//! pinned, which the shell follows on the tick it follows the wallpaper on.
//!
//! [`Bar`] holds the pins as stored and the windows as the compositor (or,
//! with none to ask, the shell's own children) last gave them, and says
//! what the taskbar shows: the pinned apps that are installed, each its
//! bare icon or its oldest window's cell, with a cell for each of its
//! further windows directly after it; then, for each app with a window and
//! no pin, in the order its first window opened, a cell for each of its
//! windows, oldest first. Every cell with a window carries that window's
//! key, so a click raises that window and no other. A pin whose app isn't
//! installed isn't shown and stays in the list.

use std::io;

use zyme_settings::Store;
use zyme_settings::desktop::{AREA as DESKTOP, Desktop};
use zyme_settings::taskbar::{AREA, Taskbar};

use crate::apps::AppInfo;
use crate::toplevels::Window;
use crate::{AppEntry, SHELL_ID, TaskItem, entry, foreign_entry};

/// The longest hover tag, in characters, before it's shortened.
const TAG_MAX: usize = 48;
/// How much of a shortened title's start is kept; the rest of the room
/// goes to its end, where a terminal's folder is.
const TAG_HEAD: usize = 16;

/// What a click on a bare pin does: it was bare when drawn, but a window
/// of its app may have opened since.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// The app has no window here: start it, as the start menu does.
    Start,
    /// It has one now: raise that (its oldest, the pin's), rather than
    /// start a second.
    Raise(u64),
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

    /// The windows a cell can stand for: not the shell's, not nameless.
    fn windows(&self) -> impl Iterator<Item = &Window> {
        self.windows.iter().filter(|window| !window.app_id.is_empty() && window.app_id != SHELL_ID)
    }

    /// The taskbar's cells: each pin and its app's windows, then the
    /// windows no pin stands for, an app's together.
    pub fn cells(&self, registry: &[AppInfo]) -> Vec<TaskItem> {
        let pinned = self.shown(registry);
        let mut cells: Vec<TaskItem> = Vec::new();
        for app in &pinned {
            let mut own = self.windows().filter(|window| window.app_id == app.id);
            match own.next() {
                None => cells.push(TaskItem {
                    app: entry(app, true),
                    window: Default::default(),
                    tag: app.name.as_str().into(),
                    open: false,
                    focused: false,
                }),
                Some(oldest) => {
                    cells.push(cell(entry(app, true), oldest));
                    cells.extend(own.map(|window| cell(entry(app, false), window)));
                }
            }
        }
        // The other apps, in the order their first window opened.
        let mut apps: Vec<&str> = Vec::new();
        for window in self.windows() {
            let id = window.app_id.as_str();
            if !pinned.iter().any(|app| app.id == id) && !apps.contains(&id) {
                apps.push(id);
            }
        }
        for id in apps {
            let known = registry.iter().find(|app| app.id == id);
            let app = known.map_or_else(|| foreign_entry(id), |app| entry(app, false));
            cells.extend(self.windows().filter(|window| window.app_id == id).map(|window| cell(app.clone(), window)));
        }
        cells
    }

    /// A click on the bare pin of the app with this id.
    pub fn press(&self, id: &str) -> Press {
        self.windows().find(|window| window.app_id == id).map_or(Press::Start, |window| Press::Raise(window.id))
    }
}

/// The cell of one window of `app`.
fn cell(app: AppEntry, window: &Window) -> TaskItem {
    TaskItem {
        tag: tag(&window.title, &app.name).into(),
        app,
        window: window.id.to_string().into(),
        open: true,
        focused: window.activated,
    }
}

/// What the hover tag over a window's cell says: its title where the
/// compositor gives one, else its app's name. A long title keeps its start
/// and its end, the end the longer (a terminal's folder), around an
/// ellipsis.
pub fn tag(title: &str, name: &str) -> String {
    let title = title.trim();
    if title.is_empty() {
        return name.to_owned();
    }
    let count = title.chars().count();
    if count <= TAG_MAX {
        return title.to_owned();
    }
    let head: String = title.chars().take(TAG_HEAD).collect();
    let tail: String = title.chars().skip(count - (TAG_MAX - TAG_HEAD - 1)).collect();
    format!("{}…{}", head.trim_end(), tail.trim_start())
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

/// Adds `desktop_ids` to the desktop ([511]), after the others, or removes
/// them: the `desktop` area read afresh, changed and written whole, as the
/// taskbar's is. Returns whether anything was written.
pub fn set_on_desktop(store: &Store, desktop_ids: &[String], on: bool) -> io::Result<bool> {
    let mut refused = None;
    let wrote = store.change(|settings| {
        let mut desktop = Desktop::read(settings);
        for id in desktop_ids {
            if on {
                desktop.pin(id);
            } else {
                desktop.unpin(id);
            }
        }
        refused = settings.set_area(DESKTOP, &desktop).err();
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

    /// Window `id` of `app_id`, untitled.
    fn window(id: u64, app_id: &str, activated: bool) -> Window {
        Window { id, app_id: app_id.to_owned(), title: String::new(), activated }
    }

    fn registry() -> Vec<AppInfo> {
        vec![installed("files", "Files", "Fi"), installed("look", "Look", "Lo"), installed("z", "Z", "Zz")]
    }

    /// Each cell as `glyph`, `*` for a pin, then `-` closed, `o` open or
    /// `f` focused, then `#` and its window's key where it has one.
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
                let window = if cell.window.is_empty() { String::new() } else { format!("#{}", cell.window) };
                format!("{}{}{state}{window}", cell.app.glyph, if cell.app.pinned { "*" } else { "" })
            })
            .collect()
    }

    #[test]
    fn with_no_pins_there_is_one_cell_per_window_without_the_shell() {
        let mut bar = Bar::default();
        bar.set_windows(vec![
            window(1, "foot", false),
            window(2, SHELL_ID, false),
            window(3, "org.gnome.Nautilus", true),
            window(4, "", false),
            window(5, "foot", false),
        ]);
        assert_eq!(drawn(&bar, &[]), ["Foo#1", "Foo#5", "Naf#3"], "a second foot sits by the first");
        assert!(drawn(&Bar::default(), &registry()).is_empty(), "nothing is pinned by default");
    }

    #[test]
    fn two_windows_of_an_unpinned_app_are_two_cells_each_its_own() {
        let registry = registry();
        let mut bar = Bar::default();
        bar.set_windows(vec![
            window(10, "zyme-files", false),
            window(11, "zyme-z", false),
            window(12, "zyme-files", true),
        ]);
        assert_eq!(drawn(&bar, &registry), ["Fio#10", "Fif#12", "Zzo#11"], "together, in the order they opened");
        // The lit key follows the one window with focus, not its app.
        bar.set_windows(vec![
            window(10, "zyme-files", true),
            window(11, "zyme-z", false),
            window(12, "zyme-files", false),
        ]);
        assert_eq!(drawn(&bar, &registry), ["Fif#10", "Fio#12", "Zzo#11"]);
        // One closes: its cell goes, and the other keeps its window.
        bar.set_windows(vec![window(11, "zyme-z", false), window(12, "zyme-files", true)]);
        assert_eq!(drawn(&bar, &registry), ["Zzo#11", "Fif#12"], "and Z's, now the oldest, leads");
    }

    #[test]
    fn pins_come_first_in_the_order_pinned_open_or_not() {
        let registry = registry();
        let mut bar = Bar::default();
        assert!(bar.set_pins(vec!["zyme-z".to_owned(), "zyme-files".to_owned()]));
        assert!(!bar.set_pins(vec!["zyme-z".to_owned(), "zyme-files".to_owned()]), "the same again is no change");
        assert_eq!(drawn(&bar, &registry), ["Zz*-", "Fi*-"], "pinned, no windows");

        // Look opens, then Files: Files shows as its pin, Look after the pins.
        assert!(bar.set_windows(vec![window(1, "zyme-look", false), window(2, "zyme-files", true)]));
        assert_eq!(drawn(&bar, &registry), ["Zz*-", "Fi*f#2", "Loo#1"]);
        assert!(bar.pinned(&registry[0]) && !bar.pinned(&registry[1]));
    }

    #[test]
    fn a_pinned_apps_further_windows_each_get_a_cell_after_the_pin() {
        let registry = registry();
        let mut bar = Bar::default();
        bar.set_pins(vec!["zyme-files".to_owned(), "zyme-z".to_owned()]);
        bar.set_windows(vec![
            window(1, "zyme-files", false),
            window(2, "zyme-look", false),
            window(3, "zyme-files", true),
            window(4, "zyme-files", false),
        ]);
        assert_eq!(
            drawn(&bar, &registry),
            ["Fi*o#1", "Fif#3", "Fio#4", "Zz*-", "Loo#2"],
            "the pin is the oldest; each further one sits directly after it, before the next pin"
        );
        // The pin's window closes: the next oldest is the pin's.
        bar.set_windows(vec![window(3, "zyme-files", true), window(4, "zyme-files", false)]);
        assert_eq!(drawn(&bar, &registry), ["Fi*f#3", "Fio#4", "Zz*-"]);
    }

    #[test]
    fn a_pin_whose_app_is_not_installed_is_not_shown() {
        let registry = registry();
        let mut bar = Bar::default();
        bar.set_pins(vec!["zyme-gone".to_owned(), "zyme-z".to_owned(), "zyme-z".to_owned()]);
        assert_eq!(drawn(&bar, &registry), ["Zz*-"], "and one named twice is shown once");
        // Its window, were one open, is an ordinary cell: nothing is pinned to it.
        bar.set_windows(vec![window(7, "zyme-gone", false)]);
        assert_eq!(drawn(&bar, &registry), ["Zz*-", "Zyo#7"]);
    }

    #[test]
    fn a_bare_pin_starts_its_app_or_raises_a_window_opened_since() {
        let mut bar = Bar::default();
        bar.set_pins(vec!["zyme-z".to_owned()]);
        assert_eq!(bar.press("zyme-z"), Press::Start);
        bar.set_windows(vec![window(1, "zyme-look", true)]);
        assert_eq!(bar.press("zyme-z"), Press::Start, "another app's window isn't its own");
        bar.set_windows(vec![window(1, "zyme-look", true), window(5, "zyme-z", false), window(6, "zyme-z", false)]);
        assert_eq!(bar.press("zyme-z"), Press::Raise(5), "its oldest, the pin's own");
    }

    #[test]
    fn the_hover_tag_is_the_windows_title_or_its_apps_name() {
        let registry = registry();
        let mut bar = Bar::default();
        bar.set_pins(vec!["zyme-z".to_owned()]);
        let titled = |id, title: &str| Window { title: title.to_owned(), ..window(id, "zyme-files", false) };
        bar.set_windows(vec![titled(1, "Pictures"), titled(2, "  ")]);
        let tags: Vec<String> = bar.cells(&registry).iter().map(|cell| cell.tag.to_string()).collect();
        assert_eq!(tags, ["Z", "Pictures", "Files"], "a bare pin and an untitled window say the app's name");

        assert_eq!(tag("~/Zyme", "Terminal"), "~/Zyme");
        let long = "user@zyme: ~/Zyme/projects/a-rather-long-name/and/deeper/still/here";
        let short = tag(long, "Terminal");
        assert_eq!(short.chars().count(), TAG_MAX);
        assert!(short.starts_with("user@zyme: ~/Zym") && short.ends_with("/deeper/still/here"), "{short}");
        assert!(short.contains('…'));
    }
}
