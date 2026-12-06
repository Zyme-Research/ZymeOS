//! Settings: the one place for what belongs to the session rather than to
//! one app (`CONTEXT.md` §4.2). A sidebar of areas, one page each; a change
//! applies as it's made, written to `settings.json` (`zyme_settings::Store`)
//! and followed from there, with no OK or Apply. The pages arrive one area
//! at a time ([145]–[148], [174], [193]): Displays, Network, Bluetooth, Date
//! & Time, Sound, Input and Windows & keys (Linux only: on macOS and Windows
//! the host owns the displays, the network, Bluetooth, the clock, the sound,
//! the keyboard and the window manager),
//! Background (everywhere: the shell's wallpaper in the contained world too)
//! and About; Gallery ([309], Linux only, as Gallery is), the one page
//! that is an app's own; and Updates ([464], Linux only), which runs
//! `zyme-update` when asked.
//!
//! `zyme-settings --page ID` opens on that area (`network`, `background`, an
//! id from [`AREAS`]), as Hello's welcome opens it on Network ([341]). An id
//! that isn't one opens on the first area, and says so.

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

mod about;
mod background_page;
#[cfg(target_os = "linux")]
mod bluetooth;
#[cfg(target_os = "linux")]
mod bluetooth_page;
#[cfg(target_os = "linux")]
mod datetime;
#[cfg(target_os = "linux")]
mod datetime_page;
#[cfg(target_os = "linux")]
mod display_page;
#[cfg(target_os = "linux")]
mod gallery_page;
#[cfg(target_os = "linux")]
mod input_page;
#[cfg(target_os = "linux")]
mod keys_page;
#[cfg(target_os = "linux")]
mod network;
#[cfg(target_os = "linux")]
mod network_page;
#[cfg(target_os = "linux")]
mod pull_page;
mod sheet;
#[cfg(target_os = "linux")]
mod sound;
#[cfg(target_os = "linux")]
mod sound_page;
#[cfg(target_os = "linux")]
mod update;
#[cfg(target_os = "linux")]
mod update_page;

slint::include_modules!();

/// The areas in the sidebar, in order: (id, name).
#[cfg(target_os = "linux")]
const AREAS: &[(&str, &str)] = &[
    ("displays", "Displays"),
    ("network", "Network"),
    ("bluetooth", "Bluetooth"),
    ("datetime", "Date & Time"),
    ("background", "Background & Themes"),
    ("sound", "Sound"),
    ("input", "Input"),
    ("keys", "Windows & keys"),
    ("gallery", "Gallery"),
    ("updates", "Updates"),
    ("about", "About"),
];
#[cfg(not(target_os = "linux"))]
const AREAS: &[(&str, &str)] = &[("background", "Background & Themes"), ("about", "About")];

/// Who hears that an area was opened (`area-opened`): each page that reads
/// or polls only while it's open adds itself.
#[cfg(target_os = "linux")]
#[derive(Clone, Default)]
pub struct Opened(Rc<RefCell<Vec<Hook>>>);

/// A page's part in `area-opened`: it's given the area's id.
#[cfg(target_os = "linux")]
type Hook = Rc<dyn Fn(&str)>;

#[cfg(target_os = "linux")]
impl Opened {
    /// Takes the window's `area-opened` and hands it to every page added.
    pub fn install(app: &App) -> Opened {
        let opened = Opened::default();
        let hooks = Rc::clone(&opened.0);
        app.on_area_opened(move |id| {
            let hooks: Vec<Hook> = hooks.borrow().clone();
            for hook in hooks {
                hook(&id);
            }
        });
        opened
    }

    pub fn add(&self, hook: impl Fn(&str) + 'static) {
        self.0.borrow_mut().push(Rc::new(hook));
    }
}

/// The area `--page` asks for, if any: the word after it.
fn page_asked(args: impl IntoIterator<Item = String>) -> Option<String> {
    let mut args = args.into_iter();
    args.find(|arg| arg == "--page")?;
    args.next()
}

/// An area's place in the sidebar, by its id.
fn area_index(id: &str) -> Option<usize> {
    AREAS.iter().position(|(area, _)| *area == id)
}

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
    // The theme, before the window shows and whenever it changes, by this
    // window or by hand (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    // dpkg and the GPU take a moment: the page shows "…" until they're in.
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let facts = about::facts();
        let _ = weak.upgrade_in_event_loop(move |app| app.set_about(rows(facts)));
    });
    let background = Rc::new(RefCell::new(background_page::Page::new(zyme_settings::Store::open())));
    background_page::attach(&app, background);
    #[cfg(target_os = "linux")]
    let page = {
        let opened = Opened::install(&app);
        let page = Rc::new(RefCell::new(display_page::Page::new(zyme_settings::Store::open())));
        display_page::attach(&app, Rc::clone(&page));
        display_page::read_in_background(&app, Rc::clone(&page));
        let network = Rc::new(RefCell::new(network_page::Page::default()));
        let sink = network_page::worker(&app, Rc::clone(&network), network::Nmcli::default());
        network_page::attach(&app, network, sink, &opened);
        let pull = Rc::new(RefCell::new(pull_page::Page::new(zyme_settings::Store::open())));
        pull_page::attach(&app, pull);
        let bluetooth = Rc::new(RefCell::new(bluetooth_page::Page::default()));
        let sink = bluetooth_page::worker(&app, Rc::clone(&bluetooth), bluetooth::Bluetoothctl::default());
        bluetooth_page::attach(&app, bluetooth, sink, &opened);
        let datetime = Rc::new(RefCell::new(datetime_page::Page::default()));
        let sink = datetime_page::worker(&app, Rc::clone(&datetime), datetime::Timedatectl::default());
        datetime_page::attach(&app, datetime, sink, &opened);
        let sound = Rc::new(RefCell::new(sound_page::Page::default()));
        let sink = sound_page::worker(&app, Rc::clone(&sound), sound::Wpctl::default());
        sound_page::attach(&app, sound, sink, &opened);
        let input = Rc::new(RefCell::new(input_page::Page::new(zyme_settings::Store::open())));
        input_page::attach(&app, Rc::clone(&input));
        input_page::read_in_background(&app, input);
        let keys = Rc::new(RefCell::new(keys_page::Page::new(zyme_settings::Store::open())));
        keys_page::attach(&app, keys);
        let gallery = Rc::new(RefCell::new(gallery_page::Page::new(zyme_settings::Store::open())));
        gallery_page::attach(&app, gallery);
        gallery_page::probe_in_background(&app);
        let updates = Rc::new(RefCell::new(update_page::Page::default()));
        let sink = update_page::worker(&app, Rc::clone(&updates), update::Updater::default());
        update_page::attach(&app, updates, sink, &opened);
        page
    };
    // After every page is attached, so the one opened hears that it was.
    if let Some(id) = page_asked(std::env::args().skip(1)) {
        match area_index(&id).and_then(|index| i32::try_from(index).ok()) {
            Some(index) => app.invoke_choose(index),
            None => eprintln!("zyme-settings: no page called {id}"),
        }
    }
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
