//! [`Ctx`] and [`wire`]: the window's callbacks, each an action on the panes.

use crate::*;

/// The window and its panes, for the callbacks to share.
#[derive(Clone)]
pub(crate) struct Ctx {
    pub(crate) app: slint::Weak<App>,
    pub(crate) panes: Rc<RefCell<Panes>>,
    /// What's on screen in each pane, when the window said so while the
    /// panes were busy: taken up by the next action.
    pub(crate) on_screen: Rc<Cell<OnScreen>>,
    /// Each pane's picture box, likewise.
    pub(crate) fitted: Rc<Cell<Fitted>>,
}

impl Ctx {
    pub(crate) fn new(app: &App, panes: Panes) -> Self {
        Ctx { app: app.as_weak(), panes: Rc::new(RefCell::new(panes)), on_screen: Rc::default(), fitted: Rc::default() }
    }

    /// Runs one action on the panes. The last notes and errors go as it
    /// starts: the next action is what supersedes a message.
    pub(crate) fn with(&self, action: impl FnOnce(&mut Panes)) {
        let Some(app) = self.app.upgrade() else { return };
        let mut panes = self.panes.borrow_mut();
        for pane in &mut panes.panes {
            pane.note.clear();
            pane.error.clear();
        }
        // Set key… waits for the next press: any other action calls it off.
        panes.keying = None;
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
    pub(crate) fn shown_on_screen(&self, pane: usize, first: usize, end: usize) {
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
    pub(crate) fn picture_fitted(&self, pane: usize, width: f32, height: f32) {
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
    pub(crate) fn act(&self, action: impl FnOnce(&mut Browser)) {
        self.with(|panes| action(panes.active_mut()));
    }

    /// Pane `pane` was pressed: it becomes the active one. Not an action,
    /// so messages stay; a name being typed in the prompt is kept with the
    /// pane it's for.
    pub(crate) fn focus(&self, pane: usize) {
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
    pub(crate) fn paste(&self) {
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
    /// carrying `data`, with Ctrl (`copy`) or not. True when it's copied
    /// (Ctrl, or onto another drive), so the window tells the source a
    /// copy and no source takes the drop as leave to delete.
    pub(crate) fn dropped(&self, pane: usize, kind: &str, index: usize, data: &DataTransfer, copy: bool) -> bool {
        let paths: Vec<PathBuf> =
            data.file_paths().map(|paths| paths.map(Path::to_owned).collect()).unwrap_or_default();
        let how = if copy { Paste::Copy } else { Paste::Move };
        let mut job = None;
        self.with(|panes| {
            job = panes.drop_onto(pane, kind, index, paths, how).map(|transfer| (panes.active, transfer))
        });
        let Some((source, transfer)) = job else { return false };
        let (dest, how) = (transfer.dest.clone(), transfer.how);
        self.off_thread(source, move || transfer.run(), move |b, result| b.transferred(result, how, &dest));
        how == Paste::Copy
    }

    /// Drive `index` in DRIVES clicked: opened, or mounted first (udisks
    /// can take a second, so off the UI thread) and then opened.
    pub(crate) fn go_drive(&self, index: usize) {
        let mut job = None;
        self.with(|panes| job = panes.go_drive(index));
        let Some(drive) = job else { return };
        self.drive_job(move || drives::mount(&drive), Panes::mounted);
    }

    /// Eject beside drive `index`: unmounted and powered off off the UI
    /// thread, then said.
    pub(crate) fn eject_drive(&self, index: usize) {
        let mut job = None;
        self.with(|panes| job = panes.eject_target(index));
        let Some((drive, all)) = job else { return };
        self.drive_job(
            move || {
                let result = drives::eject(&drive, &all);
                (drive, result)
            },
            |panes, (drive, result)| panes.ejected(&drive, result),
        );
    }

    /// "Make writable" in drive `index`'s menu: its top folder given to the
    /// person off the UI thread when it looks freshly made, else why not.
    pub(crate) fn make_writable(&self, index: usize) {
        let mut job = None;
        self.with(|panes| job = panes.writable_target(index));
        let Some(drive) = job else { return };
        self.drive_job(
            move || {
                let result = drives::make_writable(&drive);
                (drive, result)
            },
            |panes, (drive, result)| panes.made_writable(&drive, result),
        );
    }

    /// Choose another…, on a missing folder's card ([543]): Files is asked
    /// for a folder, in a window of its own as any app asks, starting from
    /// the nearest folder still there, and every app that used the missing
    /// one uses it instead.
    pub(crate) fn choose_missing(&self) {
        let Some(from) = self.panes.borrow().missing_folder().map(Path::to_owned) else { return };
        let start = from.ancestors().find(|dir| dir.is_dir()).map(Path::to_owned).unwrap_or_default();
        let ctx = self.clone();
        let asked = slint::spawn_local(async move {
            if let Some(to) = zyme_app::pick_folder_in("Choose another folder", &start).await {
                ctx.with(|panes| panes.replace_missing(&from, &to));
            }
        });
        if let Err(err) = asked {
            self.act(|b| b.error = err.to_string());
        }
    }

    /// `work` on a thread of its own, then `done` with what it gave, as an
    /// action. A drive that never answers leaves the note as it was.
    fn drive_job<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Panes, T) + 'static,
    ) {
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = send.send(work());
        });
        let ctx = self.clone();
        let waiting = slint::spawn_local(async move {
            if let Ok(result) = receive.await {
                ctx.with(|panes| done(panes, result));
            }
        });
        if let Err(err) = waiting {
            self.act(|b| b.error = err.to_string());
        }
    }

    /// Copying can take a while, so it runs on its own thread and reports
    /// back to this one, as an action, to the pane it started in.
    pub(crate) fn off_thread(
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

pub(crate) fn wire(app: &App, ctx: &Ctx) {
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
    app.on_prompt_accepted(move |text| c.with(|panes| panes.prompt_accepted(&text)));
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
    app.on_start_keying(move |tag| c.with(|panes| panes.start_keying(&tag)));
    let c = ctx.clone();
    app.on_set_tag_key(move |tag, key| c.with(|panes| panes.set_tag_key(&tag, &key)));
    let c = ctx.clone();
    app.on_clear_tag_key(move |tag| c.with(|panes| panes.clear_tag_key(&tag)));
    let c = ctx.clone();
    app.on_cancel_keying(move || c.with(|_| {}));
    let c = ctx.clone();
    app.on_new_tag(move || c.with(Panes::start_new_tag));
    let c = ctx.clone();
    app.on_rename_tag(move |tag| c.with(|panes| panes.start_rename_tag(&tag)));
    let c = ctx.clone();
    app.on_delete_tag(move |tag| c.with(|panes| panes.ask_delete_tag(&tag)));
    let c = ctx.clone();
    app.on_tag_key(move |key, pane, index| {
        let hovered = usize::try_from(pane).ok().zip(usize::try_from(index).ok());
        c.with(|panes| panes.tag_key(&key, hovered));
    });
    let c = ctx.clone();
    app.on_show_in_folder(move || c.with(Panes::show_in_folder));
    let c = ctx.clone();
    app.on_pull(move |typed| {
        c.with(|panes| panes.start_pull(&typed));
        // The field shows the number it pulled, brought into range; and a
        // mark for a first pull (`--show-pull`) has done its work.
        if let Some(app) = c.app.upgrade() {
            app.set_info_pull_marked(false);
            app.set_info_pull_count(c.panes.borrow().pull.count.to_string().into());
        }
    });
    let c = ctx.clone();
    app.on_cancel_pull(move || c.with(|panes| panes.pull.cancel()));
    // The app list for "Use as … for ▸", asked for as it opens. Not an
    // action: it changes nothing.
    let c = ctx.clone();
    app.on_app_menu(move |name, here| {
        if let Some(app) = c.app.upgrade() {
            let items = c.panes.borrow().app_items(roles::role(&name), here);
            app.set_app_items(ModelRc::from(Rc::new(VecModel::from(items))));
        }
    });
    let c = ctx.clone();
    app.on_use_as(move |name, slug, here| c.with(|panes| panes.use_as(roles::role(&name), &slug, here)));
    let c = ctx.clone();
    app.on_show_docs(move |entry| c.with(|panes| panes.show_docs(&entry)));
    let c = ctx.clone();
    app.on_open_in_orb(move || c.with(Panes::open_in_orb));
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
    app.on_unlink_missing(move || c.with(Panes::unlink_missing));
    let c = ctx.clone();
    app.on_choose_missing(move || c.choose_missing());
    let c = ctx.clone();
    app.on_go_drive(move |index| {
        if let Ok(index) = usize::try_from(index) {
            c.go_drive(index);
        }
    });
    let c = ctx.clone();
    app.on_eject_drive(move |index| {
        if let Ok(index) = usize::try_from(index) {
            c.eject_drive(index);
        }
    });
    let c = ctx.clone();
    app.on_make_writable(move |index| {
        if let Ok(index) = usize::try_from(index) {
            c.make_writable(index);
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
        let (Ok(pane), Ok(index)) = (usize::try_from(pane), usize::try_from(index)) else { return false };
        c.dropped(pane, &kind, index, &data, copy)
    });
}
