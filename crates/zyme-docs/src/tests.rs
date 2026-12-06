//! Docs: the pages cut into blocks, the entries found on disk, and the
//! window driven headless through Slint's testing backend.

use std::path::{Path, PathBuf};

use slint::{ComponentHandle, Model};

use super::*;

/// A folder of entries laid out as `/usr/share/zyme/docs` is, made fresh.
fn root(name: &str, pages: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("zyme-docs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (id, text) in pages {
        let path = dir.join(format!("{id}.md"));
        std::fs::create_dir_all(path.parent().expect("a group folder")).expect("make the group");
        std::fs::write(path, text).expect("write the page");
    }
    dir
}

#[test]
fn a_page_is_cut_into_blocks() {
    let text = "# Z\n\nA *collage* app, with `Ctrl + S`.\n\n## Keys\n\n- `B` brush\n- **E** eraser\n\n```\nzyme-z picture.zyme\n```\n\n![The canvas](canvas.png)\n\nSee [Files](files).\n";
    assert_eq!(
        page::blocks(text),
        [
            PageBlock::Heading { level: 1, text: "Z".into() },
            PageBlock::Text("A *collage* app, with `Ctrl + S`.".into()),
            PageBlock::Heading { level: 2, text: "Keys".into() },
            PageBlock::Text("- `B` brush\n- **E** eraser".into()),
            PageBlock::Code("zyme-z picture.zyme".into()),
            PageBlock::Picture { path: "canvas.png".into(), alt: "The canvas".into() },
            PageBlock::Text("See [Files](files).".into()),
        ]
    );
    // A picture beside words stays in its paragraph.
    assert_eq!(page::blocks("Look: ![x](x.png)"), [PageBlock::Text("Look: ![x](x.png)".into())]);
    assert_eq!(
        page::blocks("### Deep ###\n#### Deeper"),
        [PageBlock::Heading { level: 3, text: "Deep".into() }, PageBlock::Heading { level: 3, text: "Deeper".into() },]
    );
}

#[test]
fn the_first_heading_is_the_title() {
    assert_eq!(page::title("Intro words.\n\n## The `zyme` tools\n\n# Later\n").as_deref(), Some("The zyme tools"));
    assert_eq!(page::title("No heading at all."), None);
}

#[test]
fn entries_are_found_on_disk_grouped_by_app() {
    let first =
        root("first", &[("z/index", "# Z\n"), ("z/brush", "# Brushes\n"), ("shell/top-bar", "# The top bar\n")]);
    let second =
        root("second", &[("z/index", "# Shadowed\n"), ("files/index", "# Files\n"), ("files/zyme", "# .zyme\n")]);
    std::fs::write(first.join("z/notes.txt"), "not an entry").expect("write");
    let entries = library::read(&[first.clone(), second.clone()]);
    let ids: Vec<&str> = entries.iter().map(|entry| entry.id.as_str()).collect();
    assert_eq!(ids, ["files/index", "files/zyme", "shell/top-bar", "z/brush", "z/index"]);
    // The first root holding an id wins, as zyme_app::docs::find_in says.
    assert_eq!(library::find(&entries, "z").map(|entry| entry.title.as_str()), Some("Z"));
    assert_eq!(zyme_app::docs::find_in(&[first.clone(), second.clone()], "z"), Some(first.join("z/index.md")));
    assert_eq!(zyme_app::docs::find_in(std::slice::from_ref(&first), "files"), None);

    let lines = library::lines(&entries, "");
    let shown: Vec<(&str, &str, bool)> =
        lines.iter().map(|line| (line.id.as_str(), line.title.as_str(), line.heading)).collect();
    assert_eq!(
        shown,
        [
            ("files/index", "Files", true),
            ("files/zyme", ".zyme", false),
            // A group with no page of its own: a heading opening nothing.
            ("", "shell", true),
            ("shell/top-bar", "The top bar", false),
            ("z/index", "Z", true),
            ("z/brush", "Brushes", false),
        ]
    );
    let found: Vec<String> = library::lines(&entries, "BRUSH").into_iter().map(|line| line.id).collect();
    assert_eq!(found, ["z/index", "z/brush"]);
    assert!(library::lines(&entries, "nothing like it").is_empty());
    let _ = std::fs::remove_dir_all(first);
    let _ = std::fs::remove_dir_all(second);
}

/// The window, made with no event loop and no display, over `entries`.
fn window(entries: Vec<Entry>) -> (App, Rc<RefCell<Docs>>) {
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    let docs = Docs::new(entries);
    wire(&app, &docs);
    (app, docs)
}

#[test]
fn it_opens_at_an_entry() {
    let dir = root("open", &[("z/index", "# Z\n\nA collage app.\n"), ("z/brush", "# Brushes\n\nSee [Z](z).\n")]);
    let (app, docs) = window(library::read(std::slice::from_ref(&dir)));
    docs.borrow().open(&app, "z");
    assert_eq!(app.get_current(), "z/index");
    assert_eq!(app.get_notice(), "");
    assert_eq!(app.get_page_title(), "Z");
    let kinds: Vec<String> = app.get_blocks().iter().map(|block| block.kind.into()).collect();
    assert_eq!(kinds, ["heading", "text"]);
    assert_eq!(app.get_lines().row_count(), 2);

    app.invoke_open("z/brush".into());
    assert_eq!(app.get_current(), "z/brush");
    // A link to another entry opens it; one to the web goes nowhere.
    app.invoke_link("https://example.com".into());
    assert_eq!(app.get_current(), "z/brush");
    app.invoke_link("z".into());
    assert_eq!(app.get_current(), "z/index");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_unknown_entry_opens_the_list_and_says_so() {
    let dir = root("unknown", &[("z/index", "# Z\n")]);
    let (app, docs) = window(library::read(std::slice::from_ref(&dir)));
    docs.borrow().open(&app, "z/no-such-tool");
    assert_eq!(app.get_current(), "");
    assert!(app.get_notice().contains("z/no-such-tool"));
    assert_eq!(app.get_blocks().row_count(), 0);
    assert_eq!(app.get_lines().row_count(), 1);
    docs.borrow().open(&app, "../../etc/passwd");
    assert!(!app.get_notice().is_empty());
    app.show().expect("show");
    app.hide().expect("hide");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_filter_narrows_the_list() {
    let dir = root("filter", &[("z/index", "# Z\n"), ("look/index", "# Look\n")]);
    let (app, _docs) = window(library::read(std::slice::from_ref(&dir)));
    app.invoke_filter_edited("loo".into());
    let ids: Vec<String> = app.get_lines().iter().map(|line| line.id.into()).collect();
    assert_eq!(ids, ["look/index"]);
    let _ = std::fs::remove_dir_all(dir);
}

/// The source tree's `.desktop` files with a glyph: the start menu's apps.
fn start_menu() -> Vec<String> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files: Vec<PathBuf> = Vec::new();
    for (dir, under) in [("crates", ""), ("build/meta", "usr/share/applications")] {
        for package in std::fs::read_dir(repo.join(dir)).expect("read the tree").filter_map(Result::ok) {
            let Ok(found) = std::fs::read_dir(package.path().join(under)) else { continue };
            files.extend(found.filter_map(Result::ok).map(|file| file.path()));
        }
    }
    let mut slugs: Vec<String> = files
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "desktop"))
        // An app with `NoDisplay=true` isn't in the start menu.
        .filter(|path| {
            std::fs::read_to_string(path)
                .is_ok_and(|text| text.contains("X-Zyme-Glyph=") && !text.contains("NoDisplay=true"))
        })
        .filter_map(|path| path.file_stem()?.to_str()?.strip_prefix("zyme-").map(str::to_owned))
        .collect();
    slugs.sort();
    slugs
}

#[test]
fn every_app_in_the_start_menu_has_a_page() {
    let apps = start_menu();
    assert!(apps.contains(&"docs".to_owned()) && apps.contains(&"z".to_owned()), "{apps:?}");
    for app in apps {
        assert!(zyme_app::docs::exists(&app), "{app} has no page");
    }
}

#[test]
fn every_shipped_page_reads_whole() {
    let entries = library::read(&zyme_app::docs::roots());
    assert!(library::find(&entries, "z").is_some());
    for entry in &entries {
        let text = std::fs::read_to_string(&entry.path).expect("read");
        assert!(page::title(&text).is_some(), "{} has no title", entry.id);
        for block in page::blocks(&text) {
            let PageBlock::Text(text) = block else { continue };
            assert!(StyledText::from_markdown(&text).is_ok(), "{}: StyledText can't take {text:?}", entry.id);
            // Every link names an entry that's there.
            for (event, _) in pulldown_cmark::Parser::new(&text).into_offset_iter() {
                if let pulldown_cmark::Event::Start(pulldown_cmark::Tag::Link { dest_url, .. }) = event {
                    assert!(zyme_app::docs::exists(&dest_url), "{} links to {dest_url}, which isn't there", entry.id);
                }
            }
        }
    }
}

/// The window stops at its minimum size and nothing is cut off there
/// (`core/app-feel.md` §3.15): with no entries, with an entry that isn't
/// there, and with every shipped page open under the whole list.
#[test]
fn nothing_is_cut_off_at_the_minimum_size() {
    let (app, docs) = window(Vec::new());
    zyme_app::testing::assert_fits_at_minimum(&app);
    docs.borrow().open(&app, "z/no-such-tool with a very long name that runs on past the page's width");
    zyme_app::testing::assert_fits_at_minimum(&app);
    drop(app);

    let entries = library::read(&zyme_app::docs::roots());
    let ids: Vec<String> = entries.iter().map(|entry| entry.id.clone()).collect();
    assert!(ids.len() > 20, "the shipped pages: {}", ids.len());
    let app = App::new().expect("window");
    let docs = Docs::new(entries);
    wire(&app, &docs);
    for id in ids {
        docs.borrow().open(&app, &id);
        assert_eq!(app.get_current(), id.as_str());
        zyme_app::testing::assert_fits_at_minimum(&app);
    }
}
