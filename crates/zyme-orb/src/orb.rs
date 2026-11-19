//! The orb itself, with no window or GPU: the view, the look, the panel, and
//! what the pointer and the keys do to them. The window (`window.rs`) feeds
//! it events, draws what it holds, and carries out what it asks for
//! ([`Act`]: open a picture in Look, put one on the clipboard).
//!
//! Dragging is how the view moves, so a picture is never dragged out: a
//! press that doesn't travel is a click (Look), a right-click opens a menu
//! with Copy, and Ctrl+C copies the cell under the pointer.

use crate::lens::{Instance, View};
use crate::look::{Control, Look, Saved};
use crate::panel::{Hit, NAME_MAX, Overlay, Panel, nameable};
use crate::tile::{self, Tile};

/// How far a press can travel, in pixels, and still be a click.
const CLICK_TRAVEL: f32 = 6.0;

/// What the window is asked to do with a picture (its index in the folder).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Open(usize),
    Copy(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

/// The keys Orb hears.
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
    /// A typed character.
    Text(char),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Press {
    /// On the orb: where it began, where the pointer was last, whether it
    /// has travelled past a click, and the picture it began on.
    Orb { start: [f32; 2], last: [f32; 2], travelled: bool, picture: Option<usize> },
    /// On a control's bar (its row).
    Bar(usize),
    /// On something that has already had its effect.
    Spent,
}

/// The right-click menu: where, and for which picture.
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
    /// The pointer, while it's over the window.
    pub pointer: Option<[f32; 2]>,
    /// The window's scale factor.
    pub scale: f32,
    press: Option<Press>,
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
            pointer: None,
            scale,
            press: None,
            reshaped: true,
        };
        orb.refresh();
        orb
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

    fn preset_names(&self) -> Vec<&str> {
        self.saved.presets.keys().map(String::as_str).collect()
    }

    /// What's drawn over the orb, handed to `with` (it borrows the presets'
    /// names, so it can't be returned).
    pub fn overlay<R>(&self, status: Option<&str>, with: impl FnOnce(&Overlay) -> R) -> R {
        let presets = self.preset_names();
        with(&Overlay {
            width: self.view.width,
            height: self.view.height,
            scale: self.scale,
            look: &self.look,
            panel: &self.panel,
            presets: &presets,
            menu: self.menu.map(|menu| menu.at),
            pointer: self.pointer.unwrap_or([-1.0; 2]),
            status,
        })
    }

    /// Works out again which cells are in view and which is hovered: none
    /// while dragging, or under the panel or the menu. True if the hovered
    /// cell changed.
    fn refresh(&mut self) -> bool {
        self.instances = self.view.instances(&self.tile);
        let free = self.press.is_none() && self.menu.is_none();
        let hovered = self.pointer.filter(|_| free).and_then(|at| {
            let covered = self.overlay(None, |overlay| overlay.hit(at).is_some());
            if covered { None } else { self.view.pick(&self.tile, &self.instances, at[0], at[1]) }
        });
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

    /// The pointer moved to `at` (or left the window: `None`). True if what's
    /// drawn changed.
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
            Some(Press::Bar(row)) => {
                let row = *row;
                let along = self.overlay(None, |overlay| overlay.along(row, at[0]));
                let mut look = self.look;
                look.set_fraction(Control::ALL[row], along);
                self.show(look);
                true
            }
            Some(Press::Spent) => false,
            None => self.refresh() || self.menu.is_some(),
        }
    }

    /// A button went down where the pointer is.
    pub fn pressed(&mut self, button: Button) -> Option<Act> {
        let at = self.pointer?;
        // An open menu takes the press: Copy if it's on it, and it closes.
        if let Some(menu) = self.menu {
            let on_copy = self.overlay(None, |overlay| overlay.on_copy(at));
            self.menu = None;
            self.press = Some(Press::Spent);
            return (on_copy && button == Button::Left).then_some(Act::Copy(menu.picture));
        }
        match (self.overlay(None, |overlay| overlay.hit(at)), button) {
            (Some(Hit::Control(control, along)), Button::Left) => {
                let row = Control::ALL.iter().position(|&c| c == control).unwrap_or(0);
                self.panel.selected = row;
                self.panel.naming = None;
                self.press = Some(Press::Spent);
                if let Some(along) = along {
                    let mut look = self.look;
                    look.set_fraction(control, along);
                    self.show(look);
                    self.press = Some(Press::Bar(row));
                }
            }
            (Some(Hit::Preset(index)), Button::Left) => {
                self.panel.selected = Control::ALL.len() + index;
                self.panel.naming = None;
                self.recall(index);
                self.press = Some(Press::Spent);
            }
            (Some(_), _) => self.press = Some(Press::Spent),
            (None, Button::Left) => {
                let picture = self.hovered_picture();
                self.press = Some(Press::Orb { start: at, last: at, travelled: false, picture });
                self.hovered = None;
            }
            (None, Button::Right) => {
                if let Some(picture) = self.hovered_picture() {
                    self.menu = Some(Menu { at, picture });
                    self.hovered = None;
                }
            }
        }
        None
    }

    /// The left button came up: a press on a cell that never travelled opens
    /// its picture.
    pub fn released(&mut self) -> Option<Act> {
        let press = self.press.take();
        self.refresh();
        match press {
            Some(Press::Orb { travelled: false, picture: Some(picture), .. }) => Some(Act::Open(picture)),
            _ => None,
        }
    }

    /// The wheel (or two fingers) moves the view too, by pixels.
    pub fn scrolled(&mut self, dx: f64, dy: f64) {
        if self.menu.is_none() {
            self.view.drag(dx, dy);
            self.refresh();
        }
    }

    fn recall(&mut self, index: usize) {
        if let Some(&look) = self.saved.presets.values().nth(index) {
            self.show(look);
        }
    }

    /// A key went down.
    pub fn key(&mut self, key: Key, ctrl: bool, shift: bool) -> Option<Act> {
        if self.panel.naming.is_some() {
            self.name(key);
            return None;
        }
        let rows = Control::ALL.len() + self.saved.presets.len();
        let preset = self.panel.selected.checked_sub(Control::ALL.len());
        match key {
            Key::Text('c' | 'C') if ctrl => return self.hovered_picture().map(Act::Copy),
            Key::Escape if self.menu.is_some() => self.menu = None,
            Key::Escape | Key::Tab if self.panel.open => {
                self.panel.open = false;
                self.saved.keep_look(self.look);
            }
            Key::Tab => self.panel.open = true,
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
                }
            }
            Key::Delete | Key::Backspace => {
                if let Some(name) = preset.and_then(|index| self.saved.presets.keys().nth(index).cloned()) {
                    self.saved.remove(&name);
                    self.panel.selected = self.panel.selected.min(rows.saturating_sub(2));
                }
            }
            Key::Text('s' | 'S') => self.panel.naming = Some(String::new()),
            Key::Text('r' | 'R') => self.show(Look::default()),
            Key::Text(_) | Key::Escape => {}
        }
        self.refresh();
        None
    }

    /// A key while a preset's name is being typed.
    fn name(&mut self, key: Key) {
        let Some(name) = &mut self.panel.naming else { return };
        match key {
            Key::Text(c) if nameable(c) && name.chars().count() < NAME_MAX => name.push(c),
            Key::Backspace => {
                name.pop();
            }
            Key::Escape => self.panel.naming = None,
            Key::Enter => {
                let name = name.trim().to_lowercase();
                self.panel.naming = None;
                if !name.is_empty() {
                    self.saved.save(&name, self.look);
                    let index = self.saved.presets.keys().position(|key| *key == name).unwrap_or(0);
                    self.panel.selected = Control::ALL.len() + index;
                }
            }
            _ => {}
        }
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

    /// A point of the window with a cell under it, away from the panel.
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
        assert_eq!(orb.pressed(Button::Left), None);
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
    }

    #[test]
    fn copy_is_the_menu_and_ctrl_c_never_a_drag() {
        let mut orb = orb(300);
        let (at, picture) = on_a_cell(&mut orb);
        assert_eq!(orb.key(Key::Text('c'), true, false), Some(Act::Copy(picture)));
        assert_eq!(orb.key(Key::Text('c'), false, false), None);

        assert_eq!(orb.pressed(Button::Right), None);
        assert_eq!(orb.menu, Some(Menu { at, picture }));
        // The menu's corner is at the pointer: a left press there is Copy.
        orb.moved(Some([at[0] + 10.0, at[1] + 10.0]));
        assert_eq!(orb.pressed(Button::Left), Some(Act::Copy(picture)));
        assert_eq!(orb.menu, None);
        assert_eq!(orb.released(), None, "the press that chose Copy opens nothing");

        // A press elsewhere, or Escape, closes it and does nothing more.
        orb.moved(Some(at));
        orb.pressed(Button::Right);
        orb.moved(Some([at[0] - 200.0, at[1]]));
        assert_eq!(orb.pressed(Button::Left), None);
        assert_eq!((orb.menu, orb.released()), (None, None));
        orb.moved(Some(at));
        orb.pressed(Button::Right);
        orb.key(Key::Escape, false, false);
        assert_eq!(orb.menu, None);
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
        assert_eq!(orb.panel.selected, Control::ALL.len() - 1);
        // A press half way along the emboss bar, dragged to its end.
        orb.moved(Some([12.0 + 160.0 + 80.0, 12.0 + 10.0 + 24.0 + 12.0]));
        orb.pressed(Button::Left);
        assert!((orb.look.emboss - 0.5).abs() < 1e-4 && orb.panel.selected == 1);
        orb.moved(Some([2000.0, 300.0]));
        assert_eq!(orb.look.emboss, 1.0);
        assert_eq!(orb.released(), None);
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
        for c in "Deep_ 1".chars() {
            orb.key(Key::Text(c), false, false);
        }
        orb.key(Key::Text('x'), false, false);
        orb.key(Key::Backspace, false, false);
        assert_eq!(orb.panel.naming.as_deref(), Some("Deep 1"), "what the face can't draw isn't typed");
        orb.key(Key::Enter, false, false);
        assert_eq!(orb.saved.presets.keys().collect::<Vec<_>>(), ["deep 1"]);
        assert_eq!((orb.panel.naming.clone(), orb.panel.selected), (None, Control::ALL.len()));
        // Typing R or Tab in a name is a letter, not a key.
        orb.key(Key::Text('s'), false, false);
        orb.key(Key::Text('r'), false, false);
        assert_eq!(orb.look, deep);
        orb.key(Key::Escape, false, false);
        assert!(orb.panel.open && orb.panel.naming.is_none());

        orb.key(Key::Text('r'), false, false);
        assert_eq!(orb.look, Look::default());
        orb.panel.selected = Control::ALL.len();
        orb.key(Key::Enter, false, false);
        assert_eq!(orb.look, deep, "recalled by Enter");
        // And by a press on its row.
        orb.key(Key::Text('r'), false, false);
        orb.moved(Some([40.0, 12.0 + 10.0 + 24.0 * 7.0 + 10.0 + 24.0 + 12.0]));
        orb.pressed(Button::Left);
        assert_eq!((orb.look, orb.released()), (deep, None));
        orb.key(Key::Delete, false, false);
        assert!(orb.saved.presets.is_empty());
        assert_eq!(orb.panel.selected, Control::ALL.len() - 1);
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
}
