//! The store: `<config>/zyme/settings.json` (`~/.config` on Linux), one
//! section per area, keyed by the area's name.
//!
//! ```json
//! {
//!   "displays": { … },
//!   "network": { … },
//!   "wayfire": { "core": { "close_top_view": "<super> KEY_Q" } }
//! }
//! ```
//!
//! A missing file is the defaults: nothing saved yet. Fields this version
//! doesn't know are kept, so an older Settings never drops what a newer one
//! wrote. Every write reads the file afresh, changes what it was asked to and
//! replaces the file whole (beside, then renamed in: `zyme_io::write_whole`),
//! so a follower never sees half a file and two writers keep each other's
//! sections. Followers poll ([`Follow::refresh`]), which costs one `stat`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

/// The file's name in `<config>/zyme`.
pub const FILE: &str = "settings.json";

/// The whole file: area → its section. Kept as JSON, not as types, so what
/// no area here reads survives a write.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings {
    areas: Map<String, Value>,
}

impl Settings {
    /// Parses a file's contents. It has to be a JSON object.
    pub fn from_json(bytes: &[u8]) -> serde_json::Result<Settings> {
        Ok(Settings { areas: serde_json::from_slice(bytes)? })
    }

    /// The file's contents: pretty, sorted by area, ending in a newline.
    pub fn to_json(&self) -> Vec<u8> {
        let mut json = serde_json::to_vec_pretty(&self.areas).unwrap_or_else(|_| b"{}".to_vec());
        json.push(b'\n');
        json
    }

    /// Every area's section, as stored.
    pub fn areas(&self) -> &Map<String, Value> {
        &self.areas
    }

    /// One area's section, if it has one and it's an object.
    pub fn section(&self, area: &str) -> Option<&Map<String, Value>> {
        self.areas.get(area).and_then(Value::as_object)
    }

    /// One field of an area.
    pub fn get(&self, area: &str, key: &str) -> Option<&Value> {
        self.section(area)?.get(key)
    }

    /// Sets one field of an area, making the section if it has none (or
    /// replacing one that isn't an object). The section's other fields stay.
    pub fn set(&mut self, area: &str, key: &str, value: Value) {
        self.with_section(area, |section| {
            section.insert(key.to_owned(), value);
        });
    }

    /// Takes one field out of an area; a section left empty goes too.
    pub fn remove(&mut self, area: &str, key: &str) -> Option<Value> {
        let section = self.areas.get_mut(area)?.as_object_mut()?;
        let removed = section.remove(key);
        if section.is_empty() {
            self.areas.remove(area);
        }
        removed
    }

    /// An area read as its own type. Each field the type gives a default
    /// (`#[serde(default)]`) falls back to it; a section that can't be read
    /// as the type at all is the defaults, never an error, so a stale file
    /// degrades (`core/app-feel.md` §3.11).
    pub fn area<T: DeserializeOwned + Default>(&self, area: &str) -> T {
        self.areas.get(area).and_then(|value| T::deserialize(value).ok()).unwrap_or_default()
    }

    /// Writes an area from its own type: each field it serialises replaces
    /// the stored one, and fields the type doesn't know are kept.
    pub fn set_area<T: Serialize>(&mut self, area: &str, value: &T) -> serde_json::Result<()> {
        match serde_json::to_value(value)? {
            Value::Object(fields) => {
                self.with_section(area, |section| section.extend(fields));
                Ok(())
            }
            other => {
                self.areas.insert(area.to_owned(), other);
                Ok(())
            }
        }
    }

    /// Lets `change` edit an area's section, made if it has none (or
    /// replacing one that isn't an object).
    fn with_section(&mut self, area: &str, change: impl FnOnce(&mut Map<String, Value>)) {
        let mut section = match self.areas.remove(area) {
            Some(Value::Object(section)) => section,
            _ => Map::new(),
        };
        change(&mut section);
        self.areas.insert(area.to_owned(), Value::Object(section));
    }
}

/// The settings file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    file: PathBuf,
}

impl Store {
    /// The user's: `<config>/zyme/settings.json`. `None` where the platform
    /// has no config folder.
    pub fn open() -> Option<Store> {
        Some(Store { file: dirs::config_dir()?.join("zyme").join(FILE) })
    }

    /// A store at `file`, for tests and tools that keep one elsewhere.
    pub fn at(file: PathBuf) -> Store {
        Store { file }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The settings now. A file that isn't there is the defaults; one that
    /// can't be read or parsed is an error, so nothing writes over it blind.
    pub fn read(&self) -> io::Result<Settings> {
        match fs::read(&self.file) {
            Ok(bytes) => Settings::from_json(&bytes)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {e}", self.file.display()))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(e),
        }
    }

    /// Reads the file afresh, lets `change` edit it and, if anything
    /// changed, writes it back whole. Returns whether it wrote.
    pub fn change(&self, change: impl FnOnce(&mut Settings)) -> io::Result<bool> {
        let before = self.read()?;
        let mut settings = before.clone();
        change(&mut settings);
        if settings == before {
            return Ok(false);
        }
        self.write(&settings)?;
        Ok(true)
    }

    /// Replaces the file with `settings`: written beside, then renamed in.
    pub fn write(&self, settings: &Settings) -> io::Result<()> {
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        zyme_io::write_whole(&self.file, &settings.to_json())
    }
}

/// What a file looked like when last read, to tell whether it changed: its
/// modification time and size, and on Unix its inode, which a rename always
/// changes (two writes inside one mtime tick of the same size still differ).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    modified: Option<SystemTime>,
    len: u64,
    inode: u64,
}

impl Stamp {
    /// The file's stamp now, `None` while it's missing.
    pub fn of(file: &Path) -> Option<Stamp> {
        let meta = fs::metadata(file).ok()?;
        #[cfg(unix)]
        let inode = std::os::unix::fs::MetadataExt::ino(&meta);
        #[cfg(not(unix))]
        let inode = 0;
        Some(Stamp { modified: meta.modified().ok(), len: meta.len(), inode })
    }
}

/// The settings, kept in step with the file: what a page, or the session's
/// generator, reads.
#[derive(Debug)]
pub struct Follow {
    store: Store,
    settings: Settings,
    stamp: Option<Stamp>,
}

impl Follow {
    /// Reads the file now. One that can't be read shows the defaults until
    /// it can.
    pub fn new(store: Store) -> Follow {
        let mut follow = Follow { store, settings: Settings::default(), stamp: None };
        follow.reload();
        follow
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    /// The settings as last read.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Re-reads the file if it changed since it was last read (one `stat`
    /// when it didn't). Returns whether the settings changed.
    pub fn refresh(&mut self) -> bool {
        if Stamp::of(&self.store.file) == self.stamp {
            return false;
        }
        let before = std::mem::take(&mut self.settings);
        self.reload();
        self.settings != before
    }

    fn reload(&mut self) {
        self.stamp = Stamp::of(&self.store.file);
        self.settings = self.store.read().unwrap_or_default();
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde::Deserialize;
    use serde_json::json;

    /// A folder of its own under the system's temp folder, gone after.
    pub(crate) struct Scratch(pub PathBuf);

    impl Scratch {
        pub(crate) fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("zyme-settings-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch folder");
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn store(scratch: &Scratch) -> Store {
        Store::at(scratch.0.join("zyme").join(FILE))
    }

    #[test]
    fn a_missing_file_is_the_defaults() {
        let scratch = Scratch::new("missing");
        let store = store(&scratch);
        assert_eq!(store.read().expect("read"), Settings::default());
        assert!(!store.file().exists(), "reading writes nothing");
        assert!(!store.change(|_| {}).expect("change"), "an empty change writes nothing");
        assert!(!store.file().exists());
    }

    #[test]
    fn settings_round_trip_through_the_file() {
        let scratch = Scratch::new("round-trip");
        let store = store(&scratch);
        assert!(store.change(|s| s.set("displays", "scale", json!(1.5))).expect("write"));
        assert!(store.change(|s| s.set("network", "wifi", json!(true))).expect("write"));
        let read = store.read().expect("read");
        assert_eq!(read.get("displays", "scale"), Some(&json!(1.5)));
        assert_eq!(read.get("network", "wifi"), Some(&json!(true)));
        let again = Settings::from_json(&read.to_json()).expect("parse");
        assert_eq!(again, read);
        assert!(!store.change(|s| s.set("network", "wifi", json!(true))).expect("same"), "no change, no write");
    }

    #[test]
    fn unknown_fields_and_areas_are_kept() {
        let scratch = Scratch::new("unknown");
        let store = store(&scratch);
        fs::create_dir_all(store.file().parent().expect("dir")).expect("dir");
        fs::write(store.file(), br#"{"future": {"x": [1, 2]}, "sound": {"volume": 40, "later": "kept"}}"#)
            .expect("seed");

        #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        struct Sound {
            volume: u32,
            muted: bool,
        }
        let sound: Sound = store.read().expect("read").area("sound");
        assert_eq!(sound, Sound { volume: 40, muted: false });

        store.change(|s| s.set_area("sound", &Sound { volume: 70, muted: true }).expect("serialise")).expect("write");
        let read = store.read().expect("read");
        assert_eq!(read.get("sound", "volume"), Some(&json!(70)));
        assert_eq!(read.get("sound", "muted"), Some(&json!(true)));
        assert_eq!(read.get("sound", "later"), Some(&json!("kept")), "a field Sound doesn't know");
        assert_eq!(read.get("future", "x"), Some(&json!([1, 2])), "an area this version doesn't know");
    }

    #[test]
    fn a_section_that_cannot_be_read_as_its_type_is_the_defaults() {
        let settings = Settings::from_json(br#"{"sound": "loud"}"#).expect("parse");
        #[derive(Debug, Default, PartialEq, Deserialize)]
        struct Sound {
            volume: u32,
        }
        assert_eq!(settings.area::<Sound>("sound"), Sound::default());
        assert_eq!(settings.area::<Sound>("missing"), Sound::default());
    }

    #[test]
    fn a_broken_file_is_an_error_and_never_written_over() {
        let scratch = Scratch::new("broken");
        let store = store(&scratch);
        fs::create_dir_all(store.file().parent().expect("dir")).expect("dir");
        fs::write(store.file(), b"{ not json").expect("seed");
        assert!(store.read().is_err());
        assert!(store.change(|s| s.set("a", "b", json!(1))).is_err());
        assert_eq!(fs::read(store.file()).expect("read"), b"{ not json");
    }

    #[test]
    fn writes_are_whole_files_renamed_in() {
        let scratch = Scratch::new("atomic");
        let store = store(&scratch);
        store.change(|s| s.set("a", "b", json!(1))).expect("first");
        #[cfg(unix)]
        let inode = |path: &Path| std::os::unix::fs::MetadataExt::ino(&fs::metadata(path).expect("meta"));
        #[cfg(unix)]
        let before = inode(store.file());
        store.change(|s| s.set("a", "b", json!(2))).expect("second");
        #[cfg(unix)]
        assert_ne!(inode(store.file()), before, "a new file renamed in, not rewritten in place");
        let dir = store.file().parent().expect("dir");
        let names: Vec<String> = fs::read_dir(dir)
            .expect("list")
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec![FILE.to_owned()], "no temporary file left beside it");
    }

    #[test]
    fn removing_the_last_field_removes_the_section() {
        let mut settings = Settings::default();
        settings.set("input", "natural", json!(true));
        assert_eq!(settings.remove("input", "natural"), Some(json!(true)));
        assert!(settings.areas().is_empty());
    }

    #[test]
    fn a_follower_sees_changes_and_only_changes() {
        let scratch = Scratch::new("follow");
        let store = store(&scratch);
        let mut follow = Follow::new(store.clone());
        assert!(!follow.refresh(), "still missing");
        store.change(|s| s.set("a", "b", json!(1))).expect("write");
        assert!(follow.refresh());
        assert_eq!(follow.settings().get("a", "b"), Some(&json!(1)));
        assert!(!follow.refresh(), "nothing changed since");
        // Same size, likely the same mtime tick: the rename's new inode tells.
        store.change(|s| s.set("a", "b", json!(2))).expect("write");
        assert!(follow.refresh());
        assert_eq!(follow.settings().get("a", "b"), Some(&json!(2)));
    }
}
