//! The desktop's pointer handling, driven headless through Slint's testing
//! backend: what a drag or a band asks Rust for, and which folder a drag
//! is over. Where things then go is `arrange`'s and `desktop`'s, tested
//! there.

use std::cell::RefCell;
use std::rc::Rc;

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, ModelRc, VecModel};

use crate::{AppEntry, BarPanel, Desktop, DesktopItem, ShellState, TaskbarPanel, Theme};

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

/// The battery cell beside the clock ([200]): none without a battery; the
/// level with no mark while discharging; an arrow while charging. The
/// states themselves are read from sample sysfs trees in `battery.rs`.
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
    let logo = || ElementHandle::find_by_accessible_label(&ui, "Zyme OS").find(|element| element.size().width > 0.0);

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
    AppEntry { id: id.into(), name: name.into(), glyph: "Ap".into(), docs: docs.into() }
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
    state.set_running(ModelRc::new(VecModel::from(vec![app("zyme-z", "Zed", "z")])));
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

/// The start menu: right-clicking an app with a page offers "Show
/// documentation", which closes the menu and asks for the app's entry; an
/// app without a page offers nothing.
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
    assert_eq!(shown_labels(&ui, "Show documentation").0, 0, "no page, nothing offered");

    right_click(ui.window(), 100.0, first);
    assert_eq!(shown_labels(&ui, "Show documentation").0, 1);
    assert!(click_label(&ui, "Show documentation"));
    assert_eq!(*asked.borrow(), ["z"]);
    assert_eq!(*opened.borrow(), [false], "the start menu closes");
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
