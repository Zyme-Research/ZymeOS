//! Files: Zyme's file browser, the same on every platform.
//!
//! `zyme-files [PATH]` browses. `zyme-files --pick [--title T] [--kind K]
//! [--ext png,jpg]` is the picker every app opens through
//! `zyme_app::pick_file`: it prints the chosen path and exits 0, or exits 1
//! when the person cancels. `zyme-files --pick --folder [--title T]` chooses a
//! folder instead, for `zyme_app::pick_folder`. `zyme-files --save [--title T]
//! [--name NAME] [--ext zyme] [FOLDER]` asks where to save, for
//! `zyme_app::save_file`: the browser with a name field along the bottom. It
//! prints the full path (with the extension added if the name lacks it) and
//! exits 0, or exits 1 on cancel. A name that's taken asks "Replace it?"
//! first. A bundle (`.zyme`, `.zb`) is one item there as everywhere:
//! clicking it takes its name, and it's never gone into.
//!
//! The state lives here, in [`Browser`]; the window only shows it and reports
//! what was pressed. Every action goes through [`Ctx::act`], which then pushes
//! the new state to the window.
//!
//! Cut, copy and paste go through the clipboard every Zyme process shares
//! (`zyme_files::clipboard`), so a file cut here pastes on the desktop or in
//! another window. Paste is enabled from what's on it, read again after
//! every action and once a second, so a cut made elsewhere shows.
//!
//! The open folder follows the disk on that same one-second timer: a stamp
//! of its names, kinds and times (`zyme_files::listing::Stamp`, shared with
//! the desktop and the library) is compared, and the folder is read again
//! only when it changed. The selection, the scroll position, the filter and
//! any rename or new-folder prompt stay as they are, as does a name being
//! typed in the save dialog; a file whose time changed gets a fresh
//! thumbnail.
//!
//! `zyme-files --trash` opens on the trash, which is also a place in the
//! sidebar (never while picking or saving). There the items are listed by
//! their original names, with the folder each came from and when it was
//! deleted, and the actions are the trash's own (`zyme_files::ops`): Put
//! back, Delete forever and Empty trash, the last two asked first in the
//! bottom bar, as "Replace?" is. Pasting, renaming and new folders aren't
//! offered there. The trash is followed on the same one-second timer, by
//! what it holds.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io::Write;
use std::pin::Pin;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;

use futures_core::Stream;
use slint::{Image, Model, ModelRc, SharedPixelBuffer, SharedString, Timer, TimerMode, VecModel};

use zyme_files::clipboard::{self, Clip, Clipboard, Pasted};
use zyme_files::listing::{self, Column, Entry, Stamp};
use zyme_files::ops::{self, Paste, TrashItem};
use zyme_thumbs::{self as thumbs, Thumbnailer};

slint::include_modules!();

const USAGE: &str = "usage: zyme-files [PATH]\n       zyme-files --trash\n       zyme-files --pick [--title TITLE] [--kind KIND] [--ext png,jpg] [PATH]\n       zyme-files --pick --folder [--title TITLE] [PATH]\n       zyme-files --save [--title TITLE] [--name NAME] [--ext zyme] [FOLDER]";

#[derive(Default)]
struct Options {
    start: Option<PathBuf>,
    trash: bool,
    picking: bool,
    saving: bool,
    name: Option<String>,
    folder: bool,
    title: Option<String>,
    kind: Option<String>,
    extensions: Vec<String>,
}

fn options() -> Result<Options, String> {
    let mut options = Options::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |flag: &str| {
            args.next().and_then(|v| v.into_string().ok()).ok_or_else(|| format!("{flag} needs a value"))
        };
        match arg.to_str() {
            Some("--trash") => options.trash = true,
            Some("--pick") => options.picking = true,
            Some("--save") => options.saving = true,
            Some("--name") => options.name = Some(value("--name")?),
            Some("--folder") => options.folder = true,
            Some("--title") => options.title = Some(value("--title")?),
            Some("--kind") => options.kind = Some(value("--kind")?),
            Some("--ext") => options.extensions.extend(
                value("--ext")?
                    .split(',')
                    .map(|ext| ext.trim().trim_start_matches('.').to_lowercase())
                    .filter(|ext| !ext.is_empty()),
            ),
            Some(flag) if flag.starts_with("--") => return Err(format!("unknown option {flag}")),
            _ => options.start = Some(PathBuf::from(arg)),
        }
    }
    Ok(options)
}

/// Where the browser can be: a folder, or the trash, which isn't one.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Location {
    Folder(PathBuf),
    Trash,
}

/// The sidebar: the usual folders that exist here, then the top of the
/// tree, then the trash when it's offered (browsing, where it can be listed).
fn places(trash: bool) -> Vec<(String, Location)> {
    let home = dirs::home_dir();
    let mut places: Vec<(String, Location)> =
        home.iter().map(|home| ("Home".to_owned(), Location::Folder(home.clone()))).collect();
    for (name, dir) in [
        ("Desktop", dirs::desktop_dir()),
        ("Documents", dirs::document_dir()),
        ("Downloads", dirs::download_dir()),
        ("Pictures", dirs::picture_dir()),
    ] {
        if let Some(dir) = dir
            && dir.is_dir()
            && home.as_ref() != Some(&dir)
        {
            places.push((name.to_owned(), Location::Folder(dir)));
        }
    }
    // `/`, or the drive home is on.
    let top = home.as_deref().and_then(|home| home.ancestors().last()).unwrap_or(Path::new("/"));
    places.push(("Computer".to_owned(), Location::Folder(top.to_owned())));
    if trash {
        places.push(("Trash".to_owned(), Location::Trash));
    }
    places
}

/// What the trash holds, as entries listed by their original names and
/// dated when they were deleted, and the items behind them by where each
/// is now (the entry's path).
fn read_trash() -> Result<(Vec<Entry>, HashMap<PathBuf, TrashItem>), String> {
    let mut entries = Vec::new();
    let mut items = HashMap::new();
    for item in ops::trashed()? {
        let path = ops::trashed_file(&item);
        let Some(mut entry) = listing::entry(path.clone(), item.name.to_string_lossy().into_owned()) else { continue };
        entry.modified = u64::try_from(item.time_deleted)
            .ok()
            .map(|secs| std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs));
        items.insert(path, item);
        entries.push(entry);
    }
    Ok((entries, items))
}

/// What the poll compares in the trash: which items are in it.
fn trash_stamp(items: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    let mut ids: Vec<OsString> = items.into_iter().collect();
    ids.sort();
    ids
}

/// A question asked in the bottom bar before something can't be undone.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Ask {
    /// Delete these trashed things for good.
    DeleteForever(Vec<PathBuf>),
    /// Delete everything in the trash for good.
    Empty,
}

/// What a picker is choosing.
enum Pick {
    /// A file with one of these extensions (empty: any file).
    File(Vec<String>),
    /// A folder: the selected one, or else the one that's open.
    Folder,
    /// Where to save: a name typed in this folder, ending in the extension
    /// when there is one. Only files with it are shown.
    Save(Option<String>),
}

struct Browser {
    /// The folder that's open. In the trash, the last folder there was.
    dir: PathBuf,
    /// The trash is showing instead of `dir`.
    in_trash: bool,
    /// In the trash: what each entry is, by its path.
    trashed: HashMap<PathBuf, TrashItem>,
    /// In the trash: what it held when last read, for the poll.
    trash_stamp: Vec<OsString>,
    /// Waiting on "Delete … forever?" or "Empty the trash?".
    asking: Option<Ask>,
    /// Everything in `dir`, sorted.
    entries: Vec<Entry>,
    /// What `dir` looked like when it was last read, for the poll.
    stamp: Stamp,
    /// Indices into `entries` of what the filters let through, in order.
    /// The window's rows are these.
    shown: Vec<usize>,
    selection: HashSet<PathBuf>,
    /// Where the keyboard is, and where a shift-selection starts from.
    cursor: Option<PathBuf>,
    anchor: Option<PathBuf>,
    back: Vec<Location>,
    forward: Vec<Location>,
    places: Vec<(String, Location)>,
    show_hidden: bool,
    filter: String,
    sort: Column,
    descending: bool,
    /// The clipboard shared with the desktop and other windows.
    clipboard: Clipboard,
    /// A copy or move running on its own thread.
    busy: bool,
    /// Shown in place of the selection summary until the next action.
    note: String,
    error: String,
    prompt: Prompt,
    prompt_text: String,
    /// Pick mode, and what it's choosing.
    picking: Option<Pick>,
    picked: Option<PathBuf>,
    /// Saving: a name to put in the window's name field, once. Otherwise the
    /// field is the window's alone, so the poll never disturbs typing.
    fill: Option<String>,
    /// Saving: the name the dialog opened with.
    suggested: String,
    /// Saving: a taken path, waiting on "Replace it?".
    replacing: Option<PathBuf>,
    /// The grid is showing, so this folder's images want thumbnails.
    grid: bool,
    thumbnailer: Thumbnailer,
    /// This folder's thumbnails so far, and the files that had none to give.
    thumbs: HashMap<PathBuf, Image>,
    unthumbable: HashSet<PathBuf>,
    rows: Rc<VecModel<Row>>,
    /// The rows need rebuilding, not just their selection marks.
    stale: bool,
    scroll_to_top: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Prompt {
    Closed,
    Rename,
    NewFolder,
}

impl Prompt {
    fn label(self) -> &'static str {
        match self {
            Prompt::Closed => "",
            Prompt::Rename => "rename",
            Prompt::NewFolder => "new folder",
        }
    }
}

impl Browser {
    fn new(picking: Option<Pick>, thumbnailer: Thumbnailer) -> Self {
        Browser {
            dir: PathBuf::new(),
            in_trash: false,
            trashed: HashMap::new(),
            trash_stamp: Vec::new(),
            asking: None,
            entries: Vec::new(),
            stamp: Stamp::default(),
            shown: Vec::new(),
            selection: HashSet::new(),
            cursor: None,
            anchor: None,
            back: Vec::new(),
            forward: Vec::new(),
            places: places(picking.is_none() && ops::TRASH_LISTS),
            show_hidden: false,
            filter: String::new(),
            sort: Column::Name,
            descending: false,
            clipboard: Clipboard::user(),
            busy: false,
            note: String::new(),
            error: String::new(),
            prompt: Prompt::Closed,
            prompt_text: String::new(),
            picking,
            picked: None,
            fill: None,
            suggested: String::new(),
            replacing: None,
            grid: false,
            thumbnailer,
            thumbs: HashMap::new(),
            unthumbable: HashSet::new(),
            rows: Rc::new(VecModel::default()),
            stale: true,
            scroll_to_top: true,
        }
    }

    fn path(&self, index: usize) -> Option<&Path> {
        self.shown.get(index).map(|&i| self.entries[i].path.as_path())
    }

    fn entry(&self, path: &Path) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.path == path)
    }

    fn index_of(&self, path: &Path) -> Option<usize> {
        self.shown.iter().position(|&i| self.entries[i].path == path)
    }

    fn pickable(&self, entry: &Entry) -> bool {
        match &self.picking {
            Some(Pick::File(extensions)) => !entry.dir && (extensions.is_empty() || extensions.contains(&entry.kind)),
            Some(Pick::Folder) => entry.dir,
            Some(Pick::Save(ext)) => !entry.dir && ext.as_ref().is_none_or(|ext| entry.kind == *ext),
            None => false,
        }
    }

    /// Goes to `dir`. On failure nothing changes but the error.
    fn open_dir(&mut self, dir: &Path, remember: bool) -> bool {
        // Before the read, so a change made during it shows at the next poll.
        let stamp = Stamp::of(dir, self.show_hidden);
        let entries = match listing::read(dir) {
            Ok(entries) => entries,
            Err(err) => {
                self.error = ops::describe(dir, &err);
                return false;
            }
        };
        if remember && (self.in_trash || (!self.dir.as_os_str().is_empty() && self.dir != dir)) {
            self.back.push(self.here());
            self.forward.clear();
        }
        self.dir = dir.to_owned();
        self.in_trash = false;
        self.trashed.clear();
        self.entries = entries;
        self.stamp = stamp;
        self.opened();
        true
    }

    /// Goes to the trash. On failure (it can't be read, or listed at all
    /// on this platform) nothing changes but the error.
    fn open_trash(&mut self, remember: bool) -> bool {
        let (entries, trashed) = match read_trash() {
            Ok(read) => read,
            Err(err) => {
                self.error = err;
                return false;
            }
        };
        if remember && !self.in_trash && !self.dir.as_os_str().is_empty() {
            self.back.push(self.here());
            self.forward.clear();
        }
        self.in_trash = true;
        self.trash_stamp = trash_stamp(trashed.values().map(|item| item.id.clone()));
        self.trashed = trashed;
        self.entries = entries;
        self.opened();
        true
    }

    /// Where the browser is now.
    fn here(&self) -> Location {
        if self.in_trash { Location::Trash } else { Location::Folder(self.dir.clone()) }
    }

    fn go_to(&mut self, to: &Location, remember: bool) -> bool {
        match to {
            Location::Folder(dir) => self.open_dir(dir, remember),
            Location::Trash => self.open_trash(remember),
        }
    }

    /// A new listing is showing: nothing from the last one carries over.
    fn opened(&mut self) {
        self.thumbs.clear();
        self.unthumbable.clear();
        self.filter.clear();
        self.selection.clear();
        self.cursor = None;
        self.anchor = None;
        self.prompt = Prompt::Closed;
        self.replacing = None;
        self.asking = None;
        self.scroll_to_top = true;
        self.arrange();
    }

    /// Reads the folder again, keeping the selection where it still exists,
    /// or selecting `select` instead when given.
    fn reload(&mut self, select: Option<Vec<PathBuf>>) {
        if self.in_trash {
            match read_trash() {
                Ok((entries, trashed)) => {
                    self.trash_stamp = trash_stamp(trashed.values().map(|item| item.id.clone()));
                    self.entries = entries;
                    self.trashed = trashed;
                }
                Err(err) => self.error = err,
            }
        } else {
            self.stamp = Stamp::of(&self.dir, self.show_hidden);
            match listing::read(&self.dir) {
                Ok(entries) => self.entries = entries,
                Err(err) => self.error = ops::describe(&self.dir, &err),
            }
        }
        if let Some(select) = select {
            self.cursor = select.first().cloned();
            self.anchor = self.cursor.clone();
            self.selection = select.into_iter().collect();
        }
        self.arrange();
    }

    /// The poll: reads the folder again if anything in it changed on disk,
    /// keeping the selection, and drops the thumbnails of files whose time
    /// changed so they're made again. True when it did.
    fn follow_disk(&mut self) -> bool {
        if self.in_trash {
            let now = trash_stamp(ops::trashed().unwrap_or_default().into_iter().map(|item| item.id));
            if now == self.trash_stamp {
                return false;
            }
            self.reload(None);
            return true;
        }
        let stamp = Stamp::of(&self.dir, self.show_hidden);
        if stamp == self.stamp {
            return false;
        }
        for name in self.stamp.changed(&stamp) {
            let path = self.dir.join(name);
            self.thumbs.remove(&path);
            self.unthumbable.remove(&path);
        }
        self.reload(None);
        true
    }

    /// Sorts and filters, then drops selection and cursor from anything
    /// that's no longer shown.
    fn arrange(&mut self) {
        if self.in_trash && self.sort == Column::Size {
            // In the trash that column is where each came from.
            let trashed = &self.trashed;
            let from = |entry: &Entry| trashed.get(&entry.path).map(|item| item.original_parent.as_path());
            let descending = self.descending;
            self.entries.sort_by(|a, b| {
                let order = from(a).cmp(&from(b)).then_with(|| listing::natural(&a.name, &b.name));
                b.dir.cmp(&a.dir).then(if descending { order.reverse() } else { order })
            });
        } else {
            listing::sort(&mut self.entries, self.sort, self.descending);
        }
        let filter = self.filter.to_lowercase();
        self.shown = (0..self.entries.len())
            .filter(|&i| {
                let entry = &self.entries[i];
                (self.show_hidden || !entry.hidden())
                    && (filter.is_empty() || entry.name.to_lowercase().contains(&filter))
                    && (self.picking.is_none() || entry.dir || self.pickable(entry))
            })
            .collect();
        let shown: HashSet<&Path> = self.shown.iter().map(|&i| self.entries[i].path.as_path()).collect();
        self.selection.retain(|path| shown.contains(path.as_path()));
        for mark in [&mut self.cursor, &mut self.anchor] {
            if mark.as_ref().is_some_and(|path| !shown.contains(path.as_path())) {
                *mark = None;
            }
        }
        self.stale = true;
    }

    fn go(&mut self, dir: PathBuf) {
        self.open_dir(&dir, true);
    }

    fn back(&mut self) {
        if let Some(to) = self.back.pop() {
            let from = self.here();
            if self.go_to(&to, false) {
                self.forward.push(from);
            } else {
                self.back.push(to);
            }
        }
    }

    fn forward(&mut self) {
        if let Some(to) = self.forward.pop() {
            let from = self.here();
            if self.go_to(&to, false) {
                self.back.push(from);
            } else {
                self.forward.push(to);
            }
        }
    }

    /// Up a level, with the folder you came out of selected. The trash has
    /// no level above it.
    fn up(&mut self) {
        if self.in_trash {
            return;
        }
        let from = self.dir.clone();
        if let Some(parent) = from.parent()
            && self.open_dir(parent, true)
        {
            self.select_only(from);
        }
    }

    fn select_only(&mut self, path: PathBuf) {
        self.selection.clear();
        self.selection.insert(path.clone());
        self.cursor = Some(path.clone());
        self.anchor = Some(path);
    }

    /// A click: plain selects one, Ctrl toggles one, Shift selects a run.
    fn press(&mut self, index: usize, toggle: bool, extend: bool) {
        let Some(path) = self.path(index).map(Path::to_owned) else { return };
        if extend {
            let from = self.anchor.as_deref().and_then(|anchor| self.index_of(anchor)).unwrap_or(index);
            if !toggle {
                self.selection.clear();
            }
            self.select_run(from, index);
            self.cursor = Some(path);
        } else if toggle {
            if !self.selection.remove(&path) {
                self.selection.insert(path.clone());
            }
            self.cursor = Some(path.clone());
            self.anchor = Some(path);
        } else {
            self.select_only(path);
        }
        // Saving: a file clicked lends its name, to save over or to vary.
        if matches!(self.picking, Some(Pick::Save(_)))
            && let Some(entry) = self.single_selection().and_then(|path| self.entry(&path))
            && !entry.dir
        {
            self.fill = Some(entry.name.clone());
        }
    }

    fn select_run(&mut self, from: usize, to: usize) {
        let (low, high) = (from.min(to), from.max(to));
        for index in low..=high {
            if let Some(path) = self.path(index).map(Path::to_owned) {
                self.selection.insert(path);
            }
        }
    }

    /// The keyboard: moves the cursor by `delta` rows (or cells), and with
    /// Shift extends the selection to it.
    fn step(&mut self, delta: i32, extend: bool) {
        let Some(last) = self.shown.len().checked_sub(1) else { return };
        let from = self.cursor.as_deref().and_then(|path| self.index_of(path));
        let to = match from {
            Some(from) => from.saturating_add_signed(delta as isize).min(last),
            None if delta > 0 => 0,
            None => last,
        };
        if extend {
            let anchor = self.anchor.as_deref().and_then(|anchor| self.index_of(anchor)).or(from).unwrap_or(to);
            self.selection.clear();
            self.select_run(anchor, to);
            if self.anchor.is_none() {
                self.anchor = self.path(anchor).map(Path::to_owned);
            }
            self.cursor = self.path(to).map(Path::to_owned);
        } else if let Some(path) = self.path(to).map(Path::to_owned) {
            self.select_only(path);
        }
    }

    fn select_all(&mut self) {
        self.selection = self.shown.iter().map(|&i| self.entries[i].path.clone()).collect();
    }

    /// Double-click or Enter: into a folder, or open (or pick) a file.
    fn activate(&mut self, index: usize) {
        let Some(&i) = self.shown.get(index) else { return };
        let entry = &self.entries[i];
        if self.in_trash {
            // What's in the trash isn't opened or gone into from there.
            self.note = "put it back to open it".to_owned();
        } else if entry.dir {
            self.go(entry.path.clone());
        } else if matches!(self.picking, Some(Pick::Save(_))) {
            let name = entry.name.clone();
            self.fill = Some(name.clone());
            self.save_named(&name);
        } else if self.picking.is_some() {
            if self.pickable(entry) {
                self.picked = Some(entry.path.clone());
                // Ends `App::run`; main prints the choice.
                let _ = slint::quit_event_loop();
            }
        } else if let Err(err) = open::that_detached(&entry.path) {
            self.error = format!("can't open {}: {err}", entry.name);
        }
    }

    /// The open button: the selected file, or for a folder picker the
    /// selected folder, else the one that's open.
    fn pick(&mut self) {
        if matches!(self.picking, Some(Pick::Folder)) {
            self.picked = Some(self.single_selection().filter(|path| path.is_dir()).unwrap_or_else(|| self.dir.clone()));
            let _ = slint::quit_event_loop();
        } else if let Some(index) = self.single_selection().and_then(|path| self.index_of(&path)) {
            self.activate(index);
        }
    }

    /// Save, with the name in the field. A folder's name goes into it; a
    /// taken name asks first; anything else is the answer.
    fn save_named(&mut self, typed: &str) {
        let Some(Pick::Save(ext)) = &self.picking else { return };
        let name = match ops::check_name(typed) {
            Ok(name) => name,
            Err(err) => {
                self.error = err;
                return;
            }
        };
        let path = self.dir.join(ops::with_extension(name, ext.as_deref()));
        let as_typed = self.dir.join(name);
        if as_typed.is_dir() && !listing::is_bundle(&as_typed) {
            self.go(as_typed);
            self.fill = Some(self.suggested.clone());
        } else if path.is_dir() && !listing::is_bundle(&path) {
            self.error = format!("{} is a folder", path.file_name().unwrap_or_default().to_string_lossy());
        } else if path.symlink_metadata().is_ok() {
            self.replacing = Some(path);
        } else {
            self.choose(path);
        }
    }

    fn replace_confirmed(&mut self) {
        if let Some(path) = self.replacing.take() {
            self.choose(path);
        }
    }

    /// The answer: `run` prints it once the window has gone.
    fn choose(&mut self, path: PathBuf) {
        self.picked = Some(path);
        let _ = slint::quit_event_loop();
    }

    fn single_selection(&self) -> Option<PathBuf> {
        let mut selected = self.selection.iter();
        match (selected.next(), selected.next()) {
            (Some(path), None) => Some(path.clone()),
            _ => None,
        }
    }

    /// The selection in the order it's shown.
    fn selected(&self) -> Vec<PathBuf> {
        self.shown
            .iter()
            .map(|&i| &self.entries[i].path)
            .filter(|path| self.selection.contains(*path))
            .cloned()
            .collect()
    }

    fn sort_by(&mut self, column: Column) {
        if self.sort == column {
            self.descending = !self.descending;
        } else {
            self.sort = column;
            self.descending = false;
        }
        self.arrange();
    }

    fn start_prompt(&mut self, prompt: Prompt) {
        if self.in_trash {
            return;
        }
        let text = match prompt {
            Prompt::Closed => String::new(),
            Prompt::Rename => match self.single_selection().and_then(|path| self.entry(&path).map(|e| e.name.clone())) {
                Some(name) => name,
                None => return,
            },
            Prompt::NewFolder => {
                let free = ops::free_name(&self.dir, "new folder".as_ref());
                free.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned())
            }
        };
        self.prompt = prompt;
        self.prompt_text = text;
    }

    fn prompt_accepted(&mut self, text: &str) {
        let done = match self.prompt {
            Prompt::Closed => return,
            Prompt::Rename => match self.single_selection() {
                Some(path) => ops::rename(&path, text),
                None => Err("select one thing to rename".to_owned()),
            },
            Prompt::NewFolder => ops::new_folder(&self.dir, text),
        };
        match done {
            Ok(path) => {
                self.prompt = Prompt::Closed;
                self.reload(Some(vec![path]));
            }
            // The prompt stays open, so the name can be fixed.
            Err(err) => {
                self.prompt_text = text.to_owned();
                self.error = err;
            }
        }
    }

    fn trash(&mut self) {
        let selected = self.selected();
        if selected.is_empty() {
            return;
        }
        // Already in the trash: Delete means for good, so it's asked first.
        if self.in_trash {
            self.asking = Some(Ask::DeleteForever(selected));
            return;
        }
        let first = selected.first().and_then(|path| self.index_of(path));
        match ops::trash(&selected) {
            Ok(()) => self.note = format!("moved {} to the trash", count(selected.len())),
            Err(err) => self.error = err,
        }
        self.selection.clear();
        self.reload(None);
        // The cursor lands on what's now in the gap, as in every file manager.
        if let Some(path) = first.map(|i| i.min(self.shown.len().saturating_sub(1))).and_then(|i| self.path(i)) {
            self.cursor = Some(path.to_owned());
        }
    }

    fn clip(&mut self, how: Paste) {
        let selected = self.selected();
        if selected.is_empty() || self.in_trash {
            return;
        }
        let n = selected.len();
        match self.clipboard.write(&Clip { paths: selected, how }) {
            Ok(()) => self.note = format!("{} {}", count(n), if how == Paste::Copy { "copied" } else { "cut" }),
            Err(err) => self.error = err,
        }
    }

    /// Something can be pasted here: the shared clipboard holds paths and no
    /// paste is running.
    fn can_paste(&self) -> bool {
        !self.busy && !self.in_trash && self.clipboard.has_paths()
    }

    /// The selected trash items, in the order they're shown.
    fn selected_trashed(&self, paths: &[PathBuf]) -> Vec<TrashItem> {
        paths.iter().filter_map(|path| self.trashed.get(path).cloned()).collect()
    }

    /// Put back: each selected item goes back where it came from, under a
    /// free name, its folder made again if it's gone.
    fn put_back(&mut self) {
        let items = self.selected_trashed(&self.selected());
        if items.is_empty() {
            return;
        }
        let n = items.len();
        match ops::put_back(items) {
            Ok(_) => self.note = format!("put back {}", count(n)),
            Err(err) => self.error = err,
        }
        self.selection.clear();
        self.reload(None);
    }

    /// Empty trash, asked first. Nothing to ask with nothing in it.
    fn ask_empty(&mut self) {
        if self.in_trash && !self.entries.is_empty() {
            self.asking = Some(Ask::Empty);
        }
    }

    /// The question in the bottom bar, and the word on its button.
    fn question(&self) -> (String, &'static str) {
        match &self.asking {
            None => (String::new(), ""),
            Some(Ask::Empty) => ("Delete everything in the trash forever?".to_owned(), "empty trash"),
            Some(Ask::DeleteForever(paths)) => {
                let what = match paths.as_slice() {
                    [one] => self.entry(one).map_or_else(|| count(1), |entry| entry.name.clone()),
                    _ => count(paths.len()),
                };
                (format!("Delete {what} forever?"), "delete")
            }
        }
    }

    /// Yes to the question: it's done, and can't be undone.
    fn confirmed(&mut self) {
        match self.asking.take() {
            None => return,
            Some(Ask::DeleteForever(paths)) => {
                let items = self.selected_trashed(&paths);
                let n = items.len();
                match ops::delete_forever(items) {
                    Ok(()) => self.note = format!("deleted {} forever", count(n)),
                    Err(err) => self.error = err,
                }
            }
            Some(Ask::Empty) => match ops::empty_trash() {
                Ok(n) => self.note = format!("emptied the trash, {}", count(n)),
                Err(err) => self.error = err,
            },
        }
        self.selection.clear();
        self.reload(None);
    }

    fn pasted(&mut self, result: Result<Pasted, String>, how: Paste) {
        self.busy = false;
        match result {
            Ok(pasted) => {
                self.note = format!("{} {}", if how == Paste::Copy { "copied" } else { "moved" }, count(pasted.landed.len()));
                if let Some(gone) = pasted.gone_note() {
                    self.note = format!("{}, {gone}", self.note);
                }
                self.reload(Some(pasted.landed));
            }
            Err(err) => {
                self.error = err;
                self.reload(None);
            }
        }
    }

    fn summary(&self) -> String {
        if !self.note.is_empty() {
            return self.note.clone();
        }
        let total = count(self.shown.len());
        if self.selection.is_empty() {
            return total;
        }
        let bytes: u64 = self.selection.iter().filter_map(|path| self.entry(path)).filter(|e| !e.dir).map(|e| e.size).sum();
        let size = if bytes > 0 { format!(" · {}", listing::size_label(bytes)) } else { String::new() };
        format!("{} of {total} selected{size}", self.selection.len())
    }

    fn crumbs(&self) -> Vec<(Crumb, PathBuf)> {
        if self.in_trash {
            return vec![(Crumb { name: "Trash".into(), separator: false }, PathBuf::new())];
        }
        let mut steps: Vec<&Path> = self.dir.ancestors().collect();
        steps.reverse();
        let root_ends_in_separator = steps.first().is_some_and(|root| {
            root.as_os_str().to_string_lossy().ends_with(std::path::MAIN_SEPARATOR)
        });
        steps
            .into_iter()
            .enumerate()
            .map(|(index, step)| {
                let name = step.file_name().map_or_else(|| step.display().to_string(), |n| n.to_string_lossy().into_owned());
                let separator = index >= 2 || (index == 1 && !root_ends_in_separator);
                (Crumb { name: name.into(), separator }, step.to_owned())
            })
            .collect()
    }

    fn row(&self, entry: &Entry) -> Row {
        Row {
            name: entry.name.as_str().into(),
            dir: entry.dir,
            size: if entry.dir { SharedString::new() } else { listing::size_label(entry.size).into() },
            modified: entry.modified.map(listing::date_label).unwrap_or_default().into(),
            kind: entry.kind.as_str().into(),
            glyph: entry.glyph().into(),
            selected: self.selection.contains(&entry.path),
            thumb: self.thumbs.get(&entry.path).cloned().unwrap_or_default(),
            has_thumb: self.thumbs.contains_key(&entry.path),
            from: self.trashed.get(&entry.path).map(|item| home_relative(&item.original_parent)).unwrap_or_default().into(),
        }
    }

    /// Asks for thumbnails of the shown images that don't have one yet, in
    /// display order. Only while the grid shows them.
    fn request_thumbnails(&mut self) {
        if !self.grid {
            return;
        }
        let wanted = self
            .shown
            .iter()
            .map(|&i| &self.entries[i])
            .filter(|e| !e.dir && thumbs::can_thumbnail(&e.kind))
            .filter(|e| !self.thumbs.contains_key(&e.path) && !self.unthumbable.contains(&e.path))
            .map(|e| e.path.clone())
            .collect();
        self.thumbnailer.request(wanted, thumbs::Size::Normal);
    }

    /// A thumbnail arrived. Results from an earlier request still count if
    /// the file is still here; only the queue behind them was dropped.
    fn thumbnail_done(&mut self, done: thumbs::Done) {
        if self.entry(&done.path).is_none() {
            return;
        }
        let Some(pixels) = done.pixels else {
            self.unthumbable.insert(done.path);
            return;
        };
        let image = Image::from_rgba8(SharedPixelBuffer::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height()));
        if let Some(index) = self.index_of(&done.path)
            && let Some(mut row) = self.rows.row_data(index)
        {
            row.thumb = image.clone();
            row.has_thumb = true;
            self.rows.set_row_data(index, row);
        }
        self.thumbs.insert(done.path, image);
    }

    /// Pushes the state to the window. Rows are rebuilt only when the
    /// listing changed; otherwise just their selection marks are touched.
    fn present(&mut self, app: &App) {
        if self.stale {
            let rows: Vec<Row> = self.shown.iter().map(|&i| self.row(&self.entries[i])).collect();
            self.rows.set_vec(rows);
            // Places and the path change only with the folder, which is
            // always a new listing.
            let places: Vec<Place> = self
                .places
                .iter()
                .map(|(name, place)| Place {
                    name: name.as_str().into(),
                    current: match place {
                        Location::Folder(dir) => !self.in_trash && *dir == self.dir,
                        Location::Trash => self.in_trash,
                    },
                })
                .collect();
            app.set_places(ModelRc::new(VecModel::from(places)));
            let crumbs: Vec<Crumb> = self.crumbs().into_iter().map(|(crumb, _)| crumb).collect();
            app.set_crumbs(ModelRc::new(VecModel::from(crumbs)));
            self.stale = false;
            self.request_thumbnails();
        } else {
            for (index, &i) in self.shown.iter().enumerate() {
                let selected = self.selection.contains(&self.entries[i].path);
                if let Some(mut row) = self.rows.row_data(index)
                    && row.selected != selected
                {
                    row.selected = selected;
                    self.rows.set_row_data(index, row);
                }
            }
        }
        if std::mem::take(&mut self.scroll_to_top) {
            app.set_scroll(0.0);
        }
        let cursor = self.cursor.as_deref().and_then(|path| self.index_of(path));
        app.set_cursor(cursor.map_or(-1, |i| i as i32));

        app.set_can_back(!self.back.is_empty());
        app.set_can_forward(!self.forward.is_empty());
        app.set_can_up(!self.in_trash && self.dir.parent().is_some());
        app.set_in_trash(self.in_trash);
        app.set_can_empty(self.in_trash && !self.entries.is_empty());
        let (question, answer) = self.question();
        app.set_asking(question.into());
        app.set_ask_label(answer.into());
        app.set_show_hidden(self.show_hidden);
        app.set_sort_column(Column::ALL.iter().position(|c| *c == self.sort).unwrap_or(0) as i32);
        app.set_sort_descending(self.descending);
        app.set_selected_count(self.selection.len() as i32);
        app.set_can_paste(self.can_paste());
        app.set_status(self.summary().into());
        app.set_error(self.error.as_str().into());
        let empty = match (self.filter.is_empty(), self.in_trash) {
            (false, _) => "Nothing matches.",
            (true, true) => "The trash is empty.",
            (true, false) => "Empty.",
        };
        app.set_empty_text(empty.into());
        app.set_can_pick(
            matches!(self.picking, Some(Pick::Folder))
                || self.single_selection().and_then(|path| self.entry(&path)).is_some_and(|e| self.pickable(e)),
        );
        app.set_prompt(self.prompt.label().into());
        // Only when they differ, so the caret isn't disturbed mid-typing.
        if app.get_prompt_text() != self.prompt_text.as_str() {
            app.set_prompt_text(self.prompt_text.as_str().into());
        }
        if app.get_filter_text() != self.filter.as_str() {
            app.set_filter_text(self.filter.as_str().into());
        }
        if let Some(name) = self.fill.take() {
            app.set_save_name(name.into());
            app.set_name_generation(app.get_name_generation().wrapping_add(1));
        }
        app.set_name_select_end(ops::stem_end(&app.get_save_name()) as i32);
        let replacing = self.replacing.as_deref().and_then(Path::file_name).map(|name| name.to_string_lossy());
        app.set_replacing(replacing.unwrap_or_default().as_ref().into());
    }
}

/// A folder as people say it: under home, `~/Pictures`.
fn home_relative(dir: &Path) -> String {
    match dirs::home_dir().and_then(|home| dir.strip_prefix(home).ok().map(Path::to_owned)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => dir.display().to_string(),
    }
}

fn count(n: usize) -> String {
    if n == 1 { "1 item".to_owned() } else { format!("{n} items") }
}

/// The window and the state, for the callbacks to share.
#[derive(Clone)]
struct Ctx {
    app: slint::Weak<App>,
    browser: Rc<RefCell<Browser>>,
}

impl Ctx {
    /// Runs one action. The last note or error goes as it starts: the next
    /// action is what supersedes a message.
    fn act(&self, action: impl FnOnce(&mut Browser)) {
        let Some(app) = self.app.upgrade() else { return };
        let mut browser = self.browser.borrow_mut();
        browser.note.clear();
        browser.error.clear();
        action(&mut browser);
        browser.present(&app);
    }

    /// Copying can take a while, so it runs on its own thread and reports
    /// back to this one.
    fn paste(&self) {
        let mut job = None;
        self.act(|b| {
            if b.busy || b.in_trash {
                return;
            }
            if let Some(clip) = b.clipboard.read() {
                b.busy = true;
                let how = clip.how;
                b.note = format!("{} {}…", if how == Paste::Copy { "copying" } else { "moving" }, count(clip.paths.len()));
                job = Some((b.clipboard.clone(), clip, b.dir.clone()));
            }
        });
        let Some((board, clip, dest)) = job else { return };
        let how = clip.how;
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = send.send(clipboard::paste(&board, &clip, &dest));
        });
        let ctx = self.clone();
        let waiting = slint::spawn_local(async move {
            let result = receive.await.unwrap_or_else(|_| Err("the copy stopped partway".to_owned()));
            ctx.act(|b| b.pasted(result, how));
        });
        if let Err(err) = waiting {
            self.act(|b| b.pasted(Err(err.to_string()), how));
        }
    }
}

fn main() -> ExitCode {
    let options = match options() {
        Ok(options) => options,
        Err(err) => {
            eprintln!("zyme-files: {err}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(options) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("zyme-files: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: Options) -> Result<ExitCode, slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;

    let choosing = options.picking || options.saving;
    let picking = if options.saving {
        Some(Pick::Save(options.extensions.first().cloned()))
    } else {
        options.picking.then(|| if options.folder { Pick::Folder } else { Pick::File(options.extensions.clone()) })
    };
    let (send, mut thumbnails) = futures_channel::mpsc::unbounded();
    let mut browser = Browser::new(picking, Thumbnailer::new(send));
    app.set_rows(ModelRc::from(browser.rows.clone()));
    app.set_separator(std::path::MAIN_SEPARATOR_STR.into());
    if options.saving {
        app.set_picking(true);
        app.set_saving(true);
        app.set_window_title(options.title.as_deref().unwrap_or("Save").into());
        browser.suggested = options.name.clone().unwrap_or_default();
        browser.fill = Some(browser.suggested.clone());
    } else if options.picking {
        app.set_picking(true);
        let fallback = if options.folder { "Choose a folder" } else { "Choose a file" };
        app.set_window_title(options.title.as_deref().unwrap_or(fallback).into());
        let kind = options.kind.clone().unwrap_or_else(|| if options.folder { "folder".to_owned() } else { String::new() });
        let label = match (kind.is_empty(), options.extensions.is_empty()) {
            (_, true) => kind,
            (true, false) => options.extensions.join(" "),
            (false, false) => format!("{kind} · {}", options.extensions.join(" ")),
        };
        app.set_pick_kind(label.into());
        if options.folder {
            app.set_pick_label("choose".into());
        }
    }

    // The trash, when asked for. Where it can't be listed, the error shows
    // over the home folder instead.
    let in_trash = options.trash && !choosing && browser.open_trash(false);
    if !in_trash {
        // A file to start at opens its folder with it selected. A picker
        // starts in Pictures, where scans and photos land.
        let start = options.start.clone().or_else(|| if choosing { dirs::picture_dir() } else { None });
        let start = start.filter(|path| path.exists()).or_else(dirs::home_dir).unwrap_or_else(|| PathBuf::from("/"));
        match (start.is_dir(), start.parent()) {
            (false, Some(parent)) => {
                browser.open_dir(parent, false);
                browser.select_only(start.clone());
            }
            _ => {
                browser.open_dir(&start, false);
            }
        }
    }
    browser.present(&app);

    let ctx = Ctx { app: app.as_weak(), browser: Rc::new(RefCell::new(browser)) };
    wire(&app, &ctx);

    // Thumbnails arrive from the workers here, on the UI thread. They update
    // their rows directly: they aren't actions, so they leave messages be.
    let browser = Rc::clone(&ctx.browser);
    slint::spawn_local(async move {
        while let Some(done) = std::future::poll_fn(|cx| Pin::new(&mut thumbnails).poll_next(cx)).await {
            browser.borrow_mut().thumbnail_done(done);
        }
    })
    .map_err(|err| slint::PlatformError::Other(err.to_string()))?;

    // Once a second: a cut or copy made in another Zyme process (Paste
    // follows it), and the open folder changing on disk. Neither is an
    // action, so messages stay.
    let watch = Timer::default();
    let watching = ctx.clone();
    watch.start(TimerMode::Repeated, std::time::Duration::from_secs(1), move || {
        let (Some(app), Ok(mut browser)) = (watching.app.upgrade(), watching.browser.try_borrow_mut()) else { return };
        if browser.follow_disk() {
            // A prompt's text lives in the window while it's typed: kept, so
            // presenting doesn't put back what it said when it opened.
            if browser.prompt != Prompt::Closed {
                browser.prompt_text = app.get_prompt_text().into();
            }
            browser.present(&app);
        } else {
            app.set_can_paste(browser.can_paste());
        }
    });

    app.run()?;

    let picked = ctx.browser.borrow_mut().picked.take();
    if !choosing {
        return Ok(ExitCode::SUCCESS);
    }
    let Some(path) = picked else { return Ok(ExitCode::FAILURE) };
    let mut out = std::io::stdout().lock();
    let printed = out.write_all(path_bytes(&path).as_ref()).and_then(|()| out.write_all(b"\n")).and_then(|()| out.flush());
    Ok(if printed.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// The path exactly, so a name that isn't UTF-8 still reaches the app.
#[cfg(unix)]
fn path_bytes(path: &Path) -> std::borrow::Cow<'_, [u8]> {
    std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str()).into()
}

#[cfg(not(unix))]
fn path_bytes(path: &Path) -> std::borrow::Cow<'_, [u8]> {
    path.to_string_lossy().into_owned().into_bytes().into()
}

fn wire(app: &App, ctx: &Ctx) {
    let c = ctx.clone();
    app.on_go_place(move |index| {
        c.act(|b| {
            if let Some((_, place)) = b.places.get(index as usize).cloned() {
                b.go_to(&place, true);
            }
        });
    });
    let c = ctx.clone();
    app.on_go_crumb(move |index| {
        c.act(|b| {
            if b.in_trash {
                return;
            }
            if let Some((_, path)) = b.crumbs().into_iter().nth(index as usize) {
                b.go(path);
            }
        });
    });
    let c = ctx.clone();
    app.on_back(move || c.act(Browser::back));
    let c = ctx.clone();
    app.on_forward(move || c.act(Browser::forward));
    let c = ctx.clone();
    app.on_up(move || c.act(Browser::up));
    let c = ctx.clone();
    app.on_refresh(move || c.act(|b| b.reload(None)));
    let c = ctx.clone();
    app.on_press(move |index, toggle, extend| c.act(|b| b.press(index as usize, toggle, extend)));
    let c = ctx.clone();
    app.on_activate(move |index| {
        if let Ok(index) = usize::try_from(index) {
            c.act(|b| b.activate(index));
        }
    });
    let c = ctx.clone();
    app.on_step(move |delta, extend| c.act(|b| b.step(delta, extend)));
    let c = ctx.clone();
    app.on_select_all(move || c.act(Browser::select_all));
    let c = ctx.clone();
    app.on_clear_selection(move || {
        c.act(|b| {
            b.selection.clear();
            b.anchor = None;
        });
    });
    let c = ctx.clone();
    app.on_filter_changed(move |text| {
        c.act(|b| {
            b.filter = text.into();
            b.arrange();
        });
    });
    let c = ctx.clone();
    app.on_sort_by(move |column| {
        if let Some(&column) = Column::ALL.get(column as usize) {
            c.act(|b| b.sort_by(column));
        }
    });
    let c = ctx.clone();
    app.on_toggle_hidden(move || {
        c.act(|b| {
            b.show_hidden = !b.show_hidden;
            b.arrange();
        });
    });
    let c = ctx.clone();
    app.on_start_prompt(move |kind| {
        let prompt = if kind == "rename" { Prompt::Rename } else { Prompt::NewFolder };
        c.act(|b| b.start_prompt(prompt));
    });
    let c = ctx.clone();
    app.on_prompt_accepted(move |text| c.act(|b| b.prompt_accepted(&text)));
    let c = ctx.clone();
    app.on_prompt_cancelled(move || c.act(|b| b.prompt = Prompt::Closed));
    let c = ctx.clone();
    app.on_trash(move || c.act(Browser::trash));
    let c = ctx.clone();
    app.on_put_back(move || c.act(Browser::put_back));
    let c = ctx.clone();
    app.on_ask_empty(move || c.act(Browser::ask_empty));
    let c = ctx.clone();
    app.on_ask_confirmed(move || c.act(Browser::confirmed));
    let c = ctx.clone();
    app.on_ask_cancelled(move || c.act(|b| b.asking = None));
    let c = ctx.clone();
    app.on_copy(move || c.act(|b| b.clip(Paste::Copy)));
    let c = ctx.clone();
    app.on_cut(move || c.act(|b| b.clip(Paste::Move)));
    let c = ctx.clone();
    app.on_paste(move || c.paste());
    let c = ctx.clone();
    app.on_view_changed(move |grid| {
        c.act(|b| {
            b.grid = grid;
            b.request_thumbnails();
        });
    });
    let c = ctx.clone();
    app.on_pick(move || c.act(Browser::pick));
    let c = ctx.clone();
    app.on_save_named(move |name| c.act(|b| b.save_named(&name)));
    let c = ctx.clone();
    app.on_replace_confirmed(move || c.act(Browser::replace_confirmed));
    let c = ctx.clone();
    app.on_replace_cancelled(move || c.act(|b| b.replacing = None));
    app.on_cancel_pick(|| {
        let _ = slint::quit_event_loop();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn the_save_dialog_names_replaces_and_keeps_what_is_typed() {
        i_slint_backend_testing::init_no_event_loop();
        let dir = std::env::temp_dir().join(format!("zyme-files-save-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("collage.zyme/chunks")).expect("bundle");
        fs::write(dir.join("collage.zyme/manifest.json"), "{}").expect("manifest");
        fs::create_dir_all(dir.join("sub")).expect("folder");
        fs::write(dir.join("scan.png"), "x").expect("file");
        let app = App::new().expect("window");
        app.set_picking(true);
        app.set_saving(true);
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut browser = Browser::new(Some(Pick::Save(Some("zyme".to_owned()))), Thumbnailer::new(send));
        browser.suggested = "untitled.zyme".to_owned();
        browser.fill = Some(browser.suggested.clone());
        assert!(browser.open_dir(&dir, false));
        browser.present(&app);
        assert_eq!(app.get_save_name(), "untitled.zyme");
        assert_eq!(app.get_name_select_end(), 8, "the name selected, not its extension");

        // Only folders and files that are what's being saved; a bundle is one.
        let names: Vec<&str> = browser.shown.iter().map(|&i| browser.entries[i].name.as_str()).collect();
        assert_eq!(names, ["sub", "collage.zyme"]);

        // The poll doesn't touch a name being typed.
        app.set_save_name("my pie".into());
        fs::write(dir.join("other.zyme"), "x").expect("saved elsewhere");
        assert!(browser.follow_disk());
        browser.present(&app);
        assert_eq!(app.get_save_name(), "my pie");

        // Clicking a bundle takes its name; saving there asks first.
        let bundle = browser.shown.iter().position(|&i| browser.entries[i].name == "collage.zyme").expect("shown");
        browser.press(bundle, false, false);
        browser.present(&app);
        assert_eq!(app.get_save_name(), "collage.zyme");
        browser.save_named("collage");
        browser.present(&app);
        assert_eq!(app.get_replacing(), "collage.zyme");
        assert!(browser.picked.is_none());
        browser.replace_confirmed();
        assert_eq!(browser.picked.take(), Some(dir.join("collage.zyme")));

        // A new name gets the extension; a folder's name goes into it.
        browser.save_named("fresh");
        assert_eq!(browser.picked.take(), Some(dir.join("fresh.zyme")));
        browser.save_named("sub");
        assert_eq!(browser.dir, dir.join("sub"));
        assert!(browser.picked.is_none());
        browser.save_named("  ");
        assert!(!browser.error.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_open_folder_follows_the_disk_keeping_selection_and_prompt() {
        let dir = std::env::temp_dir().join(format!("zyme-files-follow-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("folder");
        fs::write(dir.join("a.png"), "x").expect("file");
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut browser = Browser::new(None, Thumbnailer::new(send));
        assert!(browser.open_dir(&dir, false));
        assert!(!browser.follow_disk(), "nothing changed");
        browser.select_only(dir.join("a.png"));
        browser.start_prompt(Prompt::Rename);
        browser.thumbs.insert(dir.join("a.png"), Image::default());

        fs::write(dir.join("b.png"), "x").expect("saved from Promise");
        assert!(browser.follow_disk());
        let names: Vec<&str> = browser.shown.iter().map(|&i| browser.entries[i].name.as_str()).collect();
        assert_eq!(names, ["a.png", "b.png"]);
        assert!(browser.selection.contains(&dir.join("a.png")), "the selection stays");
        assert!(browser.prompt == Prompt::Rename, "the rename stays open");
        assert!(browser.thumbs.contains_key(&dir.join("a.png")), "an unchanged file keeps its thumbnail");

        let file = fs::File::options().write(true).open(dir.join("a.png")).expect("open");
        file.set_modified(std::time::SystemTime::UNIX_EPOCH).expect("touch");
        assert!(browser.follow_disk());
        assert!(!browser.thumbs.contains_key(&dir.join("a.png")), "a changed file's thumbnail is made again");

        fs::remove_file(dir.join("b.png")).expect("delete");
        assert!(browser.follow_disk());
        assert_eq!(browser.shown.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    /// A scratch `XDG_DATA_HOME`, set once for this test process before
    /// anything is trashed, so the real trash is never touched.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn scratch_trash() -> &'static Path {
        static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        HOME.get_or_init(|| {
            let home = std::env::temp_dir().join(format!("zyme-files-data-{}", std::process::id()));
            let _ = fs::remove_dir_all(&home);
            fs::create_dir_all(&home).expect("scratch data home");
            // SAFETY: set once, before any test trashes anything, and only
            // ever to this one value.
            unsafe { std::env::set_var("XDG_DATA_HOME", &home) };
            home
        })
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn the_trash_lists_puts_back_and_deletes_forever_after_asking() {
        i_slint_backend_testing::init_no_event_loop();
        let data = scratch_trash();
        let dir = std::env::temp_dir().join(format!("zyme-files-trash-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("folder");
        fs::write(dir.join("a.png"), "a").expect("file");
        fs::write(dir.join("b.txt"), "b").expect("file");
        ops::trash(&[dir.join("a.png"), dir.join("b.txt")]).expect("trash");

        let app = App::new().expect("window");
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut browser = Browser::new(None, Thumbnailer::new(send));
        assert!(browser.places.iter().any(|(name, place)| name == "Trash" && *place == Location::Trash));
        assert!(browser.open_dir(&dir, false));
        assert!(browser.open_trash(true));
        browser.present(&app);
        assert!(app.get_in_trash() && !app.get_can_up() && !app.get_can_paste());
        assert_eq!(browser.back, [Location::Folder(dir.clone())], "Back leads out of the trash");

        // Listed by original name, with where each came from (other trash
        // folders on this machine may hold more: only ours are looked at).
        let row = |browser: &Browser, name: &str| {
            let index = browser.shown.iter().position(|&i| browser.entries[i].name == name && browser.trashed[&browser.entries[i].path].original_parent == dir);
            index.and_then(|index| browser.rows.row_data(index).map(|row| (index, row)))
        };
        let (a, a_row) = row(&browser, "a.png").expect("a listed");
        assert_eq!(a_row.from, dir.display().to_string());
        assert!(!a_row.modified.is_empty(), "when it was deleted");
        assert!(row(&browser, "b.txt").is_some());

        // Rename, new folder, copy and cut aren't there.
        browser.select_only(browser.entries[browser.shown[a]].path.clone());
        browser.start_prompt(Prompt::Rename);
        assert!(browser.prompt == Prompt::Closed);

        // Put back, beside a newer a.png: it takes ` 2`.
        fs::write(dir.join("a.png"), "newer").expect("file");
        browser.put_back();
        assert_eq!(fs::read_to_string(dir.join("a 2.png")).expect("back"), "a");
        browser.present(&app);
        assert!(row(&browser, "a.png").is_none());

        // Delete forever is asked first; cancelled, nothing happens.
        let (b, _) = row(&browser, "b.txt").expect("b listed");
        let b_path = browser.entries[browser.shown[b]].path.clone();
        browser.select_only(b_path.clone());
        browser.trash();
        browser.present(&app);
        assert_eq!(app.get_asking(), "Delete b.txt forever?");
        browser.asking = None;
        assert!(b_path.exists());
        browser.trash();
        browser.confirmed();
        assert!(!b_path.exists() && row(&browser, "b.txt").is_none());
        assert!(!data.join("Trash/files/b.txt").exists());

        // Something trashed elsewhere shows at the next poll.
        fs::write(dir.join("c.txt"), "c").expect("file");
        ops::trash(&[dir.join("c.txt")]).expect("trash");
        assert!(browser.follow_disk());
        assert!(row(&browser, "c.txt").is_some());
        browser.ask_empty();
        assert_eq!(browser.asking, Some(Ask::Empty));
        browser.present(&app);
        assert_eq!(app.get_ask_label(), "empty trash");

        // Back to the folder: its files, and the trash's actions gone.
        browser.asking = None;
        browser.back();
        assert!(!browser.in_trash && browser.dir == dir);
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(data);
    }
}
