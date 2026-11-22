//! The Gallery page ([309], Linux only, as Gallery is): the folder Gallery
//! draws its pictures from ([347]), and one choice, Quality, how much detail
//! it draws its room with: Auto, High, Medium or Low.
//!
//! **The Pictures folder** is Gallery's `io.json` input, entry `gallery`,
//! written through `zyme_io::Config` as a rewire in Nodes would write it; an
//! open Gallery follows `io.json`, so its room re-piles by itself. The field
//! is a typed path (`~` understood), applied on Enter and when it loses focus
//! as the Pull server's is; a path that isn't a readable folder is said and
//! nothing is written. Empty unlinks the input (an empty room), which is how
//! an unlinked input shows.
//!
//! The first page that is one app's rather than the session's: the author's
//! choice for Gallery, not a rule that every app gets one (`apps/settings.md`
//! §2). A click is written at once to `settings.json`'s `"gallery"` area
//! (`zyme_settings::gallery`), read afresh so a hand edit isn't lost; Auto
//! saves as nothing. Gallery follows the file while it's open.
//!
//! Under the choice the page says what Auto picks on this computer: the
//! graphics adapter is asked for as Gallery asks for its own (the
//! high-performance one, `WGPU_BACKEND` honoured) on a thread of its own, and
//! put through the rule Gallery uses (`zyme_settings::gallery::auto`).
//! Gallery asks with its window's surface in hand, so on a machine with
//! several adapters it may land on another; what it picked is in its own F3
//! text.

use std::cell::RefCell;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use slint::ComponentHandle;
use zyme_io::{Config, Folders};
use zyme_settings::Store;
use zyme_settings::gallery::{Adapter, Kind, Level, Quality, auto, quality, set_quality};

use crate::App;

/// What Auto would pick here, and on what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked {
    pub level: Level,
    /// The adapter's name as the driver gives it.
    pub adapter: String,
}

/// Gallery's entry in `io.json`.
pub const SLUG: &str = "gallery";

/// The path typed, as an absolute one: `~` and `~/…` are `home`'s, a
/// trailing slash and `.` parts are dropped. Anything else that isn't
/// absolute is refused in words.
pub fn expand(text: &str, home: Option<&Path>) -> Result<PathBuf, String> {
    let text = text.trim();
    let path = if text == "~" || text.starts_with("~/") {
        let Some(home) = home else { return Err("There is no home folder here to read ~ as.".to_owned()) };
        home.join(text.trim_start_matches('~').trim_start_matches('/'))
    } else {
        PathBuf::from(text)
    };
    if !path.is_absolute() {
        return Err("Type the whole path, starting with / or ~.".to_owned());
    }
    Ok(path.components().filter(|part| *part != Component::CurDir).collect())
}

/// What the page shows.
#[derive(Debug)]
pub struct Page {
    store: Option<Store>,
    /// `io.json`, `None` with no config folder.
    io: Option<Config>,
    /// What `~` means, the person's home.
    home: Option<PathBuf>,
    /// Gallery's input as `io.json` has it; "" when unlinked.
    pub folder: String,
    /// A folder line's news: what was applied or why not; "" for nothing.
    pub folder_status: String,
    /// The choice as saved.
    pub quality: Quality,
    /// What Auto picks on this computer: `None` until the adapter has been
    /// asked for, `Some(None)` when there is none.
    pub picked: Option<Option<Picked>>,
    /// A save that failed; "" for nothing.
    pub status: String,
}

impl Page {
    /// The choice as stored (Auto with no store, or one that can't be read).
    pub fn new(store: Option<Store>) -> Page {
        Page::with(store, Config::open(), std::env::home_dir())
    }

    /// As [`Page::new`] with `io.json` and the home given: tests name their
    /// own.
    pub fn with(store: Option<Store>, io: Option<Config>, home: Option<PathBuf>) -> Page {
        let chosen = store.as_ref().and_then(|store| store.read().ok()).map_or(Quality::Auto, |s| quality(&s));
        let mut page = Page {
            store,
            io,
            home,
            folder: String::new(),
            folder_status: String::new(),
            quality: chosen,
            picked: None,
            status: String::new(),
        };
        page.folder = page.stored_folder();
        page
    }

    /// Gallery's input as `io.json` has it now ("" for none or no file).
    fn stored_folder(&self) -> String {
        let entries = self.io.as_ref().and_then(|io| io.read().ok());
        entries
            .and_then(|entries| entries.get(SLUG).and_then(|folders| folders.input.clone()))
            .map_or_else(String::new, |folder| folder.display().to_string())
    }

    /// What's in the field applied: Gallery's input, written to `io.json`
    /// (the entry made, with no output, if Gallery has never run; the rest
    /// of the file kept). A path that isn't a readable folder is said and
    /// nothing is written; "" unlinks. Returns whether the file changed.
    pub fn set_folder(&mut self, text: &str) -> bool {
        let folder = if text.trim().is_empty() {
            None
        } else {
            let path = match expand(text, self.home.as_deref()) {
                Ok(path) => path,
                Err(why) => {
                    self.folder_status = why;
                    return false;
                }
            };
            if std::fs::read_dir(&path).is_err() {
                self.folder_status =
                    format!("{} isn't a folder Gallery can read, so nothing was changed.", path.display());
                return false;
            }
            Some(path)
        };
        let Some(io) = &self.io else {
            self.folder_status = "Couldn't find where Zyme keeps its folders.".to_owned();
            return false;
        };
        let wrote = io.change(|entries| {
            let entry = entries.entry(SLUG.to_owned()).or_insert(Folders { input: None, output: None });
            entry.input.clone_from(&folder);
        });
        match wrote {
            Err(err) => {
                self.folder_status = format!("Couldn't save the folder: {err}");
                false
            }
            Ok(wrote) => {
                self.folder = self.stored_folder();
                self.folder_status = match (&folder, wrote) {
                    (_, false) => String::new(),
                    (Some(path), true) => format!("Gallery draws from {} now.", path.display()),
                    (None, true) => "Gallery's folder is unlinked: its room is empty.".to_owned(),
                };
                wrote
            }
        }
    }

    /// A level clicked, by its stored name: saved at once. A name that's
    /// none of the four changes nothing.
    pub fn choose(&mut self, name: &str) {
        let Some(chosen) = Quality::named(name) else { return };
        self.status.clear();
        if let Some(store) = &self.store
            && let Err(err) = store.change(|settings| set_quality(settings, chosen))
        {
            self.status = format!("Couldn't save the quality: {err}");
            return;
        }
        self.quality = chosen;
    }

    /// The line under the choice: what Auto picks here.
    pub fn auto_line(&self) -> String {
        match &self.picked {
            None => "Auto: looking at this computer's graphics…".to_owned(),
            Some(None) => "Auto: no graphics adapter was found, so Gallery decides when it opens.".to_owned(),
            Some(Some(picked)) => format!("Auto picks {} on this computer ({}).", picked.level.label(), picked.adapter),
        }
    }
}

/// wgpu's device type as Auto's rule names it (Gallery's `quality::kind`
/// maps it the same way; the rule itself is shared).
fn kind(device: wgpu::DeviceType) -> Kind {
    match device {
        wgpu::DeviceType::DiscreteGpu => Kind::Discrete,
        wgpu::DeviceType::IntegratedGpu => Kind::Integrated,
        wgpu::DeviceType::VirtualGpu => Kind::Virtual,
        wgpu::DeviceType::Cpu => Kind::Software,
        wgpu::DeviceType::Other => Kind::Unknown,
    }
}

/// What Auto would pick on the adapter Gallery would ask for. Slow (it
/// starts the graphics drivers): run it off the UI thread.
pub fn probe() -> Option<Picked> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..wgpu::RequestAdapterOptions::default()
    }))
    .ok()?;
    let info = adapter.get_info();
    let level =
        auto(&Adapter { kind: kind(info.device_type), gl: info.backend == wgpu::Backend::Gl, name: &info.name });
    Some(Picked { level, adapter: info.name })
}

/// Puts the page's state into the window.
pub fn show(app: &App, page: &Page) {
    app.set_gallery_folder(page.folder.as_str().into());
    app.set_gallery_folder_status(page.folder_status.as_str().into());
    app.set_gallery_quality(page.quality.name().into());
    app.set_gallery_auto(page.auto_line().into());
    app.set_gallery_status(page.status.as_str().into());
}

/// Wires the page's callbacks to `page`: a folder typed, a level clicked, and what Auto
/// picks here once [`probe_in_background`] has it (`gallery-probed`: the
/// level by its label, "" for no adapter, so the page's state stays on the
/// UI thread).
pub fn attach(app: &App, page: Rc<RefCell<Page>>) {
    show(app, &page.borrow());
    app.on_gallery_folder_accepted({
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        move |text| {
            let Some(app) = weak.upgrade() else { return };
            let mut page = page.borrow_mut();
            page.set_folder(&text);
            show(&app, &page);
        }
    });
    app.on_gallery_quality_chosen({
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        move |name| {
            let Some(app) = weak.upgrade() else { return };
            let mut page = page.borrow_mut();
            page.choose(&name);
            show(&app, &page);
        }
    });
    app.on_gallery_probed({
        let weak = app.as_weak();
        move |level, adapter| {
            let Some(app) = weak.upgrade() else { return };
            let mut page = page.borrow_mut();
            let level = [Level::High, Level::Medium, Level::Low].into_iter().find(|l| l.label() == level.as_str());
            page.picked = Some(level.map(|level| Picked { level, adapter: adapter.into() }));
            show(&app, &page);
        }
    });
}

/// Asks for the adapter on a thread of its own and hands what Auto picks
/// back through `gallery-probed`.
pub fn probe_in_background(app: &App) {
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let (level, adapter) =
            probe().map_or_else(Default::default, |picked| (picked.level.label().to_owned(), picked.adapter));
        let _ = weak.upgrade_in_event_loop(move |app| app.invoke_gallery_probed(level.into(), adapter.into()));
    });
}
