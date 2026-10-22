//! Library: the pictures in the folders you add, as a grid you can scale from
//! icons to large, organised by tags, with where each one came from
//! (`apps/library.md`).
//!
//! The files are the truth. The folder list is an app setting; tags live in a
//! hidden file in each folder; nothing is imported, copied or indexed, and a
//! folder is read when it's opened.
//!
//! The sidebar reads All files, then FOLDERS (the ones you've added), then
//! TAGS. All files is every picture across the sidebar's folders, gathered
//! as a tag's are, and it's where the library opens (the desktop's launcher
//! opens it there). The Pool is retired (`decisions-log.md`, 22 October
//! 2026): the library has no folder of its own yet, and fetches nothing.
//!
//! The view on screen follows the disk: once a second a stamp of each of its
//! folders' names, kinds and times (`zyme_files::listing::Stamp`, the
//! desktop's and `zyme-files`' too) is compared, and the view is read again
//! only when one changed. A folder view watches its folder and All files
//! watches every folder; a tag view isn't watched.
//!
//! The state lives here, in [`Library`]; the window only shows it and reports
//! what was pressed. Every action goes through [`Ctx::act`], which then pushes
//! the new state to the window. Thumbnails and large views are made on worker
//! threads and arrive back on the UI thread.

mod folders;
mod lineage;
mod provenance;
mod tags;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::time::Duration;

use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender};
use futures_core::Stream;
use slint::{Image, Model, ModelRc, SharedPixelBuffer, VecModel};
use zyme_files::listing::Stamp;
use zyme_thumbs::{RgbaImage, Size, Thumbnailer};

use folders::{Item, Settings};

slint::include_modules!();

/// A finished large view: the picture, or `None` when it couldn't be read.
type View = (PathBuf, Option<RgbaImage>);

/// What the grid holds.
#[derive(Debug, Clone, PartialEq)]
enum Showing {
    /// Every picture across `settings.folders`.
    All,
    /// One of `settings.folders`.
    Folder(usize),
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

struct Library {
    settings: Settings,
    showing: Showing,
    /// What the folder or All files view was read from; a tag view isn't
    /// watched.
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
    fn new(settings: Settings, thumbs: &UnboundedSender<zyme_thumbs::Done>, views: UnboundedSender<View>) -> Self {
        let mut library = Library {
            settings,
            showing: Showing::All,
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
        library
    }

    fn reload_tags(&mut self, dir: &Path) {
        if let Err(err) = self.tags.reload(dir) {
            self.error = format!("can't read the tags in {}: {err}", dir.display());
        }
    }

    fn open_folder(&mut self, index: usize) {
        let Some(dir) = self.settings.folders.get(index).cloned() else { return };
        let watched = Watched::new(Showing::Folder(index), std::slice::from_ref(&dir));
        self.reload_tags(&dir);
        let items = folders::scan(&dir).unwrap_or_else(|err| {
            self.error = format!("can't read {}: {err}", dir.display());
            Vec::new()
        });
        self.show(Showing::Folder(index), items);
        self.watched = Some(watched);
    }

    /// Gathers every picture across the sidebar's folders, as a tag's are.
    /// A folder that's gone (unmounted, moved) adds nothing.
    fn open_all(&mut self) {
        let dirs = self.settings.folders.clone();
        // Before the read, so a change made during it shows at the next poll.
        let watched = Watched::new(Showing::All, &dirs);
        let mut items = Vec::new();
        for dir in &dirs {
            self.reload_tags(dir);
            match folders::scan(dir) {
                Ok(found) => items.extend(found),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => self.error = format!("can't read {}: {err}", dir.display()),
            }
        }
        folders::sort(&mut items);
        self.show(Showing::All, items);
        self.watched = Some(watched);
    }

    /// The poll: shows the folder or All files view again if anything in it
    /// changed on disk, and drops the thumbnails of pictures whose time
    /// changed so they're made again. The selection keeps what's still
    /// there, and tags are read again with it. True when it did.
    fn follow_disk(&mut self) -> bool {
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
        }
        self.showing = showing;
        self.items = items;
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
            Showing::All => self.open_all(),
            Showing::Folder(index) => self.open_folder(index),
            Showing::Tag(tag) => self.open_tag(tag),
        }
    }

    fn add_folder(&mut self, dir: PathBuf) {
        let index = self.settings.add(dir);
        self.save_settings();
        self.open_folder(index);
    }

    /// Takes the open folder off the list. Its files, tags included, aren't
    /// touched. The next folder opens, or All files once there's none.
    fn remove_folder(&mut self) {
        let Showing::Folder(index) = self.showing else { return };
        let dir = self.settings.folders.remove(index);
        self.tags.folders.retain(|tagged, _| *tagged != dir);
        self.save_settings();
        match self.settings.folders.len() {
            0 => self.open_all(),
            listed => self.open_folder(index.min(listed - 1)),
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
        // A server's URL leads into the listed folders, by their provenance.
        let roots: Vec<&Path> = self.settings.folders.iter().map(PathBuf::as_path).collect();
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
            Showing::Folder(index) => Some(index),
            _ => None,
        };
        let current_tag = match &self.showing {
            Showing::Tag(tag) => Some(tag.as_str()),
            _ => None,
        };
        app.set_all_current(self.showing == Showing::All);
        let folders: Vec<Folder> = self
            .settings
            .folders
            .iter()
            .enumerate()
            .map(|(index, dir)| Folder {
                name: folders::label(dir).into(),
                current: current_folder == Some(index),
                missing: !dir.is_dir(),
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
        let (title, subtitle) = match &self.showing {
            Showing::All => ("All files".to_owned(), "every folder".to_owned()),
            Showing::Folder(index) => {
                let dir = &self.settings.folders[*index];
                (folders::label(dir), dir.display().to_string())
            }
            Showing::Tag(tag) => (tag.clone(), "tag · every folder".to_owned()),
        };
        app.set_title_text(title.into());
        app.set_subtitle(subtitle.into());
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
    let mut library = Library::new(Settings::load(), &thumbs, views);
    library.scale = app.window().scale_factor();
    app.set_cells(ModelRc::from(Rc::clone(&library.cells)));
    app.set_steps(ModelRc::from(Rc::clone(&library.steps)));
    library.open_all();
    library.present(&app);

    let ctx = Ctx { app: app.as_weak(), library: Rc::new(RefCell::new(library)) };
    ctx.receive(thumb_results, Library::thumbnail_done)?;
    ctx.receive(view_results, Library::view_done)?;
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
    app.on_remove_folder(move || c.act(Library::remove_folder));
    let c = ctx.clone();
    app.on_open_folder(move |index| c.act(|library| library.open_folder(index as usize)));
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A library over two scratch folders, `a` with `a.png` and `b` with
    /// `b.jpg` and `notes.txt`. The real folder list is never saved.
    fn library(name: &str) -> (Library, PathBuf) {
        let root = std::env::temp_dir().join(format!("zyme-library-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (folder, file) in [("a", "a.png"), ("b", "b.jpg"), ("b", "notes.txt")] {
            fs::create_dir_all(root.join(folder)).expect("folder");
            fs::write(root.join(folder).join(file), "x").expect("file");
        }
        let settings = Settings { folders: vec![root.join("a"), root.join("b")], ..Settings::default() };
        let (thumbs, _) = futures_channel::mpsc::unbounded();
        let (views, _) = futures_channel::mpsc::unbounded();
        (Library::new(settings, &thumbs, views), root)
    }

    fn names(library: &Library) -> Vec<&str> {
        library.items.iter().map(|item| item.name.as_str()).collect()
    }

    fn select(library: &mut Library, name: &str) {
        let index = library.items.iter().position(|item| item.name == name).expect("shown");
        library.press(index, false, false);
    }

    #[test]
    fn all_files_gathers_every_folder() {
        let (mut library, root) = library("all");
        assert_eq!(library.showing, Showing::All, "the library opens on All files");
        library.open_all();
        assert_eq!(names(&library), ["a.png", "b.jpg"]);

        // A folder that's gone adds nothing and says nothing.
        library.settings.folders.push(root.join("unplugged"));
        library.open_all();
        assert_eq!(names(&library), ["a.png", "b.jpg"]);
        assert!(library.error.is_empty(), "{}", library.error);

        // Tags made in All files land in each picture's own folder.
        select(&mut library, "b.jpg");
        library.add_tag("torn paper");
        assert_eq!(library.tags.tagged("torn paper"), [root.join("b/b.jpg")]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn all_files_follows_every_folder() {
        let (mut library, root) = library("all-follow");
        library.open_all();
        assert!(!library.follow_disk(), "nothing changed");
        select(&mut library, "a.png");
        fs::write(root.join("b/c.webp"), "x").expect("saved from Promise");
        assert!(library.follow_disk());
        assert_eq!(names(&library), ["a.png", "b.jpg", "c.webp"]);
        assert!(library.selection.contains(&root.join("a/a.png")), "the selection stays");
        assert!(!library.follow_disk(), "read once");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_view_follows_the_disk_and_a_tag_view_is_left_alone() {
        let (mut library, root) = library("follow-folder");
        let dir = root.join("a");
        library.open_folder(0);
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
    fn a_pulled_picture_leads_back_to_its_server() {
        let (mut library, root) = library("lineage");
        let mut record = tags::FolderTags::load(&root.join("b")).expect("tags");
        record.fetched.insert("b.jpg".to_owned(), "https://box/b.jpg".to_owned());
        record.save(&root.join("b")).expect("record");
        library.open_all();
        select(&mut library, "b.jpg");
        assert_eq!(library.steps.row_count(), 1, "where it was fetched from");
        select(&mut library, "a.png");
        assert_eq!(library.steps.row_count(), 0, "nothing recorded: it starts here");
        let _ = fs::remove_dir_all(&root);
    }
}
