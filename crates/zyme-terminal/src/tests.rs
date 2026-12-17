//! Terminal driven headless: the window made without a display, through
//! Slint's testing backend, the grid drawn into it from an emulator fed
//! bytes directly (the PTY's own round trip is `session`'s tests).

use alacritty_terminal::Term;
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::term::Config;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::vte::ansi::Processor;
use i_slint_backend_testing::ElementHandle;
use std::time::{Duration, Instant};

use slint::ComponentHandle;

use super::*;

/// The window, made with no event loop and no display.
fn window() -> App {
    i_slint_backend_testing::init_no_event_loop();
    App::new().expect("window")
}

/// The screen `bytes` make on a `columns` × `lines` grid, in the window.
fn show(app: &App, columns: usize, lines: usize, bytes: &[u8]) {
    let mut term = Term::new(Config::default(), &TermSize::new(columns, lines), VoidListener);
    let mut parser: Processor = Processor::new();
    parser.advance(&mut term, bytes);
    let frame = screen::frame(&term, false);
    let model: Vec<GridLine> = frame.lines.iter().map(|line| grid_line(line)).collect();
    app.set_lines(ModelRc::new(VecModel::from(model)));
}

#[test]
fn the_window_opens_and_shows() {
    let app = window();
    app.show().expect("show");
    assert!(app.window().is_visible());
    assert!(app.window().size().width > 0);
    app.hide().expect("hide");
}

/// The window stops at its minimum size and nothing is cut off there
/// (`core/app-feel.md` §3.15), with a screen of text on it.
#[test]
fn nothing_is_cut_off_at_the_minimum_size() {
    let app = window();
    zyme_app::testing::assert_fits_at_minimum(&app);
    show(&app, 20, 4, b"user@zyme:~$ ls\r\nPictures  Zyme");
    zyme_app::testing::assert_fits_at_minimum(&app);
}

/// A cell is a digit's advance and a line's height, and the window opens
/// at 100 × 30 of them; the grid fills what the window gives it.
#[test]
fn cells_size_the_window() {
    let app = window();
    app.set_font_size(FONT_SIZE);
    let (width, height) = (app.get_cell_width(), app.get_cell_height());
    assert!(width > 0.0 && height > width, "a cell, taller than wide: {width} × {height}");
    app.show().expect("show");
    let (columns, lines) =
        screen::fit(app.get_grid_width(), app.get_grid_height(), app.get_cell_width(), app.get_cell_height());
    assert_eq!((columns, lines), (100, 30));
    app.window().set_size(slint::LogicalSize::new(400.0, 300.0));
    let (columns, lines) =
        screen::fit(app.get_grid_width(), app.get_grid_height(), app.get_cell_width(), app.get_cell_height());
    assert!(columns < 100 && lines < 30, "fewer cells in a smaller window: {columns} × {lines}");
    // Larger type, fewer cells.
    app.set_font_size(FONT_SIZE * 2.0);
    assert!(app.get_cell_width() > width);
    app.hide().expect("hide");
}

/// The cell is the text's own spacing: JetBrains Mono's advance is 0.6 em,
/// so at column 150 the cursor (`column × cell-width`) sits where the
/// 150th character ends, within a fraction of a pixel, at every size
/// Ctrl+= and Ctrl+- reach ([557]).
#[test]
fn the_cell_is_the_texts_spacing() {
    let app = window();
    for size in [8.0, 11.0, FONT_SIZE, 17.0, 23.0, 40.0] {
        app.set_font_size(size);
        let drift = 150.0 * (app.get_cell_width() - 0.6 * size);
        assert!(drift.abs() < 0.25, "at {size}px, {drift}px off by column 150");
    }
}

/// The runs land as text in the window, each at its cell.
#[test]
fn the_screen_is_drawn_as_runs() {
    let app = window();
    show(&app, 30, 3, b"plain \x1b[1;31mfailed\x1b[0m\r\n\x1b[7minverse");
    app.show().expect("show");
    let plain = ElementHandle::find_by_accessible_label(&app, "plain").next().expect("the first run");
    let failed = ElementHandle::find_by_accessible_label(&app, "failed").next().expect("the red run");
    let inverse = ElementHandle::find_by_accessible_label(&app, "inverse").next().expect("the second line");
    let cell = app.get_cell_width();
    let origin = plain.absolute_position();
    assert!((failed.absolute_position().x - origin.x - 6.0 * cell).abs() < 0.5, "six cells along");
    assert!((inverse.absolute_position().y - origin.y - app.get_cell_height()).abs() < 0.5, "a line down");
    app.hide().expect("hide");
}

#[test]
fn paints_say_whose_colour() {
    assert_eq!(paint(Paint::Ink).1, 1);
    assert_eq!(paint(Paint::Ground).1, 2);
    assert_eq!(paint(Paint::Clear).1, 3);
    assert_eq!(paint(Paint::Rgb(1, 2, 3)), (slint::Color::from_rgb_u8(1, 2, 3), 0));
}

#[test]
fn a_command_instead_of_the_shell() {
    let args = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert_eq!(command(args(&[])), None, "the person's shell");
    assert_eq!(command(args(&["-e", "btop"])), Some(("btop".to_owned(), vec![])));
    assert_eq!(command(args(&["-e", "less", "-R", "x"])), Some(("less".to_owned(), args(&["-R", "x"]))));
    assert_eq!(command(args(&["-e"])), None);
}

/// Copying and pasting go through the platform's clipboard.
#[test]
fn the_clipboard_both_ways() {
    let app = window();
    app.invoke_copy_text("selected text\nover two lines".into());
    assert_eq!(app.invoke_paste_text(), "selected text\nover two lines");
}

/// A window on a running command, its events drawn by hand (the testing
/// backend has no event loop to wake it).
fn live(script: &str) -> (App, Rc<View>) {
    let app = window();
    let command = Some(("/bin/sh".to_owned(), vec!["-c".to_owned(), script.to_owned()]));
    let size = Size { columns: 100, lines: 30, ..cell_size(&app) };
    let session = Session::spawn(size, command, || {}).expect("a pty");
    let view = Rc::new(View::new(&app, session, false));
    View::wire(&view, &app);
    app.show().expect("show");
    view.draw(&app);
    (app, view)
}

/// Whether a line of the screen begins with a run reading `text`, now.
fn line_reads(app: &App, view: &View, text: &str) -> bool {
    view.draw(app);
    view.shown.borrow().iter().any(|line| line.first().is_some_and(|run| run.text == text))
}

/// Draws until a line reads `text`, for up to 10 s.
fn wait_for(app: &App, view: &View, text: &str) -> bool {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if line_reads(app, view, text) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn send(app: &App, event: slint::platform::WindowEvent) {
    app.window().dispatch_event(event);
}

fn press(app: &App, text: impl Into<slint::SharedString>) {
    let text = text.into();
    send(app, slint::platform::WindowEvent::KeyPressed { text: text.clone() });
    send(app, slint::platform::WindowEvent::KeyReleased { text });
}

/// Keys go from the window through the PTY to the program, and its answer
/// comes back onto the grid; Ctrl+C interrupts it.
#[test]
fn typing_reaches_the_program() {
    use slint::platform::{Key, WindowEvent};
    let (app, view) =
        live("trap 'echo; echo caught' INT; echo ready; read line; echo \"got:$line\"; while :; do sleep 0.05; done");
    assert!(wait_for(&app, &view, "ready"));
    press(&app, "h");
    press(&app, "i");
    press(&app, Key::Return);
    assert!(wait_for(&app, &view, "got:hi"), "the program read what was typed");
    send(&app, WindowEvent::KeyPressed { text: Key::Control.into() });
    press(&app, "c");
    send(&app, WindowEvent::KeyReleased { text: Key::Control.into() });
    assert!(wait_for(&app, &view, "caught"), "Ctrl+C reached it as an interrupt");
}

/// A drag selects, Ctrl+Shift+C copies it, and the wheel scrolls back.
#[test]
fn select_copy_and_scroll_back() {
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    let (app, view) = live("seq 1 60; echo hello world; sleep 10");
    assert!(wait_for(&app, &view, "hello world"), "the output");
    let run = ElementHandle::find_by_accessible_label(&app, "hello world").next().expect("the line");
    let at = run.absolute_position();
    let (cell, line) = (app.get_cell_width(), app.get_cell_height());
    let y = at.y + line / 2.0;
    let button = PointerEventButton::Left;
    send(&app, WindowEvent::PointerPressed { position: slint::LogicalPosition::new(at.x + 1.0, y), button });
    let end = slint::LogicalPosition::new(at.x + 4.75 * cell, y);
    send(&app, WindowEvent::PointerMoved { position: end });
    send(&app, WindowEvent::PointerReleased { position: end, button });
    send(&app, WindowEvent::KeyPressed { text: Key::Control.into() });
    send(&app, WindowEvent::KeyPressed { text: Key::Shift.into() });
    press(&app, "C");
    send(&app, WindowEvent::KeyReleased { text: Key::Shift.into() });
    send(&app, WindowEvent::KeyReleased { text: Key::Control.into() });
    assert_eq!(app.invoke_paste_text(), "hello", "the first five cells, copied");

    // 30 lines: 61 of output and the prompt's empty line put 33 at the top.
    assert!(line_reads(&app, &view, "33"), "the top line");
    assert!(!line_reads(&app, &view, "30"));
    send(
        &app,
        WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(at.x + 10.0, y),
            delta_x: 0.0,
            delta_y: 120.0,
        },
    );
    assert!(line_reads(&app, &view, "30"), "a notch up shows three lines more");
}

/// Renders the window on Qt in each look ([354]), to compare Original with
/// master's and look at Tight bevel (`zyme_app::testing::render_each_look`):
/// `ZYME_LOOK_SHOT=/tmp/shots QT_QPA_PLATFORM=offscreen cargo test -p zyme-terminal -- --ignored the_window_rendered_in_each_look`.
#[test]
#[ignore = "renders on Qt, by hand"]
fn the_window_rendered_in_each_look() {
    if std::env::var("ZYME_LOOK_SHOT").is_err() {
        return;
    }
    zyme_app::init("zyme-terminal").expect("Qt");
    let app = App::new().expect("window");
    app.window().set_size(slint::LogicalSize::new(800.0, 500.0));
    show(&app, 80, 24, b"$ ls\r\nnotes.txt  pictures\r\n$ ");
    zyme_app::testing::render_each_look(&app, "terminal");
}
