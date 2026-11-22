//! The opening page ([356]): what Deck shows on start, and where a session
//! begins and comes back to. It is Zyme Draw's `Setup.jsx`, which is that
//! app's first page as well as its setup: the input and output folders, the
//! optional card faces folder and its active set, the deck line with the
//! deck editor's door ([357], `editor`) and the way in, with no window
//! (`main.rs` and `ui/app.slint` draw it).
//!
//! The folders are `io.json`'s, Deck's own entry (`zyme_io::AppIo`), so
//! Nodes, Files and Settings see the same two folders; the card faces live
//! in Deck's settings file (`deck.json`, its `faces` key), never a config of
//! their own. Begin checks both folders as Zyme Draw's `validateFolder` does
//! and writes them only when both pass, so the next session deals from what
//! the page shows.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use zyme_io::AppIo;
use zyme_io::settings::{self, Value};

/// The key in Deck's settings file that holds the card faces.
const FACES: &str = "faces";

/// A field on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Input,
    Output,
    Faces,
}

impl Field {
    /// The window's number for it: 0, 1, 2.
    pub fn from_index(index: i32) -> Option<Field> {
        match index {
            0 => Some(Field::Input),
            1 => Some(Field::Output),
            2 => Some(Field::Faces),
            _ => None,
        }
    }

    pub fn index(self) -> i32 {
        match self {
            Field::Input => 0,
            Field::Output => 1,
            Field::Faces => 2,
        }
    }

    /// The title of the folder browser it opens.
    pub fn title(self) -> &'static str {
        match self {
            Field::Input => "Input folder",
            Field::Output => "Output folder",
            Field::Faces => "Card faces",
        }
    }
}

/// How a folder is checked: read from (input, card faces) or written to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Read,
    Write,
}

/// One set of alternate faces: a subfolder of the card faces folder, its
/// PNGs named by card id (`ghost.png`, `ghost.2.png`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Set {
    pub name: String,
    pub ids: Vec<String>,
}

/// The page's state.
#[derive(Debug, Clone, Default)]
pub struct Opening {
    /// The three fields, as typed.
    pub input: String,
    pub output: String,
    pub faces: String,
    /// What Begin found wrong with each folder, under its field.
    pub input_error: Option<String>,
    pub output_error: Option<String>,
    /// The field whose folder browser is open: every Browse waits.
    pub picking: Option<Field>,
    /// The card faces folder as stored, and the sets in it.
    pub faces_folder: Option<PathBuf>,
    pub sets: Vec<Set>,
    /// The set the faces come from; none for the built-in faces.
    pub set: Option<String>,
}

impl Opening {
    /// The page as Deck's entry in `io.json` and its settings file have it.
    pub fn new(io: Option<&AppIo>, settings: Option<&Path>) -> Opening {
        let shown = |folder: Option<&PathBuf>| folder.map_or_else(String::new, |f| f.display().to_string());
        let folders = io.map(AppIo::folders);
        let mut page = Opening {
            input: shown(folders.and_then(|f| f.input.as_ref())),
            output: shown(folders.and_then(|f| f.output.as_ref())),
            ..Opening::default()
        };
        let stored = settings.and_then(settings::read);
        let faces = stored.as_ref().and_then(|s| s.get(FACES));
        if let Some(folder) = faces.and_then(|f| f.get("folder")).and_then(Value::as_str) {
            let folder = PathBuf::from(folder);
            page.faces = folder.display().to_string();
            page.sets = sets(&folder);
            page.faces_folder = Some(folder);
        }
        // The set chosen last, if it's still there; else the built-in faces.
        let remembered = faces.and_then(|f| f.get("set")).and_then(Value::as_str);
        page.set = remembered.filter(|name| page.sets.iter().any(|set| set.name == *name)).map(str::to_owned);
        page
    }

    /// A field typed in.
    pub fn edit(&mut self, field: Field, text: String) {
        match field {
            Field::Input => self.input = text,
            Field::Output => self.output = text,
            Field::Faces => self.faces = text,
        }
    }

    /// Begin can be pressed: both folders named, no browser open.
    pub fn can_begin(&self) -> bool {
        self.picking.is_none() && !self.input.trim().is_empty() && !self.output.trim().is_empty()
    }

    /// A folder browser opens for `field`, unless one is open already.
    pub fn browse(&mut self, field: Field) -> bool {
        if self.picking.is_some() {
            return false;
        }
        self.picking = Some(field);
        true
    }

    /// The browser closed: the folder chosen goes into its field (a cancel
    /// leaves it alone), and a card faces folder is taken at once, as
    /// Zyme Draw's Browse commits it.
    pub fn picked(&mut self, chosen: Option<PathBuf>, settings: Option<&Path>, home: Option<&Path>) {
        let Some(field) = self.picking.take() else { return };
        let Some(chosen) = chosen else { return };
        self.edit(field, chosen.display().to_string());
        if field == Field::Faces {
            self.take_faces(settings, home, true);
        }
    }

    /// Begin pressed: both folders checked and, only when both pass,
    /// written to Deck's entry in `io.json` as their full paths. True when
    /// the session may begin.
    pub fn begin(&mut self, io: &mut AppIo, home: Option<&Path>) -> bool {
        if !self.can_begin() {
            return false;
        }
        let input = check(&self.input, Mode::Read, home);
        let output = check(&self.output, Mode::Write, home);
        self.input_error = input.as_ref().err().cloned();
        self.output_error = output.as_ref().err().cloned();
        let (Ok(input), Ok(output)) = (input, output) else { return false };
        if let Err(e) = io.set_input(input.clone()) {
            self.input_error = Some(format!("Unexpected error: {e}"));
            return false;
        }
        if let Err(e) = io.set_output(output.clone()) {
            self.output_error = Some(format!("Unexpected error: {e}"));
            return false;
        }
        self.input = input.display().to_string();
        self.output = output.display().to_string();
        true
    }

    /// The card faces field left (or Enter in it): a folder that can be read
    /// is stored and its sets listed; an empty or unreadable one changes
    /// nothing, and the built-in faces stand either way.
    pub fn commit_faces(&mut self, settings: Option<&Path>, home: Option<&Path>) {
        self.take_faces(settings, home, false);
    }

    /// The card faces folder taken: always after Browse, which lists its
    /// sets afresh; only when it changed when the field is left.
    fn take_faces(&mut self, settings: Option<&Path>, home: Option<&Path>, again: bool) {
        if self.faces.trim().is_empty() {
            return;
        }
        let Ok(folder) = check(&self.faces, Mode::Read, home) else { return };
        self.faces = folder.display().to_string();
        if !again && self.faces_folder.as_ref() == Some(&folder) {
            return;
        }
        self.sets = sets(&folder);
        self.faces_folder = Some(folder);
        if !self.set.as_ref().is_some_and(|name| self.sets.iter().any(|set| set.name == *name)) {
            self.set = None;
        }
        self.store(settings);
    }

    /// The active set chosen: 0 is the built-in faces, then the sets in
    /// order.
    pub fn choose_set(&mut self, index: usize, settings: Option<&Path>) {
        self.set = index.checked_sub(1).and_then(|at| self.sets.get(at)).map(|set| set.name.clone());
        self.store(settings);
    }

    fn store(&self, settings: Option<&Path>) {
        let Some(file) = settings else { return };
        let folder = self.faces_folder.as_ref().map(|folder| ("folder", Value::from(folder.display().to_string())));
        let set = self.set.as_ref().map(|set| ("set", Value::from(set.as_str())));
        let faces: Value = folder.into_iter().chain(set).collect();
        if let Err(e) = settings::store(file, FACES, Some(faces)) {
            eprintln!("zyme-deck: couldn't keep the card faces in {}: {e}", file.display());
        }
    }

    /// The folder the faces come from: the active set's, or none.
    pub fn set_folder(&self) -> Option<PathBuf> {
        let folder = self.faces_folder.as_ref()?;
        self.set.as_ref().map(|set| folder.join(set))
    }

    /// The active set's place in `set_labels`.
    pub fn set_index(&self) -> usize {
        self.set.as_ref().and_then(|name| self.sets.iter().position(|set| set.name == *name)).map_or(0, |at| at + 1)
    }

    /// What the set picker lists: the built-in faces, then each set and how
    /// many faces it holds.
    pub fn set_labels(&self) -> Vec<String> {
        std::iter::once("Built-in faces".to_owned())
            .chain(self.sets.iter().map(|set| format!("{} ({})", set.name, set.ids.len())))
            .collect()
    }

    /// A card faces folder is stored, and holds no sets yet.
    pub fn faces_empty(&self) -> bool {
        self.faces_folder.is_some() && self.sets.is_empty()
    }
}

/// What a field's placeholder suggests, Home filled in.
pub fn placeholder(field: Field, home: Option<&Path>) -> String {
    match (field, home) {
        (Field::Input, Some(home)) => format!("e.g. {}/Pictures/deck-input", home.display()),
        (Field::Input, None) => "absolute path to your input folder".to_owned(),
        (Field::Output, Some(home)) => format!("e.g. {}/Pictures/deck-output", home.display()),
        (Field::Output, None) => "absolute path to your output folder".to_owned(),
        (Field::Faces, _) => "absolute path to your card faces folder".to_owned(),
    }
}

/// A typed path as a full one: a leading `~` is Home, and a relative path
/// is taken from Home too.
pub fn resolve(text: &str, home: Option<&Path>) -> PathBuf {
    let text = text.trim();
    let from_home = |rest: &str| home.map_or_else(|| PathBuf::from(text), |home| home.join(rest));
    let path = if text == "~" {
        home.map_or_else(|| PathBuf::from(text), Path::to_path_buf)
    } else if let Some(rest) = text.strip_prefix("~/").or_else(|| text.strip_prefix("~\\")) {
        from_home(rest)
    } else {
        PathBuf::from(text)
    };
    match home {
        Some(home) if path.is_relative() => home.join(path),
        _ => path,
    }
}

/// A folder checked as Zyme Draw's `validateFolder` checks it: there, a
/// folder, and readable or writable. Its full path, or the words that say
/// what's wrong.
pub fn check(text: &str, mode: Mode, home: Option<&Path>) -> Result<PathBuf, String> {
    if text.trim().is_empty() {
        return Err("Path is required.".to_owned());
    }
    if text.trim().starts_with("http://") || text.trim().starts_with("https://") {
        return Err("This folder must be a folder on this machine, not a URL.".to_owned());
    }
    let folder = resolve(text, home);
    let refused = |e: io::Error| match e.kind() {
        io::ErrorKind::NotFound => "Folder does not exist.".to_owned(),
        io::ErrorKind::PermissionDenied if mode == Mode::Read => "Folder is not readable.".to_owned(),
        io::ErrorKind::PermissionDenied => "Folder is not writable.".to_owned(),
        _ => format!("Unexpected error: {e}"),
    };
    let meta = fs::metadata(&folder).map_err(refused)?;
    if !meta.is_dir() {
        return Err("Path exists but is not a folder.".to_owned());
    }
    match mode {
        Mode::Read => fs::read_dir(&folder).map(drop).map_err(refused)?,
        // A file written and taken away again: what the export will do.
        Mode::Write => {
            let probe = folder.join(format!(".deck-check-{}", std::process::id()));
            fs::write(&probe, b"").map_err(refused)?;
            let _ = fs::remove_file(&probe);
        }
    }
    Ok(folder)
}

/// The sets in a card faces folder: each subfolder, with the card ids its
/// PNGs are named for, both sorted. A folder that can't be read has none.
pub fn sets(folder: &Path) -> Vec<Set> {
    let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
    let mut sets: Vec<Set> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| {
            let mut ids: Vec<String> = fs::read_dir(entry.path())
                .into_iter()
                .flatten()
                .flatten()
                .map(|file| file.path())
                .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("png")))
                .filter_map(|path| path.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
                .collect();
            ids.sort();
            Set { name: entry.file_name().to_string_lossy().into_owned(), ids }
        })
        .collect();
    sets.sort_by(|a, b| a.name.cmp(&b.name));
    sets
}

#[cfg(test)]
mod tests;
