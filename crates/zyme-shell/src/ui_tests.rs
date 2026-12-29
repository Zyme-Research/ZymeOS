//! The desktop's pointer handling, driven headless through Slint's testing
//! backend: what a drag or a band asks Rust for, and which folder a drag
//! is over. Where things then go is `arrange`'s and `desktop`'s, tested
//! there.
//!
//! The look ([354]): a surface is Original until told otherwise, as with
//! nothing stored, and the tests that are master's run so, with master's
//! numbers. Where Tight bevel ([352]) measures or arranges a thing
//! differently, its own test beside master's (`…_in_tight_bevel`) sets the
//! look first and checks the Tight bevel's numbers.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, ModelRc, SharedString, VecModel};

use crate::{
    AppEntry, BackdropPanel, BarPanel, Desktop, DesktopItem, ShellState, TaskItem, TaskbarPanel, Theme, ThemeLook,
    WallpaperPanel,
};

/// The top bar's height and the taskbar's under Tight bevel ([352],
/// `Metrics.bar`, `Metrics.taskbar`); Original's are 44px each.
const BAR: f32 = 28.0;
const TASKBAR: f32 = 40.0;
const ORIGINAL_BAR: f32 = 44.0;

/// Gives a surface the Tight bevel look, as the shell does when Settings
/// stores it.
fn tight_bevel(theme: &Theme<'_>) {
    theme.set_look(ThemeLook::TightBevel);
}

fn icon(name: &str, col: i32, row: i32, selected: bool) -> DesktopItem {
    DesktopItem { name: name.into(), col, row, selected, ..Default::default() }
}

fn folder(name: &str, col: i32, row: i32) -> DesktopItem {
    DesktopItem { folder: true, ..icon(name, col, row, false) }
}

/// The middle of cell (col, row)'s tile, in the window: 24px in, 104px
/// apart, under the 44px bar (Original's).
fn cell_centre(col: u8, row: u8) -> (f32, f32) {
    cell_centre_in(ORIGINAL_BAR, col, row)
}

/// The same under a bar `bar` tall.
fn cell_centre_in(bar: f32, col: u8, row: u8) -> (f32, f32) {
    (24.0 + f32::from(col) * 104.0 + 48.0, bar + 24.0 + f32::from(row) * 104.0 + 48.0)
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
    // The launcher at (0,0), "a" selected at (0,1), "b" at (3,2).
    let rows = VecModel::from(vec![icon("Files", 0, 0, false), icon("a", 0, 1, true), icon("b", 3, 2, false)]);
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
fn drags_move_the_selection_by_cells_and_bands_select_cells_in_tight_bevel() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    tight_bevel(&ui.global::<Theme>());
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    // The launcher at (0,0), "a" selected at (0,1), "b" at (3,2).
    let rows = VecModel::from(vec![icon("Files", 0, 0, false), icon("a", 0, 1, true), icon("b", 3, 2, false)]);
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

    // The icons start under the 28px bar, 24px in, 104px apart: "a" spans
    // x 24..120, y 156..252 in the window.
    let a = (72.0, BAR + 24.0 + 104.0 + 48.0);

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
    press(&ui, 24.0 + 3.0 * 104.0 + 48.0, BAR + 24.0 + 2.0 * 104.0 + 48.0);
    assert_eq!(asked.borrow().presses.last(), Some(&(2, false, false)));
    release(&ui, 24.0 + 3.0 * 104.0 + 48.0, BAR + 24.0 + 2.0 * 104.0 + 48.0);
    assert_eq!(asked.borrow().drops.len(), 1);

    // A band from bare wallpaper up to the top left: the cells whose tiles
    // it touches, from (0, -1) (above the first row's tiles) to (8, 5).
    press(&ui, 900.0, 600.0);
    drag_to(&ui, (900.0, 600.0), (20.0, BAR + 6.0));
    release(&ui, 20.0, BAR + 6.0);
    assert_eq!(asked.borrow().band_begins, [false]);
    assert_eq!(asked.borrow().bands.last(), Some(&(0, -1, 8, 5)));
}

#[test]
fn drops_report_the_tile_under_the_pointer_and_ctrl() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    // The launcher at (0,0), "a" selected at (0,1), the folder "f" at (2,1).
    let rows = VecModel::from(vec![icon("Files", 0, 0, false), icon("a", 0, 1, true), folder("f", 2, 1)]);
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

    // Onto "f" with Ctrl held before dragging: its cell, copying, even
    // though Ctrl was let go before the drop.
    send(&ui, WindowEvent::KeyPressed { text: Key::Control.into() });
    press(&ui, a.0, a.1);
    drag_to(&ui, a, f);
    send(&ui, WindowEvent::KeyReleased { text: Key::Control.into() });
    release(&ui, f.0, f.1);
    assert_eq!(drops.borrow().last(), Some(&(1, 2, 0, 2, 1, true)));

    // Ctrl pressed only once the drag is under way doesn't copy: no keys
    // reach the shell while a drag is out over other windows, so the
    // choice is made as it begins, wherever it ends.
    press(&ui, a.0, a.1);
    drag_to(&ui, a, f);
    send(&ui, WindowEvent::KeyPressed { text: Key::Control.into() });
    release(&ui, f.0, f.1);
    send(&ui, WindowEvent::KeyReleased { text: Key::Control.into() });
    assert_eq!(drops.borrow().last(), Some(&(1, 2, 0, 2, 1, false)));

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
    let rows = VecModel::from(vec![icon("Files", 0, 0, false), icon("a", 0, 1, false)]);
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
fn ctrl_a_and_the_arrows_reach_rust_with_or_without_a_selection() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let rows = VecModel::from(vec![icon("Files", 0, 0, false), icon("a", 0, 1, false)]);
    let state = ui.global::<ShellState>();
    state.set_desktop(ModelRc::new(rows));
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    state.on_desktop_select_all(move || log.borrow_mut().push("all".to_owned()));
    let log = Rc::clone(&asked);
    state.on_desktop_step(move |cols, rows, extend| log.borrow_mut().push(format!("step {cols} {rows} {extend}")));
    let held = |modifier: Key, key: &str| {
        send(&ui, WindowEvent::KeyPressed { text: modifier.into() });
        send(&ui, WindowEvent::KeyPressed { text: key.into() });
        send(&ui, WindowEvent::KeyReleased { text: key.into() });
        send(&ui, WindowEvent::KeyReleased { text: modifier.into() });
    };
    let tap = |key: Key| {
        send(&ui, WindowEvent::KeyPressed { text: key.into() });
        send(&ui, WindowEvent::KeyReleased { text: key.into() });
    };

    // A click on bare wallpaper gives the desktop the keyboard. With nothing
    // selected, Ctrl+A and the arrows still go to Rust; a plain "a" doesn't.
    let bare = cell_centre(5, 3);
    press(&ui, bare.0, bare.1);
    release(&ui, bare.0, bare.1);
    held(Key::Control, "a");
    send(&ui, WindowEvent::KeyPressed { text: "a".into() });
    send(&ui, WindowEvent::KeyReleased { text: "a".into() });
    tap(Key::RightArrow);
    tap(Key::LeftArrow);
    tap(Key::DownArrow);
    tap(Key::UpArrow);
    assert_eq!(*asked.borrow(), ["all", "step 1 0 false", "step -1 0 false", "step 0 1 false", "step 0 -1 false"]);

    // With a selection, Shift grows it; Ctrl and an arrow is left alone.
    state.set_desktop_selected(1);
    held(Key::Shift, &SharedString::from(Key::DownArrow));
    held(Key::Control, &SharedString::from(Key::RightArrow));
    assert_eq!(asked.borrow().len(), 6);
    assert_eq!(asked.borrow().last().map(String::as_str), Some("step 0 1 true"));

    // While a name is being edited, the keys are the editor's.
    state.set_desktop_renaming(true);
    held(Key::Control, "a");
    tap(Key::LeftArrow);
    assert_eq!(asked.borrow().len(), 6);
}

#[test]
fn the_trash_menu_empties_only_once_asked() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let trash = DesktopItem { trash: true, full: true, ..icon("Trash", 0, 1, true) };
    let rows = VecModel::from(vec![icon("Files", 0, 0, false), trash]);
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

#[test]
fn the_trash_menu_empties_only_once_asked_in_tight_bevel() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    tight_bevel(&ui.global::<Theme>());
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let trash = DesktopItem { trash: true, full: true, ..icon("Trash", 0, 1, true) };
    let rows = VecModel::from(vec![icon("Files", 0, 0, false), trash]);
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
    right_click(cell_centre_in(BAR, 0, 1));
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
    right_click(cell_centre_in(BAR, 0, 1));
    key(Key::DownArrow);
    key(Key::DownArrow);
    key(Key::Return);
    key(Key::DownArrow);
    key(Key::Return);
    assert_eq!(*asked.borrow(), ["empty"]);

    // Nothing in it: Empty trash can't be chosen, so Down stays on Open.
    state.set_desktop_trash_full(false);
    right_click(cell_centre_in(BAR, 0, 1));
    key(Key::DownArrow);
    key(Key::DownArrow);
    key(Key::Return);
    assert_eq!(*asked.borrow(), ["empty", "open"]);
}

/// The start menu's Power section: Sleep asks Rust at once; Power off and
/// Restart ask first, in a sheet in the list's place; Esc and Cancel back
/// out, and only the sheet's own button (or Enter) asks Rust, with the
/// item's id.
#[test]
fn sleep_goes_at_once_and_power_off_and_restart_ask_first() {
    use i_slint_backend_testing::ElementHandle;

    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    state.on_power(move |id| log.borrow_mut().push(id.to_string()));
    let shown =
        |label: &str| ElementHandle::find_by_accessible_label(&ui, label).any(|element| element.size().width > 0.0);
    let click = |label: &str| {
        let found = ElementHandle::find_by_accessible_label(&ui, label)
            .find(|element| element.size().width > 0.0)
            .unwrap_or_else(|| panic!("{label} shows"));
        let (at, size) = (found.absolute_position(), found.size());
        let (x, y) = (at.x + size.width / 2.0, at.y + size.height / 2.0);
        press(&ui, x, y);
        release(&ui, x, y);
    };
    let key = |key: Key| {
        send(&ui, WindowEvent::KeyPressed { text: key.into() });
        send(&ui, WindowEvent::KeyReleased { text: key.into() });
    };

    // The window shape has no Power section: it's the session's alone.
    state.set_start_open(true);
    assert!(!shown("Power off"));
    state.set_start_open(false);
    state.set_power_shown(true);
    state.set_start_open(true);
    assert!(shown("Sleep") && shown("Power off") && shown("Restart"), "at the menu's bottom");
    let top = |label: &str| {
        ElementHandle::find_by_accessible_label(&ui, label)
            .find(|element| element.size().width > 0.0)
            .map_or(f32::MAX, |element| element.absolute_position().y)
    };
    assert!(top("Sleep") < top("Power off") && top("Power off") < top("Restart"), "Sleep first");

    // Sleep: no sheet, straight to Rust.
    click("Sleep");
    assert!(!shown("Sleep?") && shown("Power off"), "nothing asked");
    assert_eq!(*asked.borrow(), ["suspend"]);
    asked.borrow_mut().clear();

    // Power off asks; Esc backs out to the menu, which stays open.
    click("Power off");
    assert!(shown("Power off? Open windows will close."));
    assert!(!shown("Restart"), "the sheet takes the list's place");
    key(Key::Escape);
    assert!(!shown("Power off? Open windows will close."));
    assert!(state.get_start_open() && shown("Restart"), "back to the menu");

    // Restart asks; Cancel backs out.
    click("Restart");
    assert!(shown("Restart? Open windows will close."));
    click("Cancel");
    assert!(!shown("Restart? Open windows will close."));
    assert!(asked.borrow().is_empty(), "nothing asked of Rust yet");

    // Confirmed by the sheet's button, then by Enter.
    click("Restart");
    click("Restart");
    click("Power off");
    key(Key::Return);
    assert_eq!(*asked.borrow(), ["reboot", "poweroff"]);
}

/// The start menu's Power foot ([352]): Sleep, Restart and Power off as
/// keys in a row; Sleep asks Rust at once; Power off and Restart ask
/// first, in a sheet in the list's place; Esc and Cancel back out, and
/// only the sheet's own button (or Enter) asks Rust, with the item's id.
#[test]
fn sleep_goes_at_once_and_power_off_and_restart_ask_first_in_tight_bevel() {
    use i_slint_backend_testing::ElementHandle;

    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    tight_bevel(&ui.global::<Theme>());
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    state.on_power(move |id| log.borrow_mut().push(id.to_string()));
    let shown =
        |label: &str| ElementHandle::find_by_accessible_label(&ui, label).any(|element| element.size().width > 0.0);
    let click = |label: &str| {
        let found = ElementHandle::find_by_accessible_label(&ui, label)
            .find(|element| element.size().width > 0.0)
            .unwrap_or_else(|| panic!("{label} shows"));
        let (at, size) = (found.absolute_position(), found.size());
        let (x, y) = (at.x + size.width / 2.0, at.y + size.height / 2.0);
        press(&ui, x, y);
        release(&ui, x, y);
    };
    let key = |key: Key| {
        send(&ui, WindowEvent::KeyPressed { text: key.into() });
        send(&ui, WindowEvent::KeyReleased { text: key.into() });
    };

    // The window shape has no Power section: it's the session's alone.
    state.set_start_open(true);
    assert!(!shown("Power off"));
    state.set_start_open(false);
    state.set_power_shown(true);
    state.set_start_open(true);
    assert!(shown("Sleep") && shown("Power off") && shown("Restart"), "at the menu's bottom");
    let left = |label: &str| {
        ElementHandle::find_by_accessible_label(&ui, label)
            .find(|element| element.size().width > 0.0)
            .map_or(f32::MAX, |element| element.absolute_position().x)
    };
    assert!(left("Sleep") < left("Restart") && left("Restart") < left("Power off"), "Sleep first, Power off last");

    // Sleep: no sheet, straight to Rust.
    click("Sleep");
    assert!(!shown("Sleep?") && shown("Power off"), "nothing asked");
    assert_eq!(*asked.borrow(), ["suspend"]);
    asked.borrow_mut().clear();

    // Power off asks; Esc backs out to the menu, which stays open.
    click("Power off");
    assert!(shown("Power off? Open windows will close."));
    assert!(!shown("Restart"), "the sheet takes the list's place");
    key(Key::Escape);
    assert!(!shown("Power off? Open windows will close."));
    assert!(state.get_start_open() && shown("Restart"), "back to the menu");

    // Restart asks; Cancel backs out.
    click("Restart");
    assert!(shown("Restart? Open windows will close."));
    click("Cancel");
    assert!(!shown("Restart? Open windows will close."));
    assert!(asked.borrow().is_empty(), "nothing asked of Rust yet");

    // Confirmed by the sheet's button, then by Enter.
    click("Restart");
    click("Restart");
    click("Power off");
    key(Key::Return);
    assert_eq!(*asked.borrow(), ["reboot", "poweroff"]);
}

/// The foot's keys follow the last app in the keyboard's order ([352]):
/// Down past it picks Sleep, then Restart, then Power off, the last stop;
/// Enter presses the picked key as a click does; Up goes back out to the
/// apps, where Enter launches again.
#[test]
fn the_foot_keys_are_the_last_stops_of_the_keyboard_order() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    tight_bevel(&ui.global::<Theme>());
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    state.set_results(ModelRc::new(VecModel::from(vec![app("zyme-z", "Zed", ""), app("zyme-files", "Files", "")])));
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    state.on_power(move |id| log.borrow_mut().push(id.to_string()));
    let log = Rc::clone(&asked);
    state.on_launch(move |id| log.borrow_mut().push(id.to_string()));
    let key = |key: Key, times: usize| {
        for _ in 0..times {
            send(&ui, WindowEvent::KeyPressed { text: key.into() });
            send(&ui, WindowEvent::KeyReleased { text: key.into() });
        }
    };
    state.set_power_shown(true);
    state.set_start_open(true);

    // Past the two apps, three keys, and no further than Power off.
    key(Key::DownArrow, 6);
    key(Key::Return, 1);
    assert!(sheet_shown(&ui, "Power off? Open windows will close."), "Power off, the last stop, asks");
    key(Key::Escape, 1);
    key(Key::UpArrow, 1);
    key(Key::Return, 1);
    assert!(sheet_shown(&ui, "Restart? Open windows will close."), "Restart, the one before it");
    key(Key::Escape, 1);
    key(Key::UpArrow, 1);
    key(Key::Return, 1);
    assert_eq!(*asked.borrow(), ["suspend"], "Sleep goes at once");

    // Up out of the foot: back on the last app.
    key(Key::UpArrow, 1);
    key(Key::Return, 1);
    assert_eq!(*asked.borrow(), ["suspend", "zyme-files"]);
}

/// Whether a text (not a button) with this label shows: the confirm
/// sheet's question.
fn sheet_shown(component: &impl ComponentHandle, label: &str) -> bool {
    i_slint_backend_testing::ElementHandle::find_by_accessible_label(component, label).any(|e| e.size().width > 0.0)
}

/// The top bar's workspace cells: 22px each, 3px apart, 16px in, centred in
/// the 44px bar. A click on one asks Rust to switch to it, by its number.
#[test]
fn a_workspace_cell_clicked_asks_for_that_workspace() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    state.set_workspace(1);
    state.set_occupied(ModelRc::new(VecModel::from(vec![true, false, true, false, false])));

    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    state.on_switch_workspace(move |number| log.borrow_mut().push(number));

    let cell = |number: u8| 16.0 + f32::from(number - 1) * 25.0 + 11.0;
    for number in [3, 5, 1] {
        press(&ui, cell(number), 22.0);
        release(&ui, cell(number), 22.0);
    }
    assert_eq!(*asked.borrow(), [3, 5, 1]);

    // Past the fifth cell there's none.
    press(&ui, cell(6) + 4.0, 22.0);
    release(&ui, cell(6) + 4.0, 22.0);
    assert_eq!(asked.borrow().len(), 3);
}

/// The top bar's workspace cells ([352]): 22px each, 2px apart, in a
/// channel 6px in with 2px padding, centred in the 28px bar. A click on
/// one asks Rust to switch to it, by its number.
#[test]
fn a_workspace_cell_clicked_asks_for_that_workspace_in_tight_bevel() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    tight_bevel(&ui.global::<Theme>());
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    state.set_workspace(1);
    state.set_occupied(ModelRc::new(VecModel::from(vec![true, false, true, false, false])));

    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    state.on_switch_workspace(move |number| log.borrow_mut().push(number));

    let cell = |number: u8| 6.0 + 2.0 + f32::from(number - 1) * 24.0 + 11.0;
    let middle = BAR / 2.0;
    for number in [3, 5, 1] {
        press(&ui, cell(number), middle);
        release(&ui, cell(number), middle);
    }
    assert_eq!(*asked.borrow(), [3, 5, 1]);

    // Past the fifth cell there's none.
    press(&ui, cell(6) + 4.0, middle);
    release(&ui, cell(6) + 4.0, middle);
    assert_eq!(asked.borrow().len(), 3);
}

/// The battery cell beside the clock ([200]): none without a battery; the
/// level with no mark while discharging; an arrow while charging. The
/// states themselves are read from sample sysfs trees in `battery.rs`.
/// The look ([354]) switches an open shell at once, both ways: the bars'
/// heights, the taskbar's cells and the frost's strips (`Metrics`), and a
/// pin's mark: its Plain icon in both looks (4 December 2026), the glyph
/// only for an app with no icon.
#[test]
fn the_shell_follows_a_change_of_look_while_open() {
    use crate::Metrics;
    use i_slint_backend_testing::ElementHandle;

    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    let zed = AppEntry { glyph: "Zz".into(), icon: "z".into(), pinned: true, ..app("zyme-z", "Zed", "z") };
    state.set_taskbar(ModelRc::new(VecModel::from(vec![pin_cell(zed)])));
    let cell = || {
        let cell = ElementHandle::find_by_accessible_label(&ui, "Zed")
            .find(|e| e.size().width > 0.0)
            .expect("the pin's cell shows");
        (cell.absolute_position().x, cell.absolute_position().y, cell.size().width, cell.size().height)
    };
    let glyph = || ElementHandle::find_by_accessible_label(&ui, "Zz").any(|e| e.size().width > 0.0);
    let metrics = ui.global::<Metrics>();

    assert_eq!((metrics.get_bar(), metrics.get_taskbar()), (44.0, 44.0), "Original: nothing stored");
    assert_eq!(cell(), (52.0, 757.0, 44.0, 43.0), "after the 52px start button, the bar's height under its line");
    assert!(!glyph(), "Original draws the icon too");

    tight_bevel(&ui.global::<Theme>());
    assert_eq!((metrics.get_bar(), metrics.get_taskbar()), (BAR, TASKBAR));
    assert_eq!(cell(), (63.0, 765.0, 38.0, 30.0), "a 38 × 30px key after the start key and the rule");
    assert!(!glyph(), "Tight bevel draws the icon");

    ui.global::<Theme>().set_look(ThemeLook::Original);
    assert_eq!(cell(), (52.0, 757.0, 44.0, 43.0), "and back");
    assert!(!glyph());
}

/// The desktop's folder, Files' launcher, the Trash, empty and full, and
/// the apps pinned there ([519]): one thin desktop set in every look,
/// `ZDesktopIcon` at 48px, never the small `ZIcon`; an app with no icon
/// keeps its glyph.
#[test]
fn the_desktop_draws_the_thin_set_in_every_look() {
    use i_slint_backend_testing::ElementHandle;

    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let launcher = DesktopItem { launcher: true, icon: "files".into(), ..icon("Files", 0, 0, false) };
    let trash = |full: bool, row: i32| DesktopItem { trash: true, full, ..icon("Trash", 0, row, false) };
    let pin = |name: &str, drawn: &str, glyph: &str, row: i32| DesktopItem {
        app: true,
        icon: drawn.into(),
        glyph: glyph.into(),
        ..icon(name, 2, row, false)
    };
    let rows = vec![
        launcher,
        trash(false, 1),
        trash(true, 2),
        folder("Folder", 1, 0),
        icon("a.txt", 1, 1, false),
        pin("Print", "print", "Pr", 0),
        pin("Zed", "z", "Zz", 1),
        pin("Bare", "", "Ba", 2),
    ];
    let state = ui.global::<ShellState>();
    let drawn =
        |kind: &str| ElementHandle::find_by_element_type_name(&ui, kind).filter(|e| e.size().width > 0.0).count();
    let glyph = |text: &str| ElementHandle::find_by_accessible_label(&ui, text).any(|e| e.size().width > 0.0);

    for look in [ThemeLook::Original, ThemeLook::TightBevel, ThemeLook::Custom, ThemeLook::Original] {
        ui.global::<Theme>().set_look(look);
        // The bars' own small icons (the start key's logo) aren't the desktop's.
        state.set_desktop(ModelRc::default());
        let bars = drawn("ZIcon");
        state.set_desktop(ModelRc::new(VecModel::from(rows.clone())));
        assert_eq!(
            (drawn("ZDesktopIcon"), drawn("ZIcon")),
            (6, bars),
            "{look:?}: the launcher, both Trashes, the folder and two pins, never a file, never a small icon"
        );
        assert!(glyph("Ba") && !glyph("Pr") && !glyph("Zz"), "{look:?}: only the app with no icon shows its glyph");
    }
    assert_eq!(
        ElementHandle::find_by_element_type_name(&ui, "ZDesktopIcon").next().map(|e| e.size().width),
        Some(48.0),
        "at 48px"
    );
}

#[test]
fn the_battery_shows_beside_the_clock_only_where_there_is_one() {
    use i_slint_backend_testing::ElementHandle;

    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    state.set_clock("Tue 10 Nov 16:20".into());
    let found =
        |label: &str| ElementHandle::find_by_accessible_label(&ui, label).find(|element| element.size().width > 0.0);

    // None: a machine with no battery shows nothing.
    assert!(found("Battery 0%").is_none());

    // Discharging, at 57%.
    state.set_battery_percent(57);
    state.set_battery_shown(true);
    let cell = found("Battery 57%").expect("the cell shows");
    let clock_x = 1280.0 - 16.0;
    assert!(cell.absolute_position().x + cell.size().width < clock_x, "left of the clock");

    // Charging, at 81%: the mark.
    state.set_battery_percent(81);
    state.set_battery_charging(true);
    assert!(found("Battery 81%, charging").is_some());

    // Low at 7%, discharging: still the cell, in the alarm colour.
    state.set_battery_percent(7);
    state.set_battery_charging(false);
    state.set_battery_low(true);
    assert!(found("Battery 7%").is_some());

    state.set_battery_shown(false);
    assert!(found("Battery 7%").is_none(), "gone again");
}

/// The logo ([217], [221]): centred on the background at an eighth of the
/// screen's width (Medium), a twelfth (Small) or a quarter (Large), never
/// past its own 2000 pixels, gone when switched off; dark ink on a light
/// ground.
#[test]
fn the_logo_is_centred_sized_and_switched_on_and_off() {
    use i_slint_backend_testing::ElementHandle;
    use zyme_settings::background::LogoSize;

    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    let state = ui.global::<ShellState>();
    let logo = || ElementHandle::find_by_accessible_label(&ui, "ZymeOS").find(|element| element.size().width > 0.0);

    ui.window().set_size(LogicalSize::new(1920.0, 1080.0));
    let shown = logo().expect("on by default");
    let (at, size) = (shown.absolute_position(), shown.size());
    assert_eq!(size.width, 240.0, "an eighth of the width");
    assert_eq!(size.height, 66.0, "its proportions kept (2000 by 550)");
    assert_eq!((at.x, at.y), (840.0, 507.0), "centred");

    for (size, width) in [(LogoSize::Small, 160.0), (LogoSize::Large, 480.0), (LogoSize::Medium, 240.0)] {
        state.set_wallpaper_logo_share(size.share());
        assert_eq!(logo().expect("shown").size().width, width, "{size:?}");
    }

    state.set_wallpaper_logo_share(LogoSize::Large.share());
    ui.window().set_size(LogicalSize::new(10000.0, 4000.0));
    assert_eq!(logo().expect("shown").size().width, 2000.0, "never past its pixels");

    // The theme's ink follows the ground, and the logo takes it on a light one.
    let theme = ui.global::<Theme>();
    assert!(!theme.get_light());
    theme.set_ground(slint::Color::from_rgb_u8(0xe8, 0xe4, 0xd8));
    assert!(theme.get_light());
    assert_eq!(theme.get_ink(), slint::Color::from_rgb_u8(0x1a, 0x1a, 0x1a));

    state.set_wallpaper_logo(false);
    assert!(logo().is_none(), "switched off");
    state.set_wallpaper_logo(true);
    assert!(logo().is_some(), "and on again");

    // Its look ([238]): Dark is drawn as Light is; Glass is in the picture
    // Rust worked out, so the UI draws none over it.
    state.set_wallpaper_logo_look("dark".into());
    assert!(logo().is_some(), "dark");
    state.set_wallpaper_logo_look("glass".into());
    assert!(logo().is_none(), "glass is the wallpaper's own");
    state.set_wallpaper_logo_look("light".into());
    assert!(logo().is_some(), "light again");
}

/// A right-click at (x, y), in the window's coordinates.
fn right_click(window: &slint::Window, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Right });
    window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Right });
}

/// A left click on the shown element labelled `label`, if there is one.
fn click_label(component: &impl ComponentHandle, label: &str) -> bool {
    use i_slint_backend_testing::ElementHandle;

    let Some(found) = ElementHandle::find_by_accessible_label(component, label).find(|e| e.size().width > 0.0) else {
        return false;
    };
    let (at, size) = (found.absolute_position(), found.size());
    let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let window = component.window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    true
}

/// The shown menu items (buttons) labelled `label`: how many, and the first
/// one's top.
fn shown_labels(component: &impl ComponentHandle, label: &str) -> (usize, f32) {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};

    let shown: Vec<_> = ElementHandle::find_by_accessible_label(component, label)
        .filter(|e| e.size().width > 0.0 && e.accessible_role() == Some(AccessibleRole::Button))
        .collect();
    (shown.len(), shown.first().map_or(f32::NAN, |e| e.absolute_position().y))
}

fn docs_asked(state: &ShellState<'_>) -> Rc<RefCell<Vec<String>>> {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    state.on_show_docs(move |entry| log.borrow_mut().push(entry.to_string()));
    asked
}

fn app(id: &str, name: &str, docs: &str) -> AppEntry {
    AppEntry {
        id: id.into(),
        name: name.into(),
        glyph: "Ap".into(),
        icon: "".into(),
        docs: docs.into(),
        pinned: false,
        on_desktop: false,
    }
}

/// A taskbar cell for an app with a window and no pin.
fn open_cell(app: AppEntry) -> TaskItem {
    TaskItem { tag: app.name.clone(), app, window: "7".into(), open: true, focused: false }
}

/// A bare taskbar cell: a pin with no window, as it's drawn.
fn pin_cell(app: AppEntry) -> TaskItem {
    TaskItem { tag: app.name.clone(), app, window: SharedString::new(), open: false, focused: false }
}

/// "Show documentation" ([264]): a right-click on the top bar, a workspace
/// cell, the taskbar (a cell or its empty stretch) and the logo each offer
/// that one item, labelled exactly so, and choosing it asks Rust for the
/// piece's entry under `shell/`. Escape and a press elsewhere close it
/// without asking.
#[test]
fn the_desktop_pieces_show_their_documentation() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    state.set_taskbar(ModelRc::new(VecModel::from(vec![open_cell(app("zyme-z", "Zed", "z"))])));
    let asked = docs_asked(&state);

    // The logo is the first 52px of the taskbar; Z's cell the 44px after.
    let pieces = [
        ((640.0, 22.0), "shell/top-bar"),
        ((16.0 + 25.0 + 11.0, 22.0), "shell/workspaces"),
        ((640.0, 778.0), "shell/taskbar"),
        ((52.0 + 22.0, 778.0), "shell/taskbar"),
        ((26.0, 778.0), "shell/start-menu"),
    ];
    for ((x, y), entry) in pieces {
        assert_eq!(shown_labels(&ui, "Show documentation").0, 0, "closed before {entry}");
        right_click(ui.window(), x, y);
        assert_eq!(shown_labels(&ui, "Show documentation").0, 1, "offered on {entry}");
        assert!(click_label(&ui, "Show documentation"));
        assert_eq!(asked.borrow().last().map(String::as_str), Some(entry));
    }
    assert_eq!(asked.borrow().len(), pieces.len());
    assert!(!state.get_start_open(), "the logo's right-click doesn't open the menu");

    // Escape closes it, as a press outside does, and nothing is asked.
    right_click(ui.window(), 640.0, 22.0);
    send(&ui, WindowEvent::KeyPressed { text: Key::Escape.into() });
    send(&ui, WindowEvent::KeyReleased { text: Key::Escape.into() });
    assert_eq!(shown_labels(&ui, "Show documentation").0, 0);
    right_click(ui.window(), 640.0, 778.0);
    press(&ui, 900.0, 400.0);
    release(&ui, 900.0, 400.0);
    assert_eq!(shown_labels(&ui, "Show documentation").0, 0);
    assert_eq!(asked.borrow().len(), pieces.len());
}

/// "Show documentation" ([264]): a right-click on the top bar, a workspace
/// cell, the taskbar (a cell or its empty stretch) and the logo each offer
/// that one item, labelled exactly so, and choosing it asks Rust for the
/// piece's entry under `shell/`. Escape and a press elsewhere close it
/// without asking.
#[test]
fn the_desktop_pieces_show_their_documentation_in_tight_bevel() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    tight_bevel(&ui.global::<Theme>());
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    state.set_taskbar(ModelRc::new(VecModel::from(vec![open_cell(app("zyme-z", "Zed", "z"))])));
    let asked = docs_asked(&state);

    // The start key is 44px from 5px in; Z's cell the 38px from 63px
    // (past the key, the rule and a 6px gap each side).
    let (top, foot) = (BAR / 2.0, 800.0 - TASKBAR / 2.0);
    let pieces = [
        ((640.0, top), "shell/top-bar"),
        ((8.0 + 24.0 + 11.0, top), "shell/workspaces"),
        ((640.0, foot), "shell/taskbar"),
        ((63.0 + 19.0, foot), "shell/taskbar"),
        ((5.0 + 22.0, foot), "shell/start-menu"),
    ];
    for ((x, y), entry) in pieces {
        assert_eq!(shown_labels(&ui, "Show documentation").0, 0, "closed before {entry}");
        right_click(ui.window(), x, y);
        assert_eq!(shown_labels(&ui, "Show documentation").0, 1, "offered on {entry}");
        assert!(click_label(&ui, "Show documentation"));
        assert_eq!(asked.borrow().last().map(String::as_str), Some(entry));
    }
    assert_eq!(asked.borrow().len(), pieces.len());
    assert!(!state.get_start_open(), "the logo's right-click doesn't open the menu");

    // Escape closes it, as a press outside does, and nothing is asked.
    right_click(ui.window(), 640.0, top);
    send(&ui, WindowEvent::KeyPressed { text: Key::Escape.into() });
    send(&ui, WindowEvent::KeyReleased { text: Key::Escape.into() });
    assert_eq!(shown_labels(&ui, "Show documentation").0, 0);
    right_click(ui.window(), 640.0, foot);
    press(&ui, 900.0, 400.0);
    release(&ui, 900.0, 400.0);
    assert_eq!(shown_labels(&ui, "Show documentation").0, 0);
    assert_eq!(asked.borrow().len(), pieces.len());
}

/// The start menu: right-clicking an app with a page offers "Show
/// documentation", which closes the menu and asks for the app's entry; an
/// app without a page isn't offered it (its menu holds the pin's item
/// alone, [307]).
#[test]
fn a_start_menu_app_shows_its_documentation_only_with_a_page() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    state.set_results(ModelRc::new(VecModel::from(vec![app("zyme-z", "Zed", "z"), app("stray", "Stray", "")])));
    let asked = docs_asked(&state);
    let opened = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&opened);
    state.on_set_start_open(move |open| log.borrow_mut().push(open));
    state.set_start_open(true);

    // The rows' names, Z's first under APPS and Stray's below it.
    let middle = |label: &str| {
        use i_slint_backend_testing::ElementHandle;
        let found = ElementHandle::find_by_accessible_label(&ui, label)
            .find(|e| e.size().width > 0.0)
            .unwrap_or_else(|| panic!("{label} is listed"));
        found.absolute_position().y + found.size().height / 2.0
    };
    let (first, second) = (middle("Zed"), middle("Stray"));
    assert!(first < second);

    right_click(ui.window(), 100.0, second);
    assert_eq!(shown_labels(&ui, "Show documentation").0, 0, "no page, not offered");
    assert_eq!(shown_labels(&ui, "Pin to taskbar").0, 1, "the pin's item alone");
    send(&ui, WindowEvent::KeyPressed { text: Key::Escape.into() });
    send(&ui, WindowEvent::KeyReleased { text: Key::Escape.into() });
    assert!(opened.borrow().is_empty(), "Escape closed the app's menu, not the start menu");

    right_click(ui.window(), 100.0, first);
    let (count, below) = shown_labels(&ui, "Show documentation");
    assert_eq!(count, 1);
    assert!(below > shown_labels(&ui, "Pin to taskbar").1, "last, under the pin's item");
    assert!(click_label(&ui, "Show documentation"));
    assert_eq!(*asked.borrow(), ["z"]);
    assert_eq!(*opened.borrow(), [false], "the start menu closes");
}

/// The start menu on a short surface ([287]): more apps than fit, so the
/// menu stops at the space between the bars, the list scrolls (the arrow
/// keys carry the picked row into view) and POWER stays in view.
#[test]
fn a_start_menu_taller_than_the_screen_scrolls_and_keeps_power_in_view() {
    use i_slint_backend_testing::ElementHandle;

    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 400.0));
    let state = ui.global::<ShellState>();
    let apps: Vec<AppEntry> = (0..30).map(|n| app(&format!("zyme-a{n}"), &format!("App {n:02}"), "")).collect();
    state.set_results(ModelRc::new(VecModel::from(apps)));
    state.set_power_shown(true);
    state.set_start_open(true);

    // The menu's own box: the bar's 44px above it, the taskbar's below.
    let (bar, taskbar) = (44.0, 44.0);
    let find =
        |label: &str| ElementHandle::find_by_accessible_label(&ui, label).find(|element| element.size().width > 0.0);
    // Whole inside the menu: between the top bar and the taskbar's line.
    let in_view = |label: &str| {
        find(label).is_some_and(|e| {
            let (y, h) = (e.absolute_position().y, e.size().height);
            y >= bar && y + h <= 400.0 - taskbar + 0.5
        })
    };
    assert!(in_view("Sleep") && in_view("Power off") && in_view("Restart"), "POWER is in view");
    assert!(in_view("App 00"), "the list starts at the top");
    assert!(!in_view("App 29"), "and doesn't all fit");

    // The wheel scrolls the list; POWER doesn't move.
    let power_at = find("Sleep").map(|e| e.absolute_position().y);
    let at = LogicalPosition::new(100.0, 200.0);
    send(&ui, WindowEvent::PointerMoved { position: at });
    send(&ui, WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: -2000.0 });
    assert!(in_view("App 29"), "the wheel reached the last app");
    assert_eq!(find("Sleep").map(|e| e.absolute_position().y), power_at, "POWER stays pinned");
    send(&ui, WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: 4000.0 });
    assert!(in_view("App 00"), "and back to the first");

    // Down carries the picked row into view, all the way to the last.
    for _ in 0..29 {
        send(&ui, WindowEvent::KeyPressed { text: Key::DownArrow.into() });
        send(&ui, WindowEvent::KeyReleased { text: Key::DownArrow.into() });
    }
    assert!(in_view("App 29"), "Down reached the last app");
    assert!(in_view("Restart"), "POWER still shows");
    for _ in 0..29 {
        send(&ui, WindowEvent::KeyPressed { text: Key::UpArrow.into() });
        send(&ui, WindowEvent::KeyReleased { text: Key::UpArrow.into() });
    }
    assert!(in_view("App 00"), "Up reached the first again");
}

/// The start menu on a short surface ([287]): more apps than fit, so the
/// menu stops at the space between the bars, the list scrolls (the arrow
/// keys carry the picked row into view) and POWER stays in view.
#[test]
fn a_start_menu_taller_than_the_screen_scrolls_and_keeps_power_in_view_in_tight_bevel() {
    use i_slint_backend_testing::ElementHandle;

    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    tight_bevel(&ui.global::<Theme>());
    ui.window().set_size(LogicalSize::new(1280.0, 400.0));
    let state = ui.global::<ShellState>();
    let apps: Vec<AppEntry> = (0..30).map(|n| app(&format!("zyme-a{n}"), &format!("App {n:02}"), "")).collect();
    state.set_results(ModelRc::new(VecModel::from(apps)));
    state.set_power_shown(true);
    state.set_start_open(true);

    // The menu's own box: the bar above it, the taskbar below.
    let (bar, taskbar) = (BAR, TASKBAR);
    let find =
        |label: &str| ElementHandle::find_by_accessible_label(&ui, label).find(|element| element.size().width > 0.0);
    // Whole inside the menu: between the top bar and the taskbar's line.
    let in_view = |label: &str| {
        find(label).is_some_and(|e| {
            let (y, h) = (e.absolute_position().y, e.size().height);
            y >= bar && y + h <= 400.0 - taskbar + 0.5
        })
    };
    assert!(in_view("Sleep") && in_view("Power off") && in_view("Restart"), "POWER is in view");
    assert!(in_view("App 00"), "the list starts at the top");
    assert!(!in_view("App 29"), "and doesn't all fit");

    // The wheel scrolls the list; POWER doesn't move.
    let power_at = find("Sleep").map(|e| e.absolute_position().y);
    let at = LogicalPosition::new(100.0, 200.0);
    send(&ui, WindowEvent::PointerMoved { position: at });
    send(&ui, WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: -2000.0 });
    assert!(in_view("App 29"), "the wheel reached the last app");
    assert_eq!(find("Sleep").map(|e| e.absolute_position().y), power_at, "POWER stays pinned");
    send(&ui, WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: 4000.0 });
    assert!(in_view("App 00"), "and back to the first");

    // Down carries the picked row into view, all the way to the last.
    for n in 1..30 {
        send(&ui, WindowEvent::KeyPressed { text: Key::DownArrow.into() });
        send(&ui, WindowEvent::KeyReleased { text: Key::DownArrow.into() });
        assert!(in_view(&format!("App {n:02}")), "Down {n}: the picked row is whole in view");
    }
    assert!(in_view("App 29"), "Down reached the last app");
    assert!(in_view("Restart"), "POWER still shows");
    for n in (0..29).rev() {
        send(&ui, WindowEvent::KeyPressed { text: Key::UpArrow.into() });
        send(&ui, WindowEvent::KeyReleased { text: Key::UpArrow.into() });
        assert!(in_view(&format!("App {n:02}")), "Up to {n}: the picked row is whole in view");
    }
    assert!(in_view("App 00"), "Up reached the first again");
}

/// [351] Holding Down from the first app to the last, and Up back, leaves
/// the picked row whole in view at every step, on the session's menu
/// surface, for rows with icons and without, at several heights.
#[test]
fn the_picked_row_stays_in_view_at_every_step_on_the_menu_surface() {
    use crate::MenuPanel;
    use i_slint_backend_testing::ElementHandle;

    i_slint_backend_testing::init_no_event_loop();
    // In both looks ([354]): [351]'s fix is the list's, not the look's.
    // Where the list starts: under Original's 44px search row (its
    // hairline inside it); under Tight bevel's search field (the body's top, 8px,
    // 24px, 6px).
    let looks = [(ThemeLook::Original, 44.0), (ThemeLook::TightBevel, 4.0 + 3.0 + 1.0 + 8.0 + 24.0 + 6.0)];
    for ((icon, height), (look, top)) in [("", 300.0), ("terminal", 300.0), ("terminal", 333.0), ("files", 417.0)]
        .into_iter()
        .flat_map(|case| looks.map(|look| (case, look)))
    {
        let ui = MenuPanel::new().expect("the menu's surface");
        ui.global::<Theme>().set_look(look);
        ui.window().set_size(LogicalSize::new(1280.0, height));
        let state = ui.global::<ShellState>();
        let apps: Vec<AppEntry> = (0..30)
            .map(|n| AppEntry { icon: icon.into(), ..app(&format!("zyme-a{n}"), &format!("App {n:02}"), "") })
            .collect();
        state.set_results(ModelRc::new(VecModel::from(apps)));
        state.set_power_shown(true);
        state.set_start_open(true);

        let whole = |n: usize| {
            let label = format!("App {n:02}");
            let power = ElementHandle::find_by_accessible_label(&ui, "Sleep").find(|e| e.size().width > 0.0);
            let floor = power.map_or(height, |e| e.absolute_position().y);
            ElementHandle::find_by_accessible_label(&ui, &label).find(|e| e.size().width > 0.0).is_some_and(|e| {
                let (y, h) = (e.absolute_position().y, e.size().height);
                y >= top - 0.5 && y + h <= floor + 0.5
            })
        };
        let step = |key: Key| {
            ui.window().dispatch_event(WindowEvent::KeyPressed { text: key.into() });
            ui.window().dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        };
        assert!(whole(0), "{look:?} {icon:?}@{height}: the first row shows");
        for n in 1..30 {
            step(Key::DownArrow);
            assert!(whole(n), "{look:?} {icon:?}@{height}: Down to {n}: the picked row is whole in view");
        }
        for n in (0..29).rev() {
            step(Key::UpArrow);
            assert!(whole(n), "{look:?} {icon:?}@{height}: Up to {n}: the picked row is whole in view");
        }
    }
}

/// The same in the session's shape: the menu's own surface, between the
/// bars, holds the menu to its height.
#[test]
fn the_sessions_start_menu_surface_holds_the_menu_to_its_height() {
    use crate::MenuPanel;
    use i_slint_backend_testing::ElementHandle;

    i_slint_backend_testing::init_no_event_loop();
    let ui = MenuPanel::new().expect("the menu's surface");
    ui.window().set_size(LogicalSize::new(1280.0, 300.0));
    let state = ui.global::<ShellState>();
    let apps: Vec<AppEntry> = (0..30).map(|n| app(&format!("zyme-a{n}"), &format!("App {n:02}"), "")).collect();
    state.set_results(ModelRc::new(VecModel::from(apps)));
    state.set_power_shown(true);
    state.set_start_open(true);
    let bottom = |label: &str| {
        ElementHandle::find_by_accessible_label(&ui, label)
            .find(|e| e.size().width > 0.0)
            .map(|e| e.absolute_position().y + e.size().height)
    };
    let restart = bottom("Restart").expect("POWER shows");
    assert!(restart <= 300.0, "inside the surface: {restart}");
    assert!(bottom("App 29").is_none_or(|b| b > 300.0 || b < 0.0), "the list is cut, not the surface");
}

/// In the session the bars are surfaces of their own, which get no keyboard
/// and hear no press on another surface: the menu fits in the bar, and
/// closes when the pointer leaves it. The taskbar's stays in the bar itself,
/// below the headroom that takes no input.
#[test]
fn the_bars_own_surfaces_show_documentation_too() {
    i_slint_backend_testing::init_no_event_loop();
    let bar = BarPanel::new().expect("the bar's surface");
    bar.window().set_size(LogicalSize::new(1280.0, 44.0));
    let asked = docs_asked(&bar.global::<ShellState>());
    right_click(bar.window(), 16.0 + 2.0 * 25.0 + 11.0, 22.0);
    assert_eq!(shown_labels(&bar, "Show documentation").0, 1, "fits in 44px");
    assert!(click_label(&bar, "Show documentation"));
    assert_eq!(*asked.borrow(), ["shell/workspaces"]);

    right_click(bar.window(), 640.0, 22.0);
    bar.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(660.0, 30.0) });
    assert_eq!(shown_labels(&bar, "Show documentation").0, 1);
    bar.window().dispatch_event(WindowEvent::PointerExited);
    assert_eq!(shown_labels(&bar, "Show documentation").0, 0, "the pointer left");

    let taskbar = TaskbarPanel::new().expect("the taskbar's surface");
    taskbar.window().set_size(LogicalSize::new(1280.0, 80.0));
    let asked = docs_asked(&taskbar.global::<ShellState>());
    right_click(taskbar.window(), 26.0, 58.0);
    let (count, top) = shown_labels(&taskbar, "Show documentation");
    assert_eq!(count, 1);
    assert!(top >= 36.0, "in the bar, not the headroom: {top}");
    assert!(click_label(&taskbar, "Show documentation"));
    assert_eq!(*asked.borrow(), ["shell/start-menu"]);
}

/// In the session the bars are surfaces of their own, which get no keyboard
/// and hear no press on another surface: the menu fits in the bar, and
/// closes when the pointer leaves it. The taskbar's stays in the bar itself,
/// below the headroom that takes no input.
#[test]
fn the_bars_own_surfaces_show_documentation_too_in_tight_bevel() {
    i_slint_backend_testing::init_no_event_loop();
    let bar = BarPanel::new().expect("the bar's surface");
    tight_bevel(&bar.global::<Theme>());
    bar.window().set_size(LogicalSize::new(1280.0, BAR));
    let asked = docs_asked(&bar.global::<ShellState>());
    right_click(bar.window(), 8.0 + 2.0 * 24.0 + 11.0, BAR / 2.0);
    assert_eq!(shown_labels(&bar, "Show documentation").0, 1, "fits in 28px");
    assert!(click_label(&bar, "Show documentation"));
    assert_eq!(*asked.borrow(), ["shell/workspaces"]);

    right_click(bar.window(), 640.0, BAR / 2.0);
    bar.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(660.0, 20.0) });
    assert_eq!(shown_labels(&bar, "Show documentation").0, 1);
    bar.window().dispatch_event(WindowEvent::PointerExited);
    assert_eq!(shown_labels(&bar, "Show documentation").0, 0, "the pointer left");

    let taskbar = TaskbarPanel::new().expect("the taskbar's surface");
    tight_bevel(&taskbar.global::<Theme>());
    taskbar.window().set_size(LogicalSize::new(1280.0, TASKBAR + 36.0));
    let asked = docs_asked(&taskbar.global::<ShellState>());
    right_click(taskbar.window(), 5.0 + 22.0, 36.0 + TASKBAR / 2.0);
    let (count, top) = shown_labels(&taskbar, "Show documentation");
    assert_eq!(count, 1);
    assert!(top >= 36.0, "in the bar, not the headroom: {top}");
    assert!(click_label(&taskbar, "Show documentation"));
    assert_eq!(*asked.borrow(), ["shell/start-menu"]);
}

/// "Show documentation" on a desktop icon ([266]): offered, last and under
/// a line, only while Rust names the selection's entry (one of Zyme's kinds
/// of file), and choosing it asks for that entry. A plain file's menu
/// doesn't have it.
#[test]
fn a_zyme_kind_of_file_on_the_desktop_shows_its_documentation() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let rows = VecModel::from(vec![icon("Files", 0, 0, false), icon("collage.zyme", 0, 1, true)]);
    let state = ui.global::<ShellState>();
    state.set_desktop(ModelRc::new(rows));
    state.set_desktop_selected(1);
    let asked = docs_asked(&state);
    let (x, y) = cell_centre(0, 1);

    // A plain file: Open, Copy, Cut, Rename, Move to trash, and nothing more.
    right_click(ui.window(), x, y);
    assert_eq!(shown_labels(&ui, "Move to trash").0, 1);
    assert_eq!(shown_labels(&ui, "Show documentation").0, 0, "a plain file offers nothing");
    send(&ui, WindowEvent::KeyPressed { text: Key::Escape.into() });
    send(&ui, WindowEvent::KeyReleased { text: Key::Escape.into() });

    // A piece: the item, below Move to trash.
    state.set_desktop_docs("files/piece".into());
    right_click(ui.window(), x, y);
    let (count, below) = shown_labels(&ui, "Show documentation");
    assert_eq!(count, 1);
    assert!(below > shown_labels(&ui, "Move to trash").1, "last in the menu");
    assert!(click_label(&ui, "Show documentation"));
    assert_eq!(*asked.borrow(), ["files/piece"]);
}

/// Each frosted strip a component shows: its top, and its size.
fn frosts(component: &impl ComponentHandle) -> Vec<(f32, f32, f32)> {
    use i_slint_backend_testing::ElementHandle;

    ElementHandle::find_by_accessible_label(component, "Frosted wallpaper")
        .map(|e| (e.absolute_position().y, e.size().width, e.size().height))
        .collect()
}

/// The bars as frosted glass ([304]): given the wallpaper's blurred strips,
/// each bar draws its own under its ground, at the bar's size; given none
/// it draws the ground alone, as [243] has it. The same on the bars' own
/// surfaces, where the taskbar's strip stays in the bar, below the headroom.
#[test]
fn each_bar_draws_its_frost_under_its_ground_only_when_given_one() {
    use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

    i_slint_backend_testing::init_no_event_loop();
    let strip = |width, height| Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::new(width, height));

    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    assert!(frosts(&ui).is_empty(), "none until Rust makes them");
    state.set_bars_opacity(0.7);
    assert!(frosts(&ui).is_empty(), "see-through alone is not frosted");

    state.set_bar_frost(strip(1280, 44));
    assert_eq!(frosts(&ui), [(0.0, 1280.0, 44.0)], "the top bar's, the bar's size");
    state.set_taskbar_frost(strip(1280, 44));
    assert_eq!(frosts(&ui), [(0.0, 1280.0, 44.0), (756.0, 1280.0, 44.0)], "and the taskbar's, at the foot");
    // Made at another scale, it's drawn at the bar's size all the same.
    state.set_bar_frost(strip(2560, 88));
    assert_eq!(frosts(&ui)[0], (0.0, 1280.0, 44.0));

    state.set_bar_frost(Image::default());
    state.set_taskbar_frost(Image::default());
    assert!(frosts(&ui).is_empty(), "switched off: the ground alone again");

    let bar = BarPanel::new().expect("the bar's surface");
    bar.window().set_size(LogicalSize::new(1280.0, 44.0));
    assert!(frosts(&bar).is_empty());
    bar.global::<ShellState>().set_bar_frost(strip(1280, 44));
    bar.global::<ShellState>().set_taskbar_frost(strip(1280, 44));
    assert_eq!(frosts(&bar), [(0.0, 1280.0, 44.0)], "its own strip only");

    let taskbar = TaskbarPanel::new().expect("the taskbar's surface");
    taskbar.window().set_size(LogicalSize::new(1280.0, 80.0));
    taskbar.global::<ShellState>().set_bar_frost(strip(1280, 44));
    assert!(frosts(&taskbar).is_empty(), "the top bar's is not the taskbar's");
    taskbar.global::<ShellState>().set_taskbar_frost(strip(1280, 44));
    assert_eq!(frosts(&taskbar), [(36.0, 1280.0, 44.0)], "in the bar, not the headroom above it");
}

/// The bars as frosted glass ([304]): given the wallpaper's blurred strips,
/// each bar draws its own under its ground, at the bar's size; given none
/// it draws the ground alone, as [243] has it. The same on the bars' own
/// surfaces, where the taskbar's strip stays in the bar, below the headroom.
#[test]
fn each_bar_draws_its_frost_under_its_ground_only_when_given_one_in_tight_bevel() {
    use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

    i_slint_backend_testing::init_no_event_loop();
    let strip = |width, height| Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::new(width, height));

    let ui = Desktop::new().expect("the desktop");
    tight_bevel(&ui.global::<Theme>());
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    assert!(frosts(&ui).is_empty(), "none until Rust makes them");
    state.set_bars_opacity(0.7);
    assert!(frosts(&ui).is_empty(), "see-through alone is not frosted");

    state.set_bar_frost(strip(1280, 28));
    assert_eq!(frosts(&ui), [(0.0, 1280.0, BAR)], "the top bar's, the bar's size");
    state.set_taskbar_frost(strip(1280, 40));
    assert_eq!(frosts(&ui), [(0.0, 1280.0, BAR), (800.0 - TASKBAR, 1280.0, TASKBAR)], "and the taskbar's, at the foot");
    // Made at another scale, it's drawn at the bar's size all the same.
    state.set_bar_frost(strip(2560, 56));
    assert_eq!(frosts(&ui)[0], (0.0, 1280.0, BAR));

    state.set_bar_frost(Image::default());
    state.set_taskbar_frost(Image::default());
    assert!(frosts(&ui).is_empty(), "switched off: the ground alone again");

    let bar = BarPanel::new().expect("the bar's surface");
    tight_bevel(&bar.global::<Theme>());
    bar.window().set_size(LogicalSize::new(1280.0, BAR));
    assert!(frosts(&bar).is_empty());
    bar.global::<ShellState>().set_bar_frost(strip(1280, 28));
    bar.global::<ShellState>().set_taskbar_frost(strip(1280, 40));
    assert_eq!(frosts(&bar), [(0.0, 1280.0, BAR)], "its own strip only");

    // The taskbar's surface: the bar and 36px of headroom above it.
    let taskbar = TaskbarPanel::new().expect("the taskbar's surface");
    tight_bevel(&taskbar.global::<Theme>());
    taskbar.window().set_size(LogicalSize::new(1280.0, TASKBAR + 36.0));
    taskbar.global::<ShellState>().set_bar_frost(strip(1280, 28));
    assert!(frosts(&taskbar).is_empty(), "the top bar's is not the taskbar's");
    taskbar.global::<ShellState>().set_taskbar_frost(strip(1280, 40));
    assert_eq!(frosts(&taskbar), [(36.0, 1280.0, TASKBAR)], "in the bar, not the headroom above it");
}

/// The taskbar's pins ([307]), through the UI: pinned from the start
/// menu's right-click, kept in a `settings.json` of the test's own, shown
/// before the open windows' cells, started or raised by a click, unpinned
/// from the pin's right-click. The shell's side is stood in for by
/// `Stand`: the same `Bar`, `pins::set` and settings
/// follower the shell uses, and a list of windows where the compositor
/// would be. Nothing here talks to a compositor.
mod pinning {
    use std::fs;
    use std::path::PathBuf;

    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    use zyme_settings::Store;
    use zyme_settings::taskbar::{AREA, Taskbar};

    use super::*;
    use crate::apps::AppInfo;
    use crate::desktop::{self, Icons, Open};
    use crate::pins::tests::installed;
    use crate::pins::{self, Bar, Press};
    use crate::toplevels::Window;
    use crate::wallpaper::Follower;
    use crate::{MenuPanel, matching};
    use zyme_filing::clipboard::Clipboard;
    use zyme_thumbs::Thumbnailer;

    /// A folder of its own for a `settings.json`, gone after: never the
    /// real config folder.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("zyme-shell-pins-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch");
            Scratch(dir)
        }

        fn store(&self) -> Store {
            Store::at(self.0.join("zyme").join(zyme_settings::store::FILE))
        }

        /// The pins as the file has them.
        fn pins(&self) -> Vec<String> {
            Taskbar::read(&self.store().read().expect("read")).pins
        }

        /// The desktop's pins as the file has them ([511]).
        fn desktop_pins(&self) -> Vec<String> {
            zyme_settings::desktop::Desktop::read(&self.store().read().expect("read")).pins
        }

        /// The file written by someone else: Settings, or a hand.
        fn write(&self, pins: &[&str]) {
            let taskbar = Taskbar { pins: pins.iter().map(|pin| (*pin).to_owned()).collect() };
            self.store().change(|settings| settings.set_area(AREA, &taskbar).expect("serialise")).expect("write");
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// The shell around the window shape, as far as pins go: Files and Z
    /// installed, the settings followed, and a compositor that is a list.
    struct Stand {
        ui: Desktop,
        registry: Vec<AppInfo>,
        settings: RefCell<Follower>,
        bar: RefCell<Bar>,
        windows: RefCell<Vec<Window>>,
        /// The id the next window opened gets, as a compositor gives one.
        next: Cell<u64>,
        started: RefCell<Vec<String>>,
        /// The windows raised, by the key their cell carried.
        raised: RefCell<Vec<String>>,
    }

    impl Stand {
        /// The shell started: what's stored is shown.
        fn start(store: Store) -> Rc<Stand> {
            Stand::start_in(store, ThemeLook::Original)
        }

        /// The same in `look` ([354]).
        fn start_in(store: Store, look: ThemeLook) -> Rc<Stand> {
            let ui = Desktop::new().expect("the desktop");
            ui.global::<Theme>().set_look(look);
            ui.window().set_size(LogicalSize::new(1280.0, 800.0));
            let stand = Rc::new(Stand {
                ui,
                registry: vec![installed("files", "Files", "Fi"), installed("z", "Zed", "Zz")],
                settings: RefCell::new(Follower::new(Some(store))),
                bar: RefCell::default(),
                windows: RefCell::default(),
                next: Cell::new(1),
                started: RefCell::default(),
                raised: RefCell::default(),
            });
            let state = stand.ui.global::<ShellState>();
            let weak = Rc::downgrade(&stand);
            state.on_activate(move |window| {
                if let Some(stand) = weak.upgrade() {
                    stand.activate(&window);
                }
            });
            let weak = Rc::downgrade(&stand);
            state.on_set_pinned(move |id, pinned| {
                if let Some(stand) = weak.upgrade() {
                    stand.set_pinned(&id, pinned);
                }
            });
            let weak = Rc::downgrade(&stand);
            state.on_pin_pressed(move |id| {
                if let Some(stand) = weak.upgrade() {
                    stand.press_pin(&id);
                }
            });
            stand.follow();
            stand
        }

        /// The shell's tick: the pins as stored now.
        fn follow(&self) {
            self.settings.borrow_mut().poll((0, 0));
            let pins = self.settings.borrow().pins();
            self.bar.borrow_mut().set_pins(pins);
            self.show();
        }

        fn show(&self) {
            let mut bar = self.bar.borrow_mut();
            bar.set_windows(self.windows.borrow().clone());
            let state = self.ui.global::<ShellState>();
            state.set_taskbar(ModelRc::new(VecModel::from(bar.cells(&self.registry))));
            state.set_results(ModelRc::new(VecModel::from(matching(&self.registry, "", &bar, &[]))));
        }

        fn set_pinned(&self, id: &str, pinned: bool) {
            let app = self.registry.iter().find(|app| app.id == id).expect("an installed app");
            let store = self.settings.borrow().store().cloned().expect("a store");
            pins::set(&store, app, pinned).expect("written");
            self.follow();
        }

        fn press_pin(&self, id: &str) {
            let press = self.bar.borrow().press(id);
            match press {
                Press::Start => {
                    self.started.borrow_mut().push(id.to_owned());
                    self.open(id);
                }
                Press::Raise(window) => self.activate(&window.to_string()),
            }
        }

        /// A cell with a window clicked: the shell asks for that window,
        /// and the compositor raises it, focused.
        fn activate(&self, key: &str) {
            self.raised.borrow_mut().push(key.to_owned());
            let mut windows = self.windows.borrow_mut();
            if windows.iter().any(|window| window.id.to_string() == key) {
                windows.iter_mut().for_each(|window| window.activated = window.id.to_string() == key);
            }
            drop(windows);
            self.show();
        }

        /// The compositor's part: a window of `id` opens and takes focus.
        /// Returns its key.
        fn open(&self, id: &str) -> String {
            let window = self.next.replace(self.next.get() + 1);
            let mut windows = self.windows.borrow_mut();
            windows.iter_mut().for_each(|window| window.activated = false);
            windows.push(Window { id: window, app_id: id.to_owned(), title: String::new(), activated: true });
            drop(windows);
            self.show();
            window.to_string()
        }

        /// The compositor's part: window `key` takes this title.
        fn retitle(&self, key: &str, title: &str) {
            for window in self.windows.borrow_mut().iter_mut().filter(|window| window.id.to_string() == key) {
                title.clone_into(&mut window.title);
            }
            self.show();
        }

        fn close(&self, id: &str) {
            self.windows.borrow_mut().retain(|window| window.app_id != id);
            self.show();
        }
    }

    /// The taskbar's cells named `name`, left to right: each one's left
    /// edge, its width, and its state as assistive technology hears it.
    fn cells(component: &impl ComponentHandle, name: &str) -> Vec<(f32, f32, String)> {
        let mut found: Vec<_> = ElementHandle::find_by_accessible_label(component, name)
            .filter(|e| e.size().width > 0.0 && e.accessible_role() == Some(AccessibleRole::Button))
            .map(|e| {
                let state = e.accessible_description().map(|described| described.to_string()).unwrap_or_default();
                (e.absolute_position().x, e.size().width, state)
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found
    }

    fn states(component: &impl ComponentHandle, name: &str) -> Vec<String> {
        cells(component, name).into_iter().map(|(_, _, state)| state).collect()
    }

    /// A left click at (x, y), in the window's coordinates.
    fn click(window: &slint::Window, x: f32, y: f32) {
        let position = LogicalPosition::new(x, y);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    }

    /// The middle of the `index`th cell named `name`, along the bar.
    fn cell_middle(component: &impl ComponentHandle, name: &str, index: usize) -> f32 {
        let (x, width, _) =
            cells(component, name).into_iter().nth(index).unwrap_or_else(|| panic!("{name} has a cell"));
        x + width / 2.0
    }

    /// The middle of the start menu's row for the app named `name`.
    fn row_middle(component: &impl ComponentHandle, name: &str) -> f32 {
        let row = ElementHandle::find_by_accessible_label(component, name)
            .find(|e| e.size().width > 0.0 && e.accessible_role() != Some(AccessibleRole::Button))
            .unwrap_or_else(|| panic!("{name} is listed"));
        row.absolute_position().y + row.size().height / 2.0
    }

    /// The top and bottom of the shown menu item labelled `label`.
    fn item_span(component: &impl ComponentHandle, label: &str) -> (f32, f32) {
        let item = ElementHandle::find_by_accessible_label(component, label)
            .find(|e| e.size().width > 0.0 && e.accessible_role() == Some(AccessibleRole::Button))
            .unwrap_or_else(|| panic!("{label} is offered"));
        (item.absolute_position().y, item.absolute_position().y + item.size().height)
    }

    fn escape(window: &slint::Window) {
        window.dispatch_event(WindowEvent::KeyPressed { text: Key::Escape.into() });
        window.dispatch_event(WindowEvent::KeyReleased { text: Key::Escape.into() });
    }

    /// The whole of it, in the window shape: nothing pinned by default; Z
    /// pinned from the start menu shows after the logo; it survives a
    /// restart of the shell; a click starts it; its window shows as the
    /// pin, marked open; a click then raises that window instead of
    /// starting a second; a second window gets its own cell after the pin,
    /// each raising its own window ([391]); the pin's
    /// right-click unpins it, beside Show documentation; unpinned, it
    /// leaves with its last window.
    #[test]
    fn an_app_pinned_from_the_start_menu_lives_on_the_taskbar_until_unpinned() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new("life");
        let bar_y = 778.0;

        {
            let stand = Stand::start(scratch.store());
            let ui = &stand.ui;
            let state = ui.global::<ShellState>();
            assert!(cells(ui, "Zed").is_empty() && cells(ui, "Files").is_empty(), "nothing is pinned by default");
            assert!(!scratch.store().file().exists(), "and nothing is written until something is");

            state.set_start_open(true);
            let row = row_middle(ui, "Zed");
            right_click(ui.window(), 100.0, row);
            assert_eq!(shown_labels(ui, "Pin to taskbar").0, 1);
            assert!(item_span(ui, "Pin to taskbar").1 <= item_span(ui, "Show documentation").0, "above it");
            assert!(click_label(ui, "Pin to taskbar"));
            assert_eq!(scratch.pins(), ["zyme-z"], "kept in settings.json");
            assert!(state.get_start_open(), "the start menu stays open");
            assert_eq!(cells(ui, "Zed"), [(52.0, 44.0, "Pinned, closed".to_owned())], "after the logo");

            // Pinned, its item unpins.
            right_click(ui.window(), 100.0, row);
            assert_eq!(shown_labels(ui, "Pin to taskbar").0, 0);
            assert_eq!(shown_labels(ui, "Unpin from taskbar").0, 1);
            escape(ui.window());
            assert_eq!(scratch.pins(), ["zyme-z"], "Escape chose nothing");
        }

        // The shell again, from the same file.
        let stand = Stand::start(scratch.store());
        let ui = &stand.ui;
        let state = ui.global::<ShellState>();
        let asked = docs_asked(&state);
        assert_eq!(states(ui, "Zed"), ["Pinned, closed"], "the pin survives a restart");

        // A click starts it, and its window shows as the pin.
        click(ui.window(), cell_middle(ui, "Zed", 0), bar_y);
        assert_eq!(*stand.started.borrow(), ["zyme-z"]);
        assert_eq!(states(ui, "Zed"), ["Pinned, focused"], "one cell: the pin, open");

        // Files opens beside it, after the pin, and takes the focus.
        stand.open("zyme-files");
        assert_eq!(states(ui, "Zed"), ["Pinned, open"]);
        assert_eq!(cells(ui, "Files"), [(96.0, 44.0, "Not pinned, focused".to_owned())]);

        // A click on the pin now raises Z's window; nothing more is started.
        click(ui.window(), cell_middle(ui, "Zed", 0), bar_y);
        assert_eq!(*stand.raised.borrow(), ["1"], "Z's window, the first opened");
        assert_eq!(stand.started.borrow().len(), 1, "no second Z");
        assert_eq!(states(ui, "Zed"), ["Pinned, focused"]);
        assert_eq!(states(ui, "Files"), ["Not pinned, open"]);

        // A second window of Z gets a cell of its own, directly after the
        // pin, before Files ([391]).
        let second = stand.open("zyme-z");
        assert_eq!(states(ui, "Zed"), ["Pinned, open", "Not pinned, focused"]);
        assert!(cell_middle(ui, "Zed", 1) < cell_middle(ui, "Files", 0));
        click(ui.window(), cell_middle(ui, "Zed", 0), bar_y);
        assert_eq!(states(ui, "Zed"), ["Pinned, focused", "Not pinned, open"], "the pin raises its own window");
        click(ui.window(), cell_middle(ui, "Zed", 1), bar_y);
        assert_eq!(states(ui, "Zed"), ["Pinned, open", "Not pinned, focused"], "and the second cell the second");
        assert_eq!(*stand.raised.borrow(), ["1", "1", second.as_str()]);

        // The pin's right-click: Unpin from taskbar, beside Show documentation.
        right_click(ui.window(), cell_middle(ui, "Zed", 0), bar_y);
        assert_eq!(shown_labels(ui, "Unpin from taskbar").0, 1);
        assert!(item_span(ui, "Unpin from taskbar").1 <= item_span(ui, "Show documentation").0);
        assert!(item_span(ui, "Show documentation").1 <= 800.0, "inside the window");
        assert!(click_label(ui, "Show documentation"));
        assert_eq!(*asked.borrow(), ["shell/taskbar"]);
        assert_eq!(scratch.pins(), ["zyme-z"]);

        right_click(ui.window(), cell_middle(ui, "Zed", 0), bar_y);
        assert!(click_label(ui, "Unpin from taskbar"));
        assert!(scratch.pins().is_empty(), "gone from settings.json");
        assert_eq!(states(ui, "Files"), ["Not pinned, open"]);
        assert_eq!(states(ui, "Zed"), ["Not pinned, open", "Not pinned, focused"], "its windows keep their cells");
        assert!(cell_middle(ui, "Zed", 1) < cell_middle(ui, "Files", 0), "together, and first: Z opened first");
        stand.close("zyme-z");
        assert!(cells(ui, "Zed").is_empty(), "and it leaves with them");
        assert_eq!(stand.started.borrow().len(), 1);
    }

    /// The whole of it, in the window shape: nothing pinned by default; Z
    /// pinned from the start menu shows after the logo; it survives a
    /// restart of the shell; a click starts it; its window shows as the
    /// pin, marked open; a click then raises that window instead of
    /// starting a second; a second window gets its own cell after the pin,
    /// each raising its own window ([391]); the pin's
    /// right-click unpins it, beside Show documentation; unpinned, it
    /// leaves with its last window.
    #[test]
    fn an_app_pinned_from_the_start_menu_lives_on_the_taskbar_until_unpinned_in_tight_bevel() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new("life-bevel");
        let bar_y = 800.0 - TASKBAR / 2.0;

        {
            let stand = Stand::start_in(scratch.store(), ThemeLook::TightBevel);
            let ui = &stand.ui;
            let state = ui.global::<ShellState>();
            assert!(cells(ui, "Zed").is_empty() && cells(ui, "Files").is_empty(), "nothing is pinned by default");
            assert!(!scratch.store().file().exists(), "and nothing is written until something is");

            state.set_start_open(true);
            let row = row_middle(ui, "Zed");
            right_click(ui.window(), 100.0, row);
            assert_eq!(shown_labels(ui, "Pin to taskbar").0, 1);
            assert!(item_span(ui, "Pin to taskbar").1 <= item_span(ui, "Show documentation").0, "above it");
            assert!(click_label(ui, "Pin to taskbar"));
            assert_eq!(scratch.pins(), ["zyme-z"], "kept in settings.json");
            assert!(state.get_start_open(), "the start menu stays open");
            assert_eq!(cells(ui, "Zed"), [(63.0, 38.0, "Pinned, closed".to_owned())], "after the logo");

            // Pinned, its item unpins.
            right_click(ui.window(), 100.0, row);
            assert_eq!(shown_labels(ui, "Pin to taskbar").0, 0);
            assert_eq!(shown_labels(ui, "Unpin from taskbar").0, 1);
            escape(ui.window());
            assert_eq!(scratch.pins(), ["zyme-z"], "Escape chose nothing");
        }

        // The shell again, from the same file.
        let stand = Stand::start_in(scratch.store(), ThemeLook::TightBevel);
        let ui = &stand.ui;
        let state = ui.global::<ShellState>();
        let asked = docs_asked(&state);
        assert_eq!(states(ui, "Zed"), ["Pinned, closed"], "the pin survives a restart");

        // A click starts it, and its window shows as the pin.
        click(ui.window(), cell_middle(ui, "Zed", 0), bar_y);
        assert_eq!(*stand.started.borrow(), ["zyme-z"]);
        assert_eq!(states(ui, "Zed"), ["Pinned, focused"], "one cell: the pin, open");

        // Files opens beside it, after the pin, and takes the focus.
        stand.open("zyme-files");
        assert_eq!(states(ui, "Zed"), ["Pinned, open"]);
        assert_eq!(cells(ui, "Files"), [(104.0, 38.0, "Not pinned, focused".to_owned())]);

        // A click on the pin now raises Z's window; nothing more is started.
        click(ui.window(), cell_middle(ui, "Zed", 0), bar_y);
        assert_eq!(*stand.raised.borrow(), ["1"], "Z's window, the first opened");
        assert_eq!(stand.started.borrow().len(), 1, "no second Z");
        assert_eq!(states(ui, "Zed"), ["Pinned, focused"]);
        assert_eq!(states(ui, "Files"), ["Not pinned, open"]);

        // A second window of Z gets a cell of its own, directly after the
        // pin, before Files ([391]).
        let second = stand.open("zyme-z");
        assert_eq!(states(ui, "Zed"), ["Pinned, open", "Not pinned, focused"]);
        assert!(cell_middle(ui, "Zed", 1) < cell_middle(ui, "Files", 0));
        click(ui.window(), cell_middle(ui, "Zed", 0), bar_y);
        assert_eq!(states(ui, "Zed"), ["Pinned, focused", "Not pinned, open"], "the pin raises its own window");
        click(ui.window(), cell_middle(ui, "Zed", 1), bar_y);
        assert_eq!(states(ui, "Zed"), ["Pinned, open", "Not pinned, focused"], "and the second cell the second");
        assert_eq!(*stand.raised.borrow(), ["1", "1", second.as_str()]);

        // The pin's right-click: Unpin from taskbar, beside Show documentation.
        right_click(ui.window(), cell_middle(ui, "Zed", 0), bar_y);
        assert_eq!(shown_labels(ui, "Unpin from taskbar").0, 1);
        assert!(item_span(ui, "Unpin from taskbar").1 <= item_span(ui, "Show documentation").0);
        assert!(item_span(ui, "Show documentation").1 <= 800.0, "inside the window");
        assert!(click_label(ui, "Show documentation"));
        assert_eq!(*asked.borrow(), ["shell/taskbar"]);
        assert_eq!(scratch.pins(), ["zyme-z"]);

        right_click(ui.window(), cell_middle(ui, "Zed", 0), bar_y);
        assert!(click_label(ui, "Unpin from taskbar"));
        assert!(scratch.pins().is_empty(), "gone from settings.json");
        assert_eq!(states(ui, "Files"), ["Not pinned, open"]);
        assert_eq!(states(ui, "Zed"), ["Not pinned, open", "Not pinned, focused"], "its windows keep their cells");
        assert!(cell_middle(ui, "Zed", 1) < cell_middle(ui, "Files", 0), "together, and first: Z opened first");
        stand.close("zyme-z");
        assert!(cells(ui, "Zed").is_empty(), "and it leaves with them");
        assert_eq!(stand.started.borrow().len(), 1);
    }

    /// One cell for each window ([391]), in `look`: two windows of an app
    /// with no pin are two cells, side by side however the others opened;
    /// a click on each raises its own window and lights its own key; the
    /// hover tag says the window's title, or the app's name without one.
    fn two_windows_of_an_unpinned_app_are_two_cells(look: ThemeLook, bar_y: f32) {
        let scratch = Scratch::new(&format!("two-{look:?}"));
        let stand = Stand::start_in(scratch.store(), look);
        let ui = &stand.ui;
        let first = stand.open("zyme-files");
        let z = stand.open("zyme-z");
        let second = stand.open("zyme-files");
        assert_eq!(states(ui, "Files"), ["Not pinned, open", "Not pinned, focused"]);
        assert!(cell_middle(ui, "Files", 1) < cell_middle(ui, "Zed", 0), "the second sits by the first");

        click(ui.window(), cell_middle(ui, "Files", 0), bar_y);
        assert_eq!(states(ui, "Files"), ["Not pinned, focused", "Not pinned, open"]);
        click(ui.window(), cell_middle(ui, "Zed", 0), bar_y);
        assert_eq!(states(ui, "Files"), ["Not pinned, open", "Not pinned, open"]);
        click(ui.window(), cell_middle(ui, "Files", 1), bar_y);
        assert_eq!(states(ui, "Files"), ["Not pinned, open", "Not pinned, focused"]);
        assert_eq!(*stand.raised.borrow(), [first.as_str(), z.as_str(), second.as_str()], "each its own window");
        assert!(stand.started.borrow().is_empty());

        // The hover tag: the window's title where it has one.
        // (The start menu's rows are labelled too, so the tag is counted.)
        let tags = |text: &str| {
            ElementHandle::find_by_accessible_label(ui, text)
                .filter(|e| e.size().width > 0.0 && e.accessible_role() != Some(AccessibleRole::Button))
                .count()
        };
        let away = LogicalPosition::new(640.0, 400.0);
        ui.window().dispatch_event(WindowEvent::PointerMoved { position: away });
        let names = tags("Files");
        stand.retitle(&first, "~/Zyme/Pictures");
        ui.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(cell_middle(ui, "Files", 0), bar_y),
        });
        assert_eq!((tags("~/Zyme/Pictures"), tags("Files")), (1, names), "the title, not the name");
        ui.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(cell_middle(ui, "Files", 1), bar_y),
        });
        assert_eq!((tags("~/Zyme/Pictures"), tags("Files")), (0, names + 1), "the untitled one: its app's name");
        ui.window().dispatch_event(WindowEvent::PointerMoved { position: away });
    }

    #[test]
    fn two_windows_of_an_unpinned_app_are_two_cells_each_raising_its_own() {
        i_slint_backend_testing::init_no_event_loop();
        two_windows_of_an_unpinned_app_are_two_cells(ThemeLook::Original, 778.0);
    }

    #[test]
    fn two_windows_of_an_unpinned_app_are_two_cells_each_raising_its_own_in_tight_bevel() {
        i_slint_backend_testing::init_no_event_loop();
        two_windows_of_an_unpinned_app_are_two_cells(ThemeLook::TightBevel, 800.0 - TASKBAR / 2.0);
    }

    /// A pin whose app isn't installed isn't shown and stays in the list,
    /// through pinning and unpinning the others; and the taskbar follows
    /// the file when someone else writes it.
    #[test]
    fn a_pin_for_an_app_that_is_not_installed_is_kept_and_not_shown() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new("gone");
        scratch.write(&["zyme-gone", "zyme-files"]);
        let stand = Stand::start(scratch.store());
        let ui = &stand.ui;
        assert_eq!(cells(ui, "Files"), [(52.0, 44.0, "Pinned, closed".to_owned())], "the first cell: Gone has none");

        stand.set_pinned("zyme-z", true);
        assert_eq!(scratch.pins(), ["zyme-gone", "zyme-files", "zyme-z"], "in the order pinned");
        assert!(cell_middle(ui, "Zed", 0) > cell_middle(ui, "Files", 0));
        stand.set_pinned("zyme-files", false);
        assert_eq!(scratch.pins(), ["zyme-gone", "zyme-z"], "the missing app's pin stays");
        assert_eq!(cells(ui, "Zed"), [(52.0, 44.0, "Pinned, closed".to_owned())]);

        scratch.write(&["zyme-files"]);
        stand.follow();
        assert_eq!(states(ui, "Files"), ["Pinned, closed"], "followed live");
        assert!(cells(ui, "Zed").is_empty());
    }

    /// A pin whose app isn't installed isn't shown and stays in the list,
    /// through pinning and unpinning the others; and the taskbar follows
    /// the file when someone else writes it.
    #[test]
    fn a_pin_for_an_app_that_is_not_installed_is_kept_and_not_shown_in_tight_bevel() {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new("gone-bevel");
        scratch.write(&["zyme-gone", "zyme-files"]);
        let stand = Stand::start_in(scratch.store(), ThemeLook::TightBevel);
        let ui = &stand.ui;
        assert_eq!(cells(ui, "Files"), [(63.0, 38.0, "Pinned, closed".to_owned())], "the first cell: Gone has none");

        stand.set_pinned("zyme-z", true);
        assert_eq!(scratch.pins(), ["zyme-gone", "zyme-files", "zyme-z"], "in the order pinned");
        assert!(cell_middle(ui, "Zed", 0) > cell_middle(ui, "Files", 0));
        stand.set_pinned("zyme-files", false);
        assert_eq!(scratch.pins(), ["zyme-gone", "zyme-z"], "the missing app's pin stays");
        assert_eq!(cells(ui, "Zed"), [(63.0, 38.0, "Pinned, closed".to_owned())]);

        scratch.write(&["zyme-files"]);
        stand.follow();
        assert_eq!(states(ui, "Files"), ["Pinned, closed"], "followed live");
        assert!(cells(ui, "Zed").is_empty());
    }

    fn crowd(count: u16) -> ModelRc<TaskItem> {
        let cells: Vec<TaskItem> = (0..count)
            .map(|n| TaskItem {
                app: AppEntry { pinned: n < 3, ..app(&format!("zyme-a{n}"), &format!("App {n:03}"), "") },
                window: if n % 2 == 0 { n.to_string().into() } else { SharedString::new() },
                tag: format!("App {n:03}").into(),
                open: n % 2 == 0,
                focused: n == 4,
            })
            .collect();
        ModelRc::new(VecModel::from(cells))
    }

    /// Where the cell named `name` is: its left edge and its width.
    fn span(component: &impl ComponentHandle, name: &str) -> (f32, f32) {
        let (x, width, _) = cells(component, name).into_iter().next().unwrap_or_else(|| panic!("{name} has a cell"));
        (x, width)
    }

    /// Nothing is cut off when the pins and windows outgrow the bar: the
    /// cells shrink together, never below the width two letters need, and
    /// past that they scroll, by the wheel or the arrows at their ends,
    /// until every one has been shown whole. The same in a narrow window
    /// and on the session's own surface.
    #[test]
    fn a_crowded_taskbar_shrinks_its_cells_then_scrolls_them() {
        i_slint_backend_testing::init_no_event_loop();
        let ui = Desktop::new().expect("the desktop");
        ui.window().set_size(LogicalSize::new(1280.0, 800.0));
        let state = ui.global::<ShellState>();
        let arrows = |ui: &Desktop| shown_labels(ui, "Earlier apps").0 + shown_labels(ui, "More apps").0;

        // Twenty fit as they are: 44px each, after the 52px logo.
        state.set_taskbar(crowd(20));
        assert_eq!(span(&ui, "App 000"), (52.0, 44.0));
        assert_eq!(span(&ui, "App 019"), (52.0 + 19.0 * 44.0, 44.0));
        assert_eq!(arrows(&ui), 0);

        // Forty don't: each takes a fortieth of the room, all in the bar.
        state.set_taskbar(crowd(40));
        let (first, width) = span(&ui, "App 000");
        assert_eq!(first, 52.0);
        assert!((width - 1228.0 / 40.0).abs() < 0.01 && width >= 28.0, "{width}");
        let (last, width) = span(&ui, "App 039");
        assert!(last + width <= 1280.01, "the last cell ends inside the bar: {last} + {width}");
        assert_eq!(arrows(&ui), 0, "nothing to scroll");

        // The name over a cell at the bar's end stays inside the window.
        ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(1272.0, 778.0) });
        let tag = ElementHandle::find_by_accessible_label(&ui, "App 039")
            .find(|e| e.size().width > 0.0 && e.accessible_role() != Some(AccessibleRole::Button))
            .expect("the hovered cell's name");
        assert!(tag.absolute_position().y < 756.0, "above the bar");
        assert!(tag.absolute_position().x + tag.size().width <= 1280.0, "not past the window's edge");
        ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(640.0, 400.0) });

        // A hundred: 28px each and no narrower, between two arrows, scrolling.
        state.set_taskbar(crowd(100));
        assert_eq!(arrows(&ui), 2);
        // Shown whole between the arrows; a cell scrolled out of the bar
        // isn't there to find at all.
        let whole = |ui: &Desktop, name: &str, right: f32| {
            cells(ui, name).first().is_some_and(|(x, width, _)| {
                assert!((width - 28.0).abs() < 0.01, "{name} is {width} wide");
                *x >= 52.0 + 20.0 - 0.01 && x + width <= right - 20.0 + 0.01
            })
        };
        assert!(whole(&ui, "App 000", 1280.0) && !whole(&ui, "App 099", 1280.0));

        // The wheel over the bar reaches the last, and back.
        let at = LogicalPosition::new(640.0, 778.0);
        ui.window().dispatch_event(WindowEvent::PointerMoved { position: at });
        ui.window().dispatch_event(WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: -9000.0 });
        assert!(whole(&ui, "App 099", 1280.0) && !whole(&ui, "App 000", 1280.0), "the wheel reached the last");
        ui.window().dispatch_event(WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: 9000.0 });
        assert!(whole(&ui, "App 000", 1280.0));

        // The arrows step a screenful of whole cells: every cell is shown
        // whole on some step, so none is ever out of reach.
        let mut seen = [false; 100];
        for _ in 0..10 {
            for (n, seen) in seen.iter_mut().enumerate() {
                *seen |= whole(&ui, &format!("App {n:03}"), 1280.0);
            }
            assert!(click_label(&ui, "More apps"));
        }
        assert!(seen.iter().all(|seen| *seen), "every cell was shown whole");
        assert!(whole(&ui, "App 099", 1280.0), "the arrow reached the end");
        for _ in 0..10 {
            assert!(click_label(&ui, "Earlier apps"));
        }
        assert!(whole(&ui, "App 000", 1280.0), "and the start again");

        // Fewer again: the arrows go and the cells are back.
        state.set_taskbar(crowd(5));
        assert_eq!(arrows(&ui), 0);
        assert_eq!(span(&ui, "App 004"), (52.0 + 4.0 * 44.0, 44.0));

        // A narrow window scrolls sooner.
        state.set_taskbar(crowd(20));
        ui.window().set_size(LogicalSize::new(400.0, 800.0));
        assert_eq!(arrows(&ui), 2);
        assert!(whole(&ui, "App 000", 400.0) && !whole(&ui, "App 019", 400.0));

        // The session's own surface: the same bar.
        let taskbar = TaskbarPanel::new().expect("the taskbar's surface");
        taskbar.window().set_size(LogicalSize::new(1280.0, 80.0));
        taskbar.global::<ShellState>().set_taskbar(crowd(100));
        assert_eq!(shown_labels(&taskbar, "More apps").0, 1);
        let at = LogicalPosition::new(640.0, 58.0);
        taskbar.window().dispatch_event(WindowEvent::PointerMoved { position: at });
        taskbar.window().dispatch_event(WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: -9000.0 });
        let (x, width) = span(&taskbar, "App 099");
        assert!(x >= 72.0 - 0.01 && x + width <= 1260.01, "the last cell, whole: {x} + {width}");
    }

    /// Nothing is cut off when the pins and windows outgrow the bar: the
    /// cells shrink together, never below the width two letters need, and
    /// past that they scroll, by the wheel or the arrows at their ends,
    /// until every one has been shown whole. The same in a narrow window
    /// and on the session's own surface.
    #[test]
    fn a_crowded_taskbar_shrinks_its_cells_then_scrolls_them_in_tight_bevel() {
        i_slint_backend_testing::init_no_event_loop();
        let ui = Desktop::new().expect("the desktop");
        tight_bevel(&ui.global::<Theme>());
        ui.window().set_size(LogicalSize::new(1280.0, 800.0));
        let state = ui.global::<ShellState>();
        let arrows = |ui: &Desktop| shown_labels(ui, "Earlier apps").0 + shown_labels(ui, "More apps").0;

        // Twenty fit as they are ([352]): 38px each, 3px apart, from 63px
        // (past the start key, the rule and a gap each side).
        state.set_taskbar(crowd(20));
        assert_eq!(span(&ui, "App 000"), (63.0, 38.0));
        assert_eq!(span(&ui, "App 019"), (63.0 + 19.0 * 41.0, 38.0));
        assert_eq!(arrows(&ui), 0);

        // Thirty-two don't: each takes a share of the room (1212px, to 5px
        // short of the edge), gaps and all, every one in the bar.
        state.set_taskbar(crowd(32));
        let (first, width) = span(&ui, "App 000");
        assert_eq!(first, 63.0);
        assert!((width - (1215.0 / 32.0 - 3.0)).abs() < 0.01 && width >= 28.0, "{width}");
        let (last, width) = span(&ui, "App 031");
        assert!(last + width <= 1275.01, "the last cell ends inside the bar: {last} + {width}");
        assert_eq!(arrows(&ui), 0, "nothing to scroll");

        // The name over a cell at the bar's end stays inside the window.
        ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(1268.0, 780.0) });
        let tag = ElementHandle::find_by_accessible_label(&ui, "App 031")
            .find(|e| e.size().width > 0.0 && e.accessible_role() != Some(AccessibleRole::Button))
            .expect("the hovered cell's name");
        assert!(tag.absolute_position().y < 800.0 - TASKBAR, "above the bar");
        assert!(tag.absolute_position().x + tag.size().width <= 1280.0, "not past the window's edge");
        ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(640.0, 400.0) });

        // A hundred: 28px each and no narrower, between two arrows, scrolling.
        state.set_taskbar(crowd(100));
        assert_eq!(arrows(&ui), 2);
        // Shown whole between the arrows; a cell scrolled out of the bar
        // isn't there to find at all.
        let whole = |ui: &Desktop, name: &str, right: f32| {
            cells(ui, name).first().is_some_and(|(x, width, _)| {
                assert!((width - 28.0).abs() < 0.01, "{name} is {width} wide");
                // Between the arrows: 20px keys, 3px from the cells.
                *x >= 63.0 + 23.0 - 0.01 && x + width <= right - 5.0 - 23.0 + 0.01
            })
        };
        assert!(whole(&ui, "App 000", 1280.0) && !whole(&ui, "App 099", 1280.0));

        // The wheel over the bar reaches the last, and back.
        let at = LogicalPosition::new(640.0, 780.0);
        ui.window().dispatch_event(WindowEvent::PointerMoved { position: at });
        ui.window().dispatch_event(WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: -9000.0 });
        assert!(whole(&ui, "App 099", 1280.0) && !whole(&ui, "App 000", 1280.0), "the wheel reached the last");
        ui.window().dispatch_event(WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: 9000.0 });
        assert!(whole(&ui, "App 000", 1280.0));

        // The arrows step a screenful of whole cells: every cell is shown
        // whole on some step, so none is ever out of reach.
        let mut seen = [false; 100];
        for _ in 0..10 {
            for (n, seen) in seen.iter_mut().enumerate() {
                *seen |= whole(&ui, &format!("App {n:03}"), 1280.0);
            }
            assert!(click_label(&ui, "More apps"));
        }
        assert!(seen.iter().all(|seen| *seen), "every cell was shown whole");
        assert!(whole(&ui, "App 099", 1280.0), "the arrow reached the end");
        for _ in 0..10 {
            assert!(click_label(&ui, "Earlier apps"));
        }
        assert!(whole(&ui, "App 000", 1280.0), "and the start again");

        // Fewer again: the arrows go and the cells are back.
        state.set_taskbar(crowd(5));
        assert_eq!(arrows(&ui), 0);
        assert_eq!(span(&ui, "App 004"), (63.0 + 4.0 * 41.0, 38.0));

        // A narrow window scrolls sooner.
        state.set_taskbar(crowd(20));
        ui.window().set_size(LogicalSize::new(400.0, 800.0));
        assert_eq!(arrows(&ui), 2);
        assert!(whole(&ui, "App 000", 400.0) && !whole(&ui, "App 019", 400.0));

        // The session's own surface: the same bar.
        let taskbar = TaskbarPanel::new().expect("the taskbar's surface");
        tight_bevel(&taskbar.global::<Theme>());
        taskbar.window().set_size(LogicalSize::new(1280.0, TASKBAR + 36.0));
        taskbar.global::<ShellState>().set_taskbar(crowd(100));
        assert_eq!(shown_labels(&taskbar, "More apps").0, 1);
        let at = LogicalPosition::new(640.0, 36.0 + TASKBAR / 2.0);
        taskbar.window().dispatch_event(WindowEvent::PointerMoved { position: at });
        taskbar.window().dispatch_event(WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: -9000.0 });
        let (x, width) = span(&taskbar, "App 099");
        assert!(x >= 86.0 - 0.01 && x + width <= 1252.01, "the last cell, whole: {x} + {width}");
    }

    /// In the session each piece is a surface of its own. The taskbar's:
    /// a pin and an ordinary cell ask Rust as in the window; a pin's menu
    /// (two items and a line, taller than the 44px bar) stands whole in
    /// the surface, and Rust is told while it's open, so the headroom
    /// takes input for that long. The start menu's: an app's right-click
    /// pins and unpins, and leaves the menu open.
    #[test]
    fn the_sessions_surfaces_pin_and_unpin_too() {
        i_slint_backend_testing::init_no_event_loop();
        let taskbar = TaskbarPanel::new().expect("the taskbar's surface");
        taskbar.window().set_size(LogicalSize::new(1280.0, 80.0));
        let state = taskbar.global::<ShellState>();
        let pin = pin_cell(AppEntry { pinned: true, ..app("zyme-z", "Zed", "z") });
        state.set_taskbar(ModelRc::new(VecModel::from(vec![pin, open_cell(app("zyme-files", "Files", "files"))])));
        let asked = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&asked);
        state.on_pin_pressed(move |id| log.borrow_mut().push(format!("press {id}")));
        let log = Rc::clone(&asked);
        state.on_activate(move |id| log.borrow_mut().push(format!("activate {id}")));
        let log = Rc::clone(&asked);
        state.on_set_pinned(move |id, pinned| log.borrow_mut().push(format!("pinned {id} {pinned}")));
        let log = Rc::clone(&asked);
        state.on_taskbar_menu(move |open| log.borrow_mut().push(format!("menu {open}")));
        let log = Rc::clone(&asked);
        state.on_show_docs(move |entry| log.borrow_mut().push(format!("docs {entry}")));
        let took = |asked: &Rc<RefCell<Vec<String>>>| std::mem::take(&mut *asked.borrow_mut());

        // The bar is the surface's last 44px; the pin after the logo.
        let (pin_x, files_x, bar_y) = (52.0 + 22.0, 96.0 + 22.0, 58.0);
        click(taskbar.window(), pin_x, bar_y);
        click(taskbar.window(), files_x, bar_y);
        assert_eq!(took(&asked), ["press zyme-z", "activate 7"], "a bare pin its app; a window its own key");

        // The pin's menu, whole inside the 80px surface.
        right_click(taskbar.window(), pin_x, bar_y);
        assert_eq!(took(&asked), ["menu true"], "the headroom takes input while it's open");
        let (unpin, docs) = (item_span(&taskbar, "Unpin from taskbar"), item_span(&taskbar, "Show documentation"));
        assert!(unpin.0 >= 0.0 && unpin.1 <= docs.0 && docs.1 <= 80.0, "nothing cut off: {unpin:?}, {docs:?}");
        assert!(click_label(&taskbar, "Unpin from taskbar"));
        assert_eq!(took(&asked), ["menu false", "pinned zyme-z false"]);

        right_click(taskbar.window(), pin_x, bar_y);
        assert!(click_label(&taskbar, "Show documentation"));
        assert_eq!(took(&asked), ["menu true", "menu false", "docs shell/taskbar"]);

        // It closes when the pointer leaves the surface, and gives the
        // headroom back.
        right_click(taskbar.window(), pin_x, bar_y);
        taskbar.window().dispatch_event(WindowEvent::PointerExited);
        assert_eq!(shown_labels(&taskbar, "Unpin from taskbar").0, 0);
        assert_eq!(took(&asked), ["menu true", "menu false"]);

        // An ordinary cell's is the one item still, in the bar itself.
        right_click(taskbar.window(), files_x, bar_y);
        assert_eq!(shown_labels(&taskbar, "Unpin from taskbar").0 + shown_labels(&taskbar, "Pin to taskbar").0, 0);
        assert!(item_span(&taskbar, "Show documentation").0 >= 36.0, "in the bar, not the headroom");
        assert!(took(&asked).is_empty(), "the headroom is left alone");

        // The start menu's surface.
        let menu = MenuPanel::new().expect("the menu's surface");
        menu.window().set_size(LogicalSize::new(1280.0, 600.0));
        let state = menu.global::<ShellState>();
        let asked = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&asked);
        state.on_set_pinned(move |id, pinned| log.borrow_mut().push(format!("pinned {id} {pinned}")));
        let log = Rc::clone(&asked);
        state.on_set_start_open(move |open| log.borrow_mut().push(format!("start {open}")));
        state.set_results(ModelRc::new(VecModel::from(vec![app("zyme-z", "Zed", "z")])));
        state.set_start_open(true);
        right_click(menu.window(), 100.0, row_middle(&menu, "Zed"));
        assert!(click_label(&menu, "Pin to taskbar"));
        assert_eq!(took(&asked), ["pinned zyme-z true"], "and the start menu isn't closed");

        state.set_results(ModelRc::new(VecModel::from(vec![AppEntry { pinned: true, ..app("zyme-z", "Zed", "z") }])));
        right_click(menu.window(), 100.0, row_middle(&menu, "Zed"));
        assert_eq!(shown_labels(&menu, "Pin to taskbar").0, 0);
        assert!(click_label(&menu, "Unpin from taskbar"));
        assert_eq!(took(&asked), ["pinned zyme-z false"]);
    }

    /// In the session each piece is a surface of its own. The taskbar's:
    /// a pin and an ordinary cell ask Rust as in the window; a pin's menu
    /// (two items and a line, taller than the 40px bar) stands whole in
    /// the surface, and Rust is told while it's open, so the headroom
    /// takes input for that long. The start menu's: an app's right-click
    /// pins and unpins, and leaves the menu open.
    #[test]
    fn the_sessions_surfaces_pin_and_unpin_too_in_tight_bevel() {
        i_slint_backend_testing::init_no_event_loop();
        let taskbar = TaskbarPanel::new().expect("the taskbar's surface");
        tight_bevel(&taskbar.global::<Theme>());
        taskbar.window().set_size(LogicalSize::new(1280.0, TASKBAR + 36.0));
        let state = taskbar.global::<ShellState>();
        let pin = pin_cell(AppEntry { pinned: true, ..app("zyme-z", "Zed", "z") });
        state.set_taskbar(ModelRc::new(VecModel::from(vec![pin, open_cell(app("zyme-files", "Files", "files"))])));
        let asked = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&asked);
        state.on_pin_pressed(move |id| log.borrow_mut().push(format!("press {id}")));
        let log = Rc::clone(&asked);
        state.on_activate(move |id| log.borrow_mut().push(format!("activate {id}")));
        let log = Rc::clone(&asked);
        state.on_set_pinned(move |id, pinned| log.borrow_mut().push(format!("pinned {id} {pinned}")));
        let log = Rc::clone(&asked);
        state.on_taskbar_menu(move |open| log.borrow_mut().push(format!("menu {open}")));
        let log = Rc::clone(&asked);
        state.on_show_docs(move |entry| log.borrow_mut().push(format!("docs {entry}")));
        let took = |asked: &Rc<RefCell<Vec<String>>>| std::mem::take(&mut *asked.borrow_mut());

        // The bar is the surface's last 40px; the pin after the start key.
        let (pin_x, files_x, bar_y) = (63.0 + 19.0, 104.0 + 19.0, 36.0 + TASKBAR / 2.0);
        click(taskbar.window(), pin_x, bar_y);
        click(taskbar.window(), files_x, bar_y);
        assert_eq!(took(&asked), ["press zyme-z", "activate 7"], "a bare pin its app; a window its own key");

        // The pin's menu, whole inside the 76px surface.
        right_click(taskbar.window(), pin_x, bar_y);
        assert_eq!(took(&asked), ["menu true"], "the headroom takes input while it's open");
        let (unpin, docs) = (item_span(&taskbar, "Unpin from taskbar"), item_span(&taskbar, "Show documentation"));
        assert!(
            unpin.0 >= 0.0 && unpin.1 <= docs.0 && docs.1 <= TASKBAR + 36.0,
            "nothing cut off: {unpin:?}, {docs:?}"
        );
        assert!(click_label(&taskbar, "Unpin from taskbar"));
        assert_eq!(took(&asked), ["menu false", "pinned zyme-z false"]);

        right_click(taskbar.window(), pin_x, bar_y);
        assert!(click_label(&taskbar, "Show documentation"));
        assert_eq!(took(&asked), ["menu true", "menu false", "docs shell/taskbar"]);

        // It closes when the pointer leaves the surface, and gives the
        // headroom back.
        right_click(taskbar.window(), pin_x, bar_y);
        taskbar.window().dispatch_event(WindowEvent::PointerExited);
        assert_eq!(shown_labels(&taskbar, "Unpin from taskbar").0, 0);
        assert_eq!(took(&asked), ["menu true", "menu false"]);

        // An ordinary cell's is the one item still, in the bar itself.
        right_click(taskbar.window(), files_x, bar_y);
        assert_eq!(shown_labels(&taskbar, "Unpin from taskbar").0 + shown_labels(&taskbar, "Pin to taskbar").0, 0);
        assert!(item_span(&taskbar, "Show documentation").0 >= 36.0, "in the bar, not the headroom");
        assert!(took(&asked).is_empty(), "the headroom is left alone");

        // The start menu's surface.
        let menu = MenuPanel::new().expect("the menu's surface");
        tight_bevel(&menu.global::<Theme>());
        menu.window().set_size(LogicalSize::new(1280.0, 600.0));
        let state = menu.global::<ShellState>();
        let asked = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&asked);
        state.on_set_pinned(move |id, pinned| log.borrow_mut().push(format!("pinned {id} {pinned}")));
        let log = Rc::clone(&asked);
        state.on_set_start_open(move |open| log.borrow_mut().push(format!("start {open}")));
        state.set_results(ModelRc::new(VecModel::from(vec![app("zyme-z", "Zed", "z")])));
        state.set_start_open(true);
        right_click(menu.window(), 100.0, row_middle(&menu, "Zed"));
        assert!(click_label(&menu, "Pin to taskbar"));
        assert_eq!(took(&asked), ["pinned zyme-z true"], "and the start menu isn't closed");

        state.set_results(ModelRc::new(VecModel::from(vec![AppEntry { pinned: true, ..app("zyme-z", "Zed", "z") }])));
        right_click(menu.window(), 100.0, row_middle(&menu, "Zed"));
        assert_eq!(shown_labels(&menu, "Pin to taskbar").0, 0);
        assert!(click_label(&menu, "Unpin from taskbar"));
        assert_eq!(took(&asked), ["pinned zyme-z false"]);

        // The desktop's item ([511]), on the session's surface too.
        let log = Rc::clone(&asked);
        state.on_set_on_desktop(move |id, on| log.borrow_mut().push(format!("desktop {id} {on}")));
        right_click(menu.window(), 100.0, row_middle(&menu, "Zed"));
        assert!(click_label(&menu, "Add to desktop"));
        assert_eq!(took(&asked), ["desktop zyme-z true"], "and the start menu isn't closed");
        state.set_results(ModelRc::new(VecModel::from(vec![AppEntry {
            on_desktop: true,
            ..app("zyme-z", "Zed", "z")
        }])));
        right_click(menu.window(), 100.0, row_middle(&menu, "Zed"));
        assert_eq!(shown_labels(&menu, "Add to desktop").0, 0);
        assert!(click_label(&menu, "Remove from desktop"));
        assert_eq!(took(&asked), ["desktop zyme-z false"]);
    }

    /// The desktop's pins ([511]), through the UI, with the shell's side
    /// stood in for as `Stand` stands in for the taskbar's: the same
    /// `Icons`, `pins::set_on_desktop`, `desktop::pinned_apps` and settings
    /// follower the shell uses, over a scratch `settings.json` and Desktop
    /// folder.
    struct Desk {
        ui: Desktop,
        registry: Vec<AppInfo>,
        settings: RefCell<Follower>,
        bar: RefCell<Bar>,
        icons: RefCell<Icons>,
        windows: RefCell<Vec<Window>>,
        started: RefCell<Vec<String>>,
        raised: RefCell<Vec<u64>>,
    }

    /// Never anything in the trash here.
    fn trash_empty() -> bool {
        true
    }

    impl Desk {
        /// The shell started in `look` on the scratch folder: what's stored is shown.
        fn start(scratch: &Scratch, look: ThemeLook) -> Rc<Desk> {
            let ui = Desktop::new().expect("the desktop");
            ui.global::<Theme>().set_look(look);
            ui.window().set_size(LogicalSize::new(1280.0, 800.0));
            let (send, _) = futures_channel::mpsc::unbounded();
            let dir = scratch.0.join("Desktop");
            let board = Clipboard::at(&scratch.0.join("clipboard"));
            let icons = Icons::new(Some(dir), trash_empty, board, Thumbnailer::new(send));
            let z = "[Desktop Entry]\nType=Application\nName=Zed\nExec=zyme-z\nX-Zyme-Glyph=Zz\nX-Zyme-Icon=z\n";
            let desk = Rc::new(Desk {
                ui,
                registry: vec![installed("files", "Files", "Fi"), crate::apps::parse("zyme-z", z).expect("Zed")],
                settings: RefCell::new(Follower::new(Some(scratch.store()))),
                bar: RefCell::default(),
                icons: RefCell::new(icons),
                windows: RefCell::default(),
                started: RefCell::default(),
                raised: RefCell::default(),
            });
            let state = desk.ui.global::<ShellState>();
            state.set_desktop(desk.icons.borrow().rows());
            let weak = Rc::downgrade(&desk);
            state.on_set_on_desktop(move |id, put| reach(&weak, |desk| desk.set_on_desktop(&id, put)));
            let weak = Rc::downgrade(&desk);
            state.on_desktop_grid(move |cols, rows| {
                reach(&weak, |desk| desk.icons.borrow_mut().set_grid(cols.unsigned_abs(), rows.unsigned_abs()));
            });
            let weak = Rc::downgrade(&desk);
            state.on_desktop_press(move |index, toggle, extend| {
                reach(&weak, |desk| {
                    desk.icons.borrow_mut().press(usize::try_from(index).unwrap_or(usize::MAX), toggle, extend);
                    desk.sync();
                });
            });
            let weak = Rc::downgrade(&desk);
            state.on_desktop_clear(move || {
                reach(&weak, |desk| {
                    desk.icons.borrow_mut().clear();
                    desk.sync();
                });
            });
            let weak = Rc::downgrade(&desk);
            state.on_desktop_open_selected(move || {
                reach(&weak, |desk| {
                    let openings = desk.icons.borrow().openings();
                    openings.into_iter().for_each(|opening| desk.open(opening));
                });
            });
            let weak = Rc::downgrade(&desk);
            state.on_desktop_trash(move || reach(&weak, Desk::trash));
            desk.follow();
            desk
        }

        /// The shell's tick: the pins as stored now.
        fn follow(&self) {
            self.settings.borrow_mut().poll((0, 0));
            let (pins, desktop) = (self.settings.borrow().pins(), self.settings.borrow().desktop_pins());
            self.bar.borrow_mut().set_pins(pins);
            self.bar.borrow_mut().set_windows(self.windows.borrow().clone());
            self.icons.borrow_mut().set_apps(desktop::pinned_apps(&self.registry, &desktop));
            let results = matching(&self.registry, "", &self.bar.borrow(), &desktop);
            self.ui.global::<ShellState>().set_results(ModelRc::new(VecModel::from(results)));
            self.sync();
        }

        /// What the icon menu and the keys need, as the shell hands it over.
        fn sync(&self) {
            let icons = self.icons.borrow();
            let summary = icons.summary();
            let state = self.ui.global::<ShellState>();
            state.set_desktop_selected(i32::try_from(summary.selected).unwrap_or(i32::MAX));
            state.set_desktop_launcher_selected(summary.launcher);
            state.set_desktop_trash_selected(summary.trash);
            state.set_desktop_apps_selected(i32::try_from(summary.apps).unwrap_or(i32::MAX));
            let docs = icons.selected_app().and_then(|app| app.docs.clone()).unwrap_or_default();
            state.set_desktop_docs(docs.into());
        }

        fn set_on_desktop(&self, id: &str, on: bool) {
            let app = self.registry.iter().find(|app| app.id == id).expect("an installed app");
            let store = self.settings.borrow().store().cloned().expect("a store");
            pins::set_on_desktop(&store, std::slice::from_ref(&app.desktop), on).expect("written");
            self.follow();
        }

        /// Remove from desktop, or Delete: the pins come off, the files
        /// would go to the trash.
        fn trash(&self) {
            let apps = self.icons.borrow().selected_apps();
            let store = self.settings.borrow().store().cloned().expect("a store");
            pins::set_on_desktop(&store, &apps, false).expect("written");
            self.follow();
            self.icons.borrow_mut().trash().expect("nothing to trash");
            self.sync();
        }

        /// A pinned app opens as its taskbar pin does.
        fn open(&self, opening: Open) {
            let Open::App(id) = opening else { panic!("only apps are opened here") };
            let press = self.bar.borrow().press(&id);
            match press {
                Press::Start => {
                    self.started.borrow_mut().push(id.clone());
                    let next = u64::try_from(self.windows.borrow().len()).unwrap_or_default() + 1;
                    self.windows.borrow_mut().push(Window {
                        id: next,
                        app_id: id,
                        title: String::new(),
                        activated: true,
                    });
                    self.follow();
                }
                Press::Raise(window) => self.raised.borrow_mut().push(window),
            }
        }

        /// The desktop's icons as drawn: name, cell, and whether it's an app.
        fn shown(&self) -> Vec<(String, i32, i32, bool)> {
            use slint::Model;
            let rows = self.ui.global::<ShellState>().get_desktop();
            rows.iter().map(|row| (row.name.to_string(), row.col, row.row, row.app)).collect()
        }

        fn key(&self, key: Key) {
            send(&self.ui, WindowEvent::KeyPressed { text: key.into() });
            send(&self.ui, WindowEvent::KeyReleased { text: key.into() });
        }
    }

    fn reach(desk: &std::rc::Weak<Desk>, act: impl FnOnce(&Desk)) {
        if let Some(desk) = desk.upgrade() {
            act(&desk);
        }
    }

    /// The middle of the start menu's row for the app named `name`: the
    /// lowest of its labels, as the menu stands on the taskbar and the
    /// desktop's icons start at the top.
    fn menu_row(component: &impl ComponentHandle, name: &str) -> f32 {
        ElementHandle::find_by_accessible_label(component, name)
            .filter(|e| e.size().width > 0.0 && e.accessible_role() != Some(AccessibleRole::Button))
            .map(|e| e.absolute_position().y + e.size().height / 2.0)
            .max_by(f32::total_cmp)
            .unwrap_or_else(|| panic!("{name} is listed"))
    }

    /// Adds Zed to the desktop from the start menu's right-click, which
    /// stays open, then closes the start menu.
    fn add_zed(desk: &Desk, scratch: &Scratch) {
        let (ui, state) = (&desk.ui, desk.ui.global::<ShellState>());
        state.set_start_open(true);
        right_click(ui.window(), 100.0, menu_row(ui, "Zed"));
        assert!(click_label(ui, "Add to desktop"));
        assert_eq!(scratch.desktop_pins(), ["zyme-z"], "kept in settings.json");
        assert!(state.get_start_open(), "the start menu stays open");
        state.set_start_open(false);
    }

    /// The whole of it, in `look` with its bar `bar` tall: Add to desktop
    /// in the start menu, after Pin to taskbar and above Show
    /// documentation, puts Zed on the desktop at the first free cell after
    /// the launcher and the Trash, drawn as an app; the item then reads
    /// Remove from desktop; the pin survives a restart; Enter starts Zed,
    /// then raises its window; the icon's menu is Open, Remove from
    /// desktop, Show documentation, and takes it off; Delete does too, as
    /// does the start menu's Remove from desktop.
    fn an_app_added_to_the_desktop(look: ThemeLook, bar: f32, name: &str) {
        i_slint_backend_testing::init_no_event_loop();
        let scratch = Scratch::new(name);
        let zed = ("Zed".to_owned(), 0, 2, true);

        {
            let desk = Desk::start(&scratch, look);
            let ui = &desk.ui;
            assert_eq!(desk.shown().len(), 2, "the launcher and the Trash, nothing pinned");
            assert!(!scratch.store().file().exists(), "and nothing is written until something is");

            ui.global::<ShellState>().set_start_open(true);
            right_click(ui.window(), 100.0, menu_row(ui, "Zed"));
            assert_eq!(shown_labels(ui, "Add to desktop").0, 1);
            assert!(item_span(ui, "Pin to taskbar").1 <= item_span(ui, "Add to desktop").0, "after Pin to taskbar");
            assert!(item_span(ui, "Add to desktop").1 <= item_span(ui, "Show documentation").0, "above it");
            escape(ui.window());
            add_zed(&desk, &scratch);
            assert_eq!(desk.shown()[2], zed, "after the launcher and the Trash");
            assert!(scratch.pins().is_empty(), "not the taskbar's");

            ui.global::<ShellState>().set_start_open(true);
            right_click(ui.window(), 100.0, menu_row(ui, "Zed"));
            assert_eq!(shown_labels(ui, "Add to desktop").0, 0);
            assert_eq!(shown_labels(ui, "Remove from desktop").0, 1);
            escape(ui.window());
            assert_eq!(scratch.desktop_pins(), ["zyme-z"], "Escape chose nothing");
        }

        // The shell again, from the same files.
        let desk = Desk::start(&scratch, look);
        let ui = &desk.ui;
        let state = ui.global::<ShellState>();
        let asked = docs_asked(&state);
        assert_eq!(desk.shown()[2], zed, "the pin survives a restart, in its cell");

        // Selected, Enter starts it; again, it raises its window.
        let (x, y) = cell_centre_in(bar, 0, 2);
        press(ui, x, y);
        release(ui, x, y);
        assert_eq!(state.get_desktop_apps_selected(), 1);
        desk.key(Key::Return);
        assert_eq!(*desk.started.borrow(), ["zyme-z"]);
        desk.key(Key::Return);
        assert_eq!(*desk.raised.borrow(), [1], "its window, not a second Zed");
        assert_eq!(desk.started.borrow().len(), 1);

        // Its menu: Open, Remove from desktop, Show documentation; nothing
        // a file's.
        right_click(ui.window(), x, y);
        let offered =
            [("Open", 1), ("Remove from desktop", 1), ("Show documentation", 1), ("Move to trash", 0), ("Copy", 0)];
        for (label, count) in offered.into_iter().chain([("Cut", 0), ("Rename", 0)]) {
            assert_eq!(shown_labels(ui, label).0, count, "{label}");
        }
        assert!(item_span(ui, "Open").1 <= item_span(ui, "Remove from desktop").0);
        assert!(item_span(ui, "Remove from desktop").1 <= item_span(ui, "Show documentation").0);
        assert!(click_label(ui, "Show documentation"));
        assert_eq!(*asked.borrow(), ["z"], "the app's own page");
        right_click(ui.window(), x, y);
        assert!(click_label(ui, "Remove from desktop"));
        assert!(scratch.desktop_pins().is_empty(), "gone from settings.json");
        assert_eq!(desk.shown().len(), 2, "and from the desktop");

        // Delete takes it off too.
        add_zed(&desk, &scratch);
        assert_eq!(desk.shown()[2], zed, "the first free cell again");
        press(ui, x, y);
        release(ui, x, y);
        desk.key(Key::Delete);
        assert!(scratch.desktop_pins().is_empty());
        assert_eq!(desk.shown().len(), 2);

        // And the start menu's Remove from desktop.
        add_zed(&desk, &scratch);
        state.set_start_open(true);
        right_click(ui.window(), 100.0, menu_row(ui, "Zed"));
        assert!(click_label(ui, "Remove from desktop"));
        assert!(scratch.desktop_pins().is_empty());
        assert_eq!(desk.shown().len(), 2);
        assert!(state.get_start_open(), "the start menu stays open");
    }

    #[test]
    fn an_app_added_to_the_desktop_from_the_start_menu_opens_and_comes_off() {
        an_app_added_to_the_desktop(ThemeLook::Original, ORIGINAL_BAR, "desk");
    }

    #[test]
    fn an_app_added_to_the_desktop_from_the_start_menu_opens_and_comes_off_in_tight_bevel() {
        an_app_added_to_the_desktop(ThemeLook::TightBevel, BAR, "desk-bevel");
    }
}

/// Renders the shell on Qt ([352], [354], `QT_QPA_PLATFORM=offscreen`) in
/// every look to `$ZYME_SHELL_SHOT-<look>-<name>.png` (`original`,
/// `bevel`, `custom` with the test sheet `zyme_app::testing::fixture_sheet`), to look at against the Tight bevel's "04 Shell" board
/// (`core/tight-bevel.md` §3.5) and to set Original's beside master's: the
/// bars with every kind of cell and a hovered pin (`closed`), the start
/// menu with a picked row and a hovered one (`open`), the keyboard's last
/// stop (`foot`) and a crowded taskbar (`crowded`). Run by hand, as the
/// testing backend draws nothing:
/// `ZYME_SHELL_SHOT=/tmp/shell cargo test -p zyme-shell -- --ignored the_shell_rendered`.
#[test]
#[ignore = "renders on Qt, by hand"]
fn the_shell_rendered() {
    let Ok(prefix) = std::env::var("ZYME_SHELL_SHOT") else { return };
    zyme_app::init("zyme-shell").expect("Qt");
    for (look, name) in
        [(ThemeLook::Original, "original"), (ThemeLook::TightBevel, "bevel"), (ThemeLook::Custom, "custom")]
    {
        render_shell(&format!("{prefix}-{name}"), look);
    }
}

/// One look's renders for [`the_shell_rendered`]: the same data and the
/// same pointer, over the cells each look lays out.
fn render_shell(prefix: &str, look: ThemeLook) {
    let ui = Desktop::new().expect("the desktop");
    ui.global::<Theme>().set_look(look);
    if look == ThemeLook::Custom {
        let ground = ui.global::<Theme>().get_ground();
        crate::show_custom_theme(
            &ui.global::<crate::CustomTheme>(),
            Some(&zyme_app::custom_theme::cut(&zyme_app::testing::fixture_sheet(), ground, ground)),
        );
    }
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    let with = |id: &str, name: &str, icon: &str| AppEntry { icon: icon.into(), ..app(id, name, "") };
    let composter = AppEntry { glyph: "Co".into(), ..app("zyme-composter", "Composter", "") };
    let results = vec![
        with("zyme-z", "Z", "z"),
        with("zyme-files", "Files", "files"),
        with("zyme-terminal", "Terminal", "terminal"),
        with("zyme-gallery", "Gallery", "gallery"),
        composter.clone(),
        with("zyme-settings", "Settings", "settings"),
        with("zyme-write", "Write", "write"),
    ];
    state.set_results(ModelRc::new(VecModel::from(results)));
    let pinned = |entry: AppEntry| AppEntry { pinned: true, ..entry };
    let cell = |app: AppEntry, open: bool, focused: bool| TaskItem {
        tag: app.name.clone(),
        window: if open { app.id.clone() } else { SharedString::new() },
        app,
        open,
        focused,
    };
    // Bare pins, a running pin, the focused pin, a running glyph, a running app.
    let cells = vec![
        cell(pinned(with("zyme-z", "Z", "z")), false, false),
        cell(pinned(with("zyme-files", "Files", "files")), true, false),
        cell(pinned(with("zyme-terminal", "Terminal", "terminal")), true, true),
        cell(pinned(with("zyme-write", "Write", "write")), false, false),
        cell(composter, true, false),
        cell(with("zyme-gallery", "Gallery", "gallery"), true, false),
    ];
    state.set_taskbar(ModelRc::new(VecModel::from(cells)));
    state.set_workspace(2);
    state.set_occupied(ModelRc::new(VecModel::from(vec![true, true, false, true, false])));
    state.set_clock("Fri 20 Nov 14:05".into());
    state.set_battery_shown(true);
    state.set_battery_percent(57);
    state.set_power_shown(true);
    ui.show().expect("show");

    let key = |key: Key, times: usize| {
        for _ in 0..times {
            send(&ui, WindowEvent::KeyPressed { text: key.into() });
            send(&ui, WindowEvent::KeyReleased { text: key.into() });
        }
    };
    let shot = |name: &str| {
        slint::platform::update_timers_and_animations();
        std::thread::sleep(std::time::Duration::from_millis(200));
        slint::platform::update_timers_and_animations();
        let shot = ui.window().take_snapshot().expect("snapshot");
        image::save_buffer(
            format!("{prefix}-{name}.png"),
            shot.as_bytes(),
            shot.width(),
            shot.height(),
            image::ExtendedColorType::Rgba8,
        )
        .expect("png");
    };
    // The fourth cell's middle, the taskbar's, and the menu's gap above it:
    // Original's 44px cells after the 52px button (a custom theme's too,
    // [490]), Tight bevel's 38px keys 3px apart after the start key and the
    // rule.
    let (write_x, taskbar, gap) = match look {
        ThemeLook::Original | ThemeLook::Custom => (52.0 + 3.0 * 44.0 + 22.0, 44.0, 0.0),
        ThemeLook::TightBevel => (63.0 + 3.0 * 41.0 + 19.0, TASKBAR, 4.0),
    };

    // The pointer over the bare Write pin (the fourth cell).
    send(&ui, WindowEvent::PointerMoved { position: LogicalPosition::new(write_x, 800.0 - taskbar / 2.0) });
    shot("closed");

    state.set_start_open(true);
    key(Key::DownArrow, 2);
    send(&ui, WindowEvent::PointerMoved { position: LogicalPosition::new(150.0, 800.0 - taskbar - gap - 160.0) });
    shot("open");

    key(Key::DownArrow, 10);
    shot("foot");

    state.set_start_open(false);
    let crowd: Vec<TaskItem> = (0..100)
        .map(|n| TaskItem {
            app: AppEntry { pinned: n < 3, ..app(&format!("zyme-a{n}"), &format!("App {n:03}"), "") },
            window: if n % 2 == 0 { n.to_string().into() } else { SharedString::new() },
            tag: format!("App {n:03}").into(),
            open: n % 2 == 0,
            focused: n == 4,
        })
        .collect();
    state.set_taskbar(ModelRc::new(VecModel::from(crowd)));
    send(&ui, WindowEvent::PointerMoved { position: LogicalPosition::new(640.0, 400.0) });
    shot("crowded");

    // The desktop's icons (the thin desktop set in every look, [519]) on a
    // wallpaper that isn't the ground: Files' launcher, the Trash empty and
    // full, a folder and a selected one, and three pinned apps.
    let launcher =
        DesktopItem { launcher: true, icon: "files".into(), glyph: "Fi".into(), ..icon("Files", 0, 0, false) };
    let trash = |full: bool, row: i32| DesktopItem { trash: true, full, ..icon("Trash", 0, row, false) };
    let rows = vec![
        launcher,
        trash(false, 1),
        trash(true, 2),
        folder("Folder", 1, 0),
        DesktopItem { selected: true, ..folder("Selected", 1, 1) },
        DesktopItem { app: true, icon: "print".into(), glyph: "Pr".into(), ..icon("Print", 2, 0, false) },
        DesktopItem { app: true, icon: "z".into(), glyph: "Z".into(), ..icon("Z", 2, 1, false) },
        DesktopItem { app: true, icon: "settings".into(), glyph: "Se".into(), ..icon("Settings", 2, 2, false) },
    ];
    state.set_desktop(ModelRc::new(VecModel::from(rows)));
    state.set_wallpaper_logo(false);
    state.set_wallpaper_colour(slint::Color::from_rgb_u8(0x3a, 0x6e, 0xa5));
    send(&ui, WindowEvent::PointerMoved { position: LogicalPosition::new(1200.0, 400.0) });
    shot("desktop");
}

/// The session's Keys sheet ([393]) on the session's overlay surface, in
/// both looks: every bind's row with its combination, the start menu out of
/// the way, the keyboard held (Esc closes, Enter is Change keys…, typing
/// waits), Change keys… asking for Settings, a click off the sheet closing
/// it.
#[test]
fn the_keys_sheet_lists_the_sessions_binds_and_holds_the_keyboard() {
    use crate::MenuPanel;
    use crate::keys_sheet::{COLUMNS, model};
    use i_slint_backend_testing::ElementHandle;
    use zyme_settings::keys::{BINDS, Keys};

    i_slint_backend_testing::init_no_event_loop();
    for look in [ThemeLook::Original, ThemeLook::TightBevel] {
        let ui = MenuPanel::new().expect("the menu's surface");
        ui.global::<Theme>().set_look(look);
        ui.window().set_size(LogicalSize::new(1280.0, 680.0));
        let state = ui.global::<ShellState>();
        state.set_results(ModelRc::new(VecModel::from(vec![app("zyme-z", "Zed", "")])));
        state.set_power_shown(true);
        let keys = Keys::default();
        state.set_keys_left(model(&keys, COLUMNS[0]));
        state.set_keys_right(model(&keys, COLUMNS[1]));
        let asked = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&asked);
        state.on_set_keys_open(move |open| log.borrow_mut().push(format!("keys {open}")));
        let log = Rc::clone(&asked);
        state.on_change_keys(move || log.borrow_mut().push("change".to_owned()));
        let log = Rc::clone(&asked);
        state.on_launch(move |id| log.borrow_mut().push(format!("launch {id}")));
        state.set_keys_open(true);

        let inside = |label: &str| {
            ElementHandle::find_by_accessible_label(&ui, label).filter(|e| e.size().width > 0.0).any(|e| {
                let (at, size) = (e.absolute_position(), e.size());
                at.x >= 0.0 && at.y >= 0.0 && at.x + size.width <= 1280.0 && at.y + size.height <= 680.0
            })
        };
        for bind in &BINDS {
            assert!(inside(bind.name), "{look:?}: {} on the sheet", bind.name);
            assert!(inside(&keys.combo(bind).label()), "{look:?}: {}'s combination", bind.name);
        }
        for title in ["SESSION", "LAUNCH", "WORKSPACES", "WINDOWS", "LAPTOP"] {
            assert!(inside(title), "{look:?}: {title}");
        }
        assert_eq!(shown_labels(&ui, "Change keys…").0, 1, "{look:?}: its one item");
        // Whole, unscrolled, between the bars of a 768px screen (680px).
        let foot = ElementHandle::find_by_accessible_label(&ui, "Change keys…")
            .find(|e| e.size().width > 0.0)
            .map(|e| e.absolute_position().y + e.size().height)
            .expect("Change keys…");
        assert!(foot <= 680.0 - 16.0 - 16.0, "{look:?}: the sheet fits, its foot at {foot}");

        let typed = |text: SharedString| {
            ui.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            ui.window().dispatch_event(WindowEvent::KeyReleased { text });
        };
        typed("z".into());
        typed(Key::DownArrow.into());
        typed(Key::Return.into());
        assert_eq!(*asked.borrow(), ["change"], "{look:?}: typing waits; Enter is Change keys…");
        typed(Key::Escape.into());
        assert_eq!(asked.borrow().last().map(String::as_str), Some("keys false"), "{look:?}: Esc closes");

        asked.borrow_mut().clear();
        assert!(click_label(&ui, "Change keys…"));
        assert_eq!(*asked.borrow(), ["change"], "{look:?}");
        asked.borrow_mut().clear();
        assert!(click_label(&ui, "Keys sheet"), "a row");
        assert!(asked.borrow().is_empty(), "{look:?}: a click on the sheet stays there");
        let position = LogicalPosition::new(20.0, 20.0);
        ui.window().dispatch_event(WindowEvent::PointerMoved { position });
        ui.window().dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        ui.window().dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
        assert_eq!(*asked.borrow(), ["keys false"], "{look:?}: a click off the sheet closes it");
    }
}

/// The window shape's stand-in for Super+/ is Ctrl+/ ([393]), as Ctrl+Space
/// is for the start menu; with the sheet open Esc closes it.
#[test]
fn ctrl_slash_toggles_the_keys_sheet_in_the_window() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Desktop::new().expect("the desktop");
    ui.window().set_size(LogicalSize::new(1280.0, 800.0));
    let state = ui.global::<ShellState>();
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    state.on_set_keys_open(move |open| log.borrow_mut().push(open));
    let chord = |text: &str| {
        send(&ui, WindowEvent::KeyPressed { text: Key::Control.into() });
        send(&ui, WindowEvent::KeyPressed { text: text.into() });
        send(&ui, WindowEvent::KeyReleased { text: text.into() });
        send(&ui, WindowEvent::KeyReleased { text: Key::Control.into() });
    };
    chord("/");
    assert_eq!(*asked.borrow(), [true]);
    state.set_keys_open(true);
    chord("/");
    assert_eq!(*asked.borrow(), [true, false], "again closes it");
    send(&ui, WindowEvent::KeyPressed { text: Key::Escape.into() });
    send(&ui, WindowEvent::KeyReleased { text: Key::Escape.into() });
    assert_eq!(*asked.borrow(), [true, false, false], "and Esc");
}

/// A custom theme ([479]): the bars take Original's heights ([490]), and every
/// surface's `CustomTheme` takes a theme's pictures (the test sheet's, [489]),
/// or none again.
#[test]
fn custom_theme_bars_measure_as_original_and_take_the_pictures() {
    i_slint_backend_testing::init_no_event_loop();
    let bar = BarPanel::new().expect("the top bar");
    let taskbar = TaskbarPanel::new().expect("the taskbar");
    let blue = slint::Color::from_rgb_u8(0x00, 0x47, 0xab);
    let pictures =
        zyme_app::custom_theme::cut(&zyme_app::testing::fixture_sheet(), zyme_app::testing::FIXTURE_GROUND, blue);
    assert!(!pictures.is_empty(), "the test sheet's");
    for theme in [bar.global::<Theme>(), taskbar.global()] {
        theme.set_look(ThemeLook::Custom);
    }
    crate::show_custom_theme(&bar.global::<crate::CustomTheme>(), Some(&pictures));
    crate::show_custom_theme(&taskbar.global::<crate::CustomTheme>(), Some(&pictures));
    let original = |theme: Theme<'_>| theme.set_look(ThemeLook::Original);
    let (custom_bar, custom_taskbar) = (bar.get_surface_height(), taskbar.get_surface_height());
    original(bar.global());
    original(taskbar.global());
    assert_eq!((custom_bar, custom_taskbar), (bar.get_surface_height(), taskbar.get_surface_height()), "Original's");
    assert_eq!(custom_bar, 44.0);
    for theme in [bar.global::<Theme>(), taskbar.global()] {
        theme.set_look(ThemeLook::Custom);
    }
    let custom_theme = taskbar.global::<crate::CustomTheme>();
    for slice in [custom_theme.get_taskbar(), custom_theme.get_start_key(), custom_theme.get_task_cell()] {
        assert!(slice.image.size().width > 0 && slice.top > 0, "a picture with its insets");
        assert!(slice.light && !slice.wash, "the test sheet's dark paper takes the light ink, unwashed ([482])");
    }
    assert_eq!(custom_theme.get_task_cell_ink(), slint::Color::from_rgb_u8(0xe9, 0xe9, 0xe3));
    assert!(bar.global::<crate::CustomTheme>().get_top_bar().image.size().width > 0);
    crate::show_custom_theme(&custom_theme, None);
    assert_eq!(custom_theme.get_taskbar().image.size().width, 0, "none: drawn as Original");
}

/// A display other than the main one ([552]) has the background and nothing
/// on it: the logo, on by default, is the main one's.
#[test]
fn the_logo_is_on_the_main_displays_wallpaper_alone() {
    use i_slint_backend_testing::ElementHandle;

    i_slint_backend_testing::init_no_event_loop();
    let main = WallpaperPanel::new().expect("the wallpaper");
    main.global::<ShellState>().set_wallpaper_logo(true);
    let other = BackdropPanel::new().expect("another display's");
    assert_eq!(ElementHandle::find_by_accessible_label(&main, "ZymeOS").count(), 1);
    assert_eq!(ElementHandle::find_by_accessible_label(&other, "ZymeOS").count(), 0);
}
