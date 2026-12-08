//! The desktop: the launcher (Files, on `~/Zyme`), pinned first, the Trash after it,
//! then the
//! contents of the platform's Desktop folder (`~/Desktop`, or the XDG user dir
//! when one is set; the Desktop folder on macOS and Windows).
//!
//! [`Folder`] is the state with no UI in it: what's in the folder, in order,
//! and what's selected, so both are tested without a window. [`Desktop`]
//! turns it into the rows `desktop-icons.slint` draws, with thumbnails from
//! `zyme-thumbs`.
//!
//! The folder is watched by polling on the shell's one-second tick: a cheap
//! stamp of names, kinds and modification times (`zyme_filing::listing::Stamp`,
//! the one `zyme-files` polls with too), and a full read only
//! when that changes. *No new dependency or platform watcher, the same on
//! every platform, and a Desktop folder is small.*
//!
//! "New folder" names first and asks after: it makes `untitled folder` (or
//! `untitled folder 2`…) through `zyme_filing::ops`, the file browser's own
//! operations, and puts that icon into inline rename. Enter renames it,
//! Escape keeps the name it has.
//!
//! An icon's own menu (and its keys) act on the selection: Open opens each
//! selected icon as a double-click would, Rename puts the one selected entry
//! into the same inline rename, and Move to trash sends the selected entries
//! to the platform's trash through `zyme_filing::ops::trash`. The launcher
//! is never renamed, copied, cut or trashed, and takes no drops: it only
//! opens `zyme-files` on `~/Zyme` (the library's launcher until [47]
//! retired it into Files).
//!
//! The Trash is pinned like the launcher and moved like any icon. It opens
//! `zyme-files --trash`, its menu adds Empty trash (asked first, by the
//! UI), and it's never renamed, copied or trashed. Things dragged onto it go
//! to the trash. Whether it's full is read on the one-second tick, for its
//! glyph.
//!
//! Where each icon sits is [`Arrangement`]'s: a snapping grid, remembered in
//! the folder's hidden `.zyme-desktop.json`. Icons are dragged (the whole
//! selection, keeping its shape) and dropped onto free cells, and a band
//! dragged over bare wallpaper selects what it covers. From the keyboard,
//! Ctrl+A selects every icon and the arrows step to the nearest icon that
//! way ([`Arrangement::toward`]); with Shift they grow the selection over
//! the cells from the anchor, as a band would.
//!
//! A drag let go over a folder puts what's dragged in it instead
//! ([`drop_target`]): moved, or copied with Ctrl, through
//! `zyme_filing::ops::paste`, which never overwrites (`scan 2.png`), refuses a
//! folder into itself and copies then deletes across disks. A dragged
//! launcher goes into nothing: it only moves cells.
//!
//! Copy and Cut put the selected entries on the clipboard every Zyme process
//! shares (`zyme_filing::clipboard`, a file in the runtime folder), and Paste
//! takes whatever is on it, from here or from a `zyme-files` window, into
//! the Desktop folder by the same `ops::paste` rules: a cut is moved and then
//! cleared, paths that have gone are skipped and said. What lands takes the
//! free cell nearest where the menu was opened, or the first free cells for
//! Ctrl+V, and is selected. The launcher is never cut or copied.
//!
//! Files dragged onto the wallpaper from another program (`--panels` only,
//! through `panels.rs`) follow the same paths: over a folder or the Trash ([`drop_target`], with nothing of the desktop's own being
//! dragged) they go into it; over bare wallpaper they go into the Desktop
//! folder through `ops::paste` and land at the free cell nearest the drop,
//! selected. Where the pointer is maps to a cell with the grid's own
//! measures ([`Tiles`], read from the UI), and while the drag hovers the
//! target, or the cell it would land in, is lit ([`Aim`]).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use slint::{Image, Model, ModelRc, SharedPixelBuffer, SharedString, VecModel};
use zyme_filing::clipboard::{self, Clip, Clipboard};
use zyme_filing::kinds;
use zyme_filing::listing::{self, Entry, Stamp};
use zyme_filing::ops::{self, Paste};
use zyme_io::config::Entries;
use zyme_thumbs::{self as thumbs, Thumbnailer};

use crate::DesktopItem;
use crate::apps::AppInfo;
use crate::arrange::{Arrangement, Cell, Grid};

/// What an icon stands for. Selection is kept by item, not by position, so
/// it survives the folder changing under it.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Item {
    /// The launcher: Files on `~/Zyme`, where the library's launcher and,
    /// before it, the Pool's folder used to be.
    Launcher,
    Trash,
    /// An app pinned to the desktop ([511]), by its `.desktop` id.
    App(String),
    Path(PathBuf),
}

/// The icons pinned ahead of the folder's entries: the launcher,
/// then the Trash. The apps pinned to the desktop come after them.
pub const PINNED: usize = 2;

/// An app pinned to the desktop ([511]), as the registry gives it: what
/// its icon draws and what it opens.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PinnedApp {
    /// Its `.desktop` id, as `settings.json`'s `desktop` area keeps it.
    pub desktop: String,
    /// The id the shell starts it and knows its windows by.
    pub id: String,
    pub name: String,
    pub glyph: String,
    /// Its Plain icon, or "" for its glyph.
    pub icon: String,
    /// Its documentation entry, where Docs has one.
    pub docs: Option<String>,
}

impl From<&AppInfo> for PinnedApp {
    fn from(app: &AppInfo) -> Self {
        PinnedApp {
            desktop: app.desktop.clone(),
            id: app.id.clone(),
            name: app.name.clone(),
            glyph: app.glyph.clone(),
            icon: app.icon.clone(),
            docs: app.docs.clone(),
        }
    }
}

/// The apps pinned to the desktop that are installed, in the order added
/// (`settings.json`'s `desktop` area, [511]): a pin whose app isn't
/// installed isn't shown, and one named twice is shown once.
pub fn pinned_apps(registry: &[AppInfo], pins: &[String]) -> Vec<PinnedApp> {
    let mut shown: Vec<PinnedApp> = Vec::new();
    for pin in pins {
        if let Some(app) = registry.iter().find(|app| app.desktop == *pin)
            && !shown.iter().any(|earlier| earlier.desktop == app.desktop)
        {
            shown.push(PinnedApp::from(app));
        }
    }
    shown
}

/// What a double-click on an icon does.
pub enum Open {
    Launcher,
    Trash,
    /// Start the app with this id, or raise its oldest window.
    App(String),
    Folder(PathBuf),
    File(PathBuf),
}

/// What the UI needs to draw the icon menu and guard its keys.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Summary {
    /// How many icons are selected, the launcher included.
    pub selected: usize,
    /// The launcher is one of them.
    pub launcher: bool,
    /// The Trash is one of them.
    pub trash: bool,
    /// How many of them are apps pinned to the desktop.
    pub apps: usize,
    /// An icon's name is being edited in place.
    pub renaming: bool,
}

/// What "New folder" calls a folder before it's renamed.
pub const UNTITLED: &str = "untitled folder";

/// The platform's Desktop folder. Linux without a `user-dirs.dirs` entry
/// falls back to `~/Desktop`.
pub fn location() -> Option<PathBuf> {
    dirs::desktop_dir().or_else(|| dirs::home_dir().map(|home| home.join("Desktop")))
}

pub struct Folder {
    dir: Option<PathBuf>,
    /// The apps pinned to the desktop that are installed, in the order added.
    apps: Vec<PinnedApp>,
    /// The folder's visible entries, sorted by name.
    entries: Vec<Entry>,
    stamp: Option<Stamp>,
    selection: HashSet<Item>,
    /// Where a Shift-press's run starts.
    anchor: Option<Item>,
    /// Where the arrow keys go from: the icon they last moved to, else the
    /// anchor.
    cursor: Option<Item>,
    /// What was selected when a band began, which the band adds to.
    band_base: HashSet<Item>,
}

impl Folder {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Folder {
            dir,
            apps: Vec::new(),
            entries: Vec::new(),
            stamp: None,
            selection: HashSet::new(),
            anchor: None,
            cursor: None,
            band_base: HashSet::new(),
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn apps(&self) -> &[PinnedApp] {
        &self.apps
    }

    /// Where the folder's entries start: after the launcher, the Trash and
    /// the pinned apps.
    pub fn first_entry(&self) -> usize {
        PINNED + self.apps.len()
    }

    /// The pinned apps are these now. True when they changed; what was
    /// selected and has gone stops being selected.
    pub fn set_apps(&mut self, apps: Vec<PinnedApp>) -> bool {
        if self.apps == apps {
            return false;
        }
        self.apps = apps;
        self.forget_gone();
        true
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
        // Dot files are never shown, so they never count as a change.
        let stamp = Stamp::of(dir, false);
        if self.stamp.as_ref() == Some(&stamp) {
            return false;
        }
        let mut entries = listing::read(dir).unwrap_or_default();
        entries.retain(|entry| !entry.hidden());
        entries.sort_by(|a, b| listing::natural(&a.name, &b.name));
        self.entries = entries;
        self.stamp = Some(stamp);
        self.forget_gone();
        true
    }

    /// What was selected and has gone stops being selected.
    fn forget_gone(&mut self) {
        let present: HashSet<Item> = self.items().collect();
        self.selection.retain(|item| present.contains(item));
        if self.anchor.as_ref().is_some_and(|anchor| !present.contains(anchor)) {
            self.anchor = None;
        }
        if self.cursor.as_ref().is_some_and(|cursor| !present.contains(cursor)) {
            self.cursor = None;
        }
    }

    /// Every icon in layout order: the launcher, the Trash, the pinned
    /// apps, then the entries.
    pub fn items(&self) -> impl Iterator<Item = Item> + '_ {
        [Item::Launcher, Item::Trash]
            .into_iter()
            .chain(self.apps.iter().map(|app| Item::App(app.desktop.clone())))
            .chain(self.entries.iter().map(|entry| Item::Path(entry.path.clone())))
    }

    pub fn item(&self, index: usize) -> Option<Item> {
        match index {
            0 => Some(Item::Launcher),
            1 => Some(Item::Trash),
            _ if index < self.first_entry() => self.apps.get(index - PINNED).map(|app| Item::App(app.desktop.clone())),
            _ => self.entries.get(index - self.first_entry()).map(|entry| Item::Path(entry.path.clone())),
        }
    }

    fn index_of(&self, item: &Item) -> Option<usize> {
        match item {
            Item::Launcher => Some(0),
            Item::Trash => Some(1),
            Item::App(desktop) => self.apps.iter().position(|app| app.desktop == *desktop).map(|i| i + PINNED),
            Item::Path(path) => {
                self.entries.iter().position(|entry| entry.path == *path).map(|i| i + self.first_entry())
            }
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
        self.cursor = None;
    }

    pub fn clear(&mut self) {
        self.selection.clear();
        self.anchor = None;
        self.cursor = None;
    }

    /// Ctrl+A: every icon, the launcher and the Trash included (what can't
    /// be renamed, copied or trashed still isn't).
    pub fn select_everything(&mut self) {
        let items: Vec<Item> = self.items().collect();
        self.select_all(items);
    }

    /// Where an arrow key goes from: the icon arrows last moved to, else
    /// where the last press was.
    pub fn cursor(&self) -> Option<&Item> {
        self.cursor.as_ref().or(self.anchor.as_ref())
    }

    /// An arrow key moved to `item`: only it is selected, and a Shift-run
    /// starts from it.
    pub fn step_to(&mut self, item: Item) {
        self.select(item.clone());
        self.cursor = Some(item);
    }

    /// Shift and an arrow key moved to `item`: `run`, the icons between the
    /// anchor (else `from`, where the arrow went from) and `item`, is
    /// selected, and the anchor stays.
    pub fn extend_to(&mut self, from: Item, item: Item, run: impl IntoIterator<Item = Item>) {
        if self.anchor.is_none() {
            self.anchor = Some(from);
        }
        self.selection = run.into_iter().collect();
        self.cursor = Some(item);
    }

    /// Where a Shift-run starts.
    pub fn anchor(&self) -> Option<&Item> {
        self.anchor.as_ref()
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
        self.cursor = None;
    }

    /// Selects only `item`.
    fn select(&mut self, item: Item) {
        self.selection.clear();
        self.selection.insert(item.clone());
        self.anchor = Some(item);
        self.cursor = None;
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

    pub fn launcher_selected(&self) -> bool {
        self.selection.contains(&Item::Launcher)
    }

    pub fn trash_selected(&self) -> bool {
        self.selection.contains(&Item::Trash)
    }

    /// The selected pinned apps' `.desktop` ids, in layout order.
    pub fn selected_apps(&self) -> Vec<String> {
        self.apps
            .iter()
            .filter(|app| self.selection.contains(&Item::App(app.desktop.clone())))
            .map(|app| app.desktop.clone())
            .collect()
    }

    /// The one selected icon, when it's a pinned app.
    pub fn selected_app(&self) -> Option<&PinnedApp> {
        match self.selection.iter().collect::<Vec<_>>().as_slice() {
            [Item::App(desktop)] => self.apps.iter().find(|app| app.desktop == *desktop),
            _ => None,
        }
    }

    /// The selected entries, in layout order. The launcher and the Trash aren't
    /// entries, so they're never among them: they can't be renamed or
    /// trashed from here.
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
        (0..self.entries.len() + self.first_entry())
            .filter(|&index| self.is_selected(index))
            .filter_map(|index| self.opening(index))
            .collect()
    }

    /// Moves the selected entries to the trash. A selected launcher or Trash
    /// stays where it is. Returns how many went.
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
    /// real folders (bundles are files here).
    pub fn is_folder(&self, item: &Item) -> bool {
        match item {
            Item::Launcher | Item::Trash | Item::App(_) => false,
            Item::Path(path) => self.entries.iter().any(|entry| entry.path == *path && entry.dir),
        }
    }

    /// Whether things can be dropped on `item`: a folder, or the Trash.
    pub fn takes_drops(&self, item: &Item) -> bool {
        *item == Item::Trash || self.is_folder(item)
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
            0 => Some(Open::Launcher),
            1 => Some(Open::Trash),
            _ if index < self.first_entry() => self.apps.get(index - PINNED).map(|app| Open::App(app.id.clone())),
            _ => {
                let entry = self.entries.get(index - self.first_entry())?;
                let path = entry.path.clone();
                Some(if entry.dir { Open::Folder(path) } else { Open::File(path) })
            }
        }
    }
}

/// What a drop puts the dragged icons (`movers`) into, given what's drawn in
/// the cell under the pointer (`under`): a folder or the Trash that isn't
/// itself being dragged. A dragged launcher, Trash or pinned app goes into
/// nothing, so then nothing is a target and the drop only moves cells.
pub fn drop_target(folder: &Folder, movers: &[Item], under: &[Item]) -> Option<Item> {
    if movers.iter().any(|item| matches!(item, Item::Launcher | Item::Trash | Item::App(_))) {
        return None;
    }
    under.iter().find(|item| !movers.contains(item) && folder.takes_drops(item)).cloned()
}

/// The icons' grid on screen, as the UI lays it out (`DesktopIcons`):
/// where the first tile's top left corner is, the distance from one cell to
/// the next, and a tile's size (the rest of the pitch is the gap). Logical
/// pixels, on the surface the drag is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tiles {
    pub left: f32,
    pub top: f32,
    pub pitch: f32,
    pub tile: f32,
}

impl Tiles {
    /// The cell whose tile `(x, y)` is on, or `None` in the margin or a gap:
    /// the same test as the UI's `aim` for the desktop's own drags.
    pub fn under(&self, x: f32, y: f32) -> Option<(i32, i32)> {
        let (x, y) = (x - self.left, y - self.top);
        if x < 0.0 || y < 0.0 || self.pitch <= 0.0 {
            return None;
        }
        let (col, row) = ((x / self.pitch).floor(), (y / self.pitch).floor());
        let on_tile = x - col * self.pitch < self.tile && y - row * self.pitch < self.tile;
        on_tile.then_some((col as i32, row as i32))
    }

    /// The cell `(x, y)` is in, gaps included and the margin counting as
    /// the nearest cell, as for the wallpaper menu's New folder.
    pub fn nearest(&self, x: f32, y: f32) -> Cell {
        let cell = |at: f32| if self.pitch > 0.0 { (at / self.pitch).floor().max(0.0) as u32 } else { 0 };
        Cell::new(cell(x - self.left), cell(y - self.top))
    }
}

/// Where a drag from another program would go if let go now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    /// Into the icon at this index (a folder or the Trash).
    Into(usize),
    /// Onto the desktop, landing at this cell.
    At(Cell),
    /// Nowhere: there's no Desktop folder.
    Nowhere,
}

/// Whether the trash is empty, asked once a second for the Trash's glyph.
pub type TrashEmpty = fn() -> bool;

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
    /// Whether the trash is empty, and what it was last time it was asked.
    trash_empty: TrashEmpty,
    trash_full: bool,
    /// The file clipboard shared with zyme-files and the rest.
    clipboard: Clipboard,
    /// Whether the pinned apps have been given yet: the first time they're
    /// the ones the shell starts with, not new pins ([511]).
    apps_known: bool,
}

impl Icons {
    pub fn new(dir: Option<PathBuf>, trash_empty: TrashEmpty, clipboard: Clipboard, thumbnailer: Thumbnailer) -> Self {
        let arrangement = Arrangement::load(dir.clone());
        let mut desktop = Icons {
            folder: Folder::new(dir),
            rows: Rc::default(),
            thumbnailer,
            thumbs: HashMap::new(),
            renaming: None,
            arrangement,
            trash_empty,
            trash_full: !trash_empty(),
            clipboard,
            apps_known: false,
        };
        desktop.folder.refresh();
        desktop.rebuild();
        desktop
    }

    /// The apps pinned to the desktop that are installed, in the order
    /// added, as `settings.json` holds them now ([511]). A new one takes the
    /// first free cell, column-first, and the layout is saved, as it is
    /// when one leaves; everything else stays where it's drawn. The first
    /// time, at the shell's start, they're simply laid out after the Trash.
    pub fn set_apps(&mut self, apps: Vec<PinnedApp>) {
        let first = !std::mem::replace(&mut self.apps_known, true);
        let before: HashSet<Item> = self.folder.items().collect();
        if !self.folder.set_apps(apps) {
            return;
        }
        if first {
            self.arrangement.sync_afresh(self.folder.items());
            self.rebuild();
            return;
        }
        // The layout hasn't heard yet, so this pins what's drawn now.
        self.arrangement.pin();
        self.arrangement.sync(self.folder.items());
        let new: Vec<Item> = self.folder.items().filter(|item| !before.contains(item)).collect();
        for item in new {
            self.arrangement.put_at(item, None);
        }
        self.arrangement.save();
        self.rebuild();
    }

    /// The selected pinned apps' `.desktop` ids: what Remove from desktop
    /// (and Delete) takes off it.
    pub fn selected_apps(&self) -> Vec<String> {
        self.folder.selected_apps()
    }

    /// The one selected icon's pinned app, if that's what it is.
    pub fn selected_app(&self) -> Option<&PinnedApp> {
        self.folder.selected_app()
    }

    /// The icons' area has room for `cols` by `rows` cells.
    pub fn set_grid(&mut self, cols: u32, rows: u32) {
        if self.arrangement.set_grid(Grid::new(cols, rows)) {
            self.place();
        }
    }

    /// A drop: icon `index` was dragged `by` cells (columns, rows), and the
    /// rest of the selection with it, and let go over cell `over` (when the
    /// pointer was on a tile there). Over a folder, what's
    /// dragged goes in it (`how`: moved, or copied with Ctrl). Otherwise each
    /// lands on the nearest free cell. Either way the layout is saved.
    pub fn drop_selection(
        &mut self,
        index: usize,
        by: (i32, i32),
        over: Option<(i32, i32)>,
        how: Paste,
    ) -> Result<(), String> {
        let Some(anchor) = self.folder.item(index) else { return Ok(()) };
        let mut movers = self.folder.selected();
        if !movers.contains(&anchor) {
            movers = vec![anchor.clone()];
        }
        let under = over.map(|cell| self.arrangement.within(cell, cell)).unwrap_or_default();
        if let Some(target) = drop_target(&self.folder, &movers, &under) {
            let sources: Vec<PathBuf> = movers
                .iter()
                .filter_map(|item| match item {
                    Item::Path(path) => Some(path.clone()),
                    Item::Launcher | Item::Trash | Item::App(_) => None,
                })
                .collect();
            return self.put_into(&target, &sources, how);
        }
        self.arrangement.move_items(&anchor, by, &movers);
        self.arrangement.save();
        self.place();
        Ok(())
    }

    /// Where files dragged from another program would go if let go with
    /// the pointer on the tile in cell `over` (if on one) and in cell
    /// `near`: into the folder or Trash drawn there, or else onto the
    /// free cell nearest `near`.
    pub fn aim(&self, over: Option<(i32, i32)>, near: Cell) -> Aim {
        let under = over.map(|cell| self.arrangement.within(cell, cell)).unwrap_or_default();
        if let Some(target) = drop_target(&self.folder, &[], &under) {
            return self.folder.items().position(|item| item == target).map_or(Aim::Nowhere, Aim::Into);
        }
        if self.folder.dir().is_none() {
            return Aim::Nowhere;
        }
        Aim::At(self.arrangement.free_near(near))
    }

    /// Files dragged from another program, let go as for [`aim`](Self::aim):
    /// moved or copied (`how`) into the folder, or to the trash,
    /// or into the Desktop folder, where each lands at the free cell nearest
    /// `near` and what landed becomes the selection. One already in the
    /// Desktop folder and moved just changes cells.
    pub fn drop_paths(
        &mut self,
        paths: &[PathBuf],
        over: Option<(i32, i32)>,
        near: Cell,
        how: Paste,
    ) -> Result<(), String> {
        let under = over.map(|cell| self.arrangement.within(cell, cell)).unwrap_or_default();
        if let Some(target) = drop_target(&self.folder, &[], &under) {
            return self.put_into(&target, paths, how);
        }
        let dir = self.folder.dir().ok_or("there's no desktop folder")?.to_path_buf();
        // Everything else stays where it's drawn now.
        self.arrangement.pin();
        let done = self.folder.put_into(paths, &dir, how);
        self.arrangement.sync(self.folder.items());
        let landed: Vec<Item> = match &done {
            Ok(landed) => {
                landed.iter().filter(|path| self.folder.contains(path)).map(|path| Item::Path(path.clone())).collect()
            }
            Err(_) => Vec::new(),
        };
        for item in &landed {
            self.arrangement.put_at(item.clone(), Some(near));
        }
        self.arrangement.save();
        if !landed.is_empty() {
            self.folder.select_all(landed);
        }
        if self.renaming.as_deref().is_some_and(|path| !self.folder.contains(path)) {
            self.renaming = None;
        }
        self.rebuild();
        done.map(drop)
    }

    /// Puts `sources` into `target`, a folder, or sends them to
    /// the trash for the Trash (Ctrl or not: nothing is copied into the
    /// trash). What stays keeps its cell; what went leaves the layout.
    fn put_into(&mut self, target: &Item, sources: &[PathBuf], how: Paste) -> Result<(), String> {
        let dest = match target {
            // Take no drops: `drop_target` never picks them.
            Item::Launcher | Item::App(_) => return Ok(()),
            Item::Trash => None,
            Item::Path(path) => Some(path.clone()),
        };
        self.arrangement.pin();
        let done = match dest {
            Some(dest) => self.folder.put_into(sources, &dest, how).map(drop),
            None => {
                let done = ops::trash(sources);
                self.folder.refresh();
                self.check_trash();
                done
            }
        };
        self.arrangement.sync(self.folder.items());
        self.arrangement.save();
        if self.renaming.as_deref().is_some_and(|path| !self.folder.contains(path)) {
            self.renaming = None;
        }
        self.rebuild();
        done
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
        self.check_trash();
    }

    /// Asks whether the trash is full and, when that changed, redraws the
    /// Trash's glyph.
    fn check_trash(&mut self) {
        let full = !(self.trash_empty)();
        if full == self.trash_full {
            return;
        }
        self.trash_full = full;
        if let Some(mut row) = self.rows.row_data(1) {
            row.full = full;
            self.rows.set_row_data(1, row);
        }
    }

    /// The Docs entry the icon menu's "Show documentation" opens ([266]):
    /// when the one thing selected is one of Zyme's kinds of file
    /// (`zyme_filing::kinds`: a piece, a board, a brush, a folder some app
    /// reads or writes, a cutout library), or any other folder, which
    /// opens the file manager's page ([297]). `roles` reads `io.json`'s
    /// entries, asked only for a folder (not a bundle), the one kind they
    /// decide; `zyme` is
    /// `~/Zyme`. Whether the page is there is the caller's to ask.
    pub fn docs_entry(&self, roles: impl FnOnce() -> Entries, zyme: Option<&Path>) -> Option<&'static str> {
        let path = self.folder.renamable()?;
        let folder = path.is_dir() && !listing::is_bundle(path);
        let roles = if folder { roles() } else { Entries::new() };
        kinds::docs(path, &roles, zyme)
    }

    /// Whether the trash holds anything, as of the last check.
    pub fn trash_full(&self) -> bool {
        self.trash_full
    }

    /// Empty trash (the Trash's menu, once confirmed): everything in it is
    /// deleted for good. Returns how many things went.
    pub fn empty_trash(&mut self) -> Result<usize, String> {
        let done = ops::empty_trash();
        self.check_trash();
        done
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
    /// there's nothing to name (several selected, the launcher, or a name already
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
        self.check_trash();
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

    /// What a drag leaving the wallpaper carries to other programs: the
    /// selected entries. The launcher and the Trash never go out; with only
    /// them selected there's nothing to carry, and the drag stays on the
    /// wallpaper.
    pub fn drag_out_paths(&self) -> Vec<PathBuf> {
        self.folder.selected_paths()
    }

    /// Copy or Cut (Ctrl+C, Ctrl+X, or the icon menu): the selected entries
    /// replace whatever is on the shared clipboard. A selected launcher stays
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
            Ok(pasted) => pasted
                .landed
                .iter()
                .filter(|path| self.folder.contains(path))
                .map(|path| Item::Path(path.clone()))
                .collect(),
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
            launcher: self.folder.launcher_selected(),
            trash: self.folder.trash_selected(),
            apps: self.folder.selected_apps().len(),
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

    /// Ctrl+A: every icon is selected.
    pub fn select_all(&mut self) {
        self.folder.select_everything();
        self.mark();
    }

    /// An arrow key, `by` one cell (columns, rows): the selection moves to
    /// the nearest icon that way ([`Arrangement::toward`]), or with Shift
    /// (`extend`) grows to every icon in the cells between the anchor and
    /// it, as a band would. With none that way it stays where it is. With
    /// nowhere to go from, the first icon, top left, is selected.
    pub fn step(&mut self, by: (i32, i32), extend: bool) {
        let from = self.folder.cursor().filter(|item| self.arrangement.cell(item).is_some()).cloned();
        let Some(from) = from else {
            let first = self
                .folder
                .items()
                .filter_map(|item| Some((self.arrangement.cell(&item)?, item)))
                .min_by_key(|(cell, _)| *cell);
            if let Some((_, item)) = first {
                self.folder.step_to(item);
                self.mark();
            }
            return;
        };
        let to = self.arrangement.toward(&from, by).unwrap_or_else(|| from.clone());
        if extend {
            let start = self.folder.anchor().filter(|item| self.arrangement.cell(item).is_some()).cloned();
            let start = start.unwrap_or_else(|| from.clone());
            let (a, b) = (self.at(&start), self.at(&to));
            let run = self.arrangement.within((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));
            self.folder.extend_to(start, to, run);
        } else {
            self.folder.step_to(to);
        }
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

    fn launcher_row(&self) -> DesktopItem {
        let (col, row) = self.at(&Item::Launcher);
        // Drawn as the desktop's folder, the way into your folders, with
        // Files' own icon (its X-Zyme-Icon, [338]) inside so it's told apart
        // from one; its glyph (X-Zyme-Glyph) where the icon isn't drawn. Not
        // `folder`: it takes no drops.
        DesktopItem {
            name: "Files".into(),
            launcher: true,
            glyph: "Fi".into(),
            icon: "files".into(),
            selected: self.folder.is_selected(0),
            col,
            row,
            ..Default::default()
        }
    }

    fn trash_row(&self) -> DesktopItem {
        let (col, row) = self.at(&Item::Trash);
        DesktopItem {
            name: "Trash".into(),
            trash: true,
            full: self.trash_full,
            selected: self.folder.is_selected(1),
            col,
            row,
            ..Default::default()
        }
    }

    /// A pinned app ([511]): its Plain icon at 48px, flat ink, or its glyph
    /// as type, named as the start menu names it.
    fn app_row(&self, index: usize, app: &PinnedApp) -> DesktopItem {
        let (col, row) = self.at(&Item::App(app.desktop.clone()));
        DesktopItem {
            name: app.name.as_str().into(),
            app: true,
            glyph: app.glyph.as_str().into(),
            icon: app.icon.as_str().into(),
            selected: self.folder.is_selected(index),
            col,
            row,
            ..Default::default()
        }
    }

    fn row(&self, index: usize, entry: &Entry) -> DesktopItem {
        let thumb = self.thumbs.get(&entry.path).and_then(|thumb| thumb.image.clone());
        let (col, row) = self.at(&Item::Path(entry.path.clone()));
        DesktopItem {
            col,
            row,
            name: entry.name.as_str().into(),
            folder: entry.dir,
            launcher: false,
            app: false,
            icon: SharedString::new(),
            trash: false,
            full: false,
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
        let first = self.folder.first_entry();
        let rows: Vec<DesktopItem> = [self.launcher_row(), self.trash_row()]
            .into_iter()
            .chain(self.folder.apps().iter().enumerate().map(|(i, app)| self.app_row(i + PINNED, app)))
            .chain(entries.iter().enumerate().map(|(i, entry)| self.row(i + first, entry)))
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
            let first = self.folder.first_entry();
            let renaming = index >= first
                && self.renaming.as_ref().is_some_and(|path| {
                    self.folder.entries().get(index - first).is_some_and(|entry| entry.path == *path)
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
        let image = done.pixels.map(|pixels| {
            Image::from_rgba8(SharedPixelBuffer::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height()))
        });
        let index = position + self.folder.first_entry();
        if let Some(image) = &image
            && let Some(mut row) = self.rows.row_data(index)
        {
            row.thumb = image.clone();
            row.has_thumb = true;
            self.rows.set_row_data(index, row);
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
    fn opens_files_folders_and_files() {
        let dir = scratch("open");
        fs::create_dir_all(dir.join("b")).expect("folder");
        fs::write(dir.join("a.txt"), b"").expect("file");
        let mut folder = Folder::new(Some(dir.clone()));
        folder.refresh();
        assert!(matches!(folder.opening(0), Some(Open::Launcher)));
        assert!(matches!(folder.opening(1), Some(Open::Trash)));
        assert!(matches!(folder.opening(2), Some(Open::File(path)) if path.ends_with("a.txt")));
        assert!(matches!(folder.opening(3), Some(Open::Folder(path)) if path.ends_with("b")));
        assert!(folder.opening(4).is_none());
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
        assert!(folder.is_selected(3) && !folder.is_selected(2), "the new one is selected");

        assert!(folder.rename(&second, UNTITLED).is_err(), "a taken name is refused");
        let renamed = folder.rename(&second, "Refs").expect("rename");
        assert!(renamed.is_dir() && !second.exists());
        assert_eq!(names(&folder), ["Refs", "untitled folder"]);
        assert!(folder.is_selected(2), "the renamed folder stays selected");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn icon_actions_follow_the_selection_and_spare_the_launcher() {
        let dir = scratch("actions");
        fs::create_dir_all(dir.join("b")).expect("folder");
        fs::write(dir.join("a.txt"), b"").expect("file");
        fs::write(dir.join("c.png"), b"").expect("file");
        let mut folder = Folder::new(Some(dir.clone()));
        folder.refresh();

        // The launcher alone: it opens, and there's nothing to rename or trash.
        folder.press(0, false, false);
        assert_eq!(folder.selected_count(), 1);
        assert!(folder.launcher_selected());
        assert!(matches!(folder.openings().as_slice(), [Open::Launcher]));
        assert!(folder.renamable().is_none());
        assert!(folder.selected_paths().is_empty());
        assert_eq!(folder.trash(), Ok(0), "the launcher can't be trashed");

        // The Trash alone: the same, and it opens the trash.
        folder.press(1, false, false);
        assert!(folder.trash_selected() && !folder.launcher_selected());
        assert!(matches!(folder.openings().as_slice(), [Open::Trash]));
        assert!(folder.renamable().is_none());
        assert!(folder.selected_paths().is_empty());
        assert_eq!(folder.trash(), Ok(0), "the Trash can't be trashed");

        // One entry: it renames.
        folder.press(3, false, false);
        assert_eq!(folder.renamable(), Some(dir.join("b").as_path()));

        // Several: they all open and all go to the trash, but none renames,
        // and a selected launcher or Trash is left out of the trash.
        folder.press(0, false, true);
        folder.press(4, true, false);
        assert_eq!(folder.selected_count(), 5);
        assert!(folder.renamable().is_none());
        assert!(matches!(
            folder.openings().as_slice(),
            [Open::Launcher, Open::Trash, Open::File(a), Open::Folder(b), Open::File(c)]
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
        let selected = |folder: &Folder| (0..6).filter(|&i| folder.is_selected(i)).collect::<Vec<_>>();

        folder.press(2, false, false);
        assert_eq!(selected(&folder), [2]);
        folder.press(4, true, false);
        assert_eq!(selected(&folder), [2, 4]);
        folder.press(2, true, false);
        assert_eq!(selected(&folder), [4]);
        folder.press(0, false, true);
        assert_eq!(selected(&folder), [0, 1, 2], "a run from the anchor, the launcher and Trash included");
        folder.press(4, true, true);
        assert_eq!(selected(&folder), [0, 1, 2, 3, 4], "Ctrl+Shift adds a run");
        folder.clear();
        assert!(selected(&folder).is_empty());

        // A band replaces the selection, or with Ctrl adds to it.
        folder.press(2, false, false);
        folder.begin_band(false);
        folder.band([Item::Path(dir.join("b")), Item::Path(dir.join("c"))]);
        assert_eq!(selected(&folder), [3, 4]);
        folder.band([Item::Path(dir.join("c"))]);
        assert_eq!(selected(&folder), [4], "what the band leaves is let go");
        folder.begin_band(true);
        folder.band([Item::Launcher]);
        assert_eq!(selected(&folder), [0, 4]);
        assert_eq!(folder.selected(), [Item::Launcher, Item::Path(dir.join("c"))]);

        // A selected file that goes away stops being selected.
        folder.press(5, false, false);
        fs::remove_file(dir.join("d")).expect("remove");
        folder.refresh();
        assert!(selected(&folder).is_empty());
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// The test trash: a scratch `XDG_DATA_HOME`, set once for the whole
    /// test process before anything is trashed, so the real trash is never
    /// touched. Desktops under the same temp folder trash into it.
    fn scratch_trash() -> &'static Path {
        static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        HOME.get_or_init(|| {
            let home = std::env::temp_dir().join(format!("zyme-shell-desktop-data-{}", std::process::id()));
            let _ = fs::remove_dir_all(&home);
            fs::create_dir_all(&home).expect("scratch data home");
            // SAFETY: set once, before any test trashes anything, and only
            // ever to this one value.
            unsafe { std::env::set_var("XDG_DATA_HOME", &home) };
            home
        })
    }

    /// Whether the scratch trash is empty (the machine's other trash
    /// folders don't count here).
    fn scratch_trash_empty() -> bool {
        fs::read_dir(scratch_trash().join("Trash/files")).map_or(true, |mut items| items.next().is_none())
    }

    fn icons(dir: &Path) -> Icons {
        icons_from(dir)
    }

    /// The desktop as a shell starting on `dir` makes it.
    fn icons_from(dir: &Path) -> Icons {
        scratch_trash();
        let (send, _) = futures_channel::mpsc::unbounded();
        let board = Clipboard::at(&dir.with_extension("run"));
        let mut icons = Icons::new(Some(dir.to_path_buf()), scratch_trash_empty, board, Thumbnailer::new(send));
        icons.set_grid(8, 6);
        icons
    }

    /// Where `item` is drawn, as the UI would report the cell it's over.
    fn over(icons: &Icons, item: &Item) -> Option<(i32, i32)> {
        Some(icons.at(item))
    }

    /// The cell `item` is drawn in.
    fn cell(icons: &Icons, item: &Item) -> Cell {
        let (col, row) = icons.at(item);
        Cell::new(u32::try_from(col).expect("on the grid"), u32::try_from(row).expect("on the grid"))
    }

    fn index(icons: &Icons, path: &Path) -> usize {
        icons.folder.items().position(|item| item == Item::Path(path.to_path_buf())).expect("on the desktop")
    }

    #[test]
    fn ctrl_a_selects_everything_and_the_arrows_step_to_the_nearest_icon() {
        let dir = scratch("arrows");
        fs::create_dir_all(&dir).expect("desktop");
        for name in ["a", "b", "c", "d", "e", "f", "g"] {
            fs::write(dir.join(name), b"").expect("file");
        }
        // Column-first on an 8 × 6 grid: the launcher, the Trash, a, b, c and
        // d down column 0, then e, f and g at the top of column 1.
        let mut icons = icons(&dir);
        let file = |name: &str| Item::Path(dir.join(name));
        assert_eq!(cell(&icons, &file("a")), Cell::new(0, 2));
        assert_eq!(cell(&icons, &file("g")), Cell::new(1, 2));

        // With nothing selected, an arrow selects the first icon, top left.
        icons.step((0, 1), false);
        assert_eq!(icons.folder.selected(), [Item::Launcher]);
        icons.step((0, 1), false);
        icons.step((0, 1), false);
        assert_eq!(icons.folder.selected(), [file("a")], "down the column");
        // Right goes to the icon in line, not the nearer-looking ones above it.
        icons.step((1, 0), false);
        assert_eq!(icons.folder.selected(), [file("g")]);
        icons.step((1, 0), false);
        assert_eq!(icons.folder.selected(), [file("g")], "nothing that way: it stays");
        icons.step((0, -1), false);
        assert_eq!(icons.folder.selected(), [file("f")]);

        // Shift grows the selection over the cells from the anchor, as a band.
        icons.step((-1, 0), true);
        assert_eq!(icons.folder.selected(), [Item::Trash, file("f")]);
        icons.step((0, 1), true);
        assert_eq!(icons.folder.selected(), [Item::Trash, file("a"), file("f"), file("g")]);
        icons.step((0, -1), true);
        icons.step((0, -1), true);
        assert_eq!(
            icons.folder.selected(),
            [Item::Launcher, Item::Trash, file("e"), file("f")],
            "the run follows back past the anchor"
        );
        // A plain arrow lets the run go.
        icons.step((0, 1), false);
        assert_eq!(icons.folder.selected(), [Item::Trash]);

        // A press sets where the arrows go from.
        let c = index(&icons, &dir.join("c"));
        icons.press(c, false, false);
        icons.step((0, 1), false);
        assert_eq!(icons.folder.selected(), [file("d")]);

        // Ctrl+A: every icon, the launcher and the Trash too; still nothing
        // of theirs is renamed or trashed.
        icons.select_all();
        assert_eq!(icons.folder.selected().len(), 9);
        assert_eq!(icons.folder.selected_paths().len(), 7);
        assert_eq!(icons.summary(), Summary { selected: 9, launcher: true, trash: true, apps: 0, renaming: false });
        assert!((0..9).all(|index| icons.rows.row_data(index).is_some_and(|row| row.selected)), "drawn selected");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn the_launcher_is_files_drawn_as_the_plain_folder() {
        let dir = scratch("launcher");
        fs::create_dir_all(dir.join("f")).expect("folder");
        let icons = icons(&dir);
        let launcher = icons.rows.row_data(0).expect("the launcher's row");
        // `launcher` draws the Plain folder in both looks (4 December
        // 2026; its glyph and icon name stay in the row for the hover and
        // the docs); not `folder`, so it takes no drops.
        assert!(launcher.launcher && !launcher.folder && !launcher.trash && !launcher.has_thumb);
        assert_eq!((launcher.name.as_str(), launcher.glyph.as_str()), ("Files", "Fi"));
        assert_eq!(launcher.icon.as_str(), "files");
        assert!(zyme_app::icons::is_app(&launcher.icon), "a drawn icon");
        assert_eq!(icons.at(&Item::Launcher), (0, 0), "still first on the grid");
        let f = icons.rows.row_data(index(&icons, &dir.join("f"))).expect("the folder's row");
        assert!(f.folder && !f.launcher, "a real folder is drawn without the glyph");
    }

    #[test]
    fn drop_targets_are_undragged_folders_and_never_the_launcher() {
        let dir = scratch("target");
        fs::create_dir_all(dir.join("f")).expect("folder");
        fs::create_dir_all(dir.join("x.zyme")).expect("bundle");
        fs::write(dir.join("x.zyme/manifest.json"), "{}").expect("manifest");
        fs::write(dir.join("a.txt"), b"").expect("file");
        let mut folder = Folder::new(Some(dir.clone()));
        folder.refresh();
        let (a, f, bundle) = (Item::Path(dir.join("a.txt")), Item::Path(dir.join("f")), Item::Path(dir.join("x.zyme")));

        assert_eq!(drop_target(&folder, std::slice::from_ref(&a), std::slice::from_ref(&f)), Some(f.clone()));
        assert_eq!(
            drop_target(&folder, std::slice::from_ref(&a), &[Item::Launcher]),
            None,
            "the launcher takes no drops"
        );
        assert_eq!(drop_target(&folder, std::slice::from_ref(&f), std::slice::from_ref(&f)), None, "not into itself");
        assert_eq!(
            drop_target(&folder, std::slice::from_ref(&f), std::slice::from_ref(&a)),
            None,
            "a file isn't a folder"
        );
        assert_eq!(
            drop_target(&folder, std::slice::from_ref(&a), std::slice::from_ref(&bundle)),
            None,
            "nor is a bundle"
        );
        assert_eq!(
            drop_target(&folder, &[Item::Launcher, a.clone()], std::slice::from_ref(&f)),
            None,
            "a dragged launcher goes nowhere"
        );
        assert_eq!(drop_target(&folder, std::slice::from_ref(&a), &[]), None);
        assert_eq!(drop_target(&folder, std::slice::from_ref(&a), &[Item::Trash]), Some(Item::Trash));
        assert_eq!(drop_target(&folder, &[Item::Launcher], &[Item::Trash]), None, "the launcher can't be trashed");
        assert_eq!(
            drop_target(&folder, &[Item::Trash, a.clone()], std::slice::from_ref(&f)),
            None,
            "a dragged Trash goes nowhere"
        );
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn drops_move_into_folders_copy_with_ctrl_and_never_into_the_launcher() {
        let dir = scratch("drop");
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

        // Copied into the folder with Ctrl: it stays here too.
        let b = index(&icons, &dir.join("b.png"));
        icons.press(b, false, false);
        icons.drop_selection(b, (0, -1), over(&icons, &f), Paste::Copy).expect("copy");
        assert!(dir.join("b.png").exists());
        assert_eq!(fs::read(dir.join("f/b.png")).expect("read"), b"img");

        // Let go over the launcher: nothing goes in, the file only moves
        // cells.
        icons.drop_selection(b, (0, -1), over(&icons, &Item::Launcher), Paste::Move).expect("cells");
        assert!(dir.join("b.png").exists());
        assert_ne!(icons.at(&Item::Path(dir.join("b.png"))), icons.at(&Item::Launcher), "never on the launcher's cell");

        // A folder dropped on its own cell, or with the launcher in the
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
        let cut = Clip {
            paths: vec![elsewhere.join("a.txt"), elsewhere.join("b.png"), elsewhere.join("gone")],
            how: Paste::Move,
        };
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
        assert_eq!(icons.at(&Item::Path(dir.join("a.txt"))), (0, 2), "the rest stay put");

        // The reverse: Cut here (the launcher isn't put on it), paste elsewhere.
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
        assert_eq!(icons.clip(Paste::Copy), Ok(0), "the launcher alone is never copied");
        board.write(&Clip { paths: vec![elsewhere.join("b.png")], how: Paste::Copy }).expect("copy");
        icons.paste(None).expect("paste");
        assert!(elsewhere.join("b.png").is_file() && dir.join("b.png").is_file());
        assert_eq!(icons.at(&b), (0, 3));
        assert!(icons.can_paste(), "a copy stays on the clipboard");

        fs::remove_dir_all(&dir).expect("cleanup");
        fs::remove_dir_all(&elsewhere).expect("cleanup");
        let _ = fs::remove_dir_all(&run);
    }

    #[test]
    fn drops_on_the_trash_trash_and_its_glyph_follows() {
        let dir = scratch("trash");
        fs::create_dir_all(&dir).expect("desktop");
        fs::write(dir.join("a.txt"), b"a").expect("file");
        fs::write(dir.join("b.txt"), b"b").expect("file");
        let mut icons = icons(&dir);
        // Pinned after the launcher, by default.
        assert_eq!(icons.at(&Item::Trash), (0, 1));
        let row = |icons: &Icons| icons.rows.row_data(1).expect("the Trash's row");
        assert!(row(&icons).trash && row(&icons).name == "Trash");
        let was_full = icons.trash_full();
        assert_eq!(row(&icons).full, was_full);

        // Dropped onto the Trash, with Ctrl or not: trashed, not copied.
        let a = index(&icons, &dir.join("a.txt"));
        icons.press(a, false, false);
        icons.drop_selection(a, (0, -1), over(&icons, &Item::Trash), Paste::Copy).expect("trash");
        assert!(!dir.join("a.txt").exists());
        assert!(!icons.folder.contains(&dir.join("a.txt")));
        assert!(scratch_trash().join("Trash/files/a.txt").is_file(), "in the scratch trash");
        assert!(icons.trash_full() && row(&icons).full, "the glyph shows it full at once");

        // A dragged Trash only moves cells, and its cell is saved.
        icons.press(1, false, false);
        icons.drop_selection(1, (3, 0), over(&icons, &Item::Path(dir.join("b.txt"))), Paste::Move).expect("cells");
        assert!(dir.join("b.txt").is_file());
        assert_eq!(icons.at(&Item::Trash), (3, 1));
        let layout = fs::read_to_string(dir.join(crate::arrange::FILE)).expect("layout");
        assert!(layout.contains("\"trash\""), "{layout}");

        // Emptied elsewhere: the next tick shows it empty.
        fs::remove_dir_all(scratch_trash().join("Trash")).expect("emptied");
        icons.tick();
        assert!(!icons.trash_full() && !row(&icons).full);
        fs::remove_dir_all(&dir).expect("cleanup");
        let _ = fs::remove_dir_all(scratch_trash());
    }

    #[test]
    fn tiles_find_the_cell_under_the_pointer_as_the_ui_does() {
        // The panels' wallpaper: the icons below the 44px bar, a 24px margin,
        // 104px from cell to cell, 96px tiles.
        let tiles = Tiles { left: 24.0, top: 68.0, pitch: 104.0, tile: 96.0 };
        assert_eq!(tiles.under(30.0, 70.0), Some((0, 0)));
        assert_eq!(tiles.under(24.0 + 104.0 * 2.0 + 95.0, 68.0 + 104.0 + 1.0), Some((2, 1)));
        assert_eq!(tiles.under(24.0 + 97.0, 70.0), None, "in the gap between tiles");
        assert_eq!(tiles.under(10.0, 70.0), None, "in the margin");
        assert_eq!(tiles.under(30.0, 20.0), None, "over the bar");

        assert_eq!(tiles.nearest(24.0 + 97.0, 70.0), Cell::new(0, 0), "a gap belongs to the cell before it");
        assert_eq!(tiles.nearest(5.0, 5.0), Cell::new(0, 0), "the margin counts as the first cell");
        assert_eq!(tiles.nearest(24.0 + 104.0 * 5.0 + 40.0, 68.0 + 104.0 * 3.0 + 10.0), Cell::new(5, 3));
    }

    #[test]
    fn drags_from_other_programs_aim_at_folders_the_trash_or_a_free_cell() {
        let dir = scratch("aim");
        fs::create_dir_all(dir.join("f")).expect("folder");
        fs::write(dir.join("a.txt"), b"").expect("file");
        let icons = icons(&dir);
        let f = Item::Path(dir.join("f"));
        let a = Item::Path(dir.join("a.txt"));
        let cell_of = |item: &Item| cell(&icons, item);
        assert_eq!(icons.aim(over(&icons, &f), cell_of(&f)), Aim::Into(index(&icons, &dir.join("f"))));
        assert!(
            matches!(icons.aim(over(&icons, &Item::Launcher), Cell::default()), Aim::At(_)),
            "the launcher takes no drops"
        );
        assert_eq!(icons.aim(over(&icons, &Item::Trash), cell_of(&Item::Trash)), Aim::Into(1));
        // A file isn't a target: the drop lands at the free cell nearest it.
        let taken = cell_of(&a);
        let Aim::At(landing) = icons.aim(over(&icons, &a), taken) else { panic!("lands on the desktop") };
        assert_ne!(landing, taken);
        assert_eq!(icons.aim(None, Cell::new(5, 4)), Aim::At(Cell::new(5, 4)), "a free cell is where it lands");
        assert_eq!(icons.aim(None, Cell::new(50, 40)), Aim::At(Cell::new(7, 5)), "kept on the grid");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn drops_from_other_programs_land_where_they_were_let_go() {
        let dir = scratch("outside");
        let elsewhere = scratch("outside-src");
        fs::create_dir_all(dir.join("f")).expect("folder");
        fs::create_dir_all(&elsewhere).expect("source folder");
        for name in ["a.txt", "b.png", "c.txt", "d.txt"] {
            fs::write(elsewhere.join(name), name).expect("file");
        }
        let mut icons = icons(&dir);

        // Onto bare wallpaper, moved: into the Desktop folder, at that cell
        // and the free ones nearest it, selected.
        let paths = [elsewhere.join("a.txt"), elsewhere.join("b.png")];
        icons.drop_paths(&paths, None, Cell::new(4, 2), Paste::Move).expect("move");
        assert!(dir.join("a.txt").is_file() && dir.join("b.png").is_file());
        assert!(!elsewhere.join("a.txt").exists(), "moved, not copied");
        assert_eq!(icons.at(&Item::Path(dir.join("a.txt"))), (4, 2));
        let b = icons.at(&Item::Path(dir.join("b.png")));
        assert!(b.0.abs_diff(4) + b.1.abs_diff(2) == 1, "next to it: {b:?}");
        assert_eq!(icons.folder.selected_paths(), [dir.join("a.txt"), dir.join("b.png")]);
        let saved = fs::read_to_string(dir.join(crate::arrange::FILE)).expect("layout saved");
        assert!(saved.contains("a.txt"));

        // Copied (Ctrl): the source stays.
        icons.drop_paths(&[elsewhere.join("c.txt")], None, Cell::new(6, 0), Paste::Copy).expect("copy");
        assert!(dir.join("c.txt").is_file() && elsewhere.join("c.txt").is_file());
        assert_eq!(icons.at(&Item::Path(dir.join("c.txt"))), (6, 0));

        // Onto a folder: into it, and not onto the desktop.
        let f = Item::Path(dir.join("f"));
        let near = cell(&icons, &f);
        icons.drop_paths(&[elsewhere.join("d.txt")], over(&icons, &f), near, Paste::Move).expect("into the folder");
        assert!(dir.join("f/d.txt").is_file() && !dir.join("d.txt").exists());

        // (The Trash takes drops through the same `put_into` as
        // the desktop's own drags, tested above; their scratch folders are
        // emptied by those tests, so they're not raced here.)

        // One already on the desktop, moved: it only changes cells.
        icons.drop_paths(&[dir.join("c.txt")], None, Cell::new(7, 5), Paste::Move).expect("cells");
        assert!(dir.join("c.txt").is_file() && !dir.join("c 2.txt").exists());
        assert_eq!(icons.at(&Item::Path(dir.join("c.txt"))), (7, 5));

        fs::remove_dir_all(&dir).expect("cleanup");
        fs::remove_dir_all(&elsewhere).expect("cleanup");
    }

    #[test]
    fn drags_out_carry_the_selected_files_but_never_the_launcher_or_the_trash() {
        let dir = scratch("drag-out");
        fs::create_dir_all(dir.join("f")).expect("folder");
        fs::write(dir.join("a.txt"), b"").expect("file");
        let mut icons = icons(&dir);
        let (launcher, trash) = (0, 1);
        let (a, f) = (index(&icons, &dir.join("a.txt")), index(&icons, &dir.join("f")));

        icons.press(launcher, false, false);
        assert!(icons.drag_out_paths().is_empty(), "the launcher alone stays on the desktop");
        icons.press(trash, true, false);
        assert!(icons.drag_out_paths().is_empty(), "so do the launcher and the Trash together");
        icons.press(a, true, false);
        icons.press(f, true, false);
        assert_eq!(icons.drag_out_paths(), [dir.join("a.txt"), dir.join("f")], "only the files go out");
        icons.press(a, false, false);
        assert_eq!(icons.drag_out_paths(), [dir.join("a.txt")]);

        fs::remove_dir_all(&dir).expect("cleanup");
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

    /// "Show documentation" ([266]): offered for one of Zyme's kinds of
    /// file selected alone, never for a plain picture, several things or
    /// the pinned icons. A folder's role is asked of `io.json` only for a
    /// folder.
    #[test]
    fn zymes_kinds_of_file_name_their_documentation() {
        let dir = scratch("docs");
        let piece = dir.join("collage.zyme");
        let board = dir.join("refs.zyme");
        let brush = dir.join("torn.zb");
        for (bundle, manifest) in [
            (&piece, r#"{"zyme":1,"width":8,"height":8,"layers":[]}"#),
            (&board, r#"{"zyme":1,"width":8,"height":8,"board":{},"layers":[]}"#),
            (&brush, r#"{"zyme_brush":1,"name":"torn","width":8,"height":8}"#),
        ] {
            fs::create_dir_all(bundle).expect("bundle");
            fs::write(bundle.join("manifest.json"), manifest).expect("manifest");
        }
        let input = dir.join("in");
        fs::create_dir_all(&input).expect("folder");
        fs::write(dir.join("scan.png"), b"").expect("file");
        let mut icons = icons(&dir);
        icons.tick();
        let mut roles = Entries::new();
        roles.insert(
            "promise".to_owned(),
            zyme_io::config::Folders { input: Some(input.clone()), output: Some(dir.join("out")) },
        );
        let asked = std::cell::Cell::new(0);
        let entry_of = |icons: &mut Icons, path: &Path| {
            let at = index(icons, path);
            icons.press(at, false, false);
            icons.docs_entry(
                || {
                    asked.set(asked.get() + 1);
                    roles.clone()
                },
                None,
            )
        };
        assert_eq!(entry_of(&mut icons, &piece), Some("files/piece"));
        assert_eq!(entry_of(&mut icons, &board), Some("files/board"));
        assert_eq!(entry_of(&mut icons, &brush), Some("files/brush"));
        assert_eq!(asked.get(), 0, "io.json isn't read for a file");
        assert_eq!(entry_of(&mut icons, &input), Some("files/input-output-folders"));
        assert_eq!(asked.get(), 1);
        assert_eq!(entry_of(&mut icons, &dir.join("scan.png")), None, "a plain PNG");
        let plain = dir.join("photos");
        fs::create_dir_all(&plain).expect("folder");
        icons.tick();
        assert_eq!(entry_of(&mut icons, &plain), Some("files/file-manager"), "an ordinary folder");
        icons.press(index(&icons, &piece), true, false);
        assert_eq!(icons.docs_entry(Entries::new, None), None, "several things");
        icons.press(0, false, false);
        assert_eq!(icons.docs_entry(Entries::new, None), None, "the launcher");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// Apps pinned to the desktop ([511]): after the Trash, before the
    /// files, at the shell's start without writing anything; a new one at
    /// the first free cell, saved; one taken off leaves the others where
    /// they are; each opens its app and is never a file.
    #[test]
    fn pinned_apps_sit_after_the_trash_and_a_new_one_takes_the_first_free_cell() {
        use crate::pins::tests::installed;

        let dir = scratch("apps");
        fs::create_dir_all(&dir).expect("folder");
        fs::create_dir_all(dir.join("f")).expect("folder");
        fs::write(dir.join("a.txt"), b"").expect("file");
        let registry = vec![installed("files", "Files", "Fi"), installed("z", "Zed", "Zz")];
        let pins = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<String>>();
        let (z, files) = (Item::App("zyme-z".to_owned()), Item::App("zyme-files".to_owned()));
        let (a, f) = (Item::Path(dir.join("a.txt")), Item::Path(dir.join("f")));

        let mut icons = icons(&dir);
        icons.set_apps(pinned_apps(&registry, &pins(&["zyme-gone", "zyme-z", "zyme-z"])));
        assert_eq!(
            icons.folder.items().collect::<Vec<_>>(),
            [Item::Launcher, Item::Trash, z.clone(), a.clone(), f.clone()],
            "not installed: not shown; named twice: shown once"
        );
        assert_eq!((icons.at(&z), icons.at(&a), icons.at(&f)), ((0, 2), (0, 3), (0, 4)));
        assert!(!dir.join(crate::arrange::FILE).exists(), "the start writes nothing");
        let row = icons.rows.row_data(2).expect("Zed's row");
        assert!(row.app && !row.folder && !row.launcher && !row.trash);
        assert_eq!((row.name.as_str(), row.glyph.as_str()), ("Zed", "Zz"));
        assert!(matches!(icons.opening(2), Some(Open::App(id)) if id == "zyme-z"));
        assert!(matches!(icons.opening(3), Some(Open::File(path)) if path.ends_with("a.txt")));

        // A new pin: the first free cell, everything else where it was, and
        // the layout saved with it.
        icons.set_apps(pinned_apps(&registry, &pins(&["zyme-z", "zyme-files"])));
        assert_eq!((icons.at(&z), icons.at(&a), icons.at(&f), icons.at(&files)), ((0, 2), (0, 3), (0, 4), (0, 5)));
        let saved = fs::read_to_string(dir.join(crate::arrange::FILE)).expect("saved");
        assert!(saved.contains("\"zyme-files\""), "{saved}");

        // Selected with a file: the app is never a file, and takes nothing in.
        icons.press(2, false, false);
        icons.press(index(&icons, &dir.join("a.txt")), true, false);
        assert_eq!(icons.summary().apps, 1);
        assert_eq!(icons.selected_apps(), ["zyme-z"]);
        assert_eq!(icons.drag_out_paths(), [dir.join("a.txt")], "only the file goes out");
        assert!(icons.selected_app().is_none(), "two selected");
        assert_eq!(
            drop_target(&icons.folder, std::slice::from_ref(&z), std::slice::from_ref(&f)),
            None,
            "a pin goes into nothing"
        );
        assert!(!icons.folder.takes_drops(&z));
        icons.press(2, false, false);
        assert_eq!(icons.selected_app().map(|app| app.id.as_str()), Some("zyme-z"));
        assert!(icons.start_rename().is_none(), "never renamed");
        assert_eq!(icons.trash(), Ok(0), "nothing of it goes to the trash");

        // Taken off: gone, its selection with it, the others staying put.
        icons.set_apps(pinned_apps(&registry, &pins(&["zyme-files"])));
        assert_eq!(
            icons.folder.items().collect::<Vec<_>>(),
            [Item::Launcher, Item::Trash, files.clone(), a.clone(), f]
        );
        assert_eq!(icons.summary().selected, 0);
        assert_eq!((icons.at(&files), icons.at(&a)), ((0, 5), (0, 3)));

        // The shell again: the pin is where it was left.
        let mut again = icons_from(&dir);
        again.set_apps(pinned_apps(&registry, &pins(&["zyme-files"])));
        assert_eq!(again.at(&files), (0, 5));
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
