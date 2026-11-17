//! Write driven headless: files opened, edited, saved and reopened; the
//! changed mark; tabs; and the close sheet, through the window's callbacks.

use std::fs;

use slint::platform::{Key, WindowEvent};

use super::*;
use crate::doc::{Format, MAX_BYTES, Refusal, decode, encode};

/// A scratch folder of its own per test.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("zyme-write-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        Scratch(dir)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).expect("write");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The window, made with no event loop and no display, on `paths`.
fn window(paths: &[PathBuf]) -> (App, Shared) {
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    let shared = start(&app, paths);
    app.show().expect("show");
    (app, shared)
}

/// The window's tab rows.
fn rows(app: &App) -> Vec<TabRow> {
    app.get_tabs().iter().collect()
}

/// Types into the tab shown, as its page reports an edit.
fn type_text(app: &App, shared: &Shared, text: &str) {
    let id = shared.borrow().tabs.doc().id;
    app.invoke_edited(id, text.into());
}

// The bytes.

#[test]
fn line_endings_and_marks_come_back_as_they_were() {
    for bytes in [
        &b"one\ntwo\n"[..],
        b"one\r\ntwo\r\n",
        b"no newline at the end",
        b"\xef\xbb\xbfa byte-order mark\r\n",
        // Mixed: edited as it is, not normalised.
        b"one\r\ntwo\nthree\r",
        b"",
    ] {
        let (text, format) = decode(bytes.to_vec()).expect("text");
        assert!(!format.crlf || !text.contains('\r'), "a CRLF file is edited as LF");
        assert_eq!(encode(&text, format), bytes, "{:?} comes back byte for byte", String::from_utf8_lossy(bytes));
    }
    let (text, format) = decode(b"a\r\nb\r\n".to_vec()).expect("text");
    assert_eq!((text.as_str(), format), ("a\nb\n", Format { crlf: true, bom: false }));
    // A CRLF pasted into a CRLF file is one line ending, not two.
    assert_eq!(encode("a\r\nb\n", format), b"a\r\nb\r\n");
}

#[test]
fn what_isnt_plain_text_is_refused() {
    let scratch = Scratch::new("refused");
    let latin1 = scratch.file("latin1.txt", b"caf\xe9\n");
    let binary = scratch.file("binary.bin", b"PK\0\0");
    let large = scratch.file("large.txt", &vec![b'a'; usize::try_from(MAX_BYTES).expect("size") + 1]);
    assert!(matches!(Doc::open(1, &latin1), Err(Refusal::NotText)));
    assert!(matches!(Doc::open(1, &binary), Err(Refusal::NotText)));
    assert!(matches!(Doc::open(1, &large), Err(Refusal::TooLarge(_))));
    assert!(matches!(Doc::open(1, &scratch.0), Err(Refusal::NotAFile)));
    let limit = scratch.file("limit.txt", &vec![b'a'; usize::try_from(MAX_BYTES).expect("size")]);
    assert!(Doc::open(1, &limit).is_ok(), "up to the limit opens");

    // In the window: said plainly, and nothing opened in its place.
    let (app, _shared) = window(std::slice::from_ref(&latin1));
    assert!(app.get_status().contains("isn't plain UTF-8 text"), "{}", app.get_status());
    let rows = rows(&app);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Untitled");
}

// Open, edit, save, reopen.

#[test]
fn a_file_opened_edited_and_saved_reopens_as_saved() {
    let scratch = Scratch::new("round-trip");
    let path = scratch.file("notes.txt", b"first line\r\nsecond line\r\n");
    let (app, shared) = window(std::slice::from_ref(&path));
    let rows_now = rows(&app);
    assert_eq!(rows_now.len(), 1, "the file takes the blank tab's place");
    assert_eq!(rows_now[0].name, "notes.txt");
    assert_eq!(rows_now[0].text, "first line\nsecond line\n");
    assert!(!rows_now[0].changed);
    assert_eq!(app.get_format(), "UTF-8 · CRLF");

    type_text(&app, &shared, "first line\nsecond line\nthird, née ünïcode\n");
    assert!(rows(&app)[0].changed, "an edit marks the tab");

    app.invoke_menu_chosen("file.save".into());
    assert!(!rows(&app)[0].changed, "saved, the mark goes");
    let saved = fs::read(&path).expect("read");
    assert_eq!(saved, "first line\r\nsecond line\r\nthird, née ünïcode\r\n".as_bytes(), "its own line endings");

    // Reopened, it's what was saved, and saving it untouched changes nothing.
    let mut doc = Doc::open(1, &path).expect("reopen");
    assert_eq!(doc.text, "first line\nsecond line\nthird, née ünïcode\n");
    doc.save_to(&path).expect("save");
    assert_eq!(fs::read(&path).expect("read"), saved, "byte for byte");
}

#[test]
fn undoing_back_to_the_saved_text_clears_the_mark() {
    let scratch = Scratch::new("mark");
    let path = scratch.file("a.txt", b"hello\n");
    let (app, shared) = window(&[path]);
    type_text(&app, &shared, "hello!\n");
    assert!(rows(&app)[0].changed);
    type_text(&app, &shared, "hello\n");
    assert!(!rows(&app)[0].changed);
}

#[test]
fn a_path_not_there_yet_is_made_by_save() {
    let scratch = Scratch::new("to-be");
    let path = scratch.0.join("new.txt");
    let (app, shared) = window(std::slice::from_ref(&path));
    assert_eq!(rows(&app)[0].name, "new.txt");
    type_text(&app, &shared, "made\n");
    app.invoke_menu_chosen("file.save".into());
    assert_eq!(fs::read(&path).expect("made"), b"made\n");
}

// Tabs.

#[test]
fn several_files_open_as_tabs_and_one_already_open_goes_to_its_tab() {
    let scratch = Scratch::new("tabs");
    let a = scratch.file("a.txt", b"a\n");
    let b = scratch.file("b.txt", b"b\n");
    let (app, shared) = window(&[a.clone(), b]);
    let names: Vec<_> = rows(&app).iter().map(|row| row.name.to_string()).collect();
    assert_eq!(names, ["a.txt", "b.txt"]);
    assert_eq!(app.get_current(), 1, "the last opened is shown");

    // a.txt again, by another name for the same file: its tab, not a third.
    open(&app, &shared, &scratch.0.join(".").join("a.txt"));
    assert_eq!(rows(&app).len(), 2);
    assert_eq!(app.get_current(), 0);

    // Ctrl+T, Ctrl+Tab round and back.
    app.invoke_menu_chosen("file.new".into());
    assert_eq!(rows(&app).len(), 3);
    assert_eq!((app.get_current(), rows(&app)[2].name.as_str()), (2, "Untitled"));
    app.invoke_menu_chosen("tab.next".into());
    assert_eq!(app.get_current(), 0, "round to the first");
    app.invoke_menu_chosen("tab.previous".into());
    assert_eq!(app.get_current(), 2);

    // A blank untitled tab shown is taken over by the next file opened.
    let c = scratch.file("c.txt", b"c\n");
    open(&app, &shared, &c);
    let names: Vec<_> = rows(&app).iter().map(|row| row.name.to_string()).collect();
    assert_eq!(names, ["a.txt", "b.txt", "c.txt"]);

    // An unchanged tab closes at once; the rest keep their rows (and pages).
    let ids: Vec<i32> = rows(&app).iter().map(|row| row.id).collect();
    app.invoke_tab_closed(1);
    let after: Vec<i32> = rows(&app).iter().map(|row| row.id).collect();
    assert_eq!(after, [ids[0], ids[2]]);
    assert!(!app.get_closing_open());
}

#[test]
fn the_keys_reach_the_window_from_the_text() {
    let (app, _shared) = window(&[]);
    let press = |key: slint::SharedString| {
        app.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Control.into() });
        app.window().dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
        app.window().dispatch_event(WindowEvent::KeyReleased { text: key });
        app.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Control.into() });
    };
    press("t".into());
    assert_eq!(rows(&app).len(), 2, "Ctrl+T, a new tab");
    assert_eq!(app.get_current(), 1);
    press(Key::Tab.into());
    assert_eq!(app.get_current(), 0, "Ctrl+Tab cycles");
    press("w".into());
    assert_eq!(rows(&app).len(), 1, "Ctrl+W closes the tab");
}

// The close sheet.

#[test]
fn closing_a_changed_tab_asks_first() {
    let scratch = Scratch::new("close-tab");
    let path = scratch.file("a.txt", b"a\n");
    let (app, shared) = window(std::slice::from_ref(&path));
    app.invoke_menu_chosen("file.new".into());
    type_text(&app, &shared, "unsaved");
    app.invoke_menu_chosen("tab.next".into());
    type_text(&app, &shared, "a changed\n");

    // Cancel keeps it.
    app.invoke_menu_chosen("file.close".into());
    assert!(app.get_closing_open(), "the sheet asks");
    app.set_closing_open(false);
    assert_eq!(rows(&app).len(), 2);

    // Save writes it, then it closes.
    app.invoke_menu_chosen("file.close".into());
    assert!(app.get_closing_open());
    app.set_closing_open(false);
    app.invoke_closing_save();
    assert_eq!(fs::read(&path).expect("read"), b"a changed\n");
    assert_eq!(rows(&app).len(), 1);
    assert_eq!(rows(&app)[0].name, "Untitled");

    // Don't save closes it unsaved; the last tab leaves an untitled one.
    app.invoke_tab_closed(0);
    assert!(app.get_closing_open());
    app.set_closing_open(false);
    app.invoke_closing_discard();
    let rows = rows(&app);
    assert_eq!(rows.len(), 1);
    assert!(!rows[0].changed, "a fresh untitled tab");
    assert!(app.window().is_visible(), "closing a tab keeps the window");
}

#[test]
fn closing_the_window_asks_about_each_changed_tab_in_turn() {
    let scratch = Scratch::new("close-window");
    let a = scratch.file("a.txt", b"a\n");
    let b = scratch.file("b.txt", b"b\n");
    let c = scratch.file("c.txt", b"c\n");
    let (app, shared) = window(&[a.clone(), b, c.clone()]);
    app.invoke_tab_chosen(0);
    type_text(&app, &shared, "a changed\n");
    app.invoke_tab_chosen(2);
    type_text(&app, &shared, "c changed\n");

    // As the shell's Power off asks: the window stays, a.txt is asked about.
    app.window().dispatch_event(WindowEvent::CloseRequested);
    assert!(app.window().is_visible());
    assert!(app.get_closing_open());
    assert_eq!(rows(&app)[usize::try_from(app.get_current()).expect("index")].name, "a.txt");

    // Cancel stops there.
    app.set_closing_open(false);
    assert!(app.window().is_visible());

    // Again: Save a.txt, then Don't save c.txt, and the window goes.
    app.window().dispatch_event(WindowEvent::CloseRequested);
    app.set_closing_open(false);
    app.invoke_closing_save();
    assert_eq!(fs::read(&a).expect("read"), b"a changed\n");
    assert!(app.get_closing_open(), "then c.txt is asked about");
    assert_eq!(rows(&app)[usize::try_from(app.get_current()).expect("index")].name, "c.txt");
    app.set_closing_open(false);
    app.invoke_closing_discard();
    assert!(!app.window().is_visible(), "nothing left to ask about: the window goes");
    assert_eq!(fs::read(&c).expect("read"), b"c\n", "Don't save left it as it was");
}

#[test]
fn a_window_with_nothing_changed_just_closes() {
    let (app, _shared) = window(&[]);
    app.window().dispatch_event(WindowEvent::CloseRequested);
    assert!(!app.window().is_visible());
    assert!(!app.get_closing_open());
}
