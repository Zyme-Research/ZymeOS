//! Look driven headless: the order, the steps, the keys and the camera
//! through the window's callbacks.

use std::fs;

use slint::platform::WindowEvent;

use super::*;

/// A scratch folder of its own per test.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("zyme-look-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        Scratch(dir)
    }

    fn picture(&self, name: &str, width: u32, height: u32) -> PathBuf {
        let path = self.0.join(name);
        image::RgbaImage::from_pixel(width, height, image::Rgba([200, 30, 30, 255])).save(&path).expect("save");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A window on `picture` stepping through `order`, 1000 × 500 for the
/// camera, pictures read in place.
fn window(picture: &Path, order: Vec<PathBuf>) -> (App, Rc<RefCell<Look>>) {
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    let look = Rc::new(RefCell::new(Look::new(None)));
    wire(&app, &look);
    look.borrow_mut().open(picture.to_owned(), order);
    app.invoke_resized(1000.0, 500.0);
    (app, look)
}

fn key(app: &App, key: impl Into<slint::SharedString>) {
    let text = key.into();
    app.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    app.window().dispatch_event(WindowEvent::KeyReleased { text });
}

#[test]
fn opened_alone_it_steps_through_its_folder_by_name() {
    let scratch = Scratch::new("folder");
    // Only the names count here.
    for name in ["scan 10.png", "scan 2.png", "b.jpg", ".hidden.png"] {
        fs::write(scratch.0.join(name), "").expect("file");
    }
    fs::write(scratch.0.join("notes.txt"), "not a picture").expect("text");
    fs::create_dir(scratch.0.join("sub.png")).expect("a folder");
    let names = |order: Vec<PathBuf>| -> Vec<String> {
        order.iter().map(|path| path.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect()
    };
    assert_eq!(names(folder_order(&scratch.0.join("b.jpg"))), ["b.jpg", "scan 2.png", "scan 10.png"]);
    // A dot file is left out, unless it's the one opened.
    assert_eq!(
        names(folder_order(&scratch.0.join(".hidden.png"))),
        [".hidden.png", "b.jpg", "scan 2.png", "scan 10.png"]
    );
}

#[test]
fn the_command_line() {
    let parse = |args: &[&str]| options(args.iter().map(std::ffi::OsString::from));
    assert_eq!(parse(&["a.png"]), Ok(Options { picture: Some("a.png".into()), ..Options::default() }));
    assert_eq!(
        parse(&["--fullscreen", "--order", "/z/a.png"]),
        Ok(Options { fullscreen: true, order: true, picture: Some("/z/a.png".into()) })
    );
    assert_eq!(parse(&[]), Ok(Options::default()));
    assert!(parse(&["--order"]).is_err());
    assert!(parse(&["a.png", "b.png"]).is_err());
    assert!(parse(&["--zoom"]).is_err());
}

#[test]
fn the_arrows_step_through_the_order_it_was_handed() {
    let scratch = Scratch::new("steps");
    let a = scratch.picture("a.png", 400, 200);
    let c = scratch.picture("c.png", 40, 20);
    let broken = scratch.0.join("d.png");
    fs::write(&broken, "not a png").expect("broken");
    // Files' order, not the folder's: c, a, d.
    let (app, look) = window(&a, vec![c.clone(), a.clone(), broken.clone()]);
    assert_eq!((app.get_name(), app.get_position()), ("a.png".into(), "2 / 3".into()));
    assert!(app.get_ready());
    // Fitted, never past 100%: a small picture at its own size, centred.
    assert_eq!((app.get_picture_width(), app.get_picture_height()), (400.0, 200.0));
    assert_eq!((app.get_picture_x(), app.get_picture_y()), (300.0, 150.0));
    assert_eq!(app.get_zoom(), "100%");
    // Its neighbours are read already.
    assert!(look.borrow().read.contains_key(&c) && look.borrow().read.contains_key(&broken));

    key(&app, Key::LeftArrow);
    assert_eq!((app.get_name(), app.get_position()), ("c.png".into(), "1 / 3".into()));
    assert_eq!(app.get_picture_width(), 40.0);
    // At the first, Left stays; what's two away is let go.
    key(&app, Key::LeftArrow);
    assert_eq!(app.get_name(), "c.png");
    assert!(!look.borrow().read.contains_key(&broken));

    // One that can't be read is said, and stepping goes on.
    key(&app, Key::RightArrow);
    key(&app, Key::RightArrow);
    assert_eq!(app.get_name(), "d.png");
    assert!(!app.get_ready() && app.get_failed());
    key(&app, Key::RightArrow);
    assert_eq!(app.get_name(), "d.png", "at the last it stays");
    key(&app, Key::LeftArrow);
    assert!(app.get_ready() && !app.get_failed());
}

#[test]
fn zoom_fit_one_to_one_and_a_drag() {
    let scratch = Scratch::new("zoom");
    let wide = scratch.picture("wide.png", 4000, 1000);
    let (app, _look) = window(&wide, Vec::new());
    assert_eq!(app.get_position(), "", "alone, no place to show");
    // Fitted to the window.
    assert_eq!((app.get_picture_width(), app.get_picture_height()), (1000.0, 250.0));
    assert_eq!(app.get_zoom(), "25%");
    assert!(!app.get_pixelated());

    // The wheel zooms toward the cursor: the point under it stays.
    let (x, y) = (200.0, 300.0);
    let under = |app: &App| {
        let zoom = app.get_picture_width() / 4000.0;
        ((x - app.get_picture_x()) / zoom, (y - app.get_picture_y()) / zoom)
    };
    let before = under(&app);
    app.invoke_wheel(x, y, 60.0);
    assert!(app.get_picture_width() > 1000.0);
    let after = under(&app);
    assert!((before.0 - after.0).abs() < 0.5 && (before.1 - after.1).abs() < 0.5, "{before:?} {after:?}");

    // 1 is 100%, past which the pixels show as squares only above it; 0 fits.
    key(&app, "1");
    assert_eq!((app.get_zoom(), app.get_picture_width()), ("100%".into(), 4000.0));
    assert!(!app.get_pixelated());
    key(&app, "+");
    assert_eq!(app.get_zoom(), "125%");
    assert!(app.get_pixelated());
    key(&app, "-");
    key(&app, "-");
    assert_eq!(app.get_zoom(), "80%");
    key(&app, "0");
    assert_eq!((app.get_zoom(), app.get_picture_x()), ("25%".into(), 0.0));

    // A drag follows the hand, from the press.
    key(&app, "1");
    let (x0, y0) = (app.get_picture_x(), app.get_picture_y());
    app.invoke_pressed(500.0, 250.0);
    app.invoke_dragged(450.0, 270.0);
    app.invoke_dragged(400.0, 260.0);
    assert_eq!((app.get_picture_x(), app.get_picture_y()), (x0 - 100.0, y0 + 10.0));
    app.invoke_released();
    app.invoke_dragged(0.0, 0.0);
    assert_eq!(app.get_picture_x(), x0 - 100.0, "a move after the release doesn't pan");

    // A zoomed picture keeps its zoom through a resize; a fitted one refits.
    app.invoke_resized(800.0, 400.0);
    assert_eq!(app.get_zoom(), "100%");
    key(&app, "0");
    app.invoke_resized(2000.0, 1000.0);
    assert_eq!(app.get_zoom(), "50%");
}

#[test]
fn a_piece_shows_as_its_canvas_and_nothing_outside_it() {
    let scratch = Scratch::new("piece");
    // A 40 × 30 canvas, a layer hanging 20 px past its left and bottom.
    let mut doc = zyme_format::Document::new(40, 30);
    let mut layer =
        zyme_format::Layer::new("past", image::RgbaImage::from_pixel(50, 40, image::Rgba([0, 0, 200, 255])));
    (layer.props.x, layer.props.y) = (-20, 10);
    doc.layers.push(layer);
    let piece = scratch.0.join("study.zyme");
    zyme_format::save_as(&piece, &mut doc).expect("piece");
    let (app, _look) = window(&piece, Vec::new());
    assert!(app.get_ready() && !app.get_failed());
    key(&app, "1");
    assert_eq!((app.get_picture_width(), app.get_picture_height()), (40.0, 30.0));
}

#[test]
fn it_opens_in_a_window_and_one_esc_closes_it() {
    let scratch = Scratch::new("windowed");
    let a = scratch.picture("a.png", 4, 3);
    let (app, _look) = window(&a, Vec::new());
    app.show().expect("show");
    assert!(!app.window().is_fullscreen());
    key(&app, Key::Escape);
    assert!(!app.window().is_visible());
}

#[test]
fn f_toggles_fullscreen_and_esc_leaves_it_then_closes() {
    let scratch = Scratch::new("keys");
    let a = scratch.picture("a.png", 4, 3);
    let (app, _look) = window(&a, Vec::new());
    app.show().expect("show");
    key(&app, "f");
    assert!(app.window().is_fullscreen());
    key(&app, Key::Escape);
    assert!(!app.window().is_fullscreen());
    assert!(app.window().is_visible());
    key(&app, "F");
    key(&app, "F");
    assert!(!app.window().is_fullscreen());
    key(&app, Key::Escape);
    assert!(!app.window().is_visible());
}

/// The window stops at its minimum size and nothing is cut off there
/// (`core/app-feel.md` §3.15): before a picture arrives, with one showing
/// under a long name, and with one that can't be read.
#[test]
fn nothing_is_cut_off_at_the_minimum_size() {
    let scratch = Scratch::new("minimum");
    let long = scratch.picture("a picture with a very long name that runs on and on past any window.png", 400, 300);
    let (app, _look) = window(&long, vec![long.clone(); 1200]);
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.set_ready(false);
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.set_failed(true);
    zyme_app::testing::assert_fits_at_minimum(&app);
}
