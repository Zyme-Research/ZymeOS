//! The opening page's rules, with no window: what Begin needs, how a
//! folder is checked and written, and where the card faces are kept.

use std::fs;

use zyme_io::Config;

use super::*;
use crate::studio::SLUG;

/// A folder of its own under the temp dir, gone at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let root = std::env::temp_dir().join(format!("zyme-deck-opening-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("scratch");
        Scratch(root)
    }

    /// Deck joined to a config of its own here, and its settings file.
    fn io(&self) -> (AppIo, PathBuf) {
        let config = Config::at(self.0.join("io.json"), self.0.join("Zyme"));
        let (io, error) = config.join(SLUG, true);
        assert!(error.is_none(), "{error:?}");
        let settings = settings::beside(config.file(), SLUG).expect("deck.json");
        (io, settings)
    }

    fn folder(&self, name: &str) -> PathBuf {
        let folder = self.0.join(name);
        fs::create_dir_all(&folder).expect("folder");
        folder
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_page_shows_the_folders_io_json_has() {
    let scratch = Scratch::new("shows");
    let (io, settings) = scratch.io();
    let page = Opening::new(Some(&io), Some(&settings));
    assert_eq!(page.input, scratch.0.join("Zyme").display().to_string(), "the default input");
    assert!(page.output.ends_with("Deck"), "the default output, ~/Deck: {}", page.output);
    assert!(page.faces.is_empty() && page.sets.is_empty() && page.set.is_none(), "the built-in faces");
    assert!(page.can_begin());
}

#[test]
fn begin_waits_on_both_folders_and_on_a_browser() {
    let mut page = Opening { input: "/a".into(), output: "  ".into(), ..Opening::default() };
    assert!(!page.can_begin(), "an output of spaces is none");
    page.edit(Field::Output, "/b".into());
    assert!(page.can_begin());
    assert!(page.browse(Field::Input));
    assert!(!page.can_begin(), "not while a folder browser is open");
    assert!(!page.browse(Field::Output), "one browser at a time");
    page.picked(None, None, None);
    assert_eq!(page.input, "/a", "a cancel leaves the field alone");
    assert!(page.can_begin());
    page.browse(Field::Output);
    page.picked(Some(PathBuf::from("/c")), None, None);
    assert_eq!(page.output, "/c", "the folder chosen goes into its field");
}

#[test]
fn a_folder_is_checked_as_zyme_draw_checks_it() {
    let scratch = Scratch::new("check");
    let folder = scratch.folder("pictures");
    fs::write(scratch.0.join("a-file"), b"").expect("file");
    let home = Some(scratch.0.as_path());
    assert_eq!(check("", Mode::Read, home), Err("Path is required.".into()));
    assert_eq!(check("~/missing", Mode::Read, home), Err("Folder does not exist.".into()));
    assert_eq!(check("~/a-file", Mode::Write, home), Err("Path exists but is not a folder.".into()));
    assert_eq!(
        check("https://example.org/pictures/", Mode::Read, home),
        Err("This folder must be a folder on this machine, not a URL.".into())
    );
    assert_eq!(check("~/pictures", Mode::Read, home), Ok(folder.clone()), "a leading ~ is Home");
    assert_eq!(check(" pictures ", Mode::Write, home), Ok(folder.clone()), "a relative path is from Home");
    assert_eq!(fs::read_dir(&folder).expect("folder").count(), 0, "the write check leaves nothing behind");
    assert_eq!(resolve("~", home), scratch.0);
}

#[test]
fn begin_writes_both_folders_only_when_both_pass() {
    let scratch = Scratch::new("begin");
    let (mut io, settings) = scratch.io();
    let input = scratch.folder("in");
    let mut page = Opening::new(Some(&io), Some(&settings));
    page.edit(Field::Input, input.display().to_string());
    page.edit(Field::Output, scratch.0.join("nowhere").display().to_string());
    assert!(!page.begin(&mut io, None));
    assert_eq!(page.input_error, None);
    assert_eq!(page.output_error.as_deref(), Some("Folder does not exist."));
    assert_ne!(io.folders().input.as_ref(), Some(&input), "nothing is written while one is wrong");

    let output = scratch.folder("out");
    page.edit(Field::Output, output.display().to_string());
    assert!(page.begin(&mut io, None));
    assert_eq!(page.output_error, None, "Begin clears what it said before");
    assert_eq!(io.folders().input.as_ref(), Some(&input));
    assert_eq!(io.folders().output.as_ref(), Some(&output));
    // And it's the file's: the next page, or another app, reads the same.
    let (again, _) = scratch.io();
    assert_eq!(again.folders().input.as_ref(), Some(&input));
    assert_eq!(Opening::new(Some(&again), Some(&settings)).output, output.display().to_string());
}

#[test]
fn the_card_faces_are_kept_in_decks_settings_file() {
    let scratch = Scratch::new("faces");
    let (io, settings) = scratch.io();
    let faces = scratch.folder("faces");
    let mut page = Opening::new(Some(&io), Some(&settings));
    page.edit(Field::Faces, scratch.0.join("no-such").display().to_string());
    page.commit_faces(Some(&settings), None);
    assert_eq!(page.faces_folder, None, "a folder that isn't there is not taken");

    page.edit(Field::Faces, faces.display().to_string());
    page.commit_faces(Some(&settings), None);
    assert!(page.faces_empty(), "a folder with no sets says so");
    assert_eq!(page.set_labels(), ["Built-in faces"]);

    fs::create_dir_all(faces.join("neon")).expect("set");
    fs::create_dir_all(faces.join("charcoal")).expect("set");
    for id in ["ghost", "ghost.2", "stain"] {
        fs::write(faces.join("charcoal").join(format!("{id}.png")), b"").expect("face");
    }
    fs::write(faces.join("charcoal").join("notes.txt"), b"").expect("not a face");
    // Browse commits the folder again, and lists what's there now.
    page.browse(Field::Faces);
    page.picked(Some(faces.clone()), Some(&settings), None);
    assert_eq!(page.set_labels(), ["Built-in faces", "charcoal (3)", "neon (0)"]);
    assert_eq!(page.set_folder(), None, "the built-in faces until a set is chosen");

    page.choose_set(1, Some(&settings));
    assert_eq!(page.set_folder(), Some(faces.join("charcoal")));
    let back = Opening::new(Some(&io), Some(&settings));
    assert_eq!(back.set.as_deref(), Some("charcoal"), "the set is remembered");
    assert_eq!(back.set_index(), 1);
    assert_eq!(back.faces, faces.display().to_string());

    // A set that's gone since is the built-in faces again.
    fs::remove_dir_all(faces.join("charcoal")).expect("gone");
    assert_eq!(Opening::new(Some(&io), Some(&settings)).set, None);
}

#[test]
fn the_placeholders_fill_in_home() {
    assert_eq!(placeholder(Field::Input, Some(Path::new("/home/you"))), "e.g. /home/you/Pictures/deck-input");
    assert_eq!(placeholder(Field::Output, None), "absolute path to your output folder");
}
