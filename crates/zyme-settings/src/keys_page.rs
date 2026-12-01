//! The Windows & keys page ([148], Linux only): the session's key binds in a
//! table (the start menu, on Super+Space, closing a window,
//! Alt+Tab, snapping, launching each app in the start menu but Hello
//! ([361]), and going to or
//! taking a window to each of the five workspaces), each changed by clicking
//! it and pressing the new combo, with Restore defaults; the mode, Floating
//! or Tiled ([355]), shown only while Tiled is offered (off for 1.0,
//! [466]: `zyme_settings::mode`); and where new windows open. The page
//! scrolls.
//!
//! A combo another session bind has is refused and named; one that would
//! take a key from typing (no Super, Ctrl or Alt) is refused; a bare Ctrl
//! one (the keys apps use) is taken with a warning. Each change is written
//! to `settings.json`'s `"keys"` area (`zyme_settings::keys`) at once, read
//! afresh first; the session writes the binds where Wayfire reads them and
//! Wayfire reloads. The mode is written to the `"mode"` area
//! (`zyme_settings::mode`), the one Hello's welcome writes: the session
//! loads or unloads Wayfire's tiling and tiles or floats the open windows at
//! once.

use std::cell::RefCell;
use std::io;
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, VecModel};
use zyme_settings::Store;
use zyme_settings::keys::{AREA, BINDS, Keys, Placement, Pressed, bind, pressed};
use zyme_settings::mode::{self, Mode, Preset};

use crate::{App, BindRow};

/// What the page shows.
#[derive(Debug, Default)]
pub struct Page {
    store: Option<Store>,
    pub keys: Keys,
    /// Floating or Tiled, as in effect (Floating while Tiled isn't
    /// offered, whatever is stored).
    pub mode: Preset,
    /// Whether Tiled is offered ([466]): the MODE row shows only then.
    pub tiled_offered: bool,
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
        let settings = store.as_ref().and_then(|store| store.read().ok()).unwrap_or_default();
        let mode = Mode::read(&settings);
        Page {
            keys: settings.area(AREA),
            mode: mode.preset(),
            tiled_offered: mode.offer_tiled,
            store,
            ..Page::default()
        }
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

    /// Floating or Tiled, by its word; another word, or Tiled while it
    /// isn't offered, changes nothing. Read afresh and written back at
    /// once, as the binds are.
    pub fn mode(&mut self, name: &str) -> io::Result<()> {
        let Some(preset) = Preset::named(name) else { return Ok(()) };
        let Some(store) = &self.store else {
            if self.tiled_offered || preset == Preset::Floating {
                self.mode = preset;
            }
            return Ok(());
        };
        let mut now = None;
        let result = store.change(|settings| {
            let mut stored = Mode::read(settings);
            if stored.offered().contains(&preset) {
                stored.preset = Some(preset);
                if let Err(err) = settings.set_area(mode::AREA, &stored) {
                    eprintln!("zyme-settings: mode: {err}");
                }
            }
            now = Some(stored);
        });
        match result {
            Ok(_) => {
                if let Some(stored) = now {
                    self.mode = stored.preset();
                    self.tiled_offered = stored.offer_tiled;
                }
                Ok(())
            }
            Err(err) => {
                self.notice = format!("Couldn't save the mode: {err}");
                Err(err)
            }
        }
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
    app.set_mode(page.mode.name().into());
    app.set_tiled_offered(page.tiled_offered);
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
    app.on_keys_mode({
        let change = Rc::clone(&change);
        move |name| change(&|page| page.mode(&name))
    });
}
