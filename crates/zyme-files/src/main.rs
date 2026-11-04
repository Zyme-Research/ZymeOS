//! Files: Zyme's file browser, the same on every platform.
//!
//! `zyme-files [PATH]` browses, on `~/Zyme` when no path is given. `zyme-files --pick [--title T] [--kind K]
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
//! the desktop) is compared, and the folder is read again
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
//!
//! Things are dragged within the window with Slint's `DragArea` and
//! `DropArea`: a drag carries the selection's paths, and can be let go on a
//! folder in the listing, a place in the sidebar or a step of the path. A
//! drop moves (Ctrl copies) through `zyme_files::ops::paste`, off the UI
//! thread as a paste is; the Trash place throws away. Each
//! target is reduced to a [`Landing`] and [`Browser::drop_onto`] does the
//! rest, so anything that takes drops is just one more landing. Nothing is
//! dragged in the trash, or while picking or saving.
//!
//! A press on empty space and a drag draws a box that selects what it
//! touches, as the desktop's band does: the window works out which columns
//! and lines of the listing the box covers and [`Browser::band`] selects
//! those, with what was selected before when Ctrl or Shift was held at the
//! press. In the list a row takes presses on its icon and name only, so its
//! blank part past the name is empty space too (a click there is a click on
//! the row). Not while picking, which chooses one thing.
//!
//! F3 (or the split button) splits the window into two panes side by side,
//! each a [`Browser`] with its own folder, path, history, selection, sort and
//! view, held in [`Panes`] with the one that's active: the last clicked, or
//! the other one after Tab. The sidebar, toolbar, keys, menu and bottom bar
//! act on it. A drag let go in the other pane lands in its folder (or a
//! folder or step of the path in it), moved or (with Ctrl) copied, through
//! the same [`Browser::drop_onto`]. Each pane follows the disk on its own.
//! The split and both panes' folders are remembered in
//! `<config>/zyme/files.json` ([`Settings`]) for the next launch; a path or
//! `--trash` given then opens in the active pane, the other keeping its
//! remembered folder. Split view isn't offered while picking or saving.
//!
//! The grid is the library's media grid: its pictures scale with the size
//! slider (64 to 512px, one size for every folder, kept in `files.json`),
//! each from `zyme-thumbs` at the cache size that's sharp at it, a smaller
//! one showing until the larger arrives. Past 512 the slider's last stretch
//! grows them on to one column, each picture as wide as its pane (rows no
//! taller than the pane shows), refitting as the window resizes; there they
//! are decoded from the full picture at the size they're shown
//! ([`Browser::fitted`]), never from the cache, and only those on screen. A pane has rows only for the items
//! on screen and a screen either side ([`Browser::cells`]), in the list as
//! in the grid, and keeps only their thumbnails: a folder can hold thousands
//! of pictures. Each folder is shown as a list or a grid as it was last set,
//! remembered in `files.json`; one never set is a grid inside `~/Zyme` and a
//! list elsewhere.
//!
//! A double-click or Enter on a picture (PNG, JPEG, WebP, a `.zyme` piece
//! flattened) opens it in Look (`zyme-look`), in a window, handed the
//! pictures the listing shows in its order so its arrows step as Files'
//! would (`zyme_files::look`). Space is the quick look: the picture large
//! over its pane, read on a thread of its own as the library did; Left and
//! Right step to the previous or next picture in the listing's order, and
//! Esc, Space or a click close it, leaving that picture selected. Where
//! Look can't be started, a double-click shows the large view instead.
//! Never while picking or saving.
//!
//! The inspector on the right ([`inspector`]) shows the active pane's
//! selection: its tags and lineage in your own folders, plain details
//! elsewhere, and the open folder with nothing selected; one picture
//! anywhere, the metadata embedded in it (a ComfyUI or A1111 recipe, then
//! the raw text), read on a thread of its own. The info button or I toggles
//! it; it's shown by default inside `~/Zyme`. Not while picking or saving.
//!
//! TAGS, under the places, lists every tag in `~/Zyme`'s tree with how many
//! pictures have it ([`tagged`], followed on the one-second tick by reading
//! only the tag files that changed). Clicking one opens a tag view: its
//! pictures from every folder, in the media grid, with the tag's name for
//! the path. A tag view isn't a folder: nothing is made, pasted or dropped
//! there, but the large view, the inspector and the rest work as in a
//! folder, and the inspector's "show in folder" goes to a picture's own.
//! Not while picking or saving.
//!
//! Pull ([`pulling`]) is in the inspector with nothing selected, in any
//! folder you can write to, asked first in a hidden one: that many random pictures from the server that aren't in the
//! folder or its subfolders yet, into its top level, on a thread of its own
//! (`zyme_files::pull`). The listing keeps working and they show as they
//! land; the pull goes on into the folder it started on wherever the panes
//! go, and Cancel keeps what arrived. Not while picking or saving.
//!
//! Input and output folders ([`roles`]): a folder of your own that's some
//! app's input or output in `io.json` carries an `in` or `out` badge after
//! its name, in the listing and in the sidebar, and hovering one lists the
//! apps. Its menu (one folder selected, or none, for the open folder) and
//! the inspector with nothing selected set it: "Use as input for ▸" and
//! "Use as output for ▸", a second menu of the apps, writing that one field.
//! ELSEWHERE, under the places, lists the folders the file names outside
//! `~/Zyme`. The file is followed on the one-second tick and never kept.
//! Not while picking or saving.
//!
//! The places are the person's ([`places`]): a folder's menu, a step of the
//! path's menu, or a folder dragged onto the PLACES heading adds it; a
//! place's menu removes it and the heading's restores the defaults; a place
//! dragged up or down the list moves. The list, once changed, is kept in
//! `files.json`, and the pickers show it too (but don't change it). Each
//! sidebar heading (PLACES, ELSEWHERE, TAGS) folds what's under it with a
//! click, remembered there as well.

mod inspector;
mod places;
mod pulling;
mod roles;
mod tagged;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsString;
use std::io::{self, Write};
use std::ops::{Range, RangeInclusive};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::ExitCode;
use std::rc::Rc;

use futures_core::Stream;
use serde::{Deserialize, Serialize};
use slint::{
    ComponentHandle, DataTransfer, Image, Model, ModelRc, SharedPixelBuffer, SharedString, Timer, TimerMode, VecModel,
};

use zyme_files::clipboard::{self, Clip, Clipboard, Pasted};
use zyme_files::listing::{self, Column, Entry, Stamp};
use zyme_files::look;
use zyme_files::ops::{self, Paste, TrashItem};
use zyme_thumbs::{self as thumbs, RgbaImage, Thumbnailer};

use inspector::Inspector;
use places::Places;
use pulling::Pull;
use roles::Roles;
use tagged::Tagged;
use zyme_io::{Role, Watch};

slint::include_modules!();

/// The grid's picture size when nothing is saved, in logical pixels: the
/// size Files' grid always had, so the pickers look as they did.
const DEFAULT_SIZE: u32 = 120;
/// What the size slider goes between. Up to [`LARGEST`] it's the picture's
/// size, as in the library; the rest is the stretch from there to one
/// column as wide as the pane, where only the window knows the size.
const SIZES: RangeInclusive<u32> = 64..=640;
/// The largest picture size that's the slider's own, the cache's largest.
const LARGEST: u32 = 512;
/// Fitted pictures are asked for in steps this many device pixels apart, so
/// a window being resized doesn't decode them again at every pixel.
const FIT_STEP: u32 = 256;
/// How many items a pane has rows for before the window says what's on
/// screen (the library's first screen).
const FIRST_SCREEN: usize = 120;
/// The large view's size for a thumbnail shown while the picture loads: it
/// isn't the picture's own, so it isn't held to it.
const UNCAPPED: f32 = 1.0e6;

/// A finished large view: the picture, or `None` when it couldn't be read.
type View = (PathBuf, Option<RgbaImage>);

/// What each pane has on screen, by place among its items, when the window
/// said so while the panes were busy.
type OnScreen = [Option<(usize, usize)>; 2];

/// Each pane's grid picture box, when the window laid it out while the panes
/// were busy.
type Fitted = [Option<(f32, f32)>; 2];

fn to_image(pixels: &RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height()))
}

/// How a folder is shown, as `files.json` remembers it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Layout {
    List,
    Grid,
}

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
        let mut value =
            |flag: &str| args.next().and_then(|v| v.into_string().ok()).ok_or_else(|| format!("{flag} needs a value"));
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

/// Where the browser can be: a folder, the trash, or a tag's pictures from
/// every folder; the last two aren't folders.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Location {
    Folder(PathBuf),
    Trash,
    Tag(String),
}

/// Where dragged things can be let go: a folder (one in the listing, a
/// place, a step of the path, the other pane), or the trash.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Landing {
    Folder(PathBuf),
    Trash,
}

/// A copy or move to run off the UI thread: a paste, or a drop.
#[derive(Debug, PartialEq, Eq)]
struct Transfer {
    paths: Vec<PathBuf>,
    dest: PathBuf,
    how: Paste,
}

impl Transfer {
    /// Does it, by `ops::paste`'s rules: nothing overwritten, a folder never
    /// into itself, across disks copied then deleted.
    fn run(&self) -> Result<Pasted, String> {
        ops::paste(&self.paths, &self.dest, self.how).map(|landed| Pasted { landed, gone: 0 })
    }
}

/// The sidebar: `Zyme` (`~/Zyme`, where pictures live) when it exists,
/// home, the usual folders that exist here, then the top of the tree, then
/// the trash when it's offered (browsing, where it can be listed).
fn places(zyme: Option<&Path>, trash: bool) -> Vec<(String, Location)> {
    let home = dirs::home_dir();
    let zyme = zyme.filter(|zyme| zyme.is_dir()).map(Path::to_owned);
    let mut places: Vec<(String, Location)> = zyme
        .map(|zyme| ("Zyme".to_owned(), Location::Folder(zyme)))
        .into_iter()
        .chain(home.iter().map(|home| ("Home".to_owned(), Location::Folder(home.clone()))))
        .collect();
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

/// A tag view's pictures, as entries named as they are in their folders.
fn gather(paths: &[PathBuf]) -> Vec<Entry> {
    paths
        .iter()
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            listing::entry(path.clone(), name)
        })
        .collect()
}

/// What the poll compares in a tag view: which pictures it gathers, and
/// when each last changed.
fn tag_stamp(paths: &[PathBuf]) -> Vec<(PathBuf, Option<std::time::SystemTime>)> {
    paths.iter().map(|path| (path.clone(), std::fs::metadata(path).and_then(|meta| meta.modified()).ok())).collect()
}

/// A question asked in the bottom bar before something can't be undone.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Ask {
    /// Delete these trashed things for good.
    DeleteForever(Vec<PathBuf>),
    /// Delete everything in the trash for good.
    Empty,
    /// Pull this many into the open folder, a hidden one. Answered by
    /// [`Panes`], which has the pull.
    Pull(u32),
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
    /// A tag view is showing instead of `dir`: this tag's pictures, from
    /// every folder in `~/Zyme`'s tree.
    tag: Option<String>,
    /// In a tag view: what it gathered when last read, for the poll.
    tag_stamp: Vec<(PathBuf, Option<std::time::SystemTime>)>,
    /// Browsing: the tags of `~/Zyme`'s tree, shared by the panes and the
    /// inspector. `None` while picking or saving, which have no tag views.
    tagged: Option<Rc<RefCell<Tagged>>>,
    /// Browsing: the apps' input and output folders (`io.json`), shared by
    /// the panes, for the badges. `None` while picking or saving.
    roles: Option<Rc<RefCell<Roles>>>,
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
    /// What was selected when a box selection began, which the box adds to.
    band_base: HashSet<PathBuf>,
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
    /// Browsing: each folder's list or grid as last chosen, shared by the
    /// panes and remembered in `files.json`. `None` while picking or saving,
    /// where the view carries from folder to folder as it always did.
    layouts: Option<Rc<RefCell<BTreeMap<PathBuf, Layout>>>>,
    /// `~/Zyme`: a folder in it that was never set to list opens as a grid.
    zyme: Option<PathBuf>,
    /// The grid's picture size (the slider, one for every folder), and
    /// device pixels per logical pixel, so thumbnails are sharp at it.
    size: u32,
    scale: f32,
    /// The picture's box in the grid as the window laid it out, in logical
    /// pixels: past [`LARGEST`] it follows the pane's width, not the slider.
    fitted: Option<(f32, f32)>,
    thumbnailer: Thumbnailer,
    /// The thumbnails of the items with rows, with the size each was made
    /// at, and the files that had none to give.
    thumbs: HashMap<PathBuf, (thumbs::Size, Image)>,
    unthumbable: HashSet<PathBuf>,
    /// The items on screen, by place in `shown`, as the window last said.
    visible: Range<usize>,
    /// The items the window has rows for: those on screen and a screen
    /// either side, so a folder of thousands stays light. `rows` row 0 is
    /// `shown[cells.start]`.
    cells: Range<usize>,
    /// The large view: the picture showing (or loading), and once read,
    /// it with its size in pixels.
    viewing: Option<PathBuf>,
    view: Option<(Image, u32, u32)>,
    /// Where pictures read for the large view go, from their thread. Without
    /// it (in tests) they're read in place.
    pictures: Option<futures_channel::mpsc::UnboundedSender<View>>,
    /// Browsing in a real window: a double-click or Enter on a picture
    /// starts Look. Off in tests, which find what Look would have been
    /// handed (the picture, then the pictures in order) in `handed`.
    look: bool,
    handed: Vec<(PathBuf, Vec<PathBuf>)>,
    rows: Rc<VecModel<Row>>,
    /// The path along the top, and the sidebar with this folder marked in
    /// it: rebuilt with the rows.
    crumbs_model: Rc<VecModel<Crumb>>,
    places_model: Rc<VecModel<Place>>,
    /// The rows need rebuilding, not just their selection marks.
    stale: bool,
    scroll_to_top: bool,
    /// Moves on each time the pane should scroll back to the top.
    top: i32,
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
            tag: None,
            tag_stamp: Vec::new(),
            tagged: None,
            roles: None,
            trashed: HashMap::new(),
            trash_stamp: Vec::new(),
            asking: None,
            entries: Vec::new(),
            stamp: Stamp::default(),
            shown: Vec::new(),
            selection: HashSet::new(),
            cursor: None,
            anchor: None,
            band_base: HashSet::new(),
            back: Vec::new(),
            forward: Vec::new(),
            places: places(zyme_io::home().as_deref(), picking.is_none() && ops::TRASH_LISTS),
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
            layouts: None,
            zyme: zyme_io::home(),
            size: DEFAULT_SIZE,
            scale: 1.0,
            fitted: None,
            thumbnailer,
            thumbs: HashMap::new(),
            unthumbable: HashSet::new(),
            visible: 0..FIRST_SCREEN,
            cells: 0..0,
            viewing: None,
            view: None,
            pictures: None,
            look: false,
            handed: Vec::new(),
            rows: Rc::new(VecModel::default()),
            crumbs_model: Rc::new(VecModel::default()),
            places_model: Rc::new(VecModel::default()),
            stale: true,
            scroll_to_top: true,
            top: 0,
        }
    }

    /// A second pane beside this one: browsing, with the same places and
    /// clipboard, and this one's sort, hidden files and view to start
    /// from. It opens nowhere until it's sent somewhere.
    fn sibling(&self, thumbnailer: Thumbnailer) -> Self {
        let mut pane = Browser::new(None, thumbnailer);
        pane.places.clone_from(&self.places);
        pane.clipboard = self.clipboard.clone();
        pane.sort = self.sort;
        pane.descending = self.descending;
        pane.show_hidden = self.show_hidden;
        pane.grid = self.grid;
        pane.layouts.clone_from(&self.layouts);
        pane.zyme.clone_from(&self.zyme);
        pane.size = self.size;
        pane.scale = self.scale;
        pane.pictures.clone_from(&self.pictures);
        pane.look = self.look;
        pane.tagged.clone_from(&self.tagged);
        pane.roles.clone_from(&self.roles);
        pane
    }

    /// A folder is showing: not the trash, nor a tag view.
    fn in_folder(&self) -> bool {
        !self.in_trash && self.tag.is_none()
    }

    /// Things can be let go in this pane's own space, its folder.
    fn takes_drops(&self) -> bool {
        self.can_drag() && self.tag.is_none()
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
        if remember && (!self.in_folder() || (!self.dir.as_os_str().is_empty() && self.dir != dir)) {
            self.back.push(self.here());
            self.forward.clear();
        }
        self.dir = dir.to_owned();
        self.in_trash = false;
        self.tag = None;
        self.trashed.clear();
        self.entries = entries;
        self.stamp = stamp;
        if let Some(grid) = self.layout_for(dir) {
            self.grid = grid;
        }
        self.opened();
        true
    }

    /// Browsing: how `dir` is shown, as last chosen for it, else a grid
    /// inside `~/Zyme` and a list elsewhere. `None` while picking or saving.
    fn layout_for(&self, dir: &Path) -> Option<bool> {
        let layouts = self.layouts.as_ref()?;
        let chosen = layouts.borrow().get(dir).copied();
        Some(match chosen {
            Some(layout) => layout == Layout::Grid,
            None => self.zyme.as_deref().is_some_and(|zyme| dir.starts_with(zyme)),
        })
    }

    /// List or grid, chosen for the folder that's open: remembered for it
    /// when browsing. The trash's isn't remembered (it opens as a list),
    /// nor a tag view's (it opens as a grid).
    fn set_layout(&mut self, grid: bool) {
        if self.grid == grid {
            return;
        }
        self.grid = grid;
        if self.in_folder()
            && let Some(layouts) = &self.layouts
        {
            layouts.borrow_mut().insert(self.dir.clone(), if grid { Layout::Grid } else { Layout::List });
        }
        // The window goes back to the top, and says what fits there.
        self.visible = 0..self.visible.len();
        self.stale = true;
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
        if remember && !self.in_trash && (self.tag.is_some() || !self.dir.as_os_str().is_empty()) {
            self.back.push(self.here());
            self.forward.clear();
        }
        self.in_trash = true;
        self.tag = None;
        if self.layouts.is_some() {
            self.grid = false;
        }
        self.trash_stamp = trash_stamp(trashed.values().map(|item| item.id.clone()));
        self.trashed = trashed;
        self.entries = entries;
        self.opened();
        true
    }

    /// Opens `tag`'s view: its pictures from every folder in `~/Zyme`'s
    /// tree, in the media grid (not remembered as a folder's view is). Only
    /// while browsing.
    fn open_tag(&mut self, tag: &str, remember: bool) -> bool {
        if self.tagged.is_none() {
            return false;
        }
        if remember && self.tag.as_deref() != Some(tag) && (!self.in_folder() || !self.dir.as_os_str().is_empty()) {
            self.back.push(self.here());
            self.forward.clear();
        }
        self.in_trash = false;
        self.trashed.clear();
        self.tag = Some(tag.to_owned());
        let paths = self.tagged_paths(tag);
        self.tag_stamp = tag_stamp(&paths);
        self.entries = gather(&paths);
        self.grid = true;
        self.opened();
        true
    }

    /// Every existing picture in `~/Zyme`'s tree tagged `tag`.
    fn tagged_paths(&self, tag: &str) -> Vec<PathBuf> {
        self.tagged.as_ref().map(|tagged| tagged.borrow().tagged(tag)).unwrap_or_default()
    }

    /// Where the browser is now.
    fn here(&self) -> Location {
        match &self.tag {
            Some(tag) => Location::Tag(tag.clone()),
            None if self.in_trash => Location::Trash,
            None => Location::Folder(self.dir.clone()),
        }
    }

    fn go_to(&mut self, to: &Location, remember: bool) -> bool {
        match to {
            Location::Folder(dir) => self.open_dir(dir, remember),
            Location::Trash => self.open_trash(remember),
            Location::Tag(tag) => self.open_tag(tag, remember),
        }
    }

    /// Opens where the window was asked to start: a folder, or a file's
    /// folder with it selected. A picker starts in Pictures, where scans
    /// and photos land; browsing, in `~/Zyme`; either, at home when those
    /// aren't there.
    fn start_at(&mut self, start: Option<PathBuf>, choosing: bool) {
        let start = start.or_else(|| if choosing { dirs::picture_dir() } else { self.zyme.clone() });
        let start = start.filter(|path| path.exists()).or_else(dirs::home_dir).unwrap_or_else(|| PathBuf::from("/"));
        match (start.is_dir(), start.parent()) {
            (false, Some(parent)) => {
                self.open_dir(parent, false);
                self.select_only(start);
            }
            _ => {
                self.open_dir(&start, false);
            }
        }
    }

    /// A new listing is showing: nothing from the last one carries over.
    fn opened(&mut self) {
        self.thumbs.clear();
        self.unthumbable.clear();
        self.close_view();
        // It opens at the top, where the window will say what fits.
        self.visible = 0..self.visible.len();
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
        } else if let Some(tag) = self.tag.clone() {
            let paths = self.tagged_paths(&tag);
            self.tag_stamp = tag_stamp(&paths);
            self.entries = gather(&paths);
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
        if let Some(tag) = self.tag.clone() {
            let now = tag_stamp(&self.tagged_paths(&tag));
            if now == self.tag_stamp {
                return false;
            }
            for (path, time) in &now {
                if self.tag_stamp.iter().find(|(was, _)| was == path).is_some_and(|(_, was)| was != time) {
                    self.thumbs.remove(path);
                    self.unthumbable.remove(path);
                }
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
        if !self.in_folder() && self.sort == Column::Size {
            // In the trash that column is where each came from; in a tag
            // view, the folder each is in.
            fn from<'a>(
                entry: &'a Entry,
                trashed: &'a HashMap<PathBuf, TrashItem>,
                in_trash: bool,
            ) -> Option<&'a Path> {
                if in_trash {
                    trashed.get(&entry.path).map(|item| item.original_parent.as_path())
                } else {
                    entry.path.parent()
                }
            }
            let (trashed, in_trash) = (&self.trashed, self.in_trash);
            let descending = self.descending;
            self.entries.sort_by(|a, b| {
                let order = from(a, trashed, in_trash)
                    .cmp(&from(b, trashed, in_trash))
                    .then_with(|| listing::natural(&a.name, &b.name));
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
        for mark in [&mut self.cursor, &mut self.anchor, &mut self.viewing] {
            if mark.as_ref().is_some_and(|path| !shown.contains(path.as_path())) {
                *mark = None;
            }
        }
        if self.viewing.is_none() {
            self.view = None;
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

    /// Up a level, with the folder you came out of selected. The trash and
    /// tag views have no level above them.
    fn up(&mut self) {
        if !self.in_folder() {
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

    /// A box selection begins on empty space: it replaces the selection, or
    /// with Ctrl or Shift (`keep`) adds to it. A press there that never
    /// becomes a box has cleared the selection, as a click there always did.
    fn begin_band(&mut self, keep: bool) {
        if !keep {
            self.selection.clear();
            self.anchor = None;
        }
        self.band_base = self.selection.clone();
    }

    /// The box touches columns `c0..=c1` of lines `r0..=r1` of the rows laid
    /// out `columns` to a line: those are selected, with what was before it
    /// began. Picking chooses one thing, so there's no box there.
    fn band(&mut self, (c0, r0): (i32, i32), (c1, r1): (i32, i32), columns: i32) {
        if self.picking.is_some() || columns < 1 {
            return;
        }
        let columns = columns as usize;
        let within = |at: usize, low: i32, high: i32| {
            i64::try_from(at).is_ok_and(|at| i64::from(low) <= at && at <= i64::from(high))
        };
        let touched: Vec<PathBuf> = self
            .shown
            .iter()
            .enumerate()
            .filter(|(index, _)| within(index % columns, c0, c1) && within(index / columns, r0, r1))
            .map(|(_, &i)| self.entries[i].path.clone())
            .collect();
        self.selection = self.band_base.iter().cloned().chain(touched).collect();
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

    /// Double-click or Enter: into a folder, a picture opened in Look, or
    /// open (or pick) a file.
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
        } else if entry.viewable() {
            let path = entry.path.clone();
            self.look_at(path);
        } else if let Err(err) = zyme_files::opener::open(&entry.path) {
            self.error = format!("can't open {}: {err}", entry.name);
        }
    }

    /// Opens `path` in Look (`zyme-look`), in a window, selected here, with
    /// the pictures the listing shows in its order, so Look's arrows step
    /// as the large view's do (`zyme_files::look`). Where Look can't be
    /// started (an install without it, or a build from source that hasn't
    /// built it), the large view shows it instead.
    fn look_at(&mut self, path: PathBuf) {
        let order: Vec<PathBuf> = self
            .shown
            .iter()
            .map(|&i| &self.entries[i])
            .filter(|entry| entry.viewable())
            .map(|entry| entry.path.clone())
            .collect();
        if !self.look {
            self.select_only(path.clone());
            self.handed.push((path, order));
        } else if look::start(&path, &order).is_ok() {
            self.select_only(path);
        } else {
            self.open_view(path);
        }
    }

    /// Space: the picture at the cursor, large. Browsing only, and not in
    /// the trash.
    fn view_cursor(&mut self) {
        if self.picking.is_some() || self.in_trash {
            return;
        }
        if let Some(path) = self
            .cursor
            .as_deref()
            .and_then(|path| self.entry(path))
            .filter(|entry| entry.viewable())
            .map(|entry| entry.path.clone())
        {
            self.open_view(path);
        }
    }

    /// Shows `path` large, selected. It's read on a thread of its own, as
    /// the library does: a big scan or a many-layered `.zyme` would
    /// otherwise stall the window. Its thumbnail stands in until it's read.
    fn open_view(&mut self, path: PathBuf) {
        self.select_only(path.clone());
        self.viewing = Some(path.clone());
        self.view = None;
        match &self.pictures {
            Some(send) => {
                let send = send.clone();
                std::thread::spawn(move || {
                    let picture = thumbs::picture(&path);
                    let _ = send.unbounded_send((path, picture));
                });
            }
            None => {
                let picture = thumbs::picture(&path);
                self.view_done((path, picture));
            }
        }
    }

    /// The large view's picture was read, or couldn't be.
    fn view_done(&mut self, (path, picture): View) {
        if self.viewing.as_ref() != Some(&path) {
            return;
        }
        match picture {
            Some(pixels) => self.view = Some((to_image(&pixels), pixels.width(), pixels.height())),
            None => {
                self.close_view();
                let name = path.file_name().map(|name| name.to_string_lossy()).unwrap_or_default();
                self.error = format!("can't show {name}");
            }
        }
    }

    /// Left or right in the large view: the previous or next picture in the
    /// listing's order, past anything that isn't one. At either end it stays.
    fn view_step(&mut self, forward: bool) {
        let Some(at) = self.viewing.as_deref().and_then(|path| self.index_of(path)) else { return };
        let picture = |&&i: &&usize| self.entries[i].viewable();
        let next = if forward {
            self.shown[at + 1..].iter().find(picture)
        } else {
            self.shown[..at].iter().rev().find(picture)
        };
        if let Some(&i) = next {
            let path = self.entries[i].path.clone();
            self.open_view(path);
        }
    }

    /// Esc, Space or a click: back to the listing, the picture still selected.
    fn close_view(&mut self) {
        self.viewing = None;
        self.view = None;
    }

    /// The open button: the selected file, or for a folder picker the
    /// selected folder, else the one that's open.
    fn pick(&mut self) {
        if matches!(self.picking, Some(Pick::Folder)) {
            self.picked =
                Some(self.single_selection().filter(|path| path.is_dir()).unwrap_or_else(|| self.dir.clone()));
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
        // Nothing is made in a tag view: it isn't a folder.
        if self.in_trash || (prompt == Prompt::NewFolder && self.tag.is_some()) {
            return;
        }
        let text = match prompt {
            Prompt::Closed => String::new(),
            Prompt::Rename => {
                match self.single_selection().and_then(|path| self.entry(&path).map(|e| e.name.clone())) {
                    Some(name) => name,
                    None => return,
                }
            }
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
        self.trash_paths(&selected);
    }

    /// Moves `paths` to the trash, then reads the folder again.
    fn trash_paths(&mut self, paths: &[PathBuf]) {
        let first = paths.first().and_then(|path| self.index_of(path));
        match ops::trash(paths) {
            Ok(()) => self.note = format!("moved {} to the trash", count(paths.len())),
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
        !self.busy && self.in_folder() && self.clipboard.has_paths()
    }

    /// Rows and cells can be dragged: not in the trash, nor while picking.
    fn can_drag(&self) -> bool {
        !self.in_trash && self.picking.is_none()
    }

    /// What a drop target in the window stands for: `kind` "row" (a folder
    /// in the listing), "place" (the sidebar), "crumb" (the path) or "pane"
    /// (anywhere else in this pane, from the other one: its folder).
    fn landing(&self, kind: &str, index: usize) -> Option<Landing> {
        match kind {
            "row" => {
                let entry = self.shown.get(index).map(|&i| &self.entries[i]).filter(|entry| entry.dir)?;
                Some(Landing::Folder(entry.path.clone()))
            }
            "place" => self.places.get(index).and_then(|(_, place)| match place {
                Location::Folder(dir) => Some(Landing::Folder(dir.clone())),
                Location::Trash => Some(Landing::Trash),
                Location::Tag(_) => None,
            }),
            "crumb" if self.in_folder() => self.crumbs().into_iter().nth(index).map(|(_, dir)| Landing::Folder(dir)),
            "pane" if self.takes_drops() => Some(Landing::Folder(self.dir.clone())),
            _ => None,
        }
    }

    /// `paths` let go on `landing`, moved or (with Ctrl) copied. The trash
    /// takes them at once, whatever the modifiers; a copy or move is handed
    /// back to run off this thread, with the browser marked busy until
    /// [`Browser::transferred`]. A move to where everything already is does
    /// nothing.
    fn drop_onto(&mut self, paths: Vec<PathBuf>, landing: Landing, how: Paste) -> Option<Transfer> {
        if paths.is_empty() || self.busy || !self.can_drag() {
            return None;
        }
        let dest = match landing {
            Landing::Trash => {
                self.trash_paths(&paths);
                return None;
            }
            Landing::Folder(dir) => dir,
        };
        if how == Paste::Move && paths.iter().all(|path| path.parent() == Some(dest.as_path())) {
            return None;
        }
        self.busy = true;
        self.note = format!("{} {}…", if how == Paste::Copy { "copying" } else { "moving" }, count(paths.len()));
        Some(Transfer { paths, dest, how })
    }

    /// A dropped copy or move finished: as a paste, saying where it went.
    fn transferred(&mut self, result: Result<Pasted, String>, how: Paste, dest: &Path) {
        let ok = result.is_ok();
        self.pasted(result, how);
        if ok && let Some(name) = dest.file_name() {
            self.note = format!("{} to {}", self.note, name.to_string_lossy());
        }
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
            Some(Ask::Pull(_)) => (
                format!(
                    "{} is a hidden folder, where settings are kept. Pull pictures into it anyway?",
                    pulling::label(&self.dir)
                ),
                "pull anyway",
            ),
        }
    }

    /// Yes to the question: it's done, and can't be undone.
    fn confirmed(&mut self) {
        match self.asking.take() {
            // The pull is the window's: `Panes::confirmed` starts it.
            None | Some(Ask::Pull(_)) => return,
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
                self.note =
                    format!("{} {}", if how == Paste::Copy { "copied" } else { "moved" }, count(pasted.landed.len()));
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
        let bytes: u64 =
            self.selection.iter().filter_map(|path| self.entry(path)).filter(|e| !e.dir).map(|e| e.size).sum();
        let size = if bytes > 0 { format!(" · {}", listing::size_label(bytes)) } else { String::new() };
        format!("{} of {total} selected{size}", self.selection.len())
    }

    fn crumbs(&self) -> Vec<(Crumb, PathBuf)> {
        if self.in_trash {
            return vec![(Crumb { name: "Trash".into(), separator: false, accepts: false }, PathBuf::new())];
        }
        if let Some(tag) = &self.tag {
            return vec![(Crumb { name: tag.as_str().into(), separator: false, accepts: false }, PathBuf::new())];
        }
        let mut steps: Vec<&Path> = self.dir.ancestors().collect();
        steps.reverse();
        let root_ends_in_separator =
            steps.first().is_some_and(|root| root.as_os_str().to_string_lossy().ends_with(std::path::MAIN_SEPARATOR));
        let here = steps.len().saturating_sub(1);
        steps
            .into_iter()
            .enumerate()
            .map(|(index, step)| {
                let name =
                    step.file_name().map_or_else(|| step.display().to_string(), |n| n.to_string_lossy().into_owned());
                let separator = index >= 2 || (index == 1 && !root_ends_in_separator);
                // A folder above this one takes drops; this one is where they are.
                let accepts = index < here && self.can_drag();
                (Crumb { name: name.into(), separator, accepts }, step.to_owned())
            })
            .collect()
    }

    /// What a folder's `in` and `out` badges say ("Input for Promise", a
    /// line each), for a folder of your own; empty for none.
    fn badges(&self, dir: &Path) -> (SharedString, SharedString) {
        let Some(roles) = &self.roles else { return Default::default() };
        let roles = roles.borrow();
        if !roles.own(dir) {
            return Default::default();
        }
        (roles.said(dir, Role::Input).into(), roles.said(dir, Role::Output).into())
    }

    fn row(&self, entry: &Entry) -> Row {
        let (inputs, outputs) =
            if entry.dir && self.in_folder() { self.badges(&entry.path) } else { Default::default() };
        Row {
            inputs,
            outputs,
            name: entry.name.as_str().into(),
            dir: entry.dir,
            size: if entry.dir { SharedString::new() } else { listing::size_label(entry.size).into() },
            modified: entry.modified.map(listing::date_label).unwrap_or_default().into(),
            kind: entry.kind.as_str().into(),
            glyph: entry.glyph().into(),
            selected: self.selection.contains(&entry.path),
            thumb: self.thumbs.get(&entry.path).map(|(_, image)| image.clone()).unwrap_or_default(),
            has_thumb: self.thumbs.contains_key(&entry.path),
            // Where it came from in the trash; the folder it's in in a tag view.
            from: match (&self.tag, self.trashed.get(&entry.path)) {
                (_, Some(item)) => home_relative(&item.original_parent),
                (Some(_), None) => entry.path.parent().map(home_relative).unwrap_or_default(),
                (None, None) => String::new(),
            }
            .into(),
        }
    }

    /// The items the window has rows for, by place in `entries`. Clamped,
    /// as the listing can shrink before the rows are made again.
    fn cell_indices(&self) -> &[usize] {
        let end = self.cells.end.min(self.shown.len());
        &self.shown[self.cells.start.min(end)..end]
    }

    /// The window says which items are on screen. The rows move only when
    /// that leaves the ones it has, or when they're many screens' worth.
    /// True when they did.
    fn set_visible(&mut self, first: usize, end: usize) -> bool {
        let moved = self.visible != (first..end.max(first));
        self.visible = first..end.max(first);
        let len = self.shown.len();
        let on_screen = first.min(len)..end.min(len).max(first.min(len));
        let within = self.cells.start <= on_screen.start && on_screen.end <= self.cells.end;
        // Far more rows than a few screens' worth: the pictures grew (the
        // slider toward one column), so the rows shrink to what's near.
        let roomy = self.cells.len() > 8 * on_screen.len().max(1);
        if self.stale || (within && !roomy) {
            // At one column, the pictures coming on screen want fitting.
            if moved && !self.stale && matches!(self.wanted(), thumbs::Size::Fit(..)) {
                self.request_thumbnails();
            }
            return false;
        }
        self.rebuild_cells();
        true
    }

    /// Makes the rows for the items on screen and a screen either side, lets
    /// go of thumbnails no longer wanted, and asks for the missing ones.
    fn rebuild_cells(&mut self) {
        let len = self.shown.len();
        let screen = self.visible.len().max(1);
        let start = self.visible.start.saturating_sub(screen).min(len);
        self.cells = start..self.visible.end.saturating_add(screen).min(len).max(start);
        let rows: Vec<Row> = self.cell_indices().iter().map(|&i| self.row(&self.entries[i])).collect();
        self.rows.set_vec(rows);
        let keep: HashSet<&Path> = self.cell_indices().iter().map(|&i| self.entries[i].path.as_path()).collect();
        self.thumbs.retain(|path, _| keep.contains(path.as_path()));
        self.request_thumbnails();
    }

    /// The thumbnail size that's sharp at the grid's picture size: a cache
    /// size up to [`LARGEST`], and past it the picture fitted to its box,
    /// rounded up to [`FIT_STEP`].
    fn wanted(&self) -> thumbs::Size {
        let device = |side: f32| (side * self.scale).ceil() as u32;
        match self.fitted.filter(|_| self.size > LARGEST) {
            Some((width, height)) => {
                let step = |side: f32| device(side).max(1).div_ceil(FIT_STEP) * FIT_STEP;
                thumbs::Size::Fit(step(width), step(height))
            }
            None => thumbs::Size::at_least(device(self.size as f32)),
        }
    }

    /// The window laid the grid's pictures out at `width` by `height`
    /// (logical pixels): they follow the pane's width at the slider's top
    /// stretch, so a resize there may want them sharper.
    fn fitted(&mut self, width: f32, height: f32) {
        let before = self.wanted();
        self.fitted = Some((width, height));
        if self.wanted() != before {
            self.request_thumbnails();
        }
    }

    /// Asks for the thumbnails of the images with rows that are missing or
    /// too small, those on screen first. A smaller one keeps showing until
    /// the larger arrives. Only while the grid shows them. A picture fitted
    /// to one column is only for those on screen; the rest get the cache's
    /// largest, so a large window holds a screen's worth of big pictures.
    fn request_thumbnails(&mut self) {
        if !self.grid {
            return;
        }
        let want = self.wanted();
        let cached = want.min(thumbs::Size::XLarge);
        let cells = self.cell_indices();
        let base = self.cells.start;
        let on_screen = self.visible.start.saturating_sub(base).min(cells.len())
            ..self.visible.end.saturating_sub(base).min(cells.len());
        let on_screen = on_screen.start..on_screen.end.max(on_screen.start);
        let missing = |indices: &[usize], want: thumbs::Size| {
            indices
                .iter()
                .map(|&i| &self.entries[i])
                .filter(|e| !e.dir && thumbs::can_thumbnail(&e.kind) && !self.unthumbable.contains(&e.path))
                .filter(|e| self.thumbs.get(&e.path).is_none_or(|(size, _)| *size < want))
                .map(move |e| (e.path.clone(), want))
                .collect::<Vec<_>>()
        };
        let mut wanted = missing(&cells[on_screen.clone()], want);
        wanted.extend(missing(&cells[..on_screen.start], cached));
        wanted.extend(missing(&cells[on_screen.end..], cached));
        self.thumbnailer.request_each(wanted);
    }

    /// A thumbnail arrived. Results from an earlier request still count if
    /// the file still has a row; only the queue behind them was dropped. It
    /// replaces a smaller one, never a larger.
    fn thumbnail_done(&mut self, done: &thumbs::Done) {
        let Some(at) = self.cell_indices().iter().position(|&i| self.entries[i].path == done.path) else { return };
        let Some(pixels) = &done.pixels else {
            if !self.thumbs.contains_key(&done.path) {
                self.unthumbable.insert(done.path.clone());
            }
            return;
        };
        if self.thumbs.get(&done.path).is_some_and(|(size, _)| *size > done.size) {
            return;
        }
        let image = to_image(pixels);
        // While the rows wait to be made again, they're out of step with
        // `cells`; they'll be made with it.
        if !self.stale
            && let Some(mut row) = self.rows.row_data(at)
        {
            row.thumb = image.clone();
            row.has_thumb = true;
            self.rows.set_row_data(at, row);
        }
        self.thumbs.insert(done.path.clone(), (done.size, image));
    }

    /// Pushes this pane's state to its slot in the window (0 or 1). Rows are
    /// rebuilt only when the listing changed; otherwise just their
    /// selection marks are touched.
    fn present_pane(&mut self, app: &App, slot: usize) {
        if self.stale {
            self.rebuild_cells();
            // Places and the path change only with the folder, which is
            // always a new listing.
            let places: Vec<Place> = self
                .places
                .iter()
                .map(|(name, place)| {
                    // A place that's some app's folder says so, wherever it is.
                    let (inputs, outputs) = match (place, &self.roles) {
                        (Location::Folder(dir), Some(roles)) => {
                            let roles = roles.borrow();
                            (roles.said(dir, Role::Input).into(), roles.said(dir, Role::Output).into())
                        }
                        _ => Default::default(),
                    };
                    // A kept place whose folder is gone still shows, marked.
                    let gone = matches!(place, Location::Folder(dir) if !dir.is_dir());
                    Place {
                        name: name.as_str().into(),
                        current: match place {
                            Location::Folder(dir) => self.in_folder() && *dir == self.dir,
                            Location::Trash => self.in_trash,
                            Location::Tag(tag) => self.tag.as_ref() == Some(tag),
                        },
                        accepts: self.can_drag() && !gone,
                        trash: *place == Location::Trash,
                        gone,
                        inputs,
                        outputs,
                    }
                })
                .collect();
            self.places_model.set_vec(places);
            let crumbs: Vec<Crumb> = self.crumbs().into_iter().map(|(crumb, _)| crumb).collect();
            self.crumbs_model.set_vec(crumbs);
            self.stale = false;
        } else {
            for (index, &i) in self.cell_indices().iter().enumerate() {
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
            self.top = self.top.wrapping_add(1);
        }
        let empty = match (self.filter.is_empty(), self.in_trash, self.tag.is_some()) {
            (false, _, _) => "Nothing matches.",
            (true, true, _) => "The trash is empty.",
            (true, false, true) => "Nothing has this tag now.",
            (true, false, false) => "Empty.",
        };
        // The picture, or its thumbnail while it's read; its own size in
        // logical pixels, so a small one stops at 100%.
        let thumb = self.viewing.as_ref().and_then(|path| self.thumbs.get(path)).map(|(_, image)| image);
        let (view_image, view_ready, view_width, view_height) = match (&self.view, thumb) {
            (Some((image, width, height)), _) => {
                (image.clone(), true, *width as f32 / self.scale, *height as f32 / self.scale)
            }
            (None, Some(thumb)) => (thumb.clone(), true, UNCAPPED, UNCAPPED),
            (None, None) => (Image::default(), false, 0.0, 0.0),
        };
        let view_name =
            self.viewing.as_deref().and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned());
        let state = PaneState {
            first: self.cells.start as i32,
            total: self.shown.len() as i32,
            viewing: self.viewing.is_some(),
            view_ready,
            view_name: view_name.unwrap_or_default().into(),
            view_image,
            view_width,
            view_height,
            cursor: self.cursor_index(),
            sort_column: Column::ALL.iter().position(|c| *c == self.sort).unwrap_or(0) as i32,
            sort_descending: self.descending,
            in_trash: self.in_trash,
            in_tag: self.tag.is_some(),
            can_drag: self.can_drag(),
            takes_drops: self.takes_drops(),
            empty_text: empty.into(),
            grid: self.grid,
            top: self.top,
        };
        // The same models every time, so setting them again changes nothing.
        let (rows, crumbs) = (ModelRc::from(Rc::clone(&self.rows)), ModelRc::from(Rc::clone(&self.crumbs_model)));
        if slot == 0 {
            app.set_first(state);
            app.set_first_rows(rows);
            app.set_first_crumbs(crumbs);
        } else {
            app.set_second(state);
            app.set_second_rows(rows);
            app.set_second_crumbs(crumbs);
        }
    }

    /// Where the keyboard is, as a row of the window's (-1 for nowhere).
    fn cursor_index(&self) -> i32 {
        self.cursor.as_deref().and_then(|path| self.index_of(path)).map_or(-1, |i| i as i32)
    }

    /// Pushes what the rest of the window shows to it, from this pane: the
    /// active one, whose sidebar, toolbar and bottom bar these are.
    fn present_window(&mut self, app: &App) {
        app.set_places(ModelRc::from(Rc::clone(&self.places_model)));
        app.set_cursor(self.cursor_index());
        app.set_row_count(self.shown.len() as i32);
        app.set_grid_view(self.grid);
        if app.get_size() != self.size as f32 {
            app.set_size(self.size as f32);
        }
        app.set_can_back(!self.back.is_empty());
        app.set_can_forward(!self.forward.is_empty());
        app.set_can_up(self.in_folder() && self.dir.parent().is_some());
        app.set_in_trash(self.in_trash);
        app.set_in_tag(self.tag.is_some());
        app.set_can_drag(self.can_drag());
        app.set_takes_drops(self.takes_drops());
        let drops = app.global::<Drops>();
        let mut carried = DataTransfer::default();
        carried.set_plain_text(DRAG_MARK.into());
        drops.set_idle(carried.clone());
        carried.set_file_paths(self.selected());
        drops.set_selection(carried);
        app.set_can_empty(self.in_trash && !self.entries.is_empty());
        let (question, answer) = self.question();
        app.set_asking(question.into());
        app.set_ask_label(answer.into());
        app.set_show_hidden(self.show_hidden);
        app.set_selected_count(self.selection.len() as i32);
        app.set_can_paste(self.can_paste());
        app.set_status(self.summary().into());
        app.set_error(self.error.as_str().into());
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

    /// Pushes this pane to the window as its only one.
    #[cfg(test)]
    fn present(&mut self, app: &App) {
        self.present_pane(app, 0);
        self.present_window(app);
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

/// What every drag from this window carries besides its paths, so even a
/// drag with none (an unselected row) is a drag Slint will start.
const DRAG_MARK: &str = "zyme-files";

fn count(n: usize) -> String {
    if n == 1 { "1 item".to_owned() } else { format!("{n} items") }
}

/// Where a remembered pane was: a folder, or the trash.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Remembered {
    Folder(PathBuf),
    Trash,
}

impl Remembered {
    fn location(&self) -> Location {
        match self {
            Remembered::Folder(dir) => Location::Folder(dir.clone()),
            Remembered::Trash => Location::Trash,
        }
    }
}

/// What `zyme-files` remembers between launches, in
/// `<config>/zyme/files.json`: whether the window was split, and then where
/// each pane was and which was active; each folder's list or grid, for the
/// folders it was chosen for; and the grid's picture size, one for every
/// folder. A single window opens where it's asked to, or at home. And
/// whether the inspector's METADATA is folded away, the person's places once
/// they've changed them, and which sidebar sections are folded. Fields it
/// doesn't know (a newer Files') are kept as they are.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
struct Settings {
    #[serde(default)]
    split: bool,
    #[serde(default)]
    panes: Vec<Remembered>,
    #[serde(default)]
    active: usize,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    views: BTreeMap<PathBuf, Layout>,
    #[serde(default = "default_size")]
    size: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    metadata_folded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    places: Option<Vec<Remembered>>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    places_folded: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    elsewhere_folded: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    tags_folded: bool,
    #[serde(flatten)]
    other: serde_json::Map<String, serde_json::Value>,
}

/// Which of the sidebar's sections are folded away.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Folded {
    places: bool,
    elsewhere: bool,
    tags: bool,
}

fn default_size() -> u32 {
    DEFAULT_SIZE
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            split: false,
            panes: Vec::new(),
            active: 0,
            views: BTreeMap::new(),
            size: DEFAULT_SIZE,
            metadata_folded: false,
            places: None,
            places_folded: false,
            elsewhere_folded: false,
            tags_folded: false,
            other: serde_json::Map::new(),
        }
    }
}

impl Settings {
    /// `<config>/zyme/files.json`, beside the other apps' settings.
    fn path() -> Option<PathBuf> {
        dirs::config_dir().map(|config| config.join("zyme").join("files.json"))
    }

    /// What was saved at `path`; nothing if it's missing or unreadable.
    fn load(path: &Path) -> Option<Settings> {
        serde_json::from_slice(&std::fs::read(path).ok()?).ok()
    }

    /// Writes them to `path`, whole or not at all.
    fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let partial = path.with_extension("json.partial");
        std::fs::write(&partial, json)?;
        std::fs::rename(&partial, path)
    }

    /// The remembered split, if the window was split.
    fn split_panes(&self) -> Option<(&[Remembered], usize)> {
        (self.split && self.panes.len() == 2).then_some((self.panes.as_slice(), self.active.min(1)))
    }
}

/// The window's panes: one, or two side by side, and which is active.
struct Panes {
    /// The first is on the left. Never empty, never more than two.
    panes: Vec<Browser>,
    active: usize,
    /// Where a new pane's thumbnails go: the same channel as the first's.
    thumbnails: futures_channel::mpsc::UnboundedSender<thumbs::Done>,
    /// Where the split is remembered; none while picking or saving.
    settings: Option<PathBuf>,
    /// What was last written there.
    saved: Option<Settings>,
    /// The panel on the right, of the active pane.
    inspector: Inspector,
    /// The tags of `~/Zyme`'s tree, for TAGS and the tag views, shared with
    /// the panes and the inspector; and whether the tick follows them
    /// (browsing only).
    tagged: Rc<RefCell<Tagged>>,
    follow_tags: bool,
    /// The sidebar's TAGS, the same model every time.
    tag_rows: Rc<VecModel<TagRow>>,
    /// Pull, in the inspector: one at a time, for the window.
    pull: Pull,
    /// The apps' input and output folders, shared with the panes; and the
    /// sidebar's folders outside `~/Zyme` among them, as last shown, the
    /// same model every time.
    roles: Rc<RefCell<Roles>>,
    elsewhere: Vec<PathBuf>,
    elsewhere_rows: Rc<VecModel<Place>>,
    /// The sidebar's places, as the person arranged them, for every pane.
    places: Places,
    /// The sidebar's sections folded away.
    folded: Folded,
}

impl Panes {
    /// The window's panes, starting with `first`. Browsing, it shares the
    /// tags of its `~/Zyme`; they're read when the tick follows them.
    fn new(mut first: Browser, thumbnails: futures_channel::mpsc::UnboundedSender<thumbs::Done>) -> Self {
        let tagged = Rc::new(RefCell::new(Tagged::new(first.zyme.clone())));
        let roles = Rc::new(RefCell::new(Roles::new(first.zyme.clone())));
        if first.picking.is_none() {
            first.tagged = Some(Rc::clone(&tagged));
            first.roles = Some(Rc::clone(&roles));
        }
        let inspector = Inspector::new(Thumbnailer::new(thumbnails.clone()), Rc::clone(&tagged));
        let places = Places::new(first.places.clone());
        Panes {
            panes: vec![first],
            active: 0,
            thumbnails,
            settings: None,
            saved: None,
            inspector,
            tagged,
            follow_tags: false,
            tag_rows: Rc::new(VecModel::default()),
            pull: Pull::new(),
            roles,
            elsewhere: Vec::new(),
            elsewhere_rows: Rc::new(VecModel::default()),
            places,
            folded: Folded::default(),
        }
    }

    fn active(&self) -> &Browser {
        &self.panes[self.active]
    }

    fn active_mut(&mut self) -> &mut Browser {
        &mut self.panes[self.active]
    }

    fn split(&self) -> bool {
        self.panes.len() > 1
    }

    /// A pane beside the first, opened at `to`, or at home if that can't be
    /// read (the reason stays, as an error).
    fn add_pane(&mut self, to: &Location) {
        let mut pane = self.panes[0].sibling(Thumbnailer::new(self.thumbnails.clone()));
        if !pane.go_to(to, false) {
            let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
            pane.open_dir(&home, false);
        }
        self.panes.push(pane);
    }

    /// F3: split, the new pane on the active one's folder, the active one
    /// staying active; or back to one pane, the active one. Never while
    /// picking or saving.
    fn toggle_split(&mut self) {
        if self.active().picking.is_some() {
            return;
        }
        if self.split() {
            let kept = self.panes.swap_remove(self.active);
            self.panes = vec![kept];
            self.active = 0;
        } else {
            let here = self.active().here();
            self.add_pane(&here);
        }
    }

    /// Where the window opens: the remembered split if there is one (never
    /// while picking or saving), then the trash or `start` when asked for,
    /// in the active pane. Without a remembered split, the one pane opens on
    /// `start` or as it always has.
    fn open(&mut self, remembered: Option<&Settings>, trash: bool, start: Option<PathBuf>, choosing: bool) {
        let restored = remembered.and_then(Settings::split_panes).filter(|_| !choosing);
        if let Some((places, active)) = restored {
            let first = places[0].location();
            if !self.panes[0].go_to(&first, false) {
                let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
                self.panes[0].open_dir(&home, false);
            }
            self.add_pane(&places[1].location());
            self.active = active;
        }
        // The trash, when asked for. Where it can't be listed, the error
        // shows over the remembered folder, or the home folder.
        let pane = self.active_mut();
        let in_trash = trash && !choosing && pane.open_trash(false);
        if !in_trash && (restored.is_none() || start.is_some()) {
            pane.start_at(start, choosing);
        }
    }

    /// What's remembered of the window as it is now.
    fn snapshot(&self) -> Settings {
        let first = &self.panes[0];
        let views = first.layouts.as_ref().map(|layouts| layouts.borrow().clone()).unwrap_or_default();
        let kept = Settings {
            views,
            size: first.size,
            metadata_folded: self.inspector.meta_folded,
            places: self.places.kept().map(<[Remembered]>::to_vec),
            places_folded: self.folded.places,
            elsewhere_folded: self.folded.elsewhere,
            tags_folded: self.folded.tags,
            other: self.saved.as_ref().map(|saved| saved.other.clone()).unwrap_or_default(),
            ..Settings::default()
        };
        if !self.split() {
            return kept;
        }
        let panes = self
            .panes
            .iter()
            .map(|pane| if pane.in_trash { Remembered::Trash } else { Remembered::Folder(pane.dir.clone()) })
            .collect();
        Settings { split: true, panes, active: self.active, ..kept }
    }

    /// Browsing: the remembered folders' views and the picture size, before
    /// anything opens.
    fn recall(&mut self, remembered: Option<&Settings>) {
        let pane = &mut self.panes[0];
        pane.layouts =
            Some(Rc::new(RefCell::new(remembered.map(|settings| settings.views.clone()).unwrap_or_default())));
        if let Some(settings) = remembered {
            pane.size = settings.size.clamp(*SIZES.start(), *SIZES.end());
            self.inspector.meta_folded = settings.metadata_folded;
            self.folded = Folded {
                places: settings.places_folded,
                elsewhere: settings.elsewhere_folded,
                tags: settings.tags_folded,
            };
        }
        self.keep_places(remembered.and_then(|settings| settings.places.clone()));
    }

    /// The places `files.json` kept, in every pane. The pickers show them
    /// too, though they don't change them.
    fn keep_places(&mut self, kept: Option<Vec<Remembered>>) {
        self.places.keep(kept);
        self.spread_places();
    }

    /// The places as they are now, in every pane's sidebar.
    fn spread_places(&mut self) {
        let shown = self.places.shown();
        for pane in &mut self.panes {
            pane.places.clone_from(&shown);
            pane.stale = true;
        }
    }

    /// The places are changed only while browsing.
    fn arranging(&self) -> bool {
        self.active().picking.is_none()
    }

    /// The folder "Add to Places" adds from a folder's menu, in the active
    /// pane: the one selected folder, or with nothing selected the open
    /// folder; not one that's a place already.
    fn place_target(&self) -> Option<PathBuf> {
        let pane = self.active();
        if !self.arranging() || !pane.in_folder() {
            return None;
        }
        let target = match pane.selection.len() {
            0 => pane.dir.clone(),
            1 => pane.single_selection().filter(|path| pane.entry(path).is_some_and(|entry| entry.dir))?,
            _ => return None,
        };
        (!self.places.has(&target)).then_some(target)
    }

    /// `dir` added to the places, said in the bottom bar (the section may
    /// be folded away).
    fn add_place(&mut self, dir: &Path) {
        if !self.arranging() {
            return;
        }
        let name = self.places.name(&Location::Folder(dir.to_owned()));
        let note = if self.places.add(dir) {
            self.spread_places();
            format!("added {name} to Places")
        } else {
            format!("{name} is in Places already")
        };
        self.active_mut().note = note;
    }

    /// "Add to Places" in a folder's menu.
    fn add_chosen_place(&mut self) {
        if let Some(dir) = self.place_target() {
            self.add_place(&dir);
        }
    }

    /// "Add to Places" on step `index` of pane `pane`'s path.
    fn add_crumb_place(&mut self, pane: usize, index: usize) {
        let Some(browser) = self.panes.get(pane).filter(|browser| browser.in_folder()) else { return };
        if let Some((_, dir)) = browser.crumbs().into_iter().nth(index) {
            self.add_place(&dir);
        }
    }

    /// "Remove from Places" on the place at `index`.
    fn remove_place(&mut self, index: usize) {
        if self.arranging() && self.places.remove(index) {
            self.spread_places();
        }
    }

    /// The place at `from` dragged to `to` in the list.
    fn move_place(&mut self, from: usize, to: usize) {
        if self.arranging() && self.places.reorder(from, to) {
            self.spread_places();
        }
    }

    /// "Restore default places" on the PLACES heading.
    fn restore_places(&mut self) {
        if self.arranging() {
            self.places.restore();
            self.spread_places();
        }
    }

    /// A sidebar heading clicked: its section folded or unfolded.
    fn toggle_section(&mut self, section: &str) {
        let folded = match section {
            "places" => &mut self.folded.places,
            "elsewhere" => &mut self.folded.elsewhere,
            "tags" => &mut self.folded.tags,
            _ => return,
        };
        *folded = !*folded;
    }

    /// The slider: every pane's grid, at once.
    fn set_size(&mut self, size: u32) {
        for pane in &mut self.panes {
            pane.size = size.clamp(*SIZES.start(), *SIZES.end());
            pane.request_thumbnails();
        }
    }

    /// A large view was read: to the pane showing it.
    fn view_done(&mut self, view: View) {
        if let Some(pane) = self.panes.iter_mut().find(|pane| pane.viewing.as_ref() == Some(&view.0)) {
            pane.view_done(view);
        }
    }

    /// Writes down the split and where the panes are, when that changed.
    /// Failing to is no reason to stop browsing, so it's quiet.
    fn remember(&mut self) {
        let Some(path) = &self.settings else { return };
        let now = self.snapshot();
        if self.saved.as_ref() != Some(&now) && now.save(path).is_ok() {
            self.saved = Some(now);
        }
    }

    /// The poll: the tags first, when followed, so a tag view gathers what
    /// they say now; then every pane. True when the tag list changed or any
    /// pane read its folder (or tag) again.
    fn follow_disk(&mut self) -> bool {
        let listed = self.follow_tags && self.tagged.borrow_mut().refresh();
        let assigned = self.roles.borrow_mut().refresh();
        if assigned {
            self.restyle();
        }
        let changed = self.panes.iter_mut().fold(false, |any, pane| pane.follow_disk() | any);
        if changed {
            self.inspector.forget();
        }
        changed || listed || assigned
    }

    /// `io.json` changed: every pane's rows and places are made again, with
    /// the badges as they are now.
    fn restyle(&mut self) {
        for pane in &mut self.panes {
            pane.stale = true;
        }
    }

    /// The folder "Use as … for ▸" is for, in the active pane: the one
    /// selected folder, or with nothing selected the open folder; a folder
    /// of your own, browsing, in a folder (not the trash or a tag view).
    fn io_target(&self) -> Option<PathBuf> {
        let pane = self.active();
        if pane.picking.is_some() || !pane.in_folder() {
            return None;
        }
        let target = match pane.selection.len() {
            0 => pane.dir.clone(),
            1 => pane.single_selection().filter(|path| pane.entry(path).is_some_and(|entry| entry.dir))?,
            _ => return None,
        };
        self.roles.borrow().own(&target).then_some(target)
    }

    /// The apps "Use as input (or output) for ▸" lists, as it opens.
    fn app_items(&self, role: Role) -> Vec<ZMenuItem> {
        self.io_target().map(|dir| self.roles.borrow().apps(&dir, role)).unwrap_or_default()
    }

    /// An app chosen there: its input (or output) is now the target folder,
    /// and the badges move at once.
    fn use_as(&mut self, role: Role, slug: &str) {
        let Some(dir) = self.io_target() else { return };
        let set = self.roles.borrow_mut().set(slug, role, dir);
        match set {
            Ok(()) => self.restyle(),
            Err(err) => self.active_mut().error = err,
        }
    }

    /// A folder in the sidebar's section of app folders outside `~/Zyme`,
    /// opened in the active pane.
    fn go_elsewhere(&mut self, index: usize) {
        if let Some(dir) = self.elsewhere.get(index).cloned() {
            self.active_mut().open_dir(&dir, true);
        }
    }

    /// The tags edited: tag views gather again, keeping their selection
    /// where it's still there.
    fn regather(&mut self) {
        for pane in &mut self.panes {
            if pane.tag.is_some() {
                pane.reload(None);
            }
        }
    }

    /// The inspector's "show in folder": from a tag view, the one selected
    /// picture's own folder, with it selected.
    fn show_in_folder(&mut self) {
        let pane = self.active_mut();
        if pane.tag.is_none() {
            return;
        }
        let Some(path) = pane.single_selection() else { return };
        if let Some(dir) = path.parent()
            && pane.open_dir(dir, true)
        {
            pane.select_only(path);
        }
    }

    /// The info button and I: the inspector shown or hidden from now on.
    fn toggle_inspector(&mut self) {
        self.inspector.toggle(&self.panes[self.active]);
    }

    /// The inspector's METADATA heading: folded or unfolded, from now on.
    fn toggle_metadata(&mut self) {
        self.inspector.toggle_metadata();
    }

    /// A tag typed in the inspector, for the active pane's selected pictures.
    fn add_tag(&mut self, typed: &str) {
        self.inspector.add_tag(&mut self.panes[self.active], typed);
        self.regather();
    }

    fn remove_tag(&mut self, tag: &str) {
        self.inspector.remove_tag(&mut self.panes[self.active], tag);
        self.regather();
    }

    /// The inspector's pull button, into the active pane's folder.
    fn start_pull(&mut self, typed: &str) {
        self.pull.start(&mut self.panes[self.active], typed, false);
    }

    /// Yes to the bottom bar's question: a pull into a hidden folder starts
    /// here, anything else is the active pane's.
    fn confirmed(&mut self) {
        let pane = &mut self.panes[self.active];
        match pane.asking.take() {
            Some(Ask::Pull(count)) => self.pull.start(pane, &count.to_string(), true),
            asked => {
                pane.asking = asked;
                pane.confirmed();
            }
        }
    }

    /// What the pull's thread reported: a picture that landed shows at once
    /// in every pane on its folder, a failure in the active pane's bottom
    /// bar.
    fn pull_event(&mut self, event: zyme_files::pull::Event) {
        match self.pull.event(event, &self.tagged) {
            Ok(Some(dir)) => {
                for pane in &mut self.panes {
                    if pane.in_folder() && pane.dir == dir {
                        pane.follow_disk();
                    }
                }
            }
            Ok(None) => {}
            Err(err) => self.active_mut().error = err,
        }
    }

    /// What a drop in pane `pane` on target `kind` number `index` means, for
    /// what the active pane is dragging (a drag starts with a press, which
    /// makes its pane the active one). Places belong to no pane.
    fn drop_onto(
        &mut self,
        pane: usize,
        kind: &str,
        index: usize,
        paths: Vec<PathBuf>,
        how: Paste,
    ) -> Option<Transfer> {
        // The PLACES heading adds the folders among them; nothing moves.
        if kind == "places" {
            for dir in paths.iter().filter_map(|path| places::placeable(path)) {
                self.add_place(&dir);
            }
            return None;
        }
        let target = if kind == "place" { self.active } else { pane };
        let landing = self.panes.get(target)?.landing(kind, index)?;
        self.active_mut().drop_onto(paths, landing, how)
    }

    /// A copy or move started in pane `source` finished: `done` tells that
    /// pane, and the other one reads its folder again, with what landed
    /// selected if it landed there.
    fn finished(
        &mut self,
        source: usize,
        result: Result<Pasted, String>,
        done: impl FnOnce(&mut Browser, Result<Pasted, String>),
    ) {
        let landed = result.as_ref().map(|pasted| pasted.landed.as_slice()).unwrap_or_default();
        for (index, pane) in self.panes.iter_mut().enumerate() {
            if index == source {
                continue;
            }
            let here = pane.in_folder() && landed.first().and_then(|path| path.parent()) == Some(pane.dir.as_path());
            pane.reload(here.then(|| landed.to_vec()));
        }
        if let Some(pane) = self.panes.get_mut(source) {
            done(pane, result);
        }
    }

    /// Pushes every pane to the window, then the rest of it from the active
    /// one.
    fn present(&mut self, app: &App) {
        app.set_split(self.split());
        app.set_active_pane(self.active as i32);
        for (slot, pane) in self.panes.iter_mut().enumerate() {
            pane.present_pane(app, slot);
        }
        if !self.split() {
            app.set_second_rows(ModelRc::default());
            app.set_second_crumbs(ModelRc::default());
        }
        self.inspector.present(app, &mut self.panes[self.active]);
        self.pull.present(app, &self.panes[self.active]);
        self.active_mut().present_window(app);
        // TAGS: every tag in ~/Zyme's tree, the active pane's marked.
        let current = self.active().tag.as_deref();
        let rows: Vec<TagRow> = if self.follow_tags {
            self.tagged
                .borrow()
                .listed()
                .iter()
                .map(|listed| TagRow {
                    name: listed.name.as_str().into(),
                    count: listed.count.to_string().into(),
                    current: current.is_some_and(|tag| zyme_files::tags::same(tag, &listed.name)),
                })
                .collect()
        } else {
            Vec::new()
        };
        if !self.tag_rows.iter().eq(rows.iter().cloned()) {
            self.tag_rows.set_vec(rows);
        }
        app.set_tags(ModelRc::from(Rc::clone(&self.tag_rows)));
        self.present_roles(app);
        app.set_places_open(!self.folded.places);
        app.set_elsewhere_open(!self.folded.elsewhere);
        app.set_tags_open(!self.folded.tags);
        app.set_can_add_place(self.place_target().is_some());
        app.set_places_default(self.places.is_default());
    }

    /// The badges' menus, the inspector's input and output with nothing
    /// selected, and the sidebar's app folders outside `~/Zyme`.
    fn present_roles(&mut self, app: &App) {
        let target = self.io_target();
        let roles = self.roles.borrow();
        app.set_io_menu(target.is_some());
        app.set_has_apps(roles.has_apps(Role::Output));
        app.set_has_input_apps(roles.has_apps(Role::Input));
        let here = target.filter(|_| self.active().selection.is_empty());
        app.set_info_io(here.is_some());
        let (inputs, outputs) =
            here.map(|dir| (roles.said(&dir, Role::Input), roles.said(&dir, Role::Output))).unwrap_or_default();
        app.set_info_inputs(inputs.into());
        app.set_info_outputs(outputs.into());
        let elsewhere = roles.elsewhere();
        let pane = self.active();
        let rows: Vec<Place> = elsewhere
            .iter()
            .map(|dir| Place {
                name: dir
                    .file_name()
                    .map_or_else(|| dir.display().to_string(), |name| name.to_string_lossy().into_owned())
                    .into(),
                current: pane.in_folder() && pane.dir == *dir,
                accepts: false,
                trash: false,
                gone: false,
                inputs: roles.said(dir, Role::Input).into(),
                outputs: roles.said(dir, Role::Output).into(),
            })
            .collect();
        drop(roles);
        self.elsewhere = elsewhere;
        if !self.elsewhere_rows.iter().eq(rows.iter().cloned()) {
            self.elsewhere_rows.set_vec(rows);
        }
        app.set_elsewhere(ModelRc::from(Rc::clone(&self.elsewhere_rows)));
    }
}

/// The window and its panes, for the callbacks to share.
#[derive(Clone)]
struct Ctx {
    app: slint::Weak<App>,
    panes: Rc<RefCell<Panes>>,
    /// What's on screen in each pane, when the window said so while the
    /// panes were busy: taken up by the next action.
    on_screen: Rc<Cell<OnScreen>>,
    /// Each pane's picture box, likewise.
    fitted: Rc<Cell<Fitted>>,
}

impl Ctx {
    fn new(app: &App, panes: Panes) -> Self {
        Ctx { app: app.as_weak(), panes: Rc::new(RefCell::new(panes)), on_screen: Rc::default(), fitted: Rc::default() }
    }

    /// Runs one action on the panes. The last notes and errors go as it
    /// starts: the next action is what supersedes a message.
    fn with(&self, action: impl FnOnce(&mut Panes)) {
        let Some(app) = self.app.upgrade() else { return };
        let mut panes = self.panes.borrow_mut();
        for pane in &mut panes.panes {
            pane.note.clear();
            pane.error.clear();
        }
        action(&mut panes);
        for (pane, said) in panes.panes.iter_mut().zip(self.on_screen.take()) {
            if let Some((first, end)) = said {
                pane.set_visible(first, end);
            }
        }
        for (pane, said) in panes.panes.iter_mut().zip(self.fitted.take()) {
            if let Some((width, height)) = said {
                pane.fitted(width, height);
            }
        }
        panes.present(&app);
        panes.remember();
    }

    /// The window says which items pane `pane` has on screen, as it scrolls
    /// or resizes. Not an action: messages stay, and the window is only told
    /// when the rows moved.
    fn shown_on_screen(&self, pane: usize, first: usize, end: usize) {
        let Some(app) = self.app.upgrade() else { return };
        let Ok(mut panes) = self.panes.try_borrow_mut() else {
            let mut said = self.on_screen.get();
            if let Some(slot) = said.get_mut(pane) {
                *slot = Some((first, end));
            }
            self.on_screen.set(said);
            return;
        };
        if let Some(browser) = panes.panes.get_mut(pane)
            && browser.set_visible(first, end)
        {
            browser.present_pane(&app, pane);
        }
    }

    /// The window laid pane `pane`'s grid pictures out at `width` by
    /// `height`, as the slider or the window moved. Not an action either.
    fn picture_fitted(&self, pane: usize, width: f32, height: f32) {
        let Ok(mut panes) = self.panes.try_borrow_mut() else {
            let mut said = self.fitted.get();
            if let Some(slot) = said.get_mut(pane) {
                *slot = Some((width, height));
            }
            self.fitted.set(said);
            return;
        };
        if let Some(browser) = panes.panes.get_mut(pane) {
            browser.fitted(width, height);
        }
    }

    /// Runs one action on the active pane.
    fn act(&self, action: impl FnOnce(&mut Browser)) {
        self.with(|panes| action(panes.active_mut()));
    }

    /// Pane `pane` was pressed: it becomes the active one. Not an action,
    /// so messages stay; a name being typed in the prompt is kept with the
    /// pane it's for.
    fn focus(&self, pane: usize) {
        let Some(app) = self.app.upgrade() else { return };
        let mut panes = self.panes.borrow_mut();
        if pane == panes.active || pane >= panes.panes.len() {
            return;
        }
        let leaving = panes.active_mut();
        if leaving.prompt != Prompt::Closed {
            leaving.prompt_text = app.get_prompt_text().into();
        }
        panes.active = pane;
        panes.present(&app);
        panes.remember();
    }

    /// Pastes what's on the shared clipboard into the active pane's folder.
    fn paste(&self) {
        let mut job = None;
        self.with(|panes| {
            let source = panes.active;
            let b = panes.active_mut();
            if b.busy || !b.in_folder() {
                return;
            }
            if let Some(clip) = b.clipboard.read() {
                b.busy = true;
                let how = clip.how;
                b.note =
                    format!("{} {}…", if how == Paste::Copy { "copying" } else { "moving" }, count(clip.paths.len()));
                job = Some((source, b.clipboard.clone(), clip, b.dir.clone()));
            }
        });
        let Some((source, board, clip, dest)) = job else { return };
        let how = clip.how;
        self.off_thread(source, move || clipboard::paste(&board, &clip, &dest), move |b, result| b.pasted(result, how));
    }

    /// A drag let go in pane `pane` on drop target `kind` number `index`,
    /// carrying `data`, with Ctrl (`copy`) or not.
    fn dropped(&self, pane: usize, kind: &str, index: usize, data: &DataTransfer, copy: bool) {
        let paths: Vec<PathBuf> =
            data.file_paths().map(|paths| paths.map(Path::to_owned).collect()).unwrap_or_default();
        let how = if copy { Paste::Copy } else { Paste::Move };
        let mut job = None;
        self.with(|panes| {
            job = panes.drop_onto(pane, kind, index, paths, how).map(|transfer| (panes.active, transfer))
        });
        let Some((source, transfer)) = job else { return };
        let dest = transfer.dest.clone();
        self.off_thread(source, move || transfer.run(), move |b, result| b.transferred(result, how, &dest));
    }

    /// Copying can take a while, so it runs on its own thread and reports
    /// back to this one, as an action, to the pane it started in.
    fn off_thread(
        &self,
        source: usize,
        work: impl FnOnce() -> Result<Pasted, String> + Send + 'static,
        done: impl FnOnce(&mut Browser, Result<Pasted, String>) + 'static,
    ) {
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = send.send(work());
        });
        let ctx = self.clone();
        let waiting = slint::spawn_local(async move {
            let result = receive.await.unwrap_or_else(|_| Err("the copy stopped partway".to_owned()));
            ctx.with(|panes| panes.finished(source, result, done));
        });
        if let Err(err) = waiting {
            self.with(|panes| panes.finished(source, Err(err.to_string()), |b, result| b.pasted(result, Paste::Copy)));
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
    let (pictures, mut views) = futures_channel::mpsc::unbounded();
    // `~/Zyme` heads the places, is where browsing starts and is every
    // app's default input, so it's made here, as `zyme-session` does at login.
    if !choosing
        && let Some(zyme) = zyme_io::default_input()
        && let Err(err) = std::fs::create_dir_all(&zyme)
    {
        eprintln!("zyme-files: can't make {}: {err}", zyme.display());
    }
    let mut browser = Browser::new(picking, Thumbnailer::new(send.clone()));
    browser.scale = app.window().scale_factor();
    // The large view is for browsing; the pickers stay as they were.
    if !choosing {
        browser.pictures = Some(pictures);
        browser.look = true;
    }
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
        let kind =
            options.kind.clone().unwrap_or_else(|| if options.folder { "folder".to_owned() } else { String::new() });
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

    let mut panes = Panes::new(browser, send);
    // The split is remembered only for browsing, and only browsing has TAGS
    // and Pull.
    panes.settings = Settings::path().filter(|_| !choosing);
    let (pulls, mut pulled) = futures_channel::mpsc::unbounded();
    let (metadata, mut read_metadata) = futures_channel::mpsc::unbounded();
    if !choosing {
        panes.inspector.metadata = Some(metadata);
        panes.follow_tags = true;
        panes.tagged.borrow_mut().refresh();
        panes.pull.send = Some(pulls);
        // io.json, followed on the tick: badges, menus, the sidebar's app
        // folders outside ~/Zyme.
        panes.roles.borrow_mut().watch = zyme_io::Config::open().map(Watch::new);
    }
    let remembered = panes.settings.as_deref().and_then(Settings::load);
    if choosing {
        // The pickers show the person's places, but change nothing.
        let stored = Settings::path().as_deref().and_then(Settings::load);
        panes.keep_places(stored.and_then(|settings| settings.places));
    } else {
        panes.recall(remembered.as_ref());
    }
    panes.open(remembered.as_ref(), options.trash, options.start, choosing);
    panes.saved = remembered;
    panes.present(&app);

    let ctx = Ctx::new(&app, panes);
    wire(&app, &ctx);

    // Pictures read for the large view arrive here, for the pane showing
    // them. Not actions: messages stay, but a failure to read one is said.
    let showing = ctx.clone();
    slint::spawn_local(async move {
        while let Some(view) = std::future::poll_fn(|cx| Pin::new(&mut views).poll_next(cx)).await {
            let Some(app) = showing.app.upgrade() else { return };
            let mut panes = showing.panes.borrow_mut();
            panes.view_done(view);
            panes.present(&app);
        }
    })
    .map_err(|err| slint::PlatformError::Other(err.to_string()))?;

    // What a pull's thread reports arrives here. Not actions: messages stay,
    // but a failure is said.
    let pulling = ctx.clone();
    slint::spawn_local(async move {
        while let Some(event) = std::future::poll_fn(|cx| Pin::new(&mut pulled).poll_next(cx)).await {
            let Some(app) = pulling.app.upgrade() else { return };
            let mut panes = pulling.panes.borrow_mut();
            panes.pull_event(event);
            // A prompt's text lives in the window while it's typed.
            let active = panes.active_mut();
            if active.prompt != Prompt::Closed {
                active.prompt_text = app.get_prompt_text().into();
            }
            panes.present(&app);
        }
    })
    .map_err(|err| slint::PlatformError::Other(err.to_string()))?;

    // A picture's metadata, read on a thread of its own, arrives here for
    // the inspector. Not an action: messages stay.
    let reading = ctx.clone();
    slint::spawn_local(async move {
        while let Some(read) = std::future::poll_fn(|cx| Pin::new(&mut read_metadata).poll_next(cx)).await {
            let Some(app) = reading.app.upgrade() else { return };
            reading.panes.borrow_mut().inspector.metadata_done(read, &app);
        }
    })
    .map_err(|err| slint::PlatformError::Other(err.to_string()))?;

    // Thumbnails arrive from the workers here, on the UI thread, for every
    // pane (each takes those of files it has) and the inspector. They update
    // their rows directly: they aren't actions, so they leave messages be.
    let thumbnailed = ctx.clone();
    slint::spawn_local(async move {
        while let Some(done) = std::future::poll_fn(|cx| Pin::new(&mut thumbnails).poll_next(cx)).await {
            let Some(app) = thumbnailed.app.upgrade() else { return };
            let mut panes = thumbnailed.panes.borrow_mut();
            for pane in &mut panes.panes {
                pane.thumbnail_done(&done);
            }
            panes.inspector.thumbnail_done(&done, &app);
        }
    })
    .map_err(|err| slint::PlatformError::Other(err.to_string()))?;

    // Once a second: a cut or copy made in another Zyme process (Paste
    // follows it), and each pane's folder changing on disk. Neither is an
    // action, so messages stay.
    let watch = Timer::default();
    let watching = ctx.clone();
    watch.start(TimerMode::Repeated, std::time::Duration::from_secs(1), move || {
        let (Some(app), Ok(mut panes)) = (watching.app.upgrade(), watching.panes.try_borrow_mut()) else { return };
        // Not mid-drag: rebuilding the rows would drop the drag with them.
        if app.global::<Drops>().get_active() {
            return;
        }
        if panes.follow_disk() {
            // A prompt's text lives in the window while it's typed: kept, so
            // presenting doesn't put back what it said when it opened.
            let active = panes.active_mut();
            if active.prompt != Prompt::Closed {
                active.prompt_text = app.get_prompt_text().into();
            }
            panes.present(&app);
        } else {
            app.set_can_paste(panes.active().can_paste());
        }
    });

    app.run()?;

    // The picture size is written on the way out, not on every slider step.
    ctx.panes.borrow_mut().remember();
    let picked = ctx.panes.borrow_mut().active_mut().picked.take();
    if !choosing {
        return Ok(ExitCode::SUCCESS);
    }
    let Some(path) = picked else { return Ok(ExitCode::FAILURE) };
    let mut out = std::io::stdout().lock();
    let printed =
        out.write_all(path_bytes(&path).as_ref()).and_then(|()| out.write_all(b"\n")).and_then(|()| out.flush());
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
            if !b.in_folder() {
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
    app.on_band_begin(move |keep| c.act(|b| b.begin_band(keep)));
    let c = ctx.clone();
    app.on_band(move |c0, r0, c1, r1, columns| c.act(|b| b.band((c0, r0), (c1, r1), columns)));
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
    app.on_ask_confirmed(move || c.with(Panes::confirmed));
    let c = ctx.clone();
    app.on_ask_cancelled(move || c.act(|b| b.asking = None));
    let c = ctx.clone();
    app.on_copy(move || c.act(|b| b.clip(Paste::Copy)));
    let c = ctx.clone();
    app.on_cut(move || c.act(|b| b.clip(Paste::Move)));
    let c = ctx.clone();
    app.on_paste(move || c.paste());
    let c = ctx.clone();
    app.on_view_changed(move |grid| c.act(|b| b.set_layout(grid)));
    let c = ctx.clone();
    app.on_size_changed(move |size| {
        if let Ok(mut panes) = c.panes.try_borrow_mut() {
            panes.set_size(size.round() as u32);
        }
    });
    let c = ctx.clone();
    app.on_fitted(move |pane, width, height| {
        if let Ok(pane) = usize::try_from(pane) {
            c.picture_fitted(pane, width, height);
        }
    });
    let c = ctx.clone();
    app.on_on_screen(move |pane, first, end| {
        if let (Ok(pane), Ok(first), Ok(end)) =
            (usize::try_from(pane), usize::try_from(first.max(0)), usize::try_from(end.max(0)))
        {
            c.shown_on_screen(pane, first, end);
        }
    });
    let c = ctx.clone();
    app.on_view_open(move || c.act(Browser::view_cursor));
    let c = ctx.clone();
    app.on_view_step(move |delta| c.act(|b| b.view_step(delta > 0)));
    let c = ctx.clone();
    app.on_close_view(move || c.act(Browser::close_view));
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
    let c = ctx.clone();
    app.on_toggle_split(move || c.with(Panes::toggle_split));
    let c = ctx.clone();
    app.on_toggle_inspector(move || c.with(Panes::toggle_inspector));
    let c = ctx.clone();
    app.on_toggle_meta(move || c.with(Panes::toggle_metadata));
    let c = ctx.clone();
    app.on_add_tag(move |typed| c.with(|panes| panes.add_tag(&typed)));
    let c = ctx.clone();
    app.on_remove_tag(move |tag| c.with(|panes| panes.remove_tag(&tag)));
    let c = ctx.clone();
    app.on_open_tag(move |tag| c.act(|b| _ = b.open_tag(&tag, true)));
    let c = ctx.clone();
    app.on_show_in_folder(move || c.with(Panes::show_in_folder));
    let c = ctx.clone();
    app.on_pull(move |typed| {
        c.with(|panes| panes.start_pull(&typed));
        // The field shows the number it pulled, brought into range.
        if let Some(app) = c.app.upgrade() {
            app.set_info_pull_count(c.panes.borrow().pull.count.to_string().into());
        }
    });
    let c = ctx.clone();
    app.on_cancel_pull(move || c.with(|panes| panes.pull.cancel()));
    // The app list for "Use as … for ▸", asked for as it opens. Not an
    // action: it changes nothing.
    let c = ctx.clone();
    app.on_app_menu(move |name| {
        if let Some(app) = c.app.upgrade() {
            let items = c.panes.borrow().app_items(roles::role(&name));
            app.set_app_items(ModelRc::from(Rc::new(VecModel::from(items))));
        }
    });
    let c = ctx.clone();
    app.on_use_as(move |name, slug| c.with(|panes| panes.use_as(roles::role(&name), &slug)));
    let c = ctx.clone();
    app.on_toggle_section(move |section| c.with(|panes| panes.toggle_section(&section)));
    let c = ctx.clone();
    app.on_add_place(move || c.with(Panes::add_chosen_place));
    let c = ctx.clone();
    app.on_add_crumb_place(move |pane, index| {
        if let (Ok(pane), Ok(index)) = (usize::try_from(pane), usize::try_from(index)) {
            c.with(|panes| panes.add_crumb_place(pane, index));
        }
    });
    let c = ctx.clone();
    app.on_remove_place(move |index| {
        if let Ok(index) = usize::try_from(index) {
            c.with(|panes| panes.remove_place(index));
        }
    });
    let c = ctx.clone();
    app.on_move_place(move |from, to| {
        if let (Ok(from), Ok(to)) = (usize::try_from(from), usize::try_from(to)) {
            c.with(|panes| panes.move_place(from, to));
        }
    });
    let c = ctx.clone();
    app.on_restore_places(move || c.with(Panes::restore_places));
    let c = ctx.clone();
    app.on_go_elsewhere(move |index| {
        if let Ok(index) = usize::try_from(index) {
            c.with(|panes| panes.go_elsewhere(index));
        }
    });
    let c = ctx.clone();
    app.on_pane_touched(move |pane| {
        if let Ok(pane) = usize::try_from(pane) {
            c.focus(pane);
        }
    });
    let c = ctx.clone();
    app.on_switch_pane(move || {
        let other = 1 - c.panes.borrow().active.min(1);
        c.focus(other);
    });
    let drops = app.global::<Drops>();
    drops.on_carries_files(|data| data.has_file_paths());
    let c = ctx.clone();
    drops.on_dropped(move |pane, kind, index, data, copy| {
        if let (Ok(pane), Ok(index)) = (usize::try_from(pane), usize::try_from(index)) {
            c.dropped(pane, &kind, index, &data, copy);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    use i_slint_backend_testing::ElementHandle;
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::{LogicalPosition, LogicalSize};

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
        browser.thumbs.insert(dir.join("a.png"), (thumbs::Size::Normal, Image::default()));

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
            let index = browser.shown.iter().position(|&i| {
                browser.entries[i].name == name && browser.trashed[&browser.entries[i].path].original_parent == dir
            });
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

    /// A folder of scratch files under the temp dir, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(test: &str, files: &[&str], folders: &[&str]) -> Self {
            let dir = std::env::temp_dir().join(format!("zyme-files-{test}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch");
            for folder in folders {
                fs::create_dir_all(dir.join(folder)).expect("folder");
            }
            for file in files {
                fs::write(dir.join(file), *file).expect("file");
            }
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn zyme_heads_the_places_and_browsing_starts_there() {
        let scratch = Scratch::new("zyme-place", &["a.png"], &["Zyme"]);
        let zyme = scratch.0.join("Zyme");
        let listed = places(Some(&zyme), true);
        assert_eq!(listed[0], ("Zyme".to_owned(), Location::Folder(zyme.clone())));
        if let Some(home) = dirs::home_dir() {
            assert_eq!(listed[1], ("Home".to_owned(), Location::Folder(home)), "home under it");
        }
        // Not offered when it isn't there.
        let gone = scratch.0.join("gone");
        assert!(!places(Some(&gone), true).iter().any(|(name, _)| name == "Zyme"));

        // Browsing with no path opens on it; a path still wins; a picker
        // keeps to Pictures (or home).
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut browser = Browser::new(None, Thumbnailer::new(send.clone()));
        browser.zyme = Some(zyme.clone());
        browser.start_at(None, false);
        assert_eq!(browser.dir, zyme);
        browser.start_at(Some(scratch.0.join("a.png")), false);
        assert_eq!(browser.dir, scratch.0);
        let mut picker = Browser::new(Some(Pick::Folder), Thumbnailer::new(send));
        picker.zyme = Some(zyme.clone());
        picker.start_at(None, true);
        assert_ne!(picker.dir, zyme);

        // Gone, browsing falls back to home.
        browser.zyme = Some(gone);
        browser.start_at(None, false);
        assert_eq!(Some(browser.dir.clone()), dirs::home_dir());
    }

    fn index_named(browser: &Browser, name: &str) -> usize {
        browser.shown.iter().position(|&i| browser.entries[i].name == name).expect("shown")
    }

    /// A drop is done the way the window does it, without the thread.
    fn drop_now(browser: &mut Browser, paths: Vec<PathBuf>, landing: Landing, how: Paste) -> bool {
        let Some(transfer) = browser.drop_onto(paths, landing, how) else { return false };
        assert!(browser.busy, "busy while it runs");
        let result = transfer.run();
        browser.transferred(result, how, &transfer.dest);
        true
    }

    #[test]
    fn drops_move_into_folders_places_and_the_path_and_ctrl_copies() {
        let scratch = Scratch::new(
            "drops",
            &["pics/a.png", "pics/b.png", "pics/c.png", "pics/d.png", "pics/sub/a.png"],
            &["pics/sub", "desk"],
        );
        let (root, pics, desk) = (scratch.0.clone(), scratch.0.join("pics"), scratch.0.join("desk"));
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut browser = Browser::new(None, Thumbnailer::new(send));
        browser.places =
            vec![("Desktop".to_owned(), Location::Folder(desk.clone())), ("Trash".to_owned(), Location::Trash)];
        assert!(browser.open_dir(&pics, false));

        // What each target stands for: a folder row (not a file), a place, a
        // step of the path above this one.
        let sub = index_named(&browser, "sub");
        assert_eq!(browser.landing("row", sub), Some(Landing::Folder(pics.join("sub"))));
        assert_eq!(browser.landing("row", index_named(&browser, "a.png")), None);
        assert_eq!(browser.landing("place", 0), Some(Landing::Folder(desk.clone())));
        assert_eq!(browser.landing("place", 1), Some(Landing::Trash));
        let crumbs = browser.crumbs();
        let parent = crumbs.len() - 2;
        assert_eq!(browser.landing("crumb", parent), Some(Landing::Folder(root.clone())));
        assert!(crumbs[parent].0.accepts && !crumbs[parent + 1].0.accepts, "only folders above this one take drops");

        // Onto a subfolder: moved, under a free name, never over what's there.
        assert!(drop_now(&mut browser, vec![pics.join("a.png")], Landing::Folder(pics.join("sub")), Paste::Move));
        assert!(!pics.join("a.png").exists());
        assert_eq!(fs::read_to_string(pics.join("sub/a 2.png")).expect("moved"), "pics/a.png");
        assert_eq!(fs::read_to_string(pics.join("sub/a.png")).expect("kept"), "pics/sub/a.png");
        assert_eq!(browser.note, "moved 1 item to sub");
        assert!(!browser.busy);
        assert_eq!(browser.shown.len(), 4, "the listing follows");

        // Onto the parent in the path, with Ctrl: copied.
        assert!(drop_now(&mut browser, vec![pics.join("b.png")], Landing::Folder(root.clone()), Paste::Copy));
        assert!(pics.join("b.png").exists() && root.join("b.png").exists());
        assert!(browser.note.starts_with("copied 1 item"));

        // Onto the Desktop place.
        assert!(drop_now(&mut browser, vec![pics.join("c.png")], Landing::Folder(desk.clone()), Paste::Move));
        assert!(desk.join("c.png").is_file() && !pics.join("c.png").exists());

        // A folder into itself is refused, and said.
        assert!(drop_now(&mut browser, vec![pics.join("sub")], Landing::Folder(pics.join("sub")), Paste::Move));
        assert!(browser.error.contains("inside itself"));
        browser.error.clear();

        // A move to where it already is does nothing; nor does anything while
        // a copy runs, or in the trash, or while picking.
        assert!(browser.drop_onto(vec![pics.join("b.png")], Landing::Folder(pics.clone()), Paste::Move).is_none());
        browser.busy = true;
        assert!(browser.drop_onto(vec![pics.join("b.png")], Landing::Folder(desk.clone()), Paste::Move).is_none());
        browser.busy = false;
        browser.in_trash = true;
        assert!(browser.drop_onto(vec![pics.join("b.png")], Landing::Folder(desk.clone()), Paste::Move).is_none());
        assert!(browser.crumbs().iter().all(|(crumb, _)| !crumb.accepts));
        browser.in_trash = false;
        browser.picking = Some(Pick::File(Vec::new()));
        assert!(browser.drop_onto(vec![pics.join("b.png")], Landing::Folder(desk.clone()), Paste::Move).is_none());
        assert!(pics.join("b.png").exists());
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn a_drop_on_the_trash_throws_away_even_with_ctrl() {
        scratch_trash();
        let scratch = Scratch::new("drop-trash", &["e.png"], &[]);
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut browser = Browser::new(None, Thumbnailer::new(send));
        assert!(browser.open_dir(&scratch.0, false));
        assert!(
            browser.drop_onto(vec![scratch.0.join("e.png")], Landing::Trash, Paste::Copy).is_none(),
            "done at once"
        );
        assert!(!scratch.0.join("e.png").exists());
        assert_eq!(browser.note, "moved 1 item to the trash");
        assert!(browser.shown.is_empty());
    }

    /// A drop the window asked for: in pane `pane` onto target `kind` number
    /// `index`, these paths, with Ctrl or not.
    type Asked = (i32, String, i32, Vec<PathBuf>, bool);

    /// The window, driven by the pointer: what each drag asks Rust for.
    struct Window {
        app: App,
        ctx: Ctx,
        drops: Rc<RefCell<Vec<Asked>>>,
    }

    impl Window {
        fn new(browser: Browser) -> Self {
            let app = App::new().expect("window");
            app.window().set_size(LogicalSize::new(980.0, 640.0));
            let (send, _receive) = futures_channel::mpsc::unbounded();
            let ctx = Ctx::new(&app, Panes::new(browser, send));
            ctx.panes.borrow_mut().present(&app);
            wire(&app, &ctx);
            // Drops are logged, not done: doing them needs an event loop.
            let drops = Rc::new(RefCell::new(Vec::new()));
            let log = Rc::clone(&drops);
            app.global::<Drops>().on_dropped(move |pane, kind, index, data, copy| {
                let paths = data.file_paths().map(|paths| paths.map(Path::to_owned).collect()).unwrap_or_default();
                log.borrow_mut().push((pane, kind.to_string(), index, paths, copy));
            });
            Window { app, ctx, drops }
        }

        fn centre(&self, label: &str) -> (f32, f32) {
            let element = ElementHandle::find_by_accessible_label(&self.app, label).next().expect(label);
            let (at, size) = (element.absolute_position(), element.size());
            (at.x + size.width / 2.0, at.y + size.height / 2.0)
        }

        /// Where the element labelled `label` takes a press: a list row on
        /// its name (past it is where a box starts), anything else in its
        /// middle.
        fn grip(&self, label: &str) -> (f32, f32) {
            let element = ElementHandle::find_by_accessible_label(&self.app, label).next().expect(label);
            let (at, size) = (element.absolute_position(), element.size());
            (at.x + (size.width / 2.0).min(48.0), at.y + size.height / 2.0)
        }

        /// The blank part of list row `label`, past its name.
        fn blank_of(&self, label: &str) -> (f32, f32) {
            let element = ElementHandle::find_by_accessible_label(&self.app, label).next().expect(label);
            let (at, size) = (element.absolute_position(), element.size());
            (at.x + size.width - 24.0, at.y + size.height / 2.0)
        }

        fn send(&self, event: WindowEvent) {
            self.app.window().dispatch_event(event);
        }

        fn press(&self, label: &str) {
            self.press_at(self.grip(label));
        }

        fn press_at(&self, (x, y): (f32, f32)) {
            let position = LogicalPosition::new(x, y);
            self.send(WindowEvent::PointerMoved { position });
            self.send(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        }

        fn release_at(&self, (x, y): (f32, f32)) {
            self.send(WindowEvent::PointerReleased {
                position: LogicalPosition::new(x, y),
                button: PointerEventButton::Left,
            });
        }

        fn click_with_ctrl(&self, label: &str) {
            self.send(WindowEvent::KeyPressed { text: Key::Control.into() });
            self.press(label);
            self.release_at(self.grip(label));
            self.send(WindowEvent::KeyReleased { text: Key::Control.into() });
        }

        /// Pressed at `from`, moved in steps to `to`, Ctrl held throughout
        /// if `ctrl`; let go there unless `hold`.
        fn sweep(&self, from: (f32, f32), to: (f32, f32), ctrl: bool, hold: bool) {
            // Long enough after the last press that this one isn't a double-click.
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
            if ctrl {
                self.send(WindowEvent::KeyPressed { text: Key::Control.into() });
            }
            self.press_at(from);
            for step in 1..=6u8 {
                let t = f32::from(step) / 6.0;
                let position = LogicalPosition::new(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
                self.send(WindowEvent::PointerMoved { position });
            }
            if !hold {
                self.release_at(to);
            }
            if ctrl {
                self.send(WindowEvent::KeyReleased { text: Key::Control.into() });
            }
        }

        /// A point near the bottom of the element labelled `label`, where a
        /// pane's listing is empty.
        fn low_in(&self, label: &str) -> (f32, f32) {
            let element = ElementHandle::find_by_accessible_label(&self.app, label).next().expect(label);
            let (at, size) = (element.absolute_position(), element.size());
            (at.x + size.width / 2.0, at.y + size.height - 24.0)
        }

        fn key(&self, key: Key) {
            self.send(WindowEvent::KeyPressed { text: key.into() });
            self.send(WindowEvent::KeyReleased { text: key.into() });
        }

        fn key_with_ctrl(&self, text: &str) {
            self.send(WindowEvent::KeyPressed { text: Key::Control.into() });
            self.send(WindowEvent::KeyPressed { text: text.into() });
            self.send(WindowEvent::KeyReleased { text: text.into() });
            self.send(WindowEvent::KeyReleased { text: Key::Control.into() });
        }

        /// From the press to over `label`, then let go there, Ctrl held if `ctrl`.
        fn drag_onto(&self, from: &str, label: &str, ctrl: bool) {
            self.drag_to(from, self.centre(label), ctrl);
        }

        /// From the press to `to`, then let go there, Ctrl held if `ctrl`.
        fn drag_to(&self, from: &str, to: (f32, f32), ctrl: bool) {
            let from = self.grip(from);
            for step in 1..=6u8 {
                let t = f32::from(step) / 6.0;
                if ctrl && step == 3 {
                    self.send(WindowEvent::KeyPressed { text: Key::Control.into() });
                }
                let position = LogicalPosition::new(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
                self.send(WindowEvent::PointerMoved { position });
            }
            self.send(WindowEvent::PointerReleased {
                position: LogicalPosition::new(to.0, to.1),
                button: PointerEventButton::Left,
            });
            if ctrl {
                self.send(WindowEvent::KeyReleased { text: Key::Control.into() });
            }
        }

        fn take(&self) -> Vec<Asked> {
            std::mem::take(&mut *self.drops.borrow_mut())
        }

        fn selected(&self) -> Vec<PathBuf> {
            self.ctx.panes.borrow().active().selected()
        }

        /// A key that types `text`, as I does.
        fn type_key(&self, text: &str) {
            self.send(WindowEvent::KeyPressed { text: text.into() });
            self.send(WindowEvent::KeyReleased { text: text.into() });
        }

        /// A click on `label`, long enough after the last not to be a double-click.
        fn click(&self, label: &str) {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
            self.press(label);
            self.release_at(self.grip(label));
        }
    }

    #[test]
    fn drags_in_the_window_land_on_folders_places_and_the_path() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new("drag-ui", &["work/a.png", "work/b.png"], &["work/sub", "desk"]);
        let work = scratch.0.join("work");
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut browser = Browser::new(None, Thumbnailer::new(send));
        browser.places = vec![
            ("Desktop".to_owned(), Location::Folder(scratch.0.join("desk"))),
            ("Trash".to_owned(), Location::Trash),
        ];
        assert!(browser.open_dir(&work, false));
        let sub = index_named(&browser, "sub") as i32;
        let parent = browser.crumbs().len() as i32 - 2;
        let parent_name = scratch.0.file_name().expect("name").to_string_lossy().into_owned();
        let ui = Window::new(browser);
        assert!(ui.app.get_can_drag());

        // A press on an unselected file selects it, and dragging it onto a
        // folder in the listing moves it there.
        ui.press("a.png");
        assert_eq!(ui.selected(), [work.join("a.png")]);
        ui.drag_onto("a.png", "sub", false);
        assert_eq!(ui.take(), [(0, "row".to_owned(), sub, vec![work.join("a.png")], false)]);
        assert!(!ui.app.global::<Drops>().get_active(), "the drag is over");

        // Onto the parent in the path, with Ctrl at the drop: a copy.
        ui.press("a.png");
        ui.drag_onto("a.png", &parent_name, true);
        assert_eq!(ui.take(), [(0, "crumb".to_owned(), parent, vec![work.join("a.png")], true)]);

        // Onto the Desktop place; onto the Trash, where Ctrl makes no difference.
        ui.press("a.png");
        ui.drag_onto("a.png", "Desktop", false);
        assert_eq!(ui.take(), [(0, "place".to_owned(), 0, vec![work.join("a.png")], false)]);
        ui.press("a.png");
        ui.drag_onto("a.png", "Trash", true);
        assert_eq!(ui.take(), [(0, "place".to_owned(), 1, vec![work.join("a.png")], false)]);

        // A multi-selection drags whole, by any of its items: a plain press on
        // one that's selected keeps the rest until the release.
        ui.click_with_ctrl("b.png");
        assert_eq!(ui.selected().len(), 2);
        ui.press("b.png");
        assert_eq!(ui.selected().len(), 2, "kept for the drag");
        ui.drag_onto("b.png", "sub", false);
        assert_eq!(ui.take(), [(0, "row".to_owned(), sub, vec![work.join("a.png"), work.join("b.png")], false)]);

        // A click without a drag still selects only what was clicked.
        ui.press("b.png");
        ui.release_at(ui.grip("b.png"));
        assert_eq!(ui.selected(), [work.join("b.png")]);

        // A selected folder isn't a target, nor is a file, nor where you are.
        ui.click_with_ctrl("sub");
        ui.press("b.png");
        ui.drag_onto("b.png", "sub", false);
        ui.press("b.png");
        ui.drag_onto("b.png", "a.png", false);
        let here = work.file_name().expect("name").to_string_lossy().into_owned();
        ui.press("b.png");
        ui.drag_onto("b.png", &here, false);
        assert!(ui.take().is_empty());

        // The grid drags the same way.
        ui.app.invoke_view_changed(true);
        ui.press("a.png");
        ui.drag_onto("a.png", "sub", false);
        assert_eq!(ui.take(), [(0, "row".to_owned(), sub, vec![work.join("a.png")], false)]);

        // Picking: nothing drags.
        ui.ctx.act(|b| b.picking = Some(Pick::File(Vec::new())));
        assert!(!ui.app.get_can_drag());
        ui.press("a.png");
        ui.drag_onto("a.png", "Desktop", false);
        assert!(ui.take().is_empty());
    }

    /// The sidebar's place names, as the window has them.
    fn place_names(ui: &Window) -> Vec<String> {
        ui.app.get_places().iter().map(|place| place.name.to_string()).collect()
    }

    #[test]
    fn places_fold_and_are_added_moved_removed_and_restored_surviving_a_restart() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new("places", &["work/a.png"], &["Zyme", "desk", "work/sub", "work/more"]);
        let (zyme, desk, work) = (scratch.0.join("Zyme"), scratch.0.join("desk"), scratch.0.join("work"));
        let (sub, more) = (work.join("sub"), work.join("more"));
        let defaults = vec![
            ("Zyme".to_owned(), Location::Folder(zyme.clone())),
            ("Desktop".to_owned(), Location::Folder(desk.clone())),
            ("Trash".to_owned(), Location::Trash),
        ];
        // What a newer Files might have written is kept.
        let path = scratch.0.join("config/files.json");
        fs::create_dir_all(scratch.0.join("config")).expect("config");
        fs::write(&path, r#"{"future": {"kept": true}}"#).expect("files.json");
        let ui = Window::new(browser_at(&work, defaults.clone()));
        {
            let mut panes = ui.ctx.panes.borrow_mut();
            panes.settings = Some(path.clone());
            panes.saved = Settings::load(&path);
        }
        assert_eq!(place_names(&ui), ["Zyme", "Desktop", "Trash"]);
        assert!(ui.app.get_places_default());

        // The heading folds the places away, remembered, and unfolds them.
        ui.click("fold places");
        assert!(!ui.app.get_places_open());
        assert!(ElementHandle::find_by_accessible_label(&ui.app, "Desktop").next().is_none());
        assert!(Settings::load(&path).expect("saved").places_folded);
        ui.click("unfold places");
        assert!(ui.app.get_places_open());
        assert!(!Settings::load(&path).expect("saved").places_folded);

        // A folder dragged onto the heading asks for it to be added; the
        // folders among what's let go there are added, before the trash.
        ui.press("sub");
        ui.drag_onto("sub", "fold places", false);
        assert_eq!(ui.take(), [(0, "places".to_owned(), 0, vec![sub.clone()], false)]);
        ui.ctx.with(|panes| {
            assert!(panes.drop_onto(0, "places", 0, vec![sub.clone(), work.join("a.png")], Paste::Move).is_none());
        });
        assert_eq!(place_names(&ui), ["Zyme", "Desktop", "sub", "Trash"]);
        assert_eq!(ui.ctx.panes.borrow().active().note, "added sub to Places");
        assert!(sub.is_dir() && work.join("a.png").is_file(), "nothing moved");

        // "Add to Places" in a folder's menu, then not again for it.
        ui.click("more");
        assert!(ui.app.get_can_add_place());
        ui.app.invoke_add_place();
        assert_eq!(place_names(&ui), ["Zyme", "Desktop", "sub", "more", "Trash"]);
        assert!(!ui.app.get_can_add_place(), "a place already");
        // And on a step of the path: the open folder.
        let here = ui.ctx.panes.borrow().active().crumbs().len() as i32 - 1;
        ui.app.invoke_add_crumb_place(0, here);
        assert_eq!(place_names(&ui), ["Zyme", "Desktop", "sub", "more", "work", "Trash"]);

        // Dragged up the list, the trash moves to the top; the press that
        // began it went nowhere.
        ui.sweep(ui.grip("Trash"), ui.grip("Zyme"), false, false);
        assert_eq!(place_names(&ui), ["Trash", "Zyme", "Desktop", "sub", "more", "work"]);
        assert_eq!(ui.ctx.panes.borrow().active().dir, work);
        assert_eq!(ui.app.get_place_drag_row(), -1);
        // Esc calls a drag off.
        ui.sweep(ui.grip("Desktop"), ui.grip("Zyme"), false, true);
        assert!(ui.app.get_place_drag_row() >= 0);
        ui.key(Key::Escape);
        ui.release_at(ui.grip("Zyme"));
        assert_eq!(place_names(&ui), ["Trash", "Zyme", "Desktop", "sub", "more", "work"]);
        // A click on a place still goes there.
        ui.click("Desktop");
        assert_eq!(ui.ctx.panes.borrow().active().dir, desk);

        // "Remove from Places": any place, a default too.
        ui.app.invoke_remove_place(2);
        assert_eq!(place_names(&ui), ["Trash", "Zyme", "sub", "more", "work"]);
        assert!(!ui.app.get_places_default());

        // Kept in files.json as paths, beside what it didn't know.
        let saved = Settings::load(&path).expect("saved");
        let kept = vec![
            Remembered::Trash,
            Remembered::Folder(zyme.clone()),
            Remembered::Folder(sub.clone()),
            Remembered::Folder(more.clone()),
            Remembered::Folder(work.clone()),
        ];
        assert_eq!(saved.places.as_ref(), Some(&kept));
        assert_eq!(saved.other.get("future"), Some(&serde_json::json!({"kept": true})));

        // A place whose folder is gone still shows, marked, and takes no drops.
        fs::remove_dir(&more).expect("gone");
        ui.ctx.act(|b| _ = b.open_dir(&work, false));
        let gone: Vec<bool> = ui.app.get_places().iter().map(|place| place.gone).collect();
        assert_eq!(gone, [false, false, false, true, false]);
        assert!(!ui.app.get_places().row_data(3).is_some_and(|place| place.accepts));

        // The next launch has them as they were, split panes too.
        let launch = |remembered: &Settings, picking: Option<Pick>| {
            let choosing = picking.is_some();
            let (send, _receive) = futures_channel::mpsc::unbounded();
            let mut browser = Browser::new(picking, Thumbnailer::new(send.clone()));
            browser.places = defaults.iter().filter(|(_, at)| !choosing || *at != Location::Trash).cloned().collect();
            let mut panes = Panes::new(browser, send);
            if choosing {
                panes.keep_places(remembered.places.clone());
            } else {
                panes.recall(Some(remembered));
            }
            panes.open(Some(remembered), false, Some(work.clone()), choosing);
            panes
        };
        let shown = |pane: &Browser| -> Vec<String> { pane.places.iter().map(|(name, _)| name.clone()).collect() };
        let mut next = launch(&saved, None);
        assert_eq!(shown(next.active()), ["Trash", "Zyme", "sub", "more", "work"]);
        next.toggle_split();
        assert_eq!(shown(&next.panes[1]), shown(&next.panes[0]));
        // The pickers show them, and change nothing.
        let mut picker = launch(&saved, Some(Pick::Folder));
        picker.remove_place(0);
        picker.restore_places();
        assert_eq!(shown(picker.active()), ["Zyme", "sub", "more", "work"], "no trash in a picker");

        // "Restore default places": the defaults, and nothing kept.
        ui.app.invoke_restore_places();
        assert_eq!(place_names(&ui), ["Zyme", "Desktop", "Trash"]);
        assert!(ui.app.get_places_default());
        let restored = Settings::load(&path).expect("saved");
        assert_eq!(restored.places, None);
        assert!(!fs::read_to_string(&path).expect("files.json").contains("\"places\""));
    }

    #[test]
    fn every_sidebar_heading_folds_its_section_and_it_is_remembered() {
        let scratch = Scratch::new("folds", &[], &["here"]);
        let path = scratch.0.join("files.json");
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut panes = Panes::new(browser_at(&scratch.0.join("here"), Vec::new()), send);
        panes.settings = Some(path.clone());
        for section in ["places", "elsewhere", "tags", "nothing"] {
            panes.toggle_section(section);
        }
        panes.remember();
        let saved = Settings::load(&path).expect("saved");
        assert!(saved.places_folded && saved.elsewhere_folded && saved.tags_folded);
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut next = Panes::new(browser_at(&scratch.0.join("here"), Vec::new()), send);
        next.recall(Some(&saved));
        assert_eq!(next.folded, Folded { places: true, elsewhere: true, tags: true });
        next.toggle_section("tags");
        assert!(!next.snapshot().tags_folded);
    }

    #[test]
    fn a_box_on_empty_space_selects_what_it_touches_in_list_and_grid() {
        i_slint_backend_testing::init_no_event_loop();
        let files = ["work/a.png", "work/b.png", "work/c.png", "work/d.png", "work/e.png", "work/f.png", "work/g.png"];
        // Folders first: sub, then a.png to g.png.
        let scratch = Scratch::new("band-ui", &files, &["work/sub"]);
        let work = scratch.0.join("work");
        let names = |ui: &Window| -> Vec<String> {
            ui.selected().iter().map(|path| path.file_name().expect("name").to_string_lossy().into_owned()).collect()
        };
        let ui = Window::new(browser_at(&work, Vec::new()));
        let below = ui.low_in("pane 1");

        // The list: from below the rows up into b.png, every row it touches.
        ui.sweep(below, ui.blank_of("b.png"), false, false);
        assert_eq!(names(&ui), ["b.png", "c.png", "d.png", "e.png", "f.png", "g.png"]);

        // From a row's blank part: a box there replaces the selection...
        ui.sweep(ui.blank_of("a.png"), ui.blank_of("c.png"), false, false);
        assert_eq!(names(&ui), ["a.png", "b.png", "c.png"]);
        // ...and with Ctrl adds to it.
        ui.sweep(ui.blank_of("f.png"), ui.blank_of("g.png"), true, false);
        assert_eq!(names(&ui), ["a.png", "b.png", "c.png", "f.png", "g.png"]);

        // A click there is a click on the row; a click below the rows clears.
        ui.press_at(ui.blank_of("d.png"));
        ui.release_at(ui.blank_of("d.png"));
        assert_eq!(names(&ui), ["d.png"]);
        ui.press_at(below);
        ui.release_at(below);
        assert!(ui.selected().is_empty());

        // Pressing an item still drags it, and a boxed selection drags whole.
        ui.sweep(ui.blank_of("a.png"), ui.blank_of("b.png"), false, false);
        ui.press("a.png");
        ui.drag_onto("a.png", "sub", false);
        let sub = index_named(&ui.ctx.panes.borrow().panes[0], "sub") as i32;
        assert_eq!(ui.take(), [(0, "row".to_owned(), sub, vec![work.join("a.png"), work.join("b.png")], false)]);

        // The grid, five cells to a line (sub, a.png to d.png, then e.png to
        // g.png): from the empty space right of the first line leftwards into
        // c.png's column and down into the second line, the cells in columns
        // 3 and 4 of both lines.
        ui.app.invoke_view_changed(true);
        let (right, top) = {
            let pane = ElementHandle::find_by_accessible_label(&ui.app, "pane 1").next().expect("pane");
            let (at, size) = (pane.absolute_position(), pane.size());
            (at.x + size.width - 30.0, at.y + 4.0)
        };
        let c = ui.centre("c.png");
        ui.sweep((right, top), (c.0, c.1 + 152.0), false, false);
        assert_eq!(names(&ui), ["c.png", "d.png"], "the second line's three are in columns 0 to 2");
        ui.sweep((right, top), (ui.centre("a.png").0, c.1 + 152.0), false, false);
        assert_eq!(names(&ui), ["a.png", "b.png", "c.png", "d.png", "f.png", "g.png"]);
        // Ctrl adds; a plain click on empty space clears.
        ui.press_at(below);
        ui.release_at(below);
        assert!(ui.selected().is_empty());
        ui.click_with_ctrl("sub");
        ui.sweep((right, top), c, true, false);
        assert_eq!(names(&ui), ["sub", "c.png", "d.png"]);
        // A cell pressed still drags (e.png, onto sub once it's let go of).
        ui.click_with_ctrl("sub");
        ui.press("e.png");
        ui.drag_onto("e.png", "sub", false);
        assert_eq!(ui.take(), [(0, "row".to_owned(), sub, vec![work.join("e.png")], false)]);

        // Not while a name is asked for, nor while picking: one thing is chosen.
        ui.app.invoke_view_changed(false);
        ui.press_at(below);
        ui.release_at(below);
        ui.app.invoke_start_prompt("new folder".into());
        ui.sweep(ui.low_in("pane 1"), ui.blank_of("a.png"), false, false);
        assert!(ui.selected().is_empty());
        ui.app.invoke_prompt_cancelled();
        ui.ctx.act(|b| b.picking = Some(Pick::File(Vec::new())));
        ui.sweep(below, ui.blank_of("a.png"), false, false);
        assert!(ui.selected().is_empty());
        ui.press_at(ui.blank_of("c.png"));
        ui.release_at(ui.blank_of("c.png"));
        assert_eq!(names(&ui), ["c.png"], "a click still picks");
    }

    #[test]
    fn in_split_view_a_box_selects_in_the_pane_it_started_in() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch =
            Scratch::new("band-split", &["left/a.png", "left/b.png", "right/x.png", "right/y.png"], &["left", "right"]);
        let ui = Window::new(browser_at(&scratch.0.join("left"), Vec::new()));
        ui.ctx.with(|panes| panes.add_pane(&Location::Folder(scratch.0.join("right"))));
        ui.press("a.png");
        ui.release_at(ui.grip("a.png"));
        ui.sweep(ui.low_in("pane 2"), ui.blank_of("x.png"), false, false);
        let panes = ui.ctx.panes.borrow();
        assert_eq!(panes.active, 1);
        assert_eq!(panes.panes[1].selected(), [scratch.0.join("right/x.png"), scratch.0.join("right/y.png")]);
        assert_eq!(panes.panes[0].selected(), [scratch.0.join("left/a.png")], "the other pane keeps its own");
    }

    #[test]
    fn a_box_held_past_the_bottom_scrolls_the_listing() {
        i_slint_backend_testing::init_no_event_loop();
        let files: Vec<String> = (0..60).map(|n| format!("work/{n:02}.png")).collect();
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let scratch = Scratch::new("band-scroll", &files, &["work"]);
        let ui = Window::new(browser_at(&scratch.0.join("work"), Vec::new()));
        let pane = ElementHandle::find_by_accessible_label(&ui.app, "pane 1").next().expect("pane");
        let bottom = pane.absolute_position().y + pane.size().height;
        let start = ui.blank_of("00.png");
        ui.sweep(start, (start.0, bottom + 40.0), false, true);
        let before = ui.selected().len();
        assert!(before < 60, "the box starts with what's on screen ({before})");
        for _ in 0..200 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
        }
        assert_eq!(ui.selected().len(), 60, "scrolled to the end, the box reaches the last row");
        ui.release_at((start.0, bottom + 40.0));
    }

    /// A scratch `XDG_CACHE_HOME`, set once for this test process, so
    /// thumbnails of real pictures are never written into the real cache.
    fn scratch_cache() {
        static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        HOME.get_or_init(|| {
            let home = std::env::temp_dir().join(format!("zyme-files-cache-{}", std::process::id()));
            let _ = fs::remove_dir_all(&home);
            fs::create_dir_all(&home).expect("scratch cache home");
            // SAFETY: set once, and only ever to this one value.
            unsafe { std::env::set_var("XDG_CACHE_HOME", &home) };
            home
        });
    }

    /// A real picture, `width` by `height`, grey.
    fn picture(path: &Path, width: u32, height: u32) {
        RgbaImage::from_pixel(width, height, [128, 128, 128, 255].into()).save(path).expect("picture");
    }

    #[test]
    fn the_grid_has_rows_for_whats_on_screen_only() {
        i_slint_backend_testing::init_no_event_loop();
        scratch_cache();
        let files: Vec<String> = (0..600).map(|n| format!("{n:04}.png")).collect();
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let scratch = Scratch::new("on-screen", &files, &[]);
        let app = App::new().expect("window");
        let mut browser = browser_at(&scratch.0, Vec::new());
        browser.set_layout(true);
        browser.present(&app);
        assert_eq!(browser.rows.row_count(), FIRST_SCREEN * 2, "the first screen and one after it");
        assert_eq!((app.get_first().first, app.get_first().total), (0, 600));
        assert!(!browser.set_visible(0, 40), "the first screen has rows already");
        assert!(browser.set_visible(300, 340), "scrolled away");
        assert_eq!(browser.cells, 260..380);
        browser.present(&app);
        assert_eq!(app.get_first().first, 260);
        assert_eq!(browser.rows.row_data(41).map(|row| row.name), Some("0301.png".into()));
        assert!(!browser.set_visible(310, 350), "still within");
        // A press reports its place among all the items.
        browser.press(301, false, false);
        browser.present(&app);
        assert_eq!(browser.selected(), [scratch.0.join("0301.png")]);
        assert!(browser.rows.row_data(41).is_some_and(|row| row.selected));
        // Near the end, the rows stop at the last item.
        assert!(browser.set_visible(580, 620));
        assert_eq!(browser.cells, 540..600);
        // A new folder starts at the top again.
        assert!(browser.open_dir(&scratch.0, false));
        assert_eq!(browser.visible.start, 0);
    }

    #[test]
    fn scrolling_the_grid_makes_rows_where_it_goes() {
        i_slint_backend_testing::init_no_event_loop();
        scratch_cache();
        let files: Vec<String> = (0..2000).map(|n| format!("{n:04}.png")).collect();
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let scratch = Scratch::new("scroll-grid", &files, &[]);
        let mut browser = browser_at(&scratch.0, Vec::new());
        browser.set_layout(true);
        let ui = Window::new(browser);
        assert!(ElementHandle::find_by_accessible_label(&ui.app, "0000.png").next().is_some());
        assert!(ElementHandle::find_by_accessible_label(&ui.app, "1500.png").next().is_none(), "no cell far down");
        // The wheel, well down the folder.
        let (x, y) = ui.centre("0000.png");
        for _ in 0..60 {
            ui.send(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(x, y),
                delta_x: 0.0,
                delta_y: -2000.0,
            });
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
        }
        let first = ui.app.get_first().first;
        assert!(first > 1000, "the rows moved down with it ({first})");
        assert!(
            ElementHandle::find_by_accessible_label(&ui.app, "0000.png").next().is_none(),
            "nor any left at the top"
        );
        let pane = ui.ctx.panes.borrow();
        assert!(pane.active().rows.row_count() < 600, "only a few screens' worth ({})", pane.active().rows.row_count());
    }

    #[test]
    fn the_slider_at_its_end_is_one_column_as_wide_as_the_pane() {
        i_slint_backend_testing::init_no_event_loop();
        scratch_cache();
        let files: Vec<String> = (0..300).map(|n| format!("{n:04}.png")).collect();
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let scratch = Scratch::new("one-column", &files, &[]);
        let mut browser = browser_at(&scratch.0, Vec::new());
        browser.set_layout(true);
        let ui = Window::new(browser);
        let cell = |label: &str| {
            let element = ElementHandle::find_by_accessible_label(&ui.app, label).next().expect(label);
            (element.absolute_position(), element.size())
        };
        let settle = || {
            ui.ctx.with(|_| ());
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
        };
        let (_, small) = cell("0000.png");
        ui.app.set_size(640.0);
        ui.app.invoke_size_changed(640.0);

        for (width, height) in [(560.0, 700.0), (1800.0, 1000.0)] {
            ui.app.window().set_size(LogicalSize::new(width, height));
            settle();
            let pane = ElementHandle::find_by_accessible_label(&ui.app, "pane 1").next().expect("pane").size();
            let (at0, first) = cell("0000.png");
            let (at1, _) = cell("0001.png");
            let (x0, y0, x1, y1) = (at0.x, at0.y, at1.x, at1.y);
            assert_eq!(x0, x1, "one column at {width} wide");
            assert!(y1 >= y0 + first.height, "the next picture is under it");
            assert!(first.width > small.width, "larger than the slider's old size");
            assert!(
                pane.width - first.width < 40.0,
                "as wide as the pane, less its margins ({} of {})",
                first.width,
                pane.width
            );
            assert!(first.height < pane.height, "a row fits on screen");
            // Only what's on screen still gets rows: a few pictures, not the folder.
            let panes = ui.ctx.panes.borrow();
            let browser = panes.active();
            assert!(browser.rows.row_count() < 20, "rows for a few screens ({})", browser.rows.row_count());
            // Decoded to fit its box, not the cache's largest.
            assert!(matches!(browser.wanted(), thumbs::Size::Fit(w, _) if w as f32 >= first.width - 16.0));
        }
    }

    #[test]
    fn space_shows_a_picture_large_and_the_arrows_step_through_the_folder() {
        i_slint_backend_testing::init_no_event_loop();
        scratch_cache();
        // Folders first: sub, then a.png, b.txt, c.png, d.png, in that order.
        let scratch = Scratch::new("large", &["b.txt", "d.png"], &["sub"]);
        picture(&scratch.0.join("a.png"), 4, 3);
        picture(&scratch.0.join("c.png"), 3000, 2000);
        let ui = Window::new(browser_at(&scratch.0, Vec::new()));
        let state = || ui.app.get_first();

        // Space on a picture: large, at its own size (a small one isn't
        // scaled up past it).
        ui.press("a.png");
        ui.release_at(ui.grip("a.png"));
        ui.key(Key::Space);
        assert!(state().viewing && state().view_ready);
        assert_eq!(state().view_name, "a.png");
        assert_eq!((state().view_width, state().view_height), (4.0, 3.0));
        let large = ElementHandle::find_by_accessible_label(&ui.app, "large view").next().expect("shown");
        assert!(large.size().width > 100.0, "over the listing");

        // Right: the next picture, past what isn't one, selected as it goes.
        ui.key(Key::RightArrow);
        assert_eq!(state().view_name, "c.png");
        assert_eq!(ui.selected(), [scratch.0.join("c.png")]);
        // Left at the first stays there; Up and Down don't move the listing.
        ui.key(Key::LeftArrow);
        ui.key(Key::LeftArrow);
        ui.key(Key::DownArrow);
        assert_eq!(state().view_name, "a.png");
        assert_eq!(ui.selected(), [scratch.0.join("a.png")]);

        // Esc closes, the picture still selected; so do Space and a click.
        ui.key(Key::Escape);
        assert!(!state().viewing);
        assert_eq!(ui.selected(), [scratch.0.join("a.png")]);
        ui.key(Key::Space);
        ui.key(Key::Space);
        assert!(!state().viewing);
        ui.key(Key::Space);
        let middle = ui.centre("large view");
        ui.press_at(middle);
        ui.release_at(middle);
        assert!(!state().viewing);

        // One that can't be read is said, and closes.
        ui.key(Key::Space);
        ui.key(Key::RightArrow);
        ui.key(Key::RightArrow);
        assert!(!state().viewing);
        assert_eq!(ui.app.get_error(), "can't show d.png");
        assert_eq!(ui.selected(), [scratch.0.join("d.png")]);

        // Space on what isn't a picture does nothing.
        ui.press("b.txt");
        ui.release_at(ui.grip("b.txt"));
        ui.key(Key::Space);
        assert!(!state().viewing);

        // A double-click on a picture opens it in Look, handed the folder's
        // pictures in the listing's order; on a folder it goes in.
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
        for _ in 0..2 {
            ui.press("c.png");
            ui.release_at(ui.grip("c.png"));
        }
        assert!(!state().viewing, "not the large view");
        let in_order: Vec<PathBuf> = ["a.png", "c.png", "d.png"].iter().map(|name| scratch.0.join(name)).collect();
        assert_eq!(ui.ctx.panes.borrow().active().handed, [(scratch.0.join("c.png"), in_order.clone())]);
        assert_eq!(ui.selected(), [scratch.0.join("c.png")]);
        // So does Enter, in the listing's order as sorted now: by name,
        // descending.
        ui.ctx.act(|b| {
            b.handed.clear();
            b.sort_by(Column::Name);
        });
        ui.key(Key::Return);
        let reversed: Vec<PathBuf> = in_order.iter().rev().cloned().collect();
        assert_eq!(ui.ctx.panes.borrow().active().handed, [(scratch.0.join("c.png"), reversed)]);
        ui.ctx.act(|b| b.sort_by(Column::Name));
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
        for _ in 0..2 {
            ui.press("sub");
            ui.release_at(ui.grip("sub"));
        }
        assert_eq!(ui.ctx.panes.borrow().active().dir, scratch.0.join("sub"));
    }

    #[test]
    fn the_pickers_have_no_large_view() {
        i_slint_backend_testing::init_no_event_loop();
        scratch_cache();
        let scratch = Scratch::new("pick-large", &[], &[]);
        picture(&scratch.0.join("a.png"), 4, 3);
        let ui = Window::new(browser_at(&scratch.0, Vec::new()));
        ui.ctx.act(|b| b.picking = Some(Pick::File(Vec::new())));
        ui.app.set_picking(true);
        ui.press("a.png");
        ui.release_at(ui.grip("a.png"));
        ui.key(Key::Space);
        assert!(!ui.app.get_first().viewing);
    }

    #[test]
    fn each_folder_keeps_its_view_and_one_size_goes_for_all() {
        let scratch = Scratch::new("layouts", &["Zyme/pics/a.png"], &["Zyme/pics", "elsewhere"]);
        let (zyme, pics, elsewhere) =
            (scratch.0.join("Zyme"), scratch.0.join("Zyme/pics"), scratch.0.join("elsewhere"));
        let path = scratch.0.join("config/files.json");
        let launch = |remembered: Option<&Settings>, at: &Path| {
            let (send, _receive) = futures_channel::mpsc::unbounded();
            let mut browser = Browser::new(None, Thumbnailer::new(send.clone()));
            browser.zyme = Some(zyme.clone());
            let mut panes = Panes::new(browser, send);
            panes.settings = Some(path.clone());
            panes.recall(remembered);
            panes.open(remembered, false, Some(at.to_owned()), false);
            panes
        };

        // Never visited: a grid inside ~/Zyme (and ~/Zyme itself), a list elsewhere.
        let mut panes = launch(None, &pics);
        assert!(panes.active().grid);
        panes.active_mut().go(elsewhere.clone());
        assert!(!panes.active().grid);
        panes.active_mut().go(zyme.clone());
        assert!(panes.active().grid);

        // Set to list, it's a list when it's next opened, and next launch.
        panes.active_mut().go(pics.clone());
        panes.active_mut().set_layout(false);
        panes.active_mut().go(zyme.clone());
        panes.active_mut().go(pics.clone());
        assert!(!panes.active().grid);
        panes.active_mut().go(elsewhere.clone());
        panes.active_mut().set_layout(true);
        panes.set_size(300);
        panes.remember();
        let saved = Settings::load(&path).expect("saved");
        assert_eq!(saved.views, BTreeMap::from([(pics.clone(), Layout::List), (elsewhere.clone(), Layout::Grid)]));
        assert_eq!(saved.size, 300);
        let next = launch(Some(&saved), &pics);
        assert!(!next.active().grid);
        assert_eq!(next.active().size, 300);

        // In split view the panes share them.
        let mut split = launch(Some(&saved), &zyme);
        split.toggle_split();
        split.active = 1;
        split.active_mut().go(elsewhere.clone());
        assert!(split.panes[1].grid && split.panes[0].grid);
        split.active_mut().go(pics.clone());
        assert!(!split.panes[1].grid);
        split.set_size(5000);
        assert!(split.panes.iter().all(|pane| pane.size == 640), "held to the slider's range");

        // The pickers keep the view they have, folder to folder.
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut picker = Browser::new(Some(Pick::File(Vec::new())), Thumbnailer::new(send));
        picker.zyme = Some(zyme.clone());
        assert!(picker.open_dir(&pics, false));
        assert!(!picker.grid);
        picker.set_layout(true);
        picker.go(elsewhere.clone());
        assert!(picker.grid);
    }

    #[test]
    fn thumbnails_are_made_at_the_size_that_is_sharp_at_the_slider() {
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut browser = Browser::new(None, Thumbnailer::new(send));
        assert_eq!(browser.wanted(), thumbs::Size::Normal);
        browser.size = 200;
        assert_eq!(browser.wanted(), thumbs::Size::Large);
        browser.scale = 2.0;
        assert_eq!(browser.wanted(), thumbs::Size::XLarge);
        browser.size = 64;
        assert_eq!(browser.wanted(), thumbs::Size::Normal);

        // Past the largest size the pane's width rules: the picture fitted
        // to its box in device pixels, in steps so a resize isn't a decode
        // at every pixel.
        browser.fitted(400.0, 300.0);
        assert_eq!(browser.wanted(), thumbs::Size::Normal, "the box only counts at the slider's top stretch");
        browser.size = 640;
        assert_eq!(browser.wanted(), thumbs::Size::Fit(1024, 768));
        browser.fitted(1500.0, 700.0);
        assert_eq!(browser.wanted(), thumbs::Size::Fit(3072, 1536));
        browser.scale = 1.0;
        assert_eq!(browser.wanted(), thumbs::Size::Fit(1536, 768));
    }

    /// The 5000-picture folder on the Qt backend, through its event loop,
    /// offscreen (nothing is shown or captured): the grid scrolled from top
    /// to bottom a wheel step every 16 ms, at the default size and then at
    /// the smallest with a step big enough to make the rows again every
    /// tick. Prints how long each tick's work took and how far apart the
    /// ticks came, which is what a stall would stretch.
    #[test]
    #[ignore = "a measurement: QT_QPA_PLATFORM=offscreen cargo test --release -p zyme-files -- --ignored --nocapture five_thousand"]
    fn five_thousand_pictures_scroll_on_qt() {
        use std::time::{Duration, Instant};
        assert_eq!(std::env::var("QT_QPA_PLATFORM").as_deref(), Ok("offscreen"), "never on the real screen");
        scratch_cache();
        let dir = std::env::temp_dir().join(format!("zyme-files-5000-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("folder");
        std::thread::scope(|scope| {
            for chunk in 0..8u32 {
                let dir = &dir;
                scope.spawn(move || {
                    for n in (chunk..5000).step_by(8) {
                        let image = RgbaImage::from_fn(1024, 768, |x, y| {
                            [(x / 4 + n) as u8, (y / 3) as u8, (n % 256) as u8, 255].into()
                        });
                        image.save(dir.join(format!("scan {n:04}.png"))).expect("picture");
                    }
                });
            }
        });

        zyme_app::init("zyme-files").expect("qt");
        let app = App::new().expect("window");
        app.window().set_size(LogicalSize::new(980.0, 640.0));
        let (send, mut thumbnails) = futures_channel::mpsc::unbounded();
        let opened = Instant::now();
        let mut browser = Browser::new(None, Thumbnailer::new(send.clone()));
        browser.places = Vec::new();
        assert!(browser.open_dir(&dir, false));
        browser.set_layout(true);
        let ctx = Ctx::new(&app, Panes::new(browser, send));
        ctx.panes.borrow_mut().present(&app);
        let opening = opened.elapsed();
        wire(&app, &ctx);
        let panes = Rc::clone(&ctx.panes);
        let arrived = Rc::new(Cell::new(0usize));
        let count = Rc::clone(&arrived);
        slint::spawn_local(async move {
            while let Some(done) = std::future::poll_fn(|cx| Pin::new(&mut thumbnails).poll_next(cx)).await {
                count.set(count.get() + 1);
                for pane in &mut panes.borrow_mut().panes {
                    pane.thumbnail_done(&done);
                }
            }
        })
        .expect("thumbnails");
        app.show().expect("shown");

        // (wheel step, picture size); the first pass waits a second first.
        let passes = [(240.0_f32, 120.0_f32), (1200.0, 64.0)];
        /// A tick: its pass, its work, how long since the last one, the first row.
        type Tick = (usize, Duration, Duration, i32);
        let ticks: Rc<RefCell<Vec<Tick>>> = Rc::default();
        let log = Rc::clone(&ticks);
        let (weak, c) = (app.as_weak(), ctx.clone());
        let mut last = Instant::now();
        let mut pass = 0;
        let mut waited = 0;
        let timer = Timer::default();
        timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
            let Some(app) = weak.upgrade() else { return };
            let gap = last.elapsed();
            if waited < 60 {
                waited += 1;
                last = Instant::now();
                return;
            }
            let Some(&(step, size)) = passes.get(pass) else {
                let _ = slint::quit_event_loop();
                return;
            };
            if app.get_size() != size {
                app.set_size(size);
                app.invoke_size_changed(size);
            }
            let work = Instant::now();
            app.window().dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(600.0, 300.0),
                delta_x: 0.0,
                delta_y: -step,
            });
            let first = app.get_first().first;
            log.borrow_mut().push((pass, work.elapsed(), gap, first));
            let at_end = c.panes.borrow().active().cells.end >= 5000
                && log.borrow().iter().filter(|tick| tick.0 == pass && tick.3 == first).count() > 3;
            if at_end {
                pass += 1;
                // Back to the top for the next pass.
                app.window().dispatch_event(WindowEvent::PointerScrolled {
                    position: LogicalPosition::new(600.0, 300.0),
                    delta_x: 0.0,
                    delta_y: 1.0e7,
                });
            }
            last = Instant::now();
        });
        slint::run_event_loop().expect("ran");

        println!(
            "5000 pictures: read, sorted and the first rows made in {opening:?}; {} thumbnails arrived",
            arrived.get()
        );
        for (pass, (step, size)) in passes.iter().enumerate() {
            let ticks: Vec<_> = ticks.borrow().iter().filter(|tick| tick.0 == pass).cloned().collect();
            let mut work: Vec<Duration> = ticks.iter().map(|tick| tick.1).collect();
            let mut gaps: Vec<Duration> = ticks.iter().skip(1).map(|tick| tick.2).collect();
            work.sort();
            gaps.sort();
            let at = |list: &[Duration], q: f64| {
                list.get(((list.len() as f64 - 1.0) * q) as usize).copied().unwrap_or_default()
            };
            let moves = ticks.windows(2).filter(|pair| pair[0].3 != pair[1].3).count();
            println!(
                "pass {pass} (step {step}px, size {size}): {} ticks, rows made again {moves} times; tick work median {:?}, p95 {:?}, max {:?}; tick spacing median {:?}, p95 {:?}, max {:?}; over 33 ms: {}",
                ticks.len(),
                at(&work, 0.5),
                at(&work, 0.95),
                work.last().copied().unwrap_or_default(),
                at(&gaps, 0.5),
                at(&gaps, 0.95),
                gaps.last().copied().unwrap_or_default(),
                gaps.iter().filter(|gap| **gap > Duration::from_millis(33)).count(),
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }

    /// A browser at `dir` with the one place given.
    fn browser_at(dir: &Path, places: Vec<(String, Location)>) -> Browser {
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut browser = Browser::new(None, Thumbnailer::new(send));
        browser.places = places;
        assert!(browser.open_dir(dir, false));
        browser
    }

    fn names(browser: &Browser) -> Vec<&str> {
        browser.shown.iter().map(|&i| browser.entries[i].name.as_str()).collect()
    }

    #[test]
    fn f3_splits_the_window_tab_switches_and_drags_cross_between_panes() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch =
            Scratch::new("split-ui", &["left/a.png", "left/b.png", "right/c.png"], &["left/inner", "right/deep"]);
        let (left, right) = (scratch.0.join("left"), scratch.0.join("right"));
        let ui = Window::new(browser_at(&left, Vec::new()));
        let pane =
            |index: usize| ui.ctx.panes.borrow().panes.get(index).map(|pane| (pane.dir.clone(), pane.back.clone()));
        let active = || ui.ctx.panes.borrow().active;

        // F3: a second pane, on the same folder, the first still active.
        ui.key(Key::F3);
        assert!(ui.app.get_split());
        assert_eq!(pane(1), Some((left.clone(), Vec::new())));
        assert_eq!(active(), 0);

        // Tab: the second is active, and browses on its own, with its own
        // history, sort and view.
        ui.key(Key::Tab);
        assert_eq!((active(), ui.app.get_active_pane()), (1, 1));
        ui.ctx.act(|b| b.go(right.clone()));
        ui.app.invoke_sort_by(2);
        ui.app.invoke_view_changed(true);
        assert_eq!(pane(0), Some((left.clone(), Vec::new())));
        assert_eq!(pane(1), Some((right.clone(), vec![Location::Folder(left.clone())])));
        {
            let panes = ui.ctx.panes.borrow();
            assert!(panes.panes[1].sort == Column::Modified && panes.panes[1].grid);
            assert!(panes.panes[0].sort == Column::Name && !panes.panes[0].grid);
        }
        assert!(ui.app.get_second().grid && !ui.app.get_first().grid);
        assert!(ui.app.get_grid_view(), "the toolbar shows the active pane's view");

        // A press in the first pane makes it the active one, and selects there.
        ui.press("a.png");
        assert_eq!(active(), 0);
        assert_eq!(ui.selected(), [left.join("a.png")]);
        assert_eq!(ui.ctx.panes.borrow().panes[1].selection.len(), 0, "each pane has its own selection");

        // Tab is the filter's while it has the keys.
        ui.key_with_ctrl("f");
        ui.key(Key::Tab);
        assert_eq!(active(), 0);
        ui.key(Key::Escape);
        ui.press("a.png");

        // Dragged onto the other pane's empty space: into its folder, moved;
        // onto a folder in it with Ctrl, copied; onto its path's last step,
        // its folder too.
        ui.drag_to("a.png", ui.low_in("pane 2"), false);
        assert_eq!(ui.take(), [(1, "pane".to_owned(), 0, vec![left.join("a.png")], false)]);
        let deep = index_named(&ui.ctx.panes.borrow().panes[1], "deep") as i32;
        ui.press("a.png");
        ui.drag_onto("a.png", "deep", true);
        assert_eq!(ui.take(), [(1, "row".to_owned(), deep, vec![left.join("a.png")], true)]);
        let last = ui.ctx.panes.borrow().panes[1].crumbs().len() as i32 - 1;
        ui.press("a.png");
        ui.drag_onto("a.png", "right", false);
        assert_eq!(ui.take(), [(1, "crumb".to_owned(), last, vec![left.join("a.png")], false)]);
        // Its own pane's empty space isn't a target.
        ui.press("a.png");
        ui.drag_to("a.png", ui.low_in("pane 1"), false);
        assert!(ui.take().is_empty());

        // F3 again: back to one pane, the active one.
        ui.key(Key::Tab);
        ui.key(Key::F3);
        assert!(!ui.app.get_split());
        assert_eq!(pane(0), Some((right.clone(), vec![Location::Folder(left.clone())])));
        assert_eq!(pane(1), None);
        assert_eq!(active(), 0);

        // Not while picking.
        ui.ctx.act(|b| b.picking = Some(Pick::File(Vec::new())));
        ui.app.set_picking(true);
        ui.key(Key::F3);
        assert!(!ui.app.get_split());
    }

    #[test]
    fn a_drop_in_the_other_pane_moves_there_and_ctrl_copies() {
        let scratch = Scratch::new("split-drop", &["left/a.png", "left/b.png", "right/c.png"], &["left", "right/deep"]);
        let (left, right) = (scratch.0.join("left"), scratch.0.join("right"));
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut panes = Panes::new(browser_at(&left, Vec::new()), send);
        panes.toggle_split();
        panes.panes[1].go(right.clone());
        assert_eq!(panes.active, 0);

        // Done the way the window does it, without the thread.
        let drop_now = |panes: &mut Panes, pane: usize, kind: &str, index: usize, path: PathBuf, how: Paste| {
            let source = panes.active;
            let transfer = panes.drop_onto(pane, kind, index, vec![path], how).expect("a transfer");
            let result = transfer.run();
            panes.finished(source, result, |b, result| b.transferred(result, how, &transfer.dest));
        };

        // Onto the other pane: moved, and selected there.
        drop_now(&mut panes, 1, "pane", 0, left.join("a.png"), Paste::Move);
        assert!(right.join("a.png").is_file() && !left.join("a.png").exists());
        assert_eq!(names(&panes.panes[0]), ["b.png"]);
        assert_eq!(names(&panes.panes[1]), ["deep", "a.png", "c.png"]);
        assert!(panes.panes[1].selection.contains(&right.join("a.png")));
        assert_eq!(panes.panes[0].note, "moved 1 item to right");

        // With Ctrl: copied.
        drop_now(&mut panes, 1, "pane", 0, left.join("b.png"), Paste::Copy);
        assert!(right.join("b.png").is_file() && left.join("b.png").is_file());

        // Onto a folder in the other pane.
        let deep = index_named(&panes.panes[1], "deep");
        drop_now(&mut panes, 1, "row", deep, left.join("b.png"), Paste::Move);
        assert!(right.join("deep/b.png").is_file() && !left.join("b.png").exists());

        // From the second pane back into the first.
        panes.active = 1;
        drop_now(&mut panes, 0, "pane", 0, right.join("c.png"), Paste::Move);
        assert!(left.join("c.png").is_file());
        assert_eq!(names(&panes.panes[0]), ["c.png"]);

        // Never into a pane in the trash.
        panes.panes[0].in_trash = true;
        assert!(panes.drop_onto(0, "pane", 0, vec![right.join("a.png")], Paste::Move).is_none());
        panes.panes[0].in_trash = false;

        // Back to one pane, the active one; picking never splits.
        panes.toggle_split();
        assert_eq!(panes.panes.len(), 1);
        assert_eq!(panes.active().dir, right);
        panes.active_mut().picking = Some(Pick::Folder);
        panes.toggle_split();
        assert!(!panes.split());
    }

    /// A scratch `XDG_CONFIG_HOME`, set once for this test process, so the
    /// real settings are never touched.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn scratch_config() -> &'static Path {
        static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        HOME.get_or_init(|| {
            let home = std::env::temp_dir().join(format!("zyme-files-config-{}", std::process::id()));
            let _ = fs::remove_dir_all(&home);
            fs::create_dir_all(&home).expect("scratch config home");
            // SAFETY: set once, and only ever to this one value; nothing else
            // in these tests reads the config folder.
            unsafe { std::env::set_var("XDG_CONFIG_HOME", &home) };
            home
        })
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn the_split_and_both_folders_come_back_at_the_next_launch() {
        let config = scratch_config();
        let path = Settings::path().expect("a config folder");
        assert_eq!(path, config.join("zyme/files.json"));
        let scratch = Scratch::new("remember", &["three/x.png"], &["one", "two", "three"]);
        let (one, two, three) = (scratch.0.join("one"), scratch.0.join("two"), scratch.0.join("three"));
        let launch = |dir: &Path| {
            let (send, _receive) = futures_channel::mpsc::unbounded();
            let mut panes = Panes::new(browser_at(dir, Vec::new()), send);
            panes.settings = Some(path.clone());
            panes
        };

        // One pane remembers nothing but that.
        let mut panes = launch(&one);
        panes.remember();
        assert_eq!(Settings::load(&path), Some(Settings::default()));

        // Split, the second pane gone to another folder and active.
        panes.toggle_split();
        panes.active = 1;
        panes.active_mut().go(two.clone());
        panes.remember();
        let saved = Settings::load(&path).expect("saved");
        let both = vec![Remembered::Folder(one.clone()), Remembered::Folder(two.clone())];
        assert_eq!(saved, Settings { split: true, panes: both, active: 1, ..Settings::default() });

        // The next launch, without a path: both panes where they were.
        let home = dirs::home_dir().expect("home");
        let mut next = launch(&home);
        next.open(Some(&saved), false, None, false);
        assert!(next.split());
        assert_eq!(
            (next.panes[0].dir.as_path(), next.panes[1].dir.as_path(), next.active),
            (one.as_path(), two.as_path(), 1)
        );

        // With a path: it opens in the active pane, the other keeps its own.
        let mut asked = launch(&home);
        asked.open(Some(&saved), false, Some(three.join("x.png")), false);
        assert_eq!((asked.panes[0].dir.as_path(), asked.active().dir.as_path()), (one.as_path(), three.as_path()));
        assert!(asked.active().selection.contains(&three.join("x.png")));

        // A folder that's gone opens at home instead.
        let mut gone = saved.clone();
        gone.panes[0] = Remembered::Folder(scratch.0.join("gone"));
        let mut moved = launch(&home);
        moved.open(Some(&gone), false, None, false);
        assert_eq!(moved.panes[0].dir, home);

        // Picking and saving don't split.
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut picker = Panes::new(Browser::new(Some(Pick::Folder), Thumbnailer::new(send.clone())), send);
        picker.open(Some(&saved), false, Some(one.clone()), true);
        assert!(!picker.split());
        assert_eq!(picker.active().dir, one);

        // Back to one pane: remembered as one.
        panes.toggle_split();
        panes.remember();
        assert_eq!(Settings::load(&path).map(|settings| settings.split), Some(false));
        let _ = fs::remove_dir_all(config.join("zyme"));
    }

    /// A window on `dir`, with `home` as the home folder and `home/Zyme` as
    /// `~/Zyme`.
    fn window_with_home(dir: &Path, home: &Path) -> Window {
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut browser = Browser::new(None, Thumbnailer::new(send));
        browser.zyme = Some(home.join("Zyme"));
        assert!(browser.open_dir(dir, false));
        let ui = Window::new(browser);
        ui.ctx.with(|panes| panes.inspector.home = Some(home.to_owned()));
        ui
    }

    fn inspector_shown(ui: &Window) -> bool {
        let shown = ui.app.get_info_shown();
        let laid_out = ElementHandle::find_by_accessible_label(&ui.app, "inspector")
            .next()
            .is_some_and(|panel| panel.size().width > 200.0);
        assert_eq!(shown, laid_out, "the panel is there when it says it is");
        shown
    }

    #[test]
    fn the_inspector_shows_inside_zyme_and_i_hides_it_for_the_session() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new(
            "inspector",
            &["Zyme/pics/a.png", "Zyme/pics/b.jpg", "Zyme/pics/notes.txt", "Zyme/other/c.png", "elsewhere/d.png"],
            &["Zyme/pics", "Zyme/other", "elsewhere"],
        );
        let (pics, other, elsewhere) =
            (scratch.0.join("Zyme/pics"), scratch.0.join("Zyme/other"), scratch.0.join("elsewhere"));

        // Inside ~/Zyme: shown, with the folder's name and its pictures.
        let ui = window_with_home(&pics, &scratch.0);
        assert!(inspector_shown(&ui));
        assert_eq!(ui.app.get_info_selected(), 0);
        assert_eq!(
            (ui.app.get_info_heading(), ui.app.get_info_name(), ui.app.get_info_count()),
            ("FOLDER".into(), "pics".into(), "2 pictures".into())
        );

        // Split: it follows the active pane.
        ui.key(Key::F3);
        ui.key(Key::Tab);
        ui.ctx.act(|b| b.go(other.clone()));
        assert_eq!(ui.app.get_info_name(), "other");
        ui.click("c.png");
        assert_eq!((ui.app.get_info_selected(), ui.app.get_info_name()), (1, "c.png".into()));
        ui.key(Key::Tab);
        assert_eq!((ui.app.get_info_selected(), ui.app.get_info_name()), (0, "pics".into()));
        ui.key(Key::F3);

        // I hides it, and it stays hidden wherever the window goes.
        ui.type_key("i");
        assert!(!inspector_shown(&ui));
        ui.ctx.act(|b| b.go(elsewhere.clone()));
        ui.ctx.act(|b| b.go(pics.clone()));
        assert!(!inspector_shown(&ui));
        // The info button, or I again, shows it, elsewhere too.
        ui.app.invoke_toggle_inspector();
        assert!(inspector_shown(&ui));
        ui.ctx.act(|b| b.go(elsewhere.clone()));
        assert!(inspector_shown(&ui));
        // Typed into a field, I is a letter.
        ui.key_with_ctrl("f");
        ui.type_key("i");
        assert!(inspector_shown(&ui));
        assert_eq!(ui.app.get_filter_text(), "i");
        drop(ui);

        // Outside ~/Zyme it starts hidden; not in the trash either.
        let ui = window_with_home(&elsewhere, &scratch.0);
        assert!(!inspector_shown(&ui));
        drop(ui);

        // Not while picking or saving, even inside ~/Zyme, and I does nothing.
        let ui = window_with_home(&pics, &scratch.0);
        ui.ctx.act(|b| b.picking = Some(Pick::File(Vec::new())));
        ui.app.set_picking(true);
        assert!(!ui.app.get_info_shown());
        ui.type_key("i");
        ui.app.invoke_toggle_inspector();
        assert!(!ui.app.get_info_shown());
    }

    /// A 2×2 PNG carrying the text chunks `text`, as ComfyUI and A1111
    /// write them.
    fn picture_with_text(path: &Path, text: &[(&str, &str)]) {
        let file = fs::File::create(path).expect("png");
        let mut encoder = png::Encoder::new(io::BufWriter::new(file), 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        for (keyword, value) in text {
            encoder.add_text_chunk((*keyword).to_owned(), (*value).to_owned()).expect("text chunk");
        }
        encoder.write_header().expect("header").write_image_data(&[90; 16]).expect("pixels");
    }

    /// Clicks `name`, then waits for its metadata to be read and hands it to
    /// the inspector, as the window's loop does.
    fn click_and_read(
        ui: &Window,
        name: &str,
        read: &mut futures_channel::mpsc::UnboundedReceiver<inspector::ReadMetadata>,
    ) {
        ui.click(name);
        let started = std::time::Instant::now();
        let done = loop {
            if let Ok(done) = read.try_recv() {
                break done;
            }
            assert!(started.elapsed() < std::time::Duration::from_secs(5), "{name}'s metadata wasn't read");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert!(done.0.ends_with(name));
        ui.ctx.panes.borrow_mut().inspector.metadata_done(done, &ui.app);
    }

    fn meta_fields(ui: &Window) -> Vec<(String, String, String)> {
        ui.app
            .get_info_meta_fields()
            .iter()
            .map(|field| (field.heading.to_string(), field.label.to_string(), field.value.to_string()))
            .collect()
    }

    #[test]
    fn the_inspector_shows_a_pictures_embedded_metadata_anywhere() {
        i_slint_backend_testing::init_no_event_loop();
        scratch_cache();
        let scratch = Scratch::new("inspector-metadata", &[], &["home/Zyme/made", "elsewhere"]);
        let (home, elsewhere) = (scratch.0.join("home"), scratch.0.join("elsewhere"));
        let made = home.join("Zyme/made");
        let comfy = r#"{
            "3": {"class_type": "KSampler", "inputs": {"seed": 42, "steps": 20, "cfg": 7.5, "sampler_name": "euler",
                  "scheduler": "karras", "positive": ["6", 0], "negative": ["7", 0], "model": ["4", 0]}},
            "4": {"class_type": "CheckpointLoaderSimple", "inputs": {"ckpt_name": "sdxl.safetensors"}},
            "6": {"class_type": "CLIPTextEncode", "inputs": {"text": "a fox in snow", "clip": ["4", 1]}},
            "7": {"class_type": "CLIPTextEncode", "inputs": {"text": "blurry", "clip": ["4", 1]}}
        }"#;
        let workflow = format!(r#"{{"nodes": [{}]}}"#, "{},".repeat(400));
        picture_with_text(&made.join("comfy.png"), &[("prompt", comfy), ("workflow", &workflow)]);
        picture_with_text(
            &elsewhere.join("a1111.png"),
            &[("parameters", "a lighthouse\nNegative prompt: fog\nSteps: 30, Sampler: Euler a, Seed: 7")],
        );
        picture(&made.join("plain.png"), 4, 3);

        let ui = window_with_home(&made, &home);
        let (send, mut read) = futures_channel::mpsc::unbounded();
        ui.ctx.with(|panes| panes.inspector.metadata = Some(send));
        assert!(!ui.app.get_info_metadata(), "nothing selected");

        // ComfyUI's graph, in labelled fields, then the chunks themselves.
        click_and_read(&ui, "comfy.png", &mut read);
        assert!(ui.app.get_info_metadata() && ui.app.get_info_meta_open());
        let fields = meta_fields(&ui);
        let labelled: Vec<(&str, &str)> =
            fields.iter().take(7).map(|(_, label, value)| (label.as_str(), value.as_str())).collect();
        assert_eq!(
            labelled,
            [
                ("Prompt", "a fox in snow"),
                ("Negative prompt", "blurry"),
                ("Seed", "42"),
                ("Steps", "20"),
                ("CFG", "7.5"),
                ("Sampler", "euler"),
                ("Scheduler", "karras"),
            ]
        );
        assert_eq!(fields[0].0, "COMFYUI");
        let raw: Vec<&(String, String, String)> = fields.iter().skip_while(|(heading, ..)| heading != "RAW").collect();
        assert_eq!(raw.iter().map(|(_, label, _)| label.as_str()).collect::<Vec<_>>(), ["prompt", "workflow"]);
        assert!(raw[1].2.ends_with('…') && raw[1].2.chars().count() == 401, "a long value is cut short");
        let full = ui.app.get_info_meta_fields().iter().find(|field| field.label == "workflow").expect("workflow").full;
        assert_eq!(full, workflow.as_str(), "copy takes it whole");

        // Copy puts a value on the clipboard: pasted into the filter here.
        // Tall enough that every field is on screen, so the window has it.
        ui.app.window().set_size(LogicalSize::new(980.0, 3000.0));
        ElementHandle::find_by_accessible_label(&ui.app, "copy Seed")
            .next()
            .expect("a copy button")
            .invoke_accessible_default_action();
        ui.key_with_ctrl("f");
        ui.key_with_ctrl("v");
        assert_eq!(ui.app.get_filter_text(), "42");
        ui.key(Key::Escape);

        // A plain picture shows none.
        click_and_read(&ui, "plain.png", &mut read);
        assert!(!ui.app.get_info_metadata());
        assert_eq!(meta_fields(&ui), Vec::new());

        // Folded away, and remembered so.
        click_and_read(&ui, "comfy.png", &mut read);
        ui.app.invoke_toggle_meta();
        assert!(ui.app.get_info_metadata() && !ui.app.get_info_meta_open());
        assert!(ui.ctx.panes.borrow().snapshot().metadata_folded);
        assert!(ElementHandle::find_by_accessible_label(&ui.app, "copy Seed").next().is_none());
        ui.app.invoke_toggle_meta();
        assert!(ui.app.get_info_meta_open());

        // Outside your own folders too, the panel shown there: A1111's
        // parameters.
        ui.app.invoke_toggle_meta();
        ui.ctx.act(|b| b.go(elsewhere.clone()));
        ui.app.invoke_toggle_inspector();
        click_and_read(&ui, "a1111.png", &mut read);
        assert!(!ui.app.get_info_media(), "no tags or lineage here");
        let fields = meta_fields(&ui);
        assert_eq!(fields[0].0, "A1111");
        assert_eq!(
            fields.iter().take(5).map(|(_, label, value)| (label.as_str(), value.as_str())).collect::<Vec<_>>(),
            [
                ("Prompt", "a lighthouse"),
                ("Negative prompt", "fog"),
                ("Steps", "30"),
                ("Sampler", "Euler a"),
                ("Seed", "7")
            ]
        );
        assert!(!ui.app.get_info_meta_open(), "still folded");
        let mut next = Panes::new(browser_at(&made, Vec::new()), futures_channel::mpsc::unbounded().0);
        next.recall(Some(&ui.ctx.panes.borrow().snapshot()));
        assert!(next.inspector.meta_folded, "and so at the next launch");
    }

    #[test]
    fn the_inspector_tags_the_selected_pictures_and_shows_their_lineage() {
        i_slint_backend_testing::init_no_event_loop();
        scratch_cache();
        let scratch = Scratch::new("inspector-tags", &["Zyme/pics/notes.txt"], &["Zyme/pics"]);
        let pics = scratch.0.join("Zyme/pics");
        picture(&pics.join("a.png"), 4, 3);
        picture(&pics.join("b.png"), 4, 3);
        let mut doc = zyme_format::Document::new(1, 1);
        doc.derived_from = Some("a.png".to_owned());
        zyme_format::save(&pics.join("piece.zyme"), &mut doc).expect("piece");
        let tags_of = |name: &str| zyme_files::tags::FolderTags::load(&pics).expect("tags").of(name).to_vec();
        let shown_tags = |ui: &Window| -> Vec<(String, String)> {
            ui.app.get_info_tags().iter().map(|tag| (tag.name.to_string(), tag.partial.to_string())).collect()
        };
        let steps = |ui: &Window| -> Vec<(String, String, bool, String)> {
            ui.app
                .get_info_steps()
                .iter()
                .map(|step| (step.heading.to_string(), step.name.to_string(), step.found, step.note.to_string()))
                .collect()
        };
        let ui = window_with_home(&pics, &scratch.0);

        // One picture: its details, tags and lineage (nothing recorded).
        ui.click("a.png");
        assert!(ui.app.get_info_media() && ui.app.get_info_lineage() && ui.app.get_info_picture());
        assert_eq!((ui.app.get_info_name(), ui.app.get_info_kind()), ("a.png".into(), "PNG".into()));
        assert!(steps(&ui).is_empty());
        ui.app.invoke_add_tag(" torn  paper ".into());
        assert_eq!(tags_of("a.png"), ["torn paper"]);
        assert_eq!(shown_tags(&ui), [("torn paper".to_owned(), String::new())]);

        // Everything: the pictures among it are tagged, spelled as the
        // folder already spells it, and the tag off them all at once.
        ui.key_with_ctrl("a");
        assert_eq!((ui.app.get_info_heading(), ui.app.get_info_name()), ("4 SELECTED".into(), "4 items".into()));
        assert!(ui.app.get_info_media() && !ui.app.get_info_lineage() && !ui.app.get_info_picture());
        assert_eq!(shown_tags(&ui), [("torn paper".to_owned(), "1 of 3".to_owned())]);
        ui.app.invoke_add_tag("Torn Paper".into());
        ui.app.invoke_add_tag("blue".into());
        assert_eq!(tags_of("b.png"), ["torn paper", "blue"]);
        assert_eq!(tags_of("piece.zyme"), ["torn paper", "blue"]);
        assert!(tags_of("notes.txt").is_empty(), "only pictures are tagged");
        assert_eq!(shown_tags(&ui), [("blue".to_owned(), String::new()), ("torn paper".to_owned(), String::new())]);
        ui.app.invoke_remove_tag("TORN PAPER".into());
        ui.app.invoke_remove_tag("blue".into());
        assert!(!pics.join(zyme_files::tags::FILE).exists(), "an untagged folder is left as it was");
        ui.app.invoke_add_tag("   ".into());
        assert!(!ui.app.get_error().is_empty());

        // A Promise piece: made from a.png, found beside it.
        ui.click("piece.zyme");
        assert_eq!(steps(&ui), [("MADE FROM".to_owned(), "a.png".to_owned(), true, String::new())]);

        // A pulled picture: where it was fetched from.
        let mut record = zyme_files::tags::FolderTags::default();
        let fetched =
            zyme_files::tags::Fetched { url: "https://box/may/b.png".to_owned(), name: "may-b.png".to_owned() };
        record.fetched.insert("b.png".to_owned(), fetched);
        record.save(&pics).expect("record");
        ui.click("b.png");
        assert_eq!(
            steps(&ui),
            [("FETCHED FROM".to_owned(), "may-b.png".to_owned(), false, "https://box/may/b.png".to_owned())]
        );
        // Tagging it keeps where it came from.
        ui.app.invoke_add_tag("pulled".into());
        let record = zyme_files::tags::FolderTags::load(&pics).expect("record");
        assert_eq!((record.of("b.png"), record.fetched.contains_key("b.png")), (&["pulled".to_owned()][..], true));

        // A part Matte cut from the piece: its folder's record leads back
        // through the piece to a.png, and where it was fetched from stays.
        let made = zyme_files::tags::Derived { from: "piece.zyme".to_owned(), how: "zyme-matte u2netp".to_owned() };
        zyme_io::record_derived(&pics, [("b.png".to_owned(), made)]).expect("recorded");
        ui.click("a.png");
        ui.click("b.png");
        assert_eq!(
            steps(&ui),
            [
                ("MADE FROM".to_owned(), "piece.zyme".to_owned(), true, String::new()),
                (String::new(), "a.png".to_owned(), true, String::new()),
                ("FETCHED FROM".to_owned(), "may-b.png".to_owned(), false, "https://box/may/b.png".to_owned())
            ]
        );
        let record = zyme_files::tags::FolderTags::load(&pics).expect("record");
        assert_eq!(record.of("b.png"), ["pulled"], "recording kept the tags");

        // A tag file changed by another program (the library) shows at the next look.
        let mut record = zyme_files::tags::FolderTags::load(&pics).expect("record");
        record.add("b.png", "kept");
        std::thread::sleep(std::time::Duration::from_millis(20));
        record.save(&pics).expect("saved elsewhere");
        ui.click("b.png");
        assert_eq!(shown_tags(&ui), [("kept".to_owned(), String::new()), ("pulled".to_owned(), String::new())]);
    }

    #[test]
    fn outside_your_own_folders_the_inspector_shows_plain_details() {
        i_slint_backend_testing::init_no_event_loop();
        scratch_cache();
        let scratch = Scratch::new(
            "inspector-plain",
            &["usr/share/a.png", "home/.cache/b.png", "home/c.png"],
            &["usr/share", "home/.cache"],
        );
        let (share, home) = (scratch.0.join("usr/share"), scratch.0.join("home"));
        let ui = window_with_home(&share, &home);
        ui.type_key("i");
        assert!(inspector_shown(&ui));
        assert_eq!((ui.app.get_info_name(), ui.app.get_info_count()), ("share".into(), "1 picture".into()));

        ui.click("a.png");
        assert!(!ui.app.get_info_media() && !ui.app.get_info_lineage() && !ui.app.get_info_picture());
        assert_eq!((ui.app.get_info_name(), ui.app.get_info_kind()), ("a.png".into(), "PNG".into()));
        assert_eq!(
            ui.app.get_info_size(),
            listing::size_label("usr/share/a.png".len() as u64),
            "its contents are its name"
        );
        assert!(!ui.app.get_info_modified().is_empty());
        ui.app.invoke_add_tag("paper".into());
        assert!(!share.join(zyme_files::tags::FILE).exists(), "nothing written outside your own folders");

        // A hidden folder under home isn't one of your own either; home is.
        ui.ctx.act(|b| b.go(home.join(".cache")));
        ui.click("b.png");
        assert!(!ui.app.get_info_media());
        ui.ctx.act(|b| b.go(home.clone()));
        ui.click("c.png");
        assert!(ui.app.get_info_media());
    }

    #[test]
    fn tags_in_two_folders_show_in_the_sidebar_and_a_tag_view_gathers_them() {
        i_slint_backend_testing::init_no_event_loop();
        scratch_cache();
        let scratch = Scratch::new("tag-views", &["Zyme/one/notes.txt"], &["Zyme/one", "Zyme/two", "Zyme/.hidden"]);
        let (one, two) = (scratch.0.join("Zyme/one"), scratch.0.join("Zyme/two"));
        picture(&one.join("a.png"), 4, 3);
        picture(&one.join("b.png"), 4, 3);
        picture(&two.join("c.png"), 4, 3);
        picture(&scratch.0.join("Zyme/.hidden/d.png"), 4, 3);
        let sidebar = |ui: &Window| -> Vec<(String, String, bool)> {
            ui.app.get_tags().iter().map(|tag| (tag.name.to_string(), tag.count.to_string(), tag.current)).collect()
        };
        let crumbs = |ui: &Window| -> Vec<String> {
            ui.app.get_first_crumbs().iter().map(|crumb| crumb.name.to_string()).collect()
        };
        let ui = window_with_home(&one, &scratch.0);
        // Browsing follows the tags; the first tick walks ~/Zyme.
        ui.ctx.with(|panes| {
            panes.follow_tags = true;
            panes.follow_disk();
        });
        assert!(sidebar(&ui).is_empty(), "nothing tagged yet: no TAGS");

        // Tagged in two folders in the inspector: one tag, spelled as first
        // typed, with the count of both.
        ui.click("a.png");
        ui.app.invoke_add_tag("Paper".into());
        ui.ctx.act(|b| b.go(two.clone()));
        ui.click("c.png");
        ui.app.invoke_add_tag("paper".into());
        assert_eq!(zyme_files::tags::FolderTags::load(&two).expect("tags").of("c.png"), ["Paper"]);
        assert_eq!(sidebar(&ui), [("Paper".to_owned(), "2".to_owned(), false)]);
        // A hidden folder's tags aren't gathered.
        let mut hidden = zyme_files::tags::FolderTags::default();
        hidden.add("d.png", "paper");
        hidden.save(&scratch.0.join("Zyme/.hidden")).expect("hidden tags");
        ui.ctx.with(|panes| _ = panes.follow_disk());
        assert_eq!(sidebar(&ui), [("Paper".to_owned(), "2".to_owned(), false)]);

        // Clicking it: both folders' pictures, in the grid, the path reading
        // the tag's name, its row marked.
        ui.click("Paper");
        assert_eq!(names(ui.ctx.panes.borrow().active()), ["a.png", "c.png"]);
        assert!(ui.ctx.panes.borrow().active().grid && ui.app.get_in_tag() && !ui.app.get_can_up());
        assert_eq!(crumbs(&ui), ["Paper"]);
        assert_eq!(sidebar(&ui), [("Paper".to_owned(), "2".to_owned(), true)]);
        assert_eq!(
            (ui.app.get_info_heading(), ui.app.get_info_name(), ui.app.get_info_count()),
            ("TAG".into(), "Paper".into(), "2 pictures".into())
        );

        // Not a folder: no new folder, paste or drops into it.
        ui.app.invoke_start_prompt("new folder".into());
        assert_eq!(ui.app.get_prompt(), "");
        ui.ctx.act(|b| {
            b.clipboard = Clipboard::at(&scratch.0);
            b.clipboard.write(&Clip { paths: vec![one.join("b.png")], how: Paste::Copy }).expect("clip");
        });
        assert!(!ui.app.get_can_paste() && !ui.app.get_takes_drops());
        assert_eq!(ui.ctx.panes.borrow().active().landing("pane", 0), None);

        // The large view and the arrows step across folders.
        ui.click("a.png");
        ui.type_key(" ");
        ui.key(Key::RightArrow);
        assert_eq!(ui.ctx.panes.borrow().active().viewing.as_deref(), Some(two.join("c.png").as_path()));
        ui.key(Key::Escape);

        // The inspector works on its pictures: c.png's folder, its tags,
        // and the tag taken off it there leaves the view.
        ui.click("c.png");
        assert!(ui.app.get_info_media());
        assert!(ui.app.get_info_folder().ends_with("Zyme/two"), "{}", ui.app.get_info_folder());
        ui.app.invoke_remove_tag("paper".into());
        assert_eq!(names(ui.ctx.panes.borrow().active()), ["a.png"]);
        assert_eq!(sidebar(&ui), [("Paper".to_owned(), "1".to_owned(), true)]);

        // A tag added elsewhere shows on the tick.
        let mut more = zyme_files::tags::FolderTags::load(&one).expect("tags");
        more.add("b.png", "PAPER");
        more.save(&one).expect("tagged elsewhere");
        ui.ctx.with(|panes| _ = panes.follow_disk());
        assert_eq!(names(ui.ctx.panes.borrow().active()), ["a.png", "b.png"]);
        assert_eq!(sidebar(&ui), [("Paper".to_owned(), "2".to_owned(), true)]);

        // Show in folder: the picture's own folder, with it selected; back
        // returns to the tag view.
        ui.click("b.png");
        ui.app.invoke_show_in_folder();
        {
            let panes = ui.ctx.panes.borrow();
            let b = panes.active();
            assert!(b.tag.is_none() && b.dir == one);
            assert_eq!(b.selected(), [one.join("b.png")]);
        }
        assert!(!ui.app.get_in_tag());
        ui.app.invoke_back();
        assert_eq!(ui.ctx.panes.borrow().active().tag.as_deref(), Some("Paper"));
    }

    #[test]
    fn the_pickers_have_no_tags() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new("tag-pickers", &[], &["Zyme/one"]);
        let one = scratch.0.join("Zyme/one");
        picture(&one.join("a.png"), 4, 3);
        let mut tags = zyme_files::tags::FolderTags::default();
        tags.add("a.png", "paper");
        tags.save(&one).expect("tags");
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut picker = Browser::new(Some(Pick::File(Vec::new())), Thumbnailer::new(send.clone()));
        picker.zyme = Some(scratch.0.join("Zyme"));
        let mut panes = Panes::new(picker, send);
        assert!(panes.active().tagged.is_none());
        assert!(!panes.active_mut().open_tag("paper", true), "no tag views while picking");
    }

    /// A window on `dir` (home `home`) that pulls from a local HTTP folder
    /// of `files`, and where its pull reports.
    fn pulling_window(
        dir: &Path,
        home: &Path,
        files: &[&str],
    ) -> (Window, futures_channel::mpsc::UnboundedReceiver<zyme_files::pull::Event>) {
        let ui = window_with_home(dir, home);
        let (send, events) = futures_channel::mpsc::unbounded();
        ui.ctx.with(|panes| {
            panes.pull.server = zyme_files::pull::test_server::serve(files);
            panes.pull.send = Some(send);
        });
        (ui, events)
    }

    /// Runs the pull's reports through the panes as the UI thread does,
    /// until `done` says so.
    fn run_pull(
        ui: &Window,
        events: &mut futures_channel::mpsc::UnboundedReceiver<zyme_files::pull::Event>,
        done: impl Fn(&Panes) -> bool,
    ) {
        let started = std::time::Instant::now();
        while !done(&ui.ctx.panes.borrow()) {
            assert!(started.elapsed() < std::time::Duration::from_secs(20), "the pull didn't finish");
            match events.try_recv() {
                Ok(event) => {
                    let mut panes = ui.ctx.panes.borrow_mut();
                    panes.pull_event(event);
                    panes.present(&ui.app);
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
    }

    fn top_level_files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .expect("read")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn pull_brings_new_pictures_into_the_open_folder_and_a_second_pull_skips_them() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new("pull", &["Zyme/pics/sorted/p00.jpg"], &["Zyme/pics/sorted"]);
        let pics = scratch.0.join("Zyme/pics");
        let server: Vec<String> = (0..25).map(|i| format!("p{i:02}.jpg")).collect();
        let server: Vec<&str> = server.iter().map(String::as_str).collect();
        let (ui, mut events) = pulling_window(&pics, &scratch.0, &server);

        // Nothing selected in a folder of your own: offered, at 50.
        assert!(ui.app.get_info_pull() && !ui.app.get_info_pulling());
        assert_eq!(ui.app.get_info_pull_count(), "50");
        assert!(ElementHandle::find_by_accessible_label(&ui.app, "how many to pull").next().is_some());

        // Pull 20: twenty new ones, shown as they land, each with where it came from.
        ui.app.set_info_pull_count("20".into());
        ui.app.invoke_pull("20".into());
        assert!(ui.app.get_info_pulling());
        run_pull(&ui, &mut events, |panes| !panes.pull.running());
        assert_eq!(ui.app.get_info_pull_status(), "Pulled 20");
        assert!(!ui.app.get_info_pull_alarm());
        let landed: Vec<String> = top_level_files(&pics).into_iter().filter(|name| name.ends_with(".jpg")).collect();
        assert_eq!(landed.len(), 20);
        assert!(!landed.contains(&"p00.jpg".to_owned()), "p00.jpg was in a subfolder: not pulled again");
        let shown = ui.ctx.panes.borrow().active().entries.iter().filter(|entry| entry.kind == "jpg").count();
        assert_eq!(shown, 20, "the listing shows them");
        assert_eq!(ui.app.get_info_count(), "20 pictures");
        let record = zyme_files::tags::FolderTags::load(&pics).expect("record");
        assert_eq!(record.fetched.len(), 20);
        let server_url = ui.ctx.panes.borrow().pull.server.clone();
        assert_eq!(record.fetched[&landed[0]].url, format!("{server_url}{}", landed[0]));

        // A second pull of 20: only the four that aren't here.
        ui.app.invoke_pull("20".into());
        run_pull(&ui, &mut events, |panes| !panes.pull.running());
        assert_eq!(ui.app.get_info_pull_status(), "Pulled 4 of 20: only 4 were new");
        assert_eq!(top_level_files(&pics).iter().filter(|name| name.ends_with(".jpg")).count(), 24);

        // Out of range: brought into it.
        ui.app.invoke_pull("900".into());
        assert_eq!(ui.app.get_info_pull_count(), "500");
        run_pull(&ui, &mut events, |panes| !panes.pull.running());
        assert_eq!(ui.app.get_info_pull_status(), "Nothing new on the server");

        // Not a number: said, nothing started.
        ui.app.invoke_pull("lots".into());
        assert!(!ui.app.get_info_pulling());
        assert!(ui.app.get_error().contains("number"));

        // With something selected it isn't offered.
        ui.click(&landed[0]);
        assert!(!ui.app.get_info_pull());
    }

    #[test]
    fn a_cancelled_pull_keeps_what_arrived_and_goes_on_into_its_folder_from_elsewhere() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new("pull-cancel", &[], &["Zyme/more", "Zyme/pics"]);
        let (more, pics) = (scratch.0.join("Zyme/more"), scratch.0.join("Zyme/pics"));
        let server: Vec<String> = (0..500).map(|i| format!("q{i:03}.png")).collect();
        let server: Vec<&str> = server.iter().map(String::as_str).collect();
        let (ui, mut events) = pulling_window(&more, &scratch.0, &server);

        ui.app.invoke_pull("500".into());
        // Away to another folder: it goes on into `more`, and says so.
        ui.ctx.act(|b| b.go(pics.clone()));
        run_pull(&ui, &mut events, |_| !top_level_files(&more).iter().all(|name| name.starts_with('.')));
        assert!(ui.app.get_info_pull() && ui.app.get_info_pulling(), "shown while it runs");
        run_pull(&ui, &mut events, |_| ui.app.get_info_pull_status().ends_with(" into more"));
        assert!(ui.app.get_info_pull_status().starts_with("Pulling "), "{}", ui.app.get_info_pull_status());
        // One at a time: pics gets nothing.
        ui.app.invoke_pull("5".into());
        ui.app.invoke_cancel_pull();
        run_pull(&ui, &mut events, |panes| !panes.pull.running());
        assert!(top_level_files(&pics).is_empty());
        assert_eq!(ui.app.get_info_pull_status(), "", "the note stays with its folder");

        // Back in `more`: what arrived stays, nothing half-written.
        ui.ctx.act(|b| b.go(more.clone()));
        let status = ui.app.get_info_pull_status().to_string();
        let kept: Vec<String> = top_level_files(&more).into_iter().filter(|name| name.ends_with(".png")).collect();
        assert_eq!(status, format!("Cancelled: pulled {} of 500", kept.len()));
        assert!(!kept.is_empty() && kept.len() < 500);
        assert!(top_level_files(&more).iter().all(|name| !name.ends_with(".part")));
        assert_eq!(zyme_files::tags::FolderTags::load(&more).expect("record").fetched.len(), kept.len());
    }

    #[test]
    fn pull_goes_into_any_writable_folder_asking_first_in_hidden_ones_and_never_in_the_pickers() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new("pull-where", &[], &["home/Zyme/pics", "home/.hidden/deep", "elsewhere", "locked"]);
        let home = scratch.0.join("home");
        let pics = home.join("Zyme/pics");
        picture(&pics.join("a.png"), 4, 3);
        let mut tags = zyme_files::tags::FolderTags::default();
        tags.add("a.png", "paper");
        tags.save(&pics).expect("tags");
        let pictures = |dir: &Path| top_level_files(dir).into_iter().filter(|name| name.ends_with(".jpg")).count();

        // Outside home: offered, and it pulls, asking nothing.
        let elsewhere = scratch.0.join("elsewhere");
        let (ui, mut events) = pulling_window(&elsewhere, &home, &["x.jpg"]);
        ui.app.invoke_toggle_inspector();
        assert!(ui.app.get_info_shown() && ui.app.get_info_pull());
        ui.app.invoke_pull("5".into());
        assert_eq!(ui.app.get_asking(), "");
        run_pull(&ui, &mut events, |panes| !panes.pull.running());
        assert_eq!(pictures(&elsewhere), 1);
        assert_eq!(ui.app.get_info_pull_status(), "Pulled 1 of 5: only 1 was new");
        drop(ui);

        // Inside a hidden folder: offered, but asked first. Cancel pulls nothing.
        let deep = home.join(".hidden/deep");
        let (ui, mut events) = pulling_window(&deep, &home, &["x.jpg"]);
        ui.app.invoke_toggle_inspector();
        assert!(ui.app.get_info_pull());
        ui.app.invoke_pull("5".into());
        assert!(!ui.ctx.panes.borrow().pull.running());
        assert_eq!(
            ui.app.get_asking(),
            "deep is a hidden folder, where settings are kept. Pull pictures into it anyway?"
        );
        assert_eq!(ui.app.get_ask_label(), "pull anyway");
        ui.app.invoke_ask_cancelled();
        assert_eq!(ui.app.get_asking(), "");
        assert!(!ui.ctx.panes.borrow().pull.running());
        assert_eq!(pictures(&deep), 0);
        // Asked again, and pulled anyway.
        ui.app.invoke_pull("5".into());
        assert_ne!(ui.app.get_asking(), "");
        ui.app.invoke_ask_confirmed();
        assert_eq!(ui.app.get_asking(), "");
        run_pull(&ui, &mut events, |panes| !panes.pull.running());
        assert_eq!(pictures(&deep), 1);
        drop(ui);

        // A folder that can't be written: said, nothing started. (Root writes
        // anywhere, so there's nothing to see when the tests run as root.)
        let locked = scratch.0.join("locked");
        let unlocked = fs::metadata(&locked).expect("locked").permissions();
        let mut readonly = unlocked.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&locked, readonly).expect("lock");
        if fs::write(locked.join("probe"), "").is_err() {
            let (ui, _events) = pulling_window(&locked, &home, &["x.jpg"]);
            ui.app.invoke_pull("5".into());
            assert!(!ui.ctx.panes.borrow().pull.running());
            assert_eq!(ui.app.get_error(), "can't pull into locked: permission denied");
            assert_eq!(ui.app.get_asking(), "");
        }
        fs::set_permissions(&locked, unlocked).expect("unlock");

        // A tag view: not a folder.
        let (ui, _events) = pulling_window(&pics, &home, &["x.jpg"]);
        assert!(ui.app.get_info_pull());
        ui.ctx.with(|panes| _ = panes.tagged.borrow_mut().refresh());
        ui.ctx.act(|b| _ = b.open_tag("paper", true));
        assert!(!ui.app.get_info_pull());
        ui.app.invoke_pull("5".into());
        assert!(!ui.ctx.panes.borrow().pull.running());
        drop(ui);

        // Picking: no way to start one.
        let ui = window_with_home(&pics, &home);
        ui.ctx.act(|b| b.picking = Some(Pick::File(Vec::new())));
        ui.app.set_picking(true);
        assert!(!ui.app.get_info_pull());
        ui.app.invoke_pull("5".into());
        assert!(!ui.ctx.panes.borrow().pull.running());
    }

    /// A window on `dir` (home `home`, `~/Zyme` `home/Zyme`) following the
    /// scratch `io.json` that Promise (an input and an output) and Brush
    /// designer (an output only) have joined.
    fn io_window(dir: &Path, home: &Path, root: &Path) -> (Window, zyme_io::Config) {
        let config = zyme_io::Config::at(root.join("config/zyme/io.json"), home.join("Zyme"));
        assert!(config.join("promise", true).1.is_none());
        assert!(config.join("brush-designer", false).1.is_none());
        let ui = window_with_home(dir, home);
        ui.ctx.with(|panes| {
            let mut roles = panes.roles.borrow_mut();
            roles.home = Some(home.to_owned());
            roles.watch = Some(Watch::new(config.clone()));
            drop(roles);
            panes.restyle();
        });
        (ui, config)
    }

    /// What row `name` of the first pane's badges say: (inputs, outputs).
    fn badges_of(ui: &Window, name: &str) -> (String, String) {
        let row = ui.app.get_first_rows().iter().find(|row| row.name == name).expect(name);
        (row.inputs.to_string(), row.outputs.to_string())
    }

    fn elsewhere(ui: &Window) -> Vec<(String, String, String)> {
        ui.app
            .get_elsewhere()
            .iter()
            .map(|place| (place.name.to_string(), place.inputs.to_string(), place.outputs.to_string()))
            .collect()
    }

    fn hover(ui: &Window, label: &str) {
        let (x, y) = ui.centre(label);
        ui.send(WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
    }

    #[test]
    fn badges_menus_and_the_sidebar_follow_io_json_both_ways() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new(
            "io",
            &["home/Desktop/note.txt"],
            &["home/Zyme/pics", "home/Zyme/cutouts", "home/Desktop/refs", "home/Desktop/more"],
        );
        let home = scratch.0.join("home");
        let zyme = home.join("Zyme");
        let (pics, refs, desktop) = (zyme.join("pics"), home.join("Desktop/refs"), home.join("Desktop"));
        let (ui, config) = io_window(&zyme, &home, &scratch.0);
        // Joined at the defaults, Promise draws from ~/Zyme itself; pointed
        // at `pics`, a folder in it carries the input.
        config.join("promise", true).0.set_input(pics.clone()).expect("set");
        assert!(ui.ctx.panes.borrow_mut().follow_disk());

        // ~/Zyme as a grid: pics carries Promise's `in`, its output `out`
        // (named after the app); hovering a badge says whose it is.
        ui.ctx.act(|b| b.set_layout(true));
        assert_eq!(badges_of(&ui, "pics"), ("Input for Promise".to_owned(), String::new()));
        assert_eq!(badges_of(&ui, "Promise"), (String::new(), "Output for Promise".to_owned()));
        assert_eq!(badges_of(&ui, "Brush designer"), (String::new(), "Output for Brush designer".to_owned()));
        assert_eq!(badges_of(&ui, "cutouts"), Default::default());
        hover(&ui, "in badge");
        assert_eq!(ui.app.get_tip_text(), "Input for Promise");
        ui.send(WindowEvent::PointerMoved { position: LogicalPosition::new(5.0, 600.0) });
        assert_eq!(ui.app.get_tip_text(), "");
        // In the list, after the name, the same.
        ui.ctx.act(|b| b.set_layout(false));
        assert_eq!(badges_of(&ui, "pics"), ("Input for Promise".to_owned(), String::new()));
        hover(&ui, "in badge");
        assert_eq!(ui.app.get_tip_text(), "Input for Promise");
        assert!(elsewhere(&ui).is_empty(), "everything's in ~/Zyme");

        // With nothing selected, the inspector says the open folder's roles.
        ui.ctx.act(|b| _ = b.open_dir(&pics, true));
        assert!(ui.app.get_info_io());
        assert_eq!(ui.app.get_info_inputs(), "Input for Promise");
        assert_eq!(ui.app.get_info_outputs(), "");
        assert!(ui.app.get_io_menu(), "empty space's menu is the open folder's");
        ui.app.invoke_app_menu("input".into());
        let items: Vec<_> =
            ui.app.get_app_items().iter().map(|item| (item.label.to_string(), item.shortcut.to_string())).collect();
        assert_eq!(
            items,
            [("Promise".to_owned(), "✓".to_owned())],
            "only apps that take an input, the current one checked"
        );
        ui.app.invoke_app_menu("output".into());
        let ids: Vec<_> = ui.app.get_app_items().iter().map(|item| item.id.to_string()).collect();
        assert_eq!(ids, ["brush-designer", "promise"]);
        assert!(ui.app.get_has_apps() && ui.app.get_has_input_apps());

        // A folder on the Desktop: "Use as input for ▸ Promise" moves the
        // badge, writes only Promise's input, and lists it under the places.
        ui.ctx.act(|b| _ = b.open_dir(&desktop, true));
        ui.ctx.act(|b| b.select_only(desktop.join("note.txt")));
        assert!(!ui.app.get_io_menu(), "a file isn't a folder");
        ui.ctx.act(Browser::select_all);
        assert!(!ui.app.get_io_menu(), "nor are several things");
        assert!(!ui.app.get_info_io());
        ui.ctx.act(|b| b.select_only(refs.clone()));
        assert!(ui.app.get_io_menu());
        ui.app.invoke_app_menu("input".into());
        assert!(ui.app.get_app_items().iter().all(|item| item.shortcut.is_empty()));
        ui.app.invoke_use_as("input".into(), "promise".into());
        assert_eq!(ui.app.get_error(), "");
        let entries = config.read().expect("read");
        assert_eq!(entries["promise"].input.as_deref(), Some(refs.as_path()));
        assert_eq!(entries["promise"].output, zyme.join("Promise"), "only the input changed");
        assert_eq!(badges_of(&ui, "refs"), ("Input for Promise".to_owned(), String::new()));
        assert_eq!(elsewhere(&ui), [("refs".to_owned(), "Input for Promise".to_owned(), String::new())]);
        // Its output too: one row, both badges.
        ui.app.invoke_use_as("output".into(), "brush-designer".into());
        assert_eq!(
            elsewhere(&ui),
            [("refs".to_owned(), "Input for Promise".to_owned(), "Output for Brush designer".to_owned())]
        );
        // An app that takes no input can't be given one.
        ui.app.invoke_use_as("input".into(), "brush-designer".into());
        assert!(!ui.app.get_error().is_empty());

        // The section opens its folder, marked while it's open.
        ui.ctx.act(|b| _ = b.open_dir(&zyme, true));
        assert!(!ui.app.get_elsewhere().iter().any(|place| place.current));
        ui.app.invoke_go_elsewhere(0);
        assert_eq!(ui.ctx.panes.borrow().active().dir, refs);
        assert!(ui.app.get_elsewhere().row_data(0).is_some_and(|place| place.current));
        assert_eq!(ui.app.get_info_inputs(), "Input for Promise");

        // Changed elsewhere (Promise's settings, Connections): the next tick
        // follows it, badges, section and all.
        let mut promise = config.join("promise", true).0;
        promise.set_input(pics.clone()).expect("set");
        config
            .change(|entries| entries.get_mut("brush-designer").expect("joined").output = zyme.join("Brush designer"))
            .expect("change");
        assert!(ui.ctx.panes.borrow_mut().follow_disk());
        ui.ctx.with(|_| {});
        assert!(elsewhere(&ui).is_empty());
        assert_eq!(ui.app.get_info_inputs(), "");
        ui.ctx.act(|b| _ = b.open_dir(&zyme, true));
        assert_eq!(badges_of(&ui, "pics"), ("Input for Promise".to_owned(), String::new()));
        assert!(!ui.ctx.panes.borrow_mut().follow_disk(), "nothing more changed");
    }

    #[test]
    fn roles_are_only_in_your_own_folders_and_never_in_the_pickers() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new("io-where", &[], &["home/Zyme/pics", "home/.hidden/in", "elsewhere/in"]);
        let home = scratch.0.join("home");
        let zyme = home.join("Zyme");
        let (hidden, outside) = (home.join(".hidden/in"), scratch.0.join("elsewhere/in"));

        // Outside home and in a hidden folder: no badges, no menu, nothing in
        // the inspector; the sidebar lists the folder all the same.
        let (ui, config) = io_window(&zyme, &home, &scratch.0);
        let mut promise = config.join("promise", true).0;
        promise.set_input(hidden.clone()).expect("set");
        promise.set_output(outside.clone()).expect("set");
        assert!(ui.ctx.panes.borrow_mut().follow_disk());
        for dir in [&hidden, &outside] {
            let parent = dir.parent().expect("parent");
            ui.ctx.act(|b| _ = b.open_dir(parent, true));
            assert_eq!(badges_of(&ui, "in"), Default::default());
            ui.ctx.act(|b| b.select_only(dir.to_path_buf()));
            assert!(!ui.app.get_io_menu());
            ui.ctx.act(|b| _ = b.open_dir(dir, true));
            assert!(!ui.app.get_io_menu());
            assert!(!ui.app.get_info_io());
        }
        assert_eq!(elsewhere(&ui).len(), 2);
        drop(ui);

        // A tag view: not a folder.
        let mut tags = zyme_files::tags::FolderTags::default();
        tags.add("a.png", "paper");
        picture(&zyme.join("pics/a.png"), 4, 3);
        tags.save(&zyme.join("pics")).expect("tags");
        let (ui, _) = io_window(&zyme, &home, &scratch.0);
        ui.ctx.with(|panes| _ = panes.tagged.borrow_mut().refresh());
        ui.ctx.act(|b| _ = b.open_tag("paper", true));
        assert!(!ui.app.get_io_menu());
        assert!(!ui.app.get_info_io());
        drop(ui);

        // Picking: no badges, no menu, however io.json reads.
        let config = zyme_io::Config::at(scratch.0.join("config/zyme/io.json"), zyme.clone());
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut picker = Browser::new(Some(Pick::File(Vec::new())), Thumbnailer::new(send));
        picker.zyme = Some(zyme.clone());
        assert!(picker.open_dir(&zyme, false));
        let ui = Window::new(picker);
        ui.app.set_picking(true);
        ui.ctx.with(|panes| {
            panes.roles.borrow_mut().home = Some(home.clone());
            panes.roles.borrow_mut().watch = Some(Watch::new(config.clone()));
            panes.restyle();
        });
        assert!(ui.ctx.panes.borrow().active().roles.is_none());
        assert_eq!(badges_of(&ui, "Promise"), Default::default());
        assert!(!ui.app.get_io_menu());
        assert!(!ui.app.get_info_io());
    }
}
