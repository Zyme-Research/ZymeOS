//! Library: the pictures in the folders you add, as a grid you can scale from
//! icons to large, with where each one came from (`apps/library.md`).
//!
//! The files are the truth. The folder list is an app setting; nothing is
//! imported, copied or indexed, and a folder is read when it's opened.
//!
//! The state lives here, in [`Library`]; the window only shows it and reports
//! what was pressed. Every action goes through [`Ctx::act`], which then pushes
//! the new state to the window. Thumbnails and large views are made on worker
//! threads and arrive back on the UI thread.

mod folders;
mod lineage;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;

use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender};
use futures_core::Stream;
use slint::{Image, Model, ModelRc, SharedPixelBuffer, VecModel};
use zyme_thumbs::{RgbaImage, Size, Thumbnailer};

use folders::{Item, Settings};

slint::include_modules!();

/// A finished large view: the picture, or `None` when it couldn't be read.
type View = (PathBuf, Option<RgbaImage>);

struct Library {
    settings: Settings,
    /// Which of `settings.folders` is open.
    current: Option<usize>,
    items: Vec<Item>,
    selected: Option<usize>,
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
    /// The window's grid; rebuilt when the folder changes, patched otherwise.
    cells: Rc<VecModel<Cell>>,
    steps: Rc<VecModel<LineStep>>,
    /// The lineage panel's files, for patching in thumbnails as they arrive.
    step_paths: Vec<Option<PathBuf>>,
}

impl Library {
    fn new(settings: Settings, thumbs: &UnboundedSender<zyme_thumbs::Done>, views: UnboundedSender<View>) -> Self {
        Library {
            settings,
            current: None,
            items: Vec::new(),
            selected: None,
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
        }
    }

    fn open_folder(&mut self, index: usize) {
        let Some(dir) = self.settings.folders.get(index).cloned() else { return };
        self.current = Some(index);
        self.selected = None;
        self.viewing = None;
        // Another folder's thumbnails won't be wanted again soon.
        self.thumbs.clear();
        self.unthumbable.clear();
        self.items = folders::scan(&dir).unwrap_or_else(|err| {
            self.error = format!("can't read {}: {err}", dir.display());
            Vec::new()
        });
        self.cells.set_vec(self.items.iter().map(|item| cell(item, None, false)).collect::<Vec<_>>());
        self.refresh_lineage();
        self.request_thumbnails();
    }

    fn add_folder(&mut self, dir: PathBuf) {
        let index = self.settings.add(dir);
        self.save();
        self.open_folder(index);
    }

    /// Takes the open folder off the list. Its files aren't touched.
    fn remove_folder(&mut self) {
        let Some(index) = self.current.take() else { return };
        self.settings.folders.remove(index);
        self.save();
        if self.settings.folders.is_empty() {
            self.items.clear();
            self.selected = None;
            self.cells.set_vec(Vec::new());
            self.refresh_lineage();
        } else {
            self.open_folder(index.min(self.settings.folders.len() - 1));
        }
    }

    fn save(&mut self) {
        if let Err(err) = self.settings.save() {
            self.error = format!("can't save the folder list: {err}");
        }
    }

    fn select(&mut self, index: usize) {
        if index >= self.items.len() || self.selected == Some(index) {
            return;
        }
        for (old, new) in [(self.selected, false), (Some(index), true)] {
            if let Some(i) = old
                && let Some(mut row) = self.cells.row_data(i)
            {
                row.selected = new;
                self.cells.set_row_data(i, row);
            }
        }
        self.selected = Some(index);
        self.refresh_lineage();
    }

    /// Shows one picture large. It's read on a thread of its own: a big
    /// scan or a many-layered `.zyme` would otherwise stall the window.
    fn open_item(&mut self, index: usize) {
        let Some(path) = self.items.get(index).map(|item| item.path.clone()) else { return };
        self.select(index);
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

    /// Asks for the folder's thumbnails that are missing or too small for
    /// the grid, in order. A smaller one keeps showing until the larger
    /// arrives.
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

    /// Rebuilds the lineage panel for the selection and asks for its
    /// ancestors' thumbnails.
    fn refresh_lineage(&mut self) {
        let strips = self.selected.and_then(|i| self.items.get(i)).map(|item| lineage::lineage(&item.path));
        let mut rows = Vec::new();
        self.step_paths.clear();
        for strip in strips.unwrap_or_default() {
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

    fn present(&self, app: &App) {
        let folders: Vec<Folder> = self
            .settings
            .folders
            .iter()
            .enumerate()
            .map(|(index, dir)| Folder {
                name: folders::label(dir).into(),
                current: self.current == Some(index),
                missing: !dir.is_dir(),
            })
            .collect();
        app.set_folders(ModelRc::from(Rc::new(VecModel::from(folders))));
        let dir = self.current.and_then(|i| self.settings.folders.get(i));
        app.set_folder_title(dir.map(|dir| folders::label(dir)).unwrap_or_default().into());
        app.set_folder_path(dir.map(|dir| dir.display().to_string()).unwrap_or_default().into());
        app.set_has_folder(dir.is_some());
        app.set_count(match self.items.len() {
            1 => "1 picture".into(),
            n => format!("{n} pictures").into(),
        });
        app.set_size(self.settings.size as f32);
        app.set_error(self.error.as_str().into());

        let item = self.selected.and_then(|i| self.items.get(i));
        app.set_has_selection(item.is_some());
        app.set_selected_name(item.map(|item| item.name.as_str()).unwrap_or_default().into());
        app.set_selected_kind(item.map(|item| item.kind.to_uppercase()).unwrap_or_default().into());
        let thumb = item.and_then(|item| self.thumbs.get(&item.path)).map(|(_, image)| image.clone());
        app.set_selected_has_thumb(thumb.is_some());
        app.set_selected_thumb(thumb.unwrap_or_default());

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
    if !library.settings.folders.is_empty() {
        library.open_folder(0);
    }
    library.present(&app);

    let ctx = Ctx { app: app.as_weak(), library: Rc::new(RefCell::new(library)) };
    ctx.receive(thumb_results, Library::thumbnail_done)?;
    ctx.receive(view_results, Library::view_done)?;
    wire(&app, &ctx);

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
    app.on_select(move |index| c.act(|library| library.select(index as usize)));
    let c = ctx.clone();
    app.on_open_item(move |index| c.act(|library| library.open_item(index as usize)));
    let c = ctx.clone();
    app.on_close_view(move || c.act(Library::close_view));
    let c = ctx.clone();
    app.on_size_changed(move |size| c.act(|library| library.set_size(size.round() as u32)));
}
