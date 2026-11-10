//! The Windows & keys page ([148], Linux only): the session's key binds in a
//! table (the start menu, on Ctrl+Space and Super alone, closing a window,
//! Alt+Tab, snapping, launching Files, the terminal and Z, and going to or
//! taking a window to each of the five workspaces), each changed by clicking
//! it and pressing the new combo, with Restore defaults; and where new
//! windows open. The page scrolls.
//!
//! A combo another session bind has is refused and named; one that would
//! take a key from typing (no Super, Ctrl or Alt) is refused; a bare Ctrl
//! one (the keys apps use) is taken with a warning. Each change is written
//! to `settings.json`'s `"keys"` area (`zyme_settings::keys`) at once, read
//! afresh first; the session writes the binds where Wayfire reads them and
//! Wayfire reloads.

use std::cell::RefCell;
use std::io;
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, VecModel};
use zyme_settings::Store;
use zyme_settings::keys::{AREA, BINDS, Keys, Placement, Pressed, bind, pressed};

use crate::{App, BindRow};

/// What the page shows.
#[derive(Debug, Default)]
pub struct Page {
    store: Option<Store>,
    pub keys: Keys,
    /// The bind waiting for a combo, by id.
    pub capturing: Option<&'static str>,
    /// Why a combo was refused, a warning about one taken, or a change that
    /// couldn't be written; "" for none.
    pub notice: String,
}

impl Page {
    /// The binds as stored (the base's with no store, or one that can't be
    /// read).
    pub fn new(store: Option<Store>) -> Page {
        let keys = store.as_ref().and_then(|store| store.read().ok()).map(|s| s.area(AREA)).unwrap_or_default();
        Page { store, keys, ..Page::default() }
    }

    /// Changes the stored area: read afresh, `change` applied, written back.
    /// Without a store only the page changes.
    fn edit(&mut self, change: impl Fn(&mut Keys)) -> io::Result<()> {
        let Some(store) = &self.store else {
            change(&mut self.keys);
            return Ok(());
        };
        let mut written = None;
        let result = store.change(|settings| {
            let mut keys: Keys = settings.area(AREA);
            change(&mut keys);
            if settings.set_area(AREA, &keys).is_ok() {
                written = Some(keys);
            }
        });
        match result {
            Ok(_) => {
                if let Some(keys) = written {
                    self.keys = keys;
                }
                Ok(())
            }
            Err(err) => {
                self.notice = format!("Couldn't save the keys: {err}");
                Err(err)
            }
        }
    }

    /// Waits for a combo for the bind `id`.
    pub fn capture(&mut self, id: &str) {
        self.capturing = bind(id).map(|bind| bind.id);
        self.notice.clear();
    }

    /// Stops waiting, nothing changed.
    pub fn cancel(&mut self) {
        self.capturing = None;
    }

    /// A key pressed while waiting (Slint's text and modifiers, Meta being
    /// Super). Esc alone stops; a modifier alone waits on; a combo is
    /// checked, then written or refused.
    pub fn pressed(&mut self, text: &str, ctrl: bool, alt: bool, shift: bool, meta: bool) -> io::Result<()> {
        let Some(id) = self.capturing else { return Ok(()) };
        let combo = match pressed(text, ctrl, alt, shift, meta) {
            Pressed::Modifier => return Ok(()),
            Pressed::Cancel => {
                self.capturing = None;
                return Ok(());
            }
            Pressed::Unbindable => {
                self.notice = "Settings can't bind that key. Try a letter, a digit or a function key.".to_owned();
                return Ok(());
            }
            Pressed::Combo(combo) => combo,
        };
        self.capturing = None;
        match self.keys.check(id, &combo) {
            Err(why) => {
                self.notice = why;
                Ok(())
            }
            Ok(warning) => {
                self.notice = warning.unwrap_or_default();
                self.edit(|keys| keys.set(id, &combo))
            }
        }
    }

    /// Every bind back to the base's.
    pub fn restore(&mut self) -> io::Result<()> {
        self.capturing = None;
        self.notice.clear();
        self.edit(Keys::restore)
    }

    pub fn placement(&mut self, name: &str) -> io::Result<()> {
        let Some(placement) = Placement::named(name) else { return Ok(()) };
        self.edit(|keys| keys.placement = Some(placement))
    }

    /// The table's rows.
    pub fn rows(&self) -> Vec<BindRow> {
        BINDS
            .iter()
            .map(|bind| BindRow {
                id: bind.id.into(),
                name: bind.name.into(),
                combo: self.keys.combo(bind).label().into(),
                changed: self.keys.binds.contains_key(bind.id),
            })
            .collect()
    }
}

/// Puts the page's state into the window.
pub fn show(app: &App, page: &Page) {
    app.set_binds(ModelRc::new(VecModel::from(page.rows())));
    app.set_capturing(page.capturing.unwrap_or_default().into());
    app.set_keys_notice(page.notice.as_str().into());
    app.set_keys_changed(!page.keys.binds.is_empty());
    app.set_placement(page.keys.placement.unwrap_or_default().name().into());
}

/// Wires the page's callbacks to `page`.
pub fn attach(app: &App, page: Rc<RefCell<Page>>) {
    show(app, &page.borrow());
    let change = {
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        move |edit: &dyn Fn(&mut Page) -> io::Result<()>| {
            let Some(app) = weak.upgrade() else { return };
            if let Err(err) = edit(&mut page.borrow_mut()) {
                eprintln!("zyme-settings: keys: {err}");
            }
            show(&app, &page.borrow());
        }
    };
    let change = Rc::new(change);

    app.on_keys_capture({
        let change = Rc::clone(&change);
        move |id| {
            change(&|page| {
                page.capture(&id);
                Ok(())
            })
        }
    });
    app.on_keys_cancel({
        let change = Rc::clone(&change);
        move || {
            change(&|page| {
                page.cancel();
                Ok(())
            })
        }
    });
    app.on_keys_pressed({
        let change = Rc::clone(&change);
        move |text, ctrl, alt, shift, meta| change(&|page| page.pressed(&text, ctrl, alt, shift, meta))
    });
    app.on_keys_restore({
        let change = Rc::clone(&change);
        move || change(&Page::restore)
    });
    app.on_keys_placement({
        let change = Rc::clone(&change);
        move |name| change(&|page| page.placement(&name))
    });
}
