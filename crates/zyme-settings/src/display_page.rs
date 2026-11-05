//! The Displays page ([145], Linux only): each connected output's mode,
//! scale and on/off, and with several, their arrangement and the primary
//! one.
//!
//! The outputs are read by running `wlr-randr --json` off the UI thread
//! (the app never talks to Wayland itself, `CONTEXT.md` §4.5). A change is
//! written to the `"displays"` area of `settings.json`; the session's
//! follower makes Wayfire's config again and Wayfire reloads it, so the
//! change applies within a moment and survives a restart. A risky change
//! (mode, scale, on/off, arrangement) starts a 15-second countdown
//! ([`Revert`]): Keep ends it, Revert or the count running out writes the
//! settings from before back.

use std::cell::RefCell;
use std::io;
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use zyme_settings::Store;
use zyme_settings::displays::{
    self, AREA, Displays, Mode, Output, OutputSetting, Position, Rect, auto_scale, logical_size, normalise,
    parse_wlr_randr, rate_label, snap,
};

use crate::{App, OutputRow, ZMenuItem};

/// How long a risky change waits for Keep.
pub const REVERT_AFTER: Duration = Duration::from_secs(15);

/// A risky change waiting to be kept: what to go back to, and since when.
/// A second change while one waits keeps the first's "before" (so Revert
/// goes back to what was last kept) and starts the count again.
#[derive(Debug)]
pub struct Revert<T> {
    pending: Option<(T, Instant)>,
}

impl<T> Default for Revert<T> {
    fn default() -> Revert<T> {
        Revert { pending: None }
    }
}

/// Where the countdown is.
#[derive(Debug, PartialEq)]
pub enum Tick<T> {
    /// Nothing waits.
    Idle,
    /// Whole seconds left, rounded up: 15 just after the change.
    Counting(u64),
    /// The time ran out: what to restore. Nothing waits any more.
    Expired(T),
}

impl<T> Revert<T> {
    /// A risky change was made; `previous` is how things were before it.
    pub fn changed(&mut self, previous: T, now: Instant) {
        match &mut self.pending {
            Some((_, started)) => *started = now,
            None => self.pending = Some((previous, now)),
        }
    }

    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Keep: the change stays. Returns whether anything waited.
    pub fn keep(&mut self) -> bool {
        self.pending.take().is_some()
    }

    /// Revert now: what to restore, if anything waited.
    pub fn cancel(&mut self) -> Option<T> {
        self.pending.take().map(|(previous, _)| previous)
    }

    /// Whole seconds left, rounded up, while a change waits; 0 once the
    /// time is up.
    pub fn left(&self, now: Instant) -> Option<u64> {
        let (_, started) = self.pending.as_ref()?;
        let left = REVERT_AFTER.saturating_sub(now.saturating_duration_since(*started));
        Some(left.as_secs() + u64::from(left.subsec_nanos() > 0))
    }

    /// Moves the countdown on: restores when the time is up.
    pub fn tick(&mut self, now: Instant) -> Tick<T> {
        match self.left(now) {
            None => Tick::Idle,
            Some(0) => self.cancel().map_or(Tick::Idle, Tick::Expired),
            Some(left) => Tick::Counting(left),
        }
    }
}

/// One change on the page, to the chosen output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edit {
    Resolution(u32, u32),
    Refresh(u32),
    /// `None` is Auto.
    Scale(Option<f64>),
    Enabled(bool),
    /// Dropped at (x, y) in logical pixels, edges lining up within `pull`.
    Moved {
        x: i32,
        y: i32,
        pull: i32,
    },
    Primary,
}

impl Edit {
    /// A menu's or button's id, as the page sends it.
    pub fn from_id(id: &str) -> Option<Edit> {
        if let Some(size) = id.strip_prefix("res:") {
            let (w, h) = size.split_once('x')?;
            return Some(Edit::Resolution(w.parse().ok()?, h.parse().ok()?));
        }
        if let Some(rate) = id.strip_prefix("hz:") {
            return Some(Edit::Refresh(rate.parse().ok()?));
        }
        if let Some(scale) = id.strip_prefix("scale:") {
            return if scale == "auto" {
                Some(Edit::Scale(None))
            } else {
                Some(Edit::Scale(Some(scale.parse().ok()?)))
            };
        }
        match id {
            "on" => Some(Edit::Enabled(true)),
            "off" => Some(Edit::Enabled(false)),
            "primary" => Some(Edit::Primary),
            _ => None,
        }
    }

    /// Whether it could leave the person without a usable screen, and so
    /// waits for Keep. Choosing the primary output can't.
    fn risky(&self) -> bool {
        !matches!(self, Edit::Primary)
    }
}

/// What the page shows, and the settings it writes.
#[derive(Debug)]
pub struct Page {
    store: Option<Store>,
    /// The outputs as `wlr-randr` reported them.
    pub outputs: Vec<Output>,
    /// The area as the page has it: what's written.
    pub model: Displays,
    /// The output the controls are for, by its place in `outputs`.
    pub selected: usize,
    pub revert: Revert<Displays>,
    /// "" once the outputs are in; else why not.
    pub status: String,
}

impl Page {
    pub fn new(store: Option<Store>) -> Page {
        Page {
            store,
            outputs: Vec::new(),
            model: Displays::default(),
            selected: 0,
            revert: Revert::default(),
            status: "Reading the displays…".to_owned(),
        }
    }

    /// The outputs are in (or couldn't be read). The model is the stored
    /// area with each connected output as it is now, so the first change
    /// writes the whole layout as seen, and a revert can always go back to
    /// it exactly.
    pub fn load(&mut self, outputs: Read) {
        let stored = self
            .store
            .as_ref()
            .and_then(|store| store.read().ok())
            .map(|settings| Displays::read(&settings))
            .unwrap_or_default();
        self.model = stored.clone();
        match outputs {
            Ok(outputs) if outputs.is_empty() => {
                self.status = "No displays found.".to_owned();
                self.outputs = outputs;
            }
            Ok(outputs) => {
                for output in &outputs {
                    self.model.outputs.insert(output.name.clone(), output.as_setting(stored.outputs.get(&output.name)));
                }
                self.status.clear();
                self.selected = outputs.iter().position(|o| o.enabled).unwrap_or(0);
                self.outputs = outputs;
            }
            Err(why) => {
                self.status = why;
                self.outputs.clear();
            }
        }
    }

    fn setting(&self, index: usize) -> Option<&OutputSetting> {
        self.model.outputs.get(&self.outputs.get(index)?.name)
    }

    /// The outputs that are on, as (index, place and size).
    fn layout(&self) -> Vec<(usize, Rect)> {
        self.outputs
            .iter()
            .enumerate()
            .filter_map(|(index, output)| {
                let setting = self.setting(index)?;
                if !setting.enabled {
                    return None;
                }
                let mode = setting.mode.or_else(|| output.preferred())?;
                let (w, h) = logical_size(mode, setting.scale, &output.transform);
                let at = setting.position.unwrap_or_default();
                Some((index, Rect { x: at.x, y: at.y, w, h }))
            })
            .collect()
    }

    /// The primary output's name: the stored one while it's connected and
    /// on, else the first that's on.
    pub fn primary(&self) -> Option<&str> {
        let on = |name: &str| self.model.outputs.get(name).is_some_and(|s| s.enabled);
        self.model
            .primary
            .as_deref()
            .filter(|name| self.outputs.iter().any(|o| o.name == *name) && on(name))
            .or_else(|| self.outputs.iter().map(|o| o.name.as_str()).find(|name| on(name)))
    }

    /// Makes a change to the chosen output and writes it. A risky change
    /// that changed something starts (or restarts) the countdown.
    pub fn edit(&mut self, edit: Edit, now: Instant) -> io::Result<()> {
        let index = self.selected;
        let Some(output) = self.outputs.get(index).cloned() else { return Ok(()) };
        let previous = self.model.clone();
        let on_count = self.layout().len();
        let others_right = self.layout().iter().filter(|(i, _)| *i != index).map(|(_, r)| r.x + r.w).max();
        let Some(setting) = self.model.outputs.get_mut(&output.name) else { return Ok(()) };
        let current = setting.mode.or_else(|| output.preferred());
        match edit {
            Edit::Resolution(w, h) => {
                let refresh = current.map_or(60_000, |m| m.refresh);
                let Some(mode) = output.mode_at(w, h, refresh) else { return Ok(()) };
                setting.mode = Some(mode);
                if setting.scale_auto {
                    setting.scale = auto_scale(&output, mode);
                }
            }
            Edit::Refresh(refresh) => {
                let Some(mode) = current else { return Ok(()) };
                if !output.rates(mode.width, mode.height).contains(&refresh) {
                    return Ok(());
                }
                setting.mode = Some(Mode { refresh, ..mode });
            }
            Edit::Scale(None) => {
                setting.scale_auto = true;
                setting.scale = current.map_or(1.0, |mode| auto_scale(&output, mode));
            }
            Edit::Scale(Some(scale)) => {
                if !displays::SCALES.iter().any(|s| (s - scale).abs() < 1e-6) {
                    return Ok(());
                }
                setting.scale_auto = false;
                setting.scale = scale;
            }
            Edit::Enabled(false) if setting.enabled && on_count <= 1 => return Ok(()),
            Edit::Enabled(enabled) => {
                if enabled && !setting.enabled {
                    // Back on beside the others, at the right.
                    setting.position = Some(Position { x: others_right.unwrap_or(0), y: 0 });
                    setting.mode = setting.mode.or_else(|| output.preferred());
                }
                setting.enabled = enabled;
            }
            Edit::Moved { x, y, pull } => {
                if !setting.enabled {
                    return Ok(());
                }
                let layout = self.layout();
                let rects: Vec<Rect> = layout.iter().map(|(_, r)| *r).collect();
                let Some(moving) = layout.iter().position(|(i, _)| *i == index) else { return Ok(()) };
                let (x, y) = snap(&rects, moving, x, y, pull);
                let mut positions: Vec<Position> = rects.iter().map(|r| Position { x: r.x, y: r.y }).collect();
                positions[moving] = Position { x, y };
                normalise(&mut positions);
                for ((i, _), position) in layout.iter().zip(positions) {
                    if let Some(s) = self.model.outputs.get_mut(&self.outputs[*i].name) {
                        s.position = Some(position);
                    }
                }
            }
            Edit::Primary => self.model.primary = Some(output.name.clone()),
        }
        if self.model == previous {
            return Ok(());
        }
        if let Err(err) = self.write() {
            self.model = previous;
            return Err(err);
        }
        if edit.risky() {
            self.revert.changed(previous, now);
        }
        Ok(())
    }

    /// Keep: the change stays as written.
    pub fn keep(&mut self) {
        self.revert.keep();
    }

    /// Revert now, writing back what was there before the change.
    pub fn cancel(&mut self) -> io::Result<()> {
        match self.revert.cancel() {
            Some(previous) => self.restore(previous),
            None => Ok(()),
        }
    }

    /// The countdown's seconds left, `None` when nothing waits; when it runs
    /// out, the settings from before are written back.
    pub fn tick(&mut self, now: Instant) -> io::Result<Option<u64>> {
        match self.revert.tick(now) {
            Tick::Idle => Ok(None),
            Tick::Counting(left) => Ok(Some(left)),
            Tick::Expired(previous) => self.restore(previous).map(|()| None),
        }
    }

    fn restore(&mut self, previous: Displays) -> io::Result<()> {
        self.model = previous;
        self.write()
    }

    fn write(&self) -> io::Result<()> {
        let Some(store) = &self.store else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no config folder"));
        };
        store.change(|settings| {
            // A struct of a map and an option always serialises.
            let _ = settings.set_area(AREA, &self.model);
        })?;
        Ok(())
    }

    /// The rows the page draws.
    pub fn rows(&self) -> Vec<OutputRow> {
        let layout = self.layout();
        let primary = self.primary();
        let last_on = layout.len() <= 1;
        self.outputs
            .iter()
            .enumerate()
            .map(|(index, output)| {
                let setting = self.setting(index).cloned().unwrap_or_default();
                let mode = setting.mode.or_else(|| output.preferred());
                let rect = layout.iter().find(|(i, _)| *i == index).map(|(_, r)| *r);
                OutputRow {
                    name: output.name.as_str().into(),
                    description: output.description.as_str().into(),
                    enabled: setting.enabled,
                    resolution: mode
                        .map_or_else(SharedString::default, |m| format!("{} × {}", m.width, m.height).into()),
                    refresh: mode.map_or_else(SharedString::default, |m| rate_label(m.refresh).into()),
                    scale_auto: setting.scale_auto,
                    scale: setting.scale as f32,
                    primary: primary == Some(output.name.as_str()),
                    last_on: setting.enabled && last_on,
                    x: rect.map_or(0.0, |r| r.x as f32),
                    y: rect.map_or(0.0, |r| r.y as f32),
                    w: rect.map_or(0.0, |r| r.w as f32),
                    h: rect.map_or(0.0, |r| r.h as f32),
                }
            })
            .collect()
    }

    /// The layout's size in logical pixels (at least 1 by 1), for the
    /// arrangement's scale.
    pub fn bounds(&self) -> (f32, f32) {
        let layout = self.layout();
        let w = layout.iter().map(|(_, r)| r.x + r.w).max().unwrap_or(1).max(1);
        let h = layout.iter().map(|(_, r)| r.y + r.h).max().unwrap_or(1).max(1);
        (w as f32, h as f32)
    }

    /// The chosen output's Resolution list, its preferred size marked.
    pub fn resolution_items(&self) -> Vec<ZMenuItem> {
        let Some(output) = self.outputs.get(self.selected) else { return Vec::new() };
        output
            .resolutions()
            .into_iter()
            .map(|(w, h, preferred)| {
                item(format!("res:{w}x{h}"), format!("{w} × {h}"), preferred.then_some("Preferred"))
            })
            .collect()
    }

    /// The chosen output's Refresh list, at its size now.
    pub fn refresh_items(&self) -> Vec<ZMenuItem> {
        let Some(output) = self.outputs.get(self.selected) else { return Vec::new() };
        let Some(mode) = self.setting(self.selected).and_then(|s| s.mode).or_else(|| output.preferred()) else {
            return Vec::new();
        };
        output
            .rates(mode.width, mode.height)
            .into_iter()
            .map(|r| item(format!("hz:{r}"), rate_label(r), None))
            .collect()
    }
}

fn item(id: String, label: String, hint: Option<&str>) -> ZMenuItem {
    ZMenuItem {
        id: id.into(),
        label: label.into(),
        shortcut: hint.unwrap_or_default().into(),
        enabled: true,
        separator: false,
        submenu: ModelRc::default(),
    }
}

/// What reading the outputs gives: them, or a line for the page saying why
/// not.
pub type Read = Result<Vec<Output>, String>;

/// The outputs now, from `wlr-randr --json`; a line for the page when they
/// can't be read.
pub fn read_outputs() -> Read {
    let output = Command::new("wlr-randr").arg("--json").output().map_err(|err| match err.kind() {
        io::ErrorKind::NotFound => "Can't read the displays: wlr-randr isn't installed.".to_owned(),
        _ => format!("Can't read the displays: wlr-randr: {err}."),
    })?;
    if !output.status.success() {
        let why = String::from_utf8_lossy(&output.stderr);
        let why = why.lines().next().unwrap_or("it failed").trim();
        return Err(format!("Can't read the displays: wlr-randr: {why}."));
    }
    parse_wlr_randr(&output.stdout).map_err(|err| format!("Can't read the displays: wlr-randr's list: {err}."))
}

/// Puts the page's state into the window.
pub fn show(app: &App, page: &Page) {
    app.set_outputs(ModelRc::new(VecModel::from(page.rows())));
    let (w, h) = page.bounds();
    app.set_layout_width(w);
    app.set_layout_height(h);
    app.set_display(i32::try_from(page.selected).unwrap_or(0));
    app.set_displays_status(page.status.as_str().into());
    app.set_resolution_items(ModelRc::new(VecModel::from(page.resolution_items())));
    app.set_refresh_items(ModelRc::new(VecModel::from(page.refresh_items())));
    let left = page.revert.left(Instant::now());
    app.set_display_pending(left.is_some());
    app.set_display_countdown(left.map_or(0, |left| i32::try_from(left).unwrap_or(0)));
    app.set_displays_notice(SharedString::default());
}

/// Shows the page after a change; a failed write as a notice above the
/// controls, until the next change.
fn report(app: &App, page: &Page, result: io::Result<()>) {
    show(app, page);
    if let Err(err) = result {
        eprintln!("zyme-settings: displays: {err}");
        app.set_displays_notice(format!("Couldn't save the display settings: {err}.").into());
    }
}

/// Reads the outputs off the UI thread and loads them into `page` when
/// they're in. `page` stays on the UI thread: the reader hands its result
/// over through `slot` and wakes the page with `displays-read`.
pub fn read_in_background(app: &App, page: Rc<RefCell<Page>>) {
    let slot: Arc<Mutex<Option<Read>>> = Arc::default();
    app.on_displays_read({
        let weak = app.as_weak();
        let slot = Arc::clone(&slot);
        move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(outputs) = slot.lock().ok().and_then(|mut slot| slot.take()) else { return };
            let mut page = page.borrow_mut();
            page.load(outputs);
            show(&app, &page);
        }
    });
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let outputs = read_outputs();
        if let Ok(mut slot) = slot.lock() {
            *slot = Some(outputs);
        }
        let _ = weak.upgrade_in_event_loop(|app| app.invoke_displays_read());
    });
}

/// Wires the page's callbacks, and the countdown's timer, to `page`.
pub fn attach(app: &App, page: Rc<RefCell<Page>>) {
    let timer = Rc::new(Timer::default());
    show(app, &page.borrow());

    let tick = {
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        let timer_weak = Rc::downgrade(&timer);
        move || {
            let Some(app) = weak.upgrade() else { return };
            let mut page = page.borrow_mut();
            match page.tick(Instant::now()) {
                Ok(Some(left)) => app.set_display_countdown(i32::try_from(left).unwrap_or(0)),
                Ok(None) => {
                    if let Some(timer) = timer_weak.upgrade() {
                        timer.stop();
                    }
                    show(&app, &page);
                }
                Err(err) => {
                    if let Some(timer) = timer_weak.upgrade() {
                        timer.stop();
                    }
                    report(&app, &page, Err(err));
                }
            }
        }
    };

    app.on_display_choose({
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        let timer = Rc::clone(&timer);
        let tick = tick.clone();
        move |id| {
            let (Some(app), Some(edit)) = (weak.upgrade(), Edit::from_id(&id)) else { return };
            let mut page = page.borrow_mut();
            let result = page.edit(edit, Instant::now());
            if page.revert.is_pending() && !timer.running() {
                timer.start(TimerMode::Repeated, Duration::from_millis(250), tick.clone());
            }
            report(&app, &page, result);
        }
    });

    app.on_display_moved({
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        let timer = Rc::clone(&timer);
        let tick = tick.clone();
        move |index, x, y, pull| {
            let Some(app) = weak.upgrade() else { return };
            let mut page = page.borrow_mut();
            page.selected = usize::try_from(index).unwrap_or(0);
            let edit = Edit::Moved { x: x.round() as i32, y: y.round() as i32, pull: pull.round().max(1.0) as i32 };
            let result = page.edit(edit, Instant::now());
            if page.revert.is_pending() && !timer.running() {
                timer.start(TimerMode::Repeated, Duration::from_millis(250), tick.clone());
            }
            report(&app, &page, result);
        }
    });

    app.on_display_select({
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            let mut page = page.borrow_mut();
            page.selected = usize::try_from(index).unwrap_or(0).min(page.outputs.len().saturating_sub(1));
            show(&app, &page);
        }
    });

    app.on_display_keep({
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        let timer = Rc::clone(&timer);
        move || {
            let Some(app) = weak.upgrade() else { return };
            timer.stop();
            let mut page = page.borrow_mut();
            page.keep();
            show(&app, &page);
        }
    });

    app.on_display_revert({
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        let timer = Rc::clone(&timer);
        move || {
            let Some(app) = weak.upgrade() else { return };
            timer.stop();
            let mut page = page.borrow_mut();
            let result = page.cancel();
            report(&app, &page, result);
        }
    });
}
