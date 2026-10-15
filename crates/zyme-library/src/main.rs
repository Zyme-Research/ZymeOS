//! Library: the pictures in the folders you add, as a grid you can scale from
//! icons to large, organised by tags, with where each one came from
//! (`apps/library.md`).
//!
//! The files are the truth. The folder list is an app setting; tags live in a
//! hidden file in each folder; nothing is imported, copied or indexed, and a
//! folder is read when it's opened.
//!
//! The Pool (`core/pool.md`) is always in the sidebar, above the folders:
//! everything in it, your own, and each server's cache. The Pool is a label
//! on a folder: right-click a folder for "Use as Pool" and the label moves
//! there, so the next sync fills that folder's cache. The folder it left
//! joins the list as an ordinary folder, and a move made elsewhere
//! (`zyme-pool use`) is followed within a second. Its server cache stays in
//! its `.sources/`, frozen: the folder shows one "from <server>" entry per
//! cache beneath it, so nothing you had goes out of sight. Pictures from a
//! server, in the Pool or a frozen cache, are kept or rejected here. With nothing selected, the Pool's
//! options take the right-hand panel: how full it is, the last sync and
//! "sync now", its servers, its cap. A sync is the `zyme-pool sync` command,
//! so the library never links the HTTP client. `zyme-library --pool` opens on
//! the Pool, as its folder on the desktop does.
//!
//! The folder or Pool view on screen follows the disk: once a second, on the
//! timer that watches syncs, a stamp of its names, kinds and times
//! (`zyme_files::listing::Stamp`, the desktop's and `zyme-files`' too) is
//! compared, and the view is read again only when it changed. The Pool's
//! stamp covers its whole tree, server caches included, so a sync's
//! pictures arrive as they land. A frozen cache's view is watched as a
//! folder is. A tag view isn't watched.
//!
//! The state lives here, in [`Library`]; the window only shows it and reports
//! what was pressed. Every action goes through [`Ctx::act`], which then pushes
//! the new state to the window. Thumbnails and large views are made on worker
//! threads and arrive back on the UI thread.

mod folders;
mod lineage;
mod tags;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::time::Duration;

use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender};
use futures_core::Stream;
use slint::{Image, Model, ModelRc, SharedPixelBuffer, VecModel};
use zyme_pool::config::Config;
use zyme_pool::status::{self, LastSync};
use zyme_files::listing::Stamp;
use zyme_thumbs::{RgbaImage, Size, Thumbnailer};

use folders::{Item, Settings};

slint::include_modules!();

/// A finished large view: the picture, or `None` when it couldn't be read.
type View = (PathBuf, Option<RgbaImage>);

/// What the grid holds.
#[derive(Debug, Clone, PartialEq)]
enum Showing {
    /// One of `settings.folders`.
    Folder(usize),
    /// Every picture with this tag, from every folder.
    Tag(String),
    /// Part of the Pool.
    Pool(PoolView),
    /// A server's frozen cache in one of `settings.folders`: the cache the
    /// folder kept when the Pool's label left it.
    Cache { folder: usize, source: String },
}

/// The ways into the Pool, in the sidebar's order.
#[derive(Debug, Clone, PartialEq)]
enum PoolView {
    /// Everything in it.
    All,
    /// What you put there or kept: everything not in a server's cache.
    Kept,
    /// One server's cache, by its folder name.
    Source(String),
}

impl PoolView {
    fn label(&self) -> &str {
        match self {
            PoolView::All => "everything",
            PoolView::Kept => "kept",
            PoolView::Source(name) => name,
        }
    }

    fn holds(&self, root: &Path, path: &Path) -> bool {
        let source = zyme_pool::curate::source_of(root, path);
        match self {
            PoolView::All => true,
            PoolView::Kept => source.is_none(),
            PoolView::Source(name) => source.as_ref() == Some(name),
        }
    }
}

/// The view on screen as it was on disk when it was read, for the poll.
struct Watched {
    showing: Showing,
    dir: PathBuf,
    /// The whole tree (the Pool) or only the folder's own entries.
    deep: bool,
    stamp: Stamp,
}

impl Watched {
    fn new(showing: Showing, dir: PathBuf, deep: bool) -> Watched {
        let stamp = if deep { Stamp::tree(&dir) } else { Stamp::of(&dir, false) };
        Watched { showing, dir, deep, stamp }
    }
}

struct Library {
    settings: Settings,
    /// The Pool's folder, wherever its label is, or `None` if it can't be made.
    pool: Option<PathBuf>,
    /// The Pool's rows in the sidebar, with how many pictures each holds.
    pool_rows: Vec<(PoolView, usize)>,
    /// Each listed folder's frozen server caches, by server, with their
    /// counts; in the folder list's order.
    frozen: Vec<Vec<(String, usize)>>,
    /// The Pool's folder, servers and cap, from `~/.config/zyme/pool.json`.
    pool_config: Config,
    /// A "sync now" this library started, until it exits.
    sync_child: Option<Child>,
    /// Whether a sync was running at the last look, from here or not.
    syncing: bool,
    showing: Option<Showing>,
    /// What the folder or Pool view was read from; a tag view isn't watched.
    watched: Option<Watched>,
    items: Vec<Item>,
    /// By path, so it survives the grid changing under it.
    selection: HashSet<PathBuf>,
    /// Where a shift-click range starts.
    anchor: Option<usize>,
    tags: tags::Index,
    error: String,
    /// Thumbnails so far, with the size each was made at.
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
    /// The lineage panel's files, for patching in thumbnails as they arrive.
    step_paths: Vec<Option<PathBuf>>,
}

impl Library {
    fn new(
        settings: Settings,
        pool: Option<PathBuf>,
        thumbs: &UnboundedSender<zyme_thumbs::Done>,
        views: UnboundedSender<View>,
    ) -> Self {
        let mut library = Library {
            settings,
            pool,
            pool_rows: Vec::new(),
            frozen: Vec::new(),
            pool_config: Config::default(),
            sync_child: None,
            syncing: false,
            showing: None,
            watched: None,
            items: Vec::new(),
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
            step_paths: Vec::new(),
        };
        for dir in library.settings.folders.clone() {
            library.reload_tags(&dir);
        }
        library.refresh_pool();
        library.refresh_frozen();
        match Config::load() {
            Ok(config) => library.pool_config = config,
            Err(err) => library.error = format!("can't read the Pool's settings: {err}"),
        }
        library
    }

    /// Puts the Pool on `root`. It leaves the folder list, shown as the Pool
    /// instead; the folder it left (the one in the settings) joins the list,
    /// an ordinary folder now. Returns whether the settings changed.
    fn moved_pool(&mut self, root: PathBuf) -> bool {
        let left = self.settings.pool.replace(root.clone());
        self.pool = Some(root.clone());
        let listed = self.settings.folders.len();
        self.settings.folders.retain(|dir| !folders::same(dir, &root));
        let changed = listed != self.settings.folders.len() || left.as_ref() != Some(&root);
        if let Some(left) = left.filter(|left| !folders::same(left, &root)) {
            self.reload_tags(&left);
            self.settings.add(left);
        }
        self.refresh_pool();
        changed
    }

    /// "Use as Pool" on a folder: moves the Pool's label there and shows it.
    fn use_as_pool(&mut self, index: usize) {
        let Some(dir) = self.settings.folders.get(index).cloned() else { return };
        match zyme_pool::assign(&dir) {
            Ok(root) => {
                self.reload_pool_config();
                self.moved_pool(root);
                self.save_settings();
                self.open_pool_view(PoolView::All);
            }
            Err(err) => self.error = format!("can't move the Pool: {err}"),
        }
    }

    /// Follows the Pool's label when it moved elsewhere (`zyme-pool use`, or
    /// its folder went and it fell back to `~/Pool`). Returns whether it did.
    fn follow_pool(&mut self) -> bool {
        let Ok(root) = zyme_pool::ensure() else { return false };
        if self.pool.as_ref() == Some(&root) {
            return false;
        }
        self.reload_pool_config();
        if self.moved_pool(root) {
            self.save_settings();
        }
        match self.showing {
            Some(Showing::Tag(_)) => self.reshow(),
            _ => self.open_pool_view(PoolView::All),
        }
        true
    }

    fn reload_pool_config(&mut self) {
        match Config::load() {
            Ok(config) => self.pool_config = config,
            Err(err) => self.error = format!("can't read the Pool's settings: {err}"),
        }
    }

    /// Counts the Pool again, and reads the tags in every folder of it.
    fn refresh_pool(&mut self) {
        let Some(root) = self.pool.clone() else { return };
        let images = zyme_pool::images(&root).unwrap_or_default();
        let mut sources: BTreeMap<String, usize> = BTreeMap::new();
        let mut dirs = HashSet::new();
        for path in &images {
            if let Some(source) = zyme_pool::curate::source_of(&root, path) {
                *sources.entry(source).or_default() += 1;
            }
            if let Some(dir) = path.parent() {
                dirs.insert(dir.to_owned());
            }
        }
        let cached: usize = sources.values().sum();
        self.pool_rows = vec![(PoolView::All, images.len()), (PoolView::Kept, images.len() - cached)];
        self.pool_rows.extend(sources.into_iter().map(|(name, count)| (PoolView::Source(name), count)));
        for dir in dirs {
            self.reload_tags(&dir);
        }
    }

    fn open_pool(&mut self, row: usize) {
        if let Some((view, _)) = self.pool_rows.get(row).cloned() {
            self.open_pool_view(view);
        }
    }

    fn open_pool_view(&mut self, view: PoolView) {
        let Some(root) = self.pool.clone() else { return };
        // Before the read, so a change made during it shows at the next poll.
        let watched = Watched::new(Showing::Pool(view.clone()), root.clone(), true);
        self.refresh_pool();
        let mut items: Vec<Item> = zyme_pool::images(&root)
            .unwrap_or_default()
            .into_iter()
            .filter(|path| view.holds(&root, path))
            .filter_map(folders::item)
            .collect();
        folders::sort(&mut items);
        self.show(Showing::Pool(view), items);
        self.watched = Some(watched);
    }

    /// Starts `zyme-pool sync`: the one beside this program, else the one on
    /// the path. Its progress is read from the Pool, by [`Library::poll_sync`].
    fn sync_now(&mut self) {
        let Some(root) = self.pool.as_deref() else { return };
        if self.syncing || status::running(root) {
            return;
        }
        let name = format!("zyme-pool{}", std::env::consts::EXE_SUFFIX);
        let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(&name)));
        let program = beside.filter(|path| path.is_file()).unwrap_or_else(|| PathBuf::from(name));
        match Command::new(&program).arg("sync").stdin(Stdio::null()).stdout(Stdio::null()).spawn() {
            Ok(child) => {
                self.sync_child = Some(child);
                self.syncing = true;
            }
            Err(err) => self.error = format!("can't start {}: {err}", program.display()),
        }
    }

    /// Looks at whether a sync is running, ours or the one at login. While
    /// it runs the counts follow it; when it ends the grid shows what came.
    /// Returns whether anything changed.
    fn poll_sync(&mut self) -> bool {
        let Some(root) = self.pool.clone() else { return false };
        let ours = self.sync_child.as_mut().is_some_and(|child| matches!(child.try_wait(), Ok(None)));
        if !ours {
            self.sync_child = None;
        }
        let was = self.syncing;
        self.syncing = ours || status::running(&root);
        if self.syncing {
            self.refresh_pool();
        } else if was {
            self.reshow();
        }
        self.syncing || was
    }

    /// Turns a server on or off. Its pictures stay until they're let go.
    fn toggle_source(&mut self, index: usize) {
        if let Some(source) = self.pool_config.sources.get_mut(index) {
            source.enabled = !source.enabled;
            self.save_pool_config();
        }
    }

    fn set_cap(&mut self, gb: u64) {
        self.pool_config.cap_mb = gb.max(1) * 1024;
        self.save_pool_config();
    }

    fn set_batch(&mut self, batch: usize) {
        self.pool_config.batch = batch.max(1);
        self.save_pool_config();
    }

    fn save_pool_config(&mut self) {
        // The label may have moved elsewhere since this was read: it stays put.
        if let Ok(disk) = Config::load() {
            self.pool_config.root = disk.root;
        }
        if let Err(err) = self.pool_config.save() {
            self.error = format!("can't save the Pool's settings: {err}");
        }
    }

    /// Keeps or rejects the selected pictures that came from a server, from
    /// the Pool's cache or a frozen one. Kept, a picture moves to the top of
    /// the folder whose cache it's in, with its provenance and tags; rejected,
    /// it's deleted and never fetched again (a frozen cache remembers that
    /// too, for when the Pool's label comes back).
    fn curate(&mut self, keep: bool) {
        let chosen: Vec<(PathBuf, PathBuf)> = self
            .selected()
            .filter_map(|item| Some((folders::cache_root(&item.path)?.to_owned(), item.path.clone())))
            .collect();
        for (root, path) in chosen {
            let done = if keep {
                zyme_pool::curate::keep(&root, &path).map(Some)
            } else {
                zyme_pool::curate::reject(&root, &path).map(|()| None)
            };
            match done {
                Ok(to) => {
                    self.retag(&path, to.as_deref());
                    self.selection.remove(&path);
                    self.selection.extend(to);
                }
                Err(err) => self.error = format!("can't {} {}: {err}", if keep { "keep" } else { "reject" }, path.display()),
            }
        }
        self.reshow();
    }

    /// Moves a picture's tags to where it went, or drops them if it's gone.
    fn retag(&mut self, from: &Path, to: Option<&Path>) {
        let (Some(dir), Some(name)) = (from.parent(), from.file_name().and_then(|name| name.to_str())) else { return };
        let tags: Vec<String> = self.tags.folders.get(dir).map(|tags| tags.of(name).to_vec()).unwrap_or_default();
        if tags.is_empty() {
            return;
        }
        if let Some(folder) = self.tags.folders.get_mut(dir) {
            for tag in &tags {
                folder.remove(name, tag);
            }
            if let Err(err) = folder.save(dir) {
                self.error = format!("can't save the tags in {}: {err}", dir.display());
            }
        }
        let Some((to_dir, to_name)) = to.and_then(|to| Some((to.parent()?.to_owned(), to.file_name()?.to_str()?.to_owned())))
        else {
            return;
        };
        self.reload_tags(&to_dir);
        if let Some(folder) = self.tags.folders.get_mut(&to_dir) {
            for tag in &tags {
                folder.add(&to_name, tag);
            }
            if let Err(err) = folder.save(&to_dir) {
                self.error = format!("can't save the tags in {}: {err}", to_dir.display());
            }
        }
    }

    fn reload_tags(&mut self, dir: &Path) {
        if let Err(err) = self.tags.reload(dir) {
            self.error = format!("can't read the tags in {}: {err}", dir.display());
        }
    }

    fn open_folder(&mut self, index: usize) {
        let Some(dir) = self.settings.folders.get(index).cloned() else { return };
        let watched = Watched::new(Showing::Folder(index), dir.clone(), false);
        self.reload_tags(&dir);
        let items = folders::scan(&dir).unwrap_or_else(|err| {
            self.error = format!("can't read {}: {err}", dir.display());
            Vec::new()
        });
        self.show(Showing::Folder(index), items);
        self.watched = Some(watched);
    }

    /// Counts each listed folder's frozen server caches again, and reads
    /// their tags. The Pool's own folder is never listed, so its cache is
    /// its server views instead.
    fn refresh_frozen(&mut self) {
        let pool = self.pool.as_deref();
        self.frozen = self
            .settings
            .folders
            .iter()
            .map(|dir| if pool.is_some_and(|root| folders::same(dir, root)) { Vec::new() } else { folders::caches(dir) })
            .collect();
        let dirs: Vec<PathBuf> = self
            .settings
            .folders
            .iter()
            .zip(&self.frozen)
            .flat_map(|(dir, caches)| caches.iter().map(|(source, _)| folders::cache_dir(dir, source)))
            .collect();
        for dir in dirs {
            self.reload_tags(&dir);
        }
    }

    fn open_cache_row(&mut self, folder: usize, row: usize) {
        if let Some((source, _)) = self.frozen.get(folder).and_then(|caches| caches.get(row)).cloned() {
            self.open_cache(folder, source);
        }
    }

    /// Shows a frozen cache: the pictures one server left in a folder the
    /// Pool's label has moved away from. Once all of it is kept or gone,
    /// it's an empty view, and its entry goes from the sidebar.
    fn open_cache(&mut self, folder: usize, source: String) {
        let Some(dir) = self.settings.folders.get(folder).map(|dir| folders::cache_dir(dir, &source)) else { return };
        let showing = Showing::Cache { folder, source };
        let watched = Watched::new(showing.clone(), dir.clone(), false);
        self.reload_tags(&dir);
        let items = folders::scan(&dir).unwrap_or_else(|err| {
            if err.kind() != std::io::ErrorKind::NotFound {
                self.error = format!("can't read {}: {err}", dir.display());
            }
            Vec::new()
        });
        self.show(showing, items);
        self.watched = Some(watched);
    }

    /// The poll: shows the folder or Pool view again if anything in it
    /// changed on disk, and drops the thumbnails of pictures whose time
    /// changed so they're made again. The selection keeps what's still
    /// there, and tags are read again with it. True when it did.
    fn follow_disk(&mut self) -> bool {
        let Some(watched) = self.watched.as_ref().filter(|watched| self.showing.as_ref() == Some(&watched.showing)) else {
            return false;
        };
        let now = Watched::new(watched.showing.clone(), watched.dir.clone(), watched.deep);
        if now.stamp == watched.stamp {
            return false;
        }
        let changed: Vec<PathBuf> = watched.stamp.changed(&now.stamp).map(|path| watched.dir.join(path)).collect();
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
        if self.showing.as_ref() != Some(&showing) {
            self.viewing = None;
            self.anchor = None;
        }
        self.showing = Some(showing);
        self.items = items;
        self.refresh_frozen();
        let shown: HashSet<&PathBuf> = self.items.iter().map(|item| &item.path).collect();
        self.selection.retain(|path| shown.contains(path));
        // Thumbnails for pictures no longer shown won't be wanted again soon.
        self.thumbs.retain(|path, _| shown.contains(path));
        self.unthumbable.retain(|path| shown.contains(path));
        let cells: Vec<Cell> = self
            .items
            .iter()
            .map(|item| cell(item, self.thumbs.get(&item.path).map(|(_, image)| image.clone()), self.selection.contains(&item.path)))
            .collect();
        self.cells.set_vec(cells);
        self.refresh_lineage();
        self.request_thumbnails();
    }

    /// Shows what's showing again, after tags changed under it.
    fn reshow(&mut self) {
        match self.showing.clone() {
            Some(Showing::Tag(tag)) => self.open_tag(tag),
            Some(Showing::Folder(index)) => self.open_folder(index),
            Some(Showing::Pool(view)) => self.open_pool_view(view),
            Some(Showing::Cache { folder, source }) => self.open_cache(folder, source),
            None => {}
        }
    }

    fn add_folder(&mut self, dir: PathBuf) {
        let index = self.settings.add(dir);
        self.save_settings();
        self.open_folder(index);
    }

    /// Takes the open folder off the list. Its files, tags included, aren't
    /// touched.
    fn remove_folder(&mut self) {
        let Some(Showing::Folder(index)) = self.showing else { return };
        let dir = self.settings.folders.remove(index);
        let sources = dir.join(zyme_pool::SOURCES);
        self.tags.folders.retain(|tagged, _| *tagged != dir && !tagged.starts_with(&sources));
        self.save_settings();
        if self.settings.folders.is_empty() {
            self.frozen.clear();
            self.showing = None;
            self.items.clear();
            self.selection.clear();
            self.cells.set_vec(Vec::new());
            self.refresh_lineage();
        } else {
            self.open_folder(index.min(self.settings.folders.len() - 1));
        }
    }

    fn save_settings(&mut self) {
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
        for (index, item) in self.items.iter().enumerate() {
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
            }
        }
        if matches!(self.showing, Some(Showing::Tag(_))) {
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

    /// Asks for the grid's thumbnails that are missing or too small, in
    /// order. A smaller one keeps showing until the larger arrives.
    fn request_thumbnails(&mut self) {
        let want = self.wanted();
        let paths = self
            .items
            .iter()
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
        if let Some(index) = self.items.iter().position(|item| item.path == done.path)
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
        // A server's URL leads into the Pool first, then into any listed
        // folder: a frozen cache, or what was kept there while it was the Pool.
        let roots: Vec<&Path> = self.pool.iter().chain(&self.settings.folders).map(PathBuf::as_path).collect();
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
        let current_folder = match self.showing {
            Some(Showing::Folder(index)) => Some(index),
            _ => None,
        };
        let current_tag = match &self.showing {
            Some(Showing::Tag(tag)) => Some(tag.as_str()),
            _ => None,
        };
        let folders: Vec<Folder> = self
            .settings
            .folders
            .iter()
            .enumerate()
            .map(|(index, dir)| Folder {
                name: folders::label(dir).into(),
                current: current_folder == Some(index),
                missing: !dir.is_dir(),
                caches: ModelRc::from(Rc::new(VecModel::from(self.cache_rows(index)))),
            })
            .collect();
        app.set_folders(ModelRc::from(Rc::new(VecModel::from(folders))));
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
        let current_pool = match &self.showing {
            Some(Showing::Pool(view)) => Some(view),
            _ => None,
        };
        let pool_rows: Vec<TagRow> = self
            .pool_rows
            .iter()
            .map(|(view, count)| TagRow {
                name: view.label().into(),
                count: count.to_string().into(),
                current: current_pool == Some(view),
            })
            .collect();
        app.set_pool_rows(ModelRc::from(Rc::new(VecModel::from(pool_rows))));
        app.set_pool_name(self.pool.as_deref().map(folders::label).unwrap_or_default().into());

        let (title, subtitle) = match &self.showing {
            Some(Showing::Folder(index)) => {
                let dir = &self.settings.folders[*index];
                (folders::label(dir), dir.display().to_string())
            }
            Some(Showing::Tag(tag)) => (tag.clone(), "tag · every folder".to_owned()),
            Some(Showing::Pool(view)) => (
                format!("Pool · {}", view.label()),
                self.pool.as_deref().map(|root| root.display().to_string()).unwrap_or_default(),
            ),
            Some(Showing::Cache { folder, source }) => {
                let dir = &self.settings.folders[*folder];
                (format!("{} · from {source}", folders::label(dir)), folders::cache_dir(dir, source).display().to_string())
            }
            None => (String::new(), String::new()),
        };
        app.set_title_text(title.into());
        app.set_subtitle(subtitle.into());
        app.set_showing(self.showing.is_some());
        app.set_can_remove(current_folder.is_some());
        app.set_count(match self.items.len() {
            1 => "1 picture".into(),
            n => format!("{n} pictures").into(),
        });
        app.set_size(self.settings.size as f32);
        app.set_error(self.error.as_str().into());

        let count = self.selection.len();
        app.set_selected_count(count as i32);
        let only = (count == 1).then(|| self.selected().next()).flatten();
        app.set_selected_name(only.map(|item| item.name.as_str()).unwrap_or_default().into());
        app.set_selected_kind(only.map(|item| item.kind.to_uppercase()).unwrap_or_default().into());
        let thumb = only.and_then(|item| self.thumbs.get(&item.path)).map(|(_, image)| image.clone());
        app.set_selected_has_thumb(thumb.is_some());
        app.set_selected_thumb(thumb.unwrap_or_default());
        app.set_selected_tags(ModelRc::from(Rc::new(VecModel::from(self.selection_tags()))));
        let from_servers = self.selected().filter(|item| folders::cache_root(&item.path).is_some()).count();
        app.set_from_servers(from_servers as i32);
        self.present_pool(app);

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

impl Library {
    /// A folder's frozen caches as sidebar rows, "from <server>".
    fn cache_rows(&self, folder: usize) -> Vec<TagRow> {
        let current = match &self.showing {
            Some(Showing::Cache { folder: open, source }) if *open == folder => Some(source.as_str()),
            _ => None,
        };
        self.frozen
            .get(folder)
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .map(|(source, count)| TagRow {
                name: format!("from {source}").into(),
                count: count.to_string().into(),
                current: current == Some(source.as_str()),
            })
            .collect()
    }

    /// The Pool's options, shown when the Pool is open and nothing is selected.
    fn present_pool(&self, app: &App) {
        let Some(root) = self.pool.as_deref() else { return };
        app.set_pool_options(matches!(self.showing, Some(Showing::Pool(_))));
        let config = &self.pool_config;
        let bytes = status::cache_bytes(root);
        let cap = config.cap_mb.saturating_mul(1 << 20);
        app.set_pool_full(format!("{} of {}", megabytes(bytes), megabytes(cap)).into());
        app.set_pool_fill((bytes as f64 / cap.max(1) as f64).min(1.0) as f32);
        let (last, problems) = match (self.syncing, LastSync::load(root)) {
            (true, _) => ("syncing…".to_owned(), String::new()),
            (false, Some(last)) => (
                format!("synced {} · {} new", ago(status::now().saturating_sub(last.finished)), last.fetched),
                last.problems.join("\n"),
            ),
            (false, None) => ("never synced".to_owned(), String::new()),
        };
        app.set_pool_last(last.into());
        app.set_pool_problems(problems.into());
        app.set_pool_syncing(self.syncing);
        app.set_pool_can_sync(!self.syncing && config.sources.iter().any(|source| source.enabled));
        let sources: Vec<PoolSource> = config
            .sources
            .iter()
            .map(|source| PoolSource {
                name: source.name.as_str().into(),
                url: source.url.as_str().into(),
                enabled: source.enabled,
            })
            .collect();
        app.set_pool_sources(ModelRc::from(Rc::new(VecModel::from(sources))));
        app.set_pool_cap(config.cap_mb.div_ceil(1024) as f32);
        app.set_pool_batch(config.batch as f32);
    }
}

/// A size on disk, in MB under a gigabyte and GB from there.
fn megabytes(bytes: u64) -> String {
    match bytes >> 20 {
        mb if mb < 1024 => format!("{mb} MB"),
        mb => format!("{:.1} GB", mb as f64 / 1024.0),
    }
}

/// How long ago, roughly: "just now", "12 min ago", "3 h ago", "2 days ago".
fn ago(seconds: u64) -> String {
    match seconds / 60 {
        0 => "just now".to_owned(),
        min @ 1..60 => format!("{min} min ago"),
        min if min < 48 * 60 => format!("{} h ago", min / 60),
        min => format!("{} days ago", min / (24 * 60)),
    }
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
    let mut library = Library::new(Settings::load(), None, &thumbs, views);
    if let Ok(root) = zyme_pool::ensure()
        && library.moved_pool(root)
    {
        library.save_settings();
    }
    library.scale = app.window().scale_factor();
    app.set_cells(ModelRc::from(Rc::clone(&library.cells)));
    app.set_steps(ModelRc::from(Rc::clone(&library.steps)));
    if library.settings.folders.is_empty() || std::env::args().any(|arg| arg == "--pool") {
        library.open_pool_view(PoolView::All);
    } else {
        library.open_folder(0);
    }
    library.present(&app);

    let ctx = Ctx { app: app.as_weak(), library: Rc::new(RefCell::new(library)) };
    ctx.receive(thumb_results, Library::thumbnail_done)?;
    ctx.receive(view_results, Library::view_done)?;
    wire(&app, &ctx);

    // Watches for a sync, ours or the one at login, for the Pool's label
    // moving, and for the view on screen changing on disk, once a second.
    let sync_timer = slint::Timer::default();
    let c = ctx.clone();
    sync_timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(app) = c.app.upgrade() else { return };
        let mut library = c.library.borrow_mut();
        let moved = library.follow_pool();
        let synced = library.poll_sync();
        if library.follow_disk() || synced || moved {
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
    app.on_remove_folder(move || c.act(Library::remove_folder));
    let c = ctx.clone();
    app.on_open_folder(move |index| c.act(|library| library.open_folder(index as usize)));
    let c = ctx.clone();
    app.on_open_pool(move |row| c.act(|library| library.open_pool(row as usize)));
    let c = ctx.clone();
    app.on_open_cache(move |folder, row| c.act(|library| library.open_cache_row(folder as usize, row as usize)));
    let c = ctx.clone();
    app.on_use_as_pool(move |index| c.act(|library| library.use_as_pool(index as usize)));
    let c = ctx.clone();
    app.on_keep_selected(move || c.act(|library| library.curate(true)));
    let c = ctx.clone();
    app.on_reject_selected(move || c.act(|library| library.curate(false)));
    let c = ctx.clone();
    app.on_sync_now(move || c.act(Library::sync_now));
    let c = ctx.clone();
    app.on_toggle_source(move |index| c.act(|library| library.toggle_source(index as usize)));
    let c = ctx.clone();
    app.on_cap_changed(move |gb| c.act(|library| library.set_cap(gb.round() as u64)));
    let c = ctx.clone();
    app.on_batch_changed(move |batch| c.act(|library| library.set_batch(batch.round() as usize)));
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use zyme_pool::provenance::{Origin, Provenance};

    /// A library over a scratch Pool with `a.jpg` and `b.jpg` cached from one
    /// server and `mine.png` of your own.
    fn library(name: &str) -> (Library, PathBuf) {
        let root = std::env::temp_dir().join(format!("zyme-library-pool-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let cache = root.join(zyme_pool::SOURCES).join("box");
        fs::create_dir_all(&cache).expect("cache");
        fs::write(root.join("mine.png"), "x").expect("yours");
        let mut record = Provenance::new("https://box/");
        for file in ["a.jpg", "b.jpg"] {
            fs::write(cache.join(file), "x").expect("cached");
            record.images.insert(
                file.to_owned(),
                Origin { url: format!("https://box/{file}"), source: None, fetched: 1, gone: false },
            );
        }
        record.save(&cache).expect("record");

        let (thumbs, _) = futures_channel::mpsc::unbounded();
        let (views, _) = futures_channel::mpsc::unbounded();
        (Library::new(Settings::default(), Some(root.clone()), &thumbs, views), root)
    }

    fn counts(library: &Library) -> Vec<(String, usize)> {
        library.pool_rows.iter().map(|(view, count)| (view.label().to_owned(), *count)).collect()
    }

    fn select(library: &mut Library, name: &str) {
        let index = library.items.iter().position(|item| item.name == name).expect("shown");
        library.press(index, false, false);
    }

    #[test]
    fn the_pool_is_counted_by_where_pictures_came_from() {
        let (mut library, _) = library("rows");
        assert_eq!(counts(&library), [("everything".to_owned(), 3), ("kept".to_owned(), 1), ("box".to_owned(), 2)]);
        library.open_pool_view(PoolView::Source("box".to_owned()));
        let names: Vec<&str> = library.items.iter().map(|item| item.name.as_str()).collect();
        assert_eq!(names, ["a.jpg", "b.jpg"]);
    }

    #[test]
    fn keeping_moves_a_picture_and_its_tags_to_kept() {
        let (mut library, root) = library("keep");
        library.open_pool_view(PoolView::All);
        select(&mut library, "a.jpg");
        library.add_tag("torn paper");
        library.curate(true);
        assert!(root.join("a.jpg").is_file());
        assert_eq!(counts(&library)[1], ("kept".to_owned(), 2));
        assert!(library.selection.contains(&root.join("a.jpg")), "the kept picture stays selected");
        assert_eq!(library.tags.tagged("torn paper"), [root.join("a.jpg")]);
    }

    #[test]
    fn the_pool_panel_speaks_plainly() {
        assert_eq!(ago(30), "just now");
        assert_eq!(ago(12 * 60), "12 min ago");
        assert_eq!(ago(3 * 3600), "3 h ago");
        assert_eq!(ago(3 * 86400), "3 days ago");
        assert_eq!(megabytes(66 << 20), "66 MB");
        assert_eq!(megabytes(2048 << 20), "2.0 GB");
    }

    #[test]
    fn a_sync_elsewhere_is_followed_and_its_pictures_shown() {
        let (mut library, root) = library("poll");
        library.open_pool_view(PoolView::All);
        assert!(!library.poll_sync(), "nothing running, nothing to do");
        let lock = zyme_pool::status::lock(&root).expect("lock");
        assert!(library.poll_sync() && library.syncing);
        fs::write(root.join(zyme_pool::SOURCES).join("box/c.jpg"), "x").expect("arrives");
        drop(lock);
        assert!(library.poll_sync() && !library.syncing);
        assert_eq!(library.items.len(), 4, "the grid shows what came");
    }

    #[test]
    fn the_pool_moves_to_a_folder_and_the_one_it_left_is_listed() {
        let (mut library, home) = library("move");
        library.settings.pool = Some(home.clone());
        let scratch = home.with_file_name(format!("{}-folders", home.file_name().and_then(|n| n.to_str()).unwrap_or("x")));
        let _ = fs::remove_dir_all(&scratch);
        let curated = scratch.join("curated");
        let other = scratch.join("other");
        fs::create_dir_all(&curated).expect("curated");
        fs::create_dir_all(&other).expect("other");
        fs::write(curated.join("c.png"), "x").expect("curated picture");
        library.settings.folders = vec![curated.join("../curated"), other.clone()];

        assert!(library.moved_pool(curated.clone()));
        assert_eq!(library.pool.as_ref(), Some(&curated));
        assert_eq!(library.settings.folders, [other, home.clone()], "the Pool's folder leaves the list, the old one joins");
        assert_eq!(counts(&library), [("everything".to_owned(), 1), ("kept".to_owned(), 1)]);
        assert!(home.join(zyme_pool::SOURCES).join("box/a.jpg").is_file(), "the old cache is left as it was");

        library.open_pool_view(PoolView::All);
        assert_eq!(library.items.iter().map(|item| item.name.as_str()).collect::<Vec<_>>(), ["c.png"]);
        assert!(!library.moved_pool(curated), "moving onto itself changes nothing");
    }

    #[test]
    fn the_pool_view_follows_the_disk_and_keeps_tags_and_selection() {
        let (mut library, root) = library("follow-pool");
        library.open_pool_view(PoolView::All);
        assert!(!library.follow_disk(), "nothing changed");
        select(&mut library, "mine.png");
        library.add_tag("torn paper");
        library.follow_disk();

        fs::write(root.join(zyme_pool::SOURCES).join("box/c.jpg"), "x").expect("a sync brings one");
        fs::write(root.join("new.png"), "x").expect("one saved");
        fs::remove_file(root.join(zyme_pool::SOURCES).join("box/a.jpg")).expect("one goes");
        assert!(library.follow_disk());
        let names: Vec<&str> = library.items.iter().map(|item| item.name.as_str()).collect();
        assert_eq!(names, ["b.jpg", "c.jpg", "mine.png", "new.png"]);
        assert!(library.selection.contains(&root.join("mine.png")), "the selection stays");
        assert_eq!(library.tags.tagged("torn paper"), [root.join("mine.png")], "tags stay attached");
        assert!(!library.follow_disk(), "read once");
    }

    #[test]
    fn a_folder_view_follows_the_disk_and_a_tag_view_is_left_alone() {
        let (mut library, root) = library("follow-folder");
        let dir = root.with_file_name(format!("{}-folder", root.file_name().and_then(|n| n.to_str()).unwrap_or("x")));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("folder");
        fs::write(dir.join("a.png"), "x").expect("picture");
        // Not add_folder: that saves the folder list, and tests leave the real one be.
        library.settings.folders.push(dir.clone());
        library.open_folder(0);
        assert_eq!(library.items.len(), 1);
        fs::write(dir.join("b.png"), "x").expect("saved from Promise");
        fs::write(dir.join("notes.txt"), "x").expect("not a picture");
        assert!(library.follow_disk());
        assert_eq!(library.items.iter().map(|item| item.name.as_str()).collect::<Vec<_>>(), ["a.png", "b.png"]);

        library.open_tag("anything".to_owned());
        fs::remove_file(dir.join("a.png")).expect("delete");
        assert!(!library.follow_disk(), "a tag view isn't watched");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The Pool moves from the scratch Pool to a scratch folder beside it,
    /// so the old Pool is listed (index 0) with its cache frozen.
    fn moved_away(name: &str) -> (Library, PathBuf, PathBuf) {
        let (mut library, old) = library(name);
        library.settings.pool = Some(old.clone());
        let new = old.with_file_name(format!("{}-new", old.file_name().and_then(|n| n.to_str()).unwrap_or("x")));
        let _ = fs::remove_dir_all(&new);
        fs::create_dir_all(&new).expect("new pool");
        library.moved_pool(new.clone());
        library.refresh_frozen();
        (library, old, new)
    }

    fn names(library: &Library) -> Vec<&str> {
        library.items.iter().map(|item| item.name.as_str()).collect()
    }

    #[test]
    fn a_folder_the_pool_left_shows_its_frozen_cache_and_keeps_from_it() {
        let (mut library, old, _) = moved_away("frozen");
        assert_eq!(library.settings.folders, std::slice::from_ref(&old));
        assert_eq!(library.frozen, [vec![("box".to_owned(), 2)]]);
        assert_eq!(library.cache_rows(0)[0].name, "from box");

        library.open_folder(0);
        assert_eq!(names(&library), ["mine.png"], "the folder's own entry is its top level only");

        library.open_cache_row(0, 0);
        assert_eq!(names(&library), ["a.jpg", "b.jpg"]);
        assert!(library.cache_rows(0)[0].current);
        select(&mut library, "a.jpg");
        assert_eq!(library.steps.row_count(), 1, "a cached picture shows where it was fetched from");
        library.add_tag("torn paper");
        library.curate(true);
        assert!(old.join("a.jpg").is_file(), "kept into the folder's top level");
        assert_eq!(names(&library), ["b.jpg"]);
        assert_eq!(library.frozen, [vec![("box".to_owned(), 1)]]);
        assert_eq!(library.tags.tagged("torn paper"), [old.join("a.jpg")], "its tags go with it");
        assert_eq!(
            zyme_pool::curate::origin_of(&old, &old.join("a.jpg")).map(|origin| origin.url),
            Some("https://box/a.jpg".to_owned()),
            "and its provenance"
        );
        library.open_folder(0);
        assert_eq!(names(&library), ["a.jpg", "mine.png"]);
        select(&mut library, "a.jpg");
        assert_eq!(library.steps.row_count(), 1, "a kept picture still knows its server");
    }

    #[test]
    fn a_frozen_cache_follows_the_disk_and_rejects() {
        let (mut library, old, _) = moved_away("frozen-disk");
        library.open_cache(0, "box".to_owned());
        assert!(!library.follow_disk(), "nothing changed");
        fs::write(old.join(zyme_pool::SOURCES).join("box/c.jpg"), "x").expect("dropped in");
        assert!(library.follow_disk());
        assert_eq!(names(&library), ["a.jpg", "b.jpg", "c.jpg"]);

        select(&mut library, "b.jpg");
        library.curate(false);
        assert!(!old.join(zyme_pool::SOURCES).join("box/b.jpg").exists());
        assert_eq!(names(&library), ["a.jpg", "c.jpg"]);
    }

    #[test]
    fn the_frozen_cache_is_the_pool_again_when_the_label_comes_back() {
        let (mut library, old, new) = moved_away("frozen-back");
        library.open_cache(0, "box".to_owned());
        library.moved_pool(old.clone());
        library.open_pool_view(PoolView::All);
        assert_eq!(library.settings.folders, [new]);
        assert_eq!(library.frozen, [Vec::new()], "the new folder never had a cache");
        assert_eq!(counts(&library)[2], ("box".to_owned(), 2), "the cache is a server view again");
    }

    #[test]
    fn rejecting_deletes_and_leaves_your_own_alone() {
        let (mut library, root) = library("reject");
        library.open_pool_view(PoolView::All);
        library.select_all();
        library.curate(false);
        assert!(!root.join(zyme_pool::SOURCES).join("box/b.jpg").exists());
        assert!(root.join("mine.png").is_file(), "only pictures from a server are rejected");
        assert_eq!(counts(&library), [("everything".to_owned(), 1), ("kept".to_owned(), 1)]);
    }
}
