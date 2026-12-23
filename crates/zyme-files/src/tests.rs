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
    browser.transferred(result, transfer.how, &transfer.dest);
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
    assert!(browser.drop_onto(vec![scratch.0.join("e.png")], Landing::Trash, Paste::Copy).is_none(), "done at once");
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
            false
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
    browser.places =
        vec![("Desktop".to_owned(), Location::Folder(scratch.0.join("desk"))), ("Trash".to_owned(), Location::Trash)];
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

    // Onto a drive in DRIVES ([371]): its row is a target, as a place is.
    let stick = Drive {
        device: PathBuf::from("/dev/sdb1"),
        disk: PathBuf::from("/dev/sdb"),
        name: "STICK".to_owned(),
        fs: "vfat".to_owned(),
        mount: Some(scratch.0.join("desk")),
        removable: true,
        read_only: false,
    };
    ui.ctx.with(|panes| _ = panes.drives.update(vec![stick]));
    ui.press("a.png");
    ui.drag_onto("a.png", "STICK", false);
    assert_eq!(ui.take(), [(0, "drive".to_owned(), 0, vec![work.join("a.png")], false)]);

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
    for section in ["places", "elsewhere", "tags", "drives", "nothing"] {
        panes.toggle_section(section);
    }
    panes.remember();
    let saved = Settings::load(&path).expect("saved");
    assert!(saved.places_folded && saved.elsewhere_folded && saved.tags_folded && saved.drives_folded);
    let (send, _receive) = futures_channel::mpsc::unbounded();
    let mut next = Panes::new(browser_at(&scratch.0.join("here"), Vec::new()), send);
    next.recall(Some(&saved));
    assert_eq!(next.folded, Folded { places: true, elsewhere: true, tags: true, drives: true });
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
        ui.send(WindowEvent::PointerScrolled { position: LogicalPosition::new(x, y), delta_x: 0.0, delta_y: -2000.0 });
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
    }
    let first = ui.app.get_first().first;
    assert!(first > 1000, "the rows moved down with it ({first})");
    assert!(ElementHandle::find_by_accessible_label(&ui.app, "0000.png").next().is_none(), "nor any left at the top");
    let pane = ui.ctx.panes.borrow();
    assert!(pane.active().rows.row_count() < 600, "only a few screens' worth ({})", pane.active().rows.row_count());
}

/// SIZE picks the column count as it always has, and the cells stretch to
/// share the pane: at every size and width a line of the grid ends at the
/// pane's right edge, less its margin, not short of it ([524]). The pickers
/// draw the same pane, so this holds for them too.
#[test]
fn a_line_of_the_grid_fills_the_pane_at_every_size() {
    i_slint_backend_testing::init_no_event_loop();
    scratch_cache();
    let files: Vec<String> = (0..60).map(|n| format!("{n:02}.png")).collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let scratch = Scratch::new("fill-width", &files, &[]);
    let mut browser = browser_at(&scratch.0, Vec::new());
    browser.set_layout(true);
    let ui = Window::new(browser);
    for size in [64.0, 120.0, 300.0, 512.0] {
        ui.app.set_size(size);
        ui.app.invoke_size_changed(size);
        for width in [760.0, 980.0, 1333.0, 1800.0] {
            ui.app.window().set_size(LogicalSize::new(width, 900.0));
            ui.ctx.with(|_| ());
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
            let grid = ElementHandle::find_by_element_id(&ui.app, "Pane::grid").next().expect("the grid");
            let (at, wide) = (grid.absolute_position(), grid.size().width);
            let cells: Vec<_> =
                files.iter().filter_map(|name| ElementHandle::find_by_accessible_label(&ui.app, name).next()).collect();
            let top = cells.iter().map(|cell| cell.absolute_position().y).fold(f32::INFINITY, f32::min);
            let line: Vec<_> = cells.iter().filter(|cell| cell.absolute_position().y == top).collect();
            // The column count the slider's own cell width gave before.
            let columns = ((wide - 16.0) / (size + 12.0)).floor().max(1.0) as usize;
            assert_eq!(line.len(), columns, "columns at size {size}, {width} wide");
            let edge = line.iter().map(|cell| cell.absolute_position().x + cell.size().width).fold(0.0, f32::max);
            let right = at.x + wide - 12.0;
            assert!(
                (edge - right).abs() < 0.5,
                "size {size}, {width} wide: the line ends at {edge}, the pane at {right}"
            );
            assert!(line.iter().all(|cell| cell.size().width >= size + 7.5), "no cell under the slider's size");
        }
    }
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
fn the_folder_picker_shows_files_but_chooses_only_folders() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new("pick-folder", &["a.png", "notes.txt"], &["sub"]);
    let (send, _receive) = futures_channel::mpsc::unbounded();
    let mut picker = Browser::new(Some(Pick::Folder), Thumbnailer::new(send.clone()));
    assert!(picker.open_dir(&scratch.0, false));
    // Its files are listed, so a folder of pictures doesn't look empty.
    assert_eq!(names(&picker), ["sub", "a.png", "notes.txt"]);

    // A file can't be chosen: activating it does nothing, and choose with
    // it selected answers with the open folder.
    let file = index_named(&picker, "a.png");
    picker.activate(file);
    assert!(picker.picked.is_none());
    assert_eq!(picker.dir, scratch.0);
    picker.press(file, false, false);
    picker.pick();
    assert_eq!(picker.picked.take(), Some(scratch.0.clone()));

    // A folder selected is the answer.
    picker.press(index_named(&picker, "sub"), false, false);
    picker.pick();
    assert_eq!(picker.picked.take(), Some(scratch.0.join("sub")));

    // The file picker still lists only folders and what it can choose.
    let mut files = Browser::new(Some(Pick::File(vec!["png".to_owned()])), Thumbnailer::new(send));
    assert!(files.open_dir(&scratch.0, false));
    assert_eq!(names(&files), ["sub", "a.png"]);
    let _ = fs::remove_dir_all(&scratch.0);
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
    let (zyme, pics, elsewhere) = (scratch.0.join("Zyme"), scratch.0.join("Zyme/pics"), scratch.0.join("elsewhere"));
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
        let at =
            |list: &[Duration], q: f64| list.get(((list.len() as f64 - 1.0) * q) as usize).copied().unwrap_or_default();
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
fn ctrl_h_shows_and_hides_dotfiles_and_no_button_does() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new("hidden-keys", &["shown/a.png", "shown/.dot"], &["shown/.config"]);
    let ui = Window::new(browser_at(&scratch.0.join("shown"), Vec::new()));
    let listed = || names(&ui.ctx.panes.borrow().panes[0]).iter().map(|&name| name.to_owned()).collect::<Vec<_>>();
    assert!(ElementHandle::find_by_accessible_label(&ui.app, "hidden").next().is_none(), "no hidden-files button");
    // Off by default; Ctrl+H shows them, and again hides them.
    assert_eq!(listed(), ["a.png"]);
    ui.key_with_ctrl("h");
    assert_eq!(listed(), [".config", ".dot", "a.png"]);
    ui.key_with_ctrl("h");
    assert_eq!(listed(), ["a.png"]);
}

#[test]
fn f3_splits_the_window_tab_switches_and_drags_cross_between_panes() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new("split-ui", &["left/a.png", "left/b.png", "right/c.png"], &["left/inner", "right/deep"]);
    let (left, right) = (scratch.0.join("left"), scratch.0.join("right"));
    let ui = Window::new(browser_at(&left, Vec::new()));
    let pane = |index: usize| ui.ctx.panes.borrow().panes.get(index).map(|pane| (pane.dir.clone(), pane.back.clone()));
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
        panes.finished(source, result, |b, result| b.transferred(result, transfer.how, &transfer.dest));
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

/// The pickers' SIZE slider ([417]): offered in their grid view, starting at
/// the size set while browsing, and written nowhere.
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn a_picker_scales_its_grid_from_files_size_and_writes_nothing() {
    i_slint_backend_testing::init_no_event_loop();
    // A files.json of its own in the scratch config, so the split test's
    // writes and the real settings are both left alone.
    let path = scratch_config().join("picker").join("files.json");
    let stored = Settings { size: 300, ..Settings::default() };
    stored.save(&path).expect("files.json");
    let before = fs::read(&path).expect("files.json");
    let scratch = Scratch::new("picker-size", &["a.png", "b.png"], &[]);

    for pick in [Pick::File(Vec::new()), Pick::Folder, Pick::Save(Some("png".to_owned()))] {
        let (send, _receive) = futures_channel::mpsc::unbounded();
        let mut panes = Panes::new(Browser::new(Some(pick), Thumbnailer::new(send.clone())), send);
        assert!(panes.settle(Some(path.clone()), true).is_none(), "nothing remembered to write back");
        assert!(panes.settings.is_none(), "no path to write to");
        panes.open(None, false, Some(scratch.0.clone()), true);
        assert_eq!(panes.active().size, 300, "opens at the size set while browsing");

        let app = App::new().expect("window");
        app.window().set_size(LogicalSize::new(980.0, 640.0));
        app.set_picking(true);
        let ctx = Ctx::new(&app, panes);
        ctx.panes.borrow_mut().present(&app);
        wire(&app, &ctx);
        let sliders = || ElementHandle::find_by_element_type_name(&app, "ZSlider").count();
        app.invoke_view_changed(false);
        assert_eq!(sliders(), 0, "the list has no slider");
        app.invoke_view_changed(true);
        assert_eq!(sliders(), 1, "the grid view offers it");
        assert_eq!(app.get_size(), 300.0);

        // Moved: this picker's grid scales, and on the way out nothing is
        // written.
        app.set_size(500.0);
        app.invoke_size_changed(500.0);
        assert_eq!(ctx.panes.borrow().active().size, 500);
        ctx.panes.borrow_mut().remember();
        assert_eq!(fs::read(&path).expect("files.json"), before, "files.json byte-for-byte as it was");
    }

    // With no files.json, the built-in default; browsing still reads it.
    let (send, _receive) = futures_channel::mpsc::unbounded();
    let mut fresh = Panes::new(Browser::new(Some(Pick::Folder), Thumbnailer::new(send.clone())), send);
    fresh.settle(Some(scratch.0.join("none.json")), true);
    assert_eq!(fresh.active().size, Settings::default().size);
    let (send, _receive) = futures_channel::mpsc::unbounded();
    let mut browsing = Panes::new(Browser::new(None, Thumbnailer::new(send.clone())), send);
    assert_eq!(browsing.settle(Some(path.clone()), false).map(|settings| settings.size), Some(300));
    assert_eq!(browsing.settings.as_ref(), Some(&path));
    assert_eq!(browsing.active().size, 300);
    let _ = fs::remove_dir_all(path.parent().expect("folder"));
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
    let tags_of = |name: &str| zyme_filing::tags::FolderTags::load(&pics).expect("tags").of(name).to_vec();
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
    assert!(!pics.join(zyme_filing::tags::FILE).exists(), "an untagged folder is left as it was");
    ui.app.invoke_add_tag("   ".into());
    assert!(!ui.app.get_error().is_empty());

    // A Promise piece: made from a.png, found beside it.
    ui.click("piece.zyme");
    assert_eq!(steps(&ui), [("MADE FROM".to_owned(), "a.png".to_owned(), true, String::new())]);

    // A pulled picture: where it was fetched from.
    let mut record = zyme_filing::tags::FolderTags::default();
    let fetched = zyme_filing::tags::Fetched { url: "https://box/may/b.png".to_owned(), name: "may-b.png".to_owned() };
    record.fetched.insert("b.png".to_owned(), fetched);
    record.save(&pics).expect("record");
    ui.click("b.png");
    assert_eq!(
        steps(&ui),
        [("FETCHED FROM".to_owned(), "may-b.png".to_owned(), false, "https://box/may/b.png".to_owned())]
    );
    // Tagging it keeps where it came from.
    ui.app.invoke_add_tag("pulled".into());
    let record = zyme_filing::tags::FolderTags::load(&pics).expect("record");
    assert_eq!((record.of("b.png"), record.fetched.contains_key("b.png")), (&["pulled".to_owned()][..], true));

    // A part Matte cut from the piece: its folder's record leads back
    // through the piece to a.png, and where it was fetched from stays.
    let made = zyme_filing::tags::Derived { from: "piece.zyme".to_owned(), how: "zyme-matte u2netp".to_owned() };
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
    let record = zyme_filing::tags::FolderTags::load(&pics).expect("record");
    assert_eq!(record.of("b.png"), ["pulled"], "recording kept the tags");

    // A tag file changed by another program (the library) shows at the next look.
    let mut record = zyme_filing::tags::FolderTags::load(&pics).expect("record");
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
    assert!(!share.join(zyme_filing::tags::FILE).exists(), "nothing written outside your own folders");

    // A hidden folder under home isn't one of your own either; home is.
    ui.ctx.act(|b| b.go(home.join(".cache")));
    ui.click("b.png");
    assert!(!ui.app.get_info_media());
    ui.ctx.act(|b| b.go(home.clone()));
    ui.click("c.png");
    assert!(ui.app.get_info_media());
    // Home is outside ~/Zyme: its tags are shown, but none can be added or
    // taken off, since the sidebar would never list them.
    assert!(!ui.app.get_info_tagging(), "no tag field outside ~/Zyme");
    let mut kept = zyme_filing::tags::FolderTags::default();
    kept.add("c.png", "old");
    kept.save(&home).expect("kept");
    ui.click("c.png");
    assert_eq!(ui.app.get_info_tags().iter().map(|tag| tag.name.to_string()).collect::<Vec<_>>(), ["old"]);
    ui.app.invoke_add_tag("new".into());
    ui.app.invoke_remove_tag("old".into());
    assert_eq!(zyme_filing::tags::FolderTags::load(&home).expect("tags").of("c.png"), ["old"], "left as it was");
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
    let crumbs =
        |ui: &Window| -> Vec<String> { ui.app.get_first_crumbs().iter().map(|crumb| crumb.name.to_string()).collect() };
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
    assert_eq!(zyme_filing::tags::FolderTags::load(&two).expect("tags").of("c.png"), ["Paper"]);
    assert_eq!(sidebar(&ui), [("Paper".to_owned(), "2".to_owned(), false)]);
    // A hidden folder's tags aren't gathered.
    let mut hidden = zyme_filing::tags::FolderTags::default();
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
    let mut more = zyme_filing::tags::FolderTags::load(&one).expect("tags");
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
    let mut tags = zyme_filing::tags::FolderTags::default();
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
/// of `files`, as Settings names it in a `settings.json` in `home`, and
/// where its pull reports.
fn pulling_window(
    dir: &Path,
    home: &Path,
    files: &[&str],
) -> (Window, futures_channel::mpsc::UnboundedReceiver<crate::pull::Event>) {
    let ui = window_with_home(dir, home);
    let (send, events) = futures_channel::mpsc::unbounded();
    let store = zyme_settings::Store::at(home.join("settings.json"));
    point_pull_at(&store, &crate::pull::test_server::serve(files));
    ui.ctx.with(|panes| {
        panes.pull.settings = Some(store);
        panes.pull.send = Some(send);
    });
    (ui, events)
}

/// Saves `server` as Settings ▸ Network's Pull server does.
fn point_pull_at(store: &zyme_settings::Store, server: &str) {
    store.change(|settings| zyme_settings::pull::set_server(settings, server)).expect("settings.json");
}

/// The server the window's next pull reads.
fn pull_server(ui: &Window) -> String {
    zyme_settings::pull::server_in(ui.ctx.panes.borrow().pull.settings.as_ref())
}

/// Runs the pull's reports through the panes as the UI thread does,
/// until `done` says so.
fn run_pull(
    ui: &Window,
    events: &mut futures_channel::mpsc::UnboundedReceiver<crate::pull::Event>,
    done: impl Fn(&Panes) -> bool,
) {
    let started = std::time::Instant::now();
    while !done(&ui.ctx.panes.borrow()) {
        assert!(started.elapsed() < std::time::Duration::from_secs(60), "the pull didn't finish");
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

/// `--show-pull` ([341]): the inspector shown in `~/Zyme` even after it was
/// hidden, Pull marked with a line saying where to start, and the mark gone
/// once a pull starts.
#[test]
fn show_pull_marks_pull_until_the_first_pull() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new("show-pull", &[], &["Zyme"]);
    let zyme = scratch.0.join("Zyme");
    let (ui, mut events) = pulling_window(&zyme, &scratch.0, &["p00.jpg"]);
    ui.ctx.with(|panes| panes.toggle_inspector());
    assert!(!inspector_shown(&ui), "hidden by hand");

    // As run does for `--show-pull`.
    ui.ctx.with(|panes| panes.inspector.show());
    ui.app.set_info_pull_marked(true);
    assert!(inspector_shown(&ui));
    assert!(ui.app.get_info_pull());
    let start = "Start here: press pull, and pictures from the server land in this folder.";
    assert!(ElementHandle::find_by_accessible_label(&ui.app, start).next().is_some());

    ui.app.invoke_pull("1".into());
    assert!(!ui.app.get_info_pull_marked());
    run_pull(&ui, &mut events, |panes| !panes.pull.running());
    assert!(ElementHandle::find_by_accessible_label(&ui.app, start).next().is_none());
    assert!(zyme.join("p00.jpg").is_file(), "the picture landed in ~/Zyme");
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
    let record = zyme_filing::tags::FolderTags::load(&pics).expect("record");
    assert_eq!(record.fetched.len(), 20);
    let server_url = pull_server(&ui);
    assert_eq!(record.fetched[&landed[0]].url, format!("{server_url}{}", landed[0]));

    // A second pull of 20: only the four that aren't here.
    ui.app.invoke_pull("20".into());
    run_pull(&ui, &mut events, |panes| !panes.pull.running());
    assert_eq!(ui.app.get_info_pull_status(), "Pulled 4 of 20: only 4 were new");
    assert_eq!(top_level_files(&pics).iter().filter(|name| name.ends_with(".jpg")).count(), 24);

    // No upper limit (#428): past what the server has, taken as asked;
    // below one, brought up to it.
    ui.app.invoke_pull("900".into());
    assert_eq!(ui.app.get_info_pull_count(), "900");
    run_pull(&ui, &mut events, |panes| !panes.pull.running());
    assert_eq!(ui.app.get_info_pull_status(), "Nothing new on the server");
    ui.app.invoke_pull("0".into());
    assert_eq!(ui.app.get_info_pull_count(), "1");
    run_pull(&ui, &mut events, |panes| !panes.pull.running());
    assert_eq!(ui.app.get_info_pull_status(), "Nothing new on the server");

    // Another server saved in Settings: the next pull, in the same window,
    // fetches from it.
    let store = ui.ctx.panes.borrow().pull.settings.clone().expect("store");
    let other = crate::pull::test_server::serve(&["elsewhere.png"]);
    point_pull_at(&store, &other);
    ui.app.invoke_pull("5".into());
    run_pull(&ui, &mut events, |panes| !panes.pull.running());
    assert_eq!(ui.app.get_info_pull_status(), "Pulled 1 of 5: only 1 was new");
    let record = zyme_filing::tags::FolderTags::load(&pics).expect("record");
    assert_eq!(record.fetched["elsewhere.png"].url, format!("{other}elsewhere.png"));

    // Not a number: said, nothing started.
    ui.app.invoke_pull("lots".into());
    assert!(!ui.app.get_info_pulling());
    assert!(ui.app.get_error().contains("number"));

    // With something selected it isn't offered.
    ui.click(&landed[0]);
    assert!(!ui.app.get_info_pull());
}

/// More than the 500 Pull once stopped at (#428): all 1200 arrive, each
/// recorded.
#[test]
fn a_pull_of_more_than_500_fetches_them_all() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new("pull-many", &[], &["Zyme/pics"]);
    let pics = scratch.0.join("Zyme/pics");
    let server: Vec<String> = (0..1200).map(|i| format!("m{i:04}.png")).collect();
    let server: Vec<&str> = server.iter().map(String::as_str).collect();
    let (ui, mut events) = pulling_window(&pics, &scratch.0, &server);

    ui.app.invoke_pull("1200".into());
    assert_eq!(ui.app.get_info_pull_count(), "1200");
    run_pull(&ui, &mut events, |panes| !panes.pull.running());
    assert_eq!(ui.app.get_info_pull_status(), "Pulled 1200");
    assert_eq!(top_level_files(&pics).iter().filter(|name| name.ends_with(".png")).count(), 1200);
    assert_eq!(zyme_filing::tags::FolderTags::load(&pics).expect("record").fetched.len(), 1200);

    // Asking for more than is new pulls what there is, said as before.
    ui.app.invoke_pull("99999999999999999999999".into());
    run_pull(&ui, &mut events, |panes| !panes.pull.running());
    assert_eq!(ui.app.get_info_pull_status(), "Nothing new on the server");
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
    assert_eq!(zyme_filing::tags::FolderTags::load(&more).expect("record").fetched.len(), kept.len());
}

#[test]
fn pull_goes_into_any_writable_folder_asking_first_in_hidden_ones_and_never_in_the_pickers() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new("pull-where", &[], &["home/Zyme/pics", "home/.hidden/deep", "elsewhere", "locked"]);
    let home = scratch.0.join("home");
    let pics = home.join("Zyme/pics");
    picture(&pics.join("a.png"), 4, 3);
    let mut tags = zyme_filing::tags::FolderTags::default();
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
    assert_eq!(ui.app.get_asking(), "deep is a hidden folder, where settings are kept. Pull pictures into it anyway?");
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
    assert!(config.join("brushes", false).1.is_none());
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

    // ~/Zyme as a grid: pics carries Promise's `in`; hovering a badge
    // says whose it is.
    ui.ctx.act(|b| b.set_layout(true));
    assert_eq!(badges_of(&ui, "pics"), ("Input for Promise".to_owned(), String::new()));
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
    // The outputs are in Home, named after the app ([241]): `out` there,
    // and listed under ELSEWHERE.
    let outputs = [
        ("Brushes".to_owned(), String::new(), "Output for Brushes".to_owned()),
        ("Promise".to_owned(), String::new(), "Output for Promise".to_owned()),
    ];
    assert_eq!(elsewhere(&ui), outputs);
    ui.ctx.act(|b| _ = b.open_dir(&home, true));
    assert_eq!(badges_of(&ui, "Promise"), (String::new(), "Output for Promise".to_owned()));
    assert_eq!(badges_of(&ui, "Brushes"), (String::new(), "Output for Brushes".to_owned()));
    let [_, promise_out] = outputs;

    // With nothing selected, the inspector says the open folder's roles.
    ui.ctx.act(|b| _ = b.open_dir(&pics, true));
    assert!(ui.app.get_info_io());
    assert_eq!(ui.app.get_info_inputs(), "Input for Promise");
    assert_eq!(ui.app.get_info_outputs(), "");
    assert!(ui.app.get_io_menu(), "empty space's menu is the open folder's");
    ui.app.invoke_app_menu("input".into(), false);
    let items: Vec<_> =
        ui.app.get_app_items().iter().map(|item| (item.label.to_string(), item.shortcut.to_string())).collect();
    assert_eq!(
        items,
        [("Brushes".to_owned(), String::new()), ("Promise".to_owned(), "✓".to_owned())],
        "only apps that take an input, the current one checked"
    );
    ui.app.invoke_app_menu("output".into(), false);
    let ids: Vec<_> = ui.app.get_app_items().iter().map(|item| item.id.to_string()).collect();
    assert_eq!(ids, ["brushes", "promise"]);
    assert!(ui.app.get_has_apps() && ui.app.get_has_input_apps());

    // A folder on the Desktop: "Use as input for ▸ Promise" moves the
    // badge, writes only Promise's input, and lists it under the places.
    ui.ctx.act(|b| _ = b.open_dir(&desktop, true));
    ui.ctx.act(|b| b.select_only(desktop.join("note.txt")));
    assert!(!ui.app.get_io_menu(), "a file isn't a folder");
    ui.ctx.act(Browser::select_all);
    assert!(!ui.app.get_io_menu(), "nor are several things");
    assert!(ui.app.get_info_io(), "the inspector's card stays the open folder's");
    assert_eq!(ui.app.get_info_here(), "Desktop");
    ui.ctx.act(|b| b.select_only(refs.clone()));
    assert!(ui.app.get_io_menu());
    ui.app.invoke_app_menu("input".into(), false);
    assert!(ui.app.get_app_items().iter().all(|item| item.shortcut.is_empty()));
    ui.app.invoke_use_as("input".into(), "promise".into(), false);
    assert_eq!(ui.app.get_error(), "");
    let entries = config.read().expect("read");
    assert_eq!(entries["promise"].input.as_deref(), Some(refs.as_path()));
    assert_eq!(entries["promise"].output, Some(home.join("Promise")), "only the input changed");
    assert_eq!(badges_of(&ui, "refs"), ("Input for Promise".to_owned(), String::new()));
    assert_eq!(elsewhere(&ui)[1], ("refs".to_owned(), "Input for Promise".to_owned(), String::new()));
    // Its output too: one row, both badges.
    ui.app.invoke_use_as("output".into(), "brushes".into(), false);
    assert_eq!(
        elsewhere(&ui),
        [("refs".to_owned(), "Input for Promise".to_owned(), "Output for Brushes".to_owned()), promise_out.clone()]
    );
    // An app that never joined has nothing to give an input to.
    ui.app.invoke_use_as("input".into(), "viz".into(), false);
    assert!(!ui.app.get_error().is_empty());

    // The section opens its folder, marked while it's open.
    ui.ctx.act(|b| _ = b.open_dir(&zyme, true));
    assert!(!ui.app.get_elsewhere().iter().any(|place| place.current));
    ui.app.invoke_go_elsewhere(0);
    assert_eq!(ui.ctx.panes.borrow().active().dir, refs);
    assert!(ui.app.get_elsewhere().row_data(0).is_some_and(|place| place.current));
    assert_eq!(ui.app.get_info_inputs(), "Input for Promise");

    // Changed elsewhere (Promise's settings, Nodes): the next tick
    // follows it, badges, section and all.
    let mut promise = config.join("promise", true).0;
    promise.set_input(pics.clone()).expect("set");
    // Made, so it's in ~/Zyme rather than missing ([543]).
    fs::create_dir_all(zyme.join("Brushes")).expect("made");
    config
        .change(|entries| entries.get_mut("brushes").expect("joined").output = Some(zyme.join("Brushes")))
        .expect("change");
    assert!(ui.ctx.panes.borrow_mut().follow_disk());
    ui.ctx.with(|_| {});
    assert_eq!(elsewhere(&ui), [promise_out]);
    assert_eq!(ui.app.get_info_inputs(), "");
    ui.ctx.act(|b| _ = b.open_dir(&zyme, true));
    assert_eq!(badges_of(&ui, "pics"), ("Input for Promise".to_owned(), String::new()));
    assert!(!ui.ctx.panes.borrow_mut().follow_disk(), "nothing more changed");
}

/// [540]: the open folder's card stays at the inspector's top while things
/// are selected, and its "use as … ▸" acts on the open folder, never the
/// selection; a selected folder's own menu still acts on that folder.
#[test]
fn the_open_folders_card_stays_while_files_are_selected() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new("io-card", &["home/Zyme/pics/a.png"], &["home/Zyme/pics/sub"]);
    let home = scratch.0.join("home");
    let zyme = home.join("Zyme");
    let pics = zyme.join("pics");
    picture(&pics.join("a.png"), 4, 3);
    let (ui, config) = io_window(&zyme, &home, &scratch.0);
    config.join("promise", true).0.set_input(pics.clone()).expect("set");
    assert!(ui.ctx.panes.borrow_mut().follow_disk());
    ui.ctx.act(|b| _ = b.open_dir(&pics, true));
    assert!(ui.app.get_info_shown());

    // A picture selected: the card is still the folder's, and working.
    ui.ctx.act(|b| b.select_only(pics.join("a.png")));
    assert_eq!(ui.app.get_info_selected(), 1);
    assert!(ui.app.get_info_io());
    assert_eq!(ui.app.get_info_here(), "pics");
    assert_eq!(ui.app.get_info_inputs(), "Input for Promise");
    assert!(!ui.app.get_io_menu(), "the picture's own menu has no Use as");
    assert!(
        ElementHandle::find_by_accessible_label(&ui.app, "use as output ▸").any(|e| e.size().width > 0.0),
        "the card's button is on screen"
    );
    ui.click("use as output ▸");
    let ids: Vec<_> = ui.app.get_app_items().iter().map(|item| item.id.to_string()).collect();
    assert_eq!(ids, ["brushes", "promise"], "the apps, listed for the open folder");
    ui.app.invoke_use_as("output".into(), "brushes".into(), true);
    assert_eq!(ui.app.get_error(), "");
    assert_eq!(config.read().expect("read")["brushes"].output.as_deref(), Some(pics.as_path()));
    assert_eq!(ui.ctx.panes.borrow().active().selection.len(), 1, "the selection is kept");
    assert_eq!(ui.app.get_info_outputs(), "Output for Brushes");

    // A folder selected: its own menu acts on it, the card on the open folder.
    let sub = pics.join("sub");
    ui.ctx.act(|b| b.select_only(sub.clone()));
    assert!(ui.app.get_io_menu());
    ui.app.invoke_use_as("input".into(), "brushes".into(), false);
    assert_eq!(config.read().expect("read")["brushes"].input.as_deref(), Some(sub.as_path()));
    assert_eq!(ui.app.get_info_here(), "pics");
    assert_eq!(ui.app.get_info_inputs(), "Input for Promise");
    // Brushes' output is `pics` and its input is now inside it ([546]):
    // allowed, and said.
    let note = ui.ctx.panes.borrow().active().note.clone();
    assert!(note.starts_with("Brushes's input ") && note.contains("is inside its output"), "{note}");
    // The same folder for both says so too.
    ui.ctx.act(|b| b.select_only(sub.clone()));
    ui.app.invoke_use_as("output".into(), "brushes".into(), false);
    let note = ui.ctx.panes.borrow().active().note.clone();
    assert!(note.starts_with("Brushes's input and output are both "), "{note}");
}

/// [546]: a folder open in a pane that's removed from under it takes the
/// pane up to the nearest folder that still exists.
#[test]
fn a_vanished_open_folder_leaves_the_pane_on_its_parent() {
    let dir = std::env::temp_dir().join(format!("zyme-files-vanish-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let deep = dir.join("a").join("b");
    fs::create_dir_all(&deep).expect("folders");
    let (send, _receive) = futures_channel::mpsc::unbounded();
    let mut browser = Browser::new(None, Thumbnailer::new(send));
    assert!(browser.open_dir(&deep, true));
    fs::remove_dir_all(dir.join("a").join("b")).expect("removed");
    assert!(browser.follow_disk());
    assert_eq!(browser.dir, dir.join("a"), "up to the parent");
    assert!(browser.error.is_empty(), "no error with old entries listed");
    fs::remove_dir_all(dir.join("a")).expect("removed");
    browser.reload(None);
    assert_eq!(browser.dir, dir, "up past every folder that's gone");
    let _ = fs::remove_dir_all(&dir);
}

/// The menu items labelled `label` on screen: how many, and the first's y.
fn shown(ui: &Window, label: &str) -> (usize, f32) {
    let found: Vec<_> = ElementHandle::find_by_accessible_label(&ui.app, label)
        .filter(|e| {
            e.size().width > 0.0 && e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button)
        })
        .collect();
    (found.len(), found.first().map_or(f32::NAN, |e| e.absolute_position().y))
}

/// "Show documentation" ([266]): the menu ends with it for each of Zyme's
/// kinds of file (a piece, a board, a brush, a folder with a role, a cutout
/// library), naming its entry under `files/`; an ordinary folder names the
/// file manager's ([297]); never a plain PNG or several things.
#[test]
fn zymes_kinds_of_file_offer_their_documentation() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new(
        "docs",
        &["home/Zyme/scan.png"],
        &["home/Zyme/pics", "home/Zyme/photos", "home/Zyme/cutouts/fox", "home/Desktop"],
    );
    let home = scratch.0.join("home");
    let zyme = home.join("Zyme");
    for (name, manifest) in [
        ("collage.zyme", r#"{"zyme":1,"width":8,"height":8,"layers":[]}"#),
        ("refs.zyme", r#"{"zyme":1,"width":8,"height":8,"board":{},"layers":[]}"#),
        ("torn.zb", r#"{"zyme_brush":1,"name":"torn","width":8,"height":8}"#),
    ] {
        fs::create_dir_all(zyme.join(name)).expect("bundle");
        fs::write(zyme.join(name).join("manifest.json"), manifest).expect("manifest");
    }
    let (ui, config) = io_window(&zyme, &home, &scratch.0);
    config.join("promise", true).0.set_input(zyme.join("pics")).expect("set");
    assert!(ui.ctx.panes.borrow_mut().follow_disk());

    let entry_of = |path: PathBuf| {
        ui.ctx.act(|b| b.select_only(path));
        ui.app.get_docs_entry().to_string()
    };
    assert_eq!(entry_of(zyme.join("collage.zyme")), "files/piece");
    assert_eq!(entry_of(zyme.join("refs.zyme")), "files/board");
    assert_eq!(entry_of(zyme.join("torn.zb")), "files/brush");
    assert_eq!(entry_of(zyme.join("pics")), "files/input-output-folders");
    assert_eq!(entry_of(zyme.join("scan.png")), "", "a plain PNG");
    assert_eq!(entry_of(zyme.join("photos")), "files/file-manager", "an ordinary folder");
    ui.ctx.act(Browser::select_all);
    assert_eq!(ui.app.get_docs_entry(), "", "several things");
    // In the libraries' folder, a library; with nothing selected in an
    // input, the open folder's.
    ui.ctx.act(|b| _ = b.open_dir(&zyme.join("cutouts"), true));
    assert_eq!(entry_of(zyme.join("cutouts/fox")), "files/cutout-library");
    ui.ctx.act(|b| _ = b.open_dir(&zyme.join("pics"), true));
    assert_eq!(ui.app.get_docs_entry(), "files/input-output-folders");

    // Right-clicked, the item is last, under Move to trash; a PNG's menu
    // hasn't got it.
    ui.ctx.act(|b| _ = b.open_dir(&zyme, true));
    ui.ctx.act(|b| b.set_layout(false));
    let right_click = |label: &str| {
        let position = LogicalPosition::new(ui.grip(label).0, ui.grip(label).1);
        ui.send(WindowEvent::PointerMoved { position });
        ui.send(WindowEvent::PointerPressed { position, button: PointerEventButton::Right });
        ui.send(WindowEvent::PointerReleased { position, button: PointerEventButton::Right });
    };
    right_click("collage.zyme");
    assert_eq!(ui.app.get_docs_entry(), "files/piece");
    let (count, at) = shown(&ui, "Show documentation");
    assert_eq!(count, 1);
    assert!(at > shown(&ui, "Move to trash").1, "last in the menu");
    ui.send(WindowEvent::KeyPressed { text: Key::Escape.into() });
    ui.send(WindowEvent::KeyReleased { text: Key::Escape.into() });
    assert_eq!(shown(&ui, "Show documentation").0, 0);
    right_click("scan.png");
    assert_eq!(shown(&ui, "Move to trash").0, 1);
    assert_eq!(shown(&ui, "Show documentation").0, 0, "a plain PNG offers nothing");
    ui.send(WindowEvent::KeyPressed { text: Key::Escape.into() });
    ui.send(WindowEvent::KeyReleased { text: Key::Escape.into() });

    // An ordinary folder's menu has it, last, opening the file manager's
    // page; so has the empty background of an open folder.
    right_click("photos");
    assert_eq!(ui.app.get_docs_entry(), "files/file-manager");
    let (count, at) = shown(&ui, "Show documentation");
    assert_eq!(count, 1);
    assert!(at > shown(&ui, "Move to trash").1, "last in the menu");
    ui.send(WindowEvent::KeyPressed { text: Key::Escape.into() });
    ui.send(WindowEvent::KeyReleased { text: Key::Escape.into() });
    ui.ctx.act(|b| _ = b.open_dir(&zyme.join("photos"), true));
    assert_eq!(ui.app.get_docs_entry(), "files/file-manager", "nothing selected, an ordinary folder open");
}

/// "Open in Orb" ([306]): in the folder menu only where Orb is installed,
/// for the folder shown; never in the trash or a tag's view.
#[test]
fn open_in_orb_is_offered_only_where_orb_is_installed() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new("orb", &["home/Zyme/scan.png"], &["home/Zyme/photos", "home/Desktop"]);
    let home = scratch.0.join("home");
    let zyme = home.join("Zyme");
    let (ui, _config) = io_window(&zyme, &home, &scratch.0);
    ui.ctx.act(|b| b.set_layout(false));
    let right_click = |label: &str| {
        let position = LogicalPosition::new(ui.grip(label).0, ui.grip(label).1);
        ui.send(WindowEvent::PointerMoved { position });
        ui.send(WindowEvent::PointerPressed { position, button: PointerEventButton::Right });
        ui.send(WindowEvent::PointerReleased { position, button: PointerEventButton::Right });
    };
    let escape = || {
        ui.send(WindowEvent::KeyPressed { text: Key::Escape.into() });
        ui.send(WindowEvent::KeyReleased { text: Key::Escape.into() });
    };

    // Not installed: the menu is as it was.
    assert!(!ui.app.get_has_orb());
    assert_eq!(ui.ctx.panes.borrow().orb_folder(), None);
    right_click("photos");
    assert_eq!((shown(&ui, "Move to trash").0, shown(&ui, "Open in Orb").0), (1, 0));
    escape();

    // Installed: every folder menu has it, for the folder shown, whatever
    // is selected in it.
    ui.ctx.with(|panes| panes.orb = true);
    assert!(ui.app.get_has_orb());
    for label in ["photos", "scan.png"] {
        right_click(label);
        let (count, at) = shown(&ui, "Open in Orb");
        assert_eq!(count, 1, "{label}");
        assert!(at > shown(&ui, "Add to Places").1 && at < shown(&ui, "Copy").1, "under Add to Places");
        assert_eq!(shown(&ui, "Show documentation").0, usize::from(label == "photos"), "the rest of the menu stands");
        assert_eq!(ui.ctx.panes.borrow().orb_folder(), Some(zyme.clone()));
        escape();
    }
    ui.ctx.act(|b| _ = b.open_dir(&zyme.join("photos"), true));
    assert_eq!(ui.ctx.panes.borrow().orb_folder(), Some(zyme.join("photos")));

    // The trash is no one folder.
    ui.ctx.act(|b| _ = b.open_trash(true));
    assert!(!ui.app.get_has_orb());
    assert_eq!(ui.ctx.panes.borrow().orb_folder(), None);

    // Found by its .desktop file, as the start menu finds apps.
    let files = |ids: &[&str]| ids.iter().map(|id| ((*id).to_owned(), String::new())).collect::<Vec<_>>();
    assert!(orb::listed(&files(&["zyme-z", "zyme-orb"])));
    assert!(!orb::listed(&files(&["zyme-z", "zyme-gallery"])));
    assert!(!orb::listed(&[]));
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
    // Both, and Brushes' default output in Home.
    assert_eq!(elsewhere(&ui).len(), 3);
    drop(ui);

    // A tag view: not a folder.
    let mut tags = zyme_filing::tags::FolderTags::default();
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
    assert_eq!(badges_of(&ui, "pics"), Default::default());
    assert!(!ui.app.get_io_menu());
    assert!(!ui.app.get_info_io());
}

/// DRIVES ([192]), here in a picker, since the pickers show the drives too:
/// a mounted drive under its label with "eject" beside it, an internal
/// disk not mounted muted; a click opens the one and asks for the other to
/// be mounted; Eject takes a pane off the drive before it's unmounted.
/// Nothing is mounted or ejected: the drives are given, not listed.
#[test]
fn drives_show_in_the_sidebar_open_and_leave_before_ejecting() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new("drives", &["SCANS/scan.png"], &["Zyme", "SCANS/inner"]);
    let (zyme, mount) = (scratch.0.join("Zyme"), scratch.0.join("SCANS"));
    let drive = |device: &str, name: &str, at: Option<&Path>, removable: bool| Drive {
        device: PathBuf::from(device),
        disk: PathBuf::from(device.trim_end_matches(|c: char| c.is_ascii_digit())),
        name: name.to_owned(),
        fs: "vfat".to_owned(),
        mount: at.map(Path::to_owned),
        removable,
        read_only: false,
    };
    let (send, _receive) = futures_channel::mpsc::unbounded();
    let mut picker = Browser::new(Some(Pick::File(Vec::new())), Thumbnailer::new(send));
    picker.zyme = Some(zyme.clone());
    assert!(picker.open_dir(&zyme, false));
    let ui = Window::new(picker);
    ui.app.set_picking(true);
    let stick = drive("/dev/sdb1", "SCANS", Some(&mount), true);
    let windows = drive("/dev/nvme0n1p4", "4.0 TB drive", None, false);
    ui.ctx.with(|panes| _ = panes.drives.update(vec![stick.clone(), windows.clone()]));

    let rows: Vec<DriveRow> = ui.app.get_drives().iter().collect();
    let shown: Vec<(&str, bool)> = rows.iter().map(|row| (row.name.as_str(), row.mounted)).collect();
    assert_eq!(shown, [("SCANS", true), ("4.0 TB drive", false)]);
    assert!(ElementHandle::find_by_accessible_label(&ui.app, "eject SCANS").next().is_some());
    assert!(ElementHandle::find_by_accessible_label(&ui.app, "eject 4.0 TB drive").next().is_none());

    // The mounted drive opens in the pane, marked; the other is to be
    // mounted, said in the bottom bar while it is.
    ui.ctx.with(|panes| assert!(panes.go_drive(0).is_none()));
    assert_eq!(ui.ctx.panes.borrow().active().dir, mount);
    assert!(ui.app.get_drives().row_data(0).is_some_and(|row| row.current));
    let mut asked = None;
    ui.ctx.with(|panes| asked = panes.go_drive(1));
    assert_eq!(asked, Some(windows));
    assert_eq!(ui.ctx.panes.borrow().active().note, "mounting 4.0 TB drive…");

    // Eject from inside a folder on the drive: the pane goes back to where
    // it starts first, and the drive is handed over to be ejected.
    ui.ctx.act(|b| _ = b.open_dir(&mount.join("inner"), true));
    let mut ejecting = None;
    ui.ctx.with(|panes| ejecting = panes.eject_target(0));
    let (target, all) = ejecting.expect("a mounted drive ejects");
    assert_eq!((target, all.len()), (stick, 2));
    let panes = ui.ctx.panes.borrow();
    assert!(!panes.active().dir.starts_with(&mount), "off the drive before it goes");
    assert_eq!(panes.active().note, "ejecting SCANS…");
    drop(panes);
    // An unmounted drive has nothing to eject.
    ui.ctx.with(|panes| assert!(panes.eject_target(1).is_none()));
}

/// A read-only drive ([211], #352: a Unix filesystem whose top folder isn't
/// the person's) says so on its row and in the bottom bar when opened, and
/// only it is offered Make writable. Nothing is run: the drives are given.
#[test]
fn a_read_only_drive_says_so_and_offers_make_writable() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new("read-only-drive", &[], &["Zyme", "DISK/home", "SCANS"]);
    let zyme = scratch.0.join("Zyme");
    let drive = |device: &str, name: &str, fs: &str, read_only: bool| Drive {
        device: PathBuf::from(device),
        disk: PathBuf::from(device.trim_end_matches(|c: char| c.is_ascii_digit())),
        name: name.to_owned(),
        fs: fs.to_owned(),
        mount: Some(scratch.0.join(name)),
        removable: true,
        read_only,
    };
    let (send, _receive) = futures_channel::mpsc::unbounded();
    let mut browser = Browser::new(None, Thumbnailer::new(send));
    browser.zyme = Some(zyme.clone());
    assert!(browser.open_dir(&zyme, false));
    let ui = Window::new(browser);
    let disk = drive("/dev/sdb1", "DISK", "ext4", true);
    let stick = drive("/dev/sdc1", "SCANS", "vfat", false);
    ui.ctx.with(|panes| _ = panes.drives.update(vec![disk.clone(), stick]));

    let flags: Vec<(String, bool)> =
        ui.app.get_drives().iter().map(|row| (row.name.to_string(), row.read_only)).collect();
    assert_eq!(flags, [("DISK".to_owned(), true), ("SCANS".to_owned(), false)]);

    // Opened all the same, and said so.
    ui.ctx.with(|panes| assert!(panes.go_drive(0).is_none()));
    let panes = ui.ctx.panes.borrow();
    assert_eq!(panes.active().dir, scratch.0.join("DISK"));
    assert_eq!(panes.active().note, "DISK is read-only: right-click it in DRIVES to make it writable");
    drop(panes);
    ui.ctx.with(|panes| assert!(panes.go_drive(1).is_none()));
    assert_eq!(ui.ctx.panes.borrow().active().note, "");

    // Make writable is for the read-only one only.
    let mut asked = None;
    ui.ctx.with(|panes| asked = panes.writable_target(0));
    assert_eq!(asked, Some(disk));
    assert_eq!(ui.ctx.panes.borrow().active().note, "making DISK writable…");
    ui.ctx.with(|panes| assert!(panes.writable_target(1).is_none()));
}

/// [371], #648: a drive's row in DRIVES takes a drop into its top folder,
/// and a drop that crosses drives copies, Ctrl or not, wherever it lands;
/// on one drive it still moves. A drive not mounted, or read-only, takes
/// nothing and says why. No drive is used: the drives are given, folders
/// stand in for them, and the stand-in says anything under `STICK` or
/// `DISK` is on a drive of its own.
#[test]
fn a_drop_on_a_drive_copies_and_one_on_the_same_drive_moves() {
    let scratch = Scratch::new(
        "drop-drive",
        &["home/Pictures/a.png", "home/Pictures/b.png", "STICK/c.png"],
        &["home/Pictures/sub", "DISK/home", "STICK"],
    );
    let (pictures, stick, disk) = (scratch.0.join("home/Pictures"), scratch.0.join("STICK"), scratch.0.join("DISK"));
    let drive = |device: &str, name: &str, mount: Option<&Path>, read_only: bool| Drive {
        device: PathBuf::from(device),
        disk: PathBuf::from(device.trim_end_matches(|c: char| c.is_ascii_digit())),
        name: name.to_owned(),
        fs: if read_only { "ext4" } else { "vfat" }.to_owned(),
        mount: mount.map(Path::to_owned),
        removable: true,
        read_only,
    };
    let (send, _receive) = futures_channel::mpsc::unbounded();
    let places = vec![("Disk".to_owned(), Location::Folder(disk.join("home")))];
    let mut panes = Panes::new(browser_at(&pictures, places), send);
    panes.active_mut().device = |path| {
        let on = |name| path.components().any(|part| part.as_os_str() == name);
        let drive = [("STICK", 2), ("DISK", 3)].into_iter().find(|&(name, _)| on(name));
        Some(drive.map_or(1, |(_, id)| id))
    };
    _ = panes.drives.update(vec![
        drive("/dev/sdb1", "STICK", Some(&stick), false),
        drive("/dev/sdc1", "DISK", Some(&disk), true),
        drive("/dev/nvme1n1p1", "4.0 TB drive", None, false),
    ]);

    // Done the way the window does it, without the thread.
    let drop_now = |panes: &mut Panes, kind: &str, index: usize, path: PathBuf, how: Paste| {
        let transfer = panes.drop_onto(0, kind, index, vec![path], how).expect("a transfer");
        let result = transfer.run();
        panes.finished(0, result, |b, result| b.transferred(result, transfer.how, &transfer.dest));
        transfer.how
    };

    // Onto the stick's row: copied into its top folder, the original kept.
    assert_eq!(drop_now(&mut panes, "drive", 0, pictures.join("a.png"), Paste::Move), Paste::Copy);
    assert!(stick.join("a.png").is_file() && pictures.join("a.png").is_file());
    assert_eq!(panes.active().note, "copied 1 item to STICK");

    // Off the stick into Home, onto the open folder: copied too.
    assert_eq!(drop_now(&mut panes, "pane", 0, stick.join("c.png"), Paste::Move), Paste::Copy);
    assert!(pictures.join("c.png").is_file() && stick.join("c.png").is_file());

    // Between two folders in Home: still moved, and Ctrl still copies.
    let sub = index_named(panes.active(), "sub");
    assert_eq!(drop_now(&mut panes, "row", sub, pictures.join("b.png"), Paste::Move), Paste::Move);
    assert!(pictures.join("sub/b.png").is_file() && !pictures.join("b.png").exists());
    let sub = index_named(panes.active(), "sub");
    assert_eq!(drop_now(&mut panes, "row", sub, pictures.join("c.png"), Paste::Copy), Paste::Copy);
    assert!(pictures.join("c.png").is_file());

    // A read-only drive takes nothing, on its row or a folder on it.
    assert!(panes.drop_onto(0, "drive", 1, vec![pictures.join("a.png")], Paste::Move).is_none());
    assert_eq!(panes.active().error, "DISK is read-only: right-click it in DRIVES to make it writable");
    panes.active_mut().error.clear();
    assert!(panes.drop_onto(0, "place", 0, vec![pictures.join("a.png")], Paste::Move).is_none());
    assert!(panes.active().error.starts_with("DISK is read-only"));
    assert!(!disk.join("a.png").exists() && !disk.join("home/a.png").exists());

    // Nor does one not mounted.
    assert!(panes.drop_onto(0, "drive", 2, vec![pictures.join("a.png")], Paste::Move).is_none());
    assert_eq!(panes.active().error, "4.0 TB drive isn't mounted: click it in DRIVES to mount it");
    assert!(pictures.join("a.png").is_file());
}

/// The alpha a colour is drawn at, 0 to 255, within one of `percent` of
/// solid: Slint's own rounding of `with-alpha` is left to it.
fn alpha_near(colour: slint::Color, percent: f32) -> bool {
    (f32::from(colour.alpha()) - percent / 100.0 * 255.0).abs() <= 1.0
}

/// [244]: at 50% an open Files' own ground lets the desktop through and
/// follows a change while open, and its pictures never do: each is drawn
/// as a `ZPicture`, on the ground at full strength. Solid is the ground as
/// it always was.
#[test]
fn at_half_the_ground_is_see_through_and_the_pictures_stay_solid() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new("see-through", &["a.png", "b.png"], &[]);
    let settings = scratch.0.join("settings.json");
    let store = |json: &str| {
        let new = scratch.0.join("settings.json.new");
        fs::write(&new, json).expect("write");
        fs::rename(&new, &settings).expect("rename");
    };
    store(r#"{"transparency": {"windows_opacity": 50}}"#);
    let mut browser = browser_at(&scratch.0, Vec::new());
    browser.set_layout(true);
    for name in ["a.png", "b.png"] {
        let pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(4, 2);
        browser.thumbs.insert(scratch.0.join(name), (thumbs::Size::Normal, Image::from_rgba8(pixels)));
    }
    let ui = Window::new(browser);
    zyme_app::transparency::follow_file(&ui.app, Some(settings.clone()), |app, opacity| {
        app.global::<Theme>().set_windows_opacity(opacity);
    });
    let theme = ui.app.global::<Theme>();
    assert!(alpha_near(theme.get_window_ground(), 50.0), "the window's ground at half");
    assert_eq!(theme.get_ground().alpha(), 255, "the pictures' ground solid");
    assert_eq!(theme.get_line().alpha(), 255, "the hairlines opaque over a see-through ground");
    let pictures: Vec<_> = ElementHandle::find_by_element_type_name(&ui.app, "ZPicture").collect();
    assert_eq!(pictures.len(), 2, "each thumbnail is a ZPicture");
    assert!(pictures.iter().all(|picture| (picture.computed_opacity() - 1.0).abs() < f32::EPSILON));

    // Changed in Settings while open: followed on the next tick.
    store(r#"{"transparency": {"windows_opacity": 75}}"#);
    i_slint_backend_testing::mock_elapsed_time(zyme_app::theme::EVERY);
    slint::platform::update_timers_and_animations();
    assert!(alpha_near(theme.get_window_ground(), 75.0));

    // Solid again (absent): the ground exactly as it always was.
    store("{}");
    i_slint_backend_testing::mock_elapsed_time(zyme_app::theme::EVERY);
    slint::platform::update_timers_and_animations();
    assert_eq!(theme.get_window_ground(), theme.get_ground());
    assert_eq!(theme.get_line(), theme.get_ink().with_alpha(0.22), "the hairline as it was");
}

/// The window stops at its minimum size and nothing is cut off there
/// (`core/app-feel.md` §3.15), in each shape Files takes: one pane, two, with
/// the inspector open, in the trash, and the three pickers.
#[test]
fn nothing_is_cut_off_at_the_minimum_size() {
    use zyme_app::testing::{assert_fits_at_minimum, minimum_size};
    i_slint_backend_testing::init_no_event_loop();

    // One pane, then each state that shows more.
    let app = App::new().expect("window");
    assert_fits_at_minimum(&app);
    // Rows in both panes and the sidebar, and a drive: more than the window
    // holds, so the lists scroll.
    let rows: Vec<Row> =
        (0..40).map(|n| Row { name: format!("a-long-name-for-row-number-{n}.png").into(), ..Row::default() }).collect();
    app.set_first_rows(slint::ModelRc::new(slint::VecModel::from(rows.clone())));
    app.set_second_rows(slint::ModelRc::new(slint::VecModel::from(rows)));
    app.set_places(slint::ModelRc::new(slint::VecModel::from(
        (0..30).map(|n| Place { name: format!("place {n}").into(), ..Place::default() }).collect::<Vec<_>>(),
    )));
    app.set_drives(slint::ModelRc::new(slint::VecModel::from(vec![DriveRow {
        name: "USB".into(),
        mounted: true,
        read_only: true,
        ..DriveRow::default()
    }])));
    let shown = PaneState { total: 40, ..app.get_first() };
    app.set_first(shown.clone());
    app.set_second(shown.clone());
    assert_fits_at_minimum(&app);
    // The panes as a grid, and as the trash (its wider "from" lane).
    for state in [PaneState { grid: true, ..shown.clone() }, PaneState { in_trash: true, ..shown.clone() }] {
        app.set_first(state.clone());
        app.set_second(state);
        assert_fits_at_minimum(&app);
        app.set_split(true);
        assert_fits_at_minimum(&app);
        app.set_split(false);
    }
    app.set_first(shown.clone());
    app.set_second(shown);
    app.set_grid_view(true);
    assert_fits_at_minimum(&app);
    app.set_grid_view(false);
    app.set_split(true);
    assert_fits_at_minimum(&app);
    app.set_info_shown(true);
    assert_fits_at_minimum(&app);
    // The inspector at its fullest: one picture, with its tags, lineage,
    // metadata, apps and Pull. Whatever is long scrolls.
    app.set_info_selected(1);
    app.set_info_media(true);
    app.set_info_picture(true);
    app.set_info_name("a-picture-with-a-long-name-from-the-server.png".into());
    app.set_info_kind("PNG".into());
    app.set_info_size("2.4 MB".into());
    app.set_info_modified("today".into());
    app.set_info_folder("/home/user/Zyme/pictures/a/deep/folder".into());
    app.set_info_lineage(true);
    app.set_info_metadata(true);
    app.set_info_meta_open(true);
    app.set_info_io(true);
    app.set_info_inputs("Matte".into());
    app.set_info_outputs("Look, Viz".into());
    app.set_info_pull(true);
    app.set_info_pull_status("New pictures from the server, into this folder.".into());
    assert_fits_at_minimum(&app);
    app.set_split(false);
    assert_fits_at_minimum(&app);
    app.set_info_shown(false);
    app.set_in_trash(true);
    assert_fits_at_minimum(&app);
    app.set_in_trash(false);
    app.set_prompt("new folder".into());
    assert_fits_at_minimum(&app);
    app.set_prompt("".into());
    app.set_asking("Delete 3 items for good?".into());
    app.set_ask_label("delete".into());
    assert_fits_at_minimum(&app);

    // The pickers: a file, a folder, and the save dialog (with "Replace it?").
    let app = App::new().expect("window");
    app.set_picking(true);
    app.set_pick_kind("image · png jpg".into());
    assert_fits_at_minimum(&app);
    app.set_grid_view(true);
    assert_fits_at_minimum(&app);
    let app = App::new().expect("window");
    app.set_picking(true);
    app.set_pick_kind("folder".into());
    app.set_pick_label("choose".into());
    assert_fits_at_minimum(&app);
    app.set_grid_view(true);
    assert_fits_at_minimum(&app);
    let app = App::new().expect("window");
    app.set_picking(true);
    app.set_saving(true);
    app.set_save_name("untitled.zyme".into());
    assert_fits_at_minimum(&app);
    app.set_replacing("untitled.zyme".into());
    assert_fits_at_minimum(&app);
    // The grid's SIZE slider ([417]) widens the bar, with the question too.
    app.set_grid_view(true);
    assert_fits_at_minimum(&app);
    app.set_replacing("".into());
    assert_fits_at_minimum(&app);

    // Two panes need more than one, and the inspector more again: the
    // minimum is worked out from what shows, not set.
    let app = App::new().expect("window");
    let one = minimum_size(&app).width;
    app.set_split(true);
    let two = minimum_size(&app).width;
    app.set_info_shown(true);
    let two_and_inspector = minimum_size(&app).width;
    assert!(one < two && two < two_and_inspector, "{one} < {two} < {two_and_inspector}");
}

/// The status rail ([337], Tight bevel's) says how many items, what's
/// selected and the space free, with the folder on the right; the bottom
/// bar keeps only failures, questions and its controls. Under Original
/// ([354]) there's no rail and the bottom bar says what's selected, as it
/// always did; an open window follows a change of look both ways.
#[test]
fn the_status_rail_says_items_selection_free_space_and_folder() {
    let dir = std::env::temp_dir().join(format!("zyme-files-rail-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("folder");
    fs::write(dir.join("a.png"), "xx").expect("file");
    fs::write(dir.join("b.png"), "x").expect("file");
    let (send, _receive) = futures_channel::mpsc::unbounded();
    let mut browser = Browser::new(None, Thumbnailer::new(send));
    assert!(browser.open_dir(&dir, false));
    let free = browser.free.map(|free| format!(" · {} free", listing::size_label(free)));
    if cfg!(unix) {
        assert!(free.is_some(), "df says what's free on Linux and macOS");
    }
    let free = free.unwrap_or_default();
    assert_eq!(browser.rail_state(), format!("2 items{free}"));
    assert_eq!(browser.rail_place(), home_relative(&dir));
    browser.select_only(dir.join("a.png"));
    assert_eq!(browser.rail_state(), format!("1 of 2 items selected · 2 B{free}"));
    browser.note = "Copied 1 item".to_owned();
    assert_eq!(browser.rail_state(), "Copied 1 item", "a note stands alone");

    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    zyme_app::title_bar::show(&app, true);
    app.window().set_size(LogicalSize::new(1200.0, 800.0));
    browser.note.clear();
    browser.present(&app);
    let shows =
        |label: &str| ElementHandle::find_by_accessible_label(&app, label).any(|element| element.size().width > 0.0);
    let on_rail = format!("1 OF 2 ITEMS SELECTED · 2 B{}", free.to_uppercase());
    assert!(shows("1 of 2 items selected · 2 B"), "Original: in the bottom bar, as it was");
    assert!(!shows(&on_rail), "no rail");
    zyme_app::look::show(&app, zyme_app::look::Look::TightBevel);
    assert!(shows(&on_rail), "on the rail, in caps");
    assert!(shows(&home_relative(&dir).to_uppercase()));
    assert!(!shows("1 of 2 items selected · 2 B"), "and not in the bottom bar too");
    zyme_app::look::show(&app, zyme_app::look::Look::Original);
    assert!(shows("1 of 2 items selected · 2 B") && !shows(&on_rail), "and back");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn free_space_is_read_from_df() {
    let df = "Filesystem     1024-blocks      Used Available Capacity Mounted on\n\
              /dev/my disk     976284672 400000000 576284672      41% /home/a folder\n";
    assert_eq!(df_free(df), Some(576_284_672 * 1024));
    assert_eq!(df_free("Filesystem\n"), None);
}

/// The inspector as the issue's screenshot has it: a fetched JPEG with a
/// long name, a wide thumbnail, a tag, a fetched-from lineage and XMP.
fn fill_inspector_with_long_things(app: &App) {
    let name = "dashboard_july30__zyme_20260801_145042_a_very_long_name_indeed.jpg";
    let url = "https://pictures.example.com/a/very/long/path/to/dashboard_july30__zyme_20260801_145042.jpg";
    let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(1200, 400);
    for (at, pixel) in pixels.make_mut_slice().iter_mut().enumerate() {
        *pixel = slint::Rgba8Pixel::new((at % 1200 / 5) as u8, 120, (at / 1200) as u8, 255);
    }
    app.set_info_shown(true);
    app.set_info_selected(1);
    app.set_info_heading("SELECTED".into());
    app.set_info_media(true);
    app.set_info_picture(true);
    app.set_info_has_thumb(true);
    app.set_info_thumb(slint::Image::from_rgba8(pixels));
    app.set_info_name(name.into());
    app.set_info_kind("JPEG".into());
    app.set_info_size("2.4 MB".into());
    app.set_info_modified("today".into());
    app.set_info_tags(slint::ModelRc::new(slint::VecModel::from(vec![SelectedTag {
        name: "a-tag-with-a-quite-long-name-to-see-it-cut".into(),
        partial: "".into(),
    }])));
    app.set_info_lineage(true);
    app.set_info_steps(slint::ModelRc::new(slint::VecModel::from(vec![LineStep {
        heading: "FETCHED FROM".into(),
        name: name.into(),
        note: url.into(),
        found: true,
        ..LineStep::default()
    }])));
    app.set_info_metadata(true);
    app.set_info_meta_open(true);
    let xmp = format!(
        "<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?>\n<x:xmpmeta xmlns:x='adobe:ns:meta/' x:xmptk='XMP Core 6.0.0'>\n{}",
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk".repeat(6)
    );
    app.set_info_meta_fields(slint::ModelRc::new(slint::VecModel::from(vec![MetaField {
        heading: "RAW".into(),
        label: "XMP".into(),
        value: xmp.clone().into(),
        full: xmp.into(),
    }])));
}

/// Nothing in the inspector reaches past the panel's right edge (with its
/// margin), at the window's default size and at its minimum, with every long
/// thing in it (#599).
#[test]
fn the_inspectors_contents_stay_inside_the_panel() {
    use zyme_app::testing::minimum_size;
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    fill_inspector_with_long_things(&app);
    let minimum = minimum_size(&app);
    for (width, height) in [(980.0, 1400.0), (minimum.width, minimum.height)] {
        app.window().set_size(LogicalSize::new(width, height));
        app.show().expect("show");
        let panel = ElementHandle::find_by_accessible_label(&app, "inspector").next().expect("the panel");
        let (left, top) = (panel.absolute_position().x, panel.absolute_position().y);
        let right = left + panel.size().width;
        assert!(panel.size().width > 200.0, "the panel is open at {width}");
        let mut crossing = Vec::new();
        for kind in ["Text", "ZField", "ZButton", "Picture", "StepRow", "MetaLine", "Detail", "TagLine"] {
            for element in ElementHandle::find_by_element_type_name(&app, kind) {
                let (at, size) = (element.absolute_position(), element.size());
                // Only the panel's own; the lists and toolbar are to its left.
                if at.x < left - 1.0 || at.y < top - 1.0 {
                    continue;
                }
                // The panel's padding is 16px: nothing may enter it.
                if at.x + size.width > right - 15.0 {
                    crossing.push(format!(
                        "{kind} {:?} {}..{} (panel {left}..{right})",
                        element.accessible_label(),
                        at.x,
                        at.x + size.width
                    ));
                }
            }
        }
        assert!(crossing.is_empty(), "at {width}x{height}: {crossing:#?}");
    }
}

/// Renders the inspector as in #599 on Qt (`QT_QPA_PLATFORM=offscreen`), to
/// `$ZYME_FILES_SHOT-<size>.png`; run by hand, as the testing backend measures
/// text with its own metrics: `cargo test -p zyme-files -- --ignored the_inspector_rendered`.
#[test]
#[ignore = "renders on Qt, by hand"]
fn the_inspector_rendered() {
    let Ok(prefix) = std::env::var("ZYME_FILES_SHOT") else { return };
    zyme_app::init("zyme-files").expect("Qt");
    let app = App::new().expect("window");
    fill_inspector_with_long_things(&app);
    app.set_grid_view(true);
    let shown = PaneState { grid: true, total: 40, ..app.get_first() };
    app.set_first(shown);
    let minimum = zyme_app::testing::minimum_size(&app);
    for (name, width, height) in [("default", 980.0, 1100.0), ("minimum", minimum.width, minimum.height)] {
        app.window().set_size(LogicalSize::new(width, height));
        app.show().expect("show");
        slint::platform::update_timers_and_animations();
        let shot = app.window().take_snapshot().expect("snapshot");
        let file = fs::File::create(format!("{prefix}-{name}.png")).expect("png");
        let mut encoder = png::Encoder::new(io::BufWriter::new(file), shot.width(), shot.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().expect("header").write_image_data(shot.as_bytes()).expect("pixels");
    }
}

/// Renders the window on Qt in each look ([354]), to compare Original with
/// master's and look at Tight bevel (`zyme_app::testing::render_each_look`):
/// `ZYME_LOOK_SHOT=/tmp/shots QT_QPA_PLATFORM=offscreen cargo test -p zyme-files -- --ignored the_window_rendered_in_each_look`.
#[test]
#[ignore = "renders on Qt, by hand"]
fn the_window_rendered_in_each_look() {
    if std::env::var("ZYME_LOOK_SHOT").is_err() {
        return;
    }
    zyme_app::init("zyme-files").expect("Qt");
    let dir = std::env::temp_dir().join("zyme-files-look");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("folder")).expect("folder");
    fs::write(dir.join("notes.txt"), "notes").expect("file");
    fs::write(dir.join("list.txt"), "a list").expect("file");
    // One time for all, so two renders' dates agree.
    let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000);
    for name in ["folder", "notes.txt", "list.txt"] {
        fs::File::open(dir.join(name)).and_then(|file| file.set_modified(when)).expect("mtime");
    }
    let app = App::new().expect("window");
    app.window().set_size(slint::LogicalSize::new(1100.0, 700.0));
    let mut browser = browser_at(&dir, Vec::new());
    browser.select_only(dir.join("notes.txt"));
    browser.present(&app);
    zyme_app::testing::render_each_look(&app, "files");
    let _ = fs::remove_dir_all(&dir);
}

/// A window like [`window_with_home`], following the tags, its tag keys
/// kept in a `settings.json` of its own beside `home`.
fn keyed_window(dir: &Path, home: &Path) -> (Window, zyme_settings::Store) {
    let ui = window_with_home(dir, home);
    let store = zyme_settings::Store::at(home.join("settings.json"));
    ui.ctx.with(|panes| {
        panes.follow_tags = true;
        panes.keys = TagKeys::new(Some(store.clone()));
        panes.follow_disk();
    });
    (ui, store)
}

/// A right-click on the element labelled `label`.
fn right_click(ui: &Window, label: &str) {
    let (x, y) = ui.grip(label);
    let position = LogicalPosition::new(x, y);
    ui.send(WindowEvent::PointerMoved { position });
    ui.send(WindowEvent::PointerPressed { position, button: PointerEventButton::Right });
    ui.send(WindowEvent::PointerReleased { position, button: PointerEventButton::Right });
}

/// The tag keys ([396]): a tag given 3 in TAGS (right-click ▸ Set key…,
/// then 3) shows it beside its name, and 3 puts the tag on the selection,
/// the picture under the pointer and the large view's picture, or takes it
/// off when every one has it. Given to another tag, the key moves.
#[test]
fn a_number_key_given_in_tags_tags_the_selection_the_hovered_and_the_large_view() {
    i_slint_backend_testing::init_no_event_loop();
    scratch_cache();
    let scratch = Scratch::new("tag-keys", &[], &["Zyme/pics"]);
    let pics = scratch.0.join("Zyme/pics");
    for name in ["a.png", "b.png", "c.png"] {
        picture(&pics.join(name), 4, 3);
    }
    let tags_of = |name: &str| zyme_filing::tags::FolderTags::load(&pics).expect("tags").of(name).to_vec();
    let (ui, store) = keyed_window(&pics, &scratch.0);
    let sidebar = |ui: &Window| -> Vec<(String, String, String)> {
        ui.app.get_tags().iter().map(|tag| (tag.name.to_string(), tag.count.to_string(), tag.key.to_string())).collect()
    };
    let status = |ui: &Window| ui.app.get_status().to_string();

    // A tag to give a key to: in TAGS once a picture has it.
    ui.click("a.png");
    ui.app.invoke_add_tag("portrait".into());
    assert_eq!(sidebar(&ui), [("portrait".to_owned(), "1".to_owned(), String::new())]);

    // Right-click ▸ Set key…, then 3: the key beside its name, kept in
    // settings.json.
    right_click(&ui, "portrait");
    assert_eq!(shown(&ui, "Set key…").0, 1);
    assert_eq!(shown(&ui, "Clear key").0, 1);
    ui.click("Set key…");
    assert_eq!(ui.app.get_keying(), "portrait");
    assert!(status(&ui).contains("for portrait's key"), "{}", status(&ui));
    ui.type_key("3");
    assert_eq!(ui.app.get_keying(), "");
    assert_eq!(status(&ui), "3 now tags portrait");
    assert_eq!(sidebar(&ui), [("portrait".to_owned(), "1".to_owned(), "3".to_owned())]);
    assert!(ElementHandle::find_by_accessible_label(&ui.app, "key 3").next().is_some(), "drawn beside the name");
    let stored = zyme_settings::tags::keys(&store.read().expect("settings"));
    assert_eq!(stored, BTreeMap::from([("3".to_owned(), "portrait".to_owned())]));

    // The selection: a.png has it, so 3 takes it off.
    ui.type_key("3");
    assert!(tags_of("a.png").is_empty());
    assert_eq!(status(&ui), "portrait taken off a.png");
    // Three selected, none with it: added to all three; again, off all.
    ui.ctx.act(Browser::select_all);
    ui.type_key("3");
    assert_eq!([tags_of("a.png"), tags_of("b.png"), tags_of("c.png")], [["portrait"], ["portrait"], ["portrait"]]);
    assert_eq!(status(&ui), "portrait added to 3 pictures");
    ui.type_key("3");
    assert!(tags_of("b.png").is_empty() && tags_of("c.png").is_empty());
    assert_eq!(status(&ui), "portrait taken off 3 pictures");
    // The key outlives the tag's last picture; some with it: added to the
    // rest.
    assert!(sidebar(&ui).is_empty(), "no picture has it: not in TAGS");
    ui.click("b.png");
    ui.type_key("3");
    assert_eq!(status(&ui), "portrait added to b.png");
    ui.ctx.act(Browser::select_all);
    ui.type_key("3");
    assert_eq!(status(&ui), "portrait added to 2 pictures");
    assert_eq!(tags_of("b.png"), ["portrait"]);

    // Nothing selected: the picture under the pointer.
    ui.type_key("3");
    ui.key(Key::Escape);
    assert!(ui.ctx.panes.borrow().active().selection.is_empty());
    let (x, y) = ui.centre("b.png");
    ui.send(WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
    ui.type_key("3");
    assert_eq!(tags_of("b.png"), ["portrait"]);
    assert_eq!(status(&ui), "portrait added to b.png");
    assert!(tags_of("a.png").is_empty() && tags_of("c.png").is_empty());
    ui.type_key("3");
    assert!(tags_of("b.png").is_empty());
    // Neither selected nor hovered: nothing.
    ui.send(WindowEvent::PointerExited);
    ui.type_key("3");
    assert!(tags_of("a.png").is_empty() && tags_of("b.png").is_empty() && tags_of("c.png").is_empty());

    // The large view: its picture, and it stays on it.
    ui.click("c.png");
    ui.type_key(" ");
    assert_eq!(ui.ctx.panes.borrow().active().viewing.as_deref(), Some(pics.join("c.png").as_path()));
    ui.type_key("3");
    assert_eq!(tags_of("c.png"), ["portrait"]);
    assert_eq!(ui.ctx.panes.borrow().active().viewing.as_deref(), Some(pics.join("c.png").as_path()), "stays");
    ui.type_key("3");
    assert!(tags_of("c.png").is_empty());
    ui.key(Key::Escape);

    // A number no tag has does nothing, and says so.
    ui.click("a.png");
    ui.type_key("4");
    assert_eq!(status(&ui), "No tag on 4");
    assert!(tags_of("a.png").is_empty());

    // Given to another tag, 3 moves, and the status line says from which.
    ui.app.invoke_add_tag("landscape".into());
    right_click(&ui, "landscape");
    ui.click("Set key…");
    ui.type_key("3");
    assert_eq!(status(&ui), "3 now tags landscape, not portrait");
    assert_eq!(sidebar(&ui), [("landscape".to_owned(), "1".to_owned(), "3".to_owned())]);
    assert_eq!(ui.ctx.panes.borrow().keys.keys().key_for("portrait"), None);

    // Esc calls Set key… off, the key as it was; Clear key takes it away.
    right_click(&ui, "landscape");
    ui.click("Set key…");
    ui.key(Key::Escape);
    assert_eq!(ui.app.get_keying(), "");
    assert_eq!(ui.ctx.panes.borrow().keys.keys().key_for("landscape"), Some('3'));
    right_click(&ui, "landscape");
    ui.click("Clear key");
    assert_eq!(status(&ui), "3 no longer tags landscape");
    assert!(zyme_settings::tags::keys(&store.read().expect("settings")).is_empty());

    // The Keys sheet (?) lists the number keys, and each tag's; it's modal.
    ui.ctx.with(|panes| panes.set_tag_key("portrait", "0"));
    let rows: Vec<(String, String)> =
        ui.app.get_key_rows().iter().map(|row| (row.keys.to_string(), row.what.to_string())).collect();
    assert!(rows.iter().any(|(keys, _)| keys == "1 … 9, 0"));
    assert_eq!(rows.last(), Some(&("0".to_owned(), "Tag portrait".to_owned())));
    ui.type_key("?");
    assert!(ui.app.get_keys_open());
    ui.type_key("0");
    assert_eq!(tags_of("a.png"), ["landscape"], "the sheet takes the keys");
    ui.key(Key::Escape);
    assert!(!ui.app.get_keys_open());
    ui.type_key("0");
    assert_eq!(tags_of("a.png"), ["landscape", "portrait"]);
}

/// Where a tag key does nothing ([396]): while a text field has the keys,
/// in the trash, in the pickers, and on pictures outside your own folders.
/// The keys are the person's: another window reads the same ones.
#[test]
fn a_tag_key_is_ignored_in_fields_the_trash_the_pickers_and_elsewhere() {
    i_slint_backend_testing::init_no_event_loop();
    scratch_cache();
    let scratch = Scratch::new("tag-keys-ignored", &[], &["home/Zyme/pics", "elsewhere"]);
    let home = scratch.0.join("home");
    let pics = home.join("Zyme/pics");
    let elsewhere = scratch.0.join("elsewhere");
    picture(&pics.join("a.png"), 4, 3);
    picture(&elsewhere.join("e.png"), 4, 3);
    let tags_of = |name: &str| zyme_filing::tags::FolderTags::load(&pics).expect("tags").of(name).to_vec();
    let (ui, store) = keyed_window(&pics, &home);
    ui.ctx.with(|panes| panes.set_tag_key("paper", "1"));

    // The same keys in another window, read from settings.json.
    assert_eq!(TagKeys::new(Some(store.clone())).keys().tag('1'), Some("paper"));

    // Typed into the filter, 1 is a character.
    ui.click("a.png");
    ui.key_with_ctrl("f");
    ui.type_key("1");
    assert_eq!(ui.app.get_filter_text(), "1");
    assert!(tags_of("a.png").is_empty());
    ui.key(Key::Escape);
    // And into the rename prompt.
    ui.click("a.png");
    ui.key(Key::F2);
    ui.type_key("1");
    assert!(tags_of("a.png").is_empty(), "a number in a field is typed");
    ui.key(Key::Escape);
    assert_eq!(ui.app.get_prompt(), "");
    // Bare, it tags; Ctrl+1 is the list, not a tag.
    ui.click("a.png");
    ui.type_key("1");
    assert_eq!(tags_of("a.png"), ["paper"]);
    ui.key_with_ctrl("1");
    assert_eq!(tags_of("a.png"), ["paper"]);

    // Outside your own folders a picture takes no tags, and a number says
    // nothing.
    ui.ctx.act(|b| b.go(elsewhere.clone()));
    ui.ctx.act(Browser::select_all);
    ui.ctx.with(|panes| panes.tag_key("1", None));
    assert!(!elsewhere.join(zyme_filing::tags::FILE).exists());
    ui.ctx.with(|panes| panes.tag_key("5", None));
    assert_eq!(ui.ctx.panes.borrow().active().note, "");

    // In the trash: nothing, not even "No tag on".
    ui.ctx.act(|b| b.in_trash = true);
    ui.ctx.with(|panes| panes.tag_key("5", None));
    assert_eq!(ui.ctx.panes.borrow().active().note, "");

    // The pickers have no tags, and no keys.
    let (send, _receive) = futures_channel::mpsc::unbounded();
    let mut picker = Browser::new(Some(Pick::File(Vec::new())), Thumbnailer::new(send.clone()));
    picker.zyme = Some(home.join("Zyme"));
    assert!(picker.open_dir(&pics, false));
    let mut panes = Panes::new(picker, send);
    panes.keys = TagKeys::new(Some(store));
    panes.active_mut().select_only(pics.join("a.png"));
    panes.tag_key("1", None);
    panes.start_keying("paper");
    assert!(panes.keying.is_none());
    assert_eq!(tags_of("a.png"), ["paper"], "untouched");
    assert_eq!(panes.active().note, "");
}

/// A click on the open menu's item labelled `label`.
fn choose(ui: &Window, label: &str) {
    let item = ElementHandle::find_by_accessible_label(&ui.app, label)
        .find(|e| e.size().width > 0.0 && e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button))
        .expect(label);
    let (at, size) = (item.absolute_position(), item.size());
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
    ui.press_at((at.x + size.width / 2.0, at.y + size.height / 2.0));
    ui.release_at((at.x + size.width / 2.0, at.y + size.height / 2.0));
}

/// TAGS makes, renames, merges and deletes tags, and takes pictures dropped
/// on them ([397]): New tag… names one before any picture has it, listed
/// at 0 and kept in `settings.json`; Rename reaches every folder under
/// `~/Zyme`, its key and an open view following; a name in use merges,
/// asked first; Delete is asked first with its count, and a folder that
/// can't be written is said while the rest are done.
#[test]
fn tags_are_made_renamed_merged_deleted_and_dropped_on_from_tags() {
    i_slint_backend_testing::init_no_event_loop();
    scratch_cache();
    let scratch = Scratch::new("tags-list", &["Zyme/one/notes.txt"], &["Zyme/one", "Zyme/two"]);
    let (one, two) = (scratch.0.join("Zyme/one"), scratch.0.join("Zyme/two"));
    for path in [one.join("a.png"), one.join("b.png"), two.join("c.png")] {
        picture(&path, 4, 3);
    }
    for (dir, name) in [(&one, "a.png"), (&two, "c.png")] {
        let mut tags = zyme_filing::tags::FolderTags::load(dir).expect("tags");
        tags.add(name, "portrait");
        // A later library's field keeps two's tag file, so it's written,
        // not removed, when its last tag goes.
        if dir == &two {
            tags.other.insert("later".to_owned(), serde_json::Value::Bool(true));
        }
        tags.save(dir).expect("saved");
    }
    let tags_of = |dir: &Path, name: &str| zyme_filing::tags::FolderTags::load(dir).expect("tags").of(name).to_vec();
    let (ui, store) = keyed_window(&one, &scratch.0);
    let sidebar = |ui: &Window| -> Vec<(String, String, String)> {
        ui.app.get_tags().iter().map(|tag| (tag.name.to_string(), tag.count.to_string(), tag.key.to_string())).collect()
    };
    let row = |name: &str, count: &str, key: &str| (name.to_owned(), count.to_owned(), key.to_owned());
    let status = |ui: &Window| ui.app.get_status().to_string();
    let error = |ui: &Window| ui.app.get_error().to_string();
    let made = |store: &zyme_settings::Store| {
        store.read().expect("settings").get("tags", "made").cloned().unwrap_or(serde_json::Value::Null)
    };
    assert_eq!(sidebar(&ui), [row("portrait", "2", "")]);

    // New tag…, on the heading's menu: named in the prompt strip. A name in
    // use is refused, the strip left open.
    right_click(&ui, "fold tags");
    assert_eq!(shown(&ui, "New tag…").0, 1);
    choose(&ui, "New tag…");
    assert_eq!(ui.app.get_prompt(), "new tag");
    ui.app.invoke_prompt_accepted("Portrait".into());
    assert_eq!(error(&ui), "portrait is already a tag");
    assert_eq!(ui.app.get_prompt(), "new tag");
    ui.app.invoke_prompt_accepted("  sky ".into());
    assert_eq!(ui.app.get_prompt(), "");
    assert_eq!(sidebar(&ui), [row("portrait", "2", ""), row("sky", "0", "")], "listed at 0");
    assert_eq!(made(&store), serde_json::json!(["sky"]));
    // Another window lists it too.
    assert!(TagKeys::new(Some(store.clone())).made().has("sky"));

    // Pictures dragged from the grid onto a tag: the row takes the drop…
    ui.press("b.png");
    ui.drag_onto("b.png", "sky", false);
    assert_eq!(ui.take(), [(0, "tag".to_owned(), 1, vec![one.join("b.png")], false)]);
    // …and gives them the tag.
    ui.ctx.with(|panes| _ = panes.drop_onto(0, "tag", 1, vec![one.join("b.png")], Paste::Move));
    assert_eq!(tags_of(&one, "b.png"), ["sky"]);
    assert_eq!(status(&ui), "sky given to b.png");
    assert_eq!(sidebar(&ui), [row("portrait", "2", ""), row("sky", "1", "")]);
    assert!(one.join("b.png").exists(), "nothing moves");
    // Anything but a picture in your own folders is refused, the rest given it.
    ui.ctx.with(|panes| _ = panes.drop_onto(0, "tag", 1, vec![one.join("notes.txt"), one.join("a.png")], Paste::Move));
    assert_eq!(tags_of(&one, "a.png"), ["portrait", "sky"]);
    assert!(tags_of(&one, "notes.txt").is_empty());
    assert_eq!(error(&ui), "1 not tagged: only pictures in ~/Zyme take tags");
    ui.ctx.with(|panes| _ = panes.drop_onto(0, "tag", 1, vec![one.join("notes.txt")], Paste::Move));
    assert_eq!(error(&ui), "only pictures in ~/Zyme take tags");

    // Rename, in a tag's menu: every folder, in each picture's own place;
    // its key follows.
    ui.ctx.with(|panes| panes.set_tag_key("portrait", "3"));
    right_click(&ui, "portrait");
    for item in ["Rename", "Set key…", "Clear key", "Delete", "New tag…"] {
        assert_eq!(shown(&ui, item).0, 1, "{item}");
    }
    choose(&ui, "Rename");
    assert_eq!((ui.app.get_prompt(), ui.app.get_prompt_text()), ("rename tag".into(), "portrait".into()));
    ui.app.invoke_prompt_accepted("face".into());
    assert_eq!(status(&ui), "portrait renamed face on 2 pictures");
    assert_eq!(
        (tags_of(&one, "a.png"), tags_of(&two, "c.png")),
        (vec!["face".to_owned(), "sky".to_owned()], vec!["face".to_owned()])
    );
    assert_eq!(sidebar(&ui), [row("face", "2", "3"), row("sky", "2", "")]);
    assert_eq!(
        zyme_settings::tags::keys(&store.read().expect("settings")),
        BTreeMap::from([("3".to_owned(), "face".to_owned())])
    );

    // With its view open, the view follows the new name.
    ui.click("face");
    assert_eq!(ui.ctx.panes.borrow().active().tag.as_deref(), Some("face"));
    ui.ctx.with(|panes| panes.start_rename_tag("face"));
    ui.app.invoke_prompt_accepted("person".into());
    {
        let panes = ui.ctx.panes.borrow();
        assert_eq!(panes.active().tag.as_deref(), Some("person"));
        assert_eq!(names(panes.active()), ["a.png", "c.png"]);
    }
    assert_eq!(ui.app.get_first_crumbs().iter().map(|crumb| crumb.name.to_string()).collect::<Vec<_>>(), ["person"]);

    // Renamed to a tag in use: merged, asked first; the one merged into
    // keeps its key.
    ui.ctx.with(|panes| panes.start_rename_tag("sky"));
    ui.app.invoke_prompt_accepted("PERSON".into());
    assert_eq!(ui.app.get_asking(), "person is already a tag. Merge sky into it?");
    assert_eq!(ui.app.get_ask_label(), "merge");
    assert_eq!(tags_of(&one, "b.png"), ["sky"], "nothing yet");
    ui.app.invoke_ask_confirmed();
    assert_eq!(status(&ui), "sky merged into person on 2 pictures");
    assert_eq!(
        (tags_of(&one, "a.png"), tags_of(&one, "b.png")),
        (vec!["person".to_owned()], vec!["person".to_owned()])
    );
    assert_eq!(sidebar(&ui), [row("person", "3", "3")]);
    assert_eq!(names(ui.ctx.panes.borrow().active()), ["a.png", "b.png", "c.png"], "the open view gathers both");

    // Delete, asked first with how many have it. A folder that can't be
    // written is said and left; the rest are done.
    let blocker = two.join(format!(".{}.{}.tmp", zyme_filing::tags::FILE, std::process::id()));
    fs::create_dir_all(&blocker).expect("in the way");
    // The row in TAGS, not the step of the path that's named the same.
    let row_at = ElementHandle::find_by_accessible_label(&ui.app, "person")
        .find(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::ListItem))
        .map(|e| (e.absolute_position(), e.size()))
        .expect("person in TAGS");
    let position = LogicalPosition::new(row_at.0.x + 24.0, row_at.0.y + row_at.1.height / 2.0);
    ui.send(WindowEvent::PointerMoved { position });
    ui.send(WindowEvent::PointerPressed { position, button: PointerEventButton::Right });
    ui.send(WindowEvent::PointerReleased { position, button: PointerEventButton::Right });
    choose(&ui, "Delete");
    assert_eq!(ui.app.get_asking(), "Delete the tag person? 3 pictures have it.");
    assert_eq!(ui.app.get_ask_label(), "delete tag");
    ui.app.invoke_ask_confirmed();
    assert!(
        error(&ui).starts_with(&format!("can't delete person in {}, left as it was: ", two.display())),
        "{}",
        error(&ui)
    );
    assert!(tags_of(&one, "a.png").is_empty() && tags_of(&one, "b.png").is_empty());
    assert_eq!(tags_of(&two, "c.png"), ["person"]);
    {
        let panes = ui.ctx.panes.borrow();
        assert!(panes.active().tag.is_none() && panes.active().dir == one, "the view went back to its folder");
    }
    assert!(zyme_settings::tags::keys(&store.read().expect("settings")).is_empty(), "its key went with it");
    assert_eq!(made(&store), serde_json::Value::Null);
    assert_eq!(sidebar(&ui), [row("person", "1", "")], "still on the picture it couldn't be taken off");
    fs::remove_dir_all(&blocker).expect("out of the way");
    ui.ctx.with(|panes| panes.ask_delete_tag("person"));
    assert_eq!(ui.app.get_asking(), "Delete the tag person? 1 picture has it.");
    ui.app.invoke_ask_confirmed();
    assert_eq!(status(&ui), "person deleted, taken off 1 picture");
    assert!(sidebar(&ui).is_empty());
    assert!(!one.join(zyme_filing::tags::FILE).exists());
    assert!(tags_of(&two, "c.png").is_empty());

    // A made tag no picture has, from the list's foot: deleted, and gone
    // from the list.
    ui.click("New tag…");
    assert_eq!(ui.app.get_prompt(), "new tag");
    ui.app.invoke_prompt_accepted("empty".into());
    assert_eq!(sidebar(&ui), [row("empty", "0", "")]);
    ui.ctx.with(|panes| panes.ask_delete_tag("empty"));
    assert_eq!(ui.app.get_asking(), "Delete the tag empty? No picture has it.");
    ui.app.invoke_ask_confirmed();
    assert_eq!(status(&ui), "empty deleted");
    assert!(sidebar(&ui).is_empty());
}

/// [543]: a wired folder that's gone is listed under ELSEWHERE as missing,
/// dimmed; clicking it opens nothing, and the inspector says which apps
/// use it, with Unlink, which takes it out of their entries.
#[test]
fn a_missing_folder_is_marked_in_elsewhere_and_can_be_unlinked() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new("io-missing", &[], &["home/Zyme/pics", "home/Desktop/refs"]);
    let home = scratch.0.join("home");
    let zyme = home.join("Zyme");
    let refs = home.join("Desktop/refs");
    let (ui, config) = io_window(&zyme, &home, &scratch.0);
    config.join("promise", true).0.set_input(refs.clone()).expect("set");
    assert!(ui.ctx.panes.borrow_mut().follow_disk());
    ui.ctx.act(|b| _ = b.open_dir(&zyme, true));
    let gone = |ui: &Window| -> Vec<(String, bool)> {
        ui.app.get_elsewhere().iter().map(|place| (place.name.to_string(), place.gone)).collect()
    };
    assert_eq!(gone(&ui), [("Brushes".to_owned(), false), ("refs".to_owned(), false), ("Promise".to_owned(), false)]);

    // Trashed: still listed, marked missing, and nothing makes it again.
    fs::remove_dir_all(&refs).expect("trashed");
    ui.ctx.with(|_| {});
    assert_eq!(gone(&ui)[1], ("refs".to_owned(), true));
    assert!(!ui.app.get_info_missing());

    // Clicked: no error and no move; the row is selected and the
    // inspector shows its apps.
    ui.app.invoke_go_elsewhere(1);
    assert_eq!(ui.app.get_error(), "");
    assert_eq!(ui.ctx.panes.borrow().active().dir, zyme, "nothing is opened");
    assert!(ui.app.get_elsewhere().row_data(1).is_some_and(|place| place.current));
    assert!(ui.app.get_info_shown());
    assert!(ui.app.get_info_missing());
    assert_eq!(ui.app.get_info_here(), "refs");
    assert_eq!(ui.app.get_info_inputs(), "Input for Promise");
    assert!(!refs.exists());

    // Unlink: Promise's input is taken out, and the row goes.
    ui.app.invoke_unlink_missing();
    assert_eq!(ui.app.get_error(), "");
    let entries = config.read().expect("read");
    assert_eq!(entries["promise"].input, None);
    assert_eq!(entries["promise"].output, Some(home.join("Promise")), "the output is let be");
    assert!(!ui.app.get_info_missing());
    assert_eq!(gone(&ui).len(), 2);
}

/// An empty folder's content area has the folder menu, wherever in it the
/// right-click lands (the centre is on "Empty."), in both views and in
/// either pane, the Desktop folder too.
#[test]
fn a_right_click_in_an_empty_folder_offers_new_folder() {
    i_slint_backend_testing::init_no_event_loop();
    let scratch = Scratch::new("empty-menu", &[], &["left", "Desktop"]);
    let ui = Window::new(browser_at(&scratch.0.join("left"), Vec::new()));
    ui.ctx.with(|panes| panes.add_pane(&Location::Folder(scratch.0.join("Desktop"))));
    for grid in [true, false] {
        ui.app.invoke_view_changed(grid);
        for pane in ["pane 1", "pane 2"] {
            let element = ElementHandle::find_by_accessible_label(&ui.app, pane).next().expect(pane);
            let (at, size) = (element.absolute_position(), element.size());
            let (cx, cy) = (at.x + size.width / 2.0, at.y + size.height / 2.0);
            // Below the header and, in the list, the column heads.
            let top = at.y + 80.0;
            for (x, y) in [(cx, cy), (at.x + 3.0, top), (at.x + size.width - 3.0, at.y + size.height - 3.0)] {
                let position = LogicalPosition::new(x, y);
                ui.send(WindowEvent::PointerMoved { position });
                ui.send(WindowEvent::PointerPressed { position, button: PointerEventButton::Right });
                ui.send(WindowEvent::PointerReleased { position, button: PointerEventButton::Right });
                assert_eq!(shown(&ui, "New folder").0, 1, "grid {grid}, {pane}, at {x},{y}");
                ui.key(Key::Escape);
                assert_eq!(shown(&ui, "New folder").0, 0);
            }
        }
    }
}

/// A folder scrolled down and then emptied (its files trashed or moved) is
/// still the folder's empty space, all of it: the scroll can't stay past
/// the end.
#[test]
fn a_scrolled_folder_emptied_still_offers_new_folder() {
    i_slint_backend_testing::init_no_event_loop();
    let files: Vec<String> = (0..80).map(|n| format!("work/{n:02}.png")).collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    for grid in [true, false] {
        let scratch = Scratch::new("emptied-menu", &files, &["work"]);
        let work = scratch.0.join("work");
        let ui = Window::new(browser_at(&work, Vec::new()));
        ui.app.invoke_view_changed(grid);
        let pane = ElementHandle::find_by_accessible_label(&ui.app, "pane 1").next().expect("pane");
        let (at, size) = (pane.absolute_position(), pane.size());
        let x = at.x + size.width / 2.0;
        let wheel_at = LogicalPosition::new(x, at.y + size.height / 2.0);
        for _ in 0..40 {
            ui.send(WindowEvent::PointerScrolled { position: wheel_at, delta_x: 0.0, delta_y: -200.0 });
            slint::platform::update_timers_and_animations();
        }
        for file in &files {
            fs::remove_file(scratch.0.join(file)).expect("removed");
        }
        ui.ctx.act(|b| b.reload(None));
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
        for part in [0.25, 0.5, 0.75, 0.97] {
            let position = LogicalPosition::new(x, at.y + size.height * part);
            ui.send(WindowEvent::PointerMoved { position });
            ui.send(WindowEvent::PointerPressed { position, button: PointerEventButton::Right });
            ui.send(WindowEvent::PointerReleased { position, button: PointerEventButton::Right });
            assert_eq!(shown(&ui, "New folder").0, 1, "grid {grid}, {part} down");
            ui.key(Key::Escape);
        }
    }
}
