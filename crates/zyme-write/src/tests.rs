//! Write driven headless: files opened, edited, saved and reopened; the
//! changed mark; tabs; the close sheet; find and replace, undo, the gutter's
//! lines and the View switches remembered, through the window's callbacks.

use std::fs;

use slint::platform::{Key, WindowEvent};

use super::*;
use crate::doc::{Format, MAX_BYTES, Refusal, decode, encode};
use crate::history::History;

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

/// The window, made with no event loop and no display, on `paths`, its
/// View switches lasting the test only.
fn window(paths: &[PathBuf]) -> (App, Shared) {
    window_with(paths, View::open(None))
}

fn window_with(paths: &[PathBuf], view: View) -> (App, Shared) {
    // Once per test's thread: a second window in a test (a next run) needs
    // none.
    thread_local!(static READY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if !READY.replace(true) {
        i_slint_backend_testing::init_no_event_loop();
    }
    let app = App::new().expect("window");
    let shared = start(&app, paths, view);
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

/// The text of the tab shown, as Rust has it.
fn text(shared: &Shared) -> String {
    shared.borrow().tabs.doc().text.to_string()
}

/// Asks of the tab shown what its page asks (`act`), with the selection
/// from `anchor` to `caret`.
fn act(app: &App, shared: &Shared, what: &str, (anchor, caret): (i32, i32)) -> Change {
    let id = shared.borrow().tabs.doc().id;
    app.invoke_act(id, what.into(), anchor, caret)
}

/// Ctrl (and Shift, with `shift`) with `key`, as the keyboard sends it.
fn press(app: &App, key: &str, shift: bool) {
    let window = app.window();
    window.dispatch_event(WindowEvent::KeyPressed { text: Key::Control.into() });
    if shift {
        window.dispatch_event(WindowEvent::KeyPressed { text: Key::Shift.into() });
    }
    window.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
    window.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
    if shift {
        window.dispatch_event(WindowEvent::KeyReleased { text: Key::Shift.into() });
    }
    window.dispatch_event(WindowEvent::KeyReleased { text: Key::Control.into() });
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
    press(&app, "t", false);
    assert_eq!(rows(&app).len(), 2, "Ctrl+T, a new tab");
    assert_eq!(app.get_current(), 1);
    press(&app, &SharedString::from(Key::Tab), false);
    assert_eq!(app.get_current(), 0, "Ctrl+Tab cycles");
    press(&app, "w", false);
    assert_eq!(rows(&app).len(), 1, "Ctrl+W closes the tab");

    // Ctrl+F opens the find bar; Ctrl+H adds REPLACE.
    press(&app, "f", false);
    assert!(app.get_find_open() && !app.get_replace_open(), "Ctrl+F, the find bar");
    press(&app, "h", false);
    assert!(app.get_find_open() && app.get_replace_open(), "Ctrl+H, with REPLACE");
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

// Find and replace.

#[test]
fn matching_is_plain_text_and_case_blind_unless_asked() {
    let text = "Cat cat CAT scatter. Éclair éclair";
    let starts = |needle: &str, case: bool| -> Vec<usize> {
        find::matches(text, needle, case).into_iter().map(|hit| hit.start).collect()
    };
    assert_eq!(starts("cat", false), [0, 4, 8, 13], "any case, inside words too");
    assert_eq!(starts("cat", true), [4, 13], "the case switch on: exactly");
    assert_eq!(starts("éclair", false), [21, 29], "beyond ASCII");
    assert!(starts("a.", false).is_empty(), "plain text: a dot is a dot");
    assert_eq!(starts("r.", false), [18]);
    assert!(starts("", false).is_empty(), "nothing to find finds nothing");
    assert_eq!(find::matches("aaaa", "aa", false), [0..2, 2..4], "never overlapping");

    // Next from a place, round to the first; previous before one, round to
    // the last.
    let found = find::matches(text, "cat", false);
    assert_eq!(find::next(&found, 0), Some(0), "one starting there counts");
    assert_eq!(find::next(&found, 1), Some(1));
    assert_eq!(find::next(&found, 14), Some(0), "round to the first");
    assert_eq!(find::previous(&found, 8), Some(1));
    assert_eq!(find::previous(&found, 0), Some(3), "round to the last");
    assert_eq!(find::next(&[], 0), None);
}

#[test]
fn find_and_replace_work_across_a_file() {
    let scratch = Scratch::new("find");
    let path = scratch.file("a.txt", b"one fish\ntwo FISH\nred fish\n");
    let (app, shared) = window(&[path]);
    app.set_find_text("fish".into());

    // Next from the caret, then on, then round.
    let change = act(&app, &shared, "find-next", (0, 0));
    assert!(change.select && change.stay && !change.replaced);
    assert_eq!((change.start, change.end), (4, 8));
    assert_eq!(app.get_find_says(), "1 of 3");
    let change = act(&app, &shared, "find-next", (4, 8));
    assert_eq!((change.start, change.end), (13, 17), "case-blind: FISH");
    let change = act(&app, &shared, "find-previous", (4, 8));
    assert_eq!((change.start, change.end), (22, 26), "round to the last");
    assert_eq!(app.get_find_says(), "3 of 3");

    // The case switch: only the lower-case two.
    app.set_find_case(true);
    let change = act(&app, &shared, "find-next", (4, 8));
    assert_eq!((change.start, change.end), (22, 26));
    assert_eq!(app.get_find_says(), "2 of 2");
    app.set_find_case(false);

    // Replace: a selection that isn't a match is only moved on to one; a
    // match is replaced, and the next one selected.
    app.set_replace_text("cod".into());
    let change = act(&app, &shared, "replace", (0, 0));
    assert!(!change.replaced);
    assert_eq!((change.start, change.end), (4, 8));
    let change = act(&app, &shared, "replace", (4, 8));
    assert!(change.replaced);
    assert_eq!(change.text, "one cod\ntwo FISH\nred fish\n");
    assert_eq!((change.start, change.end), (12, 16), "the next, in the new text");
    assert_eq!(text(&shared), change.text.as_str());
    assert!(rows(&app)[0].changed, "a replace marks the tab");

    // Nothing to find says so.
    app.set_find_text("whale".into());
    let change = act(&app, &shared, "find-next", (0, 0));
    assert!(!change.select);
    assert_eq!(app.get_find_says(), "No matches");
    let change = act(&app, &shared, "replace-all", (0, 0));
    assert!(!change.replaced);
}

#[test]
fn replace_all_is_one_undo_step() {
    let (app, shared) = window(&[]);
    // Typed: "a cat", then (after a new line) "the cat sat".
    for typed in ["a", "a ", "a c", "a ca", "a cat", "a cat\n", "a cat\nthe cat sat"] {
        type_text(&app, &shared, typed);
    }
    app.set_find_text("CAT".into());
    app.set_replace_text("dog".into());
    let change = act(&app, &shared, "replace-all", (0, 0));
    assert!(change.replaced);
    assert_eq!(change.text, "a dog\nthe dog sat");
    assert_eq!(app.get_find_says(), "Replaced 2");

    // One undo takes every replacement back, and nothing typed before it.
    let change = act(&app, &shared, "undo", (0, 0));
    assert!(change.replaced);
    assert_eq!(change.text, "a cat\nthe cat sat");
    assert_eq!(text(&shared), "a cat\nthe cat sat");
    // Redo puts them all back at once.
    assert_eq!(act(&app, &shared, "redo", (0, 0)).text, "a dog\nthe dog sat");
    act(&app, &shared, "undo", (0, 0));

    // Before it, the typing, a line at a time as the widget's own undo ran.
    assert_eq!(act(&app, &shared, "undo", (0, 0)).text, "a cat\n");
    assert_eq!(act(&app, &shared, "undo", (0, 0)).text, "a cat");
    let change = act(&app, &shared, "undo", (0, 0));
    assert_eq!(change.text, "");
    assert!(!rows(&app)[0].changed, "undone to the saved text, the mark goes");
    assert!(!act(&app, &shared, "undo", (0, 0)).replaced, "nothing more to undo");
}

#[test]
fn undo_runs_typing_together_as_the_widget_did() {
    let mut history = History::default();
    let mut text = String::new();
    let mut typed = |history: &mut History, new: &str| {
        history.record(&text, new, true);
        text = new.to_owned();
    };
    for new in ["h", "he", "hel", "hell", "hello"] {
        typed(&mut history, new);
    }
    // Backspace twice runs together too, apart from the typing.
    typed(&mut history, "hell");
    typed(&mut history, "hel");
    // Typing over a selection ("el" to "ipp") is one step.
    typed(&mut history, "hipp");
    let (back, caret) = history.undo("hipp").expect("undo");
    assert_eq!((back.as_str(), caret), ("hel", 3));
    let (back, _) = history.undo(&back).expect("undo");
    assert_eq!(back, "hello");
    let (back, _) = history.undo(&back).expect("undo");
    assert_eq!(back, "");
    assert!(history.undo(&back).is_none());
    let (again, caret) = history.redo("").expect("redo");
    assert_eq!((again.as_str(), caret), ("hello", 5));
    // Typing after an undo starts a new step, and nothing is left to redo.
    history.record("hello", "hello!", true);
    assert!(history.redo("hello!").is_none());
    let (back, _) = history.undo("hello!").expect("undo");
    assert_eq!(back, "hello");

    // Multi-byte text splits on characters, not bytes.
    let mut history = History::default();
    history.record("née", "naïve", true);
    assert_eq!(history.undo("naïve").expect("undo").0, "née");
}

// The gutter and the View switches.

#[test]
fn the_gutter_has_a_row_per_line_following_edits() {
    let scratch = Scratch::new("gutter");
    let path = scratch.file("a.txt", b"one\ntwo\nthree\n");
    let (app, shared) = window(&[path]);
    let lines = || -> Vec<String> { rows(&app)[0].lines.iter().map(|line| line.to_string()).collect() };
    assert_eq!(lines(), ["one", "two", "three", ""], "the empty last line is numbered too");
    type_text(&app, &shared, "one\n2\n2b\nthree\n");
    assert_eq!(lines(), ["one", "2", "2b", "three", ""]);
    type_text(&app, &shared, "three\n");
    assert_eq!(lines(), ["three", ""]);
    // A large paste is taken whole.
    let long: String = (0..1000).map(|n| format!("{n}\n")).collect();
    type_text(&app, &shared, &long);
    assert_eq!(lines().len(), 1001);
    assert_eq!(lines()[999], "999");
    // Undone, the gutter follows the text the page is handed.
    act(&app, &shared, "undo", (0, 0));
    assert_eq!(lines(), ["three", ""]);
}

#[test]
fn the_view_switches_are_remembered_between_runs() {
    let scratch = Scratch::new("view");
    let file = scratch.0.join("config/zyme/write.json");

    // Both on at first.
    let (app, _shared) = window_with(&[], View::open(Some(file.clone())));
    assert!(app.get_numbers() && app.get_wrap());

    // Word wrap off from the View menu: shown, and written down.
    app.invoke_menu_chosen("view.wrap".into());
    assert!(app.get_numbers() && !app.get_wrap());
    let stored = zyme_io::settings::read(&file).expect("written");
    assert_eq!((stored["view"]["numbers"].as_bool(), stored["view"]["wrap"].as_bool()), (Some(true), Some(false)));

    // The next run starts so; then the line numbers off too.
    let (app, _shared) = window_with(&[], View::open(Some(file.clone())));
    assert!(app.get_numbers() && !app.get_wrap());
    app.invoke_menu_chosen("view.numbers".into());
    let (app, _shared) = window_with(&[], View::open(Some(file.clone())));
    assert!(!app.get_numbers() && !app.get_wrap());

    // Write's key only: whatever else the file holds stays, and a file
    // that can't be read gives both on.
    zyme_io::settings::store(&file, "other", Some(1.into())).expect("store");
    app.invoke_menu_chosen("view.wrap".into());
    assert_eq!(zyme_io::settings::read(&file).expect("read")["other"], 1);
    fs::write(&file, b"not json").expect("write");
    let view = View::open(Some(file));
    assert!(view.numbers && view.wrap);
}

/// Keys typed, as the keyboard sends them, to whatever has the caret.
fn type_keys(app: &App, keys: &[&str]) {
    for key in keys {
        app.window().dispatch_event(WindowEvent::KeyPressed { text: (*key).into() });
        app.window().dispatch_event(WindowEvent::KeyReleased { text: (*key).into() });
    }
}

#[test]
fn the_find_bar_works_from_the_keys() {
    let scratch = Scratch::new("find-keys");
    let path = scratch.file("a.txt", b"one fish two fish\n");
    let (app, shared) = window(&[path]);

    // Ctrl+F, then typed: found as it's typed.
    press(&app, "f", false);
    type_keys(&app, &["f", "i", "s", "h"]);
    assert_eq!(app.get_find_text(), "fish", "the keys went to FIND");
    assert_eq!(app.get_find_says(), "1 of 2");
    // Enter, the next; Shift+Enter, back.
    type_keys(&app, &[&SharedString::from(Key::Return)]);
    assert_eq!(app.get_find_says(), "2 of 2");
    app.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Shift.into() });
    type_keys(&app, &[&SharedString::from(Key::Return)]);
    app.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Shift.into() });
    assert_eq!(app.get_find_says(), "1 of 2");
    type_keys(&app, &[&SharedString::from(Key::Return)]);

    // Esc closes it, the keys back with the text, the match still selected:
    // typing replaces it.
    type_keys(&app, &[&SharedString::from(Key::Escape)]);
    assert!(!app.get_find_open());
    type_keys(&app, &["X"]);
    assert_eq!(text(&shared), "one fish two X\n");

    // Ctrl+Z is Write's undo: the page takes the text back, the caret after
    // what came back.
    press(&app, "z", false);
    assert_eq!(text(&shared), "one fish two fish\n");
    type_keys(&app, &["!"]);
    assert_eq!(text(&shared), "one fish two fish!\n", "the page has the text undone");
    press(&app, "z", false);
    press(&app, "Z", true);
    assert_eq!(text(&shared), "one fish two fish!\n", "Ctrl+Shift+Z redoes");

    // Ctrl+H and Replace all, from the bar; the keys go back to the text,
    // so Ctrl+Z takes it back.
    press(&app, "h", false);
    app.set_replace_text("cod".into());
    app.set_command("replace-all".into());
    app.set_command_serial(app.get_command_serial() + 1);
    slint::platform::update_timers_and_animations();
    assert_eq!(text(&shared), "one cod two cod!\n");
    press(&app, "z", false);
    assert_eq!(text(&shared), "one fish two fish!\n", "one undo for the lot");
}

/// The window stops at its minimum size and nothing is cut off there
/// (`core/app-feel.md` §3.15): one tab, more tabs than the bar holds, the
/// find bar, REPLACE under it, and each sheet.
#[test]
fn nothing_is_cut_off_at_the_minimum_size() {
    let scratch = Scratch::new("minimum");
    let long = scratch.file("a file with a very long name that runs on and on past the bar.txt", b"one\ntwo\n");
    let (app, shared) = window(std::slice::from_ref(&long));
    zyme_app::testing::assert_fits_at_minimum(&app);
    for _ in 0..14 {
        app.invoke_menu_chosen("file.new".into());
        type_text(&app, &shared, "a line much longer than the window is wide at its minimum, so it wraps or scrolls\n");
    }
    assert_eq!(rows(&app).len(), 15);
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.invoke_menu_chosen("view.wrap".into());
    app.invoke_menu_chosen("view.numbers".into());
    zyme_app::testing::assert_fits_at_minimum(&app);
    press(&app, "f", false);
    assert!(app.get_find_open());
    app.set_find_says("12 of 3456".into());
    zyme_app::testing::assert_fits_at_minimum(&app);
    press(&app, "h", false);
    assert!(app.get_replace_open());
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.invoke_menu_chosen("file.close".into());
    assert!(app.get_closing_open(), "the sheet asks");
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.set_closing_open(false);
    app.set_keys_open(true);
    zyme_app::testing::assert_fits_at_minimum(&app);
}
