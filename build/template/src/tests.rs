//! @NAME@ driven headless: the window made without a display, through
//! Slint's testing backend.

use slint::ComponentHandle;

use super::*;

/// The window, made with no event loop and no display.
fn window() -> App {
    i_slint_backend_testing::init_no_event_loop();
    App::new().expect("window")
}

#[test]
fn the_window_opens_and_shows() {
    let app = window();
    app.show().expect("show");
    assert!(app.window().is_visible());
    app.hide().expect("hide");
}

/// The window stops at its minimum size and nothing is cut off there
/// (`core/app-feel.md` §3.15). Ask again in each state that shows more: a
/// panel open, a sheet up.
#[test]
fn nothing_is_cut_off_at_the_minimum_size() {
    let app = window();
    zyme_app::testing::assert_fits_at_minimum(&app);
}
