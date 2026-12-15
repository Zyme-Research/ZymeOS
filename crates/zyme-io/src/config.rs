//! The central input/output config: `<config>/zyme/io.json`, one entry per
//! app, naming the folder it draws from and the folder its Save opens in
//! (`decisions-log.md`, 22 October 2026). The file is the only truth. An
//! app's own settings, Files and Nodes (the node graph) are views onto
//! it: each writes only its own change and follows the rest.
//!
//! ```json
//! {
//!   "promise": { "input": "/home/user/Zyme", "output": "/home/user/Promise" },
//!   "brushes": { "output": "/home/user/Brushes" }
//! }
//! ```
//!
//! An app with no image input has no `input` key. Each app adds its entry,
//! at the defaults, the first time it runs ([`Config::join`]), and only
//! then: `~/Zyme` in,
//! `~/<App>` out, in Home beside `~/Zyme` (`decisions-log.md`, 12 November
//! 2026; `~/Zyme/<App>` from 3 November). Only the defaults moved: an entry
//! already in the file, under `~/Zyme` or anywhere, is kept as it is, and
//! no folder is moved. An input left at
//! the old default, `~/Zyme/Default`, reads as `~/Zyme` and is written so
//! with the next change; the folder itself is let be.
//!
//! Either folder can be taken out of an entry ([`Watch::unset`], Nodes'
//! wire removed; `decisions-log.md`, 17 November 2026): the app is then
//! unlinked for that role, exactly as if none had been chosen. A missing
//! `input` or `output` key says nothing about what the app takes: that is
//! its declaration (what it passes to [`Config::join`], and its `.desktop`
//! file's `X-Zyme-Input` for a view that can't ask it, [`Watch::takes`]).
//! An unlinked input draws nothing ([`AppIo::input`] is `None`); an
//! unlinked output saves from Home ([`AppIo::output`]). An entry written
//! before this with no input for an app that takes one reads the same way,
//! unlinked: the file can't tell the two apart.
//!
//! A linked input that isn't on disk (trashed, renamed outside Zyme) is
//! missing: the app draws nothing and says so ([`Input::missing`],
//! [`missing_notice`]) until a new input is chosen. Nothing falls back to
//! `~/Zyme`, which isn't special: it's the starting folder, made once for a
//! new user ([`Config::make_home_for_new_user`]) and where an app's entry
//! is first written ([`Config::join`]), and replaceable like any other.
//! The wiring is kept, so putting the folder back restores it
//! (`decisions-log.md`, 10 December 2026).
//!
//! Every write reads the file afresh, changes one entry (or, for a rename,
//! the entries that point into the renamed folder) and replaces the file in
//! one rename, so a reader never sees half a file and a write by one app
//! keeps another app's entry. Readers poll: [`AppIo::refresh`] re-reads the
//! file when its modification time or size changes, which costs one `stat`.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::installed::{self, Declared};

/// One app's folders, as stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folders {
    /// Where its random draw comes from. Absent for an app with no image
    /// input, or one whose input was unlinked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<PathBuf>,
    /// Where Save and Save As open by default. Nothing is written there on
    /// the app's own. Absent when its wire was removed: Save opens in Home.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<PathBuf>,
}

/// The whole file: app slug → its folders. Sorted, so the file reads the
/// same however it was written.
pub type Entries = BTreeMap<String, Folders>;

/// The config file and the home it falls back on.
#[derive(Debug, Clone)]
pub struct Config {
    file: PathBuf,
    home: PathBuf,
}

impl Config {
    /// The user's: `<config>/zyme/io.json` (`~/.config` on Linux), with
    /// `~/Zyme` as home. `None` without a home folder.
    pub fn open() -> Option<Config> {
        Some(Config { file: dirs::config_dir()?.join("zyme").join("io.json"), home: crate::home()? })
    }

    /// A config at `file`, with `home` standing for `~/Zyme`. For tests and
    /// tools that keep one somewhere else.
    pub fn at(file: PathBuf, home: PathBuf) -> Config {
        Config { file, home }
    }

    /// `~/Zyme` (or what a test's config stands for it), where folders
    /// that belong to no one app live: Z's shape library is `shapes` in it.
    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Every input's default, written when an app first joins: `~/Zyme`
    /// itself. A missing input doesn't fall back to it.
    pub fn default_input(&self) -> PathBuf {
        self.home.clone()
    }

    /// An app's default output: `~/<App>`, its name ([`crate::app_name`])
    /// in Home beside `~/Zyme`, so `z` writes to `~/Z` (12 November 2026).
    /// A `~/Zyme` with no parent keeps it inside.
    pub fn default_output(&self, slug: &str) -> PathBuf {
        self.home.parent().unwrap_or(&self.home).join(crate::app_name(slug))
    }

    /// The folders an input walk leaves out ([`crate::images`]): every
    /// app's output as the file has it (set inside `~/Zyme` by hand or left
    /// there from before 12 November), and Z's shape library, so `~/Zyme`
    /// as an input never draws results back in. A file that can't be read
    /// leaves only the shapes.
    pub fn skipped(&self) -> Vec<PathBuf> {
        let mut skipped: Vec<PathBuf> =
            self.read().unwrap_or_default().into_values().filter_map(|folders| folders.output).collect();
        skipped.push(self.home.join(crate::SHAPES));
        skipped.sort();
        skipped.dedup();
        skipped
    }

    /// An app's entry at the defaults.
    pub fn defaults(&self, slug: &str, takes_input: bool) -> Folders {
        Folders { input: takes_input.then(|| self.default_input()), output: Some(self.default_output(slug)) }
    }

    /// Every entry. A file that isn't there yet holds none; one that can't
    /// be read or parsed is an error, so nothing writes over it blind.
    pub fn read(&self) -> io::Result<Entries> {
        let mut entries = self.read_stored()?;
        self.retire_default(&mut entries);
        Ok(entries)
    }

    /// The entries exactly as the file has them.
    fn read_stored(&self) -> io::Result<Entries> {
        match fs::read(&self.file) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {e}", self.file.display()))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Entries::new()),
            Err(e) => Err(e),
        }
    }

    /// An input that is exactly the old default, `~/Zyme/Default`, becomes
    /// `~/Zyme` (3 November 2026). Nothing is moved.
    fn retire_default(&self, entries: &mut Entries) {
        let old = self.home.join("Default");
        for folders in entries.values_mut() {
            if folders.input.as_ref() == Some(&old) {
                folders.input = Some(self.home.clone());
            }
        }
    }

    /// Reads the file, lets `change` edit the entries and, if it changed
    /// anything, writes it back: beside, then renamed in. Returns whether it
    /// wrote. An old default input retired on reading is written so too.
    pub fn change(&self, change: impl FnOnce(&mut Entries)) -> io::Result<bool> {
        let before = self.read_stored()?;
        let mut entries = before.clone();
        self.retire_default(&mut entries);
        change(&mut entries);
        if entries == before {
            return Ok(false);
        }
        self.write(&entries)?;
        Ok(true)
    }

    fn write(&self, entries: &Entries) -> io::Result<()> {
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut json = serde_json::to_vec_pretty(entries).map_err(io::Error::other)?;
        json.push(b'\n');
        // Named per process, so two apps writing at once can't share one.
        let name = self.file.file_name().map_or_else(|| "io.json".into(), |n| n.to_string_lossy().into_owned());
        let beside = self.file.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
        fs::write(&beside, json)?;
        fs::rename(&beside, &self.file).inspect_err(|_| {
            let _ = fs::remove_file(&beside);
        })
    }

    /// The app `slug` joins: its entry is added at the defaults if it has
    /// none, and the default folders are made if they're missing. An entry
    /// already there is kept as it is, a folder taken out of it included
    /// (17 November 2026; before, a missing input was put back on every
    /// start). `takes_input` is the app's declaration. A file that can't be
    /// read leaves the app on the defaults, unwritten, and is the error.
    ///
    /// The default input, `~/Zyme`, is made only when this writes the
    /// entry: an entry already there whose input is missing stays missing
    /// (10 December 2026).
    pub fn join(&self, slug: &str, takes_input: bool) -> (AppIo, Option<io::Error>) {
        self.join_with(slug, takes_input, self.defaults(slug, takes_input))
    }

    /// [`Config::join`], with the entry a new app gets given: for an app
    /// whose entry isn't the usual defaults (Orb and Brushes draw from
    /// `~/Zyme` and write no output folder).
    pub fn join_with(&self, slug: &str, takes_input: bool, defaults: Folders) -> (AppIo, Option<io::Error>) {
        let mut added = false;
        let joined = self.change(|entries| {
            entries.entry(slug.to_owned()).or_insert_with(|| {
                added = true;
                defaults.clone()
            });
        });
        let mut app =
            AppIo { config: self.clone(), slug: slug.to_owned(), takes_input, folders: defaults, stamp: None };
        let error = joined.err().or_else(|| app.reload().err());
        // The default input is made with the entry that names it; a default
        // output is made, a chosen one is let be.
        let mut made = Vec::new();
        if added && app.folders.input.as_deref() == Some(self.home()) {
            made.push(self.default_input());
        }
        let default_output = self.default_output(slug);
        if app.folders.output.as_ref() == Some(&default_output) {
            made.push(default_output);
        }
        let error = error.or_else(|| made.iter().find_map(|dir| fs::create_dir_all(dir).err()));
        (app, error)
    }

    /// Makes `~/Zyme` (or what a test's config stands for it) for a new
    /// user, one with no io.json yet, so pictures can be put in it before
    /// any app is opened. For anyone else it does nothing: a `~/Zyme` they
    /// trashed or replaced stays so. Returns whether it made the folder.
    /// The session calls it at start (10 December 2026; every login before).
    pub fn make_home_for_new_user(&self) -> io::Result<bool> {
        if self.file.exists() || self.home.is_dir() {
            return Ok(false);
        }
        fs::create_dir_all(&self.home)?;
        Ok(true)
    }

    /// A folder at `from` is now at `to` (renamed or moved inside Zyme):
    /// every entry that points at it or inside it follows. Writes only if
    /// one did. Returns whether any did.
    pub fn follow_rename(&self, from: &Path, to: &Path) -> io::Result<bool> {
        if !self.file.exists() {
            return Ok(false);
        }
        self.change(|entries| {
            for folders in entries.values_mut() {
                for path in folders.input.iter_mut().chain(folders.output.iter_mut()) {
                    if let Ok(rest) = path.strip_prefix(from) {
                        *path = if rest.as_os_str().is_empty() { to.to_owned() } else { to.join(rest) };
                    }
                }
            }
        })
    }
}

/// A folder renamed or moved by `zyme_files::ops` (Files, the
/// desktop): the user's config follows it. A failure is said on stderr; the
/// rename itself has happened.
pub fn follow_rename(from: &Path, to: &Path) {
    if let Some(config) = Config::open()
        && let Err(e) = config.follow_rename(from, to)
    {
        eprintln!("zyme-io: couldn't follow {} to {} in {}: {e}", from.display(), to.display(), config.file.display());
    }
}

/// What the file looked like when last read, to tell whether it changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: Option<SystemTime>,
    len: u64,
}

fn stamp(file: &Path) -> Option<Stamp> {
    fs::metadata(file).ok().map(|meta| Stamp { modified: meta.modified().ok(), len: meta.len() })
}

/// The input to draw from now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    /// The folder chosen, as io.json names it.
    pub folder: PathBuf,
    /// Whether it isn't a folder on disk now: the app draws nothing and
    /// says so ([`missing_notice`]) until it's back or another is chosen.
    pub missing: bool,
}

/// What an app says while its input is missing, `shown` being the folder
/// as the app writes paths (`~` for Home): one wording for every app.
pub fn missing_notice(shown: &str) -> String {
    format!("{shown} is missing. Choose an input in Files.")
}

/// What Files and Nodes say when `app`'s input and output are the same
/// folder, or one is inside the other: allowed, but the app will see its own
/// results. `shown` writes a folder as the app writes paths. `None` when
/// either is unset or they're apart.
pub fn overlap_notice(app: &str, folders: &Folders, shown: impl Fn(&Path) -> String) -> Option<String> {
    let (input, output) = (folders.input.as_deref()?, folders.output.as_deref()?);
    if input == output {
        Some(format!("{app}'s input and output are both {}.", shown(input)))
    } else if output.starts_with(input) {
        Some(format!("{app}'s output {} is inside its input {}.", shown(output), shown(input)))
    } else if input.starts_with(output) {
        Some(format!("{app}'s input {} is inside its output {}.", shown(input), shown(output)))
    } else {
        None
    }
}

/// One app's view of its entry, kept in step with the file.
#[derive(Debug)]
pub struct AppIo {
    config: Config,
    slug: String,
    /// What the app declared on joining: whether it draws from an input,
    /// set or not.
    takes_input: bool,
    folders: Folders,
    stamp: Option<Stamp>,
}

impl AppIo {
    /// Its folders as set, whether or not they exist.
    pub fn folders(&self) -> &Folders {
        &self.folders
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Whether the app draws from an input, as it declared on joining:
    /// true for one whose input is unlinked too, so its settings show the
    /// input as not set rather than not at all.
    pub fn takes_input(&self) -> bool {
        self.takes_input
    }

    /// Re-reads the file if it changed since it was last read. Returns
    /// whether this app's folders changed. A file gone, or one that can't
    /// be read, leaves them as they were.
    pub fn refresh(&mut self) -> bool {
        if stamp(&self.config.file) == self.stamp {
            return false;
        }
        let before = self.folders.clone();
        let _ = self.reload();
        self.folders != before
    }

    fn reload(&mut self) -> io::Result<()> {
        self.stamp = stamp(&self.config.file);
        // An entry gone from the file (taken out by hand) leaves the app on
        // what it last read.
        if let Some(folders) = self.config.read()?.remove(&self.slug) {
            self.folders = folders;
        }
        Ok(())
    }

    /// The input folder, and whether it's missing. A missing one draws
    /// nothing: there's no fallback, and nothing is made (10 December
    /// 2026). The setting is kept, so it comes back with the folder.
    /// `None` for an app with no input, and for one whose input is
    /// unlinked: it draws nothing either.
    pub fn input(&self) -> Option<Input> {
        let chosen = self.folders.input.as_ref()?;
        Some(Input { folder: chosen.clone(), missing: !chosen.is_dir() })
    }

    /// Where Save opens: the output folder, or the home folder when it's
    /// missing or unlinked.
    pub fn output(&self) -> PathBuf {
        match &self.folders.output {
            Some(output) if output.is_dir() => output.clone(),
            output => std::env::home_dir().or_else(|| output.clone()).unwrap_or_else(|| self.config.home.clone()),
        }
    }

    /// Where an export writes: the output folder as set, whether or not
    /// it's there (the export makes it again), or Home when it's unlinked,
    /// as Save opens there.
    pub fn export_folder(&self) -> PathBuf {
        self.folders.output.clone().unwrap_or_else(|| self.output())
    }

    pub fn set_input(&mut self, folder: PathBuf) -> io::Result<()> {
        self.set(|folders| folders.input = Some(folder))
    }

    pub fn set_output(&mut self, folder: PathBuf) -> io::Result<()> {
        self.set(|folders| folders.output = Some(folder))
    }

    /// Changes this app's entry, and only it, in the file.
    fn set(&mut self, change: impl FnOnce(&mut Folders)) -> io::Result<()> {
        let mut folders = self.folders.clone();
        change(&mut folders);
        let slug = &self.slug;
        self.config.change(|entries| {
            entries.insert(slug.clone(), folders.clone());
        })?;
        self.folders = folders;
        self.stamp = stamp(&self.config.file);
        Ok(())
    }
}

/// Every app's entry, kept in step with the file: the view a tool that
/// shows the whole config (Files' badges, Nodes) reads. It
/// writes one field of one app's entry at a time, read afresh, so whatever
/// else changed meanwhile is kept.
#[derive(Debug)]
pub struct Watch {
    config: Config,
    entries: Entries,
    stamp: Option<Stamp>,
    /// The installed apps' declarations: which take an input, whether or
    /// not their entry has one now.
    declared: Vec<Declared>,
}

/// Which of an app's folders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Input,
    Output,
}

impl Role {
    /// "input" or "output", as messages say it.
    pub fn name(self) -> &'static str {
        match self {
            Role::Input => "input",
            Role::Output => "output",
        }
    }
}

impl Watch {
    /// Reads the file now, and the installed apps' declarations
    /// ([`installed::declared`]). A file that's missing or can't be read
    /// shows no entries until it can.
    pub fn new(config: Config) -> Watch {
        Watch::declaring(config, installed::declared())
    }

    /// As [`Watch::new`], with the declarations given: Nodes reads them
    /// once itself, and tests name their own.
    pub fn declaring(config: Config, declared: Vec<Declared>) -> Watch {
        let mut watch = Watch { config, entries: Entries::new(), stamp: None, declared };
        watch.reload();
        watch
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Every app's folders, as last read.
    pub fn entries(&self) -> &Entries {
        &self.entries
    }

    /// Re-reads the file if it changed since it was last read (one `stat`
    /// when it didn't). Returns whether any entry changed.
    pub fn refresh(&mut self) -> bool {
        if stamp(&self.config.file) == self.stamp {
            return false;
        }
        let before = std::mem::take(&mut self.entries);
        self.reload();
        self.entries != before
    }

    /// A file that's gone holds no entries; one that can't be parsed keeps
    /// what was last read.
    fn reload(&mut self) {
        self.stamp = stamp(&self.config.file);
        match self.config.read() {
            Ok(entries) => self.entries = entries,
            Err(e) => eprintln!("zyme-io: {e}"),
        }
    }

    /// Whether app `slug` has a `role` to set, linked or not: an output
    /// for every app in the file (joining always gives one), an input for
    /// one whose entry has an input or whose `.desktop` file declares one
    /// (an unlinked input is still the app's). Never for an app with no
    /// entry: only the app itself joins.
    pub fn takes(&self, slug: &str, role: Role) -> bool {
        let Some(folders) = self.entries.get(slug) else { return false };
        match role {
            Role::Input => folders.input.is_some() || self.declared.iter().any(|app| app.slug == slug && app.input),
            Role::Output => true,
        }
    }

    /// Points app `slug`'s input or output at `folder`, and changes nothing
    /// else; an unlinked one is linked again. An app with no entry, or an
    /// input for an app that takes none ([`Watch::takes`]), is refused:
    /// only the app itself says what it takes.
    pub fn set(&mut self, slug: &str, role: Role, folder: PathBuf) -> io::Result<()> {
        let takes_input = self.takes(slug, Role::Input);
        let mut found = false;
        self.config.change(|entries| {
            let Some(folders) = entries.get_mut(slug) else { return };
            match role {
                Role::Input if folders.input.is_some() || takes_input => folders.input = Some(folder),
                Role::Input => return,
                Role::Output => folders.output = Some(folder),
            }
            found = true;
        })?;
        if !found {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("{slug} has no {} folder to set", role.name()),
            ));
        }
        self.reload();
        Ok(())
    }

    /// Takes app `slug`'s input or output out of its entry: the app is
    /// unlinked for that role, as if none had been chosen, and changes
    /// nothing else (Nodes' wire removed). An app with no entry has
    /// nothing written to take out, and is refused.
    pub fn unset(&mut self, slug: &str, role: Role) -> io::Result<()> {
        let mut found = false;
        self.config.change(|entries| {
            let Some(folders) = entries.get_mut(slug) else { return };
            match role {
                Role::Input => folders.input = None,
                Role::Output => folders.output = None,
            }
            found = true;
        })?;
        if !found {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("{slug} isn't in {}", self.config.file.display()),
            ));
        }
        self.reload();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> (Config, PathBuf) {
        let dir = std::env::temp_dir().join(format!("zyme-io-config-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        (Config::at(dir.join("config/zyme/io.json"), dir.join("Zyme")), dir)
    }

    fn joined(config: &Config, slug: &str, takes_input: bool) -> AppIo {
        let (app, error) = config.join(slug, takes_input);
        assert!(error.is_none(), "{error:?}");
        app
    }

    #[test]
    fn a_new_app_gets_the_defaults_and_its_folders() {
        let (config, dir) = scratch("defaults");
        let app = joined(&config, "promise", true);
        let expected = Folders { input: Some(dir.join("Zyme")), output: Some(dir.join("Promise")) };
        assert_eq!(app.folders(), &expected);
        assert_eq!(config.read().expect("read").get("promise"), Some(&expected));
        assert!(dir.join("Zyme").is_dir());
        assert!(dir.join("Promise").is_dir(), "the output is in Home, beside ~/Zyme");
        assert!(!dir.join("Zyme/Promise").exists());
        assert_eq!(app.input(), Some(Input { folder: dir.join("Zyme"), missing: false }));
        assert_eq!(app.output(), dir.join("Promise"));

        // No image input: no input key.
        joined(&config, "brushes", false);
        let text = fs::read_to_string(config.file()).expect("file");
        let json: serde_json::Value = serde_json::from_str(&text).expect("json");
        assert!(json["brushes"].get("input").is_none());
        assert_eq!(json["brushes"]["output"], dir.join("Brushes").to_string_lossy().as_ref());
    }

    #[test]
    fn joining_again_keeps_what_was_chosen() {
        let (config, dir) = scratch("again");
        let mut app = joined(&config, "promise", true);
        app.set_input(dir.join("mine")).expect("set");
        let again = joined(&config, "promise", true);
        assert_eq!(again.folders().input, Some(dir.join("mine")));
    }

    #[test]
    fn an_unlinked_input_stays_unlinked_and_draws_nothing() {
        let (config, dir) = scratch("unlinked-input");
        joined(&config, "z", true);
        let mut watch = Watch::declaring(config.clone(), Vec::new());
        watch.unset("z", Role::Input).expect("unset");
        let text = fs::read_to_string(config.file()).expect("file");
        let json: serde_json::Value = serde_json::from_str(&text).expect("json");
        assert!(json["z"].get("input").is_none(), "taken out of the entry");
        assert_eq!(json["z"]["output"], dir.join("Z").to_string_lossy().as_ref(), "the output is let be");

        // Started again: the join doesn't put it back.
        let mut z = joined(&config, "z", true);
        assert_eq!(z.folders().input, None);
        assert!(z.takes_input(), "still an app that takes one");
        assert_eq!(z.input(), None, "nothing to draw from");
        assert_eq!(config.read().expect("read")["z"].input, None);

        // Set again from its own settings.
        z.set_input(dir.join("Zyme")).expect("set");
        assert_eq!(config.read().expect("read")["z"].input, Some(dir.join("Zyme")));
    }

    #[test]
    fn an_unlinked_output_saves_from_home_and_can_be_set_again() {
        let (config, dir) = scratch("unlinked-output");
        let mut promise = joined(&config, "promise", true);
        let mut watch = Watch::declaring(config.clone(), Vec::new());
        watch.unset("promise", Role::Output).expect("unset");
        assert!(promise.refresh());
        assert_eq!(promise.folders().output, None);
        assert_eq!(Some(promise.output()), std::env::home_dir(), "Save opens in Home");
        assert_eq!(Some(promise.export_folder()), std::env::home_dir());
        assert_eq!(promise.folders().input, Some(dir.join("Zyme")), "the input is let be");
        assert!(!config.skipped().contains(&dir.join("Promise")), "no output, nothing skipped for it");

        // Joining again keeps it unlinked; no default output is made.
        fs::remove_dir_all(dir.join("Promise")).expect("remove");
        let again = joined(&config, "promise", true);
        assert_eq!(again.folders().output, None);
        assert!(!dir.join("Promise").exists());

        // Linked again, from Files' or Nodes' side.
        assert!(watch.takes("promise", Role::Output));
        watch.set("promise", Role::Output, dir.join("Prints")).expect("set");
        assert!(promise.refresh());
        assert_eq!(promise.folders().output, Some(dir.join("Prints")));
        assert_eq!(promise.export_folder(), dir.join("Prints"));
    }

    #[test]
    fn an_unlinked_input_is_set_again_through_its_declaration() {
        let (config, dir) = scratch("relink");
        joined(&config, "z", true);
        let declared = vec![Declared { slug: "z".into(), input: true, output: true }];
        let mut watch = Watch::declaring(config.clone(), declared);
        watch.unset("z", Role::Input).expect("unset");
        assert!(watch.takes("z", Role::Input), "declared, though its entry has none");
        watch.set("z", Role::Input, dir.join("Refs")).expect("set again");
        assert_eq!(config.read().expect("read")["z"].input, Some(dir.join("Refs")));

        // Without the declaration, the file alone can't say it takes one.
        let mut blind = Watch::declaring(config.clone(), Vec::new());
        blind.unset("z", Role::Input).expect("unset");
        assert!(!blind.takes("z", Role::Input));
        assert!(blind.set("z", Role::Input, dir.join("Refs")).is_err());
        // Nothing to take out of an app with no entry.
        assert!(blind.unset("nobody", Role::Output).is_err());
    }

    #[test]
    fn a_write_changes_one_entry_and_keeps_the_others() {
        let (config, dir) = scratch("entries");
        let mut promise = joined(&config, "promise", true);
        let mut other = joined(&config, "other", true);
        other.set_output(dir.join("elsewhere")).expect("other");
        // Promise's view is stale; its write must not undo the other's.
        promise.set_input(dir.join("refs")).expect("promise");
        let entries = config.read().expect("read");
        assert_eq!(entries["other"].output, Some(dir.join("elsewhere")));
        assert_eq!(entries["promise"].input, Some(dir.join("refs")));
        assert_eq!(entries.len(), 2);
        // Replaced whole: nothing left beside it.
        let left: Vec<_> = fs::read_dir(config.file().parent().expect("dir")).expect("list").collect();
        assert_eq!(left.len(), 1);
    }

    #[test]
    fn a_change_elsewhere_is_seen_on_refresh() {
        let (config, dir) = scratch("refresh");
        let mut promise = joined(&config, "promise", true);
        assert!(!promise.refresh());
        let mut elsewhere = joined(&config, "promise", true);
        elsewhere.set_input(dir.join("new")).expect("set");
        assert!(promise.refresh());
        assert_eq!(promise.folders().input, Some(dir.join("new")));
    }

    #[test]
    fn renames_follow_into_every_entry() {
        let (config, dir) = scratch("rename");
        let mut promise = joined(&config, "promise", true);
        promise.set_input(dir.join("Zyme/Refs/faces")).expect("set");
        let mut other = joined(&config, "other", true);
        other.set_input(dir.join("Zyme/Refs")).expect("set");
        other.set_output(dir.join("Zyme/Refsy")).expect("set");

        assert!(config.follow_rename(&dir.join("Zyme/Refs"), &dir.join("Zyme/Old/Refs")).expect("follow"));
        let entries = config.read().expect("read");
        assert_eq!(entries["promise"].input, Some(dir.join("Zyme/Old/Refs/faces")));
        assert_eq!(entries["other"].input, Some(dir.join("Zyme/Old/Refs")));
        assert_eq!(entries["other"].output, Some(dir.join("Zyme/Refsy")), "a name that only starts the same stays");
        assert_eq!(entries["promise"].output, Some(dir.join("Promise")));
        assert!(!config.follow_rename(&dir.join("unrelated"), &dir.join("x")).expect("follow"));

        // No file: a rename writes none.
        let (empty, _) = scratch("rename-none");
        assert!(!empty.follow_rename(Path::new("/a"), Path::new("/b")).expect("follow"));
        assert!(!empty.file().exists());
    }

    #[test]
    fn a_missing_input_is_missing_not_zyme_and_the_setting_stays() {
        let (config, dir) = scratch("missing");
        let mut app = joined(&config, "promise", true);
        let chosen = dir.join("gone");
        app.set_input(chosen.clone()).expect("set");
        app.set_output(dir.join("gone-out")).expect("set");
        fs::remove_dir_all(dir.join("Zyme")).expect("~/Zyme trashed too");
        assert_eq!(app.input(), Some(Input { folder: chosen.clone(), missing: true }));
        assert!(!dir.join("Zyme").exists(), "no fallback is made");
        assert_eq!(Some(app.output()), std::env::home_dir());
        assert_eq!(config.read().expect("read")["promise"].input, Some(chosen.clone()));

        // Joining again, as the app's next start, doesn't make ~/Zyme
        // either: the entry was already written.
        let again = joined(&config, "promise", true);
        assert_eq!(again.input(), Some(Input { folder: chosen.clone(), missing: true }));
        assert!(!dir.join("Zyme").exists());

        fs::create_dir_all(&chosen).expect("back");
        assert_eq!(app.input(), Some(Input { folder: chosen, missing: false }), "the wiring comes back with it");

        // An app with no input has none to miss.
        assert_eq!(joined(&config, "outputs-only", false).input(), None);
    }

    #[test]
    fn zyme_is_missing_like_any_input() {
        let (config, dir) = scratch("zyme-missing");
        let app = joined(&config, "z", true);
        fs::remove_dir_all(dir.join("Zyme")).expect("trashed");
        assert_eq!(app.input(), Some(Input { folder: dir.join("Zyme"), missing: true }));
        assert!(!dir.join("Zyme").exists());
        assert_eq!(missing_notice("~/Zyme"), "~/Zyme is missing. Choose an input in Files.");
    }

    #[test]
    fn an_input_and_output_that_meet_are_said_plainly() {
        let at = |input: &str, output: &str| Folders { input: Some(input.into()), output: Some(output.into()) };
        let say = |folders: &Folders| overlap_notice("Promise", folders, |path| path.display().to_string());
        assert_eq!(say(&at("/a", "/a")).as_deref(), Some("Promise's input and output are both /a."));
        assert_eq!(say(&at("/a", "/a/b")).as_deref(), Some("Promise's output /a/b is inside its input /a."));
        assert_eq!(say(&at("/a/b", "/a")).as_deref(), Some("Promise's input /a/b is inside its output /a."));
        assert_eq!(say(&at("/a", "/ab")), None, "a shared name isn't a shared folder");
        assert_eq!(say(&Folders { input: Some("/a".into()), output: None }), None);
    }

    #[test]
    fn an_entry_given_on_joining_makes_zyme_once() {
        let (config, dir) = scratch("join-with");
        let given = Folders { input: Some(dir.join("Zyme")), output: None };
        let (orb, error) = config.join_with("orb", true, given.clone());
        assert!(error.is_none(), "{error:?}");
        assert_eq!(orb.folders(), &given);
        assert!(dir.join("Zyme").is_dir(), "made with the entry that names it");
        assert!(!dir.join("Orb").exists(), "no output to make");
        fs::remove_dir_all(dir.join("Zyme")).expect("trashed");
        let (again, _) = config.join_with("orb", true, given);
        assert_eq!(again.input(), Some(Input { folder: dir.join("Zyme"), missing: true }));
        assert!(!dir.join("Zyme").exists());
    }

    #[test]
    fn zyme_is_made_for_a_new_user_only() {
        let (config, dir) = scratch("new-user");
        assert!(config.make_home_for_new_user().expect("made"));
        assert!(dir.join("Zyme").is_dir());
        joined(&config, "z", true);
        fs::remove_dir_all(dir.join("Zyme")).expect("trashed");
        assert!(!config.make_home_for_new_user().expect("not made"), "io.json exists: not a new user");
        assert!(!dir.join("Zyme").exists());
    }

    #[test]
    fn a_file_that_cannot_be_parsed_is_not_written_over() {
        let (config, _) = scratch("broken");
        fs::create_dir_all(config.file().parent().expect("dir")).expect("dir");
        fs::write(config.file(), "{ not json").expect("write");
        let (app, error) = config.join("promise", true);
        assert!(error.is_some());
        assert_eq!(app.folders(), &config.defaults("promise", true));
        assert_eq!(fs::read_to_string(config.file()).expect("read"), "{ not json");
    }

    #[test]
    fn a_watch_sees_every_entry_and_writes_only_its_change() {
        let (config, dir) = scratch("watch");
        let mut watch = Watch::new(config.clone());
        assert!(watch.entries().is_empty());
        let mut promise = joined(&config, "promise", true);
        joined(&config, "outputs-only", false);
        assert!(watch.refresh());
        assert!(!watch.refresh());
        assert_eq!(watch.entries().len(), 2);

        watch.set("promise", Role::Input, dir.join("Zyme/Refs")).expect("set");
        assert!(promise.refresh());
        assert_eq!(promise.folders().input, Some(dir.join("Zyme/Refs")));
        assert_eq!(promise.folders().output, Some(dir.join("Promise")));
        watch.set("outputs-only", Role::Output, dir.join("Zyme/Out")).expect("set");
        assert_eq!(config.read().expect("read")["outputs-only"].output, Some(dir.join("Zyme/Out")));

        // Only the app says what it takes; an unknown app is refused.
        assert!(watch.set("outputs-only", Role::Input, dir.join("x")).is_err());
        assert!(watch.set("nobody", Role::Output, dir.join("x")).is_err());
        assert!(config.read().expect("read")["outputs-only"].input.is_none());

        // The app's own change shows in the watch.
        promise.set_input(dir.join("Zyme")).expect("back");
        assert!(watch.refresh());
        assert_eq!(watch.entries()["promise"].input, Some(dir.join("Zyme")));
    }

    #[test]
    fn no_default_folder_is_made() {
        let (config, dir) = scratch("no-default");
        joined(&config, "z", true);
        assert!(dir.join("Z").is_dir(), "outputs are named after the app");
        assert!(!dir.join("Zyme/Default").exists());
    }

    #[test]
    fn an_output_already_under_zyme_is_kept_and_nothing_is_moved() {
        let (config, dir) = scratch("kept");
        let old = dir.join("Zyme/Promise");
        fs::create_dir_all(old.join("made")).expect("old output");
        fs::write(old.join("made/a.png"), b"").expect("a picture");
        let stored = Folders { input: Some(dir.join("Zyme")), output: Some(old.clone()) };
        fs::create_dir_all(config.file().parent().expect("dir")).expect("dir");
        fs::write(
            config.file(),
            serde_json::to_vec(&Entries::from([("promise".to_owned(), stored.clone())])).expect("json"),
        )
        .expect("write");
        let promise = joined(&config, "promise", true);
        assert_eq!(promise.folders(), &stored, "an entry in the file is kept");
        assert_eq!(promise.output(), old);
        assert_eq!(config.read().expect("read")["promise"], stored);
        assert!(old.join("made/a.png").is_file(), "nothing is moved");
        assert!(!dir.join("Promise").exists(), "no default is made beside a chosen one");
        // A new app still gets the new default, and the walk skips both.
        joined(&config, "z", true);
        assert_eq!(config.read().expect("read")["z"].output, Some(dir.join("Z")));
        assert_eq!(config.skipped(), [dir.join("Z"), old, dir.join("Zyme/shapes")]);
    }

    #[test]
    fn the_old_default_input_reads_as_zyme_and_its_folder_is_let_be() {
        let (config, dir) = scratch("old-default");
        let old = dir.join("Zyme/Default");
        fs::create_dir_all(&old).expect("old folder");
        let stored = Folders { input: Some(old.clone()), output: Some(dir.join("Zyme/promise_output")) };
        fs::create_dir_all(config.file().parent().expect("dir")).expect("dir");
        fs::write(config.file(), serde_json::to_vec(&Entries::from([("promise".to_owned(), stored)])).expect("json"))
            .expect("write");
        let read = &config.read().expect("read")["promise"];
        assert_eq!(read.input, Some(dir.join("Zyme")));
        assert_eq!(read.output, Some(dir.join("Zyme/promise_output")), "outputs aren't changed");
        // Joining writes it so; the folder stays, and so does anything else.
        let app = joined(&config, "promise", true);
        assert_eq!(app.folders().input, Some(dir.join("Zyme")));
        assert!(fs::read_to_string(config.file()).expect("file").contains(&*dir.join("Zyme").to_string_lossy()));
        assert!(!fs::read_to_string(config.file()).expect("file").contains("Default"));
        assert!(old.is_dir());
        // A chosen folder that only starts the same is kept.
        let mut app = app;
        app.set_input(dir.join("Zyme/Default/faces")).expect("set");
        assert_eq!(config.read().expect("read")["promise"].input, Some(dir.join("Zyme/Default/faces")));
    }

    #[test]
    fn an_input_walk_skips_every_output_and_the_shapes() {
        let (config, dir) = scratch("skipped");
        let zyme = dir.join("Zyme");
        let mut z = joined(&config, "z", true);
        let mut promise = joined(&config, "promise", true);
        // Outputs left inside ~/Zyme from before, or set there by hand.
        promise.set_output(zyme.join("Promise")).expect("set");
        z.set_output(zyme.join("Z")).expect("set");
        let mut refs = joined(&config, "refs", true);
        refs.set_output(zyme.join("refs/made")).expect("set");
        assert_eq!(
            config.skipped(),
            [zyme.join("Promise"), zyme.join("Z"), zyme.join("refs/made"), zyme.join("shapes")]
        );
        for name in [
            "mine.png",
            "Z/result.png",
            "Promise/collage.png",
            "shapes/s.png",
            "refs/a.png",
            "refs/made/b.png",
            "cutouts/fox/fox.png",
        ] {
            fs::create_dir_all(zyme.join(name).parent().expect("parent")).expect("dir");
            fs::write(zyme.join(name), b"").expect("file");
        }
        let input = z.input().expect("an input").folder;
        assert_eq!(input, zyme);
        assert_eq!(
            crate::images(&input, &config.skipped()).expect("images"),
            [zyme.join("cutouts/fox/fox.png"), zyme.join("mine.png"), zyme.join("refs/a.png")]
        );
        // Pointed at an output, an app reads it whole.
        z.set_input(zyme.join("Promise")).expect("set");
        let input = z.input().expect("an input").folder;
        assert_eq!(crate::images(&input, &config.skipped()).expect("images"), [zyme.join("Promise/collage.png")]);
    }
}
