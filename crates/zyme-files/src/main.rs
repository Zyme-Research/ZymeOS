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
//! (`zyme_filing::clipboard`), so a file cut here pastes on the desktop or in
//! another window. Paste is enabled from what's on it, read again after
//! every action and once a second, so a cut made elsewhere shows.
//!
//! The open folder follows the disk on that same one-second timer: a stamp
//! of its names, kinds and times (`zyme_filing::listing::Stamp`, shared with
//! the desktop) is compared, and the folder is read again
//! only when it changed. The selection, the scroll position, the filter and
//! any rename or new-folder prompt stay as they are, as does a name being
//! typed in the save dialog; a file whose time changed gets a fresh
//! thumbnail.
//!
//! `zyme-files --show-pull` opens on `~/Zyme` with the inspector shown and
//! its Pull marked in the alarm hue until the first pull starts: how
//! Hello's welcome shows a new person where their pictures come from
//! ([341]). No app can point at a control in another's window, so Files
//! marks its own.
//!
//! `zyme-files --trash` opens on the trash, which is also a place in the
//! sidebar (never while picking or saving). There the items are listed by
//! their original names, with the folder each came from and when it was
//! deleted, and the actions are the trash's own (`zyme_filing::ops`): Put
//! back, Delete forever and Empty trash, the last two asked first in the
//! bottom bar, as "Replace?" is. Pasting, renaming and new folders aren't
//! offered there. The trash is followed on the same one-second timer, by
//! what it holds.
//!
//! Things are dragged within the window with Slint's `DragArea` and
//! `DropArea`: a drag carries the selection's paths, and can be let go on a
//! folder in the listing, a place in the sidebar or a step of the path. A
//! drop moves (Ctrl copies) through `zyme_filing::ops::paste`, off the UI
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
//! A double-click or Enter on a `.zyme` opens it in Z (a Viz board in Viz)
//! through `zyme_filing::opener`, as the desktop does, each in its own
//! window. One on a picture (PNG, JPEG, WebP, and a `.zyme` flattened
//! where Z can't be started) opens it in Look (`zyme-look`), in a window, handed the
//! pictures the listing shows in its order so its arrows step as Files'
//! would (`zyme_filing::look`). Space is the quick look: the picture large
//! over its pane, read on a thread of its own as the library did; Left and
//! Right step to the previous or next picture in the listing's order, and
//! Esc, Space or a click close it, leaving that picture selected. Where
//! Look can't be started, a double-click shows the large view instead.
//! A Gallery exhibition (`.gal`, [534]) shows Gallery's icon and opens in
//! Gallery as a read-only visit ([`exhibition`]).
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
//! TAGS makes, renames and deletes tags itself ([397]): New tag… names one
//! before any picture has it (kept beside the tag keys, listed at 0 until
//! deleted); Rename and Delete rewrite every folder's tag file in
//! `~/Zyme`'s tree (`zyme_filing::tags::rename_everywhere`, renaming onto a
//! tag in use merging the two, asked first; Delete asked first, saying how
//! many pictures have it), a tag's key following it; and pictures dragged
//! onto a tag are given it.
//!
//! The number keys tag ([`keyed`], [396]): a tag's right-click menu in TAGS
//! gives it a key, 1–9 or 0 (Set key…, then the number; Clear key), shown
//! beside its name, and that key pressed alone puts the tag on the large
//! view's picture, the selection, or with nothing selected the picture
//! under the pointer, or takes it off when every one has it. Only pictures
//! in your own folders, never in the trash or the pickers, nor while a text
//! field has the keys. The keys are kept in `settings.json`, the same in
//! every folder. `?` opens the Keys sheet, the number keys among its rows.
//!
//! Pull ([`pulling`]) is in the inspector with nothing selected, in any
//! folder you can write to, asked first in a hidden one: that many random pictures from the server that aren't in the
//! folder or its subfolders yet, into its top level, on a thread of its own
//! (`crate::pull`). The listing keeps working and they show as they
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
//!
//! DRIVES ([192]) lists the drives plugged in (`zyme_filing::drives`),
//! browsing and picking alike, followed on the same tick: a mounted one
//! opens on a click and has "eject" beside it; an internal disk not
//! mounted is muted and mounts on a click, off the UI thread, then opens.
//! Eject takes any pane off the drive first. The session mounts removable
//! drives as they arrive, so Files never does that by itself.

mod browser;
mod exhibition;
mod inspector;
mod keyed;
mod orb;
mod panes;
mod places;
mod pull;
mod pulling;
mod roles;
mod run;
mod settings;
mod tagged;
mod wire;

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

use zyme_filing::clipboard::{self, Clip, Clipboard, Pasted};
use zyme_filing::drives::{self, Drive};
use zyme_filing::kinds;
use zyme_filing::listing::{self, Column, Entry, Stamp};
use zyme_filing::look;
use zyme_filing::ops::{self, Paste, TrashItem};
use zyme_filing::tag_keys::{self, Toggle};
use zyme_filing::tags::{self, Listed};
use zyme_thumbs::{self as thumbs, RgbaImage, Thumbnailer};

#[cfg(test)]
use browser::df_free;
use browser::{Ask, Browser, Pick, Prompt, count, home_relative};
use inspector::Inspector;
use keyed::TagKeys;
use panes::Panes;
use places::Places;
use pulling::Pull;
use roles::Roles;
use run::run;
use settings::{Folded, Remembered, Settings};
use tagged::Tagged;
use wire::{Ctx, wire};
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

const USAGE: &str = "usage: zyme-files [PATH]\n       zyme-files --trash\n       zyme-files --show-pull\n       zyme-files --pick [--title TITLE] [--kind KIND] [--ext png,jpg] [PATH]\n       zyme-files --pick --folder [--title TITLE] [PATH]\n       zyme-files --save [--title TITLE] [--name NAME] [--ext zyme] [FOLDER]";

#[derive(Default)]
struct Options {
    start: Option<PathBuf>,
    trash: bool,
    show_pull: bool,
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
            Some("--show-pull") => options.show_pull = true,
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
/// home, the usual folders that exist here (with `~/Themes`, where custom
/// themes live, [488]), then the top of the tree, then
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
        ("Themes", home.as_ref().map(|home| home.join("Themes"))),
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

#[cfg(test)]
mod tests;
