//! Viz driven headless: drops, a paste, the pointer and the keys through
//! the window, the menus' ids, and a board saved and opened again.

use std::fs;

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{DataTransfer, LogicalPosition};
use zyme_filing::clipboard::Clip;
use zyme_filing::ops::Paste;
use zyme_format::{RgbaImage, Transform};

use super::*;

/// A scratch folder of its own per test.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("zyme-viz-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        Scratch(dir)
    }

    fn picture(&self, name: &str, width: u32, height: u32, rgba: [u8; 4]) -> PathBuf {
        let path = self.0.join(name);
        RgbaImage::from_pixel(width, height, image::Rgba(rgba)).save(&path).expect("save");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A window on an empty board, the board 1000 × 800 at 100% with its
/// origin in the middle, pictures read in place, Files' clipboard in
/// `scratch`.
fn window(scratch: &Scratch) -> (App, Rc<RefCell<Viz>>) {
    // Once a thread: each test has its own, and one opens two windows.
    thread_local!(static READY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if !READY.replace(true) {
        i_slint_backend_testing::init_no_event_loop();
    }
    let app = App::new().expect("window");
    let viz = Rc::new(RefCell::new(Viz::new(None, Clipboard::at(&scratch.0), false)));
    wire(&app, &viz);
    // The bars take 44 + 1 above and 1 + 24 below.
    app.window().set_size(slint::LogicalSize::new(1000.0, 870.0));
    app.invoke_view_resized(1000.0, 800.0);
    viz.borrow_mut().board.camera.fit(None);
    present(&app, &viz.borrow());
    (app, viz)
}

fn key(app: &App, text: impl Into<slint::SharedString>) {
    let text = text.into();
    app.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    app.window().dispatch_event(WindowEvent::KeyReleased { text });
}

/// Mod + `text`.
fn command(app: &App, text: &str) {
    let control: slint::SharedString = char::from(Key::Control).into();
    app.window().dispatch_event(WindowEvent::KeyPressed { text: control.clone() });
    key(app, text);
    app.window().dispatch_event(WindowEvent::KeyReleased { text: control });
}

fn carrying(paths: Vec<PathBuf>) -> DataTransfer {
    let mut data = DataTransfer::default();
    data.set_file_paths(paths);
    data
}

#[test]
fn files_dropped_land_where_they_re_let_go() {
    let scratch = Scratch::new("drop");
    let red = scratch.picture("red.png", 80, 40, [200, 0, 0, 255]);
    let blue = scratch.picture("blue.png", 30, 30, [0, 0, 200, 255]);
    let notes = scratch.0.join("notes.txt");
    fs::write(&notes, "words").expect("text");
    let (app, viz) = window(&scratch);
    assert!(app.get_empty());
    assert!(app.invoke_carries_files(carrying(vec![red.clone()])));
    assert!(!app.invoke_carries_files(DataTransfer::default()));

    // At (600, 500) on screen: (100, 100) on the board.
    app.invoke_files_dropped(600.0, 500.0, carrying(vec![red.clone(), notes, blue]));
    let v = viz.borrow();
    assert_eq!(v.board.pictures.len(), 2);
    assert_eq!(v.board.pictures[0].centre(), (100.0, 100.0));
    assert_eq!(v.board.pictures[1].centre(), (136.0, 136.0), "the next cascades");
    assert_eq!(v.status, "Dropped 2; skipped 1 file Viz can't open.");
    assert!(!app.get_empty() && app.get_has_selection() && app.get_unsaved());
    assert_eq!(app.get_pictures().row_count(), 2);
    assert_eq!(app.get_handles().row_count(), 4, "the box round both");
    assert_eq!(app.get_edges().row_count(), 3, "each one's edge and the box");
    let red_layer = v.board.with_document(|doc| doc.layers[0].props.derived_from.clone());
    assert_eq!(red_layer.as_deref(), Some(red.to_string_lossy().as_ref()), "its path is its lineage");
}

#[test]
fn a_paste_lands_what_files_copied() {
    let scratch = Scratch::new("paste");
    let picture = scratch.picture("copied.png", 50, 50, [0, 120, 0, 255]);
    let (app, viz) = window(&scratch);
    command(&app, "v");
    assert_eq!(viz.borrow().status, "Nothing to paste: the clipboard holds no pictures.");
    Clipboard::at(&scratch.0).write(&Clip { paths: vec![picture], how: Paste::Copy }).expect("copy");
    command(&app, "v");
    let v = viz.borrow();
    assert_eq!(v.board.pictures.len(), 1);
    // The pointer isn't over the board: the middle of the view.
    assert_eq!(v.board.pictures[0].centre(), (0.0, 0.0));
    assert_eq!(v.status, "");
}

/// A PNG copied (here cut) in Files on another workspace ([250]): a menu
/// opening turns Paste on, the board's right-click Paste lands it where it
/// was clicked, and the source and the clipboard are untouched. A text
/// file alone on the clipboard leaves Paste greyed.
#[test]
fn the_right_click_pastes_what_files_copied_where_it_was_clicked() {
    let scratch = Scratch::new("paste-here");
    let picture = scratch.picture("copied.png", 50, 50, [0, 120, 0, 255]);
    let notes = scratch.0.join("notes.txt");
    fs::write(&notes, "words").expect("text");
    let (app, viz) = window(&scratch);
    let clipboard = Clipboard::at(&scratch.0);
    clipboard.write(&Clip { paths: vec![notes.clone()], how: Paste::Copy }).expect("copy");
    app.invoke_paste_check();
    assert!(!app.get_can_paste(), "no picture copied");

    let cut = Clip { paths: vec![picture.clone()], how: Paste::Move };
    clipboard.write(&cut).expect("cut in Files");
    app.invoke_paste_check();
    assert!(app.get_can_paste(), "a picture copied in Files");
    app.invoke_board_pointed(700.0, 300.0);
    app.invoke_menu_chosen("edit.paste-here".into());
    let v = viz.borrow();
    assert_eq!(v.board.pictures.len(), 1);
    assert_eq!(v.board.pictures[0].centre(), v.board.camera.to_board((700.0, 300.0)), "where it was clicked");
    assert_ne!(v.board.pictures[0].centre(), (0.0, 0.0));
    assert!(picture.exists(), "a cut in Files is a copy here");
    assert_eq!(clipboard.read(), Some(cut), "and stays on the clipboard");
}

#[test]
fn the_pointer_and_the_keys_arrange_with_undo() {
    let scratch = Scratch::new("arrange");
    let red = scratch.picture("red.png", 100, 100, [200, 0, 0, 255]);
    let (app, viz) = window(&scratch);
    app.invoke_files_dropped(500.0, 400.0, carrying(vec![red]));
    key(&app, char::from(Key::Escape));
    assert!(!app.get_has_selection(), "Esc selects nothing");

    // Press on the picture, drag it 40 right, let go.
    let window = app.window();
    let at = |x: f32, y: f32| LogicalPosition::new(x, y);
    window.dispatch_event(WindowEvent::PointerMoved { position: at(500.0, 444.0) });
    let (x, y) = (500.0, 400.0 + 44.0 + 1.0);
    window.dispatch_event(WindowEvent::PointerMoved { position: at(x, y) });
    window.dispatch_event(WindowEvent::PointerPressed { position: at(x, y), button: PointerEventButton::Left });
    window.dispatch_event(WindowEvent::PointerMoved { position: at(x + 20.0, y) });
    window.dispatch_event(WindowEvent::PointerMoved { position: at(x + 40.0, y) });
    window.dispatch_event(WindowEvent::PointerReleased { position: at(x + 40.0, y), button: PointerEventButton::Left });
    assert!(app.get_has_selection());
    assert_eq!(viz.borrow().board.pictures[0].centre(), (40.0, 0.0));
    assert_eq!(app.get_cursor(), board::Cursor::Move.index());

    key(&app, "h");
    assert!(viz.borrow().board.pictures[0].transform.flip_x);
    command(&app, "z");
    assert!(!viz.borrow().board.pictures[0].transform.flip_x, "the flip undone");
    command(&app, "z");
    assert_eq!(viz.borrow().board.pictures[0].centre(), (0.0, 0.0), "the move undone");
    assert!(app.get_can_redo());
    key(&app, char::from(Key::Delete));
    assert!(viz.borrow().board.pictures.is_empty());
    assert!(app.get_empty());
    command(&app, "z");
    assert_eq!(viz.borrow().board.pictures.len(), 1);

    // The Keys sheet is modal.
    key(&app, "?");
    assert!(app.get_keys_open());
    key(&app, "h");
    assert!(!viz.borrow().board.pictures[0].transform.flip_x, "swallowed");
    key(&app, char::from(Key::Escape));
    assert!(!app.get_keys_open());
}

#[test]
fn a_saved_board_opens_again_exactly_as_it_was_left() {
    let scratch = Scratch::new("save");
    let red = scratch.picture("red.png", 120, 60, [200, 0, 0, 255]);
    let blue = scratch.picture("blue.png", 40, 80, [0, 0, 200, 255]);
    let (app, viz) = window(&scratch);
    app.invoke_files_dropped(500.0, 400.0, carrying(vec![red, blue]));
    {
        let mut v = viz.borrow_mut();
        let pictures = &mut v.board.pictures;
        pictures[0].transform = Transform { scale: 0.25, scale_y: None, rotation: 30.0, flip_x: true, flip_y: false };
        pictures[1].transform = Transform { scale: 3.0, scale_y: Some(1.5), ..Transform::IDENTITY };
        pictures[1].x = -400;
        assert!(v.save(Some(scratch.0.join("refs"))), "{}", v.status);
        assert_eq!(v.status, "Saved refs.zyme.");
        assert!(!v.board.unsaved);
    }
    let path = scratch.0.join("refs.zyme");
    let manifest = fs::read_to_string(path.join("manifest.json")).expect("manifest");
    assert!(manifest.contains("\"transform\"") && manifest.contains("\"rotation\": 30.0"));

    // Opened again: the same pictures, in the same places, the same pixels.
    let saved: Vec<(i32, i32, Transform)> = {
        let v = viz.borrow();
        let [x0, y0, ..] = v.board.bounds().expect("bounds");
        v.board.pictures.iter().map(|p| (p.x - x0 as i32, p.y - y0 as i32, p.transform)).collect()
    };
    let (other, reopened) = window(&scratch);
    open_path(&other, &reopened, path.clone());
    let r = reopened.borrow();
    let back: Vec<(i32, i32, Transform)> = r.board.pictures.iter().map(|p| (p.x, p.y, p.transform)).collect();
    assert_eq!(back, saved);
    assert_eq!(r.board.pictures[0].size(), (120, 60), "full resolution, however it shows");
    assert_eq!(r.name(), "refs.zyme");
    assert!(!r.board.unsaved);
    drop(r);

    // Saved again in place, one moved: the canvas follows the pictures.
    {
        let mut v = reopened.borrow_mut();
        v.board.pictures[1].x += 5;
        assert!(v.save(None));
    }
    let doc = zyme_format::load(&path).expect("load");
    assert_eq!(doc.layers[1].props.x - doc.layers[0].props.x, saved[1].0 - saved[0].0 + 5);

    // What Files' thumbnails and Promise see: the board flattened, its
    // canvas the pictures' bounds.
    let flat = zyme_thumbs::picture(&path).expect("flattened");
    let bounds = reopened.borrow().board.bounds().expect("bounds");
    assert_eq!(i64::from(flat.width()), bounds[2] - bounds[0]);
    assert_eq!(i64::from(flat.height()), bounds[3] - bounds[1]);
    let blue_middle = reopened.borrow().board.pictures[1].centre();
    let pixel = flat.get_pixel((blue_middle.0 - bounds[0] as f64) as u32, (blue_middle.1 - bounds[1] as f64) as u32);
    assert_eq!(pixel.0, [0, 0, 200, 255]);
}

#[test]
fn the_board_colour_is_picked_in_the_colour_picker() {
    use i_slint_backend_testing::ElementHandle;
    let scratch = Scratch::new("picker");
    let red = scratch.picture("red.png", 40, 40, [200, 0, 0, 255]);
    let (app, viz) = window(&scratch);
    app.show().expect("show");
    app.invoke_files_dropped(500.0, 400.0, carrying(vec![red]));
    app.invoke_menu_chosen("file.board-settings".into());
    let send = |event| app.window().dispatch_event(event);
    let button = PointerEventButton::Left;
    let find = |label: &str| ElementHandle::find_by_accessible_label(&app, label).next().expect(label);
    let centre = |element: &ElementHandle| {
        let (at, size) = (element.absolute_position(), element.size());
        LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
    };
    let click = |position| {
        send(WindowEvent::PointerPressed { position, button });
        send(WindowEvent::PointerReleased { position, button });
    };
    assert!(!app.get_background_own(), "the theme's pasteboard, no colour of its own");

    // The panel's last swatch opens the picker on the board's colour; hex
    // typed over its field and Enter is the board's, one undo step.
    click(centre(&find("Another colour")));
    for text in ["#", "4", "0", "6", "0", "8", "0"] {
        key(&app, text);
    }
    key(&app, char::from(Key::Return));
    assert_eq!(app.get_background_hex(), "#406080");
    assert!(app.get_background_own(), "none of the swatches: the picker's swatch lit");
    assert_eq!(find("Hue").accessible_value().as_deref(), Some("210"));

    // A drag in the square, to its top: white, taken when it's let go.
    let square = find("Saturation and lightness");
    let (at, size) = (square.absolute_position(), square.size());
    let top = LogicalPosition::new(at.x + size.width / 2.0, at.y - 30.0);
    send(WindowEvent::PointerPressed { position: centre(&square), button });
    send(WindowEvent::PointerMoved { position: top });
    assert_eq!(app.get_background_hex(), "#406080", "not yet");
    send(WindowEvent::PointerReleased { position: top, button });
    assert_eq!(app.get_board_colour(), slint::Color::from_rgb_u8(0xff, 0xff, 0xff));

    // Escape closes the picker and gives the board its keys: Mod + Z takes
    // the drag's colour back, then the typed one.
    key(&app, char::from(Key::Escape));
    assert!(app.get_settings_open(), "the panel stays: Escape was the picker's");
    command(&app, "z");
    assert_eq!(app.get_background_hex(), "#406080");
    command(&app, "z");
    assert!(!app.get_background_own());
    assert!(viz.borrow().board.look().background.is_none(), "back to no colour of its own");
    app.hide().expect("hide");
}

/// [230]: the theme changed in Settings while Viz is open recolours the
/// window and a board without a background of its own, with no restart.
#[test]
fn an_open_board_follows_a_theme_change() {
    let scratch = Scratch::new("theme");
    let red = scratch.picture("red.png", 40, 40, [200, 0, 0, 255]);
    let settings = scratch.0.join("settings.json");
    let store = |json: &str| {
        let new = scratch.0.join("settings.json.new");
        fs::write(&new, json).expect("write");
        fs::rename(&new, &settings).expect("rename");
    };
    store(r##"{"theme": {"ground": "#1a1a1a"}}"##);
    let (app, viz) = window(&scratch);
    let following = Rc::clone(&viz);
    zyme_app::theme::follow_file(&app, Some(settings.clone()), move |app, ground| {
        themed(app, &following.borrow(), ground);
    });
    app.invoke_files_dropped(500.0, 400.0, carrying(vec![red]));
    assert_eq!(app.get_board_colour(), slint::Color::from_rgb_u8(0x0e, 0x0e, 0x0e));

    store(r##"{"theme": {"ground": "#0047ab"}}"##);
    i_slint_backend_testing::mock_elapsed_time(zyme_app::theme::EVERY);
    slint::platform::update_timers_and_animations();
    assert_eq!(app.global::<Theme>().get_ground(), slint::Color::from_rgb_u8(0x00, 0x47, 0xab));
    assert_eq!(app.get_board_colour(), slint::Color::from_rgb_u8(0x00, 0x36, 0x99), "Research blue's pasteboard");
    assert_eq!(app.get_background_hex(), "#003699");
    app.hide().expect("hide");
}

#[test]
fn board_settings_are_saved_with_the_board_and_other_boards_keep_theirs() {
    let scratch = Scratch::new("look");
    let red = scratch.picture("red.png", 40, 40, [200, 0, 0, 255]);
    let manifest = |path: &Path| fs::read_to_string(path.join("manifest.json")).expect("manifest");
    // The theme's pasteboard (Grey's, #0e0e0e), which a board without a
    // background of its own follows.
    let ground = slint::Color::from_rgb_u8(0x0e, 0x0e, 0x0e);

    // A board as every board was: today's look, no field for it.
    let (app, viz) = window(&scratch);
    app.invoke_files_dropped(500.0, 400.0, carrying(vec![red.clone()]));
    assert_eq!((app.get_board_colour(), app.get_grid()), (ground, 0));
    // Under Research blue it's that theme's pasteboard, and back again.
    app.global::<Theme>().set_ground(slint::Color::from_rgb_u8(0x00, 0x47, 0xab));
    present(&app, &viz.borrow());
    assert_eq!(app.get_board_colour(), slint::Color::from_rgb_u8(0x00, 0x36, 0x99));
    assert_eq!(app.get_background_hex(), "#003699");
    app.global::<Theme>().set_ground(zyme_app::theme::GREY);
    present(&app, &viz.borrow());
    assert_eq!(app.get_board_colour(), ground);
    assert!(viz.borrow_mut().save(Some(scratch.0.join("plain"))));
    let plain = scratch.0.join("plain.zyme");
    let plain_manifest = manifest(&plain);
    assert!(plain_manifest.contains("\"board\": {}"), "the mark alone: {plain_manifest}");

    // Another board, its look set from the File menu, live.
    app.invoke_menu_chosen("file.new".into());
    app.invoke_files_dropped(500.0, 400.0, carrying(vec![red]));
    app.invoke_menu_chosen("file.board-settings".into());
    assert!(app.get_settings_open());
    app.invoke_background_chosen("#f4f".into());
    assert_eq!(app.get_background_hex(), "#ff44ff");
    app.invoke_background_chosen("#F4F4EF".into());
    app.invoke_background_chosen("#f4f4e".into());
    assert_eq!(app.get_background_hex(), "#f4f4ef", "not a colour yet: no change");
    assert_eq!(app.get_board_colour(), slint::Color::from_rgb_u8(0xf4, 0xf4, 0xef));
    app.invoke_grid_chosen(2);
    assert_eq!(app.get_grid(), 2);
    assert!(app.get_grid_commands().starts_with('M'), "lines over the view");
    assert_eq!(app.get_grid_colour().red(), 0, "dark lines on a light ground");
    // Each change is an undo step, and the panel isn't modal.
    command(&app, "z");
    assert_eq!((app.get_grid(), app.get_grid_commands().as_str()), (0, ""));
    app.invoke_menu_chosen("edit.redo".into());
    assert_eq!(app.get_grid(), 2);
    key(&app, char::from(Key::Escape));
    assert!(!app.get_settings_open(), "Esc closes it");
    assert!(app.get_has_selection(), "and selects nothing only the next time");
    assert!(viz.borrow_mut().save(Some(scratch.0.join("styled"))));
    let styled = scratch.0.join("styled.zyme");
    let saved = manifest(&styled);
    assert!(saved.contains("\"background\": \"#f4f4ef\"") && saved.contains("\"grid\": \"lines\""), "{saved}");

    // Opened again, each board is as it was left.
    let (other, reopened) = window(&scratch);
    open_path(&other, &reopened, styled);
    assert_eq!(other.get_board_colour(), slint::Color::from_rgb_u8(0xf4, 0xf4, 0xef));
    assert_eq!((other.get_grid(), other.get_background_hex().as_str()), (2, "#f4f4ef"));
    assert!(!other.get_grid_commands().is_empty());
    open_path(&other, &reopened, plain.clone());
    assert_eq!((other.get_board_colour(), other.get_grid()), (ground, 0));
    assert_eq!(other.get_grid_commands(), "");
    // Saved unchanged, it writes the same manifest.
    assert!(reopened.borrow_mut().save(None));
    assert_eq!(manifest(&plain), plain_manifest);
}

/// A Z piece, 40 × 30: red over the canvas, and blue hanging 15 px past
/// its right and 10 past its bottom.
fn piece(scratch: &Scratch, name: &str) -> PathBuf {
    let mut doc = zyme_format::Document::new(40, 30);
    doc.layers.push(zyme_format::Layer::new("red", RgbaImage::from_pixel(40, 30, image::Rgba([200, 0, 0, 255]))));
    let mut blue = zyme_format::Layer::new("blue", RgbaImage::from_pixel(30, 30, image::Rgba([0, 0, 200, 255])));
    (blue.props.x, blue.props.y) = (25, 10);
    doc.layers.push(blue);
    let path = scratch.0.join(name);
    zyme_format::save_as(&path, &mut doc).expect("piece");
    path
}

/// The one picture on the board, as its pixels.
fn only_picture(viz: &Rc<RefCell<Viz>>) -> RgbaImage {
    let v = viz.borrow();
    assert_eq!(v.board.pictures.len(), 1, "one picture");
    v.board.with_document(|doc| doc.layers[0].pixels().clone())
}

#[test]
fn a_piece_opened_or_dropped_is_one_picture_of_its_canvas() {
    let scratch = Scratch::new("piece");
    let path = piece(&scratch, "study.zyme");
    let before = fs::read_to_string(path.join("manifest.json")).expect("manifest");

    // Opened: one flat picture, cropped to the canvas, on a new board.
    let (app, viz) = window(&scratch);
    open_path(&app, &viz, path.clone());
    let flat = only_picture(&viz);
    assert_eq!(flat.dimensions(), (40, 30), "the canvas, nothing outside it");
    assert_eq!(flat.get_pixel(0, 0).0, [200, 0, 0, 255]);
    assert_eq!(flat.get_pixel(39, 29).0, [0, 0, 200, 255]);
    {
        let v = viz.borrow();
        assert_eq!(v.status, "Opened study.zyme as one picture on a new board.");
        assert_eq!(v.name(), "", "untitled");
        let lineage = v.board.with_document(|doc| doc.layers[0].props.derived_from.clone());
        assert_eq!(lineage.as_deref(), Some(path.to_string_lossy().as_ref()));
    }
    // Saving asks where (it never writes over the piece), and makes a board.
    assert!(!viz.borrow_mut().save(None));
    assert!(viz.borrow_mut().save(Some(scratch.0.join("board"))));
    assert_eq!(fs::read_to_string(path.join("manifest.json")).expect("manifest"), before);
    let (other, reopened) = window(&scratch);
    open_path(&other, &reopened, scratch.0.join("board.zyme"));
    assert_eq!(reopened.borrow().name(), "board.zyme", "a board opens as itself");
    assert_eq!(only_picture(&reopened).dimensions(), (40, 30));

    // Dropped on a board: the same one picture.
    app.invoke_menu_chosen("file.new".into());
    app.invoke_files_dropped(500.0, 400.0, carrying(vec![path]));
    assert_eq!(only_picture(&viz), flat);
}

#[test]
fn a_board_dropped_on_a_board_is_one_flat_picture() {
    let scratch = Scratch::new("board-drop");
    let red = scratch.picture("red.png", 20, 20, [200, 0, 0, 255]);
    let blue = scratch.picture("blue.png", 20, 20, [0, 0, 200, 255]);
    let (app, viz) = window(&scratch);
    app.invoke_files_dropped(500.0, 400.0, carrying(vec![red, blue]));
    assert!(viz.borrow_mut().save(Some(scratch.0.join("refs"))));
    let (other, onto) = window(&scratch);
    other.invoke_files_dropped(500.0, 400.0, carrying(vec![scratch.0.join("refs.zyme")]));
    let bounds = viz.borrow().board.bounds().expect("bounds");
    let flat = only_picture(&onto);
    assert_eq!(i64::from(flat.width()), bounds[2] - bounds[0]);
    assert_eq!(i64::from(flat.height()), bounds[3] - bounds[1]);
}

#[test]
fn a_board_saved_before_the_mark_opens_as_a_board_and_takes_it_on_save() {
    let scratch = Scratch::new("old-board");
    let red = scratch.picture("red.png", 120, 60, [200, 0, 0, 255]);
    let blue = scratch.picture("blue.png", 40, 80, [0, 0, 200, 255]);
    let (app, viz) = window(&scratch);
    app.invoke_files_dropped(500.0, 400.0, carrying(vec![red, blue]));
    viz.borrow_mut().board.pictures[1].transform = Transform { rotation: 30.0, ..Transform::IDENTITY };
    assert!(viz.borrow_mut().save(Some(scratch.0.join("old"))));
    // As Viz wrote it before the mark: no `board`.
    let path = scratch.0.join("old.zyme");
    let manifest = |path: &Path| fs::read_to_string(path.join("manifest.json")).expect("manifest");
    let mut doc = zyme_format::load(&path).expect("load");
    doc.board = None;
    zyme_format::save(&path, &mut doc).expect("save");
    assert!(!manifest(&path).contains("\"board\""));

    let (other, reopened) = window(&scratch);
    open_path(&other, &reopened, path.clone());
    assert_eq!(reopened.borrow().board.pictures.len(), 2, "its pictures, each its own");
    assert_eq!(reopened.borrow().name(), "old.zyme");
    assert!(reopened.borrow_mut().save(None));
    assert!(manifest(&path).contains("\"board\": {}"), "marked on its next save");
}

#[test]
fn new_asks_twice_on_an_unsaved_board() {
    let scratch = Scratch::new("new");
    let red = scratch.picture("red.png", 10, 10, [200, 0, 0, 255]);
    let (app, viz) = window(&scratch);
    app.invoke_files_dropped(500.0, 400.0, carrying(vec![red]));
    app.invoke_menu_chosen("file.new".into());
    assert_eq!(viz.borrow().board.pictures.len(), 1);
    assert_eq!(viz.borrow().status, "This board isn't saved. New again to leave it.");
    app.invoke_menu_chosen("file.new".into());
    assert!(viz.borrow().board.pictures.is_empty());
    assert!(!app.get_unsaved());
}

#[test]
fn every_menu_item_does_something() {
    let ui = include_str!("../ui/app.slint");
    let ids: Vec<&str> = ui.split("id: \"").skip(1).filter_map(|rest| rest.split('"').next()).collect();
    assert!(ids.len() > 20, "{ids:?}");
    for id in ids {
        // New and the right-click's Paste ([250]) are the window's own.
        assert!(id == "file.new" || id == "edit.paste-here" || menu_action(id).is_some(), "{id} isn't an item");
    }
    assert_eq!(menu_action("arrange.front"), Some(Action::Arrange(Arrange::Top)));
}

/// The window stops at its minimum size and nothing is cut off there
/// (`core/app-feel.md` §3.15): an empty board, pictures on it and past it,
/// the Board settings panel, the colour picker from it, and the Keys sheet.
#[test]
fn nothing_is_cut_off_at_the_minimum_size() {
    use i_slint_backend_testing::ElementHandle;
    let scratch = Scratch::new("minimum");
    let red = scratch.picture("a picture with a very long name that runs on and on.png", 400, 300, [200, 0, 0, 255]);
    let (app, viz) = window(&scratch);
    app.show().expect("show");
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.invoke_files_dropped(500.0, 400.0, carrying(vec![red.clone()]));
    app.invoke_files_dropped(5000.0, 4000.0, carrying(vec![red]));
    command(&app, "a");
    viz.borrow_mut().status = "Saved a board with a very long name into a folder with a longer one, and more".into();
    present(&app, &viz.borrow());
    assert!(app.get_has_selection() && !app.get_empty());
    zyme_app::testing::assert_fits_at_minimum(&app);

    app.invoke_menu_chosen("file.board-settings".into());
    assert!(app.get_settings_open());
    zyme_app::testing::assert_fits_at_minimum(&app);
    // The panel's last swatch opens the colour picker.
    let swatch = ElementHandle::find_by_accessible_label(&app, "Another colour").next().expect("the swatch");
    let (at, size) = (swatch.absolute_position(), swatch.size());
    let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
    app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
    assert!(ElementHandle::find_by_accessible_label(&app, "Hue").next().is_some(), "the picker is open");
    zyme_app::testing::assert_fits_at_minimum(&app);
    key(&app, char::from(Key::Escape));
    key(&app, char::from(Key::Escape));
    assert!(!app.get_settings_open());

    key(&app, "?");
    assert!(app.get_keys_open());
    zyme_app::testing::assert_fits_at_minimum(&app);
}
