//! The menu bar (`@zyme` `ZMenuBar`) driven headless on Slint's testing
//! backend: opened, switched and closed by the pointer and the keys, a
//! submenu, a disabled item, and the keyboard handed back on closing.

use std::cell::Cell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};

use super::Hello;

fn window() -> Hello {
    i_slint_backend_testing::init_no_event_loop();
    let hello = Hello::new().expect("window");
    hello.window().set_size(slint::LogicalSize::new(520.0, 320.0));
    hello
}

/// The element named `label` for assistive technology: a title or a line.
fn element(hello: &Hello, label: &str) -> Option<ElementHandle> {
    ElementHandle::find_by_accessible_label(hello, label).next()
}

fn centre(hello: &Hello, label: &str) -> LogicalPosition {
    let found = element(hello, label).unwrap_or_else(|| panic!("{label} shows"));
    let (at, size) = (found.absolute_position(), found.size());
    LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn hover(hello: &Hello, position: LogicalPosition) {
    hello.window().dispatch_event(WindowEvent::PointerMoved { position });
    // Hover is seen through `changed has-hover`, which runs here.
    slint::platform::update_timers_and_animations();
}

fn click(hello: &Hello, position: LogicalPosition) {
    hover(hello, position);
    let button = PointerEventButton::Left;
    hello.window().dispatch_event(WindowEvent::PointerPressed { position, button });
    hello.window().dispatch_event(WindowEvent::PointerReleased { position, button });
    slint::platform::update_timers_and_animations();
}

fn key(hello: &Hello, key: Key) {
    let text = SharedString::from(char::from(key).to_string());
    hello.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    hello.window().dispatch_event(WindowEvent::KeyReleased { text });
}

#[test]
fn the_pointer_opens_switches_and_closes_the_menus() {
    let hello = window();
    let quits = Rc::new(Cell::new(0));
    hello.on_quit({
        let quits = Rc::clone(&quits);
        move || quits.set(quits.get() + 1)
    });
    assert_eq!(hello.get_open_menu(), -1, "closed at first");
    assert!(element(&hello, "Quit").is_none(), "no menu shows");

    click(&hello, centre(&hello, "File"));
    assert_eq!(hello.get_open_menu(), 0, "a press on File opens it");
    assert!(element(&hello, "Quit").is_some(), "with its items");

    hover(&hello, centre(&hello, "View"));
    assert_eq!(hello.get_open_menu(), 1, "the pointer on View switches to it");
    assert!(element(&hello, "Quit").is_none() && element(&hello, "Text size").is_some());

    click(&hello, centre(&hello, "View"));
    assert_eq!(hello.get_open_menu(), -1, "a press on the open title closes it");
    hover(&hello, centre(&hello, "Help"));
    assert_eq!(hello.get_open_menu(), -1, "and hovering a title then opens nothing");

    click(&hello, centre(&hello, "Help"));
    click(&hello, LogicalPosition::new(500.0, 300.0));
    assert_eq!(hello.get_open_menu(), -1, "a press outside closes it");
    assert_eq!(hello.get_said(), "", "and chooses nothing");

    // A submenu opens on hover; its line chosen closes everything.
    click(&hello, centre(&hello, "View"));
    assert!(element(&hello, "Large").is_none(), "no submenu yet");
    hover(&hello, centre(&hello, "Text size"));
    click(&hello, centre(&hello, "Large"));
    assert_eq!(hello.get_open_menu(), -1);
    assert_eq!(hello.get_said(), "Chose large.");

    // A disabled item does nothing; Reset is enabled now Large is set.
    click(&hello, centre(&hello, "View"));
    click(&hello, centre(&hello, "Full screen"));
    assert_eq!(hello.get_open_menu(), 1, "a disabled item neither chooses nor closes");
    click(&hello, centre(&hello, "Reset text size"));
    assert_eq!(hello.get_said(), "Chose reset.");

    // An item wired to a Rust callback.
    click(&hello, centre(&hello, "File"));
    click(&hello, centre(&hello, "Quit"));
    assert_eq!(quits.get(), 1, "Quit calls quit");
}

#[test]
fn the_keys_move_through_the_menus_and_hand_the_keyboard_back() {
    let hello = window();
    key(&hello, Key::F10);
    assert_eq!(hello.get_open_menu(), 0, "F10 opens the first menu");
    key(&hello, Key::RightArrow);
    assert_eq!(hello.get_open_menu(), 1, "Right moves to View");
    key(&hello, Key::LeftArrow);
    key(&hello, Key::LeftArrow);
    assert_eq!(hello.get_open_menu(), 2, "Left wraps round to Help");
    key(&hello, Key::Escape);
    assert_eq!(hello.get_open_menu(), -1, "Escape closes");

    // Back with the app's keys, F10 opens again: View's first item is
    // highlighted, Right opens its submenu at Small, Down moves to Medium.
    key(&hello, Key::F10);
    assert_eq!(hello.get_open_menu(), 0, "the keyboard came back on closing");
    key(&hello, Key::RightArrow);
    key(&hello, Key::RightArrow);
    assert!(element(&hello, "Small").is_some(), "Right opens the submenu");
    key(&hello, Key::Escape);
    assert!(element(&hello, "Small").is_none(), "Escape closes the submenu first");
    assert_eq!(hello.get_open_menu(), 1, "and leaves the menu open");
    key(&hello, Key::Return);
    key(&hello, Key::DownArrow);
    key(&hello, Key::DownArrow);
    key(&hello, Key::Return);
    assert_eq!(hello.get_said(), "Chose large.", "Enter opened it, Down twice, Enter chose");
    assert_eq!(hello.get_open_menu(), -1);

    // Down skips the disabled Full screen, wrapping to the top.
    key(&hello, Key::F10);
    key(&hello, Key::RightArrow);
    for _ in 0..3 {
        key(&hello, Key::DownArrow);
    }
    key(&hello, Key::Return);
    assert!(element(&hello, "Small").is_some(), "Down three times from Text size, past Full screen, is Text size");
    key(&hello, Key::Escape);
    key(&hello, Key::DownArrow);
    key(&hello, Key::Return);
    assert_eq!(hello.get_said(), "Chose reset.");

    // The keys only reach the menu while one is open.
    key(&hello, Key::DownArrow);
    key(&hello, Key::Return);
    assert_eq!(hello.get_said(), "Chose reset.", "closed, Enter chooses nothing");
}

/// A colour as `#rrggbbaa`, to compare.
fn hex(colour: slint::Color) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", colour.red(), colour.green(), colour.blue(), colour.alpha())
}

/// The theme's tokens on a window: ground, muted, pasteboard, line, wash,
/// scrim.
fn shades(hello: &Hello) -> [String; 6] {
    let theme = hello.global::<super::Theme>();
    [
        theme.get_ground(),
        theme.get_muted(),
        theme.get_pasteboard(),
        theme.get_line(),
        theme.get_wash(),
        theme.get_scrim(),
    ]
    .map(hex)
}

#[test]
fn the_theme_init_read_paints_the_window_and_moves_every_shade() {
    let hello = window();
    // Grey, the default: the values from before themes ([218]).
    let grey = ["#1a1a1aff", "#8f8f8aff", "#0e0e0eff", "#e9e9e338", "#e9e9e314", "#1a1a1ab8"];
    assert_eq!(shades(&hello), grey);
    assert_eq!(hello.global::<super::Theme>().get_ground(), zyme_app::theme::GREY);

    // Research blue, read from a settings file as init reads the user's,
    // and set on the window as main does.
    let dir = std::env::temp_dir().join(format!("zyme-hello-theme-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    let file = dir.join("settings.json");
    std::fs::write(&file, r##"{"theme": {"ground": "#0047ab"}}"##).expect("write");
    zyme_app::theme::load_from(&file);
    let _ = std::fs::remove_dir_all(&dir);
    hello.global::<super::Theme>().set_ground(zyme_app::ground());
    // The ground and its shades take the master's hue; the ink's don't
    // move, but muted is lifted to 4.5:1 against the blue ([221]).
    let blue = ["#0047abff", "#c1c1bbff", "#003699ff", "#e9e9e338", "#e9e9e314", "#0047abb8"];
    assert_eq!(shades(&hello), blue);

    // Grey again puts everything back.
    hello.global::<super::Theme>().set_ground(zyme_app::theme::GREY);
    assert_eq!(shades(&hello), grey);
}

/// [230]: a running window follows the theme as Settings changes it, read
/// from the file within a tick of the watch, and an unchanged file, or a
/// change that leaves the ground, paints nothing.
#[test]
fn a_running_window_follows_a_theme_change() {
    let hello = window();
    let dir = std::env::temp_dir().join(format!("zyme-hello-follow-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    let file = dir.join("settings.json");
    // Written whole and renamed in, as `zyme_settings::Store` writes.
    let store = |json: &str| {
        let new = dir.join("settings.json.new");
        std::fs::write(&new, json).expect("write");
        std::fs::rename(&new, &file).expect("rename");
    };
    let tick = || {
        i_slint_backend_testing::mock_elapsed_time(zyme_app::theme::EVERY);
        slint::platform::update_timers_and_animations();
    };
    store(r##"{"theme": {"ground": "#1a1a1a"}}"##);
    let painted = Rc::new(Cell::new(0));
    let counted = Rc::clone(&painted);
    zyme_app::theme::follow_file(&hello, Some(file.clone()), move |hello, ground| {
        counted.set(counted.get() + 1);
        hello.global::<super::Theme>().set_ground(ground);
    });
    let ground = || hello.global::<super::Theme>().get_ground();
    assert_eq!((ground(), painted.get()), (zyme_app::theme::GREY, 1), "painted once before it shows");

    // Nothing changed: nothing painted.
    tick();
    assert_eq!(painted.get(), 1);
    // The background changed, the theme didn't: read, not painted.
    store(r##"{"background": {"logo": false}, "theme": {"ground": "#1a1a1a"}}"##);
    tick();
    assert_eq!(painted.get(), 1);

    // Research blue chosen: the window and every shade follow at once.
    store(r##"{"theme": {"ground": "#0047ab"}}"##);
    tick();
    assert_eq!((ground(), painted.get()), (slint::Color::from_rgb_u8(0x00, 0x47, 0xab), 2));
    assert_eq!(shades(&hello)[2], "#003699ff", "the pasteboard with it");
    // Not before the watch looks again.
    store(r##"{"theme": {"ground": "#8a3b2e", "custom": "#8a3b2e"}}"##);
    i_slint_backend_testing::mock_elapsed_time(zyme_app::theme::EVERY / 5);
    slint::platform::update_timers_and_animations();
    assert_eq!(painted.get(), 2);
    tick();
    assert_eq!((ground(), painted.get()), (slint::Color::from_rgb_u8(0x8a, 0x3b, 0x2e), 3));

    // The window gone, the watch lets it go.
    drop(hello);
    store(r##"{"theme": {"ground": "#0047ab"}}"##);
    tick();
    assert_eq!(painted.get(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}
