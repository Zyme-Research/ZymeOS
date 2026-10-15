//! The desktop: the Pool, pinned first, then the contents of the platform's
//! Desktop folder (`~/Desktop`, or the XDG user dir when one is set; the
//! Desktop folder on macOS and Windows).
//!
//! [`Folder`] is the state with no UI in it: what's in the folder, in order,
//! and what's selected, so both are tested without a window. [`Desktop`]
//! turns it into the rows `desktop-icons.slint` draws, with thumbnails from
//! `zyme-thumbs`.
//!
//! The folder is watched by polling on the shell's one-second tick: a cheap
//! stamp of names, kinds and modification times, and a full read only when
//! that changes. *No new dependency or platform watcher, the same on every
//! platform, and a Desktop folder is small.*
//!
//! "New folder" names first and asks after: it makes `untitled folder` (or
//! `untitled folder 2`…) through `zyme_files::ops`, the file browser's own
//! operations, and puts that icon into inline rename. Enter renames it,
//! Escape keeps the name it has.
//!
//! An icon's own menu (and its keys) act on the selection: Open opens each
//! selected icon as a double-click would, Rename puts the one selected entry
//! into the same inline rename, and Move to trash sends the selected entries
//! to the platform's trash through `zyme_files::ops::trash`. The Pool is
//! never renamed or trashed from here: it only opens.
//!
//! Where each icon sits is [`Arrangement`]'s: a snapping grid, remembered in
//! the folder's hidden `.zyme-desktop.json`. Icons are dragged (the whole
//! selection, keeping its shape) and dropped onto free cells, and a band
//! dragged over bare wallpaper selects what it covers.
//!
//! A drag let go over a folder, or over the Pool, puts what's dragged in it
//! instead ([`drop_target`]): moved, or copied with Ctrl, through
//! `zyme_files::ops::paste`, which never overwrites (`scan 2.png`), refuses a
//! folder into itself and copies then deletes across disks. The Pool's
//! folder is asked for at the drop (`zyme_pool::ensure`), so it's wherever
//! the Pool is then, and things land at its top, beside `.sources/`, never in
//! it. A dragged Pool goes into nothing: it only moves cells.
//!
//! Copy and Cut put the selected entries on the clipboard every Zyme process
//! shares (`zyme_files::clipboard`, a file in the runtime folder), and Paste
//! takes whatever is on it, from here or from a `zyme-files` window, into
//! the Desktop folder by the same `ops::paste` rules: a cut is moved and then
//! cleared, paths that have gone are skipped and said. What lands takes the
//! free cell nearest where the menu was opened, or the first free cells for
//! Ctrl+V, and is selected. The Pool is never cut or copied.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use slint::{Image, Model, ModelRc, SharedPixelBuffer, SharedString, VecModel};
use zyme_files::clipboard::{self, Clip, Clipboard};
use zyme_files::listing::{self, Entry};
use zyme_files::ops::{self, Paste};
use zyme_thumbs::{self as thumbs, Thumbnailer};

use crate::DesktopItem;
use crate::arrange::{Arrangement, Cell, Grid};

/// What an icon stands for. Selection is kept by item, not by position, so
/// it survives the folder changing under it.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Item {
    Pool,
    Path(PathBuf),
}

/// What a double-click on an icon does.
pub enum Open {
    Pool,
    Folder(PathBuf),
    File(PathBuf),
}

/// What the UI needs to draw the icon menu and guard its keys.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Summary {
    /// How many icons are selected, the Pool included.
    pub selected: usize,
    /// The Pool is one of them.
    pub pool: bool,
    /// An icon's name is being edited in place.
    pub renaming: bool,
}

/// What "New folder" calls a folder before it's renamed.
pub const UNTITLED: &str = "untitled folder";

/// One entry's name, whether it's a directory and when it last changed: what
/// the poll compares.
type Stamp = (OsString, bool, Option<SystemTime>);

/// The platform's Desktop folder. Linux without a `user-dirs.dirs` entry
/// falls back to `~/Desktop`.
pub fn location() -> Option<PathBuf> {
    dirs::desktop_dir().or_else(|| dirs::home_dir().map(|home| home.join("Desktop")))
}

pub struct Folder {
    dir: Option<PathBuf>,
    /// The folder's visible entries, sorted by name.
    entries: Vec<Entry>,
    stamp: Option<Vec<Stamp>>,
    selection: HashSet<Item>,
    /// Where a Shift-press's run starts.
    anchor: Option<Item>,
    /// What was selected when a band began, which the band adds to.
    band_base: HashSet<Item>,
}

impl Folder {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Folder { dir, entries: Vec::new(), stamp: None, selection: HashSet::new(), anchor: None, band_base: HashSet::new() }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Rereads the folder if anything in it changed, creating it if it's
    /// missing. True when the entries changed.
    pub fn refresh(&mut self) -> bool {
        let Some(dir) = self.dir.as_deref() else { return false };
        if !dir.is_dir()
            && let Err(err) = fs::create_dir_all(dir)
        {
            // Said once, not every tick.
            if self.stamp.is_none() {
                eprintln!("zyme-shell: no desktop folder at {}: {err}", dir.display());
            }
        }
        let stamp = stamp(dir);
        if self.stamp.as_ref() == Some(&stamp) {
            return false;
        }
        let mut entries = listing::read(dir).unwrap_or_default();
        entries.retain(|entry| !entry.hidden());
        entries.sort_by(|a, b| listing::natural(&a.name, &b.name));
        self.entries = entries;
        self.stamp = Some(stamp);

        // What was selected and has gone stops being selected.
        let present: HashSet<Item> = self.items().collect();
        self.selection.retain(|item| present.contains(item));
        if self.anchor.as_ref().is_some_and(|anchor| !present.contains(anchor)) {
            self.anchor = None;
        }
        true
    }

    /// Every icon in layout order: the Pool, then the entries.
    pub fn items(&self) -> impl Iterator<Item = Item> + '_ {
        std::iter::once(Item::Pool).chain(self.entries.iter().map(|entry| Item::Path(entry.path.clone())))
    }

    pub fn item(&self, index: usize) -> Option<Item> {
        match index {
            0 => Some(Item::Pool),
            _ => self.entries.get(index - 1).map(|entry| Item::Path(entry.path.clone())),
        }
    }

    fn index_of(&self, item: &Item) -> Option<usize> {
        match item {
            Item::Pool => Some(0),
            Item::Path(path) => self.entries.iter().position(|entry| entry.path == *path).map(|i| i + 1),
        }
    }

    pub fn is_selected(&self, index: usize) -> bool {
        self.item(index).is_some_and(|item| self.selection.contains(&item))
    }

    /// A press on icon `index`: plain selects only it, Ctrl toggles it, Shift
    /// selects the run from the anchor (adding to the selection with Ctrl
    /// too). The same rule as zyme-files.
    pub fn press(&mut self, index: usize, toggle: bool, extend: bool) {
        let Some(item) = self.item(index) else { return };
        if extend {
            let from = self.anchor.as_ref().and_then(|anchor| self.index_of(anchor)).unwrap_or(index);
            if !toggle {
                self.selection.clear();
            }
            let (low, high) = (from.min(index), from.max(index));
            let run: Vec<Item> = (low..=high).filter_map(|i| self.item(i)).collect();
            self.selection.extend(run);
            if self.anchor.is_none() {
                self.anchor = Some(item);
            }
        } else if toggle {
            if !self.selection.remove(&item) {
                self.selection.insert(item.clone());
            }
            self.anchor = Some(item);
        } else {
            self.selection.clear();
            self.selection.insert(item.clone());
            self.anchor = Some(item);
        }
    }

    pub fn clear(&mut self) {
        self.selection.clear();
        self.anchor = None;
    }

    /// A band begins on bare wallpaper: it replaces the selection, or with
    /// Ctrl (`keep`) adds to it.
    pub fn begin_band(&mut self, keep: bool) {
        if !keep {
            self.clear();
        }
        self.band_base = self.selection.clone();
    }

    /// The band now covers `items`: they're selected, with what was before
    /// it began.
    pub fn band(&mut self, items: impl IntoIterator<Item = Item>) {
        self.selection = self.band_base.iter().cloned().chain(items).collect();
    }

    /// The selected icons, in layout order.
    pub fn selected(&self) -> Vec<Item> {
        self.items().filter(|item| self.selection.contains(item)).collect()
    }

    /// Selects exactly `items`.
    fn select_all(&mut self, items: impl IntoIterator<Item = Item>) {
        self.selection = items.into_iter().collect();
        self.anchor = None;
    }

    /// Selects only `item`.
    fn select(&mut self, item: Item) {
        self.selection.clear();
        self.selection.insert(item.clone());
        self.anchor = Some(item);
    }

    /// Makes a free `untitled folder` here and selects it. It lands in the
    /// grid's order straight away, not on the next poll.
    pub fn new_folder(&mut self) -> Result<PathBuf, String> {
        let dir = self.dir.as_deref().ok_or("there's no desktop folder")?;
        let path = ops::new_free_folder(dir, UNTITLED)?;
        self.refresh();
        self.select(Item::Path(path.clone()));
        Ok(path)
    }

    /// Renames `path` to `name`, refusing a taken one, and keeps it selected.
    pub fn rename(&mut self, path: &Path, name: &str) -> Result<PathBuf, String> {
        let renamed = ops::rename(path, name)?;
        self.refresh();
        self.select(Item::Path(renamed.clone()));
        Ok(renamed)
    }

    pub fn selected_count(&self) -> usize {
        self.selection.len()
    }

    pub fn pool_selected(&self) -> bool {
        self.selection.contains(&Item::Pool)
    }

    /// The selected entries, in layout order. The Pool isn't an entry, so
    /// it's never among them: it can't be renamed or trashed from here.
    pub fn selected_paths(&self) -> Vec<PathBuf> {
        self.entries
            .iter()
            .filter(|entry| self.selection.iter().any(|item| matches!(item, Item::Path(path) if *path == entry.path)))
            .map(|entry| entry.path.clone())
            .collect()
    }

    /// What Rename would name: the selected entry, when it's the only thing
    /// selected.
    pub fn renamable(&self) -> Option<&Path> {
        match self.selection.iter().collect::<Vec<_>>().as_slice() {
            [Item::Path(path)] => Some(path),
            _ => None,
        }
    }

    /// What Open opens: every selected icon, in layout order.
    pub fn openings(&self) -> Vec<Open> {
        (0..=self.entries.len()).filter(|&index| self.is_selected(index)).filter_map(|index| self.opening(index)).collect()
    }

    /// Moves the selected entries to the trash. A selected Pool stays where
    /// it is. Returns how many went.
    pub fn trash(&mut self) -> Result<usize, String> {
        let paths = self.selected_paths();
        if paths.is_empty() {
            return Ok(0);
        }
        let done = ops::trash(&paths);
        // Whatever did go, goes from the grid and the selection now.
        self.refresh();
        done.map(|()| paths.len())
    }

    /// Whether `item` is drawn as a folder, so things can be dropped in it:
    /// the Pool and real folders (bundles are files here).
    pub fn is_folder(&self, item: &Item) -> bool {
        match item {
            Item::Pool => true,
            Item::Path(path) => self.entries.iter().any(|entry| entry.path == *path && entry.dir),
        }
    }

    /// Moves (or copies) `sources` into `dest`, each under a free name. What
    /// went leaves the grid now, even when a later one failed.
    pub fn put_into(&mut self, sources: &[PathBuf], dest: &Path, how: Paste) -> Result<Vec<PathBuf>, String> {
        let done = ops::paste(sources, dest, how);
        self.refresh();
        done
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.entries.iter().any(|entry| entry.path == path)
    }

    pub fn opening(&self, index: usize) -> Option<Open> {
        match index {
            0 => Some(Open::Pool),
            _ => {
                let entry = self.entries.get(index - 1)?;
                let path = entry.path.clone();
                Some(if entry.dir { Open::Folder(path) } else { Open::File(path) })
            }
        }
    }
}

/// What a drop puts the dragged icons (`movers`) into, given what's drawn in
/// the cell under the pointer (`under`): a folder or the Pool that isn't
/// itself being dragged. A dragged Pool goes into nothing, so then nothing
/// is a target and the drop only moves cells.
pub fn drop_target(folder: &Folder, movers: &[Item], under: &[Item]) -> Option<Item> {
    if movers.contains(&Item::Pool) {
        return None;
    }
    under.iter().find(|item| !movers.contains(item) && folder.is_folder(item)).cloned()
}

/// Where the Pool's folder is, asked for at each drop onto the Pool.
pub type PoolDir = fn() -> io::Result<PathBuf>;

/// Names, kinds and times of the visible entries, sorted. An unreadable
/// folder stamps empty, so it reads as an empty desktop.
fn stamp(dir: &Path) -> Vec<Stamp> {
    let Ok(items) = fs::read_dir(dir) else { return Vec::new() };
    let mut stamp: Vec<Stamp> = items
        .filter_map(Result::ok)
        .filter(|item| !item.file_name().to_string_lossy().starts_with('.'))
        .map(|item| {
            // Follows links, as the listing does.
            let meta = fs::metadata(item.path()).ok();
            let dir = meta.as_ref().is_some_and(fs::Metadata::is_dir);
            (item.file_name(), dir, meta.and_then(|meta| meta.modified().ok()))
        })
        .collect();
    stamp.sort();
    stamp
}

/// A thumbnail and the modification time of the file it was made from.
struct Thumb {
    modified: Option<SystemTime>,
    image: Option<Image>,
}

/// The desktop as the UI sees it: the folder, its rows, its thumbnails.
pub struct Icons {
    folder: Folder,
    rows: Rc<VecModel<DesktopItem>>,
    thumbnailer: Thumbnailer,
    /// Made or failed, per file; `image: None` is a file with none to give.
    thumbs: HashMap<PathBuf, Thumb>,
    /// The entry being named in place, if any.
    renaming: Option<PathBuf>,
    /// Where each icon sits.
    arrangement: Arrangement,
    /// Where a drop onto the Pool goes.
    pool: PoolDir,
    /// The file clipboard shared with zyme-files and the rest.
    clipboard: Clipboard,
}

impl Icons {
    pub fn new(dir: Option<PathBuf>, pool: PoolDir, clipboard: Clipboard, thumbnailer: Thumbnailer) -> Self {
        let arrangement = Arrangement::load(dir.clone());
        let mut desktop = Icons {
            folder: Folder::new(dir),
            rows: Rc::default(),
            thumbnailer,
            thumbs: HashMap::new(),
            renaming: None,
            arrangement,
            pool,
            clipboard,
        };
        desktop.folder.refresh();
        desktop.rebuild();
        desktop
    }

    /// The icons' area has room for `cols` by `rows` cells.
    pub fn set_grid(&mut self, cols: u32, rows: u32) {
        if self.arrangement.set_grid(Grid::new(cols, rows)) {
            self.place();
        }
    }

    /// A drop: icon `index` was dragged `by` cells (columns, rows), and the
    /// rest of the selection with it, and let go over cell `over` (when the
    /// pointer was on a tile there). Over a folder or the Pool, what's
    /// dragged goes in it (`how`: moved, or copied with Ctrl). Otherwise each
    /// lands on the nearest free cell. Either way the layout is saved.
    pub fn drop_selection(&mut self, index: usize, by: (i32, i32), over: Option<(i32, i32)>, how: Paste) -> Result<(), String> {
        let Some(anchor) = self.folder.item(index) else { return Ok(()) };
        let mut movers = self.folder.selected();
        if !movers.contains(&anchor) {
            movers = vec![anchor.clone()];
        }
        let under = over.map(|cell| self.arrangement.within(cell, cell)).unwrap_or_default();
        if let Some(target) = drop_target(&self.folder, &movers, &under) {
            return self.put_into(&target, &movers, how);
        }
        self.arrangement.move_items(&anchor, by, &movers);
        self.arrangement.save();
        self.place();
        Ok(())
    }

    /// Puts the dragged entries into `target`, a folder or the Pool. What
    /// stays keeps its cell; what went leaves the layout.
    fn put_into(&mut self, target: &Item, movers: &[Item], how: Paste) -> Result<(), String> {
        let dest = match target {
            Item::Pool => (self.pool)().map_err(|err| format!("no Pool folder: {err}"))?,
            Item::Path(path) => path.clone(),
        };
        let sources: Vec<PathBuf> = movers
            .iter()
            .filter_map(|item| match item {
                Item::Path(path) => Some(path.clone()),
                Item::Pool => None,
            })
            .collect();
        self.arrangement.pin();
        let done = self.folder.put_into(&sources, &dest, how);
        self.arrangement.sync(self.folder.items());
        self.arrangement.save();
        if self.renaming.as_deref().is_some_and(|path| !self.folder.contains(path)) {
            self.renaming = None;
        }
        self.rebuild();
        done.map(drop)
    }

    /// A band begins on bare wallpaper (Ctrl keeps the selection).
    pub fn begin_band(&mut self, keep: bool) {
        self.folder.begin_band(keep);
        self.mark();
    }

    /// The band covers the cells from `from` to `to`.
    pub fn band(&mut self, from: (i32, i32), to: (i32, i32)) {
        self.folder.band(self.arrangement.within(from, to));
        self.mark();
    }

    pub fn rows(&self) -> ModelRc<DesktopItem> {
        ModelRc::from(Rc::clone(&self.rows))
    }

    /// The watch: called once a second.
    pub fn tick(&mut self) {
        if self.folder.refresh() {
            // A folder deleted while it was being named isn't named any more.
            if self.renaming.as_deref().is_some_and(|path| !self.folder.contains(path)) {
                self.renaming = None;
            }
            self.rebuild();
        }
    }

    /// "New folder": makes it at the free cell nearest `near` (where the
    /// menu was opened), selects it and opens its name for editing.
    /// Returns the name it got, which the editor starts from.
    pub fn new_folder(&mut self, near: Cell) -> Result<String, String> {
        // Everything else stays where it's drawn now.
        self.arrangement.pin();
        let path = self.folder.new_folder()?;
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        self.arrangement.sync(self.folder.items());
        self.arrangement.put(Item::Path(path.clone()), near);
        self.arrangement.save();
        self.renaming = Some(path);
        self.rebuild();
        Ok(name)
    }

    /// Rename (F2, or the icon menu): the one selected entry's name opens for
    /// editing. Returns the name the editor starts from, or `None` when
    /// there's nothing to name (several selected, the Pool, or a name already
    /// being edited, whose typing it would throw away).
    pub fn start_rename(&mut self) -> Option<String> {
        if self.renaming.is_some() {
            return None;
        }
        let path = self.folder.renamable()?.to_path_buf();
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        self.renaming = Some(path);
        self.mark();
        Some(name)
    }

    /// Move to trash (Delete, or the icon menu). Returns how many went.
    pub fn trash(&mut self) -> Result<usize, String> {
        // What stays, stays where it is; what went leaves the layout.
        self.arrangement.pin();
        let done = self.folder.trash();
        self.arrangement.sync(self.folder.items());
        self.arrangement.save();
        if self.renaming.as_deref().is_some_and(|path| !self.folder.contains(path)) {
            self.renaming = None;
        }
        self.rebuild();
        done
    }

    pub fn openings(&self) -> Vec<Open> {
        self.folder.openings()
    }

    /// Copy or Cut (Ctrl+C, Ctrl+X, or the icon menu): the selected entries
    /// replace whatever is on the shared clipboard. A selected Pool stays
    /// off it. Returns how many went on.
    pub fn clip(&self, how: Paste) -> Result<usize, String> {
        let paths = self.folder.selected_paths();
        if paths.is_empty() {
            return Ok(0);
        }
        let n = paths.len();
        self.clipboard.write(&Clip { paths, how }).map(|()| n)
    }

    /// Whether the shared clipboard holds anything, read now, so a cut made
    /// in another process counts.
    pub fn can_paste(&self) -> bool {
        self.clipboard.has_paths()
    }

    /// Paste (Ctrl+V, or the wallpaper menu): what's on the shared clipboard
    /// comes into the Desktop folder. What's new takes the free cell nearest
    /// `near` (where the menu was opened) or, without one, the first free
    /// cells, and becomes the selection. Returns a note when paths had gone
    /// and were skipped.
    pub fn paste(&mut self, near: Option<Cell>) -> Result<Option<String>, String> {
        let Some(clip) = self.clipboard.read() else { return Ok(None) };
        let dir = self.folder.dir().ok_or("there's no desktop folder")?.to_path_buf();
        let before: HashSet<Item> = self.folder.items().collect();
        // Everything else stays where it's drawn now.
        self.arrangement.pin();
        let done = clipboard::paste(&self.clipboard, &clip, &dir);
        self.folder.refresh();
        self.arrangement.sync(self.folder.items());
        let landed: Vec<Item> = match &done {
            Ok(pasted) => pasted.landed.iter().filter(|path| self.folder.contains(path)).map(|path| Item::Path(path.clone())).collect(),
            Err(_) => Vec::new(),
        };
        for item in landed.iter().filter(|item| !before.contains(item)) {
            self.arrangement.put_at(item.clone(), near);
        }
        self.arrangement.save();
        if !landed.is_empty() {
            self.folder.select_all(landed);
        }
        if self.renaming.as_deref().is_some_and(|path| !self.folder.contains(path)) {
            self.renaming = None;
        }
        self.rebuild();
        done.map(|pasted| pasted.gone_note())
    }

    pub fn summary(&self) -> Summary {
        Summary {
            selected: self.folder.selected_count(),
            pool: self.folder.pool_selected(),
            renaming: self.renaming.is_some(),
        }
    }

    /// Enter in the name editor: renames what's being named and closes the
    /// editor. A refused name leaves the editor open, so it can be fixed.
    pub fn rename(&mut self, name: &str) -> Result<(), String> {
        let Some(path) = self.renaming.as_deref() else { return Ok(()) };
        let from = Item::Path(path.to_path_buf());
        let renamed = self.folder.rename(path, name)?;
        // Renamed here, it keeps its cell.
        self.arrangement.rename(&from, Item::Path(renamed));
        self.arrangement.sync(self.folder.items());
        self.arrangement.save();
        self.renaming = None;
        self.rebuild();
        Ok(())
    }

    /// Escape, or a press elsewhere after a refused name: the name stays.
    pub fn cancel_rename(&mut self) {
        if self.renaming.take().is_some() {
            self.mark();
        }
    }

    pub fn press(&mut self, index: usize, toggle: bool, extend: bool) {
        self.folder.press(index, toggle, extend);
        self.mark();
    }

    pub fn clear(&mut self) {
        self.folder.clear();
        self.mark();
    }

    pub fn opening(&self, index: usize) -> Option<Open> {
        self.folder.opening(index)
    }

    /// Where `item` is drawn, for its row.
    fn at(&self, item: &Item) -> (i32, i32) {
        let cell = self.arrangement.cell(item).unwrap_or_default();
        (i32::try_from(cell.col).unwrap_or(i32::MAX), i32::try_from(cell.row).unwrap_or(i32::MAX))
    }

    fn pool_row(&self) -> DesktopItem {
        let (col, row) = self.at(&Item::Pool);
        DesktopItem { name: "Pool".into(), folder: true, selected: self.folder.is_selected(0), col, row, ..Default::default() }
    }

    fn row(&self, index: usize, entry: &Entry) -> DesktopItem {
        let thumb = self.thumbs.get(&entry.path).and_then(|thumb| thumb.image.clone());
        let (col, row) = self.at(&Item::Path(entry.path.clone()));
        DesktopItem {
            col,
            row,
            name: entry.name.as_str().into(),
            folder: entry.dir,
            glyph: SharedString::from(entry.glyph()),
            has_thumb: thumb.is_some(),
            thumb: thumb.unwrap_or_default(),
            selected: self.folder.is_selected(index),
            renaming: self.renaming.as_ref() == Some(&entry.path),
        }
    }

    /// New rows for a changed folder, and thumbnails for what needs one.
    fn rebuild(&mut self) {
        self.arrangement.sync(self.folder.items());
        let entries = self.folder.entries();
        self.thumbs.retain(|path, _| entries.iter().any(|entry| entry.path == *path));
        let rows: Vec<DesktopItem> = std::iter::once(self.pool_row())
            .chain(entries.iter().enumerate().map(|(i, entry)| self.row(i + 1, entry)))
            .collect();
        self.rows.set_vec(rows);

        // Images and bundles, unless their thumbnail is for this version.
        let wanted = entries
            .iter()
            .filter(|entry| !entry.dir && thumbs::can_thumbnail(&entry.kind))
            .filter(|entry| self.thumbs.get(&entry.path).is_none_or(|thumb| thumb.modified != entry.modified))
            .map(|entry| entry.path.clone())
            .collect();
        self.thumbnailer.request(wanted, thumbs::Size::Normal);
    }

    /// Touches only the rows whose cell changed.
    fn place(&self) {
        for index in 0..self.rows.row_count() {
            let Some(item) = self.folder.item(index) else { continue };
            let (col, row) = self.at(&item);
            if let Some(mut data) = self.rows.row_data(index)
                && (data.col != col || data.row != row)
            {
                data.col = col;
                data.row = row;
                self.rows.set_row_data(index, data);
            }
        }
    }

    /// Touches only the rows whose selection or editing changed.
    fn mark(&self) {
        for index in 0..self.rows.row_count() {
            let selected = self.folder.is_selected(index);
            let renaming = index > 0
                && self.renaming.as_ref().is_some_and(|path| {
                    self.folder.entries().get(index - 1).is_some_and(|entry| entry.path == *path)
                });
            if let Some(mut row) = self.rows.row_data(index)
                && (row.selected != selected || row.renaming != renaming)
            {
                row.selected = selected;
                row.renaming = renaming;
                self.rows.set_row_data(index, row);
            }
        }
    }

    /// A thumbnail arrived. Kept against the file's time, so a changed file
    /// is thumbnailed again.
    pub fn thumbnail_done(&mut self, done: thumbs::Done) {
        let Some(position) = self.folder.entries().iter().position(|entry| entry.path == done.path) else { return };
        let modified = self.folder.entries()[position].modified;
        let image = done
            .pixels
            .map(|pixels| Image::from_rgba8(SharedPixelBuffer::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height())));
        if let Some(image) = &image
            && let Some(mut row) = self.rows.row_data(position + 1)
        {
            row.thumb = image.clone();
            row.has_thumb = true;
            self.rows.set_row_data(position + 1, row);
        }
        self.thumbs.insert(done.path, Thumb { modified, image });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-shell-desktop-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn names(folder: &Folder) -> Vec<&str> {
        folder.entries().iter().map(|entry| entry.name.as_str()).collect()
    }

    #[test]
    fn lists_by_name_without_dot_files_and_follows_changes() {
        let dir = scratch("list");
        let mut folder = Folder::new(Some(dir.clone()));
        assert!(folder.refresh(), "a missing folder is created");
        assert!(dir.is_dir());
        assert!(names(&folder).is_empty());

        fs::write(dir.join("scan 10.png"), b"").expect("file");
        fs::write(dir.join("scan 2.png"), b"").expect("file");
        fs::write(dir.join(".hidden"), b"").expect("file");
        fs::create_dir(dir.join("Notes")).expect("folder");
        assert!(folder.refresh());
        assert_eq!(names(&folder), ["Notes", "scan 2.png", "scan 10.png"]);
        assert!(!folder.refresh(), "nothing changed");

        fs::rename(dir.join("scan 2.png"), dir.join("a.png")).expect("rename");
        assert!(folder.refresh());
        assert_eq!(names(&folder), ["a.png", "Notes", "scan 10.png"]);

        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn opens_the_pool_folders_and_files() {
        let dir = scratch("open");
        fs::create_dir_all(dir.join("b")).expect("folder");
        fs::write(dir.join("a.txt"), b"").expect("file");
        let mut folder = Folder::new(Some(dir.clone()));
        folder.refresh();
        assert!(matches!(folder.opening(0), Some(Open::Pool)));
        assert!(matches!(folder.opening(1), Some(Open::File(path)) if path.ends_with("a.txt")));
        assert!(matches!(folder.opening(2), Some(Open::Folder(path)) if path.ends_with("b")));
        assert!(folder.opening(3).is_none());
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn new_folders_take_a_free_name_and_rename() {
        let dir = scratch("new");
        let mut folder = Folder::new(Some(dir.clone()));
        folder.refresh();
        let first = folder.new_folder().expect("new folder");
        assert_eq!(first, dir.join(UNTITLED));
        let second = folder.new_folder().expect("another");
        assert_eq!(second, dir.join("untitled folder 2"));
        assert!(second.is_dir());
        assert_eq!(names(&folder), ["untitled folder", "untitled folder 2"], "listed at once");
        assert!(folder.is_selected(2) && !folder.is_selected(1), "the new one is selected");

        assert!(folder.rename(&second, UNTITLED).is_err(), "a taken name is refused");
        let renamed = folder.rename(&second, "Refs").expect("rename");
        assert!(renamed.is_dir() && !second.exists());
        assert_eq!(names(&folder), ["Refs", "untitled folder"]);
        assert!(folder.is_selected(1), "the renamed folder stays selected");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn icon_actions_follow_the_selection_and_spare_the_pool() {
        let dir = scratch("actions");
        fs::create_dir_all(dir.join("b")).expect("folder");
        fs::write(dir.join("a.txt"), b"").expect("file");
        fs::write(dir.join("c.png"), b"").expect("file");
        let mut folder = Folder::new(Some(dir.clone()));
        folder.refresh();

        // The Pool alone: it opens, and there's nothing to rename or trash.
        folder.press(0, false, false);
        assert_eq!(folder.selected_count(), 1);
        assert!(folder.pool_selected());
        assert!(matches!(folder.openings().as_slice(), [Open::Pool]));
        assert!(folder.renamable().is_none());
        assert!(folder.selected_paths().is_empty());
        assert_eq!(folder.trash(), Ok(0), "the Pool can't be trashed");

        // One entry: it renames.
        folder.press(2, false, false);
        assert_eq!(folder.renamable(), Some(dir.join("b").as_path()));

        // Several: they all open and all go to the trash, but none renames,
        // and a selected Pool is left out of the trash.
        folder.press(0, false, true);
        folder.press(3, true, false);
        assert_eq!(folder.selected_count(), 4);
        assert!(folder.renamable().is_none());
        assert!(matches!(
            folder.openings().as_slice(),
            [Open::Pool, Open::File(a), Open::Folder(b), Open::File(c)]
                if a.ends_with("a.txt") && b.ends_with("b") && c.ends_with("c.png")
        ));
        assert_eq!(folder.selected_paths(), [dir.join("a.txt"), dir.join("b"), dir.join("c.png")]);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn selects_like_the_file_browser() {
        let dir = scratch("select");
        fs::create_dir_all(&dir).expect("folder");
        for name in ["a", "b", "c", "d"] {
            fs::write(dir.join(name), b"").expect("file");
        }
        let mut folder = Folder::new(Some(dir.clone()));
        folder.refresh();
        let selected = |folder: &Folder| (0..5).filter(|&i| folder.is_selected(i)).collect::<Vec<_>>();

        folder.press(1, false, false);
        assert_eq!(selected(&folder), [1]);
        folder.press(3, true, false);
        assert_eq!(selected(&folder), [1, 3]);
        folder.press(1, true, false);
        assert_eq!(selected(&folder), [3]);
        folder.press(0, false, true);
        assert_eq!(selected(&folder), [0, 1], "a run from the anchor, the Pool included");
        folder.press(3, true, true);
        assert_eq!(selected(&folder), [0, 1, 2, 3], "Ctrl+Shift adds a run");
        folder.clear();
        assert!(selected(&folder).is_empty());

        // A band replaces the selection, or with Ctrl adds to it.
        folder.press(1, false, false);
        folder.begin_band(false);
        folder.band([Item::Path(dir.join("b")), Item::Path(dir.join("c"))]);
        assert_eq!(selected(&folder), [2, 3]);
        folder.band([Item::Path(dir.join("c"))]);
        assert_eq!(selected(&folder), [3], "what the band leaves is let go");
        folder.begin_band(true);
        folder.band([Item::Pool]);
        assert_eq!(selected(&folder), [0, 3]);
        assert_eq!(folder.selected(), [Item::Pool, Item::Path(dir.join("c"))]);

        // A selected file that goes away stops being selected.
        folder.press(4, false, false);
        fs::remove_file(dir.join("d")).expect("remove");
        folder.refresh();
        assert!(selected(&folder).is_empty());
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// The test Pool: a scratch folder, never `~/Pool`.
    fn scratch_pool() -> io::Result<PathBuf> {
        let dir = std::env::temp_dir().join(format!("zyme-shell-desktop-pool-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    fn icons(dir: &Path) -> Icons {
        let (send, _) = futures_channel::mpsc::unbounded();
        let board = Clipboard::at(&dir.with_extension("run"));
        let mut icons = Icons::new(Some(dir.to_path_buf()), scratch_pool, board, Thumbnailer::new(send));
        icons.set_grid(8, 6);
        icons
    }

    /// Where `item` is drawn, as the UI would report the cell it's over.
    fn over(icons: &Icons, item: &Item) -> Option<(i32, i32)> {
        Some(icons.at(item))
    }

    fn index(icons: &Icons, path: &Path) -> usize {
        icons.folder.items().position(|item| item == Item::Path(path.to_path_buf())).expect("on the desktop")
    }

    #[test]
    fn drop_targets_are_undragged_folders_and_never_take_the_pool() {
        let dir = scratch("target");
        fs::create_dir_all(dir.join("f")).expect("folder");
        fs::create_dir_all(dir.join("x.zyme")).expect("bundle");
        fs::write(dir.join("x.zyme/manifest.json"), "{}").expect("manifest");
        fs::write(dir.join("a.txt"), b"").expect("file");
        let mut folder = Folder::new(Some(dir.clone()));
        folder.refresh();
        let (a, f, bundle) = (Item::Path(dir.join("a.txt")), Item::Path(dir.join("f")), Item::Path(dir.join("x.zyme")));

        assert_eq!(drop_target(&folder, std::slice::from_ref(&a), std::slice::from_ref(&f)), Some(f.clone()));
        assert_eq!(drop_target(&folder, std::slice::from_ref(&a), &[Item::Pool]), Some(Item::Pool));
        assert_eq!(drop_target(&folder, std::slice::from_ref(&f), std::slice::from_ref(&f)), None, "not into itself");
        assert_eq!(drop_target(&folder, std::slice::from_ref(&f), std::slice::from_ref(&a)), None, "a file isn't a folder");
        assert_eq!(drop_target(&folder, std::slice::from_ref(&a), std::slice::from_ref(&bundle)), None, "nor is a bundle");
        assert_eq!(drop_target(&folder, &[Item::Pool, a.clone()], std::slice::from_ref(&f)), None, "a dragged Pool goes nowhere");
        assert_eq!(drop_target(&folder, std::slice::from_ref(&a), &[]), None);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn drops_move_into_folders_copy_with_ctrl_and_land_in_the_pool() {
        let dir = scratch("drop");
        let pool = scratch_pool().expect("pool");
        let _ = fs::remove_dir_all(&pool);
        fs::create_dir_all(pool.join(zyme_pool::SOURCES)).expect("pool cache");
        fs::create_dir_all(dir.join("f")).expect("folder");
        fs::write(dir.join("f/a.txt"), b"old").expect("file");
        fs::write(dir.join("a.txt"), b"new").expect("file");
        fs::write(dir.join("b.png"), b"img").expect("file");
        let mut icons = icons(&dir);
        let f = Item::Path(dir.join("f"));

        // Moved into the folder: a clash takes ` 2`, and it leaves the
        // desktop and its saved layout.
        let a = index(&icons, &dir.join("a.txt"));
        icons.press(a, false, false);
        icons.drop_selection(a, (1, 0), over(&icons, &f), Paste::Move).expect("move");
        assert!(!dir.join("a.txt").exists());
        assert_eq!(fs::read(dir.join("f/a.txt")).expect("read"), b"old");
        assert_eq!(fs::read(dir.join("f/a 2.txt")).expect("read"), b"new");
        assert!(!icons.folder.contains(&dir.join("a.txt")));
        let layout = fs::read_to_string(dir.join(crate::arrange::FILE)).expect("layout");
        assert!(!layout.contains("a.txt") && layout.contains("b.png"), "{layout}");

        // Copied onto the Pool with Ctrl: it stays here too, and lands at
        // the top of the Pool, not in its cache.
        let b = index(&icons, &dir.join("b.png"));
        icons.press(b, false, false);
        icons.drop_selection(b, (0, -1), over(&icons, &Item::Pool), Paste::Copy).expect("copy");
        assert!(dir.join("b.png").exists());
        assert_eq!(fs::read(pool.join("b.png")).expect("read"), b"img");

        // Moved onto the Pool: the clash takes ` 2` there.
        icons.drop_selection(b, (0, -1), over(&icons, &Item::Pool), Paste::Move).expect("move");
        assert!(!dir.join("b.png").exists());
        assert!(pool.join("b 2.png").is_file());
        assert_eq!(fs::read_dir(pool.join(zyme_pool::SOURCES)).expect("cache").count(), 0);

        // A folder dropped on its own cell, or with the Pool in the
        // selection, only moves cells.
        let fi = index(&icons, &dir.join("f"));
        icons.press(fi, false, false);
        icons.drop_selection(fi, (0, 0), over(&icons, &f), Paste::Move).expect("stays");
        assert!(dir.join("f").is_dir());
        fs::create_dir(dir.join("g")).expect("folder");
        icons.tick();
        let g = Item::Path(dir.join("g"));
        icons.press(0, false, false);
        icons.press(index(&icons, &dir.join("f")), true, false);
        icons.drop_selection(0, (3, 3), over(&icons, &g), Paste::Move).expect("cells");
        assert!(dir.join("f").is_dir() && !dir.join("g/f").exists());

        fs::remove_dir_all(&dir).expect("cleanup");
        fs::remove_dir_all(&pool).expect("cleanup");
    }

    #[test]
    fn cut_elsewhere_pastes_here_into_free_cells_and_back() {
        let dir = scratch("clip");
        let elsewhere = scratch("clip-elsewhere");
        let run = dir.with_extension("run");
        let _ = fs::remove_dir_all(&run);
        fs::create_dir_all(&dir).expect("desktop");
        fs::create_dir_all(&elsewhere).expect("folder");
        fs::write(dir.join("a.txt"), b"here").expect("file");
        fs::write(elsewhere.join("a.txt"), b"there").expect("file");
        fs::write(elsewhere.join("b.png"), b"img").expect("file");
        let mut icons = icons(&dir);
        let board = Clipboard::at(&run);
        assert!(!icons.can_paste());
        assert_eq!(icons.paste(None), Ok(None), "nothing to paste");

        // Cut in another process (a zyme-files window): pasted here it moves,
        // takes ` 2` on a clash, lands nearest the menu's cell, is selected,
        // and the clipboard empties.
        let cut = Clip { paths: vec![elsewhere.join("a.txt"), elsewhere.join("b.png"), elsewhere.join("gone")], how: Paste::Move };
        board.write(&cut).expect("cut");
        assert!(icons.can_paste(), "another process's cut counts");
        let note = icons.paste(Some(Cell::new(4, 3))).expect("paste");
        assert_eq!(note.as_deref(), Some("1 item gone"));
        assert!(!elsewhere.join("a.txt").exists() && !elsewhere.join("b.png").exists());
        assert_eq!(fs::read(dir.join("a 2.txt")).expect("read"), b"there");
        assert_eq!(fs::read(dir.join("a.txt")).expect("read"), b"here");
        assert!(!icons.can_paste(), "a pasted cut is cleared");
        let (a2, b) = (Item::Path(dir.join("a 2.txt")), Item::Path(dir.join("b.png")));
        let mut cells = [icons.at(&a2), icons.at(&b)];
        cells.sort_unstable();
        assert_eq!(cells, [(3, 3), (4, 3)], "the free cells nearest the menu (ties go column-first)");
        assert_eq!(icons.folder.selected(), [a2.clone(), b.clone()]);
        assert_eq!(icons.at(&Item::Path(dir.join("a.txt"))), (0, 1), "the rest stay put");

        // The reverse: Cut here (the Pool isn't put on it), paste elsewhere.
        icons.press(0, true, false);
        assert_eq!(icons.clip(Paste::Move), Ok(2));
        let clip = board.read().expect("on the clipboard");
        assert_eq!(clip.paths, [dir.join("a 2.txt"), dir.join("b.png")]);
        clipboard::paste(&board, &clip, &elsewhere).expect("paste there");
        icons.tick();
        assert!(!icons.folder.contains(&dir.join("b.png")));
        assert!(elsewhere.join("b.png").is_file() && elsewhere.join("a 2.txt").is_file());

        // A copy stays, and Ctrl+V's paste takes the first free cells.
        icons.press(0, false, false);
        assert_eq!(icons.clip(Paste::Copy), Ok(0), "the Pool alone is never copied");
        board.write(&Clip { paths: vec![elsewhere.join("b.png")], how: Paste::Copy }).expect("copy");
        icons.paste(None).expect("paste");
        assert!(elsewhere.join("b.png").is_file() && dir.join("b.png").is_file());
        assert_eq!(icons.at(&b), (0, 2));
        assert!(icons.can_paste(), "a copy stays on the clipboard");

        fs::remove_dir_all(&dir).expect("cleanup");
        fs::remove_dir_all(&elsewhere).expect("cleanup");
        let _ = fs::remove_dir_all(&run);
    }

    #[cfg(unix)]
    #[test]
    fn a_refused_drop_says_why_and_leaves_the_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("refused");
        fs::create_dir_all(dir.join("locked")).expect("folder");
        fs::write(dir.join("a.txt"), b"").expect("file");
        fs::set_permissions(dir.join("locked"), fs::Permissions::from_mode(0o555)).expect("lock");
        let mut icons = icons(&dir);
        let a = index(&icons, &dir.join("a.txt"));
        icons.press(a, false, false);
        let done = icons.drop_selection(a, (0, 0), over(&icons, &Item::Path(dir.join("locked"))), Paste::Move);
        fs::set_permissions(dir.join("locked"), fs::Permissions::from_mode(0o755)).expect("unlock");
        // Root can write anywhere; then the move simply succeeds.
        if fs::metadata(dir.join("locked/a.txt")).is_err() {
            assert_eq!(done, Err("a.txt: permission denied".to_owned()));
            assert!(dir.join("a.txt").exists());
            assert!(icons.folder.contains(&dir.join("a.txt")));
        }
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
