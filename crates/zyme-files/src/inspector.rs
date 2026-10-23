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
//! shows its tags (`zyme_files::tags`, written to the folder's
//! `.zyme-library.json` for every selected picture at once) and one picture
//! its lineage (`zyme_files::lineage`): a strip for the piece and one per
//! sourced layer, or, for a pulled picture, where it was fetched from.
//! Elsewhere, and for a selection with no pictures in it, the panel gives
//! only the plain details: name, kind, size and modified. With nothing
//! selected, the open folder's name and how many pictures it holds.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use slint::{Image, Model, ModelRc, VecModel};
use zyme_files::listing::{self, Entry};
use zyme_files::{lineage, tags};
use zyme_thumbs::{self as thumbs, Thumbnailer};

use crate::{App, Browser, LineStep, SelectedTag, count, to_image};

/// The most folders under `~/Zyme` a server's URL is looked for in, as the
/// library caps its folder walk.
const MAX_ROOTS: usize = 2000;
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
    dir.strip_prefix(home).is_ok_and(|rest| rest.components().all(|part| !part.as_os_str().to_string_lossy().starts_with('.')))
}

/// "1 picture", "12 pictures".
fn pictures(n: usize) -> String {
    if n == 1 { "1 picture".to_owned() } else { format!("{n} pictures") }
}

/// The folders a server's URL is looked for in: the open one, then `~/Zyme`
/// and the folders under it, breadth first, outside hidden folders and
/// bundles, up to [`MAX_ROOTS`].
fn roots(dir: &Path, zyme: Option<&Path>) -> Vec<PathBuf> {
    let mut found = vec![dir.to_owned()];
    let Some(zyme) = zyme else { return found };
    let mut queue = VecDeque::from([zyme.to_owned()]);
    while let Some(folder) = queue.pop_front() {
        if found.len() >= MAX_ROOTS {
            break;
        }
        if folder != dir {
            found.push(folder.clone());
        }
        let Ok(read) = fs::read_dir(&folder) else { continue };
        let mut inside: Vec<PathBuf> = read
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
            .map(|entry| entry.path())
            .filter(|path| !thumbs::is_bundle(path))
            .collect();
        inside.sort();
        queue.extend(inside);
    }
    found
}

pub struct Inspector {
    /// Shown or hidden as last toggled, for the rest of the session; until
    /// then, by where the active pane is.
    chosen: Option<bool>,
    /// The home folder, under which your own folders are.
    pub home: Option<PathBuf>,
    /// The open folder's tags, and when its tag file was last read (its
    /// folder and modification time), so it's read again only when it
    /// changes, as when the library tags there.
    tags: tags::Index,
    read: Option<(PathBuf, Option<SystemTime>)>,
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
}

impl Inspector {
    pub fn new(thumbnailer: Thumbnailer) -> Self {
        Inspector {
            chosen: None,
            home: dirs::home_dir(),
            tags: tags::Index::default(),
            read: None,
            thumbnailer,
            thumbs: HashMap::new(),
            asked: None,
            showing: None,
            lineage_of: None,
            steps: Rc::new(VecModel::default()),
            step_paths: Vec::new(),
        }
    }

    /// Whether the panel shows, for the active pane `pane`.
    pub fn shown(&self, pane: &Browser) -> bool {
        pane.picking.is_none()
            && self.chosen.unwrap_or_else(|| !pane.in_trash && pane.zyme.as_deref().is_some_and(|zyme| pane.dir.starts_with(zyme)))
    }

    /// The info button and I: the other way from how it is, from now on.
    pub fn toggle(&mut self, pane: &Browser) {
        if pane.picking.is_none() {
            self.chosen = Some(!self.shown(pane));
        }
    }

    /// The disk changed: the lineage is worked out again at the next look.
    pub fn forget(&mut self) {
        self.lineage_of = None;
        self.step_paths.clear();
        self.steps.set_vec(Vec::new());
    }

    /// Whether `pane`'s folder is one of your own.
    fn own(&self, pane: &Browser) -> bool {
        !pane.in_trash && self.home.as_deref().is_some_and(|home| own_folder(&pane.dir, home))
    }

    /// The selected pictures, in the listing's order.
    fn selected_pictures(pane: &Browser) -> Vec<&Entry> {
        pane.entries.iter().filter(|entry| pane.selection.contains(&entry.path) && is_picture(entry)).collect()
    }

    /// Reads `dir`'s tags if its tag file changed since they were last read.
    /// One that can't be read leaves the folder out, so it's never written
    /// over, and says so.
    fn fresh_tags(&mut self, dir: &Path) -> Result<(), String> {
        let time = fs::metadata(dir.join(tags::FILE)).and_then(|meta| meta.modified()).ok();
        let now = Some((dir.to_owned(), time));
        if self.read == now {
            return Ok(());
        }
        self.read = now;
        self.tags.folders.clear();
        self.tags.reload(dir).map_err(|err| format!("can't read the tags in {}: {err}", dir.display()))
    }

    /// Adds a typed tag to every selected picture, spelled as it already is
    /// in the folder.
    pub fn add_tag(&mut self, pane: &mut Browser, typed: &str) {
        let Some(tag) = tags::clean(typed) else {
            pane.error = "a tag is a word or a few, up to 64 characters".to_owned();
            return;
        };
        if let Err(err) = self.fresh_tags(&pane.dir) {
            pane.error = err;
            return;
        }
        let tag = self.tags.spelling(&tag).unwrap_or(tag);
        self.edit_tags(pane, |tags, name| tags.add(name, &tag));
    }

    /// Takes a tag off every selected picture.
    pub fn remove_tag(&mut self, pane: &mut Browser, tag: &str) {
        self.edit_tags(pane, |tags, name| tags.remove(name, tag));
    }

    /// Applies `edit` to each selected picture's tags and saves the folder's
    /// tag file once. Only in your own folders.
    fn edit_tags(&mut self, pane: &mut Browser, edit: impl Fn(&mut tags::FolderTags, &str)) {
        if !self.own(pane) {
            return;
        }
        let dir = pane.dir.clone();
        if let Err(err) = self.fresh_tags(&dir) {
            pane.error = err;
            return;
        }
        let mut names = Vec::new();
        let mut unnamed = None;
        for entry in Self::selected_pictures(pane) {
            match entry.path.file_name().and_then(|name| name.to_str()) {
                Some(name) => names.push(name.to_owned()),
                None => unnamed = Some(format!("can't tag {}: its name isn't UTF-8", entry.path.display())),
            }
        }
        if let Some(err) = unnamed {
            pane.error = err;
        }
        if names.is_empty() {
            return;
        }
        let Some(tags) = self.tags.folders.get_mut(&dir) else {
            pane.error = format!("can't tag in {}: its tag file couldn't be read", dir.display());
            return;
        };
        for name in &names {
            edit(tags, name);
        }
        if let Err(err) = tags.save(&dir) {
            pane.error = format!("can't save the tags in {}: {err}", dir.display());
        }
        // Read again next time: what was saved, or what's there after all.
        self.read = None;
    }

    /// The selected pictures' tags: every tag any of them has, and how many
    /// of them do when not all.
    fn selection_tags(&self, dir: &Path, selected: &[&Entry]) -> Vec<SelectedTag> {
        let Some(folder) = self.tags.folders.get(dir) else { return Vec::new() };
        let mut counts: BTreeMap<String, (String, usize)> = BTreeMap::new();
        for entry in selected {
            let Some(name) = entry.path.file_name().and_then(|name| name.to_str()) else { continue };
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
                // A server's URL leads into the open folder and those in `~/Zyme`,
                // by their provenance; only a piece's layers record one.
                let roots = if thumbs::is_bundle(path) { roots(&pane.dir, pane.zyme.as_deref()) } else { Vec::new() };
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
        let wanted = self.showing.as_ref() == Some(&done.path) || self.step_paths.iter().flatten().any(|path| *path == done.path);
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
            return;
        }
        let own = self.own(pane);
        let selected: Vec<&Entry> = pane.entries.iter().filter(|entry| pane.selection.contains(&entry.path)).collect();
        let selected_pictures = if own { Self::selected_pictures(pane) } else { Vec::new() };
        let media = !selected_pictures.is_empty();
        let mut error = None;
        if media && let Err(err) = self.fresh_tags(&pane.dir) {
            error = Some(err);
        }

        let (heading, name, kind, size, modified, info_count) = match selected.as_slice() {
            [] if pane.in_trash => ("TRASH".to_owned(), "Trash".to_owned(), String::new(), String::new(), String::new(), count(pane.shown.len())),
            [] => {
                let name = pane.dir.file_name().map_or_else(|| pane.dir.display().to_string(), |name| name.to_string_lossy().into_owned());
                let held = pane.shown.iter().filter(|&&i| is_picture(&pane.entries[i])).count();
                ("FOLDER".to_owned(), name, String::new(), String::new(), String::new(), pictures(held))
            }
            [one] => (
                "SELECTED".to_owned(),
                one.name.clone(),
                if one.dir { "FOLDER".to_owned() } else { one.kind.to_uppercase() },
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
        let tags = if media { self.selection_tags(&pane.dir, &selected_pictures) } else { Vec::new() };
        app.set_info_tags(ModelRc::from(Rc::new(VecModel::from(tags))));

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
