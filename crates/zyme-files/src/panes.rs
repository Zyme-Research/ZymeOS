//! [`Panes`]: the window's one or two panes and which is active.

use crate::*;

/// The window's panes: one, or two side by side, and which is active.
pub(crate) struct Panes {
    /// The first is on the left. Never empty, never more than two.
    pub(crate) panes: Vec<Browser>,
    pub(crate) active: usize,
    /// Where a new pane's thumbnails go: the same channel as the first's.
    pub(crate) thumbnails: futures_channel::mpsc::UnboundedSender<thumbs::Done>,
    /// Where the split is remembered; none while picking or saving.
    pub(crate) settings: Option<PathBuf>,
    /// What was last written there.
    pub(crate) saved: Option<Settings>,
    /// The panel on the right, of the active pane.
    pub(crate) inspector: Inspector,
    /// The tags of `~/Zyme`'s tree, for TAGS and the tag views, shared with
    /// the panes and the inspector; and whether the tick follows them
    /// (browsing only).
    pub(crate) tagged: Rc<RefCell<Tagged>>,
    pub(crate) follow_tags: bool,
    /// The sidebar's TAGS, the same model every time.
    pub(crate) tag_rows: Rc<VecModel<TagRow>>,
    /// Pull, in the inspector: one at a time, for the window.
    pub(crate) pull: Pull,
    /// The apps' input and output folders, shared with the panes; and the
    /// sidebar's folders outside `~/Zyme` among them, as last shown, the
    /// same model every time.
    pub(crate) roles: Rc<RefCell<Roles>>,
    pub(crate) elsewhere: Vec<PathBuf>,
    pub(crate) elsewhere_rows: Rc<VecModel<Place>>,
    /// A missing folder clicked in that section ([543]), and the active
    /// pane's folder then: the inspector shows its card until the pane goes
    /// elsewhere, or it's back, unlinked or replaced.
    pub(crate) missing: Option<(PathBuf, PathBuf)>,
    /// The sidebar's places, as the person arranged them, for every pane.
    pub(crate) places: Places,
    /// The sidebar's sections folded away.
    pub(crate) folded: Folded,
    /// The drives plugged in, for DRIVES (browsing and picking alike), and
    /// whether the tick follows them (the window, not the tests); the same
    /// model every time.
    pub(crate) drives: drives::Watch,
    pub(crate) follow_drives: bool,
    pub(crate) drive_rows: Rc<VecModel<DriveRow>>,
    /// Orb is installed, so the menu offers "Open in Orb" ([306]). Set as
    /// the window opens (`orb::installed`); never in the tests' windows.
    pub(crate) orb: bool,
    /// The number keys that tag ([396]), kept in `settings.json`; and the
    /// tag waiting for its key after Set key…, until a number, Esc or the
    /// next action.
    pub(crate) keys: TagKeys,
    pub(crate) keying: Option<String>,
}

impl Panes {
    /// The window's panes, starting with `first`. Browsing, it shares the
    /// tags of its `~/Zyme`; they're read when the tick follows them.
    pub(crate) fn new(mut first: Browser, thumbnails: futures_channel::mpsc::UnboundedSender<thumbs::Done>) -> Self {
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
            missing: None,
            places,
            folded: Folded::default(),
            drives: drives::Watch::new(),
            follow_drives: false,
            drive_rows: Rc::new(VecModel::default()),
            orb: false,
            keys: TagKeys::new(None),
            keying: None,
        }
    }

    pub(crate) fn active(&self) -> &Browser {
        &self.panes[self.active]
    }

    pub(crate) fn active_mut(&mut self) -> &mut Browser {
        &mut self.panes[self.active]
    }

    pub(crate) fn split(&self) -> bool {
        self.panes.len() > 1
    }

    /// A pane beside the first, opened at `to`, or at home if that can't be
    /// read (the reason stays, as an error).
    pub(crate) fn add_pane(&mut self, to: &Location) {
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
    pub(crate) fn toggle_split(&mut self) {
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
    pub(crate) fn open(&mut self, remembered: Option<&Settings>, trash: bool, start: Option<PathBuf>, choosing: bool) {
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
    pub(crate) fn snapshot(&self) -> Settings {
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
            drives_folded: self.folded.drives,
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
    pub(crate) fn recall(&mut self, remembered: Option<&Settings>) {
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
                drives: settings.drives_folded,
            };
        }
        self.keep_places(remembered.and_then(|settings| settings.places.clone()));
    }

    /// Where the window's settings come from: `path`, `files.json`'s.
    /// Browsing reads it and writes it back on the way out, and gets what it
    /// read; the pickers ([417]) read its places and picture size but keep
    /// no path to write to, so a size set in one lasts for that picker only.
    pub(crate) fn settle(&mut self, path: Option<PathBuf>, choosing: bool) -> Option<Settings> {
        if choosing {
            self.settings = None;
            self.glance(path.as_deref().and_then(Settings::load).as_ref());
            None
        } else {
            self.settings = path;
            let remembered = self.settings.as_deref().and_then(Settings::load);
            self.recall(remembered.as_ref());
            remembered
        }
    }

    /// A picker: the person's places and picture size, as browsing left
    /// them, and nothing else (the views, the folds and the split stay
    /// browsing's).
    pub(crate) fn glance(&mut self, stored: Option<&Settings>) {
        if let Some(settings) = stored {
            self.panes[0].size = settings.size.clamp(*SIZES.start(), *SIZES.end());
        }
        self.keep_places(stored.and_then(|settings| settings.places.clone()));
    }

    /// The places `files.json` kept, in every pane. The pickers show them
    /// too, though they don't change them.
    pub(crate) fn keep_places(&mut self, kept: Option<Vec<Remembered>>) {
        self.places.keep(kept);
        self.spread_places();
    }

    /// The places as they are now, in every pane's sidebar.
    pub(crate) fn spread_places(&mut self) {
        let shown = self.places.shown();
        for pane in &mut self.panes {
            pane.places.clone_from(&shown);
            pane.stale = true;
        }
    }

    /// The places are changed only while browsing.
    pub(crate) fn arranging(&self) -> bool {
        self.active().picking.is_none()
    }

    /// The folder "Add to Places" adds from a folder's menu, in the active
    /// pane: the one selected folder, or with nothing selected the open
    /// folder; not one that's a place already.
    pub(crate) fn place_target(&self) -> Option<PathBuf> {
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
    pub(crate) fn add_place(&mut self, dir: &Path) {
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
    pub(crate) fn add_chosen_place(&mut self) {
        if let Some(dir) = self.place_target() {
            self.add_place(&dir);
        }
    }

    /// "Add to Places" on step `index` of pane `pane`'s path.
    pub(crate) fn add_crumb_place(&mut self, pane: usize, index: usize) {
        let Some(browser) = self.panes.get(pane).filter(|browser| browser.in_folder()) else { return };
        if let Some((_, dir)) = browser.crumbs().into_iter().nth(index) {
            self.add_place(&dir);
        }
    }

    /// "Remove from Places" on the place at `index`.
    pub(crate) fn remove_place(&mut self, index: usize) {
        if self.arranging() && self.places.remove(index) {
            self.spread_places();
        }
    }

    /// The place at `from` dragged to `to` in the list.
    pub(crate) fn move_place(&mut self, from: usize, to: usize) {
        if self.arranging() && self.places.reorder(from, to) {
            self.spread_places();
        }
    }

    /// "Restore default places" on the PLACES heading.
    pub(crate) fn restore_places(&mut self) {
        if self.arranging() {
            self.places.restore();
            self.spread_places();
        }
    }

    /// A sidebar heading clicked: its section folded or unfolded.
    pub(crate) fn toggle_section(&mut self, section: &str) {
        let folded = match section {
            "places" => &mut self.folded.places,
            "elsewhere" => &mut self.folded.elsewhere,
            "tags" => &mut self.folded.tags,
            "drives" => &mut self.folded.drives,
            _ => return,
        };
        *folded = !*folded;
    }

    /// The slider: every pane's grid, at once.
    pub(crate) fn set_size(&mut self, size: u32) {
        for pane in &mut self.panes {
            pane.size = size.clamp(*SIZES.start(), *SIZES.end());
            pane.request_thumbnails();
        }
    }

    /// A large view was read: to the pane showing it.
    pub(crate) fn view_done(&mut self, view: View) {
        if let Some(pane) = self.panes.iter_mut().find(|pane| pane.viewing.as_ref() == Some(&view.0)) {
            pane.view_done(view);
        }
    }

    /// Writes down the split and where the panes are, when that changed.
    /// Failing to is no reason to stop browsing, so it's quiet.
    pub(crate) fn remember(&mut self) {
        let Some(path) = &self.settings else { return };
        let now = self.snapshot();
        if self.saved.as_ref() != Some(&now) && now.save(path).is_ok() {
            self.saved = Some(now);
        }
    }

    /// The poll: the tags first, when followed, so a tag view gathers what
    /// they say now; then every pane. True when the tag list changed or any
    /// pane read its folder (or tag) again.
    pub(crate) fn follow_disk(&mut self) -> bool {
        let listed = self.follow_tags && self.tagged.borrow_mut().refresh();
        let assigned = self.roles.borrow_mut().refresh();
        if assigned {
            self.restyle();
        }
        let plugged = self.follow_drives && self.drives.poll().is_some();
        let keyed = self.keys.refresh();
        let changed = self.panes.iter_mut().fold(false, |any, pane| pane.follow_disk() | any);
        if changed {
            self.inspector.forget();
        }
        changed || listed || assigned || plugged || keyed
    }

    /// A drive in DRIVES clicked: opened in the active pane when it's
    /// mounted; else it's to be mounted, which takes a moment, and is
    /// returned for that.
    pub(crate) fn go_drive(&mut self, index: usize) -> Option<Drive> {
        let drive = self.drives.drives().get(index).cloned()?;
        let pane = self.active_mut();
        match &drive.mount {
            Some(mount) => {
                pane.open_dir(mount, true);
                self.say_read_only(mount);
                None
            }
            None => {
                pane.note = format!("mounting {}…", drive.name);
                Some(drive)
            }
        }
    }

    /// A mount finished: the drives listed again, and the drive opened in
    /// the active pane, or why it couldn't be mounted.
    pub(crate) fn mounted(&mut self, result: Result<PathBuf, String>) {
        self.drives.rescan();
        let pane = self.active_mut();
        match result {
            Ok(mount) => {
                pane.open_dir(&mount, true);
                self.say_read_only(&mount);
            }
            Err(err) => pane.error = err,
        }
    }

    /// A drive opened at `mount`: when it's read-only (a Unix filesystem
    /// whose top folder isn't the person's), the bottom bar says so, and
    /// where to change it.
    fn say_read_only(&mut self, mount: &Path) {
        let Some(drive) = self.drives.drives().iter().find(|drive| drive.mount.as_deref() == Some(mount)) else {
            return;
        };
        if drive.read_only {
            let note = format!("{} is read-only: right-click it in DRIVES to make it writable", drive.name);
            self.active_mut().note = note;
        }
    }

    /// "Make writable" in drive `index`'s menu: a mounted read-only drive,
    /// for the work off the UI thread (`sudo` may take a moment).
    pub(crate) fn writable_target(&mut self, index: usize) -> Option<Drive> {
        let drive = self.drives.drives().get(index).filter(|drive| drive.mounted() && drive.read_only).cloned()?;
        self.active_mut().note = format!("making {} writable…", drive.name);
        Some(drive)
    }

    /// Making a drive writable finished: the drives listed again, and
    /// whether it is, or why it was left as it is.
    pub(crate) fn made_writable(&mut self, drive: &Drive, result: Result<(), String>) {
        self.drives.rescan();
        let pane = self.active_mut();
        match result {
            Ok(()) => pane.note = format!("{} is writable", drive.name),
            Err(err) => pane.error = err,
        }
    }

    /// Eject beside drive `index`: it and every drive listed now, for the
    /// work off the UI thread. A pane showing anything on its disk leaves
    /// first (for where it starts), so Files holds nothing open there.
    pub(crate) fn eject_target(&mut self, index: usize) -> Option<(Drive, Vec<Drive>)> {
        let all = self.drives.drives().to_vec();
        let drive = all.get(index).filter(|drive| drive.mounted()).cloned()?;
        let on_disk: Vec<&Drive> = all.iter().filter(|other| other.disk == drive.disk).collect();
        for pane in &mut self.panes {
            if pane.in_folder() && on_disk.iter().any(|other| other.holds(&pane.dir)) {
                let choosing = pane.picking.is_some();
                pane.start_at(None, choosing);
            }
        }
        self.active_mut().note = format!("ejecting {}…", drive.name);
        Some((drive, all))
    }

    /// An eject finished: the drives listed again, and whether it can be
    /// pulled out.
    pub(crate) fn ejected(&mut self, drive: &Drive, result: Result<(), String>) {
        self.drives.rescan();
        let pane = self.active_mut();
        match result {
            Ok(()) if drive.removable => pane.note = format!("{} can be unplugged", drive.name),
            Ok(()) => pane.note = format!("{} is unmounted", drive.name),
            Err(err) => pane.error = err,
        }
    }

    /// DRIVES' rows, the active pane's drive marked.
    pub(crate) fn present_drives(&mut self, app: &App) {
        let pane = self.active();
        let rows: Vec<DriveRow> = self
            .drives
            .drives()
            .iter()
            .map(|drive| DriveRow {
                name: drive.name.as_str().into(),
                current: pane.in_folder() && drive.mount.as_deref() == Some(pane.dir.as_path()),
                mounted: drive.mounted(),
                read_only: drive.read_only,
            })
            .collect();
        if !self.drive_rows.iter().eq(rows.iter().cloned()) {
            self.drive_rows.set_vec(rows);
        }
        app.set_drives(ModelRc::from(Rc::clone(&self.drive_rows)));
        app.set_drives_open(!self.folded.drives);
    }

    /// `io.json` changed: every pane's rows and places are made again, with
    /// the badges as they are now.
    pub(crate) fn restyle(&mut self) {
        for pane in &mut self.panes {
            pane.stale = true;
        }
    }

    /// The folder "Use as … for ▸" is for, in the active pane: the one
    /// selected folder, or with nothing selected the open folder; a folder
    /// of your own, browsing, in a folder (not the trash or a tag view).
    pub(crate) fn io_target(&self) -> Option<PathBuf> {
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

    /// The folder the inspector's card is for ([540]): the active pane's
    /// open folder, whatever is selected in it; a folder of your own,
    /// browsing, in a folder (not the trash or a tag view).
    pub(crate) fn here_target(&self) -> Option<PathBuf> {
        let pane = self.active();
        if pane.picking.is_some() || !pane.in_folder() {
            return None;
        }
        self.roles.borrow().own(&pane.dir).then(|| pane.dir.clone())
    }

    /// "Use as … for ▸"'s folder: the open folder's from the inspector's
    /// card (`here`), else the menu's (`io_target`).
    fn use_target(&self, here: bool) -> Option<PathBuf> {
        if here { self.here_target() } else { self.io_target() }
    }

    /// The Docs entry "Show documentation" opens, when the menu is for one
    /// of Zyme's kinds of file (`zyme_filing::kinds`) or any other folder,
    /// with a page: the one selected thing, or with nothing selected the
    /// open folder (so the empty background offers it too). Never in
    /// the trash, nor while picking.
    pub(crate) fn docs_entry(&self) -> Option<&'static str> {
        let pane = self.active();
        if pane.picking.is_some() || pane.in_trash {
            return None;
        }
        let target = match pane.selection.len() {
            0 if pane.in_folder() => pane.dir.clone(),
            1 => pane.single_selection()?,
            _ => return None,
        };
        let roles = self.roles.borrow();
        let none = zyme_io::config::Entries::new();
        let entries = roles.watch.as_ref().map_or(&none, Watch::entries);
        kinds::docs(&target, entries, roles.zyme.as_deref()).filter(|entry| zyme_app::docs::exists(entry))
    }

    /// "Show documentation" chosen: Docs opens at the entry, or the status
    /// line says why it couldn't.
    pub(crate) fn show_docs(&mut self, entry: &str) {
        if let Err(err) = zyme_app::docs::show(entry) {
            self.active_mut().error = format!("can't open Docs: {err}");
        }
    }

    /// The folder "Open in Orb" would show: the one the active pane has open.
    /// None where Orb isn't installed, in a picker, in the trash or in a tag's
    /// view (no one folder is shown there).
    pub(crate) fn orb_folder(&self) -> Option<PathBuf> {
        let pane = self.active();
        (self.orb && pane.picking.is_none() && pane.in_folder()).then(|| pane.dir.clone())
    }

    /// "Open in Orb" chosen: Orb starts on the folder shown, or the status
    /// line says why it couldn't.
    pub(crate) fn open_in_orb(&mut self) {
        if let Some(folder) = self.orb_folder()
            && let Err(err) = orb::open(&folder)
        {
            self.active_mut().error = format!("can't open Orb: {err}");
        }
    }

    /// The apps "Use as input (or output) for ▸" lists, as it opens: for
    /// the open folder when `here` (the inspector's card), else the menu's.
    pub(crate) fn app_items(&self, role: Role, here: bool) -> Vec<ZMenuItem> {
        self.use_target(here).map(|dir| self.roles.borrow().apps(&dir, role)).unwrap_or_default()
    }

    /// An app chosen there: its input (or output) is now the target folder,
    /// and the badges move at once.
    pub(crate) fn use_as(&mut self, role: Role, slug: &str, here: bool) {
        let Some(dir) = self.use_target(here) else { return };
        let set = self.roles.borrow_mut().set(slug, role, dir);
        match set {
            Ok(()) => {
                self.restyle();
                // Allowed, but said plainly.
                let overlap = self.roles.borrow().overlap(slug);
                if let Some(overlap) = overlap {
                    self.active_mut().note = overlap;
                }
            }
            Err(err) => self.active_mut().error = err,
        }
    }

    /// A folder in the sidebar's section of app folders outside `~/Zyme`,
    /// opened in the active pane. One that's missing isn't opened: it's
    /// selected, and the inspector shows which apps use it, with Unlink and
    /// Choose another… ([543]).
    pub(crate) fn go_elsewhere(&mut self, index: usize) {
        let Some(dir) = self.elsewhere.get(index).cloned() else { return };
        if dir.is_dir() {
            self.missing = None;
            self.active_mut().open_dir(&dir, true);
        } else {
            self.missing = Some((dir, self.active().dir.clone()));
            self.inspector.show();
        }
    }

    /// The missing folder whose card the inspector shows, if any.
    pub(crate) fn missing_folder(&self) -> Option<&Path> {
        self.missing.as_ref().map(|(dir, _)| dir.as_path())
    }

    /// Unlink, on a missing folder's card: it's taken out of every app's
    /// entry that names it.
    pub(crate) fn unlink_missing(&mut self) {
        let Some(dir) = self.missing_folder().map(Path::to_owned) else { return };
        let unlinked = self.roles.borrow_mut().unlink(&dir);
        match unlinked {
            Ok(()) => {
                self.missing = None;
                self.active_mut().note = format!("unlinked {}", file_name(&dir));
                self.restyle();
            }
            Err(err) => self.active_mut().error = err,
        }
    }

    /// Choose another…, answered: every app that used the missing folder
    /// uses `to` instead.
    pub(crate) fn replace_missing(&mut self, from: &Path, to: &Path) {
        let rewired = self.roles.borrow_mut().rewire(from, to);
        match rewired {
            Ok(()) => {
                self.missing = None;
                self.active_mut().note = format!("{} is used instead", file_name(to));
                self.restyle();
            }
            Err(err) => self.active_mut().error = err,
        }
    }

    /// The tags edited: tag views gather again, keeping their selection
    /// where it's still there.
    pub(crate) fn regather(&mut self) {
        for pane in &mut self.panes {
            if pane.tag.is_some() {
                pane.reload(None);
            }
        }
    }

    /// The inspector's "show in folder": from a tag view, the one selected
    /// picture's own folder, with it selected.
    pub(crate) fn show_in_folder(&mut self) {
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
    pub(crate) fn toggle_inspector(&mut self) {
        self.inspector.toggle(&self.panes[self.active]);
    }

    /// The inspector's METADATA heading: folded or unfolded, from now on.
    pub(crate) fn toggle_metadata(&mut self) {
        self.inspector.toggle_metadata();
    }

    /// A tag typed in the inspector, for the active pane's selected pictures.
    pub(crate) fn add_tag(&mut self, typed: &str) {
        self.inspector.add_tag(&mut self.panes[self.active], typed);
        self.regather();
    }

    pub(crate) fn remove_tag(&mut self, tag: &str) {
        self.inspector.remove_tag(&mut self.panes[self.active], tag);
        self.regather();
    }

    /// The tag keys work here ([396]): browsing (the pickers have no tags),
    /// and not in the trash.
    fn tags_here(&self) -> bool {
        let pane = self.active();
        pane.picking.is_none() && pane.tagged.is_some() && !pane.in_trash
    }

    /// Set key… in a tag's menu: the next number is its key.
    pub(crate) fn start_keying(&mut self, tag: &str) {
        if self.tags_here() {
            self.keying = Some(tag.to_owned());
        }
    }

    /// The number pressed after Set key…: `key` is `tag`'s now, moved from
    /// any tag that had it, said in the status line.
    pub(crate) fn set_tag_key(&mut self, tag: &str, key: &str) {
        let Some(key) = tag_keys::key_of(key, false) else { return };
        let note = match self.keys.change(|keys, _| keys.give(key, tag)) {
            Ok(Some(lost)) => format!("{key} now tags {tag}, not {lost}"),
            Ok(None) => format!("{key} now tags {tag}"),
            Err(err) => return self.active_mut().error = err,
        };
        self.active_mut().note = note;
    }

    /// Clear key in a tag's menu: it has no key now.
    pub(crate) fn clear_tag_key(&mut self, tag: &str) {
        match self.keys.change(|keys, _| keys.forget(tag)) {
            Ok(Some(key)) => self.active_mut().note = format!("{key} no longer tags {tag}"),
            Ok(None) => {}
            Err(err) => self.active_mut().error = err,
        }
    }

    /// TAGS as listed: every tag in `~/Zyme`'s tree with its count, and the
    /// made ones no picture has, at 0 ([397]).
    pub(crate) fn listed_tags(&self) -> Vec<Listed> {
        tags::with_made(self.tagged.borrow().listed(), self.keys.made())
    }

    /// The tag TAGS lists as `tag`, in any case, spelled as it's listed.
    fn listed_as(&self, tag: &str) -> Option<String> {
        self.listed_tags().into_iter().find(|listed| tags::same(&listed.name, tag)).map(|listed| listed.name)
    }

    /// New tag… in TAGS ([397]): its name asked in the prompt strip.
    pub(crate) fn start_new_tag(&mut self) {
        if self.tags_here() {
            self.active_mut().start_prompt(Prompt::NewTag);
        }
    }

    /// Rename in a tag's menu ([397]): its new name asked in the prompt
    /// strip, the old one there to edit.
    pub(crate) fn start_rename_tag(&mut self, tag: &str) {
        if self.tags_here() {
            self.active_mut().start_prompt(Prompt::RenameTag(tag.to_owned()));
        }
    }

    /// The prompt strip's name, typed: a tag's is answered here, a file's
    /// or folder's by the pane.
    pub(crate) fn prompt_accepted(&mut self, text: &str) {
        match self.active().prompt.clone() {
            Prompt::NewTag => self.new_tag(text),
            Prompt::RenameTag(from) => self.rename_typed(&from, text),
            _ => self.active_mut().prompt_accepted(text),
        }
    }

    /// A tag's typed name made plain, or why not, the prompt left open with
    /// it so it can be fixed.
    fn typed_tag(&mut self, text: &str) -> Option<String> {
        let tag = tags::clean(text);
        if tag.is_none() {
            let pane = self.active_mut();
            pane.prompt_text = text.to_owned();
            pane.error = "a tag is a word or a few, up to 64 characters".to_owned();
        }
        tag
    }

    /// A new tag named ([397]): listed in TAGS at 0 until it's deleted,
    /// kept beside the tag keys. A name in use is refused, the prompt left
    /// open.
    fn new_tag(&mut self, text: &str) {
        let Some(tag) = self.typed_tag(text) else { return };
        if let Some(known) = self.listed_as(&tag) {
            let pane = self.active_mut();
            pane.prompt_text = text.to_owned();
            pane.error = format!("{known} is already a tag");
            return;
        }
        match self.keys.change(|_, made| made.make(&tag)) {
            Ok(_) => {
                let pane = self.active_mut();
                pane.prompt = Prompt::Closed;
                pane.note = format!("{tag} made: drag pictures onto it in TAGS");
            }
            Err(err) => self.active_mut().error = err,
        }
    }

    /// A tag's new name typed ([397]). The name of another tag in use
    /// merges the two, asked first in the bottom bar; anything else renames
    /// it at once (only a new spelling, `paper` to `Paper`, too).
    fn rename_typed(&mut self, from: &str, text: &str) {
        let Some(to) = self.typed_tag(text) else { return };
        self.active_mut().prompt = Prompt::Closed;
        if to == from {
            return;
        }
        match self.listed_as(&to).filter(|into| !tags::same(into, from)) {
            Some(into) => self.active_mut().asking = Some(Ask::MergeTag { from: from.to_owned(), into }),
            None => self.rename_tag(from, &to, false),
        }
    }

    /// `~/Zyme`'s tree as it is now, for a change to every folder in it.
    fn tag_folders(&self) -> Vec<PathBuf> {
        let mut tagged = self.tagged.borrow_mut();
        tagged.refresh();
        tagged.walked().to_vec()
    }

    /// Folders rewritten ([397]): read again, so TAGS and the views show
    /// it, and those that couldn't be said in the bottom bar.
    fn rewritten(&mut self, done: &tags::Rewritten, doing: &str) {
        {
            let mut tagged = self.tagged.borrow_mut();
            for dir in &done.written {
                tagged.saved(dir);
            }
        }
        let error = match done.failed.as_slice() {
            [] => return,
            [(dir, err)] => format!("can't {doing} in {}, left as it was: {err}", dir.display()),
            [(dir, err), rest @ ..] => format!(
                "can't {doing} in {} folders, left as they were: {}: {err}, and {} more",
                done.failed.len(),
                dir.display(),
                rest.len()
            ),
        };
        self.active_mut().error = error;
    }

    /// Renames `from` to `to` on every picture under `~/Zyme` ([397]),
    /// merging with `to` when it's in use (`merging`). Its key follows it,
    /// unless it merges into a tag that has a key of its own, which keeps
    /// that one; a made tag follows it too; and so does any pane showing
    /// its view.
    fn rename_tag(&mut self, from: &str, to: &str, merging: bool) {
        let done = tags::rename_everywhere(&self.tag_folders(), from, to);
        self.rewritten(&done, &format!("rename {from}"));
        let kept = self.keys.change(|keys, made| {
            if merging && keys.key_for(to).is_some() {
                keys.forget(from);
            } else {
                keys.rename(from, to);
            }
            made.rename(from, to);
        });
        for pane in &mut self.panes {
            pane.tag_renamed(from, Some(to));
        }
        self.regather();
        let pane = self.active_mut();
        if let Err(err) = kept {
            pane.error = err;
        }
        let on = if done.pictures == 0 { String::new() } else { format!(" on {}", count_pictures(done.pictures)) };
        pane.note = if merging { format!("{from} merged into {to}{on}") } else { format!("{from} renamed {to}{on}") };
    }

    /// Delete in a tag's menu ([397]): asked first in the bottom bar,
    /// saying how many pictures have it.
    pub(crate) fn ask_delete_tag(&mut self, tag: &str) {
        if !self.tags_here() {
            return;
        }
        let pictures = self.listed_tags().iter().find(|listed| tags::same(&listed.name, tag)).map_or(0, |l| l.count);
        self.active_mut().asking = Some(Ask::DeleteTag { tag: tag.to_owned(), pictures });
    }

    /// Takes `tag` off every picture under `~/Zyme` ([397]), and its key and
    /// its being made with it; a pane showing its view goes back to its
    /// folder.
    fn delete_tag(&mut self, tag: &str) {
        let done = tags::delete_everywhere(&self.tag_folders(), tag);
        self.rewritten(&done, &format!("delete {tag}"));
        let kept = self.keys.change(|keys, made| {
            keys.forget(tag);
            made.forget(tag);
        });
        for pane in &mut self.panes {
            pane.tag_renamed(tag, None);
        }
        self.regather();
        let pane = self.active_mut();
        if let Err(err) = kept {
            pane.error = err;
        }
        pane.note = match done.pictures {
            0 => format!("{tag} deleted"),
            n => format!("{tag} deleted, taken off {}", count_pictures(n)),
        };
    }

    /// Pictures dragged onto tag `index` in TAGS ([397]): given it. Only
    /// pictures in your own folders; anything else is refused, said in the
    /// bottom bar.
    fn drop_on_tag(&mut self, index: usize, paths: &[PathBuf]) {
        let Some(tag) = self.tag_rows.row_data(index).map(|row| row.name.to_string()) else { return };
        if !self.tags_here() || paths.is_empty() {
            return;
        }
        let entries = gather(paths);
        let source = &self.panes[self.active];
        let pictures: Vec<PathBuf> = entries
            .iter()
            .filter(|entry| self.inspector.can_tag(source, entry))
            .map(|entry| entry.path.clone())
            .collect();
        let refused = paths.len() - pictures.len();
        let active = &mut self.panes[self.active];
        let given = if pictures.is_empty() { 0 } else { self.inspector.give_tag(active, &pictures, &tag) };
        self.regather();
        let pane = self.active_mut();
        if !pictures.is_empty() {
            pane.note = match (given, pictures.as_slice()) {
                (0, [one]) => format!("{} has {tag} already", file_name(one)),
                (0, _) => format!("{} have {tag} already", count_pictures(pictures.len())),
                (_, [one]) => format!("{tag} given to {}", file_name(one)),
                (n, _) => format!("{tag} given to {}", count_pictures(n)),
            };
        }
        if refused > 0 {
            let what = if pictures.is_empty() { String::new() } else { format!("{refused} not tagged: ") };
            pane.error = format!("{what}only pictures in ~/Zyme take tags");
        }
    }

    /// A number key pressed alone ([396]): its tag on, or off, what it acts
    /// on. The large view's picture while it's open; else the selection, if
    /// anything is selected; else the picture under the pointer
    /// (`hovered`: a pane and an item in it). Only pictures in your own
    /// folders, only while browsing and not in the trash; the window sends
    /// none while a text field has the keys.
    pub(crate) fn tag_key(&mut self, typed: &str, hovered: Option<(usize, usize)>) {
        let Some(key) = tag_keys::key_of(typed, false) else { return };
        // Only where tags are: a tag view, or a folder of your own.
        let pane = self.active();
        let home = self.inspector.home.as_deref();
        let own = pane.tag.is_some() || home.is_some_and(|home| inspector::own_folder(&pane.dir, home));
        if !self.tags_here() || !own {
            return;
        }
        let Some(tag) = self.keys.keys().tag(key).map(str::to_owned) else {
            self.active_mut().note = format!("No tag on {key}");
            return;
        };
        let pane = self.active();
        let (from, paths) = if let Some(viewing) = &pane.viewing {
            (self.active, vec![viewing.clone()])
        } else if !pane.selection.is_empty() {
            (self.active, pane.selected())
        } else if let Some((at, index)) = hovered
            && let Some(path) = self.panes.get(at).filter(|other| !other.in_trash).and_then(|other| other.path(index))
        {
            (at, vec![path.to_owned()])
        } else {
            return;
        };
        let from = &self.panes[from];
        let pictures: Vec<PathBuf> = paths
            .into_iter()
            .filter(|path| from.entry(path).is_some_and(|entry| self.inspector.can_tag(from, entry)))
            .collect();
        let active = &mut self.panes[self.active];
        let Some((toggle, changed)) = self.inspector.toggle_tag(active, &pictures, &tag) else { return };
        let whom = match pictures.as_slice() {
            [one] => one.file_name().map_or_else(|| "1 picture".to_owned(), |name| name.to_string_lossy().into_owned()),
            _ if changed == 1 => "1 picture".to_owned(),
            _ => format!("{changed} pictures"),
        };
        let tag = self.tagged.borrow().spelling(&tag).unwrap_or(tag);
        active.note = match toggle {
            Toggle::Add => format!("{tag} added to {whom}"),
            Toggle::Remove => format!("{tag} taken off {whom}"),
        };
        self.regather();
    }

    /// The Keys sheet's rows: Files' keys, then each number key a tag has.
    pub(crate) fn key_rows(&self) -> Vec<KeyRow> {
        let row = |keys: &str, what: &str| KeyRow { keys: keys.into(), what: what.into() };
        let mut rows: Vec<KeyRow> = keyed::SHEET.iter().map(|(keys, what)| row(keys, what)).collect();
        rows.extend(self.keys.keys().held().map(|(key, tag)| row(&key.to_string(), &format!("Tag {tag}"))));
        rows
    }

    /// The inspector's pull button, into the active pane's folder.
    pub(crate) fn start_pull(&mut self, typed: &str) {
        self.pull.start(&mut self.panes[self.active], typed, false);
    }

    /// Yes to the bottom bar's question: a pull into a hidden folder starts
    /// here, anything else is the active pane's.
    pub(crate) fn confirmed(&mut self) {
        let pane = &mut self.panes[self.active];
        match pane.asking.take() {
            Some(Ask::Pull(count)) => self.pull.start(pane, &count.to_string(), true),
            Some(Ask::DeleteTag { tag, .. }) => self.delete_tag(&tag),
            Some(Ask::MergeTag { from, into }) => self.rename_tag(&from, &into, true),
            asked => {
                pane.asking = asked;
                pane.confirmed();
            }
        }
    }

    /// What the pull's thread reported: a picture that landed shows at once
    /// in every pane on its folder, a failure in the active pane's bottom
    /// bar.
    pub(crate) fn pull_event(&mut self, event: crate::pull::Event) {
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
    /// makes its pane the active one). Places and drives belong to no pane:
    /// a drive's row (`kind` "drive", [371]) takes the files into its top
    /// folder. A drive not mounted, or read-only, takes nothing, wherever
    /// on it the drop lands, and the bottom bar says why.
    pub(crate) fn drop_onto(
        &mut self,
        pane: usize,
        kind: &str,
        index: usize,
        paths: Vec<PathBuf>,
        how: Paste,
    ) -> Option<Transfer> {
        // A tag in TAGS gives itself to the pictures ([397]); nothing moves.
        if kind == "tag" {
            self.drop_on_tag(index, &paths);
            return None;
        }
        // The PLACES heading adds the folders among them; nothing moves.
        if kind == "places" {
            for dir in paths.iter().filter_map(|path| places::placeable(path)) {
                self.add_place(&dir);
            }
            return None;
        }
        if paths.is_empty() || !self.active().can_drag() {
            return None;
        }
        let landing = if kind == "drive" {
            let drive = self.drives.drives().get(index)?;
            let Some(mount) = &drive.mount else {
                let refused = format!("{} isn't mounted: click it in DRIVES to mount it", drive.name);
                self.active_mut().error = refused;
                return None;
            };
            Landing::Folder(mount.clone())
        } else {
            let target = if kind == "place" { self.active } else { pane };
            self.panes.get(target)?.landing(kind, index)?
        };
        if let Landing::Folder(dest) = &landing
            && let Some(drive) = self.drives.drives().iter().find(|drive| drive.read_only && drive.holds(dest))
        {
            let refused = format!("{} is read-only: right-click it in DRIVES to make it writable", drive.name);
            self.active_mut().error = refused;
            return None;
        }
        self.active_mut().drop_onto(paths, landing, how)
    }

    /// A copy or move started in pane `source` finished: `done` tells that
    /// pane, and the other one reads its folder again, with what landed
    /// selected if it landed there.
    pub(crate) fn finished(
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
    pub(crate) fn present(&mut self, app: &App) {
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
            self.listed_tags()
                .iter()
                .map(|listed| TagRow {
                    name: listed.name.as_str().into(),
                    count: listed.count.to_string().into(),
                    current: current.is_some_and(|tag| zyme_filing::tags::same(tag, &listed.name)),
                    key: self.keys.keys().key_for(&listed.name).map(String::from).unwrap_or_default().into(),
                })
                .collect()
        } else {
            Vec::new()
        };
        if !self.tag_rows.iter().eq(rows.iter().cloned()) {
            self.tag_rows.set_vec(rows);
        }
        app.set_tags(ModelRc::from(Rc::clone(&self.tag_rows)));
        // Set key… waits for a number, said where the status is.
        if !self.tags_here() {
            self.keying = None;
        }
        app.set_keying(self.keying.as_deref().unwrap_or_default().into());
        if let Some(tag) = &self.keying {
            let note = format!("press 1–9 or 0 for {tag}'s key · Esc cancels");
            let pane = &mut self.panes[self.active];
            pane.note = note;
            app.set_status(pane.summary().into());
            app.set_rail_status(pane.rail_state().into());
        }
        app.set_key_rows(ModelRc::from(Rc::new(VecModel::from(self.key_rows()))));
        self.present_roles(app);
        self.present_drives(app);
        app.set_places_open(!self.folded.places);
        app.set_elsewhere_open(!self.folded.elsewhere);
        app.set_tags_open(!self.folded.tags);
        app.set_can_add_place(self.place_target().is_some());
        app.set_places_default(self.places.is_default());
    }

    /// The badges' menus and "Show documentation", the inspector's input
    /// and output for the open folder (whatever is selected, [540]), and
    /// the sidebar's app folders outside `~/Zyme`.
    pub(crate) fn present_roles(&mut self, app: &App) {
        let target = self.io_target();
        app.set_docs_entry(self.docs_entry().unwrap_or_default().into());
        app.set_has_orb(self.orb_folder().is_some());
        let roles = self.roles.borrow();
        app.set_io_menu(target.is_some());
        app.set_has_apps(roles.has_apps(Role::Output));
        app.set_has_input_apps(roles.has_apps(Role::Input));
        let here = self.here_target();
        app.set_info_io(here.is_some());
        let name = here.as_deref().and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned());
        app.set_info_here(name.unwrap_or_default().into());
        let (inputs, outputs) =
            here.map(|dir| (roles.said(&dir, Role::Input), roles.said(&dir, Role::Output))).unwrap_or_default();
        app.set_info_inputs(inputs.into());
        app.set_info_outputs(outputs.into());
        let elsewhere = roles.elsewhere();
        let pane = &self.panes[self.active];
        // The missing folder's card lasts while the pane stays where it was
        // and the folder is still missing and wired.
        let missing =
            self.missing.take().filter(|(dir, at)| *at == pane.dir && elsewhere.contains(dir) && !dir.is_dir());
        let rows: Vec<Place> = elsewhere
            .iter()
            .map(|dir| Place {
                name: dir
                    .file_name()
                    .map_or_else(|| dir.display().to_string(), |name| name.to_string_lossy().into_owned())
                    .into(),
                current: missing.as_ref().map_or(pane.in_folder() && pane.dir == *dir, |(gone, _)| gone == dir),
                accepts: false,
                trash: false,
                gone: !dir.is_dir(),
                inputs: roles.said(dir, Role::Input).into(),
                outputs: roles.said(dir, Role::Output).into(),
            })
            .collect();
        app.set_info_missing(missing.is_some());
        if let Some((dir, _)) = &missing {
            app.set_info_io(false);
            app.set_info_here(file_name(dir).into());
            app.set_info_inputs(roles.said(dir, Role::Input).into());
            app.set_info_outputs(roles.said(dir, Role::Output).into());
        }
        drop(roles);
        self.missing = missing;
        self.elsewhere = elsewhere;
        if !self.elsewhere_rows.iter().eq(rows.iter().cloned()) {
            self.elsewhere_rows.set_vec(rows);
        }
        app.set_elsewhere(ModelRc::from(Rc::clone(&self.elsewhere_rows)));
    }
}

/// "1 picture", "12 pictures".
fn count_pictures(n: usize) -> String {
    if n == 1 { "1 picture".to_owned() } else { format!("{n} pictures") }
}

/// A path's file name, as the status line says it.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}
