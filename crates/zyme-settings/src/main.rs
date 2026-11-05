//! Settings: the one place for what belongs to the session rather than to
//! one app (`CONTEXT.md` §4.2). A sidebar of areas, one page each; a change
//! applies as it's made, written to `settings.json` (`zyme_settings::Store`)
//! and followed from there, with no OK or Apply. The pages arrive one area
//! at a time ([145]–[148]): Displays and Network (Linux only: on macOS and
//! Windows the host owns the displays and the network) and About.

use std::process::ExitCode;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

mod about;
#[cfg(target_os = "linux")]
mod display_page;
#[cfg(target_os = "linux")]
mod network;
#[cfg(target_os = "linux")]
mod network_page;

slint::include_modules!();

/// The areas in the sidebar, in order: (id, name).
#[cfg(target_os = "linux")]
const AREAS: &[(&str, &str)] = &[("displays", "Displays"), ("network", "Network"), ("about", "About")];
#[cfg(not(target_os = "linux"))]
const AREAS: &[(&str, &str)] = &[("about", "About")];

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
    #[cfg(target_os = "linux")]
    let page = {
        let page = std::rc::Rc::new(std::cell::RefCell::new(display_page::Page::new(zyme_settings::Store::open())));
        display_page::attach(&app, std::rc::Rc::clone(&page));
        display_page::read_in_background(&app, std::rc::Rc::clone(&page));
        let network = std::rc::Rc::new(std::cell::RefCell::new(network_page::Page::default()));
        let sink = network_page::worker(&app, std::rc::Rc::clone(&network), network::Nmcli::default());
        network_page::attach(&app, network, sink);
        page
    };
    let ran = app.run();
    // Closed while a display change waited for Keep: it isn't kept.
    #[cfg(target_os = "linux")]
    if let Err(err) = page.borrow_mut().cancel() {
        eprintln!("zyme-settings: displays: {err}");
    }
    ran
}

#[cfg(test)]
mod tests;
