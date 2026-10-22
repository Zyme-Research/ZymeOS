//! Library: the pictures in its home folder, `~/Zyme`, and in the folders you
//! add, as a grid you can scale from icons to large, organised by tags, with
//! where each one came from (`apps/library.md`).
//!
//! The files are the truth. The added folders and the hidden ones are an app
//! setting; tags live in a hidden file in each folder; nothing is imported
//! or copied, and a folder is read when it's opened. All files alone comes
//! from an index, which is a cache of the disk.
//!
//! The sidebar reads All files, then FOLDERS, then TAGS. FOLDERS is the
//! folders inside `~/Zyme` (made if missing, on every platform), then the
//! ones added from elsewhere, each a tree of its subfolders. All files is
//! every picture in the home folder and on the mounted drives (and in the
//! added folders, wherever they are), `.zyme` pieces as one picture each,
//! newest first, and it's where the library opens (the desktop's launcher
//! opens it there). It's kept by `index` on a thread of its own and saved
//! in the cache, so it shows at once on the next start and fills as the
//! walk goes on the first (`decisions-log.md`, 22 October 2026). New folder
//! makes `~/Zyme/untitled folder` and opens its name for renaming; a
//! folder's right-click menu renames it, takes it off the sidebar or moves
//! it to the trash.
//!
//! The view on screen follows the disk. A folder view: once a second a
//! stamp of its folder's names, kinds and times (`zyme_files::listing::Stamp`,
//! the desktop's and `zyme-files`' too) is compared, and it's read again only
//! when it changed. All files: the index rescans every ten seconds, or at
//! once after the library changes something, and sends what changed. A tag
//! view isn't watched. The sidebar's tree is read again on the 1 s tick.
//!
//! The grid only makes cells for the pictures on screen and a screen either
//! side (`Library::shown`), and only keeps their thumbnails: All files can
//! be tens of thousands of pictures.
//!
//! A folder that's some app's input or output (`<config>/zyme/io.json`,
//! through `zyme_io::Watch`) carries a badge in FOLDERS, and its menu's
//! "Use as input for ▸" and "Use as output for ▸" point an app at it. The
//! library writes only the entry it changes and follows the file on the
//! same tick, so a change made in an app's own settings shows within a
//! second (`decisions-log.md`, 22 October 2026).
//!
//! With a folder open, Pull fetches that many random pictures from the server
//! that aren't in it yet into its top level (`pull`), on a thread of its own:
//! the grid keeps working and they show as they land, and each one's server
//! URL is recorded beside it for its lineage.
//!
//! The state lives here, in [`Library`]; the window only shows it and reports
//! what was pressed. Every action goes through [`Ctx::act`], which then pushes
//! the new state to the window. Thumbnails and large views are made on worker
//! threads and arrive back on the UI thread.

mod folders;
mod index;
mod lineage;
mod provenance;
mod pull;
mod tags;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, mpsc};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender};
use futures_core::Stream;
use slint::{Image, Model, ModelRc, SharedPixelBuffer, VecModel};
use zyme_files::listing::Stamp;
use zyme_files::ops;
use zyme_io::{Role, Watch};
use zyme_thumbs::{RgbaImage, Size, Thumbnailer};

use folders::{Item, Settings};

slint::include_modules!();

/// A finished large view: the picture, or `None` when it couldn't be read.
type View = (PathBuf, Option<RgbaImage>);

/// What the grid holds.
#[derive(Debug, Clone, PartialEq)]
enum Showing {
    /// Every picture in the index: the home folder, the drives and the
    /// added folders.
    All,
    /// One folder in the sidebar's trees.
    Folder(PathBuf),
    /// Every picture with this tag, from every folder.
    Tag(String),
}

/// The view on screen as its folders were on disk when it was read, for the
/// poll: each folder's own entries.
struct Watched {
    showing: Showing,
    stamps: Vec<(PathBuf, Stamp)>,
}

impl Watched {
    fn new(showing: Showing, dirs: &[PathBuf]) -> Watched {
        Watched { showing, stamps: dirs.iter().map(|dir| (dir.clone(), Stamp::of(dir, false))).collect() }
    }
}

/// One row of the sidebar's FOLDERS: a folder in one of its trees.
#[derive(Debug, Clone, PartialEq)]
struct Node {
    path: PathBuf,
    /// 0 for a folder directly in `~/Zyme` or an added one.
    depth: usize,
    /// It has subfolders to show.
    expandable: bool,
    /// In `~/Zyme`'s tree, rather than an added folder's.
    home: bool,
}

/// A pull under way: one at a time, into the folder it started on, whatever
/// is open since.
struct Pulling {
    dir: PathBuf,
    /// How many were asked for.
    asked: usize,
    /// How many it will fetch, once the server's been read.
    wanted: Option<usize>,
    /// How many new pictures the server had to pick from.
    new: usize,
    landed: usize,
    failed: usize,
    /// Set by Cancel; the thread stops at the next chance.
    cancel: Arc<AtomicBool>,
}

/// What "New folder" calls a folder before it's renamed, as on the desktop.
const UNTITLED: &str = "untitled folder";

/// How many pictures the grid holds cells for before the window has said
/// what's on screen.
const FIRST_SCREEN: usize = 120;

struct Library {
    settings: Settings,
    /// `~/Zyme`; `None` only where there's no home folder at all.
    home: Option<PathBuf>,
    /// The sidebar's FOLDERS, as last read from disk: `~/Zyme`'s tree, then
    /// each added folder's.
    tree: Vec<Node>,
    /// The folders whose subfolders show. Not saved: the tree opens folded.
    expanded: HashSet<PathBuf>,
    /// Every folder the index found a tag file or a provenance record in:
    /// what the tag list reads, and where a server's URL is looked for.
    recorded: Vec<PathBuf>,
    /// Every picture in the index, newest first, as last sent.
    all: Vec<index::Picture>,
    /// The index is still walking: more pictures may come.
    indexing: bool,
    /// Where the index looks before `~/Zyme` and the added folders join:
    /// the home folder and the drives, or nothing in tests.
    machine: index::Roots,
    /// Tells the index's thread where to look, and to look now.
    indexer: Option<mpsc::Sender<index::Roots>>,
    /// The folder whose name is being edited in the sidebar.
    renaming: Option<PathBuf>,
    /// Settings are written when they change; off in tests, which must never
    /// touch the real `library.json`.
    saves: bool,
    showing: Showing,
    /// What the folder or All files view was read from; a tag view isn't
    /// watched.
    watched: Option<Watched>,
    items: Vec<Item>,
    /// The pictures on screen, by place in `items`, as the window last said.
    visible: Range<usize>,
    /// The pictures the grid has cells for: those on screen and a screen
    /// either side. `cells` row 0 is `items[shown.start]`.
    shown: Range<usize>,
    /// By path, so it survives the grid changing under it.
    selection: HashSet<PathBuf>,
    /// Where a shift-click range starts.
    anchor: Option<usize>,
    tags: tags::Index,
    error: String,
    /// Thumbnails of the pictures with cells, the lineage panel's and the
    /// one selected, with the size each was made at.
    thumbs: HashMap<PathBuf, (Size, Image)>,
    unthumbable: HashSet<PathBuf>,
    /// One for the grid and one for the lineage panel, so asking for one
    /// doesn't drop the other's queue.
    grid: Thumbnailer,
    side: Thumbnailer,
    /// Device pixels per logical pixel, so thumbnails stay sharp on HiDPI.
    scale: f32,
    /// The large view: what's showing or loading, and its picture once read.
    viewing: Option<PathBuf>,
    view: Option<Image>,
    views: UnboundedSender<View>,
    /// The window's grid; rebuilt when the items change, patched otherwise.
    cells: Rc<VecModel<Cell>>,
    steps: Rc<VecModel<LineStep>>,
    /// The sidebar's folder rows; replaced only when they change, so a name
    /// being edited isn't rebuilt under the typing.
    folder_rows: Rc<VecModel<Folder>>,
    /// The lineage panel's files, for patching in thumbnails as they arrive.
    step_paths: Vec<Option<PathBuf>>,
    /// Where Pull fetches from: `pull::SERVER`, or a local folder in tests.
    server: String,
    /// How many Pull asks for, as last pressed.
    pull_count: u32,
    pulling: Option<Pulling>,
    /// How the last pull went, shown while its folder is open.
    pull_note: Option<(PathBuf, String)>,
    pulls: UnboundedSender<pull::Event>,
    /// Every app's input and output folders, followed on the tick: the
    /// user's `io.json`, or a scratch one in tests. `None` without one.
    io: Option<Watch>,
}

impl Library {
    /// The library over `home` (`~/Zyme`), which is made if it's missing.
    fn new(
        settings: Settings,
        home: Option<PathBuf>,
        thumbs: &UnboundedSender<zyme_thumbs::Done>,
        views: UnboundedSender<View>,
        pulls: UnboundedSender<pull::Event>,
    ) -> Self {
        let mut library = Library {
            settings,
            home,
            tree: Vec::new(),
            expanded: HashSet::new(),
            recorded: Vec::new(),
            all: Vec::new(),
            indexing: false,
            machine: index::Roots::default(),
            indexer: None,
            renaming: None,
            saves: true,
            showing: Showing::All,
            watched: None,
            items: Vec::new(),
            visible: 0..FIRST_SCREEN,
            shown: 0..0,
            selection: HashSet::new(),
            anchor: None,
            tags: tags::Index::default(),
            error: String::new(),
            thumbs: HashMap::new(),
            unthumbable: HashSet::new(),
            grid: Thumbnailer::new(thumbs.clone()),
            side: Thumbnailer::new(thumbs.clone()),
            scale: 1.0,
            viewing: None,
            view: None,
            views,
            cells: Rc::new(VecModel::default()),
            steps: Rc::new(VecModel::default()),
            folder_rows: Rc::new(VecModel::default()),
            step_paths: Vec::new(),
            server: pull::SERVER.to_owned(),
            pull_count: pull::DEFAULT_COUNT,
            pulling: None,
            pull_note: None,
            pulls,
            io: None,
        };
        if let Some(home) = library.home.clone() {
            if let Err(err) = fs::create_dir_all(&home) {
                library.error = format!("can't make {}: {err}", home.display());
            }
            if library.settings.settle(&home) {
                library.save_settings();
            }
        }
        library.refresh_sidebar();
        library.reload_all_tags();
        library
    }

    /// Reads the sidebar's trees again, as far as they're unfolded: only the
    /// folders on show and their children, so it's cheap enough for every
    /// action and every tick. True when the tree changed.
    fn refresh_sidebar(&mut self) -> bool {
        let mut tree = Vec::new();
        if let Some(home) = &self.home {
            for dir in folders::subfolders(home, &self.settings.hidden) {
                self.grow(&mut tree, dir, 0, true);
            }
        }
        for dir in self.settings.folders.clone() {
            self.grow(&mut tree, dir, 0, false);
        }
        if tree == self.tree {
            return false;
        }
        self.tree = tree;
        true
    }

    /// Adds `dir` to the tree, then its subfolders if it's expanded.
    fn grow(&self, tree: &mut Vec<Node>, dir: PathBuf, depth: usize, home: bool) {
        let subs = folders::subfolders(&dir, &self.settings.hidden);
        let open = self.expanded.contains(&dir);
        tree.push(Node { path: dir, depth, expandable: !subs.is_empty(), home });
        if open {
            for sub in subs {
                self.grow(tree, sub, depth + 1, home);
            }
        }
    }

    /// Where the index looks: the home folder and the drives, `~/Zyme`
    /// (which is in the home folder, but not in tests) and the added
    /// folders, wherever they are.
    fn roots(&self) -> index::Roots {
        let mut roots = self.machine.clone();
        for dir in self.home.iter().chain(&self.settings.folders) {
            roots.add(dir);
        }
        roots
    }

    /// Asks the index to look again now, at the roots as they are: after the
    /// library changed something on disk or in the folder list.
    fn reindex(&self) {
        if let Some(indexer) = &self.indexer {
            let _ = indexer.send(self.roots());
        }
    }

    /// What the index sent: every picture, and the folders with records.
    /// Pictures whose time changed have their thumbnails made again; the
    /// tags are read again if a folder gained or lost its file; All files
    /// is shown again if it's open.
    fn index_update(&mut self, snapshot: index::Snapshot) {
        let before: HashMap<&Path, u64> = self.all.iter().map(|picture| (picture.path.as_path(), picture.modified)).collect();
        let touched: Vec<PathBuf> = snapshot
            .pictures
            .iter()
            .filter(|picture| before.get(picture.path.as_path()).is_some_and(|modified| *modified != picture.modified))
            .map(|picture| picture.path.clone())
            .collect();
        for path in touched {
            self.thumbs.remove(&path);
            self.unthumbable.remove(&path);
        }
        self.all = snapshot.pictures;
        self.indexing = snapshot.building;
        if snapshot.recorded != self.recorded {
            self.recorded = snapshot.recorded;
            self.reload_all_tags();
        }
        if self.showing == Showing::All {
            self.open_all();
        }
    }

    /// Whether `path` is in a folder taken off the sidebar: its pictures
    /// and tags are left out of All files and the tag list too.
    fn is_hidden(&self, path: &Path) -> bool {
        self.settings.hidden.iter().any(|hidden| path.starts_with(hidden))
    }

    /// Reads the tags of every folder the index found a record in, and the
    /// open folder's, forgetting the rest.
    fn reload_all_tags(&mut self) {
        self.tags.folders.clear();
        let mut dirs: Vec<PathBuf> = self.recorded.iter().filter(|dir| !self.is_hidden(dir)).cloned().collect();
        if let Showing::Folder(open) = &self.showing {
            dirs.push(open.clone());
        }
        for dir in dirs {
            self.reload_tags(&dir);
        }
    }

    fn reload_tags(&mut self, dir: &Path) {
        if let Err(err) = self.tags.reload(dir) {
            self.error = format!("can't read the tags in {}: {err}", dir.display());
        }
    }

    fn open_folder(&mut self, dir: PathBuf) {
        let watched = Watched::new(Showing::Folder(dir.clone()), std::slice::from_ref(&dir));
        self.reload_tags(&dir);
        let items = folders::scan(&dir).unwrap_or_else(|err| {
            self.error = format!("can't read {}: {err}", dir.display());
            Vec::new()
        });
        self.show(Showing::Folder(dir), items);
        self.watched = Some(watched);
    }

    /// A press on a row of FOLDERS.
    fn open_row(&mut self, index: usize) {
        if let Some(node) = self.tree.get(index) {
            self.open_folder(node.path.clone());
        }
    }

    /// Shows or hides a row's subfolders.
    fn toggle(&mut self, index: usize) {
        let Some(node) = self.tree.get(index) else { return };
        if !self.expanded.remove(&node.path) {
            self.expanded.insert(node.path.clone());
        }
    }

    /// Shows every picture in the index, newest first, but those in folders
    /// taken off the sidebar. Nothing is read from disk: the index's thread
    /// did that, and sends what changes.
    fn open_all(&mut self) {
        let items = self.all.iter().filter(|picture| !self.is_hidden(&picture.path)).filter_map(|picture| folders::named(&picture.path)).collect();
        self.show(Showing::All, items);
        self.watched = None;
    }

    /// The poll: reads the sidebar's tree and `io.json` again, then shows the
    /// folder view again if anything in it changed on disk, and drops the
    /// thumbnails of pictures whose time changed so they're made again. The
    /// selection keeps what's still there, and tags are read again with it.
    /// All files follows the index instead. True when anything changed.
    fn follow_disk(&mut self) -> bool {
        let tree_changed = self.refresh_sidebar() | self.refresh_io();
        // A folder that's gone from under its view leaves for All files.
        if let Showing::Folder(dir) = &self.showing
            && !dir.is_dir()
            && !self.settings.folders.contains(dir)
        {
            self.open_all();
            return true;
        }
        self.follow_view() || tree_changed
    }

    /// Shows the folder view again if anything in it changed.
    fn follow_view(&mut self) -> bool {
        let Some(watched) = self.watched.as_ref().filter(|watched| self.showing == watched.showing) else {
            return false;
        };
        let dirs: Vec<PathBuf> = watched.stamps.iter().map(|(dir, _)| dir.clone()).collect();
        let now = Watched::new(watched.showing.clone(), &dirs);
        if now.stamps == watched.stamps {
            return false;
        }
        let changed: Vec<PathBuf> = watched
            .stamps
            .iter()
            .zip(&now.stamps)
            .flat_map(|((dir, before), (_, after))| before.changed(after).map(move |path| dir.join(path)))
            .collect();
        for path in changed {
            self.thumbs.remove(&path);
            self.unthumbable.remove(&path);
        }
        self.reshow();
        true
    }

    /// Gathers every picture with `tag`, from every folder.
    fn open_tag(&mut self, tag: String) {
        let mut items: Vec<Item> = self.tags.tagged(&tag).into_iter().filter_map(folders::item).collect();
        folders::sort(&mut items);
        self.show(Showing::Tag(tag), items);
    }

    /// Puts `items` in the grid. The selection keeps what's still there.
    fn show(&mut self, showing: Showing, items: Vec<Item>) {
        if self.showing != showing {
            self.viewing = None;
            self.anchor = None;
            self.renaming = None;
        }
        self.showing = showing;
        self.items = items;
        let shown: HashSet<&PathBuf> = self.items.iter().map(|item| &item.path).collect();
        self.selection.retain(|path| shown.contains(path));
        self.unthumbable.retain(|path| shown.contains(path));
        self.refresh_lineage();
        self.rebuild_cells();
    }

    /// The window says which pictures are on screen. The grid's cells move
    /// only when that leaves the ones it has. True when they did.
    fn set_visible(&mut self, first: usize, end: usize) -> bool {
        self.visible = first..end.max(first);
        let len = self.items.len();
        let on_screen = self.visible.start.min(len)..self.visible.end.min(len);
        if self.shown.start <= on_screen.start && on_screen.end <= self.shown.end {
            return false;
        }
        self.rebuild_cells();
        true
    }

    /// Makes the grid's cells for the pictures on screen and a screen
    /// either side, lets go of thumbnails no longer wanted, and asks for
    /// the missing ones.
    fn rebuild_cells(&mut self) {
        let len = self.items.len();
        let screen = self.visible.len().max(1);
        let start = self.visible.start.saturating_sub(screen).min(len);
        self.shown = start..self.visible.end.saturating_add(screen).min(len).max(start);
        let cells: Vec<Cell> = self.items[self.shown.clone()]
            .iter()
            .map(|item| cell(item, self.thumbs.get(&item.path).map(|(_, image)| image.clone()), self.selection.contains(&item.path)))
            .collect();
        self.cells.set_vec(cells);
        let keep: HashSet<&PathBuf> = self.items[self.shown.clone()]
            .iter()
            .map(|item| &item.path)
            .chain(self.step_paths.iter().flatten())
            .chain(self.selection.iter().filter(|_| self.selection.len() == 1))
            .collect();
        self.thumbs.retain(|path, _| keep.contains(path));
        self.request_thumbnails();
    }

    /// Shows what's showing again, after tags changed under it.
    fn reshow(&mut self) {
        match self.showing.clone() {
            Showing::All => self.open_all(),
            Showing::Folder(dir) => self.open_folder(dir),
            Showing::Tag(tag) => self.open_tag(tag),
        }
    }

    /// Add folder: a folder from elsewhere joins the list, after `~/Zyme`'s
    /// tree. `~/Zyme` itself opens All files, and a folder inside it is in
    /// the tree already: it's shown again if it was hidden, and opened.
    fn add_folder(&mut self, dir: PathBuf) {
        match self.home.clone() {
            Some(home) if dir == home => self.open_all(),
            Some(home) if dir.starts_with(&home) => {
                let before = self.settings.hidden.len();
                self.settings.hidden.retain(|hidden| !dir.starts_with(hidden));
                if self.settings.hidden.len() != before {
                    self.save_settings();
                }
                // Unfolded down to it, so it's seen.
                self.expanded.extend(dir.ancestors().skip(1).take_while(|up| up.starts_with(&home) && *up != home).map(Path::to_owned));
                self.refresh_sidebar();
                self.reload_all_tags();
                self.open_folder(dir);
            }
            _ => {
                self.settings.add(dir.clone());
                self.save_settings();
                self.refresh_sidebar();
                self.reload_all_tags();
                self.open_folder(dir);
                self.reindex();
            }
        }
    }

    /// New folder: `~/Zyme/untitled folder` (`untitled folder 2`… if taken),
    /// opened, with its name ready to be typed over.
    fn new_folder(&mut self) {
        let Some(home) = self.home.clone() else {
            self.error = "there's no home folder for ~/Zyme".to_owned();
            return;
        };
        let made = fs::create_dir_all(&home).map_err(|err| ops::describe(&home, &err)).and_then(|()| ops::new_free_folder(&home, UNTITLED));
        match made {
            Ok(dir) => {
                self.refresh_sidebar();
                self.open_folder(dir.clone());
                self.renaming = Some(dir);
                self.reindex();
            }
            Err(err) => self.error = err,
        }
    }

    /// Rename, from a folder's menu: its name opens for editing.
    fn start_rename(&mut self, index: usize) {
        self.renaming = self.tree.get(index).map(|node| node.path.clone());
    }

    /// Escape in the name editor: the folder keeps its name.
    fn cancel_rename(&mut self) {
        self.renaming = None;
    }

    /// Enter in the name editor, or a press elsewhere: renames the folder
    /// being named. Everything kept about it (the added list, hidden
    /// folders, what's unfolded, what's open) follows the new name. A
    /// refused name is said, and the folder keeps the one it had.
    fn rename_folder(&mut self, name: &str) {
        let Some(from) = self.renaming.take() else { return };
        let to = match ops::rename(&from, name) {
            Ok(to) if to == from => return,
            Ok(to) => to,
            Err(err) => {
                self.error = err;
                return;
            }
        };
        let follow = |path: &mut PathBuf| {
            if let Some(moved) = folders::rebase(path, &from, &to) {
                *path = moved;
            }
        };
        self.settings.folders.iter_mut().for_each(follow);
        self.settings.hidden.iter_mut().for_each(follow);
        self.save_settings();
        self.expanded = self.expanded.drain().map(|path| folders::rebase(&path, &from, &to).unwrap_or(path)).collect();
        // Until the index has been round, what it knew under the old name is
        // under the new one.
        for dir in &mut self.recorded {
            if let Some(moved) = folders::rebase(dir, &from, &to) {
                *dir = moved;
            }
        }
        self.reindex();
        self.refresh_sidebar();
        self.reload_all_tags();
        match self.showing.clone() {
            Showing::Folder(dir) => match folders::rebase(&dir, &from, &to) {
                Some(moved) => self.open_folder(moved),
                None => self.reshow(),
            },
            _ => self.reshow(),
        }
    }

    /// Remove from sidebar: an added folder leaves the list, and a folder in
    /// a tree (`~/Zyme`'s, or below an added one) is hidden. Its files, tags
    /// included, aren't touched.
    fn remove_from_sidebar(&mut self, index: usize) {
        let Some(dir) = self.tree.get(index).map(|node| node.path.clone()) else { return };
        if self.settings.folders.contains(&dir) {
            self.settings.folders.retain(|folder| *folder != dir);
        } else {
            self.settings.hidden.push(dir.clone());
        }
        self.save_settings();
        self.let_go(&dir);
    }

    /// Move to trash: the folder stops being watched and goes to the
    /// platform's trash, from where it can be put back.
    fn trash_folder(&mut self, index: usize) {
        let Some(dir) = self.tree.get(index).map(|node| node.path.clone()) else { return };
        if let Err(err) = ops::trash(std::slice::from_ref(&dir)) {
            self.error = err;
            return;
        }
        self.settings.folders.retain(|folder| *folder != dir);
        self.settings.hidden.retain(|hidden| !hidden.starts_with(&dir));
        self.save_settings();
        self.let_go(&dir);
    }

    /// After `dir` left the sidebar: forgets what's unfolded under it, and
    /// leaves for All files if it, or a folder in it, was open.
    fn let_go(&mut self, dir: &Path) {
        self.expanded.retain(|path| !path.starts_with(dir));
        if self.renaming.as_ref().is_some_and(|path| path.starts_with(dir)) {
            self.renaming = None;
        }
        self.refresh_sidebar();
        self.reload_all_tags();
        self.reindex();
        match &self.showing {
            Showing::Folder(open) if open.starts_with(dir) => self.open_all(),
            _ => self.reshow(),
        }
    }

    /// Show hidden folders: every folder taken off the sidebar comes back.
    fn show_hidden(&mut self) {
        self.settings.hidden.clear();
        self.save_settings();
        self.refresh_sidebar();
        self.reload_all_tags();
        self.reshow();
    }

    /// A choice from a folder's right-click menu.
    fn folder_action(&mut self, index: usize, id: &str) {
        match id {
            "rename" => self.start_rename(index),
            "remove" => self.remove_from_sidebar(index),
            "trash" => self.trash_folder(index),
            "show-hidden" => self.show_hidden(),
            _ => {}
        }
    }

    /// Reads `io.json` again if it changed. True when an entry did.
    fn refresh_io(&mut self) -> bool {
        self.io.as_mut().is_some_and(Watch::refresh)
    }

    /// The apps whose input (or output) is `dir`, by name, as the badge's
    /// hover lists them: "Input for Promise", a line each.
    fn roles(&self, dir: &Path, role: Role) -> String {
        let Some(io) = &self.io else { return String::new() };
        let (word, lines) = match role {
            Role::Input => ("Input", io.entries().iter().filter(|(_, folders)| folders.input.as_deref() == Some(dir)).collect::<Vec<_>>()),
            Role::Output => ("Output", io.entries().iter().filter(|(_, folders)| folders.output == dir).collect()),
        };
        lines.iter().map(|(slug, _)| format!("{word} for {}", app_name(slug))).collect::<Vec<_>>().join("\n")
    }

    /// The apps "Use as input for ▸" (only those that take one) or "Use as
    /// output for ▸" lists for the folder on row `index`, each id its slug,
    /// the app already there checked.
    fn app_items(&self, index: usize, role: Role) -> Vec<ZMenuItem> {
        let (Some(io), Some(node)) = (&self.io, self.tree.get(index)) else { return Vec::new() };
        io.entries()
            .iter()
            .filter_map(|(slug, folders)| {
                let here = match role {
                    Role::Input => folders.input.as_deref()? == node.path,
                    Role::Output => folders.output == node.path,
                };
                Some(ZMenuItem {
                    id: slug.as_str().into(),
                    label: app_name(slug).into(),
                    shortcut: if here { "✓".into() } else { Default::default() },
                    enabled: true,
                    separator: false,
                })
            })
            .collect()
    }

    /// "Use as input (or output) for ▸ <app>": points that app's entry at
    /// the folder on row `index`, and changes nothing else in the file.
    fn use_as(&mut self, index: usize, role: Role, slug: &str) {
        let Some(dir) = self.tree.get(index).map(|node| node.path.clone()) else { return };
        let Some(io) = &mut self.io else {
            self.error = "there's no config folder for io.json".to_owned();
            return;
        };
        if let Err(err) = io.set(slug, role, dir) {
            self.error = format!("can't change {}: {err}", io.config().file().display());
        }
    }

    /// Pull: `typed` random pictures from the server that aren't anywhere
    /// in the open folder yet, into its top level, on a thread of its own.
    /// Only with a folder open, and one pull at a time.
    fn start_pull(&mut self, typed: &str) {
        let Showing::Folder(dir) = self.showing.clone() else {
            self.error = "open a folder to pull into it".to_owned();
            return;
        };
        if self.pulling.is_some() {
            return;
        }
        let Ok(count) = typed.trim().parse::<i64>() else {
            self.error = format!("pull takes a number from {} to {}", pull::MIN_COUNT, pull::MAX_COUNT);
            return;
        };
        self.pull_count = count.clamp(pull::MIN_COUNT.into(), pull::MAX_COUNT.into()) as u32;
        let cancel = Arc::new(AtomicBool::new(false));
        self.pulling = Some(Pulling {
            dir: dir.clone(),
            asked: self.pull_count as usize,
            wanted: None,
            new: 0,
            landed: 0,
            failed: 0,
            cancel: Arc::clone(&cancel),
        });
        self.pull_note = None;
        let (server, count, send) = (self.server.clone(), self.pull_count as usize, self.pulls.clone());
        std::thread::spawn(move || {
            pull::run(&server, &dir, count, &cancel, &mut |event| {
                let _ = send.unbounded_send(event);
            });
        });
    }

    /// Cancel: the pull stops at the next chance and keeps what arrived.
    fn cancel_pull(&mut self) {
        if let Some(pulling) = &self.pulling {
            pulling.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// What the pull's thread reported. A picture that landed has where it
    /// came from recorded in its folder, and shows at once if its folder is
    /// open. Failures go to the status line and stderr.
    fn pull_event(&mut self, event: pull::Event) {
        let Some(pulling) = self.pulling.as_mut() else { return };
        match event {
            pull::Event::Started { wanted, new } => {
                pulling.wanted = Some(wanted);
                pulling.new = new;
            }
            pull::Event::Landed(landed) => {
                pulling.landed += 1;
                self.record_pull(landed);
                if matches!(&self.showing, Showing::Folder(dir) if self.pulling.as_ref().is_some_and(|pulling| pulling.dir == *dir)) {
                    self.follow_view();
                }
            }
            pull::Event::Failed(err) => {
                pulling.failed += 1;
                eprintln!("zyme-library: pull: {err}");
                self.error = format!("pull: {err}");
            }
            pull::Event::Finished { cancelled } => {
                let note = pull_summary(pulling, cancelled);
                self.pull_note = Some((pulling.dir.clone(), note));
                self.pulling = None;
                self.reindex();
            }
        }
    }

    /// Records where a pulled picture came from in its folder's
    /// `.zyme-library.json`, read fresh so nothing written since is lost.
    fn record_pull(&mut self, landed: pull::Landed) {
        let dir = landed.dir;
        self.reload_tags(&dir);
        let Some(record) = self.tags.folders.get_mut(&dir) else {
            self.error = format!("can't record where {} came from: {}'s {} couldn't be read", landed.file, dir.display(), tags::FILE);
            return;
        };
        record.fetched.insert(landed.file.clone(), tags::Fetched { url: landed.url, name: landed.file });
        if let Err(err) = record.save(&dir) {
            self.error = format!("can't record where the pulled pictures came from in {}: {err}", dir.display());
        }
    }

    /// The header's pull line: the progress while a pull runs (naming its
    /// folder when another view is open), else how the last one into the
    /// open folder went.
    fn pull_status(&self) -> String {
        if let Some(pulling) = &self.pulling {
            let into = match &self.showing {
                Showing::Folder(dir) if *dir == pulling.dir => String::new(),
                _ => format!(" into {}", folders::label(&pulling.dir)),
            };
            return match pulling.wanted {
                _ if pulling.cancel.load(Ordering::Relaxed) => "Cancelling…".to_owned(),
                None => format!("Reading the server{into}…"),
                Some(wanted) => format!("Pulling {} of {wanted}{into}", (pulling.landed + pulling.failed + 1).min(wanted)),
            };
        }
        match (&self.pull_note, &self.showing) {
            (Some((dir, note)), Showing::Folder(open)) if dir == open => note.clone(),
            _ => String::new(),
        }
    }

    fn save_settings(&mut self) {
        if !self.saves {
            return;
        }
        if let Err(err) = self.settings.save() {
            self.error = format!("can't save the folder list: {err}");
        }
    }

    /// A click in the grid: alone it selects one picture, with Ctrl it
    /// toggles one, with Shift it selects a range from the last click.
    fn press(&mut self, index: usize, ctrl: bool, shift: bool) {
        let Some(path) = self.items.get(index).map(|item| item.path.clone()) else { return };
        match (shift, self.anchor) {
            (true, Some(anchor)) => {
                if !ctrl {
                    self.selection.clear();
                }
                let range = anchor.min(index)..=anchor.max(index);
                self.selection.extend(self.items[range].iter().map(|item| item.path.clone()));
            }
            _ if ctrl => {
                if !self.selection.remove(&path) {
                    self.selection.insert(path);
                }
                self.anchor = Some(index);
            }
            _ => {
                self.selection = HashSet::from([path]);
                self.anchor = Some(index);
            }
        }
        self.selection_changed();
    }

    fn select_all(&mut self) {
        self.selection = self.items.iter().map(|item| item.path.clone()).collect();
        self.selection_changed();
    }

    fn clear_selection(&mut self) {
        self.selection.clear();
        self.anchor = None;
        self.selection_changed();
    }

    /// Patches the grid's selection marks and redoes the lineage panel.
    fn selection_changed(&mut self) {
        for (index, item) in self.items[self.shown.clone()].iter().enumerate() {
            let selected = self.selection.contains(&item.path);
            if let Some(mut row) = self.cells.row_data(index)
                && row.selected != selected
            {
                row.selected = selected;
                self.cells.set_row_data(index, row);
            }
        }
        self.refresh_lineage();
    }

    /// The selected pictures, in grid order.
    fn selected(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|item| self.selection.contains(&item.path))
    }

    /// Adds a typed tag to every selected picture, spelled as it already is
    /// anywhere in the library.
    fn add_tag(&mut self, typed: &str) {
        let Some(tag) = tags::clean(typed) else {
            self.error = "a tag is a word or a few, up to 64 characters".to_owned();
            return;
        };
        let tag = self.tags.spelling(&tag).unwrap_or(tag);
        self.edit_tags(|tags, name| tags.add(name, &tag));
    }

    /// Takes a tag off every selected picture.
    fn remove_tag(&mut self, tag: &str) {
        self.edit_tags(|tags, name| tags.remove(name, tag));
    }

    /// Applies `edit` to each selected picture's tags and saves each folder
    /// touched, once.
    fn edit_tags(&mut self, edit: impl Fn(&mut tags::FolderTags, &str)) {
        let mut by_folder: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
        let mut unnamed = None;
        for item in self.selected() {
            match (item.path.parent(), item.path.file_name().and_then(|name| name.to_str())) {
                (Some(dir), Some(name)) => by_folder.entry(dir.to_owned()).or_default().push(name.to_owned()),
                _ => unnamed = Some(item.path.clone()),
            }
        }
        if let Some(path) = unnamed {
            self.error = format!("can't tag {}: its name isn't UTF-8", path.display());
        }
        for (dir, names) in by_folder {
            // A folder All files reached with no tags yet is read now.
            if !self.tags.folders.contains_key(&dir) {
                self.reload_tags(&dir);
            }
            // Left out when its tag file couldn't be read: never written over.
            let Some(tags) = self.tags.folders.get_mut(&dir) else {
                self.error = format!("can't tag in {}: its tag file couldn't be read", dir.display());
                continue;
            };
            for name in &names {
                edit(tags, name);
            }
            if let Err(err) = tags.save(&dir) {
                self.error = format!("can't save the tags in {}: {err}", dir.display());
                self.reload_tags(&dir);
            } else if !self.recorded.contains(&dir) {
                // Kept in the tag list until the index finds its new file.
                self.recorded.push(dir);
                self.reindex();
            }
        }
        if matches!(self.showing, Showing::Tag(_)) {
            self.reshow();
        }
    }

    /// Shows one picture large. It's read on a thread of its own: a big
    /// scan or a many-layered `.zyme` would otherwise stall the window.
    fn open_item(&mut self, index: usize) {
        let Some(path) = self.items.get(index).map(|item| item.path.clone()) else { return };
        self.selection = HashSet::from([path.clone()]);
        self.anchor = Some(index);
        self.selection_changed();
        self.viewing = Some(path.clone());
        self.view = None;
        let send = self.views.clone();
        std::thread::spawn(move || {
            let picture = zyme_thumbs::picture(&path);
            let _ = send.unbounded_send((path, picture));
        });
    }

    fn view_done(&mut self, (path, picture): View) {
        if self.viewing.as_ref() != Some(&path) {
            return;
        }
        match picture {
            Some(pixels) => self.view = Some(to_image(&pixels)),
            None => {
                self.viewing = None;
                self.error = format!("can't show {}", path.display());
            }
        }
    }

    fn close_view(&mut self) {
        self.viewing = None;
        self.view = None;
    }

    fn set_size(&mut self, size: u32) {
        self.settings.size = size;
        self.request_thumbnails();
    }

    /// The cache size that's sharp at the grid's cell size.
    fn wanted(&self) -> Size {
        Size::at_least((self.settings.size as f32 * self.scale).ceil() as u32)
    }

    /// Asks for the thumbnails of the pictures with cells that are missing
    /// or too small, those on screen first. A smaller one keeps showing
    /// until the larger arrives.
    fn request_thumbnails(&mut self) {
        let want = self.wanted();
        let on_screen = self.visible.start.clamp(self.shown.start, self.shown.end)..self.visible.end.clamp(self.shown.start, self.shown.end);
        let paths = self.items[on_screen.clone()]
            .iter()
            .chain(&self.items[self.shown.start..on_screen.start])
            .chain(&self.items[on_screen.end..self.shown.end])
            .filter(|item| !self.unthumbable.contains(&item.path))
            .filter(|item| self.thumbs.get(&item.path).is_none_or(|(size, _)| *size < want))
            .map(|item| item.path.clone())
            .collect();
        self.grid.request(paths, want);
    }

    /// A thumbnail arrived, for the grid or the lineage panel. It replaces a
    /// smaller one, never a larger.
    fn thumbnail_done(&mut self, done: zyme_thumbs::Done) {
        let Some(pixels) = done.pixels else {
            if !self.thumbs.contains_key(&done.path) {
                self.unthumbable.insert(done.path);
            }
            return;
        };
        if self.thumbs.get(&done.path).is_some_and(|(size, _)| *size > done.size) {
            return;
        }
        let image = to_image(&pixels);
        if let Some(index) = self.items[self.shown.clone()].iter().position(|item| item.path == done.path)
            && let Some(mut row) = self.cells.row_data(index)
        {
            row.thumb = image.clone();
            row.has_thumb = true;
            self.cells.set_row_data(index, row);
        }
        for (index, path) in self.step_paths.iter().enumerate() {
            if path.as_ref() == Some(&done.path)
                && let Some(mut row) = self.steps.row_data(index)
            {
                row.thumb = image.clone();
                row.has_thumb = true;
                self.steps.set_row_data(index, row);
            }
        }
        self.thumbs.insert(done.path, (done.size, image));
    }

    /// Rebuilds the lineage panel, for one selected picture only, and asks
    /// for its ancestors' thumbnails.
    fn refresh_lineage(&mut self) {
        let only = {
            let mut selected = self.selected();
            match (selected.next(), selected.next()) {
                (Some(item), None) => Some(item.path.clone()),
                _ => None,
            }
        };
        // A server's URL leads into the folders with records, by their provenance.
        let roots: Vec<&Path> = self.recorded.iter().map(PathBuf::as_path).collect();
        let strips = only.map(|path| lineage::lineage(&path, &roots)).unwrap_or_default();
        let mut rows = Vec::new();
        self.step_paths.clear();
        for strip in strips {
            for (index, step) in strip.steps.into_iter().enumerate() {
                let thumb = step.path.as_ref().and_then(|path| self.thumbs.get(path)).map(|(_, image)| image.clone());
                rows.push(LineStep {
                    heading: if index == 0 { strip.title.to_uppercase().into() } else { Default::default() },
                    name: step.name.into(),
                    note: step.note.into(),
                    found: step.path.is_some(),
                    has_thumb: thumb.is_some(),
                    thumb: thumb.unwrap_or_default(),
                });
                self.step_paths.push(step.path);
            }
        }
        self.steps.set_vec(rows);
        let wanted = self.step_paths.iter().flatten().filter(|path| !self.thumbs.contains_key(*path)).cloned().collect();
        self.side.request(wanted, Size::Normal);
    }

    /// The selection's tags: every tag any of them has, and whether all do.
    fn selection_tags(&self) -> Vec<SelectedTag> {
        let mut counts: BTreeMap<String, (String, usize)> = BTreeMap::new();
        let mut total = 0;
        for item in self.selected() {
            total += 1;
            let (Some(dir), Some(name)) = (item.path.parent(), item.path.file_name().and_then(|name| name.to_str()))
            else {
                continue;
            };
            for tag in self.tags.folders.get(dir).map_or(&[][..], |tags| tags.of(name)) {
                counts.entry(tags::key(tag)).or_insert_with(|| (tag.clone(), 0)).1 += 1;
            }
        }
        counts
            .into_values()
            .map(|(name, count)| SelectedTag {
                name: name.into(),
                partial: if count < total { format!("{count} of {total}").into() } else { Default::default() },
            })
            .collect()
    }

    fn present(&self, app: &App) {
        let current_folder = match &self.showing {
            Showing::Folder(dir) => Some(dir),
            _ => None,
        };
        let current_tag = match &self.showing {
            Showing::Tag(tag) => Some(tag.as_str()),
            _ => None,
        };
        app.set_all_current(self.showing == Showing::All);
        let folders: Vec<Folder> = self
            .tree
            .iter()
            .map(|node| Folder {
                name: folders::label(&node.path).into(),
                current: current_folder == Some(&node.path),
                missing: !node.path.is_dir(),
                depth: node.depth as i32,
                expandable: node.expandable,
                expanded: self.expanded.contains(&node.path),
                home: node.home,
                renaming: self.renaming.as_ref() == Some(&node.path),
                inputs: self.roles(&node.path, Role::Input).into(),
                outputs: self.roles(&node.path, Role::Output).into(),
            })
            .collect();
        if !self.folder_rows.iter().eq(folders.iter().cloned()) {
            self.folder_rows.set_vec(folders);
        }
        app.set_hidden_count(self.settings.hidden.len() as i32);
        let apps = self.io.as_ref().map(Watch::entries);
        app.set_has_apps(apps.is_some_and(|entries| !entries.is_empty()));
        app.set_has_input_apps(apps.is_some_and(|entries| entries.values().any(|folders| folders.input.is_some())));
        let listed: Vec<TagRow> = self
            .tags
            .listed()
            .into_iter()
            .map(|listed| TagRow {
                current: current_tag.is_some_and(|tag| tags::same(tag, &listed.name)),
                name: listed.name.into(),
                count: listed.count.to_string().into(),
            })
            .collect();
        app.set_tags(ModelRc::from(Rc::new(VecModel::from(listed))));
        let (title, subtitle) = match &self.showing {
            Showing::All if self.indexing => ("All files".to_owned(), "home folder and drives · indexing…".to_owned()),
            Showing::All => ("All files".to_owned(), "home folder and drives, newest first".to_owned()),
            Showing::Folder(dir) => (folders::label(dir), dir.display().to_string()),
            Showing::Tag(tag) => (tag.clone(), "tag · every folder".to_owned()),
        };
        app.set_title_text(title.into());
        app.set_subtitle(subtitle.into());
        app.set_total(self.items.len() as i32);
        app.set_first(self.shown.start as i32);
        app.set_count(match self.items.len() {
            1 => "1 picture".into(),
            n => format!("{n} pictures").into(),
        });
        app.set_size(self.settings.size as f32);
        app.set_error(self.error.as_str().into());
        app.set_can_pull(matches!(self.showing, Showing::Folder(_)));
        app.set_pulling(self.pulling.is_some());
        app.set_pull_status(self.pull_status().into());

        let count = self.selection.len();
        app.set_selected_count(count as i32);
        let only = (count == 1).then(|| self.selected().next()).flatten();
        app.set_selected_name(only.map(|item| item.name.as_str()).unwrap_or_default().into());
        app.set_selected_kind(only.map(|item| item.kind.to_uppercase()).unwrap_or_default().into());
        let thumb = only.and_then(|item| self.thumbs.get(&item.path)).map(|(_, image)| image.clone());
        app.set_selected_has_thumb(thumb.is_some());
        app.set_selected_thumb(thumb.unwrap_or_default());
        app.set_selected_tags(ModelRc::from(Rc::new(VecModel::from(self.selection_tags()))));

        app.set_viewing(self.viewing.is_some());
        app.set_view_name(
            self.viewing
                .as_deref()
                .and_then(Path::file_name)
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
                .into(),
        );
        app.set_view_ready(self.view.is_some());
        app.set_view_image(self.view.clone().unwrap_or_default());
    }
}

/// An app's name from its slug, as menus and hovers show it: `promise` is
/// Promise, `brush-designer` Brush designer.
fn app_name(slug: &str) -> String {
    let words = slug.replace(['-', '_'], " ");
    let mut chars = words.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn role(name: &str) -> Role {
    if name == "input" { Role::Input } else { Role::Output }
}

/// How a finished pull went, in a line: "Pulled 20", or what it fell
/// short by and why.
fn pull_summary(pulling: &Pulling, cancelled: bool) -> String {
    let landed = pulling.landed;
    let mut note = match pulling.wanted {
        None => "Couldn't read the server".to_owned(),
        Some(_) if cancelled => format!("Cancelled: pulled {landed} of {}", pulling.asked),
        Some(0) => "Nothing new on the server".to_owned(),
        Some(_) if pulling.new < pulling.asked => {
            let only = if pulling.new == 1 { "only 1 was new".to_owned() } else { format!("only {} were new", pulling.new) };
            format!("Pulled {landed} of {}: {only}", pulling.asked)
        }
        Some(_) if landed < pulling.asked => format!("Pulled {landed} of {}", pulling.asked),
        Some(_) => format!("Pulled {landed}"),
    };
    if pulling.failed > 0 {
        note += &format!(" · {} failed", pulling.failed);
    }
    note
}

fn cell(item: &Item, thumb: Option<Image>, selected: bool) -> Cell {
    Cell {
        name: item.name.as_str().into(),
        glyph: item.kind.chars().take(4).collect::<String>().to_uppercase().into(),
        has_thumb: thumb.is_some(),
        thumb: thumb.unwrap_or_default(),
        selected,
    }
}

fn to_image(pixels: &RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height()))
}

#[derive(Clone)]
struct Ctx {
    app: slint::Weak<App>,
    library: Rc<RefCell<Library>>,
}

impl Ctx {
    /// Runs one action. The last error goes as it starts: the next action is
    /// what supersedes a message.
    fn act(&self, action: impl FnOnce(&mut Library)) {
        let Some(app) = self.app.upgrade() else { return };
        let mut library = self.library.borrow_mut();
        library.error.clear();
        action(&mut library);
        library.refresh_sidebar();
        library.refresh_io();
        library.present(&app);
    }

    /// Feeds results from worker threads to the library on the UI thread.
    /// They aren't actions, so they leave the error line be.
    fn receive<T: 'static>(
        &self,
        mut results: UnboundedReceiver<T>,
        handle: fn(&mut Library, T),
    ) -> Result<(), slint::PlatformError> {
        let ctx = self.clone();
        slint::spawn_local(async move {
            while let Some(result) = std::future::poll_fn(|cx| Pin::new(&mut results).poll_next(cx)).await {
                handle(&mut ctx.library.borrow_mut(), result);
                if let Some(app) = ctx.app.upgrade() {
                    ctx.library.borrow().present(&app);
                }
            }
        })
        .map(drop)
        .map_err(|err| slint::PlatformError::Other(err.to_string()))
    }
}

fn main() -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;

    let (thumbs, thumb_results) = futures_channel::mpsc::unbounded();
    let (views, view_results) = futures_channel::mpsc::unbounded();
    let (pulls, pull_results) = futures_channel::mpsc::unbounded();
    let (snapshots, snapshot_results) = futures_channel::mpsc::unbounded();
    let mut library = Library::new(Settings::load(), zyme_io::home(), &thumbs, views, pulls);
    library.scale = app.window().scale_factor();
    library.io = zyme_io::Config::open().map(Watch::new);
    app.set_cells(ModelRc::from(Rc::clone(&library.cells)));
    app.set_steps(ModelRc::from(Rc::clone(&library.steps)));
    app.set_folders(ModelRc::from(Rc::clone(&library.folder_rows)));
    // All files as the last run left it, at once; the index's thread then
    // brings it up to date (or walks everything, the first time).
    let file = index::Index::file();
    let saved = file.as_deref().map(index::Index::load).unwrap_or_default();
    library.index_update(saved.snapshot(saved.is_empty()));
    library.machine = index::Roots::machine();
    library.indexer = Some(index::spawn(saved, library.roots(), file, snapshots));
    library.open_all();
    library.present(&app);

    let ctx = Ctx { app: app.as_weak(), library: Rc::new(RefCell::new(library)) };
    ctx.receive(thumb_results, Library::thumbnail_done)?;
    ctx.receive(view_results, Library::view_done)?;
    ctx.receive(pull_results, Library::pull_event)?;
    ctx.receive(snapshot_results, Library::index_update)?;
    wire(&app, &ctx);

    // Watches for the view on screen changing on disk, once a second.
    let disk_timer = slint::Timer::default();
    let c = ctx.clone();
    disk_timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(app) = c.app.upgrade() else { return };
        let mut library = c.library.borrow_mut();
        if library.follow_disk() {
            library.present(&app);
        }
    });

    app.run()?;

    // The cell size is saved once, on the way out, not on every slider step.
    let library = ctx.library.borrow();
    if let Err(err) = library.settings.save() {
        eprintln!("zyme-library: can't save settings: {err}");
    }
    Ok(())
}

fn wire(app: &App, ctx: &Ctx) {
    let c = ctx.clone();
    app.on_add_folder(move || {
        let c = c.clone();
        let _ = slint::spawn_local(async move {
            if let Some(dir) = zyme_app::pick_folder("Add a folder").await {
                c.act(|library| library.add_folder(dir));
            }
        });
    });
    let c = ctx.clone();
    app.on_new_folder(move || c.act(Library::new_folder));
    let c = ctx.clone();
    app.on_open_folder(move |index| c.act(|library| library.open_row(index as usize)));
    let c = ctx.clone();
    app.on_toggle_folder(move |index| c.act(|library| library.toggle(index as usize)));
    let c = ctx.clone();
    app.on_folder_action(move |index, id| c.act(|library| library.folder_action(index as usize, &id)));
    // The app list for "Use as … for ▸", asked for as it opens. Not an
    // action: it changes nothing.
    let c = ctx.clone();
    app.on_app_menu(move |index, name| {
        if let Some(app) = c.app.upgrade() {
            let items = c.library.borrow().app_items(index as usize, role(&name));
            app.set_app_items(ModelRc::from(Rc::new(VecModel::from(items))));
        }
    });
    let c = ctx.clone();
    app.on_use_as(move |index, name, slug| c.act(|library| library.use_as(index as usize, role(&name), &slug)));
    let c = ctx.clone();
    app.on_show_hidden(move || c.act(Library::show_hidden));
    let c = ctx.clone();
    app.on_rename_folder(move |name| c.act(|library| library.rename_folder(&name)));
    let c = ctx.clone();
    app.on_cancel_rename(move || c.act(Library::cancel_rename));
    let c = ctx.clone();
    app.on_open_all(move || c.act(Library::open_all));
    let c = ctx.clone();
    app.on_open_tag(move |tag| c.act(|library| library.open_tag(tag.into())));
    let c = ctx.clone();
    app.on_press(move |index, ctrl, shift| c.act(|library| library.press(index as usize, ctrl, shift)));
    let c = ctx.clone();
    app.on_select_all(move || c.act(Library::select_all));
    let c = ctx.clone();
    app.on_clear_selection(move || c.act(Library::clear_selection));
    let c = ctx.clone();
    app.on_add_tag(move |tag| c.act(|library| library.add_tag(&tag)));
    let c = ctx.clone();
    app.on_remove_tag(move |tag| c.act(|library| library.remove_tag(&tag)));
    let c = ctx.clone();
    app.on_open_item(move |index| c.act(|library| library.open_item(index as usize)));
    let c = ctx.clone();
    app.on_close_view(move || c.act(Library::close_view));
    let c = ctx.clone();
    app.on_size_changed(move |size| c.act(|library| library.set_size(size.round() as u32)));
    let c = ctx.clone();
    app.on_pull(move |typed| {
        c.act(|library| library.start_pull(&typed));
        // The field shows the number it pulled, brought into range.
        if let Some(app) = c.app.upgrade() {
            app.set_pull_count(c.library.borrow().pull_count.to_string().into());
        }
    });
    let c = ctx.clone();
    app.on_cancel_pull(move || c.act(Library::cancel_pull));
    // Scrolling: not an action, so the status line stays, and the window is
    // only told when the cells moved.
    let c = ctx.clone();
    app.on_on_screen(move |first, end| {
        let Some(app) = c.app.upgrade() else { return };
        let mut library = c.library.borrow_mut();
        if library.set_visible(first.max(0) as usize, end.max(0) as usize) {
            library.present(&app);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A library over two added scratch folders, `a` with `a.png` and `b`
    /// with `b.jpg` and `notes.txt`, and a home, `Zyme`, not made yet. The
    /// real settings are never saved: `saves` is off.
    fn library(name: &str) -> (Library, PathBuf) {
        let root = std::env::temp_dir().join(format!("zyme-library-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (folder, file) in [("a", "a.png"), ("b", "b.jpg"), ("b", "notes.txt")] {
            fs::create_dir_all(root.join(folder)).expect("folder");
            fs::write(root.join(folder).join(file), "x").expect("file");
        }
        library_over(&root)
    }

    /// A library over `root`'s `a` and `b`, with `root/Zyme` its home and
    /// nothing indexed yet: the machine's roots are left out.
    fn library_over(root: &Path) -> (Library, PathBuf) {
        let settings = Settings { folders: vec![root.join("a"), root.join("b")], ..Settings::default() };
        let (thumbs, _) = futures_channel::mpsc::unbounded();
        let (views, _) = futures_channel::mpsc::unbounded();
        let (pulls, _) = futures_channel::mpsc::unbounded();
        let mut library = Library::new(settings, Some(root.join("Zyme")), &thumbs, views, pulls);
        library.saves = false;
        (library, root.to_owned())
    }

    /// The sidebar's FOLDERS, by name, indented two spaces a level.
    fn tree(library: &Library) -> Vec<String> {
        library.tree.iter().map(|node| format!("{}{}", "  ".repeat(node.depth), folders::label(&node.path))).collect()
    }

    fn row(library: &Library, name: &str) -> usize {
        library.tree.iter().position(|node| folders::label(&node.path) == name).expect("in the sidebar")
    }

    fn names(library: &Library) -> Vec<&str> {
        library.items.iter().map(|item| item.name.as_str()).collect()
    }

    /// The names shown, by name: for All files, whose order is by time.
    fn sorted(library: &Library) -> Vec<&str> {
        let mut names = names(library);
        names.sort_unstable();
        names
    }

    /// Indexes the library's roots afresh, as its thread would, and shows
    /// what it found.
    fn indexed(library: &mut Library) -> index::Index {
        let mut index = index::Index::default();
        index.rescan(&library.roots(), &mut |_| {});
        library.index_update(index.snapshot(false));
        index
    }

    fn select(library: &mut Library, name: &str) {
        let index = library.items.iter().position(|item| item.name == name).expect("shown");
        library.press(index, false, false);
    }

    #[test]
    fn all_files_gathers_every_folder() {
        let (mut library, root) = library("all");
        assert_eq!(library.showing, Showing::All, "the library opens on All files");
        indexed(&mut library);
        assert_eq!(sorted(&library), ["a.png", "b.jpg"]);

        // A folder that's gone adds nothing and says nothing.
        library.settings.folders.push(root.join("unplugged"));
        indexed(&mut library);
        assert_eq!(sorted(&library), ["a.png", "b.jpg"]);
        assert!(library.error.is_empty(), "{}", library.error);

        // Tags made in All files land in each picture's own folder.
        select(&mut library, "b.jpg");
        library.add_tag("torn paper");
        assert_eq!(library.tags.tagged("torn paper"), [root.join("b/b.jpg")]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn all_files_follows_the_index_newest_first() {
        let (mut library, root) = library("all-follow");
        let mut index = indexed(&mut library);
        let roots = library.roots();
        assert!(!index.rescan(&roots, &mut |_| {}), "nothing changed");
        select(&mut library, "a.png");
        // Saved from Promise, anywhere under a root: no folder added for it.
        fs::create_dir_all(root.join("b/deep")).expect("folder");
        fs::write(root.join("b/deep/c.webp"), "x").expect("saved from Promise");
        assert!(index.rescan(&roots, &mut |_| {}));
        library.index_update(index.snapshot(false));
        assert_eq!(names(&library)[0], "c.webp", "newest first");
        assert_eq!(sorted(&library), ["a.png", "b.jpg", "c.webp"]);
        assert!(library.selection.contains(&root.join("a/a.png")), "the selection stays");

        // A picture in a folder with no tags yet can be tagged from All files.
        select(&mut library, "c.webp");
        library.add_tag("found");
        assert!(library.error.is_empty(), "{}", library.error);
        assert_eq!(library.tags.tagged("found"), [root.join("b/deep/c.webp")]);
        assert!(library.recorded.contains(&root.join("b/deep")));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_restart_shows_the_saved_index_at_once() {
        let (mut library, root) = library("restart");
        let index = indexed(&mut library);
        let file = root.join("cache/zyme/library-index.json");
        index.save(&file).expect("save");

        let (mut again, _) = library_over(&root);
        assert!(again.items.is_empty());
        again.index_update(index::Index::load(&file).snapshot(false));
        assert_eq!(sorted(&again), ["a.png", "b.jpg"], "before any walk");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_grid_has_cells_for_whats_on_screen_only() {
        let (mut library, root) = library("cells");
        for n in 0..500 {
            fs::write(root.join(format!("a/{n:03}.png")), "x").expect("picture");
        }
        indexed(&mut library);
        assert_eq!(library.items.len(), 502);
        assert!(!library.set_visible(0, 40), "the first screen has cells already");
        assert_eq!(library.cells.row_count(), FIRST_SCREEN * 2);
        assert!(library.set_visible(300, 340), "scrolled away");
        assert_eq!(library.shown, 260..380);
        assert_eq!(library.cells.row_count(), 120);
        assert!(!library.set_visible(310, 350), "still within");
        // A press reports its place among all the pictures.
        library.press(301, false, false);
        assert!(library.selection.contains(&library.items[301].path));
        assert!(library.cells.row_data(41).is_some_and(|cell| cell.selected));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_view_follows_the_disk_and_a_tag_view_is_left_alone() {
        let (mut library, root) = library("follow-folder");
        let dir = root.join("a");
        library.open_folder(dir.clone());
        assert_eq!(names(&library), ["a.png"]);
        fs::write(dir.join("b.png"), "x").expect("saved from Promise");
        fs::write(dir.join("notes.txt"), "x").expect("not a picture");
        assert!(library.follow_disk());
        assert_eq!(names(&library), ["a.png", "b.png"]);

        library.open_tag("anything".to_owned());
        fs::remove_file(dir.join("a.png")).expect("delete");
        assert!(!library.follow_disk(), "a tag view isn't watched");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_fresh_home_gets_zyme_and_new_folder_names_it_there() {
        let (mut library, root) = library("home");
        let home = root.join("Zyme");
        assert!(home.is_dir(), "~/Zyme is made at start");
        assert_eq!(tree(&library), ["a", "b"]);

        library.new_folder();
        let made = home.join(UNTITLED);
        assert!(made.is_dir());
        assert_eq!(tree(&library), ["untitled folder", "a", "b"], "~/Zyme's folders come before the added ones");
        assert_eq!(library.showing, Showing::Folder(made.clone()), "selected in the sidebar");
        assert_eq!(library.renaming.as_ref(), Some(&made), "its name is open for editing");

        library.rename_folder("Refs");
        assert!(home.join("Refs").is_dir() && !made.exists());
        assert_eq!(library.showing, Showing::Folder(home.join("Refs")));
        assert!(library.renaming.is_none());

        // Escape keeps the name; a second one is numbered while the first
        // is still untitled.
        library.new_folder();
        library.cancel_rename();
        library.new_folder();
        assert_eq!(tree(&library), ["Refs", "untitled folder", "untitled folder 2", "a", "b"]);

        // A taken name is refused and said; the folder keeps its own.
        library.start_rename(row(&library, "untitled folder 2"));
        library.rename_folder("Refs");
        assert!(!library.error.is_empty());
        assert!(home.join("untitled folder 2").is_dir());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_tree_unfolds_and_all_files_reaches_everywhere() {
        let (mut library, root) = library("tree");
        let home = root.join("Zyme");
        fs::create_dir_all(home.join("Default/scans")).expect("folders");
        fs::write(home.join("loose.png"), "x").expect("loose");
        fs::write(home.join("Default/scans/deep.png"), "x").expect("deep");
        fs::create_dir_all(root.join("a/sub")).expect("added's subfolder");
        fs::write(root.join("a/sub/sub.png"), "x").expect("in it");

        assert!(library.follow_disk(), "the tree follows the disk");
        assert_eq!(tree(&library), ["Default", "a", "b"], "loose pictures aren't a sidebar entry");
        library.toggle(row(&library, "Default"));
        library.toggle(row(&library, "a"));
        library.refresh_sidebar();
        assert_eq!(tree(&library), ["Default", "  scans", "a", "  sub", "b"]);
        assert!(library.tree[0].home && !library.tree[2].home);

        indexed(&mut library);
        assert_eq!(sorted(&library), ["a.png", "b.jpg", "deep.png", "loose.png", "sub.png"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn badges_and_use_as_follow_io_json_both_ways() {
        let (mut library, root) = library("io");
        let home = root.join("Zyme");
        let config = zyme_io::Config::at(root.join("config/zyme/io.json"), home.clone());
        // Promise joins: ~/Zyme/Default is its input, promise_output its output.
        let (mut promise, error) = config.join("promise", true);
        assert!(error.is_none(), "{error:?}");
        assert!(config.join("brush-designer", false).1.is_none());
        library.io = Some(Watch::new(config.clone()));
        library.refresh_sidebar();
        let default = home.join("Default");
        assert_eq!(library.roles(&default, Role::Input), "Input for Promise");
        assert_eq!(library.roles(&default, Role::Output), "");
        assert_eq!(library.roles(&home.join("promise_output"), Role::Output), "Output for Promise");
        assert_eq!(library.roles(&home.join("brush-designer_output"), Role::Output), "Output for Brush designer");

        // The input list has only apps that take one, the current one checked.
        let items = library.app_items(row(&library, "Default"), Role::Input);
        let listed: Vec<_> = items.iter().map(|item| (item.label.to_string(), item.shortcut.to_string())).collect();
        assert_eq!(listed, [("Promise".to_owned(), "✓".to_owned())]);
        let outputs = library.app_items(row(&library, "a"), Role::Output);
        assert_eq!(outputs.iter().map(|item| item.id.to_string()).collect::<Vec<_>>(), ["brush-designer", "promise"]);
        assert!(outputs.iter().all(|item| item.shortcut.is_empty()));

        // Use as input for ▸ Promise on another folder moves the badge, and
        // Promise draws from it.
        library.use_as(row(&library, "a"), Role::Input, "promise");
        assert!(library.error.is_empty(), "{}", library.error);
        assert_eq!(library.roles(&default, Role::Input), "");
        assert_eq!(library.roles(&root.join("a"), Role::Input), "Input for Promise");
        assert!(promise.refresh());
        assert_eq!(promise.input().map(|input| input.folder), Some(root.join("a")));
        let entries = config.read().expect("read");
        assert_eq!(entries["promise"].output, home.join("promise_output"), "only the input changed");
        assert!(entries["brush-designer"].input.is_none());

        // Changed back in Promise's settings: the next tick moves the badge back.
        promise.set_input(default.clone()).expect("set");
        assert!(library.follow_disk());
        assert_eq!(library.roles(&default, Role::Input), "Input for Promise");
        assert_eq!(library.roles(&root.join("a"), Role::Input), "");
        assert!(!library.refresh_io());

        // An app that takes no input can't be given one.
        library.use_as(row(&library, "a"), Role::Input, "brush-designer");
        assert!(!library.error.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn app_names() {
        assert_eq!(app_name("promise"), "Promise");
        assert_eq!(app_name("brush-designer"), "Brush designer");
        assert_eq!(app_name(""), "");
    }

    #[test]
    fn remove_from_sidebar_hides_or_unlists_and_touches_nothing() {
        let (mut library, root) = library("remove");
        let home = root.join("Zyme");
        fs::create_dir_all(home.join("Default")).expect("folder");
        fs::write(home.join("Default/d.png"), "x").expect("picture");
        library.refresh_sidebar();
        indexed(&mut library);

        // An added folder leaves the list.
        library.open_folder(root.join("b"));
        library.remove_from_sidebar(row(&library, "b"));
        assert_eq!(library.settings.folders, [root.join("a")]);
        assert_eq!(library.showing, Showing::All, "its view leaves for All files");
        assert!(root.join("b/b.jpg").exists());

        // A folder in ~/Zyme is hidden, and gathered no more. (The index
        // has let go of `b` too, once it's been round.)
        indexed(&mut library);
        library.remove_from_sidebar(row(&library, "Default"));
        assert_eq!(library.settings.hidden, [home.join("Default")]);
        assert_eq!(tree(&library), ["a"]);
        assert_eq!(names(&library), ["a.png"], "nor in All files");
        assert!(home.join("Default/d.png").exists());

        // Show hidden folders brings it back.
        library.show_hidden();
        assert_eq!(tree(&library), ["Default", "a"]);
        assert_eq!(sorted(&library), ["a.png", "d.png"]);

        // Adding ~/Zyme or a folder in it lists nothing new.
        library.add_folder(home.clone());
        library.add_folder(home.join("Default"));
        assert_eq!(library.settings.folders, [root.join("a")]);
        let _ = fs::remove_dir_all(&root);
    }

    /// Sends a real folder to the trash, so it's run by hand with a trash of
    /// its own, on the scratch folders' disk:
    /// `XDG_DATA_HOME=<scratch> TMPDIR=<scratch> cargo test -p zyme-library -- --ignored`.
    #[test]
    #[ignore = "uses the platform's trash"]
    fn move_to_trash_stops_watching_and_trashes() {
        assert!(std::env::var_os("XDG_DATA_HOME").is_some(), "a scratch XDG_DATA_HOME, so the real trash is left alone");
        let (mut library, root) = library("trash");
        let home = root.join("Zyme");
        fs::create_dir_all(home.join("old")).expect("folder");
        library.refresh_sidebar();
        library.open_folder(home.join("old"));
        library.trash_folder(row(&library, "old"));
        assert!(library.error.is_empty(), "{}", library.error);
        assert!(!home.join("old").exists());
        assert_eq!(tree(&library), ["a", "b"]);
        assert_eq!(library.showing, Showing::All);

        library.trash_folder(row(&library, "a"));
        assert_eq!(library.settings.folders, [root.join("b")], "an added folder trashed leaves the list");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_pulled_picture_leads_back_to_its_server() {
        let (mut library, root) = library("lineage");
        let mut record = tags::FolderTags::load(&root.join("b")).expect("tags");
        record.fetched.insert("b.jpg".to_owned(), tags::Fetched { url: "https://box/b.jpg".to_owned(), name: "b.jpg".to_owned() });
        record.save(&root.join("b")).expect("record");
        indexed(&mut library);
        select(&mut library, "b.jpg");
        assert_eq!(library.steps.row_count(), 1, "where it was fetched from");
        select(&mut library, "a.png");
        assert_eq!(library.steps.row_count(), 0, "nothing recorded: it starts here");
        let _ = fs::remove_dir_all(&root);
    }

    /// Pulls into the open folder from a local HTTP folder, running the
    /// pull's events through the library as the UI thread would.
    fn pull_into(library: &mut Library, typed: &str) {
        let (pulls, mut events) = futures_channel::mpsc::unbounded();
        library.pulls = pulls;
        library.start_pull(typed);
        while library.pulling.is_some() {
            match events.try_recv() {
                Ok(event) => library.pull_event(event),
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    }

    #[test]
    fn pull_fills_the_open_folder_and_records_where_from() {
        let (mut library, root) = library("pull");
        library.server = pull::tests::serve(&["one.jpg", "two.jpg", "three.jpg", "a.png"]);
        library.start_pull("3");
        assert!(library.pulling.is_none(), "not on All files");
        assert!(!library.error.is_empty());

        let dir = root.join("a");
        library.open_folder(dir.clone());
        pull_into(&mut library, "900");
        assert_eq!(library.pull_count, 500, "brought into range");
        assert_eq!(names(&library), ["a.png", "one.jpg", "three.jpg", "two.jpg"], "a.png was here: only the new ones, shown as they land");
        assert_eq!(library.pull_status(), "Pulled 3 of 500: only 3 were new");
        let record = tags::FolderTags::load(&dir).expect("record");
        assert_eq!(record.fetched["two.jpg"], tags::Fetched { url: format!("{}two.jpg", library.server), name: "two.jpg".to_owned() });

        select(&mut library, "two.jpg");
        let note = library.steps.row_data(0).map(|step| step.note.to_string());
        assert_eq!(note, Some(format!("{}two.jpg", library.server)), "its lineage shows the server URL");

        pull_into(&mut library, "5");
        assert_eq!(library.pull_status(), "Nothing new on the server");
        library.open_all();
        assert_eq!(library.pull_status(), "", "the note stays with its folder");
        let _ = fs::remove_dir_all(&root);
    }
}
