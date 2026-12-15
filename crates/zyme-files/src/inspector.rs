//! The inspector: a panel on the right of the window carrying what the
//! library's right panel did for a selection (`decisions-log.md`,
//! 2026-10-23). One for the window, showing the active pane.
//!
//! It's shown by default while the open folder is inside `~/Zyme` and hidden
//! elsewhere; once toggled (the info button, or I) it stays as set for the
//! rest of the session, wherever the panes go. Never while picking or saving.
//!
//! Media features appear only in your own folders: under the home folder and
//! outside hidden folders ([`own_folder`]). There, a selection of pictures
//! shows its tags (`zyme_filing::tags`, written to the folder's
//! `.zyme-library.json` for every selected picture at once) and one picture
//! its lineage (`zyme_filing::lineage`): a strip for the piece and one per
//! sourced layer, or, for a pulled picture, where it was fetched from.
//! Elsewhere, and for a selection with no pictures in it, the panel gives
//! only the plain details: name, kind, size and modified. With nothing
//! selected, the open folder's name and how many pictures it holds.
//!
//! One picture anywhere (not only your own: it's read, never written) also
//! shows the metadata embedded in it, if it has any (`zyme_filing::metadata`):
//! a ComfyUI or A1111 recipe in labelled fields, then every text field raw,
//! each with Copy. It's read on a thread of its own, only for the one
//! picture selected, and folded away or not as last chosen
//! (`files.json`'s `metadata_folded`).
//!
//! In a tag view the selection comes from many folders: each picture's tags
//! are its own folder's, and one picture says which folder that is, with
//! "show in folder" to go there. Tags are read and written through the
//! window's one [`Tagged`], so a typed tag takes the spelling it already has
//! anywhere in `~/Zyme`, and the sidebar's TAGS follow at once.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use futures_channel::mpsc::UnboundedSender;
use slint::{Image, Model, ModelRc, SharedString, VecModel};
use zyme_filing::listing::{self, Entry};
use zyme_filing::metadata::{self, Group};
use zyme_filing::tag_keys::{self, Toggle};
use zyme_filing::{lineage, tags};
use zyme_thumbs::{self as thumbs, Thumbnailer};

use crate::tagged::{MAX_FOLDERS, Tagged};
use crate::{App, Browser, LineStep, MetaField, SelectedTag, count, home_relative, to_image};

/// The picture's height in the panel, in logical pixels.
const PICTURE: f32 = 180.0;

/// What the inspector tags and shows lineage for: what can be thumbnailed,
/// as the library's pictures are.
fn is_picture(entry: &Entry) -> bool {
    !entry.dir && thumbs::can_thumbnail(&entry.kind)
}

/// One of your own folders: under `home`, and not in a hidden folder there.
/// Only these get tags and lineage; elsewhere Files is a plain file browser.
pub fn own_folder(dir: &Path, home: &Path) -> bool {
    dir.strip_prefix(home)
        .is_ok_and(|rest| rest.components().all(|part| !part.as_os_str().to_string_lossy().starts_with('.')))
}

/// "1 picture", "12 pictures".
fn pictures(n: usize) -> String {
    if n == 1 { "1 picture".to_owned() } else { format!("{n} pictures") }
}

/// The folders a server's URL is looked for in: the picture's own, then
/// `~/Zyme` and the folders under it, as last walked (breadth first, outside
/// hidden folders and bundles, up to [`MAX_FOLDERS`]).
fn roots(dir: &Path, walked: &[PathBuf]) -> Vec<PathBuf> {
    std::iter::once(dir.to_owned())
        .chain(walked.iter().filter(|folder| folder.as_path() != dir).cloned())
        .take(MAX_FOLDERS)
        .collect()
}

/// How much of a metadata value the panel shows: a ComfyUI workflow runs to
/// tens of kilobytes. Copy takes it whole.
const SHOWN_CHARS: usize = 400;

/// `value`, cut to [`SHOWN_CHARS`] with an ellipsis when longer.
fn shortened(value: &str) -> SharedString {
    match value.char_indices().nth(SHOWN_CHARS) {
        Some((end, _)) => format!("{}…", &value[..end]).into(),
        None => value.into(),
    }
}

/// The panel's rows for `groups`: each group's heading on its first field.
fn meta_rows(groups: &[Group]) -> Vec<MetaField> {
    groups
        .iter()
        .flat_map(|group| {
            group.fields.iter().enumerate().map(|(index, field)| MetaField {
                heading: if index == 0 { group.heading.as_str().into() } else { Default::default() },
                label: field.label.as_str().into(),
                value: shortened(&field.value),
                full: field.value.as_str().into(),
            })
        })
        .collect()
}

/// A picture's metadata, read on a worker thread: its path, and what it
/// carries.
pub type ReadMetadata = (PathBuf, Vec<Group>);

/// The folder a picture is in.
fn folder_of(path: &Path) -> &Path {
    path.parent().unwrap_or(path)
}

/// `pictures`' names, by the folder each is in. A name that isn't UTF-8
/// can't be tagged, and is said in `pane`'s error.
fn names_by_folder<'a>(pictures: impl Iterator<Item = &'a Path>, pane: &mut Browser) -> BTreeMap<PathBuf, Vec<String>> {
    let mut folders: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
    for path in pictures {
        match path.file_name().and_then(|name| name.to_str()) {
            Some(name) => folders.entry(folder_of(path).to_owned()).or_default().push(name.to_owned()),
            None => pane.error = format!("can't tag {}: its name isn't UTF-8", path.display()),
        }
    }
    folders
}

pub struct Inspector {
    /// Shown or hidden as last toggled, for the rest of the session; until
    /// then, by where the active pane is.
    chosen: Option<bool>,
    /// The home folder, under which your own folders are.
    pub home: Option<PathBuf>,
    /// Every folder's tags: `~/Zyme`'s tree for the sidebar, and any other
    /// folder tagged in. Shared with the panes' tag views.
    tagged: Rc<RefCell<Tagged>>,
    /// The panel's thumbnails: the one picture's and its ancestors', with
    /// the size each was made at.
    thumbnailer: Thumbnailer,
    thumbs: HashMap<PathBuf, (thumbs::Size, Image)>,
    /// What was last asked for, and at what size.
    asked: Option<(Vec<PathBuf>, thumbs::Size)>,
    /// The one picture showing, and the one its lineage was worked out for
    /// (`None` to work it out again).
    showing: Option<PathBuf>,
    lineage_of: Option<PathBuf>,
    steps: Rc<VecModel<LineStep>>,
    /// Each step's file, for patching in thumbnails as they arrive.
    step_paths: Vec<Option<PathBuf>>,
    /// Where read metadata goes: to the UI thread's loop, which hands it to
    /// [`Inspector::metadata_done`]. `None` reads none.
    pub metadata: Option<UnboundedSender<ReadMetadata>>,
    /// The one picture whose metadata the panel wants, and the one last
    /// asked of a worker (`None` to ask again).
    meta_wanted: Option<PathBuf>,
    meta_asked: Option<PathBuf>,
    /// What was last read, and for which picture its rows show.
    meta_read: Option<ReadMetadata>,
    meta_shown: Option<PathBuf>,
    meta_rows: Rc<VecModel<MetaField>>,
    /// The metadata folded away: remembered in `files.json`.
    pub meta_folded: bool,
}

impl Inspector {
    pub fn new(thumbnailer: Thumbnailer, tagged: Rc<RefCell<Tagged>>) -> Self {
        Inspector {
            chosen: None,
            home: dirs::home_dir(),
            tagged,
            thumbnailer,
            thumbs: HashMap::new(),
            asked: None,
            showing: None,
            lineage_of: None,
            steps: Rc::new(VecModel::default()),
            step_paths: Vec::new(),
            metadata: None,
            meta_wanted: None,
            meta_asked: None,
            meta_read: None,
            meta_shown: None,
            meta_rows: Rc::new(VecModel::default()),
            meta_folded: false,
        }
    }

    /// The metadata's heading: folded away, or unfolded, from now on.
    pub fn toggle_metadata(&mut self) {
        self.meta_folded = !self.meta_folded;
    }

    /// Wants `path`'s metadata, asking a worker thread for it unless it was
    /// the last asked for.
    fn want_metadata(&mut self, path: Option<PathBuf>) {
        if path != self.meta_asked
            && let (Some(path), Some(send)) = (&path, &self.metadata)
        {
            let (path, send) = (path.clone(), send.clone());
            std::thread::spawn(move || {
                let groups = metadata::read(&path);
                let _ = send.unbounded_send((path, groups));
            });
        }
        self.meta_asked.clone_from(&path);
        self.meta_wanted = path;
    }

    /// A picture's metadata was read. Kept if it's still the one wanted.
    pub fn metadata_done(&mut self, read: ReadMetadata, app: &App) {
        // Read again unchanged (the folder changed around it): left be, so
        // the panel doesn't jump while a busy folder fills.
        if self.meta_wanted.as_ref() == Some(&read.0) && self.meta_read.as_ref() != Some(&read) {
            self.meta_read = Some(read);
            // Its rows are made again: the file may have changed.
            self.meta_shown = None;
            self.present_metadata(app);
        }
    }

    /// Pushes the metadata to the window: the wanted picture's, once read.
    fn present_metadata(&mut self, app: &App) {
        let read = self.meta_read.as_ref().filter(|(path, _)| self.meta_wanted.as_ref() == Some(path));
        let shown = read.map(|(path, _)| path.clone());
        if shown != self.meta_shown {
            self.meta_rows.set_vec(read.map(|(_, groups)| meta_rows(groups)).unwrap_or_default());
            self.meta_shown = shown;
        }
        app.set_info_metadata(self.meta_rows.row_count() > 0);
        app.set_info_meta_open(!self.meta_folded);
        app.set_info_meta_fields(ModelRc::from(Rc::clone(&self.meta_rows)));
    }

    /// Whether the panel shows, for the active pane `pane`.
    pub fn shown(&self, pane: &Browser) -> bool {
        pane.picking.is_none()
            && self.chosen.unwrap_or_else(|| {
                pane.tag.is_some()
                    || (!pane.in_trash && pane.zyme.as_deref().is_some_and(|zyme| pane.dir.starts_with(zyme)))
            })
    }

    /// The info button and I: the other way from how it is, from now on.
    pub fn toggle(&mut self, pane: &Browser) {
        if pane.picking.is_none() {
            self.chosen = Some(!self.shown(pane));
        }
    }

    /// Shown from now on, as if toggled on (`--show-pull`).
    pub fn show(&mut self) {
        self.chosen = Some(true);
    }

    /// The disk changed: the lineage is worked out again at the next look.
    pub fn forget(&mut self) {
        self.lineage_of = None;
        self.meta_asked = None;
        self.step_paths.clear();
        self.steps.set_vec(Vec::new());
    }

    /// Whether `path` is in one of your own folders. Nothing in the trash is.
    fn own(&self, pane: &Browser, path: &Path) -> bool {
        !pane.in_trash && self.home.as_deref().is_some_and(|home| own_folder(folder_of(path), home))
    }

    /// Whether `entry`, in `pane`, takes tags: a picture in one of your own
    /// folders.
    pub fn taggable(&self, pane: &Browser, entry: &Entry) -> bool {
        is_picture(entry) && self.own(pane, &entry.path)
    }

    /// Whether `entry`, in `pane`, can be given a tag: a picture in
    /// `~/Zyme`'s tree, where the sidebar shows the tag. A picture in another
    /// folder of your own shows the tags it has, but takes no more.
    pub fn can_tag(&self, pane: &Browser, entry: &Entry) -> bool {
        self.taggable(pane, entry) && self.tagged.borrow().takes_tags(folder_of(&entry.path))
    }

    /// The selected pictures in your own folders, in the listing's order.
    fn selected_pictures<'a>(&self, pane: &'a Browser) -> Vec<&'a Entry> {
        pane.entries.iter().filter(|entry| pane.selection.contains(&entry.path) && self.taggable(pane, entry)).collect()
    }

    /// A tag key pressed ([396]): `tag` on `pictures`, or off them all when
    /// every one has it already (`tag_keys::toggle`), spelled as it already
    /// is anywhere. What it did, and to how many; `None` when nothing could
    /// be (the reason, if any, in `pane`'s error).
    pub fn toggle_tag(&mut self, pane: &mut Browser, pictures: &[PathBuf], tag: &str) -> Option<(Toggle, usize)> {
        let folders = names_by_folder(pictures.iter().map(PathBuf::as_path), pane);
        let mut has = Vec::new();
        {
            let mut tagged = self.tagged.borrow_mut();
            for (dir, names) in &folders {
                match tagged.fresh(dir) {
                    Ok(folder) => {
                        has.extend(names.iter().map(|name| folder.of(name).iter().any(|known| tags::same(known, tag))))
                    }
                    Err(err) => {
                        pane.error = err;
                        return None;
                    }
                }
            }
        }
        let toggle = tag_keys::toggle(has.iter().copied())?;
        let changed = has.iter().filter(|&&has| has == (toggle == Toggle::Remove)).count();
        let tag = self.tagged.borrow().spelling(tag).unwrap_or_else(|| tag.to_owned());
        match toggle {
            Toggle::Add => self.edit_folders(pane, folders, |tags, name| tags.add(name, &tag)),
            Toggle::Remove => self.edit_folders(pane, folders, |tags, name| tags.remove(name, &tag)),
        }
        Some((toggle, changed))
    }

    /// Pictures dropped on a tag in TAGS ([397]): `tag` given to each, as
    /// it's spelled there. How many didn't have it already; none when a
    /// folder's tag file can't be read (said in `pane`'s error).
    pub fn give_tag(&mut self, pane: &mut Browser, pictures: &[PathBuf], tag: &str) -> usize {
        let folders = names_by_folder(pictures.iter().map(PathBuf::as_path), pane);
        let mut lacking = 0;
        {
            let mut tagged = self.tagged.borrow_mut();
            for (dir, names) in &folders {
                match tagged.fresh(dir) {
                    Ok(folder) => {
                        lacking += names
                            .iter()
                            .filter(|name| !folder.of(name).iter().any(|known| tags::same(known, tag)))
                            .count()
                    }
                    Err(err) => {
                        pane.error = err;
                        return 0;
                    }
                }
            }
        }
        if lacking > 0 {
            self.edit_folders(pane, folders, |tags, name| tags.add(name, tag));
        }
        lacking
    }

    /// Adds a typed tag to every selected picture, spelled as it already is
    /// anywhere.
    pub fn add_tag(&mut self, pane: &mut Browser, typed: &str) {
        let Some(tag) = tags::clean(typed) else {
            pane.error = "a tag is a word or a few, up to 64 characters".to_owned();
            return;
        };
        // The folders tagged in, read as they are now, so their spellings count.
        for dir in self.selected_folders(pane).into_keys() {
            if let Err(err) = self.tagged.borrow_mut().fresh(&dir) {
                pane.error = err;
                return;
            }
        }
        let tag = self.tagged.borrow().spelling(&tag).unwrap_or(tag);
        self.edit_tags(pane, |tags, name| tags.add(name, &tag));
    }

    /// Takes a tag off every selected picture.
    pub fn remove_tag(&mut self, pane: &mut Browser, tag: &str) {
        self.edit_tags(pane, |tags, name| tags.remove(name, tag));
    }

    /// The selected pictures' names, by the folder each is in. A name that
    /// isn't UTF-8 can't be tagged, and is said.
    fn selected_folders(&self, pane: &mut Browser) -> BTreeMap<PathBuf, Vec<String>> {
        let selected: Vec<PathBuf> = self
            .selected_pictures(pane)
            .iter()
            .filter(|entry| self.can_tag(pane, entry))
            .map(|entry| entry.path.clone())
            .collect();
        names_by_folder(selected.iter().map(PathBuf::as_path), pane)
    }

    /// Applies `edit` to each selected picture's tags and saves each
    /// folder's tag file once. Only in your own folders; a folder whose tag
    /// file can't be read is never written over.
    fn edit_tags(&mut self, pane: &mut Browser, edit: impl Fn(&mut tags::FolderTags, &str)) {
        let folders = self.selected_folders(pane);
        self.edit_folders(pane, folders, edit);
    }

    /// Applies `edit` to these pictures' tags, by folder, saving each
    /// folder's tag file once.
    fn edit_folders(
        &mut self,
        pane: &mut Browser,
        folders: BTreeMap<PathBuf, Vec<String>>,
        edit: impl Fn(&mut tags::FolderTags, &str),
    ) {
        let mut tagged = self.tagged.borrow_mut();
        for (dir, names) in folders {
            let folder = match tagged.fresh(&dir) {
                Ok(folder) => folder,
                Err(err) => {
                    pane.error = err;
                    continue;
                }
            };
            for name in &names {
                edit(folder, name);
            }
            if let Err(err) = folder.save(&dir) {
                pane.error = format!("can't save the tags in {}: {err}", dir.display());
            }
            // Read again: what was saved, or what's there after all.
            tagged.saved(&dir);
        }
    }

    /// The selected pictures' tags: every tag any of them has, and how many
    /// of them do when not all.
    fn selection_tags(&self, selected: &[&Entry]) -> Vec<SelectedTag> {
        let tagged = self.tagged.borrow();
        let mut counts: BTreeMap<String, (String, usize)> = BTreeMap::new();
        for entry in selected {
            let Some(name) = entry.path.file_name().and_then(|name| name.to_str()) else { continue };
            let Some(folder) = tagged.folder(folder_of(&entry.path)) else { continue };
            for tag in folder.of(name) {
                counts.entry(tags::key(tag)).or_insert_with(|| (tag.clone(), 0)).1 += 1;
            }
        }
        let total = selected.len();
        counts
            .into_values()
            .map(|(name, count)| SelectedTag {
                name: name.into(),
                partial: if count < total { format!("{count} of {total}").into() } else { Default::default() },
            })
            .collect()
    }

    /// Works out `path`'s lineage again, unless it was the last one worked
    /// out, and asks for the thumbnails the panel lacks.
    fn refresh_lineage(&mut self, path: Option<&Path>, pane: &Browser) {
        if self.lineage_of.as_deref() != path {
            let strips = path.map_or_else(Vec::new, |path| {
                // A server's URL leads into the picture's folder and those in
                // `~/Zyme`, by their provenance; only a piece's layers record one.
                let roots = if thumbs::is_bundle(path) {
                    roots(folder_of(path), self.tagged.borrow().walked())
                } else {
                    Vec::new()
                };
                let roots: Vec<&Path> = roots.iter().map(PathBuf::as_path).collect();
                lineage::lineage(path, &roots)
            });
            let mut rows = Vec::new();
            self.step_paths.clear();
            for strip in strips {
                for (index, step) in strip.steps.into_iter().enumerate() {
                    rows.push(LineStep {
                        heading: if index == 0 { strip.title.to_uppercase().into() } else { Default::default() },
                        name: step.name.into(),
                        note: step.note.into(),
                        found: step.path.is_some(),
                        has_thumb: false,
                        thumb: Image::default(),
                    });
                    self.step_paths.push(step.path);
                }
            }
            self.steps.set_vec(rows);
            self.lineage_of = path.map(Path::to_owned);
        }
        // Thumbnails: the picture's first, then its ancestors', at the size
        // that's sharp in the panel.
        let want = thumbs::Size::at_least((PICTURE * pane.scale).ceil() as u32);
        let wanted: Vec<PathBuf> = self.showing.iter().chain(self.step_paths.iter().flatten()).cloned().collect();
        self.thumbs.retain(|kept, _| wanted.contains(kept));
        for (index, step) in self.step_paths.iter().enumerate() {
            let thumb = step.as_ref().and_then(|path| self.thumbs.get(path));
            if let (Some((_, image)), Some(mut row)) = (thumb, self.steps.row_data(index))
                && !row.has_thumb
            {
                row.thumb = image.clone();
                row.has_thumb = true;
                self.steps.set_row_data(index, row);
            }
        }
        let missing: Vec<PathBuf> =
            wanted.into_iter().filter(|path| self.thumbs.get(path).is_none_or(|(size, _)| *size < want)).collect();
        // Asked once: a new request would drop the one under way.
        let asking = (missing, want);
        if self.asked.as_ref() != Some(&asking) {
            if !asking.0.is_empty() {
                self.thumbnailer.request(asking.0.clone(), want);
            }
            self.asked = Some(asking);
        }
    }

    /// A thumbnail arrived: the panel's picture or an ancestor's. It
    /// replaces a smaller one, never a larger.
    pub fn thumbnail_done(&mut self, done: &thumbs::Done, app: &App) {
        let wanted = self.showing.as_ref() == Some(&done.path)
            || self.step_paths.iter().flatten().any(|path| *path == done.path);
        let Some(pixels) = done.pixels.as_ref().filter(|_| wanted) else { return };
        if self.thumbs.get(&done.path).is_some_and(|(size, _)| *size > done.size) {
            return;
        }
        let image = to_image(pixels);
        for (index, path) in self.step_paths.iter().enumerate() {
            if path.as_ref() == Some(&done.path)
                && let Some(mut row) = self.steps.row_data(index)
            {
                row.thumb = image.clone();
                row.has_thumb = true;
                self.steps.set_row_data(index, row);
            }
        }
        if self.showing.as_ref() == Some(&done.path) {
            app.set_info_thumb(image.clone());
            app.set_info_has_thumb(true);
        }
        self.thumbs.insert(done.path.clone(), (done.size, image));
    }

    /// Pushes the panel to the window, for the active pane `pane`. A tag
    /// file that can't be read is said in its error.
    pub fn present(&mut self, app: &App, pane: &mut Browser) {
        let shown = self.shown(pane);
        app.set_info_shown(shown);
        if !shown {
            self.showing = None;
            self.refresh_lineage(None, pane);
            self.want_metadata(None);
            self.present_metadata(app);
            return;
        }
        let selected: Vec<&Entry> = pane.entries.iter().filter(|entry| pane.selection.contains(&entry.path)).collect();
        let selected_pictures = self.selected_pictures(pane);
        let media = !selected_pictures.is_empty();
        let mut error = None;
        for picture in &selected_pictures {
            if let Err(err) = self.tagged.borrow_mut().fresh(folder_of(&picture.path)) {
                error = Some(err);
            }
        }

        let (heading, name, kind, size, modified, info_count) = match selected.as_slice() {
            [] if pane.in_trash => (
                "TRASH".to_owned(),
                "Trash".to_owned(),
                String::new(),
                String::new(),
                String::new(),
                count(pane.shown.len()),
            ),
            [] if pane.tag.is_some() => {
                let tag = pane.tag.clone().unwrap_or_default();
                ("TAG".to_owned(), tag, String::new(), String::new(), String::new(), pictures(pane.shown.len()))
            }
            [] => {
                let name = pane
                    .dir
                    .file_name()
                    .map_or_else(|| pane.dir.display().to_string(), |name| name.to_string_lossy().into_owned());
                let held = pane.shown.iter().filter(|&&i| is_picture(&pane.entries[i])).count();
                ("FOLDER".to_owned(), name, String::new(), String::new(), String::new(), pictures(held))
            }
            [one] => (
                "SELECTED".to_owned(),
                one.name.clone(),
                if one.dir {
                    "FOLDER".to_owned()
                } else {
                    crate::exhibition::kind_label(&one.kind, one.dir).to_uppercase()
                },
                if one.dir { String::new() } else { listing::size_label(one.size) },
                one.modified.map(listing::date_label).unwrap_or_default(),
                String::new(),
            ),
            many => {
                let bytes: u64 = many.iter().filter(|entry| !entry.dir).map(|entry| entry.size).sum();
                let name = if selected_pictures.len() == many.len() { pictures(many.len()) } else { count(many.len()) };
                let size = if bytes > 0 { listing::size_label(bytes) } else { String::new() };
                (format!("{} SELECTED", many.len()), name, String::new(), size, String::new(), String::new())
            }
        };
        app.set_info_selected(selected.len() as i32);
        app.set_info_heading(heading.into());
        app.set_info_name(name.into());
        app.set_info_kind(kind.into());
        app.set_info_size(size.into());
        app.set_info_modified(modified.into());
        app.set_info_count(info_count.into());
        app.set_info_media(media);
        // The tag field and the tag keys only where the sidebar shows the result.
        app.set_info_tagging(media && selected_pictures.iter().all(|entry| self.can_tag(pane, entry)));
        let tags = if media { self.selection_tags(&selected_pictures) } else { Vec::new() };
        app.set_info_tags(ModelRc::from(Rc::new(VecModel::from(tags))));
        // In a tag view, one thing's own folder, and the way there.
        let folder = match selected.as_slice() {
            [one] if pane.tag.is_some() => home_relative(folder_of(&one.path)),
            _ => String::new(),
        };
        app.set_info_folder(folder.into());

        // One picture of your own: its thumbnail and its lineage.
        let only = match (selected.as_slice(), selected_pictures.as_slice()) {
            ([_], [picture]) => Some(picture.path.clone()),
            _ => None,
        };
        app.set_info_picture(only.is_some());
        app.set_info_lineage(only.is_some());
        self.showing.clone_from(&only);
        // The pane's grid thumbnail stands in until the panel's own arrives.
        if let Some(path) = &only
            && !self.thumbs.contains_key(path)
            && let Some(grid) = pane.thumbs.get(path)
        {
            self.thumbs.insert(path.clone(), grid.clone());
        }
        self.refresh_lineage(only.as_deref(), pane);
        let thumb = only.as_ref().and_then(|path| self.thumbs.get(path)).map(|(_, image)| image.clone());
        app.set_info_has_thumb(thumb.is_some());
        app.set_info_thumb(thumb.unwrap_or_default());
        app.set_info_steps(ModelRc::from(Rc::clone(&self.steps)));
        // One picture anywhere: its embedded metadata, read off this thread.
        let one_picture = match selected.as_slice() {
            [one] if is_picture(one) => Some(one.path.clone()),
            _ => None,
        };
        self.want_metadata(one_picture);
        self.present_metadata(app);
        if let Some(err) = error {
            pane.error = err;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn your_own_folders_are_under_home_outside_hidden_ones() {
        let home = Path::new("/home/ada");
        assert!(own_folder(home, home));
        assert!(own_folder(Path::new("/home/ada/Zyme/scans"), home));
        assert!(own_folder(Path::new("/home/ada/Pictures"), home));
        assert!(!own_folder(Path::new("/home/ada/.cache/thumbnails"), home));
        assert!(!own_folder(Path::new("/home/ada/Zyme/.sources/box"), home));
        assert!(!own_folder(Path::new("/usr/share/backgrounds"), home));
        assert!(!own_folder(Path::new("/home/bob"), home));
    }
}
