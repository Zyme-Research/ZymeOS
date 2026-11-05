//! Settings: the one place for what belongs to the session rather than to
//! one app (`CONTEXT.md` §4.2). A sidebar of areas, one page each; a change
//! applies as it's made, written to `settings.json` (`zyme_settings::Store`)
//! and followed from there, with no OK or Apply. The pages arrive one area
//! at a time ([145]–[148]); the frame ships with About.

use std::process::ExitCode;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

mod about;

slint::include_modules!();

/// The areas in the sidebar, in order: (id, name).
const AREAS: [(&str, &str); 1] = [("about", "About")];

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("zyme-settings: {err}");
            ExitCode::FAILURE
        }
    }
}

fn rows(facts: Vec<about::Fact>) -> ModelRc<AboutRow> {
    let rows: Vec<AboutRow> = facts
        .into_iter()
        .map(|fact| AboutRow { label: fact.label.into(), value: SharedString::from(fact.value) })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

/// The window, its sidebar and the About page's labels, before anything is
/// read.
fn window() -> Result<App, slint::PlatformError> {
    let app = App::new()?;
    let areas: Vec<Area> = AREAS.iter().map(|(id, name)| Area { id: (*id).into(), name: (*name).into() }).collect();
    app.set_areas(ModelRc::new(VecModel::from(areas)));
    app.set_about(rows(about::placeholders()));
    Ok(app)
}

fn run() -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = window()?;
    // dpkg and the GPU take a moment: the page shows "…" until they're in.
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let facts = about::facts();
        let _ = weak.upgrade_in_event_loop(move |app| app.set_about(rows(facts)));
    });
    app.run()
}

#[cfg(test)]
mod tests;
