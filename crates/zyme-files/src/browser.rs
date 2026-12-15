//! [`Browser`]: one pane's state, the folder or trash it shows and what's
//! selected there.

use crate::*;

/// A question asked in the bottom bar before something can't be undone.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Ask {
    /// Delete these trashed things for good.
    DeleteForever(Vec<PathBuf>),
    /// Delete everything in the trash for good.
    Empty,
    /// Pull this many into the open folder, a hidden one. Answered by
    /// [`Panes`], which has the pull.
    Pull(u32),
    /// Take this tag off every picture that has it, so many of them
    /// ([397]). Answered by [`Panes`], which has the tags.
    DeleteTag { tag: String, pictures: usize },
    /// Rename this tag to one in use, merging the two ([397]). Answered by
    /// [`Panes`].
    MergeTag { from: String, into: String },
}

/// What a picker is choosing.
pub(crate) enum Pick {
    /// A file with one of these extensions (empty: any file).
    File(Vec<String>),
    /// A folder: the selected one, or else the one that's open.
    Folder,
    /// Where to save: a name typed in this folder, ending in the extension
    /// when there is one. Only files with it are shown.
    Save(Option<String>),
}

pub(crate) struct Browser {
    /// The folder that's open. In the trash, the last folder there was.
    pub(crate) dir: PathBuf,
    /// The trash is showing instead of `dir`.
    pub(crate) in_trash: bool,
    /// A tag view is showing instead of `dir`: this tag's pictures, from
    /// every folder in `~/Zyme`'s tree.
    pub(crate) tag: Option<String>,
    /// In a tag view: what it gathered when last read, for the poll.
    pub(crate) tag_stamp: Vec<(PathBuf, Option<std::time::SystemTime>)>,
    /// Browsing: the tags of `~/Zyme`'s tree, shared by the panes and the
    /// inspector. `None` while picking or saving, which have no tag views.
    pub(crate) tagged: Option<Rc<RefCell<Tagged>>>,
    /// Browsing: the apps' input and output folders (`io.json`), shared by
    /// the panes, for the badges. `None` while picking or saving.
    pub(crate) roles: Option<Rc<RefCell<Roles>>>,
    /// In the trash: what each entry is, by its path.
    pub(crate) trashed: HashMap<PathBuf, TrashItem>,
    /// In the trash: what it held when last read, for the poll.
    pub(crate) trash_stamp: Vec<OsString>,
    /// Waiting on "Delete … forever?" or "Empty the trash?".
    pub(crate) asking: Option<Ask>,
    /// Everything in `dir`, sorted.
    pub(crate) entries: Vec<Entry>,
    /// What `dir` looked like when it was last read, for the poll.
    pub(crate) stamp: Stamp,
    /// Indices into `entries` of what the filters let through, in order.
    /// The window's rows are these.
    pub(crate) shown: Vec<usize>,
    pub(crate) selection: HashSet<PathBuf>,
    /// Where the keyboard is, and where a shift-selection starts from.
    pub(crate) cursor: Option<PathBuf>,
    pub(crate) anchor: Option<PathBuf>,
    /// What was selected when a box selection began, which the box adds to.
    pub(crate) band_base: HashSet<PathBuf>,
    pub(crate) back: Vec<Location>,
    pub(crate) forward: Vec<Location>,
    pub(crate) places: Vec<(String, Location)>,
    pub(crate) show_hidden: bool,
    pub(crate) filter: String,
    pub(crate) sort: Column,
    pub(crate) descending: bool,
    /// The clipboard shared with the desktop and other windows.
    pub(crate) clipboard: Clipboard,
    /// A copy or move running on its own thread.
    pub(crate) busy: bool,
    /// The filesystem a path is on, which tells a drop to another drive
    /// (a copy) from one on the same (a move): `ops::device`, a stand-in in
    /// tests.
    pub(crate) device: fn(&Path) -> Option<u64>,
    /// Shown in place of the selection summary until the next action.
    pub(crate) note: String,
    /// The space free on the open folder's disk, as last read with the
    /// folder; `None` in the trash, a tag view, or where `df` can't say.
    pub(crate) free: Option<u64>,
    pub(crate) error: String,
    pub(crate) prompt: Prompt,
    pub(crate) prompt_text: String,
    /// Pick mode, and what it's choosing.
    pub(crate) picking: Option<Pick>,
    pub(crate) picked: Option<PathBuf>,
    /// Saving: a name to put in the window's name field, once. Otherwise the
    /// field is the window's alone, so the poll never disturbs typing.
    pub(crate) fill: Option<String>,
    /// Saving: the name the dialog opened with.
    pub(crate) suggested: String,
    /// Saving: a taken path, waiting on "Replace it?".
    pub(crate) replacing: Option<PathBuf>,
    /// The grid is showing, so this folder's images want thumbnails.
    pub(crate) grid: bool,
    /// Browsing: each folder's list or grid as last chosen, shared by the
    /// panes and remembered in `files.json`. `None` while picking or saving,
    /// where the view carries from folder to folder as it always did.
    pub(crate) layouts: Option<Rc<RefCell<BTreeMap<PathBuf, Layout>>>>,
    /// `~/Zyme`: a folder in it that was never set to list opens as a grid.
    pub(crate) zyme: Option<PathBuf>,
    /// The grid's picture size (the slider, one for every folder), and
    /// device pixels per logical pixel, so thumbnails are sharp at it.
    pub(crate) size: u32,
    pub(crate) scale: f32,
    /// The picture's box in the grid as the window laid it out, in logical
    /// pixels: past [`LARGEST`] it follows the pane's width, not the slider.
    pub(crate) fitted: Option<(f32, f32)>,
    pub(crate) thumbnailer: Thumbnailer,
    /// The thumbnails of the items with rows, with the size each was made
    /// at, and the files that had none to give.
    pub(crate) thumbs: HashMap<PathBuf, (thumbs::Size, Image)>,
    pub(crate) unthumbable: HashSet<PathBuf>,
    /// The items on screen, by place in `shown`, as the window last said.
    pub(crate) visible: Range<usize>,
    /// The items the window has rows for: those on screen and a screen
    /// either side, so a folder of thousands stays light. `rows` row 0 is
    /// `shown[cells.start]`.
    pub(crate) cells: Range<usize>,
    /// The large view: the picture showing (or loading), and once read,
    /// it with its size in pixels.
    pub(crate) viewing: Option<PathBuf>,
    pub(crate) view: Option<(Image, u32, u32)>,
    /// Where pictures read for the large view go, from their thread. Without
    /// it (in tests) they're read in place.
    pub(crate) pictures: Option<futures_channel::mpsc::UnboundedSender<View>>,
    /// Browsing in a real window: a double-click or Enter on a picture
    /// starts Look. Off in tests, which find what Look would have been
    /// handed (the picture, then the pictures in order) in `handed`.
    pub(crate) look: bool,
    pub(crate) handed: Vec<(PathBuf, Vec<PathBuf>)>,
    pub(crate) rows: Rc<VecModel<Row>>,
    /// The path along the top, and the sidebar with this folder marked in
    /// it: rebuilt with the rows.
    pub(crate) crumbs_model: Rc<VecModel<Crumb>>,
    pub(crate) places_model: Rc<VecModel<Place>>,
    /// The rows need rebuilding, not just their selection marks.
    pub(crate) stale: bool,
    pub(crate) scroll_to_top: bool,
    /// Moves on each time the pane should scroll back to the top.
    pub(crate) top: i32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Prompt {
    Closed,
    Rename,
    NewFolder,
    /// A tag named in TAGS before any picture has it ([397]). Answered by
    /// [`Panes`], as the next two are.
    NewTag,
    /// This tag, renamed everywhere ([397]).
    RenameTag(String),
}

impl Prompt {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Prompt::Closed => "",
            Prompt::Rename => "rename",
            Prompt::NewFolder => "new folder",
            Prompt::NewTag => "new tag",
            Prompt::RenameTag(_) => "rename tag",
        }
    }
}

impl Browser {
    pub(crate) fn new(picking: Option<Pick>, thumbnailer: Thumbnailer) -> Self {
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
            device: ops::device,
            note: String::new(),
            free: None,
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
    pub(crate) fn sibling(&self, thumbnailer: Thumbnailer) -> Self {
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
    pub(crate) fn in_folder(&self) -> bool {
        !self.in_trash && self.tag.is_none()
    }

    /// Things can be let go in this pane's own space, its folder.
    pub(crate) fn takes_drops(&self) -> bool {
        self.can_drag() && self.tag.is_none()
    }

    pub(crate) fn path(&self, index: usize) -> Option<&Path> {
        self.shown.get(index).map(|&i| self.entries[i].path.as_path())
    }

    pub(crate) fn entry(&self, path: &Path) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.path == path)
    }

    pub(crate) fn index_of(&self, path: &Path) -> Option<usize> {
        self.shown.iter().position(|&i| self.entries[i].path == path)
    }

    pub(crate) fn pickable(&self, entry: &Entry) -> bool {
        match &self.picking {
            Some(Pick::File(extensions)) => !entry.dir && (extensions.is_empty() || extensions.contains(&entry.kind)),
            Some(Pick::Folder) => entry.dir,
            Some(Pick::Save(ext)) => !entry.dir && ext.as_ref().is_none_or(|ext| entry.kind == *ext),
            None => false,
        }
    }

    /// Whether `entry` has a row: everything while browsing, and in a
    /// picker the folders and what can be chosen. A folder picker lists
    /// the files too, so a folder of pictures is seen to be the one meant;
    /// they can't be chosen there.
    fn listed(&self, entry: &Entry) -> bool {
        matches!(self.picking, None | Some(Pick::Folder)) || entry.dir || self.pickable(entry)
    }

    /// Goes to `dir`. On failure nothing changes but the error.
    pub(crate) fn open_dir(&mut self, dir: &Path, remember: bool) -> bool {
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
    pub(crate) fn layout_for(&self, dir: &Path) -> Option<bool> {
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
    pub(crate) fn set_layout(&mut self, grid: bool) {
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
    pub(crate) fn open_trash(&mut self, remember: bool) -> bool {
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
    pub(crate) fn open_tag(&mut self, tag: &str, remember: bool) -> bool {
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

    /// Tag `from` was renamed to `to`, or deleted with `None` ([397]). Its
    /// view, if this pane shows it, follows to the new name, and so does
    /// the way back to it; deleted, the pane goes to the folder it was
    /// opened from (else `~/Zyme`), and the way back to it goes.
    pub(crate) fn tag_renamed(&mut self, from: &str, to: Option<&str>) {
        let was = |location: &Location| matches!(location, Location::Tag(tag) if tags::same(tag, from));
        match to {
            Some(to) => {
                for location in self.back.iter_mut().chain(self.forward.iter_mut()) {
                    if was(location) {
                        *location = Location::Tag(to.to_owned());
                    }
                }
            }
            None => {
                self.back.retain(|location| !was(location));
                self.forward.retain(|location| !was(location));
            }
        }
        if !self.tag.as_deref().is_some_and(|tag| tags::same(tag, from)) {
            return;
        }
        match to {
            Some(to) => {
                self.tag = Some(to.to_owned());
                self.reload(None);
            }
            None => {
                let dir =
                    Some(self.dir.clone()).filter(|dir| !dir.as_os_str().is_empty()).or_else(|| self.zyme.clone());
                if let Some(dir) = dir {
                    self.open_dir(&dir, false);
                }
            }
        }
    }

    /// Every existing picture in `~/Zyme`'s tree tagged `tag`.
    pub(crate) fn tagged_paths(&self, tag: &str) -> Vec<PathBuf> {
        self.tagged.as_ref().map(|tagged| tagged.borrow().tagged(tag)).unwrap_or_default()
    }

    /// Where the browser is now.
    pub(crate) fn here(&self) -> Location {
        match &self.tag {
            Some(tag) => Location::Tag(tag.clone()),
            None if self.in_trash => Location::Trash,
            None => Location::Folder(self.dir.clone()),
        }
    }

    pub(crate) fn go_to(&mut self, to: &Location, remember: bool) -> bool {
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
    pub(crate) fn start_at(&mut self, start: Option<PathBuf>, choosing: bool) {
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
    pub(crate) fn opened(&mut self) {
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
        self.measure_free();
        self.arrange();
    }

    /// Reads the space free on the open folder's disk again.
    fn measure_free(&mut self) {
        self.free = if self.in_folder() { disk_free(&self.dir) } else { None };
    }

    /// Reads the folder again, keeping the selection where it still exists,
    /// or selecting `select` instead when given.
    pub(crate) fn reload(&mut self, select: Option<Vec<PathBuf>>) {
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
                Err(err) if !self.dir.is_dir() => {
                    // The open folder is gone (deleted by the desktop, a
                    // terminal or another pane): go up to the nearest one
                    // that still exists rather than list what's no longer there.
                    if let Some(up) = self.dir.ancestors().skip(1).find(|up| up.is_dir()).map(Path::to_path_buf)
                        && self.open_dir(&up, false)
                    {
                        return;
                    }
                    self.error = ops::describe(&self.dir, &err);
                }
                Err(err) => self.error = ops::describe(&self.dir, &err),
            }
        }
        if let Some(select) = select {
            self.cursor = select.first().cloned();
            self.anchor = self.cursor.clone();
            self.selection = select.into_iter().collect();
        }
        self.measure_free();
        self.arrange();
    }

    /// The poll: reads the folder again if anything in it changed on disk,
    /// keeping the selection, and drops the thumbnails of files whose time
    /// changed so they're made again. True when it did.
    pub(crate) fn follow_disk(&mut self) -> bool {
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
        // An empty folder that's gone looks the same as one that's empty.
        if self.in_folder() && !self.dir.as_os_str().is_empty() && !self.dir.is_dir() {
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
    pub(crate) fn arrange(&mut self) {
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
                    && self.listed(entry)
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

    pub(crate) fn go(&mut self, dir: PathBuf) {
        self.open_dir(&dir, true);
    }

    pub(crate) fn back(&mut self) {
        if let Some(to) = self.back.pop() {
            let from = self.here();
            if self.go_to(&to, false) {
                self.forward.push(from);
            } else {
                self.back.push(to);
            }
        }
    }

    pub(crate) fn forward(&mut self) {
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
    pub(crate) fn up(&mut self) {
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

    pub(crate) fn select_only(&mut self, path: PathBuf) {
        self.selection.clear();
        self.selection.insert(path.clone());
        self.cursor = Some(path.clone());
        self.anchor = Some(path);
    }

    /// A click: plain selects one, Ctrl toggles one, Shift selects a run.
    pub(crate) fn press(&mut self, index: usize, toggle: bool, extend: bool) {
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
    pub(crate) fn begin_band(&mut self, keep: bool) {
        if !keep {
            self.selection.clear();
            self.anchor = None;
        }
        self.band_base = self.selection.clone();
    }

    /// The box touches columns `c0..=c1` of lines `r0..=r1` of the rows laid
    /// out `columns` to a line: those are selected, with what was before it
    /// began. Picking chooses one thing, so there's no box there.
    pub(crate) fn band(&mut self, (c0, r0): (i32, i32), (c1, r1): (i32, i32), columns: i32) {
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

    pub(crate) fn select_run(&mut self, from: usize, to: usize) {
        let (low, high) = (from.min(to), from.max(to));
        for index in low..=high {
            if let Some(path) = self.path(index).map(Path::to_owned) {
                self.selection.insert(path);
            }
        }
    }

    /// The keyboard: moves the cursor by `delta` rows (or cells), and with
    /// Shift extends the selection to it.
    pub(crate) fn step(&mut self, delta: i32, extend: bool) {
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

    pub(crate) fn select_all(&mut self) {
        self.selection = self.shown.iter().map(|&i| self.entries[i].path.clone()).collect();
    }

    /// Double-click or Enter: into a folder, a `.zyme` opened in Z, a
    /// picture opened in Look, or open (or pick) a file.
    pub(crate) fn activate(&mut self, index: usize) {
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
        } else if entry.kind == "zyme" && listing::is_bundle(&entry.path) {
            // A `.zyme` opens in Z, a Viz board in Viz, through the
            // session's defaults (#320); where neither can be started, it's
            // a picture, flattened, in Look.
            let path = entry.path.clone();
            if zyme_filing::opener::open(&path).is_err() {
                self.look_at(path);
            }
        } else if entry.viewable() {
            let path = entry.path.clone();
            self.look_at(path);
        } else if exhibition::is_exhibition(&entry.kind, entry.dir) {
            // An exhibition opens in Gallery, a read-only visit ([534]).
            if let Err(err) = exhibition::open(&entry.path) {
                self.error = format!("can't open {} in Gallery: {err}", entry.name);
            }
        } else if let Err(err) = zyme_filing::opener::open(&entry.path) {
            self.error = format!("can't open {}: {err}", entry.name);
        }
    }

    /// Opens `path` in Look (`zyme-look`), in a window, selected here, with
    /// the pictures the listing shows in its order, so Look's arrows step
    /// as the large view's do (`zyme_filing::look`). Where Look can't be
    /// started (an install without it, or a build from source that hasn't
    /// built it), the large view shows it instead.
    pub(crate) fn look_at(&mut self, path: PathBuf) {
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
    pub(crate) fn view_cursor(&mut self) {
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
    pub(crate) fn open_view(&mut self, path: PathBuf) {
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
    pub(crate) fn view_done(&mut self, (path, picture): View) {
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
    pub(crate) fn view_step(&mut self, forward: bool) {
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
    pub(crate) fn close_view(&mut self) {
        self.viewing = None;
        self.view = None;
    }

    /// The open button: the selected file, or for a folder picker the
    /// selected folder, else (nothing or a file selected) the one that's
    /// open.
    pub(crate) fn pick(&mut self) {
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
    pub(crate) fn save_named(&mut self, typed: &str) {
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

    pub(crate) fn replace_confirmed(&mut self) {
        if let Some(path) = self.replacing.take() {
            self.choose(path);
        }
    }

    /// The answer: `run` prints it once the window has gone.
    pub(crate) fn choose(&mut self, path: PathBuf) {
        self.picked = Some(path);
        let _ = slint::quit_event_loop();
    }

    pub(crate) fn single_selection(&self) -> Option<PathBuf> {
        let mut selected = self.selection.iter();
        match (selected.next(), selected.next()) {
            (Some(path), None) => Some(path.clone()),
            _ => None,
        }
    }

    /// The selection in the order it's shown.
    pub(crate) fn selected(&self) -> Vec<PathBuf> {
        self.shown
            .iter()
            .map(|&i| &self.entries[i].path)
            .filter(|path| self.selection.contains(*path))
            .cloned()
            .collect()
    }

    pub(crate) fn sort_by(&mut self, column: Column) {
        if self.sort == column {
            self.descending = !self.descending;
        } else {
            self.sort = column;
            self.descending = false;
        }
        self.arrange();
    }

    pub(crate) fn start_prompt(&mut self, prompt: Prompt) {
        // Nothing is made in a tag view: it isn't a folder.
        if self.in_trash || (prompt == Prompt::NewFolder && self.tag.is_some()) {
            return;
        }
        let text = match &prompt {
            Prompt::Closed | Prompt::NewTag => String::new(),
            Prompt::RenameTag(tag) => tag.clone(),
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

    pub(crate) fn prompt_accepted(&mut self, text: &str) {
        let done = match self.prompt {
            Prompt::Closed | Prompt::NewTag | Prompt::RenameTag(_) => return,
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

    pub(crate) fn trash(&mut self) {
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
    pub(crate) fn trash_paths(&mut self, paths: &[PathBuf]) {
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

    pub(crate) fn clip(&mut self, how: Paste) {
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
    pub(crate) fn can_paste(&self) -> bool {
        !self.busy && self.in_folder() && self.clipboard.has_paths()
    }

    /// Rows and cells can be dragged: not in the trash, nor while picking.
    pub(crate) fn can_drag(&self) -> bool {
        !self.in_trash && self.picking.is_none()
    }

    /// What a drop target in the window stands for: `kind` "row" (a folder
    /// in the listing), "place" (the sidebar), "crumb" (the path) or "pane"
    /// (anywhere else in this pane, from the other one: its folder).
    pub(crate) fn landing(&self, kind: &str, index: usize) -> Option<Landing> {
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

    /// `paths` let go on `landing`: on the same drive moved, or with Ctrl
    /// (`how` a copy) copied; onto another drive copied, Ctrl or not
    /// (`ops::drop_how`, [371]). The trash takes them at once, whatever the
    /// modifiers; a copy or move is handed back to run off this thread, with
    /// the browser marked busy until [`Browser::transferred`]. A move to
    /// where everything already is does nothing.
    pub(crate) fn drop_onto(&mut self, paths: Vec<PathBuf>, landing: Landing, how: Paste) -> Option<Transfer> {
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
        let how = ops::drop_how_by(&paths, &dest, how == Paste::Copy, self.device);
        if how == Paste::Move && paths.iter().all(|path| path.parent() == Some(dest.as_path())) {
            return None;
        }
        self.busy = true;
        self.note = format!("{} {}…", if how == Paste::Copy { "copying" } else { "moving" }, count(paths.len()));
        Some(Transfer { paths, dest, how })
    }

    /// A dropped copy or move finished: as a paste, saying where it went.
    pub(crate) fn transferred(&mut self, result: Result<Pasted, String>, how: Paste, dest: &Path) {
        let ok = result.is_ok();
        self.pasted(result, how);
        if ok && let Some(name) = dest.file_name() {
            self.note = format!("{} to {}", self.note, name.to_string_lossy());
        }
    }

    /// The selected trash items, in the order they're shown.
    pub(crate) fn selected_trashed(&self, paths: &[PathBuf]) -> Vec<TrashItem> {
        paths.iter().filter_map(|path| self.trashed.get(path).cloned()).collect()
    }

    /// Put back: each selected item goes back where it came from, under a
    /// free name, its folder made again if it's gone.
    pub(crate) fn put_back(&mut self) {
        let items = self.selected_trashed(&self.selected());
        if items.is_empty() {
            return;
        }
        let n = items.len();
        let was: Vec<PathBuf> = items.iter().map(TrashItem::original_path).collect();
        match ops::put_back(items) {
            Ok(landed) => {
                self.note = match was.iter().zip(&landed).find(|(was, now)| was != now) {
                    Some((_, now)) if n == 1 => {
                        format!("put back as {}", now.file_name().unwrap_or_default().to_string_lossy())
                    }
                    Some(_) => format!("put back {}, some under a new name", count(n)),
                    None => format!("put back {}", count(n)),
                };
            }
            Err(err) => self.error = err,
        }
        self.selection.clear();
        self.reload(None);
    }

    /// Empty trash, asked first. Nothing to ask with nothing in it.
    pub(crate) fn ask_empty(&mut self) {
        if self.in_trash && !self.entries.is_empty() {
            self.asking = Some(Ask::Empty);
        }
    }

    /// The question in the bottom bar, and the word on its button.
    pub(crate) fn question(&self) -> (String, &'static str) {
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
            Some(Ask::DeleteTag { tag, pictures }) => {
                let carried = match pictures {
                    0 => "No picture has it.".to_owned(),
                    1 => "1 picture has it.".to_owned(),
                    n => format!("{n} pictures have it."),
                };
                (format!("Delete the tag {tag}? {carried}"), "delete tag")
            }
            Some(Ask::MergeTag { from, into }) => (format!("{into} is already a tag. Merge {from} into it?"), "merge"),
        }
    }

    /// Yes to the question: it's done, and can't be undone.
    pub(crate) fn confirmed(&mut self) {
        match self.asking.take() {
            // The pull is the window's: `Panes::confirmed` starts it.
            None | Some(Ask::Pull(_) | Ask::DeleteTag { .. } | Ask::MergeTag { .. }) => return,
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

    pub(crate) fn pasted(&mut self, result: Result<Pasted, String>, how: Paste) {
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

    pub(crate) fn summary(&self) -> String {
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

    /// The status rail's state ([337]): the summary, and the space free on
    /// the folder's disk after it where it's known. A note stands alone.
    pub(crate) fn rail_state(&self) -> String {
        let summary = self.summary();
        match self.free {
            Some(free) if self.note.is_empty() => format!("{summary} · {} free", listing::size_label(free)),
            _ => summary,
        }
    }

    /// The status rail's place ([337]): the folder as people say it
    /// (`~/Pictures`), or the trash, or the tag.
    pub(crate) fn rail_place(&self) -> String {
        match &self.tag {
            Some(tag) => tag.clone(),
            None if self.in_trash => "Trash".to_owned(),
            None => home_relative(&self.dir),
        }
    }

    pub(crate) fn crumbs(&self) -> Vec<(Crumb, PathBuf)> {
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
    pub(crate) fn badges(&self, dir: &Path) -> (SharedString, SharedString) {
        let Some(roles) = &self.roles else { return Default::default() };
        let roles = roles.borrow();
        if !roles.own(dir) {
            return Default::default();
        }
        (roles.said(dir, Role::Input).into(), roles.said(dir, Role::Output).into())
    }

    pub(crate) fn row(&self, entry: &Entry) -> Row {
        let (inputs, outputs) =
            if entry.dir && self.in_folder() { self.badges(&entry.path) } else { Default::default() };
        Row {
            inputs,
            outputs,
            name: entry.name.as_str().into(),
            dir: entry.dir,
            size: if entry.dir { SharedString::new() } else { listing::size_label(entry.size).into() },
            modified: entry.modified.map(listing::date_label).unwrap_or_default().into(),
            kind: exhibition::kind_label(&entry.kind, entry.dir).into(),
            glyph: entry.glyph().into(),
            icon: exhibition::icon(&entry.kind, entry.dir).into(),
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
    pub(crate) fn cell_indices(&self) -> &[usize] {
        let end = self.cells.end.min(self.shown.len());
        &self.shown[self.cells.start.min(end)..end]
    }

    /// The window says which items are on screen. The rows move only when
    /// that leaves the ones it has, or when they're many screens' worth.
    /// True when they did.
    pub(crate) fn set_visible(&mut self, first: usize, end: usize) -> bool {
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
    pub(crate) fn rebuild_cells(&mut self) {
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
    pub(crate) fn wanted(&self) -> thumbs::Size {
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
    pub(crate) fn fitted(&mut self, width: f32, height: f32) {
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
    pub(crate) fn request_thumbnails(&mut self) {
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
    pub(crate) fn thumbnail_done(&mut self, done: &thumbs::Done) {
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
    pub(crate) fn present_pane(&mut self, app: &App, slot: usize) {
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
    pub(crate) fn cursor_index(&self) -> i32 {
        self.cursor.as_deref().and_then(|path| self.index_of(path)).map_or(-1, |i| i as i32)
    }

    /// Pushes what the rest of the window shows to it, from this pane: the
    /// active one, whose sidebar, toolbar and bottom bar these are.
    pub(crate) fn present_window(&mut self, app: &App) {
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
        app.set_selected_count(self.selection.len() as i32);
        app.set_can_paste(self.can_paste());
        app.set_status(self.summary().into());
        app.set_rail_status(self.rail_state().into());
        app.set_place(self.rail_place().into());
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
    pub(crate) fn present(&mut self, app: &App) {
        self.present_pane(app, 0);
        self.present_window(app);
    }
}

/// A folder as people say it: under home, `~/Pictures`.
pub(crate) fn home_relative(dir: &Path) -> String {
    match dirs::home_dir().and_then(|home| dir.strip_prefix(home).ok().map(Path::to_owned)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => dir.display().to_string(),
    }
}

/// Bytes free for the person on the disk `folder` is on, asked of `df`
/// (POSIX, so Linux and macOS; elsewhere it isn't there and nothing shows),
/// as Hello asks it. *std has no call for it, and `df` costs no dependency.*
pub(crate) fn disk_free(folder: &Path) -> Option<u64> {
    let output = std::process::Command::new("df").arg("-Pk").arg(folder).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned()).and_then(|df| df_free(&df))
}

/// The `Available` column of `df -Pk`'s one row, which is in KiB, as bytes.
/// Found from the capacity (`41%`) after it, since a file system's or a
/// mount point's name may hold spaces.
pub(crate) fn df_free(df: &str) -> Option<u64> {
    let fields: Vec<&str> = df.lines().nth(1)?.split_whitespace().collect();
    let capacity = fields.iter().rposition(|field| field.strip_suffix('%').is_some_and(|n| n.parse::<u8>().is_ok()))?;
    let kib: u64 = fields.get(capacity.checked_sub(1)?)?.parse().ok()?;
    Some(kib * 1024)
}

/// What every drag from this window carries besides its paths, so even a
/// drag with none (an unselected row) is a drag Slint will start.
pub(crate) const DRAG_MARK: &str = "zyme-files";

pub(crate) fn count(n: usize) -> String {
    if n == 1 { "1 item".to_owned() } else { format!("{n} items") }
}
