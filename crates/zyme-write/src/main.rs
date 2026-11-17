//! Write: Zyme's plain-text editor ([260]). Plain UTF-8, several files in
//! one window as tabs, in the desktop language rather than a restyled
//! toolkit's. `zyme-write [FILE]…` opens each file in a tab.
//!
//! Rust keeps the files ([`tabs::Tabs`], each a [`doc::Doc`]); the window
//! draws a page per tab and reports each edit. The window's rows follow the
//! tabs by id ([`sync_rows`]), so a tab's page, with its undo, caret and
//! scroll, lives as long as the tab does.

mod doc;
mod tabs;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::doc::Doc;
use crate::tabs::{Step, Tabs};

slint::include_modules!();

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("zyme-write: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let _write = start(&app, &paths);
    app.run()
}

/// Write's state: the tabs, the window's rows for them, and the status line.
struct Write {
    tabs: Tabs,
    rows: Rc<VecModel<TabRow>>,
    status: String,
}

type Shared = Rc<RefCell<Write>>;

/// Hooks the window to Write and opens `paths`, each in a tab.
fn start(app: &App, paths: &[PathBuf]) -> Shared {
    let rows = Rc::new(VecModel::default());
    app.set_tabs(ModelRc::from(Rc::clone(&rows)));
    let mut write = Write { tabs: Tabs::new(), rows, status: String::new() };
    for path in paths {
        if let Err(why) = write.tabs.open_or_create(path) {
            let said = format!("{} wasn't opened: {why}.", path.display());
            eprintln!("zyme-write: {said}");
            write.status = said;
        }
    }
    let shared = Rc::new(RefCell::new(write));
    wire(app, &shared);
    show(app, &shared.borrow());
    shared
}

/// The window brought up to date with the tabs.
fn show(app: &App, write: &Write) {
    sync_rows(&write.rows, &write.tabs.docs);
    app.set_current(i32::try_from(write.tabs.current).unwrap_or(0));
    app.set_status(write.status.as_str().into());
    let doc = write.tabs.doc();
    let format =
        format!("UTF-8{} · {}", if doc.format.bom { " BOM" } else { "" }, if doc.format.crlf { "CRLF" } else { "LF" });
    app.set_format(format.into());
}

/// A tab's row as the window first draws it.
fn row(doc: &Doc) -> TabRow {
    TabRow {
        id: doc.id,
        name: doc.name().into(),
        path: doc.path.as_deref().map(|path| path.display().to_string()).unwrap_or_default().into(),
        changed: doc.changed(),
        text: doc.text.clone(),
    }
}

/// Brings the rows into line with the tabs, by id: a row whose tab has gone
/// is removed, a new tab's row inserted, and a kept one only renamed or
/// re-marked, never replaced, so its page (undo, caret, scroll) stays.
fn sync_rows(rows: &VecModel<TabRow>, docs: &[Doc]) {
    for (at, doc) in docs.iter().enumerate() {
        loop {
            match rows.row_data(at) {
                Some(old) if old.id == doc.id => {
                    // The text the page started with stays: the page owns it.
                    let new = TabRow { text: old.text.clone(), ..row(doc) };
                    if new != old {
                        rows.set_row_data(at, new);
                    }
                    break;
                }
                Some(old) if !docs.iter().any(|doc| doc.id == old.id) => {
                    rows.remove(at);
                }
                _ => {
                    rows.insert(at, row(doc));
                    break;
                }
            }
        }
    }
    while rows.row_count() > docs.len() {
        rows.remove(docs.len());
    }
}

fn wire(app: &App, shared: &Shared) {
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_edited(move |id, text| {
            let Some(app) = weak.upgrade() else { return };
            let mut write = shared.borrow_mut();
            let Some(doc) = write.tabs.by_id(id) else { return };
            let was = doc.changed();
            doc.text = text;
            // Only the mark is the window's business; the page has the text.
            if doc.changed() != was {
                show(&app, &write);
            }
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_menu_chosen(move |id| {
            let Some(app) = weak.upgrade() else { return };
            chosen(&app, &shared, &id);
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_tab_chosen(move |at| {
            let Some(app) = weak.upgrade() else { return };
            let mut write = shared.borrow_mut();
            write.tabs.select(usize::try_from(at).unwrap_or(usize::MAX));
            show(&app, &write);
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_tab_closed(move |at| {
            let Some(app) = weak.upgrade() else { return };
            close_tab(&app, &shared, usize::try_from(at).unwrap_or(usize::MAX));
        });
    }
    wire_closing(app, shared);
}

/// A menu item, or its key.
fn chosen(app: &App, shared: &Shared, id: &str) {
    match id {
        "file.new" => {
            let mut write = shared.borrow_mut();
            write.tabs.add_untitled();
            show(app, &write);
        }
        "file.open" => open_picked(app, shared),
        "file.save" | "file.save-as" => {
            let current = shared.borrow().tabs.doc().id;
            save(app, shared, current, id == "file.save-as", |_, _, _| ());
        }
        "file.close" => {
            let current = shared.borrow().tabs.current;
            close_tab(app, shared, current);
        }
        "tab.next" | "tab.previous" => {
            let mut write = shared.borrow_mut();
            write.tabs.cycle(id == "tab.previous");
            show(app, &write);
        }
        _ => {}
    }
}

/// Opens `path` in a tab, or says why not.
fn open(app: &App, shared: &Shared, path: &Path) {
    let mut write = shared.borrow_mut();
    let said = match write.tabs.open(path) {
        Ok(()) => String::new(),
        Err(why) => format!("{} wasn't opened: {why}.", file_name(path)),
    };
    write.status = said;
    show(app, &write);
}

/// File ▸ Open…: Files' picker, any file; the UI runs on meanwhile.
fn open_picked(app: &App, shared: &Shared) {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    let picking = slint::spawn_local(async move {
        let Some(path) = zyme_app::pick_file("Open", "Text", &[]).await else { return };
        let Some(app) = weak.upgrade() else { return };
        open(&app, &shared, &path);
    });
    if let Err(err) = picking {
        eprintln!("zyme-write: couldn't ask for a file: {err}");
    }
}

/// Saves tab `id`, where it's saved or, for an untitled one or Save as…,
/// where Files' save picker says; `then` hears whether it was.
fn save(app: &App, shared: &Shared, id: i32, ask_where: bool, then: impl FnOnce(&App, &Shared, bool) + 'static) {
    let path = {
        let mut write = shared.borrow_mut();
        let Some(doc) = write.tabs.by_id(id) else { return };
        doc.path.clone()
    };
    match path {
        Some(path) if !ask_where => {
            let saved = write_to(app, shared, id, &path);
            then(app, shared, saved);
        }
        _ => {
            // An untitled file is offered as a .txt in Pictures' place; a
            // saved one as itself.
            let suggested = path.unwrap_or_else(|| PathBuf::from("untitled.txt"));
            let (weak, shared) = (app.as_weak(), Rc::clone(shared));
            let asking = slint::spawn_local(async move {
                let picked = zyme_app::save_file("Save as", &suggested).await;
                let Some(app) = weak.upgrade() else { return };
                let saved = picked.is_some_and(|path| write_to(&app, &shared, id, &path));
                then(&app, &shared, saved);
            });
            if let Err(err) = asking {
                eprintln!("zyme-write: couldn't ask where to save: {err}");
            }
        }
    }
}

/// Writes tab `id` to `path` and says so; true when it was written.
fn write_to(app: &App, shared: &Shared, id: i32, path: &Path) -> bool {
    let mut write = shared.borrow_mut();
    let Some(doc) = write.tabs.by_id(id) else { return false };
    let (saved, said) = match doc.save_to(path) {
        Ok(()) => (true, format!("Saved {}.", file_name(path))),
        Err(err) => (false, format!("{} wasn't saved: {err}.", file_name(path))),
    };
    write.status = said;
    show(app, &write);
    saved
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// Ctrl+W or a tab's ×: a changed tab opens the close sheet.
fn close_tab(app: &App, shared: &Shared, at: usize) {
    let step = shared.borrow_mut().tabs.close_tab(at);
    went(app, shared, step);
}

/// Where a close has got to, shown: the sheet asking about the next tab,
/// or the window let go.
fn went(app: &App, shared: &Shared, step: Step) {
    show(app, &shared.borrow());
    match step {
        Step::Ask => app.set_closing_open(true),
        Step::Closed => app.invoke_refocus(),
        Step::Quit => {
            if let Err(err) = app.hide() {
                eprintln!("zyme-write: couldn't close: {err}");
            }
        }
    }
}

/// Closing the window (its close button, or the session's Power off and
/// Restart asking every window to close, `core/shell.md`): with nothing
/// changed it just closes; otherwise it stays and each changed tab is asked
/// about in turn through the close sheet ([`tabs`]).
fn wire_closing(app: &App, shared: &Shared) {
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.window().on_close_requested(move || {
            let Some(app) = weak.upgrade() else { return slint::CloseRequestResponse::HideWindow };
            let step = shared.borrow_mut().tabs.close_window();
            if step == Step::Quit {
                return slint::CloseRequestResponse::HideWindow;
            }
            went(&app, &shared, step);
            slint::CloseRequestResponse::KeepWindowShown
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_closing_save(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(id) = ({
                let write = shared.borrow();
                write.tabs.asking.and_then(|at| write.tabs.docs.get(at)).map(|doc| doc.id)
            }) else {
                return;
            };
            save(&app, &shared, id, false, |app, shared, saved| {
                let step = {
                    let mut write = shared.borrow_mut();
                    if saved {
                        write.tabs.answered()
                    } else {
                        // Not saved (the picker cancelled, or the write
                        // failed): the tab stays, and so does the window.
                        write.tabs.cancel();
                        Step::Closed
                    }
                };
                went(app, shared, step);
            });
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_closing_discard(move || {
            let Some(app) = weak.upgrade() else { return };
            let step = shared.borrow_mut().tabs.answered();
            went(&app, &shared, step);
        });
    }
}

#[cfg(test)]
mod tests;
