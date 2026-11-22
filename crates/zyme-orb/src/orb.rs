//! The orb itself, with no window or GPU: the view, the look, the panel's
//! state, and what the pointer, the keys and the panel's widgets do to them.
//! The window (`window.rs`) feeds it what Slint reports, draws what it holds,
//! shows the panel and the menu from it, and carries out what it asks for
//! ([`Act`]: open a picture in Look, put one on the clipboard, take a folder).
//!
//! Dragging is how the view moves, so a picture is never dragged out: a
//! press that doesn't travel is a click (Look), a right-click opens the
//! system's menu with Copy, and Ctrl+C copies the cell under the pointer.
//! The panel and the menu are Slint's widgets over the wall, so a press on
//! them never reaches here as a press on the wall: what they report comes in
//! through calls of their own ([`Orb::control`], [`Orb::menu_chosen`], ...).
//!
//! Left alone with `orbit` above 0, the wall drifts on its own ([`Orb::drift`],
//! which the window calls each frame it's orbiting), the way the last drag or
//! scroll sent it. The pointer wins: a press on the wall, a slider being
//! dragged or the menu open holds it still.

use std::path::{Path, PathBuf};

use crate::lens::{Instance, View};
use crate::look::{Control, Look, Saved};
use crate::panel::{FOLDER_ROW, PRESETS_AT, Panel, folder_name, preset_name, tilde};
use crate::tile::{self, Tile};

/// How far a press can travel, in pixels, and still be a click.
const CLICK_TRAVEL: f32 = 6.0;
/// The drift O starts when no speed was turned off before, in logical pixels
/// a second.
pub const ORBIT_START: f32 = 20.0;
/// The longest step of drift one frame takes, in seconds: a stall or a
/// hidden window doesn't make the wall jump when it's drawn again.
pub const DRIFT_STEP_MAX: f64 = 0.05;
/// The menu's one item.
pub const COPY: &str = "copy";

/// What the window is asked to do: with a picture (its index in the folder),
/// or take a folder that was typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Open(usize),
    Copy(usize),
    /// Show this folder and keep it as Orb's input: an absolute path that
    /// was read as a folder.
    Folder(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

/// The keys Orb hears, when no field has taken them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Tab,
    Up,
    Down,
    Left,
    Right,
    Enter,
    Escape,
    Delete,
    Backspace,
    /// A letter key (S, R, O; C with Ctrl).
    Text(char),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Press {
    /// On the orb: where it began, where the pointer was last, whether it
    /// has travelled past a click, and the picture it began on.
    Orb { start: [f32; 2], last: [f32; 2], travelled: bool, picture: Option<usize> },
    /// On a control's slider (its row), until the slider is let go.
    Bar(usize),
}

/// A typed path as a folder to take: `~` and `~/...` are the home folder and
/// what's in it, and anything else must already be absolute (a relative path
/// would be taken from wherever Orb was started, and kept in io.json as
/// that). `None` for what can't be read as a folder: empty, relative, not
/// there, not a folder, or one that can't be listed.
pub fn folder_named(text: &str, home: Option<&Path>) -> Option<PathBuf> {
    let text = text.trim();
    let path = match text.strip_prefix('~') {
        Some("") => home?.to_path_buf(),
        Some(rest) => home?.join(rest.strip_prefix('/')?),
        None => PathBuf::from(text),
    };
    (path.is_absolute() && std::fs::read_dir(&path).is_ok()).then_some(path)
}

/// The right-click menu: where (window pixels), and for which picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Menu {
    pub at: [f32; 2],
    pub picture: usize,
}

pub struct Orb {
    /// How many pictures the folder has.
    pictures: usize,
    pub look: Look,
    pub saved: Saved,
    pub tile: Tile,
    pub view: View,
    /// The cells in view, sorted by cell, and the one under the pointer.
    pub instances: Vec<Instance>,
    pub hovered: Option<usize>,
    pub panel: Panel,
    pub menu: Option<Menu>,
    /// The picture of a menu that has just closed: Slint says a menu closed
    /// before it says what was chosen in it.
    closed: Option<usize>,
    /// The pointer, while it's over the wall (and not the panel).
    pub pointer: Option<[f32; 2]>,
    /// The window's scale factor.
    pub scale: f32,
    press: Option<Press>,
    /// Which way the wall drifts when it orbits, a unit vector in window
    /// pixels: the way the last drag or scroll moved it, to the left at first.
    pub heading: [f64; 2],
    /// The speed O turned off, which O turns on again.
    resume: Option<f32>,
    /// The tile has changed since [`Orb::take_reshaped`] was last asked.
    reshaped: bool,
}

impl Orb {
    pub fn new(pictures: usize, saved: Saved, look: Look, size: (f32, f32), scale: f32) -> Self {
        let mut orb = Orb {
            pictures,
            look,
            saved,
            tile: tile::generate(look.tile(pictures)),
            view: View::centred(size.0, size.1, look.lens),
            instances: Vec::new(),
            hovered: None,
            panel: Panel::default(),
            menu: None,
            closed: None,
            pointer: None,
            scale,
            press: None,
            heading: [-1.0, 0.0],
            resume: None,
            reshaped: true,
        };
        orb.refresh();
        orb
    }

    /// The folder shown is `folder` (`None`: none), as the panel's Folder row
    /// says it.
    pub fn set_folder(&mut self, folder: Option<&Path>) {
        let home = std::env::home_dir();
        self.panel.folder = folder.map(|folder| tilde(folder, home.as_deref())).unwrap_or_default();
    }

    /// The window's new size. What was at its top-left corner stays there.
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        // The pan is in tile units and a tile is as tall as the window, so
        // it's rescaled to keep the same pixels' worth.
        let before = f64::from(self.view.scale());
        (self.view.width, self.view.height, self.scale) = (width, height, scale);
        let after = f64::from(self.view.scale());
        self.view.pan = [self.view.pan[0] * before / after, self.view.pan[1] * before / after];
        self.refresh();
    }

    /// The folder changed: it has `pictures` now, and a picture that was at
    /// index `i` is at `to(i)` (`None`: gone). The view stays where it is;
    /// which picture sits in which cell may change, since that's a hash over
    /// the count, and a small folder's cell count follows it. An open menu
    /// keeps its picture, or closes if it's gone (the window closes it).
    pub fn repictured(&mut self, pictures: usize, to: impl Fn(usize) -> Option<usize>) {
        let before = self.look.tile(self.pictures);
        self.pictures = pictures;
        if self.look.tile(pictures) != before {
            self.tile = tile::generate(self.look.tile(pictures));
            self.reshaped = true;
        }
        self.menu = self.menu.and_then(|menu| Some(Menu { picture: to(menu.picture)?, ..menu }));
        self.closed = self.closed.and_then(&to);
        if let Some(Press::Orb { picture, .. }) = &mut self.press {
            *picture = picture.and_then(&to);
        }
        self.refresh();
    }

    /// Whether the tile has changed since this was last asked: the renderer
    /// needs its cells' edges and arcs again.
    pub fn take_reshaped(&mut self) -> bool {
        std::mem::take(&mut self.reshaped)
    }

    /// The picture an instance shows; `None` in a folder with none.
    pub fn picture(&self, instance: &Instance) -> Option<usize> {
        (self.pictures > 0)
            .then(|| tile::assign(instance.tx, instance.ty, instance.cell, self.pictures as u32) as usize)
    }

    fn hovered_picture(&self) -> Option<usize> {
        self.picture(self.instances.get(self.hovered?)?)
    }

    /// The presets' names, in the order the panel lists them.
    pub fn preset_names(&self) -> Vec<&str> {
        self.saved.presets.keys().map(String::as_str).collect()
    }

    /// The look in use, as the status rail names it: the first preset it
    /// is (by name), else "default look" (the source's, which R gives
    /// back), else "own look" (one moved by hand and not saved).
    pub fn look_in_use(&self) -> &str {
        match self.saved.presets.iter().find(|(_, look)| **look == self.look) {
            Some((name, _)) => name,
            None if self.look == Look::default() => "default look",
            None => "own look",
        }
    }

    /// Tight bevel's status rail, left: how many pictures, and the look in
    /// use (`120 pictures · deep`). What the last thing done said takes its
    /// place while it says something (the window's).
    pub fn rail_state(&self) -> String {
        let pictures = match self.pictures {
            0 => "no pictures".to_owned(),
            1 => "1 picture".to_owned(),
            count => format!("{count} pictures"),
        };
        format!("{pictures} · {}", self.look_in_use())
    }

    /// Tight bevel's status rail, right: the folder's name (`~` for home),
    /// its whole path being the panel's Folder row's; "" for none.
    pub fn rail_place(&self) -> &str {
        folder_name(&self.panel.folder)
    }

    /// Works out again which cells are in view and which is hovered: none
    /// while dragging, with the menu open, or with the pointer off the wall
    /// (over the panel, say: Slint says it left). True if the hovered cell
    /// changed.
    fn refresh(&mut self) -> bool {
        self.instances = self.view.instances(&self.tile);
        let free = self.press.is_none() && self.menu.is_none();
        let hovered =
            self.pointer.filter(|_| free).and_then(|at| self.view.pick(&self.tile, &self.instances, at[0], at[1]));
        let changed = hovered != self.hovered;
        self.hovered = hovered;
        changed
    }

    /// Shows `look`, making the tile again if its shape changed.
    fn show(&mut self, look: Look) {
        if look.tile(self.pictures) != self.look.tile(self.pictures) {
            self.tile = tile::generate(look.tile(self.pictures));
            self.reshaped = true;
        }
        self.look = look;
        self.view.bow = look.lens;
        self.refresh();
    }

    /// The pointer moved to `at` on the wall (or left it: `None`). True if
    /// what's drawn changed.
    pub fn moved(&mut self, at: Option<[f32; 2]>) -> bool {
        let Some(at) = at else {
            self.pointer = None;
            return self.refresh();
        };
        self.pointer = Some(at);
        match &mut self.press {
            Some(Press::Orb { start, last, travelled, .. }) => {
                let (dx, dy) = (at[0] - last[0], at[1] - last[1]);
                *last = at;
                *travelled |= (at[0] - start[0]).hypot(at[1] - start[1]) > CLICK_TRAVEL;
                self.view.drag(f64::from(dx), f64::from(dy));
                self.refresh();
                true
            }
            // The slider moves itself; the pointer isn't on the wall.
            Some(Press::Bar(_)) => false,
            None => self.refresh(),
        }
    }

    /// A button went down on the wall where the pointer is. A right-click
    /// on a picture opens the menu ([`Orb::menu`], which the window shows).
    pub fn pressed(&mut self, button: Button) {
        let Some(at) = self.pointer else { return };
        // A press on the wall leaves a path or a name as it was.
        self.stop_typing();
        match button {
            Button::Left => {
                let picture = self.hovered_picture();
                self.press = Some(Press::Orb { start: at, last: at, travelled: false, picture });
                self.hovered = None;
            }
            Button::Right => {
                if let Some(picture) = self.hovered_picture() {
                    self.menu = Some(Menu { at, picture });
                    self.hovered = None;
                }
            }
        }
    }

    /// The menu closed, whether something was chosen in it or not (Escape,
    /// a press outside it).
    pub fn menu_closed(&mut self) {
        if let Some(menu) = self.menu.take() {
            self.closed = Some(menu.picture);
        }
        self.refresh();
    }

    /// `id` was chosen in the menu that just closed.
    pub fn menu_chosen(&mut self, id: &str) -> Option<Act> {
        let picture = self.closed.take().or_else(|| self.menu.take().map(|menu| menu.picture))?;
        (id == COPY).then_some(Act::Copy(picture))
    }

    /// The left button came up: a press on a cell that never travelled opens
    /// its picture, and one that did sets which way the wall drifts.
    pub fn released(&mut self) -> Option<Act> {
        let press = self.press.take_if(|press| matches!(press, Press::Orb { .. }));
        if let Some(Press::Orb { start, last, travelled: true, .. }) = press {
            self.head(f64::from(last[0] - start[0]), f64::from(last[1] - start[1]));
        }
        self.refresh();
        match press {
            Some(Press::Orb { travelled: false, picture: Some(picture), .. }) => Some(Act::Open(picture)),
            _ => None,
        }
    }

    /// A press on the wall was called off (the pointer lost to another
    /// window): it ends with nothing opened.
    pub fn cancel(&mut self) {
        self.press.take_if(|press| matches!(press, Press::Orb { .. }));
        self.refresh();
    }

    /// The wheel (or two fingers) moves the view too, by pixels.
    pub fn scrolled(&mut self, dx: f64, dy: f64) {
        if self.menu.is_none() {
            self.view.drag(dx, dy);
            self.head(dx, dy);
            self.refresh();
        }
    }

    /// The wall drifts the way (`dx`, `dy`) points from now on; a move of
    /// nothing leaves it as it was.
    fn head(&mut self, dx: f64, dy: f64) {
        let length = dx.hypot(dy);
        if length > 0.0 {
            self.heading = [dx / length, dy / length];
        }
    }

    /// Whether the wall is drifting: `orbit` above 0 and the pointer not
    /// holding it (a press on the wall, a slider being dragged, the menu
    /// open).
    pub fn orbiting(&self) -> bool {
        let held = self.press.is_some() || self.menu.is_some();
        self.look.orbit > 0.0 && !held
    }

    /// `dt` seconds of drift (at most [`DRIFT_STEP_MAX`]), the hover worked
    /// out again under a still pointer. False, and nothing moved, when it
    /// isn't orbiting: the window then asks for no more frames.
    pub fn drift(&mut self, dt: f64) -> bool {
        if !self.orbiting() {
            return false;
        }
        let by = f64::from(self.look.orbit) * f64::from(self.scale) * dt.clamp(0.0, DRIFT_STEP_MAX);
        self.view.drag(self.heading[0] * by, self.heading[1] * by);
        self.refresh();
        true
    }

    /// O: the drift off, keeping its speed, or on again at the speed it had
    /// ([`ORBIT_START`] if none was turned off).
    fn toggle_orbit(&mut self) {
        let mut look = self.look;
        if look.orbit > 0.0 {
            self.resume = Some(look.orbit);
            look.orbit = 0.0;
        } else {
            look.set(Control::Orbit, self.resume.unwrap_or(ORBIT_START));
        }
        self.show(look);
    }

    fn recall(&mut self, index: usize) {
        if let Some(&look) = self.saved.presets.values().nth(index) {
            self.show(look);
        }
    }

    /// A control's slider (row `row`) was moved to `value`: the row is
    /// chosen, and the drift is held until the slider is let go.
    pub fn control(&mut self, row: usize, value: f32) {
        let Some(&control) = Control::ALL.get(row) else { return };
        self.panel.selected = row;
        self.stop_typing();
        self.press = Some(Press::Bar(row));
        let mut look = self.look;
        look.set(control, value);
        self.show(look);
    }

    /// The slider being moved was let go.
    pub fn control_released(&mut self) {
        self.press.take_if(|press| matches!(press, Press::Bar(_)));
    }

    /// A press on one of the panel's rows, off its slider: it's chosen.
    pub fn choose_row(&mut self, row: usize) {
        if row < PRESETS_AT + self.saved.presets.len() {
            self.panel.selected = row;
        }
        self.stop_typing();
    }

    /// A press on a preset's row: it's chosen and shown.
    pub fn preset_pressed(&mut self, index: usize) {
        self.panel.selected = PRESETS_AT + index;
        self.stop_typing();
        self.recall(index);
    }

    /// A name or a path being typed is left as it was: Escape, a press
    /// elsewhere, its field left.
    pub fn stop_typing(&mut self) {
        self.panel.naming = false;
        self.panel.typing = false;
        self.panel.refused = false;
    }

    /// Typing a path on the Folder row begins: a click in its field, or
    /// Enter on the row.
    pub fn begin_typing(&mut self) {
        self.panel.naming = false;
        self.panel.selected = FOLDER_ROW;
        self.panel.typing = true;
        self.panel.refused = false;
    }

    /// The typed path was changed: a refusal is taken down.
    pub fn path_edited(&mut self) {
        self.panel.refused = false;
    }

    /// Enter in the Folder row's field: the path is taken if it's a readable
    /// folder. If not, the row says so and the typed path stays to be
    /// mended; the folder in use stays whatever happens.
    pub fn take_path(&mut self, typed: &str) -> Option<Act> {
        if !self.panel.typing {
            return None;
        }
        match folder_named(typed, std::env::home_dir().as_deref()) {
            Some(folder) => {
                self.stop_typing();
                Some(Act::Folder(folder))
            }
            None => {
                self.panel.refused = true;
                None
            }
        }
    }

    /// Enter in the name's field: the look is saved under that name
    /// ([`preset_name`]: trimmed, lower case, not too long) and chosen.
    pub fn name_preset(&mut self, typed: &str) {
        if !self.panel.naming {
            return;
        }
        self.panel.naming = false;
        if let Some(name) = preset_name(typed) {
            self.saved.save(&name, self.look);
            let index = self.saved.presets.keys().position(|key| *key == name).unwrap_or(0);
            self.panel.selected = PRESETS_AT + index;
        }
    }

    /// A key went down that no field took. While a name or a path is being
    /// typed (in its field), only Escape is Orb's: it leaves it as it was.
    pub fn key(&mut self, key: Key, ctrl: bool, shift: bool) -> Option<Act> {
        if self.panel.naming || self.panel.typing {
            if key == Key::Escape {
                self.stop_typing();
            }
            return None;
        }
        let rows = PRESETS_AT + self.saved.presets.len();
        let preset = self.panel.selected.checked_sub(PRESETS_AT);
        match key {
            Key::Text('c' | 'C') if ctrl => return self.hovered_picture().map(Act::Copy),
            Key::Escape | Key::Tab if self.panel.open => {
                self.panel.open = false;
                self.saved.keep_look(self.look);
            }
            Key::Tab => self.panel.open = true,
            // Open or closed, so the wall can be left drifting.
            Key::Text('o' | 'O') if !ctrl => self.toggle_orbit(),
            _ if !self.panel.open || ctrl => {}
            Key::Up => self.panel.selected = (self.panel.selected + rows - 1) % rows,
            Key::Down => self.panel.selected = (self.panel.selected + 1) % rows,
            Key::Left | Key::Right => {
                if let Some(&control) = Control::ALL.get(self.panel.selected) {
                    let steps = if key == Key::Left { -1.0 } else { 1.0 } * if shift { 10.0 } else { 1.0 };
                    let mut look = self.look;
                    look.nudge(control, steps);
                    self.show(look);
                }
            }
            Key::Enter => {
                if let Some(index) = preset {
                    self.recall(index);
                } else if self.panel.selected == FOLDER_ROW {
                    self.begin_typing();
                }
            }
            Key::Delete | Key::Backspace => {
                if let Some(name) = preset.and_then(|index| self.saved.presets.keys().nth(index).cloned()) {
                    self.saved.remove(&name);
                    self.panel.selected = self.panel.selected.min(rows.saturating_sub(2));
                }
            }
            Key::Text('s' | 'S') => self.panel.naming = true,
            Key::Text('r' | 'R') => self.show(Look::default()),
            Key::Text(_) | Key::Escape => {}
        }
        self.refresh();
        None
    }

    /// The window is closing: the look is kept for the next start.
    pub fn close(&self) {
        self.saved.keep_look(self.look);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn orb(pictures: usize) -> Orb {
        let (saved, look) = Saved::open(None);
        Orb::new(pictures, saved, look, (1280.0, 720.0), 1.0)
    }

    /// A point of the window with a cell under it.
    fn on_a_cell(orb: &mut Orb) -> ([f32; 2], usize) {
        for x in (700..1200).step_by(7) {
            let at = [x as f32, 360.0];
            orb.moved(Some(at));
            if let Some(picture) = orb.hovered_picture() {
                return (at, picture);
            }
        }
        panic!("no cell along the middle of the window");
    }

    #[test]
    fn a_click_opens_and_a_drag_only_moves() {
        let mut orb = orb(300);
        let (at, picture) = on_a_cell(&mut orb);
        assert!(picture < 300);
        orb.pressed(Button::Left);
        assert_eq!(orb.hovered, None, "no hover while the button is down");
        assert!(orb.moved(Some([at[0] + 2.0, at[1] + 1.0])), "a little travel still moves the view");
        assert_eq!(orb.released(), Some(Act::Open(picture)));

        let before = orb.view.pan;
        orb.moved(Some(at));
        orb.pressed(Button::Left);
        orb.moved(Some([at[0] + 100.0, at[1] - 50.0]));
        // Back where it began, but it has travelled: not a click.
        orb.moved(Some(at));
        assert_eq!(orb.released(), None);
        orb.pressed(Button::Left);
        orb.moved(Some([at[0] + 100.0, at[1] - 50.0]));
        assert_eq!(orb.released(), None);
        let scale = f64::from(orb.view.scale());
        assert!((orb.view.pan[0] - before[0] - 100.0 / scale).abs() < 1e-9);
        assert!((orb.view.pan[1] - before[1] + 50.0 / scale).abs() < 1e-9);
        // Off the wall (over the panel, say), nothing is hovered and a press
        // there is none of the wall's.
        orb.moved(None);
        assert_eq!(orb.hovered, None);
        orb.pressed(Button::Left);
        assert_eq!(orb.released(), None);
    }

    #[test]
    fn copy_is_the_menu_and_ctrl_c_never_a_drag() {
        let mut orb = orb(300);
        let (at, picture) = on_a_cell(&mut orb);
        assert_eq!(orb.key(Key::Text('c'), true, false), Some(Act::Copy(picture)));
        assert_eq!(orb.key(Key::Text('c'), false, false), None);

        // A right-click on a picture opens the menu, at the pointer; Slint
        // says it closed, then what was chosen in it.
        orb.pressed(Button::Right);
        assert_eq!(orb.menu, Some(Menu { at, picture }));
        assert_eq!(orb.hovered, None, "the menu covers the hover");
        orb.menu_closed();
        assert_eq!(orb.menu, None);
        assert_eq!(orb.menu_chosen(COPY), Some(Act::Copy(picture)));
        assert_eq!(orb.menu_chosen(COPY), None, "once");
        assert_eq!(orb.released(), None, "the right button opens nothing");

        // Closed with nothing chosen (Escape, a press outside it): nothing.
        orb.moved(Some(at));
        orb.pressed(Button::Right);
        orb.menu_closed();
        let (other, _) = on_a_cell(&mut orb);
        orb.moved(Some(other));
        orb.pressed(Button::Right);
        assert_eq!(orb.menu.map(|menu| menu.at), Some(other));
        orb.menu_closed();
        assert_eq!(orb.menu_chosen("something else"), None);
        assert_eq!(orb.menu_chosen(COPY), None);
    }

    #[test]
    fn the_panel_changes_the_look_live() {
        let mut orb = orb(300);
        assert!(orb.take_reshaped() && !orb.take_reshaped());
        // Closed, the arrows do nothing.
        orb.key(Key::Right, false, false);
        assert_eq!(orb.look, Look::default());
        orb.key(Key::Tab, false, false);
        assert!(orb.panel.open);
        orb.key(Key::Right, false, false);
        assert!((orb.look.lens - -0.86).abs() < 1e-6 && orb.view.bow == orb.look.lens);
        assert!(!orb.take_reshaped(), "the lens needs no new tile");
        // Down to cells: fewer cells is a new tile.
        for _ in 0..3 {
            orb.key(Key::Down, false, false);
        }
        orb.key(Key::Left, false, true);
        assert_eq!((orb.look.cells, orb.tile.cells.len()), (18.0, 18));
        assert!(orb.take_reshaped());
        // Up from the top wraps to the last row.
        orb.panel.selected = 0;
        orb.key(Key::Up, false, false);
        assert_eq!(orb.panel.selected, FOLDER_ROW);
        // The emboss slider moved, then let go: its row is chosen.
        orb.control(1, 0.5);
        assert_eq!((orb.look.emboss, orb.panel.selected), (0.5, 1));
        orb.control(1, 7.0);
        assert_eq!(orb.look.emboss, 1.0, "kept in its range");
        orb.control_released();
        orb.control(Control::ALL.len(), 3.0);
        assert_eq!(orb.panel.selected, 1, "no control is there");
        // A press on a row's label chooses it.
        orb.choose_row(5);
        assert_eq!(orb.panel.selected, 5);
        orb.choose_row(PRESETS_AT);
        assert_eq!(orb.panel.selected, 5, "no preset is there yet");
        // R is the source's look again; Tab closes.
        orb.key(Key::Text('r'), false, false);
        assert_eq!(orb.look, Look::default());
        orb.key(Key::Tab, false, false);
        assert!(!orb.panel.open);
    }

    #[test]
    fn a_preset_is_named_saved_recalled_and_removed() {
        let mut orb = orb(300);
        orb.key(Key::Tab, false, false);
        orb.key(Key::Left, false, true);
        let deep = orb.look;
        orb.key(Key::Text('s'), false, false);
        assert!(orb.panel.naming);
        // While the name's field has the keys, the letters aren't Orb's.
        orb.key(Key::Text('r'), false, false);
        orb.key(Key::Tab, false, false);
        assert_eq!(orb.look, deep);
        assert!(orb.panel.open && orb.panel.naming, "Tab is not a key while naming");
        orb.name_preset("  Deep 1 ");
        assert_eq!(orb.saved.presets.keys().collect::<Vec<_>>(), ["deep 1"]);
        assert_eq!((orb.panel.naming, orb.panel.selected), (false, PRESETS_AT));
        assert_eq!(orb.preset_names(), ["deep 1"]);
        orb.name_preset("again");
        assert_eq!(orb.saved.presets.len(), 1, "only while a name is being typed");
        // Escape leaves the name; so does an empty one.
        orb.key(Key::Text('s'), false, false);
        orb.key(Key::Escape, false, false);
        assert!(orb.panel.open && !orb.panel.naming);
        orb.key(Key::Text('s'), false, false);
        orb.name_preset("   ");
        assert_eq!((orb.panel.naming, orb.saved.presets.len()), (false, 1));

        orb.key(Key::Text('r'), false, false);
        assert_eq!(orb.look, Look::default());
        orb.panel.selected = PRESETS_AT;
        orb.key(Key::Enter, false, false);
        assert_eq!(orb.look, deep, "recalled by Enter");
        // And by a press on its row.
        orb.key(Key::Text('r'), false, false);
        orb.preset_pressed(0);
        assert_eq!((orb.look, orb.panel.selected), (deep, PRESETS_AT));
        orb.key(Key::Delete, false, false);
        assert!(orb.saved.presets.is_empty());
        assert_eq!(orb.panel.selected, FOLDER_ROW);
    }

    #[test]
    fn the_rail_says_how_many_pictures_the_look_in_use_and_the_folder() {
        let mut wall = orb(120);
        assert_eq!(wall.rail_state(), "120 pictures · default look");
        assert_eq!(wall.rail_place(), "", "no folder");
        wall.set_folder(Some(Path::new("/srv/pics/holiday")));
        assert_eq!(wall.rail_place(), "holiday");

        wall.control(0, -1.5);
        assert_eq!(wall.rail_state(), "120 pictures · own look");
        wall.saved.presets.insert("wide".to_owned(), wall.look);
        wall.saved.presets.insert("deep".to_owned(), wall.look);
        assert_eq!(wall.rail_state(), "120 pictures · deep", "the first preset it is, by name");
        wall.control(1, 0.9);
        assert_eq!(wall.look_in_use(), "own look", "moved off the preset");
        wall.key(Key::Tab, false, false);
        wall.key(Key::Text('r'), false, false);
        assert_eq!(wall.look_in_use(), "default look");

        assert_eq!(orb(1).rail_state(), "1 picture · default look");
        assert_eq!(orb(0).rail_state(), "no pictures · default look");
    }

    #[test]
    fn a_small_folder_gets_fewer_cells_and_an_empty_one_still_opens() {
        assert_eq!(orb(1000).tile.cells.len(), 28);
        assert_eq!(orb(12).tile.cells.len(), 12);
        assert_eq!(orb(2).tile.cells.len(), tile::FLOOR as usize);
        let mut empty = orb(0);
        assert!(!empty.instances.is_empty(), "cells are drawn, with nothing in them");
        empty.moved(Some([900.0, 360.0]));
        empty.pressed(Button::Left);
        assert_eq!(empty.released(), None);
        empty.pressed(Button::Right);
        assert_eq!(empty.menu, None);
    }

    #[test]
    fn resizing_keeps_the_corner_and_scrolling_moves() {
        let mut orb = orb(300);
        orb.scrolled(-640.0, 0.0);
        let corner = [orb.view.pan[0] * f64::from(orb.view.scale()), orb.view.pan[1] * f64::from(orb.view.scale())];
        orb.resize(1920.0, 1080.0, 2.0);
        let after = [orb.view.pan[0] * f64::from(orb.view.scale()), orb.view.pan[1] * f64::from(orb.view.scale())];
        assert!((corner[0] - after[0]).abs() < 1e-6 && (corner[1] - after[1]).abs() < 1e-6);
        assert_eq!(orb.scale, 2.0);
    }

    #[test]
    fn a_changed_folder_keeps_the_view_and_follows_a_small_one() {
        let mut small = orb(8);
        small.scrolled(-300.0, 120.0);
        let (pan, cells) = (small.view.pan, small.tile.cells.len());
        small.take_reshaped();
        let (at, picture) = on_a_cell(&mut small);
        small.moved(Some(at));
        small.pressed(Button::Right);
        assert_eq!(small.menu.map(|menu| menu.picture), Some(picture));
        // Two more pictures, both after it by name: more cells, same place.
        small.repictured(10, Some);
        assert_eq!(small.view.pan, pan);
        assert_eq!(small.tile.cells.len(), tile::generate(small.look.tile(10)).cells.len());
        assert!(small.tile.cells.len() > cells);
        assert!(small.take_reshaped(), "the renderer is told");
        assert_eq!(small.menu.map(|menu| menu.picture), Some(picture), "the menu keeps its picture");
        // It went: the menu goes with it.
        small.repictured(9, |old| (old != picture).then(|| old - usize::from(old > picture)));
        assert_eq!((small.view.pan, small.menu), (pan, None));
        // A big folder's tile doesn't change with its count.
        let mut big = orb(300);
        big.take_reshaped();
        big.repictured(301, Some);
        assert!(!big.take_reshaped());
        assert_eq!(big.tile.cells.len(), 28);
        assert!(big.instances.iter().all(|instance| big.picture(instance).is_some_and(|picture| picture < 301)));
    }

    #[test]
    fn the_wall_drifts_the_way_it_was_last_sent_and_the_pointer_holds_it() {
        let mut orb = orb(300);
        let step = |orb: &Orb, pixels: f64| pixels / f64::from(orb.view.scale());
        // At 0 nothing moves and no frame is asked for.
        let pan = orb.view.pan;
        assert!(!orb.orbiting() && !orb.drift(0.016));
        assert_eq!(orb.view.pan, pan);

        // O turns it on at 20 px/s, open panel or not; to the left at first.
        orb.key(Key::Text('o'), false, false);
        assert_eq!(orb.look.orbit, ORBIT_START);
        assert!(orb.drift(0.025));
        assert!((orb.view.pan[0] - pan[0] + step(&orb, 0.5)).abs() < 1e-9);
        assert_eq!(orb.view.pan[1], pan[1]);
        // A stall moves it no more than the longest step.
        let pan = orb.view.pan;
        assert!(orb.drift(10.0));
        assert!((orb.view.pan[0] - pan[0] + step(&orb, 20.0 * DRIFT_STEP_MAX)).abs() < 1e-9);

        // Held while the wall is pressed, then off the way it was dragged.
        let (at, _) = on_a_cell(&mut orb);
        orb.pressed(Button::Left);
        orb.moved(Some([at[0] + 30.0, at[1] + 40.0]));
        let pan = orb.view.pan;
        assert!(!orb.orbiting() && !orb.drift(0.02));
        assert_eq!(orb.view.pan, pan);
        orb.released();
        assert_eq!(orb.heading, [0.6, 0.8]);
        assert!(orb.drift(0.05));
        assert!((orb.view.pan[0] - pan[0] - step(&orb, 0.6)).abs() < 1e-9);
        assert!((orb.view.pan[1] - pan[1] - step(&orb, 0.8)).abs() < 1e-9);

        // A click doesn't turn it; a scroll does.
        let (at, _) = on_a_cell(&mut orb);
        orb.pressed(Button::Left);
        orb.moved(Some([at[0] - 2.0, at[1]]));
        assert!(matches!(orb.released(), Some(Act::Open(_))));
        assert_eq!(orb.heading, [0.6, 0.8]);
        orb.scrolled(0.0, -60.0);
        assert_eq!(orb.heading, [0.0, -1.0]);

        // Held while the menu is open.
        on_a_cell(&mut orb);
        orb.pressed(Button::Right);
        let pan = orb.view.pan;
        assert!(orb.menu.is_some() && !orb.drift(0.02));
        assert_eq!(orb.view.pan, pan);
        orb.menu_closed();
        assert!(orb.orbiting());

        // O off keeps the speed for O on; the panel sets another.
        orb.key(Key::Text('O'), false, false);
        assert!(!orb.orbiting() && orb.look.orbit == 0.0);
        orb.key(Key::Tab, false, false);
        orb.panel.selected = Control::ALL.len() - 1;
        for _ in 0..3 {
            orb.key(Key::Right, false, false);
        }
        assert_eq!(orb.look.orbit, 3.0);
        orb.key(Key::Text('o'), false, false);
        orb.key(Key::Text('o'), false, false);
        assert_eq!(orb.look.orbit, 3.0);
        // Held while its slider is dragged; R stills it.
        orb.control(Control::ALL.len() - 1, 95.4);
        assert!(orb.look.orbit == 95.0 && !orb.orbiting());
        orb.control_released();
        assert!(orb.orbiting());
        orb.key(Key::Text('r'), false, false);
        assert!(!orb.orbiting() && orb.look.orbit == 0.0);
        // Ctrl+O is not O.
        orb.key(Key::Text('o'), true, false);
        assert_eq!(orb.look.orbit, 0.0);
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-orb-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[test]
    fn a_typed_path_is_a_folder_or_nothing() {
        let dir = scratch("named");
        std::fs::create_dir_all(dir.join("Sub_dir-1.v2")).expect("folder");
        std::fs::write(dir.join("file.png"), b"x").expect("file");
        let home = Some(dir.as_path());
        assert_eq!(folder_named("~", home), Some(dir.clone()));
        assert_eq!(folder_named("~/Sub_dir-1.v2", home), Some(dir.join("Sub_dir-1.v2")));
        assert_eq!(folder_named("  ~/Sub_dir-1.v2/ ", home), Some(dir.join("Sub_dir-1.v2")), "trimmed");
        assert_eq!(folder_named(dir.to_str().unwrap_or_default(), None), Some(dir.clone()), "absolute");
        for bad in ["", "   ", "~/missing", "~Sub_dir-1.v2", "~/file.png", "Sub_dir-1.v2", "../x", "file.png"] {
            assert_eq!(folder_named(bad, home), None, "{bad:?}");
        }
        assert_eq!(folder_named("~", None), None, "no home to expand to");
        assert_eq!(folder_named(dir.join("file.png").to_str().unwrap_or_default(), home), None, "a file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_path_is_typed_on_the_folder_row_and_taken_or_refused() {
        let dir = scratch("typing");
        let target = dir.join("My Pics é.old");
        std::fs::create_dir_all(&target).expect("folder");
        let mut orb = orb(300);
        orb.set_folder(Some(&dir));
        assert_eq!(orb.panel.folder, dir.display().to_string());
        orb.key(Key::Tab, false, false);
        for _ in 0..FOLDER_ROW {
            orb.key(Key::Down, false, false);
        }
        assert_eq!(orb.panel.selected, FOLDER_ROW);
        // Left and Right and Delete have nothing to do on it.
        let look = orb.look;
        for key in [Key::Left, Key::Right, Key::Delete] {
            orb.key(key, false, true);
        }
        assert_eq!((orb.look, orb.panel.typing), (look, false));
        assert_eq!(orb.take_path(target.to_str().unwrap_or_default()), None, "not while not typing");

        // Enter starts typing (in the field, which has the keys now: R and
        // S are letters there, and Tab is nothing).
        orb.key(Key::Enter, false, false);
        assert!(orb.panel.typing);
        for key in [Key::Text('r'), Key::Text('s'), Key::Tab] {
            orb.key(key, false, false);
        }
        assert_eq!((orb.look, orb.panel.naming, orb.panel.open), (look, false, true));

        // A path that isn't a folder is refused: the row says so, and
        // nothing is taken; an edit takes the refusal down.
        assert_eq!(orb.take_path("/no/such/folder/here"), None);
        assert!(orb.panel.refused && orb.panel.typing);
        assert_eq!(orb.panel.folder, dir.display().to_string(), "the folder in use stays");
        orb.path_edited();
        assert!(!orb.panel.refused);

        // Escape leaves everything as it was.
        orb.key(Key::Escape, false, false);
        assert_eq!((orb.panel.typing, orb.panel.refused, orb.panel.open), (false, false, true));
        assert_eq!(orb.panel.folder, dir.display().to_string());

        // A click in the field starts typing too; Enter takes a real
        // folder, any letter in its name.
        orb.panel.selected = 0;
        orb.begin_typing();
        assert_eq!((orb.panel.typing, orb.panel.selected), (true, FOLDER_ROW));
        assert_eq!(orb.take_path(target.to_str().unwrap_or_default()), Some(Act::Folder(target.clone())));
        assert_eq!((orb.panel.typing, orb.panel.refused), (false, false));

        // A press elsewhere in the panel, or on the wall, leaves typing.
        orb.begin_typing();
        orb.choose_row(2);
        assert!(!orb.panel.typing);
        orb.begin_typing();
        orb.moved(Some([900.0, 360.0]));
        orb.pressed(Button::Left);
        orb.released();
        assert!(!orb.panel.typing);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
