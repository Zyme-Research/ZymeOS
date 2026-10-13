//! Zyme OS desktop shell: top bar, taskbar and start menu.
//!
//! The UI lives in `ui/*.slint`; this file feeds it data and handles what it
//! asks for. For now everything draws inside one ordinary window, which is
//! both the contained world's shape and the quickest way to iterate on a host.

use std::rc::Rc;
use std::time::Duration;

use slint::{Model, ModelRc, SharedString, Timer, TimerMode, VecModel};

slint::include_modules!();

struct App {
    name: &'static str,
    glyph: &'static str,
}

/// Placeholder roster, taken from `components.md`. Nothing launches yet.
const APPS: &[App] = &[
    App { name: "Brush designer", glyph: "Br" },
    App { name: "Library", glyph: "Li" },
    App { name: "Texture engine", glyph: "Tx" },
    App { name: "Time collage", glyph: "Co" },
    App { name: "The Composter", glyph: "Cp" },
    App { name: "Zyme", glyph: "Zy" },
];

fn entry(app: &App) -> AppEntry {
    AppEntry {
        name: app.name.into(),
        glyph: app.glyph.into(),
    }
}

fn matching(query: &str) -> Vec<AppEntry> {
    let query = query.to_lowercase();
    APPS.iter()
        .filter(|app| app.name.to_lowercase().contains(&query))
        .map(entry)
        .collect()
}

fn clock_text() -> SharedString {
    chrono::Local::now().format("%a %-d %b %H:%M").to_string().into()
}

fn main() -> Result<(), slint::PlatformError> {
    let desktop = Desktop::new()?;

    // Nothing is pinned: an app gets a taskbar cell when it is launched from
    // the start menu, and the cell goes when the app closes.
    let running: Rc<VecModel<AppEntry>> = Rc::new(VecModel::default());
    desktop.set_running(ModelRc::from(Rc::clone(&running)));

    let results = Rc::new(VecModel::from(matching("")));
    desktop.set_results(ModelRc::from(Rc::clone(&results)));
    desktop.on_query_changed(move |query| results.set_vec(matching(&query)));

    let weak = desktop.as_weak();
    desktop.on_launch(move |name| {
        eprintln!("zyme-shell: launch {name} (no app wired up yet)");
        let already_running = running.iter().any(|app| app.name == name);
        if !already_running && let Some(app) = APPS.iter().find(|app| name == app.name) {
            running.push(entry(app));
        }
        if let Some(desktop) = weak.upgrade() {
            desktop.set_focused(name);
        }
    });

    // With no real windows yet, focusing an app only moves the taskbar's rule.
    let weak = desktop.as_weak();
    desktop.on_activate(move |name| {
        if let Some(desktop) = weak.upgrade() {
            desktop.set_focused(name);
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
