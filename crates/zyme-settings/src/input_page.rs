//! The Input page ([148], Linux only): the keyboard's layout (a searchable
//! list of XKB's, then the chosen one's variants) and repeat, the pointer's
//! speed and natural scrolling, and, only where there's a touchpad, its
//! tap-to-click and natural scrolling.
//!
//! Each change is written to `settings.json`'s `"input"` area at once
//! (`zyme_settings::input`), read afresh so a hand edit isn't lost; the
//! session makes `[input]` from it and Wayfire reloads. The layouts
//! (`evdev.lst`) and whether there's a touchpad (`/proc/bus/input/devices`)
//! are read once, off the UI thread.

use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use slint::{ComponentHandle, ModelRc, VecModel};
use zyme_settings::Store;
use zyme_settings::input::{AREA, INPUT_DEVICES, Input, Layout, RULES, has_touchpad, parse_layouts, search};

use crate::{App, LayoutRow};

/// What the page shows.
#[derive(Debug, Default)]
pub struct Page {
    store: Option<Store>,
    pub input: Input,
    /// XKB's layouts, once read; empty until then or if there's no list.
    pub layouts: Vec<Layout>,
    /// What's typed in the layout search.
    pub query: String,
    pub touchpad: bool,
    /// A change that couldn't be written; "" for none.
    pub notice: String,
}

impl Page {
    /// The input settings as stored (the defaults with no store, or one
    /// that can't be read).
    pub fn new(store: Option<Store>) -> Page {
        let input = store.as_ref().and_then(|store| store.read().ok()).map(|s| s.area(AREA)).unwrap_or_default();
        Page { store, input, ..Page::default() }
    }

    /// The layouts and the touchpad, read.
    pub fn load(&mut self, layouts: Vec<Layout>, touchpad: bool) {
        self.layouts = layouts;
        self.touchpad = touchpad;
    }

    /// Changes the stored input settings: read afresh, `change` applied,
    /// written back. Without a store only the page changes.
    fn edit(&mut self, change: impl Fn(&mut Input)) -> io::Result<()> {
        let Some(store) = &self.store else {
            change(&mut self.input);
            return Ok(());
        };
        let mut written = None;
        let result = store.change(|settings| {
            let mut input: Input = settings.area(AREA);
            change(&mut input);
            if settings.set_area(AREA, &input).is_ok() {
                written = Some(input);
            }
        });
        match result {
            Ok(_) => {
                if let Some(input) = written {
                    self.input = input;
                }
                self.notice.clear();
                Ok(())
            }
            Err(err) => {
                self.notice = format!("Couldn't save the input settings: {err}");
                Err(err)
            }
        }
    }

    /// A layout from the list; a name XKB doesn't list changes nothing.
    pub fn layout(&mut self, name: &str) -> io::Result<()> {
        if !self.layouts.iter().any(|layout| layout.name == name) {
            return Ok(());
        }
        self.edit(|input| input.choose_layout(name))
    }

    /// One of the chosen layout's variants, or "" for its plain form.
    pub fn variant(&mut self, name: &str) -> io::Result<()> {
        let known = name.is_empty() || self.current().is_some_and(|l| l.variants.iter().any(|v| v.name == name));
        if !known {
            return Ok(());
        }
        let layout = self.input.layout().to_owned();
        self.edit(|input| {
            input.layout = Some(layout.clone());
            input.variant = Some(name.to_owned());
        })
    }

    pub fn repeat_delay(&mut self, ms: u32) -> io::Result<()> {
        self.edit(|input| input.repeat_delay = Some(ms))
    }

    pub fn repeat_rate(&mut self, rate: u32) -> io::Result<()> {
        self.edit(|input| input.repeat_rate = Some(rate))
    }

    pub fn pointer_speed(&mut self, speed: f64) -> io::Result<()> {
        self.edit(|input| input.pointer_speed = Some(speed.clamp(-1.0, 1.0)))
    }

    /// "mouse", "tap" or "touchpad" (its natural scrolling) on or off.
    pub fn toggle(&mut self, what: &str, on: bool) -> io::Result<()> {
        match what {
            "mouse" => self.edit(|input| input.natural_scroll = Some(on)),
            "tap" => self.edit(|input| input.tap_to_click = Some(on)),
            "touchpad" => self.edit(|input| input.touchpad_natural_scroll = Some(on)),
            _ => Ok(()),
        }
    }

    /// The chosen layout, as XKB lists it.
    pub fn current(&self) -> Option<&Layout> {
        self.layouts.iter().find(|layout| layout.name == self.input.layout())
    }

    /// "English (UK) · gb", or the bare name for one XKB doesn't list.
    pub fn layout_label(&self) -> String {
        let name = self.input.layout();
        let layout = self.current().map_or_else(|| name.to_owned(), |l| format!("{} · {}", l.description, l.name));
        match self.current().and_then(|l| l.variants.iter().find(|v| v.name == self.input.variant())) {
            Some(variant) => format!("{layout}, {}", variant.description),
            None => layout,
        }
    }

    /// The layouts the search finds.
    pub fn found(&self) -> Vec<LayoutRow> {
        let chosen = self.input.layout();
        search(&self.layouts, &self.query)
            .into_iter()
            .map(|layout| LayoutRow {
                name: layout.name.as_str().into(),
                description: layout.description.as_str().into(),
                chosen: layout.name == chosen,
            })
            .collect()
    }

    /// The chosen layout's variants, its plain form first.
    pub fn variants(&self) -> Vec<LayoutRow> {
        let Some(layout) = self.current() else { return Vec::new() };
        let chosen = self.input.variant();
        let plain =
            LayoutRow { name: "".into(), description: layout.description.as_str().into(), chosen: chosen.is_empty() };
        std::iter::once(plain)
            .chain(layout.variants.iter().map(|variant| LayoutRow {
                name: variant.name.as_str().into(),
                description: variant.description.as_str().into(),
                chosen: variant.name == chosen,
            }))
            .collect()
    }
}

/// XKB's layouts and whether there's a touchpad.
type Read = (Vec<Layout>, bool);

/// XKB's layouts and whether there's a touchpad, as the system has them.
pub fn read() -> Read {
    let layouts = std::fs::read_to_string(RULES).map(|text| parse_layouts(&text)).unwrap_or_default();
    let touchpad = std::fs::read_to_string(INPUT_DEVICES).is_ok_and(|text| has_touchpad(&text));
    (layouts, touchpad)
}

/// Puts the page's state into the window.
pub fn show(app: &App, page: &Page) {
    let input = &page.input;
    app.set_input_layout(page.layout_label().into());
    app.set_input_layouts(ModelRc::new(VecModel::from(page.found())));
    app.set_input_variants(ModelRc::new(VecModel::from(page.variants())));
    app.set_input_layouts_read(!page.layouts.is_empty());
    app.set_repeat_delay(input.repeat_delay() as f32);
    app.set_repeat_rate(input.repeat_rate() as f32);
    app.set_pointer_speed((input.pointer_speed() * 100.0).round() as f32);
    app.set_mouse_natural(input.natural_scroll());
    app.set_touchpad(page.touchpad);
    app.set_tap_to_click(input.tap_to_click());
    app.set_touchpad_natural(input.touchpad_natural_scroll());
    app.set_input_notice(page.notice.as_str().into());
}

/// Reads the layouts and the touchpad on a thread, then shows them.
pub fn read_in_background(app: &App, page: Rc<RefCell<Page>>) {
    let slot: Arc<Mutex<Option<Read>>> = Arc::default();
    app.on_input_read({
        let weak = app.as_weak();
        let slot = Arc::clone(&slot);
        move || {
            let Some(app) = weak.upgrade() else { return };
            let Some((layouts, touchpad)) = slot.lock().ok().and_then(|mut slot| slot.take()) else { return };
            let mut page = page.borrow_mut();
            page.load(layouts, touchpad);
            show(&app, &page);
        }
    });
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let read = read();
        if let Ok(mut slot) = slot.lock() {
            *slot = Some(read);
        }
        let _ = weak.upgrade_in_event_loop(|app| app.invoke_input_read());
    });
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
                eprintln!("zyme-settings: input: {err}");
            }
            show(&app, &page.borrow());
        }
    };
    let change = Rc::new(change);

    app.on_input_search({
        let change = Rc::clone(&change);
        move |query| {
            change(&|page| {
                page.query = query.to_string();
                Ok(())
            })
        }
    });
    app.on_input_layout_chosen({
        let change = Rc::clone(&change);
        move |name| change(&|page| page.layout(&name))
    });
    app.on_input_variant_chosen({
        let change = Rc::clone(&change);
        move |name| change(&|page| page.variant(&name))
    });
    app.on_input_repeat_delay({
        let change = Rc::clone(&change);
        move |ms| change(&|page| page.repeat_delay(ms.round().max(0.0) as u32))
    });
    app.on_input_repeat_rate({
        let change = Rc::clone(&change);
        move |rate| change(&|page| page.repeat_rate(rate.round().max(0.0) as u32))
    });
    app.on_input_pointer_speed({
        let change = Rc::clone(&change);
        move |percent| change(&|page| page.pointer_speed(f64::from(percent) / 100.0))
    });
    app.on_input_toggle({
        let change = Rc::clone(&change);
        move |what, on| change(&|page| page.toggle(&what, on))
    });
}
