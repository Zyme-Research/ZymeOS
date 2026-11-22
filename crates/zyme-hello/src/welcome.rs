//! The welcome ([341], #589): what Hello shows the first time a person logs
//! in, before it becomes the "this machine" page it always is.
//!
//! **First boot is once per home folder.** `settings.json` keeps
//! `"hello": { "welcomed": true }` once the welcome has been seen
//! ([`welcomed`], [`mark_welcomed`]). The session starts `zyme-hello
//! --welcome` at every login (`zyme-session`'s `wayfire.ini`,
//! `[autostart]`); with the mark there it exits before reading anything.
//! *A new account starts with no `settings.json`, so it is welcomed; the
//! live ISO starts each boot with a fresh home, so every boot is welcomed,
//! which is right for a machine a new person sat down at.* The mark is
//! written when the welcome is finished or skipped, or the window is
//! closed on it: seen once is enough.
//!
//! **The steps** are a plain list ([`STEPS`]), each a [`View`] the window
//! draws the same way: a title, a few lines, the choices to pick from (the
//! theme, the mode) and one button that starts another app ([`Launch`]):
//!
//! 1. **Theme:** the shipped themes, written as Settings writes them
//!    (`zyme_settings::theme`). Every open window follows within a tick.
//! 2. **Mode:** Floating or Tiled, written as `"mode"`
//!    (`zyme_settings::mode`), the area Settings ▸ Windows & keys writes
//!    too. The session follows it at once ([355]): Tiled loads Wayfire's
//!    tiling and tiles the windows open, Floating floats them again.
//! 3. **Network** (Linux only, as Settings' page is): `zyme-settings --page
//!    network`.
//! 4. **Pull:** `zyme-files --show-pull`, Files on `~/Zyme` with the
//!    inspector's Pull marked, because a first pull is what makes the
//!    machine useful and nothing else on a desktop works that way. *No app
//!    can point at a control in another app's window, so Files marks its
//!    own button: the person lands on the real thing, and nothing goes stale
//!    the way a picture of it would when Files changes.*
//! 5. **Tour:** the slot for a guided tour, which isn't built yet.
//!
//! The state is here, in [`Welcome`], with no Slint in it; `main` only
//! forwards presses and shows [`View`]s.

use std::io;

use zyme_settings::mode::{self, Mode, Preset};
use zyme_settings::theme::{self, THEMES, Theme};
use zyme_settings::{Settings, Store};

/// Hello's own area in `settings.json`.
pub const AREA: &str = "hello";

/// The mark, in [`AREA`]: the welcome has been seen in this home.
const WELCOMED: &str = "welcomed";

/// Whether the welcome has been seen. A file that can't be read counts as
/// seen: nothing could mark it, and a welcome at every login is worse than
/// none.
pub fn welcomed(store: &Store) -> bool {
    store.read().map_or(true, |settings| is_welcomed(&settings))
}

fn is_welcomed(settings: &Settings) -> bool {
    settings.get(AREA, WELCOMED).and_then(serde_json::Value::as_bool).unwrap_or(false)
}

/// Marks the welcome seen, keeping everything else in the file.
pub fn mark_welcomed(store: &Store) -> io::Result<()> {
    store.change(|settings| settings.set(AREA, WELCOMED, true.into())).map(|_| ())
}

/// One step of the welcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Theme,
    Mode,
    Network,
    Pull,
    Tour,
}

/// The steps, in order. The network is the host's outside Linux (as
/// Settings' Network page is Linux only).
#[cfg(target_os = "linux")]
pub const STEPS: &[Step] = &[Step::Theme, Step::Mode, Step::Network, Step::Pull, Step::Tour];
#[cfg(not(target_os = "linux"))]
pub const STEPS: &[Step] = &[Step::Theme, Step::Mode, Step::Pull, Step::Tour];

/// A program a step's button starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Launch {
    pub program: &'static str,
    pub args: &'static [&'static str],
}

impl Launch {
    /// Starts it and lets it run on; a thread reaps it when it exits.
    pub fn start(self) -> io::Result<()> {
        let mut child = std::process::Command::new(self.program).args(self.args).spawn()?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

/// One thing to pick on a step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub detail: String,
    pub active: bool,
}

/// A step as the window draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub title: &'static str,
    pub body: &'static str,
    /// A quieter line under the choices; may be empty.
    pub note: &'static str,
    pub choices: Vec<Choice>,
    /// The button's words, where the step starts another app.
    pub action: Option<&'static str>,
}

/// The welcome as it stands: which step, and what's been chosen.
#[derive(Debug)]
pub struct Welcome {
    store: Option<Store>,
    step: usize,
    theme: Theme,
    mode: Mode,
    /// What went wrong with the last choice or button, if anything.
    pub status: String,
    /// Shown at least once in this run: the mark is written on the way out.
    pub seen: bool,
}

impl Welcome {
    /// From the user's settings as they are (none where the platform has
    /// no config folder: the choices are then shown but not kept).
    pub fn new(store: Option<Store>) -> Welcome {
        let settings = store.as_ref().and_then(|store| store.read().ok()).unwrap_or_default();
        Welcome {
            store,
            step: 0,
            theme: Theme::read(&settings),
            mode: Mode::read(&settings),
            status: String::new(),
            seen: false,
        }
    }

    /// Back to the first step, as the welcome opens.
    pub fn open(&mut self) {
        self.step = 0;
        self.status.clear();
        self.seen = true;
    }

    pub fn current(&self) -> Step {
        STEPS[self.step]
    }

    /// Where it is: the step's place, from 0, and how many there are.
    pub fn place(&self) -> (usize, usize) {
        (self.step, STEPS.len())
    }

    pub fn is_last(&self) -> bool {
        self.step + 1 == STEPS.len()
    }

    /// On to the next step. `false` past the last: the welcome is over.
    pub fn next(&mut self) -> bool {
        self.status.clear();
        if self.is_last() {
            return false;
        }
        self.step += 1;
        true
    }

    pub fn back(&mut self) {
        self.status.clear();
        self.step = self.step.saturating_sub(1);
    }

    /// The welcome is over (finished, skipped or closed): marked seen.
    pub fn finish(&mut self) -> io::Result<()> {
        self.seen = false;
        match &self.store {
            Some(store) => mark_welcomed(store),
            None => Ok(()),
        }
    }

    /// The current step's choice `index` picked: the theme or the mode,
    /// written to `settings.json` at once.
    pub fn choose(&mut self, index: usize) -> io::Result<()> {
        self.status.clear();
        match self.current() {
            Step::Theme => {
                let Some(scheme) = THEMES.get(index) else { return Ok(()) };
                self.theme.choose(scheme);
                self.write(theme::AREA, &self.theme)
            }
            Step::Mode => {
                let Some(preset) = Preset::ALL.get(index) else { return Ok(()) };
                self.mode.preset = Some(*preset);
                self.write(mode::AREA, &self.mode)
            }
            Step::Network | Step::Pull | Step::Tour => Ok(()),
        }
    }

    fn write<T: serde::Serialize>(&self, area: &str, value: &T) -> io::Result<()> {
        let Some(store) = &self.store else { return Ok(()) };
        let mut failed = None;
        store.change(|settings| failed = settings.set_area(area, value).err())?;
        failed.map_or(Ok(()), |err| Err(io::Error::other(err)))
    }

    /// What the current step's button starts, if it has one.
    pub fn launch(&self) -> Option<Launch> {
        match self.current() {
            Step::Network => Some(Launch { program: "zyme-settings", args: &["--page", "network"] }),
            Step::Pull => Some(Launch { program: "zyme-files", args: &["--show-pull"] }),
            Step::Theme | Step::Mode | Step::Tour => None,
        }
    }

    /// The current step as the window draws it.
    pub fn view(&self) -> View {
        match self.current() {
            Step::Theme => View {
                title: "Pick a colour",
                body: "The ground every Zyme window, the bars and the title bars are painted on. \
                       Open windows follow at once.",
                note: "More colours, and a picture for the desktop, are in Settings ▸ Background & Themes.",
                choices: THEMES
                    .iter()
                    .enumerate()
                    .map(|(index, scheme)| Choice {
                        label: scheme.name.to_owned(),
                        detail: String::new(),
                        active: self.theme.current() == index,
                    })
                    .collect(),
                action: None,
            },
            Step::Mode => View {
                title: "Floating or tiled",
                body: "How windows sit on the screen. In either, Super+Space opens the start menu and \
                       Super+drag moves a window.",
                note: "The windows open now follow at once. Change it any time in Settings ▸ Windows & keys.",
                choices: Preset::ALL
                    .iter()
                    .map(|preset| Choice {
                        label: preset.label().to_owned(),
                        detail: match preset {
                            Preset::Floating => "Windows float where you put them.",
                            Preset::Tiled => "Each new window splits the screen with the ones open.",
                        }
                        .to_owned(),
                        active: self.mode.preset == Some(*preset),
                    })
                    .collect(),
                action: None,
            },
            Step::Network => View {
                title: "Get online",
                body: "Zyme's pictures come from a server, so the first thing it needs is a network. \
                       Settings opens on Network: join a Wi-Fi network there, or plug in a cable.",
                note: "",
                choices: Vec::new(),
                action: Some("open network settings"),
            },
            Step::Pull => View {
                title: "Pull your first pictures",
                body: "Zyme comes with no pictures of its own: you pull them from the server. Files opens \
                       on your Zyme folder with Pull marked on the right. Press pull, and new pictures land \
                       in that folder. Do it again whenever you want more.",
                note: "Pull needs the network from the step before.",
                choices: Vec::new(),
                action: Some("show me in Files"),
            },
            Step::Tour => View {
                title: "A tour is coming",
                body: "A short guided tour of Zyme will start from here. It isn't built yet.",
                note: "Hello stays in the start menu: this machine's hardware, and how each app runs on it.",
                choices: Vec::new(),
                action: None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A store in a scratch folder of its own, gone when dropped.
    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("zyme-hello-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("scratch");
            Scratch(dir)
        }

        fn store(&self) -> Store {
            Store::at(self.0.join("settings.json"))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_new_home_is_welcomed_once() {
        let scratch = Scratch::new("welcomed");
        let store = scratch.store();
        assert!(!welcomed(&store), "no settings.json: never welcomed");
        std::fs::write(store.file(), r##"{"theme": {"ground": "#0047ab"}}"##).expect("write");
        assert!(!welcomed(&store));
        mark_welcomed(&store).expect("mark");
        assert!(welcomed(&store));
        let settings = store.read().expect("read");
        assert_eq!(settings.get("theme", "ground"), Some(&serde_json::json!("#0047ab")), "the rest kept");
    }

    #[test]
    fn a_file_that_cant_be_read_counts_as_welcomed() {
        let scratch = Scratch::new("unreadable");
        let store = scratch.store();
        std::fs::write(store.file(), "not json").expect("write");
        assert!(welcomed(&store));
    }

    #[test]
    fn the_steps_run_in_order_and_end_past_the_last() {
        let mut welcome = Welcome::new(None);
        welcome.open();
        let mut seen = vec![welcome.current()];
        while welcome.next() {
            seen.push(welcome.current());
        }
        assert_eq!(seen, STEPS);
        assert_eq!(seen.first(), Some(&Step::Theme));
        assert_eq!(seen.last(), Some(&Step::Tour));
        // Pull comes right after the network, where there is one.
        let pull = seen.iter().position(|step| *step == Step::Pull).expect("pull");
        if cfg!(target_os = "linux") {
            assert_eq!(seen[pull - 1], Step::Network);
        }
        welcome.back();
        assert_eq!(welcome.place(), (STEPS.len() - 2, STEPS.len()));
        welcome.open();
        welcome.back();
        assert_eq!(welcome.place().0, 0, "nothing before the first");
    }

    #[test]
    fn the_theme_and_the_mode_are_written_as_settings_reads_them() {
        let scratch = Scratch::new("choices");
        let store = scratch.store();
        std::fs::write(store.file(), r##"{"background": {"logo": false}}"##).expect("write");
        let mut welcome = Welcome::new(Some(store.clone()));
        welcome.open();

        let names: Vec<String> = welcome.view().choices.into_iter().map(|choice| choice.label).collect();
        assert_eq!(names, ["Grey", "Research blue"]);
        assert!(welcome.view().choices[0].active, "Grey until one is chosen");
        welcome.choose(1).expect("choose");
        assert!(welcome.view().choices[1].active);
        let read = || store.read().expect("read");
        assert_eq!(Theme::read(&read()).ground(), theme::RESEARCH_BLUE.ground);
        assert_eq!(read().get("background", "logo"), Some(&serde_json::json!(false)), "the rest kept");

        welcome.next();
        assert_eq!(welcome.current(), Step::Mode);
        assert!(welcome.view().choices.iter().all(|choice| !choice.active), "nothing chosen yet");
        welcome.choose(1).expect("choose");
        assert_eq!(Mode::read(&read()).preset(), Preset::Tiled);
        assert!(welcome.view().choices[1].active);
        // Out of range: nothing.
        welcome.choose(7).expect("ignored");
        assert_eq!(Mode::read(&read()).preset(), Preset::Tiled);

        // A new welcome reads what was chosen.
        let again = Welcome::new(Some(store.clone()));
        assert_eq!(again.theme.current(), 1);
        assert_eq!(again.mode.preset(), Preset::Tiled);

        welcome.finish().expect("finish");
        assert!(welcomed(&store));
        assert!(!welcome.seen);
    }

    #[test]
    fn the_network_and_pull_buttons_open_settings_and_files() {
        let mut welcome = Welcome::new(None);
        welcome.open();
        let mut launches = Vec::new();
        loop {
            let view = welcome.view();
            assert_eq!(view.action.is_some(), welcome.launch().is_some(), "{:?}", welcome.current());
            if let Some(launch) = welcome.launch() {
                launches.push((welcome.current(), launch.program, launch.args));
            }
            if !welcome.next() {
                break;
            }
        }
        let pull = (Step::Pull, "zyme-files", &["--show-pull"][..]);
        if cfg!(target_os = "linux") {
            assert_eq!(launches, [(Step::Network, "zyme-settings", &["--page", "network"][..]), pull]);
        } else {
            assert_eq!(launches, [pull]);
        }
    }
}
