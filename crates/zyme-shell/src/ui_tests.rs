//! The desktop's pointer handling, driven headless through Slint's testing
//! backend: what a drag or a band asks Rust for, and which folder a drag
//! is over. Where things then go is `arrange`'s and `desktop`'s, tested
//! there.

use std::cell::RefCell;
use std::rc::Rc;

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, ModelRc, VecModel};

use crate::{Desktop, DesktopItem, ShellState};

fn icon(name: &str, col: i32, row: i32, selected: bool) -> DesktopItem {
    DesktopItem { name: name.into(), col, row, selected, ..Default::default() }
}

fn folder(name: &str, col: i32, row: i32) -> DesktopItem {
    DesktopItem { folder: true, ..icon(name, col, row, false) }
}

/// The middle of cell (col, row)'s tile, in the window: 24px in, 104px
/// apart, under the 44px bar.
fn cell_centre(col: u8, row: u8) -> (f32, f32) {
    (24.0 + f32::from(col) * 104.0 + 48.0, 44.0 + 24.0 + f32::from(row) * 104.0 + 48.0)
}

fn send(ui: &Desktop, event: WindowEvent) {
    ui.window().dispatch_event(event);
}

fn press(ui: &Desktop, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    send(ui, WindowEvent::PointerMoved { position });
    send(ui, WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
}

fn drag_to(ui: &Desktop, from: (f32, f32), to: (f32, f32)) {
    for step in 1..=4u8 {
        let t = f32::from(step) / 4.0;
        let position = LogicalPosition::new(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        send(ui, WindowEvent::PointerMoved { position });
    }
}

fn release(ui: &Desktop, x: f32, y: f32) {
    send(ui, WindowEvent::PointerReleased { position: LogicalPosition::new(x, y), button: PointerEventButton::Left });
}

#[derive(Default)]
struct Asked {
    presses: Vec<(i32, bool, bool)>,
    drops: Vec<(i32, i32, i32, i32, i32, bool)>,
    band_begins: Vec<bool>,
    bands: Vec<(i32, i32, i32, i32)>,
}

#[test]
fn drags_move_the_selection_by_cells_and_bands_select_cells() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    // The Pool at (0,0), "a" selected at (0,1), "b" at (3,2).
    let rows = VecModel::from(vec![icon("Pool", 0, 0, false), icon("a", 0, 1, true), icon("b", 3, 2, false)]);
    let state = ui.global::<ShellState>();
    state.set_desktop(ModelRc::new(rows));
    state.set_desktop_selected(1);

    let asked = Rc::new(RefCell::new(Asked::default()));
    let log = Rc::clone(&asked);
    state.on_desktop_press(move |index, ctrl, shift| log.borrow_mut().presses.push((index, ctrl, shift)));
    let log = Rc::clone(&asked);
    state.on_desktop_drop(move |index, cols, rows, over_col, over_row, copy| {
        log.borrow_mut().drops.push((index, cols, rows, over_col, over_row, copy));
    });
    let log = Rc::clone(&asked);
    state.on_desktop_band_begin(move |keep| log.borrow_mut().band_begins.push(keep));
    let log = Rc::clone(&asked);
    state.on_desktop_band(move |c0, r0, c1, r1| log.borrow_mut().bands.push((c0, r0, c1, r1)));

    // The icons start under the 44px bar, 24px in, 104px apart: "a" spans
    // x 24..120, y 172..268 in the window.
    let a = (72.0, 220.0);

    // A click on the already-selected "a" selects only it, on release.
    press(&ui, a.0, a.1);
    assert!(asked.borrow().presses.is_empty(), "a selected icon waits for the release");
    release(&ui, a.0, a.1);
    assert_eq!(asked.borrow().presses, [(1, false, false)]);

    // A Ctrl-click on it lets go of it, also on release, so Ctrl can be
    // held before dragging a selection (to copy it) without dropping it.
    send(&ui, WindowEvent::KeyPressed { text: Key::Control.into() });
    press(&ui, a.0, a.1);
    assert_eq!(asked.borrow().presses.len(), 1, "a selected icon waits for the release");
    release(&ui, a.0, a.1);
    send(&ui, WindowEvent::KeyReleased { text: Key::Control.into() });
    assert_eq!(asked.borrow().presses.last(), Some(&(1, true, false)));

    // Dragged 210px right and a little down: two cells over, same row.
    press(&ui, a.0, a.1);
    drag_to(&ui, a, (a.0 + 210.0, a.1 + 30.0));
    release(&ui, a.0 + 210.0, a.1 + 30.0);
    // Let go over the tile in cell (2, 1), which Rust finds empty.
    assert_eq!(asked.borrow().drops, [(1, 2, 0, 2, 1, false)]);
    assert_eq!(asked.borrow().presses.len(), 2, "a drag isn't a click");

    // An unselected icon is selected at once, and a drag that never
    // started moves nothing.
    press(&ui, 24.0 + 3.0 * 104.0 + 48.0, 44.0 + 24.0 + 2.0 * 104.0 + 48.0);
    assert_eq!(asked.borrow().presses.last(), Some(&(2, false, false)));
    release(&ui, 24.0 + 3.0 * 104.0 + 48.0, 44.0 + 24.0 + 2.0 * 104.0 + 48.0);
    assert_eq!(asked.borrow().drops.len(), 1);

    // A band from bare wallpaper up to the top left: the cells whose tiles
    // it touches, from (0, -1) (above the first row's tiles) to (8, 5).
    press(&ui, 900.0, 600.0);
    drag_to(&ui, (900.0, 600.0), (20.0, 50.0));
    release(&ui, 20.0, 50.0);
    assert_eq!(asked.borrow().band_begins, [false]);
    assert_eq!(asked.borrow().bands.last(), Some(&(0, -1, 8, 5)));
}

#[test]
fn drops_report_the_tile_under_the_pointer_and_ctrl() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    // The Pool at (0,0), "a" selected at (0,1), the folder "f" at (2,1).
    let rows = VecModel::from(vec![folder("Pool", 0, 0), icon("a", 0, 1, true), folder("f", 2, 1)]);
    let state = ui.global::<ShellState>();
    state.set_desktop(ModelRc::new(rows));
    state.set_desktop_selected(1);
    let drops = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&drops);
    state.on_desktop_drop(move |index, cols, rows, over_col, over_row, copy| {
        log.borrow_mut().push((index, cols, rows, over_col, over_row, copy));
    });
    // Each drag says it began, once, with whether it copies: in the panels,
    // that's when it's handed to the compositor.
    let begins = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&begins);
    state.on_desktop_drag_begin(move |copy| log.borrow_mut().push(copy));

    // Onto the folder "f": its cell, moving.
    let (a, f) = (cell_centre(0, 1), cell_centre(2, 1));
    press(&ui, a.0, a.1);
    drag_to(&ui, a, f);
    release(&ui, f.0, f.1);
    assert_eq!(drops.borrow().last(), Some(&(1, 2, 0, 2, 1, false)));

    // Onto the Pool with Ctrl held before dragging: its cell, copying, even
    // though Ctrl was let go before the drop.
    let pool = cell_centre(0, 0);
    send(&ui, WindowEvent::KeyPressed { text: Key::Control.into() });
    press(&ui, a.0, a.1);
    drag_to(&ui, a, pool);
    send(&ui, WindowEvent::KeyReleased { text: Key::Control.into() });
    release(&ui, pool.0, pool.1);
    assert_eq!(drops.borrow().last(), Some(&(1, 0, -1, 0, 0, true)));

    // Ctrl pressed only once the drag is under way doesn't copy: no keys
    // reach the shell while a drag is out over other windows, so the
    // choice is made as it begins, wherever it ends.
    press(&ui, a.0, a.1);
    drag_to(&ui, a, pool);
    send(&ui, WindowEvent::KeyPressed { text: Key::Control.into() });
    release(&ui, pool.0, pool.1);
    send(&ui, WindowEvent::KeyReleased { text: Key::Control.into() });
    assert_eq!(drops.borrow().last(), Some(&(1, 0, -1, 0, 0, false)));

    // Onto bare wallpaper inside a cell: that cell, which Rust finds empty.
    let bare = cell_centre(5, 3);
    press(&ui, a.0, a.1);
    drag_to(&ui, a, bare);
    release(&ui, bare.0, bare.1);
    assert_eq!(drops.borrow().last(), Some(&(1, 5, 2, 5, 3, false)));

    // In the gap between two tiles: over no tile, so never into a folder.
    let gap = (24.0 + 2.0 * 104.0 - 4.0, f.1);
    press(&ui, a.0, a.1);
    drag_to(&ui, a, gap);
    release(&ui, gap.0, gap.1);
    assert_eq!(drops.borrow().last(), Some(&(1, 2, 0, -1, -1, false)));
    assert_eq!(drops.borrow().len(), 5);
    assert_eq!(*begins.borrow(), [false, true, false, false, false]);
}

#[test]
fn ctrl_c_x_v_reach_the_shared_clipboard() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let rows = VecModel::from(vec![folder("Pool", 0, 0), icon("a", 0, 1, false)]);
    let state = ui.global::<ShellState>();
    state.set_desktop(ModelRc::new(rows));
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    state.on_desktop_copy(move || log.borrow_mut().push("copy".to_owned()));
    let log = Rc::clone(&asked);
    state.on_desktop_cut(move || log.borrow_mut().push("cut".to_owned()));
    let log = Rc::clone(&asked);
    state.on_desktop_paste(move |col, row| log.borrow_mut().push(format!("paste {col} {row}")));
    let ctrl = |key: &str| {
        send(&ui, WindowEvent::KeyPressed { text: Key::Control.into() });
        send(&ui, WindowEvent::KeyPressed { text: key.into() });
        send(&ui, WindowEvent::KeyReleased { text: key.into() });
        send(&ui, WindowEvent::KeyReleased { text: Key::Control.into() });
    };

    // A click on bare wallpaper gives the desktop the keyboard. With nothing
    // selected, Ctrl+V still pastes (into the first free cells), but there's
    // nothing to copy or cut.
    let bare = cell_centre(5, 3);
    press(&ui, bare.0, bare.1);
    release(&ui, bare.0, bare.1);
    ctrl("c");
    ctrl("v");
    assert_eq!(*asked.borrow(), ["paste -1 -1"]);

    // With a selection, Ctrl+C and Ctrl+X ask Rust; a plain "c" doesn't.
    state.set_desktop_selected(1);
    ctrl("c");
    ctrl("x");
    send(&ui, WindowEvent::KeyPressed { text: "c".into() });
    send(&ui, WindowEvent::KeyReleased { text: "c".into() });
    assert_eq!(*asked.borrow(), ["paste -1 -1", "copy", "cut"]);

    // While a name is being edited, the keys are the editor's.
    state.set_desktop_renaming(true);
    ctrl("v");
    assert_eq!(asked.borrow().len(), 3);
}

#[test]
fn the_trash_menu_empties_only_once_asked() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let trash = DesktopItem { trash: true, full: true, ..icon("Trash", 0, 1, true) };
    let rows = VecModel::from(vec![folder("Pool", 0, 0), trash]);
    let state = ui.global::<ShellState>();
    state.set_desktop(ModelRc::new(rows));
    state.set_desktop_selected(1);
    state.set_desktop_trash_selected(true);
    state.set_desktop_trash_full(true);
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    state.on_desktop_empty_trash(move || log.borrow_mut().push("empty"));
    let log = Rc::clone(&asked);
    state.on_desktop_open_selected(move || log.borrow_mut().push("open"));
    let key = |key: Key| {
        send(&ui, WindowEvent::KeyPressed { text: key.into() });
        send(&ui, WindowEvent::KeyReleased { text: key.into() });
    };
    let right_click = |(x, y): (f32, f32)| {
        let position = LogicalPosition::new(x, y);
        send(&ui, WindowEvent::PointerMoved { position });
        send(&ui, WindowEvent::PointerPressed { position, button: PointerEventButton::Right });
        send(&ui, WindowEvent::PointerReleased { position, button: PointerEventButton::Right });
    };

    // The Trash's menu: Open, then Empty trash, which only asks.
    right_click(cell_centre(0, 1));
    key(Key::DownArrow);
    key(Key::DownArrow);
    key(Key::Return);
    assert!(asked.borrow().is_empty(), "asked first");
    // The question's menu: Cancel lets it be.
    key(Key::DownArrow);
    key(Key::DownArrow);
    key(Key::Return);
    assert!(asked.borrow().is_empty(), "cancelled");

    // Asked again and confirmed: emptied.
    right_click(cell_centre(0, 1));
    key(Key::DownArrow);
    key(Key::DownArrow);
    key(Key::Return);
    key(Key::DownArrow);
    key(Key::Return);
    assert_eq!(*asked.borrow(), ["empty"]);

    // Nothing in it: Empty trash can't be chosen, so Down stays on Open.
    state.set_desktop_trash_full(false);
    right_click(cell_centre(0, 1));
    key(Key::DownArrow);
    key(Key::DownArrow);
    key(Key::Return);
    assert_eq!(*asked.borrow(), ["empty", "open"]);
}
