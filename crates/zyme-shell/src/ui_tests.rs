//! The desktop's pointer handling, driven headless through Slint's testing
//! backend: what a drag or a band asks Rust for. Where things then go is
//! `arrange`'s, tested there.

use std::cell::RefCell;
use std::rc::Rc;

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, ModelRc, VecModel};

use crate::{Desktop, DesktopItem, ShellState};

fn icon(name: &str, col: i32, row: i32, selected: bool) -> DesktopItem {
    DesktopItem { name: name.into(), col, row, selected, ..Default::default() }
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
    drops: Vec<(i32, i32, i32)>,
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
    state.on_desktop_drop(move |index, cols, rows| log.borrow_mut().drops.push((index, cols, rows)));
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

    // Dragged 210px right and a little down: two cells over, same row.
    press(&ui, a.0, a.1);
    drag_to(&ui, a, (a.0 + 210.0, a.1 + 30.0));
    release(&ui, a.0 + 210.0, a.1 + 30.0);
    assert_eq!(asked.borrow().drops, [(1, 2, 0)]);
    assert_eq!(asked.borrow().presses.len(), 1, "a drag isn't a click");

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
