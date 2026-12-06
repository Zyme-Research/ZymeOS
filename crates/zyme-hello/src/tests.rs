//! The window driven headless on Slint's testing backend: the page filled
//! from stand-in hardware and apps (never this machine's), and the theme it
//! follows.

use std::cell::Cell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use slint::ComponentHandle;
use zyme_io::installed::{Lean, Needs};

use super::Hello;
use super::machine::{Adapter, Hardware};
use super::verdict::{self, GIB};

fn window() -> Hello {
    i_slint_backend_testing::init_no_event_loop();
    let hello = Hello::new().expect("window");
    hello.window().set_size(slint::LogicalSize::new(760.0, 560.0));
    hello
}

/// The text `label` on the page, where it shows.
fn element(hello: &Hello, label: &str) -> Option<ElementHandle> {
    ElementHandle::find_by_accessible_label(hello, label).next()
}

/// How far down the page `label` is.
fn top(hello: &Hello, label: &str) -> f32 {
    element(hello, label).unwrap_or_else(|| panic!("{label} shows")).absolute_position().y
}

/// A stand-in laptop: 8 GB, and the graphics given.
fn laptop(adapters: Vec<Adapter>) -> Hardware {
    Hardware {
        cpu: Some("Stand-in CPU".into()),
        cores: Some(4),
        threads: Some(8),
        ram: Some(76 * GIB / 10),
        disk_free: Some(100 * GIB),
        adapters,
    }
}

fn adapter(name: &str, software: bool) -> Adapter {
    let kind = if software { "Cpu" } else { "IntegratedGpu" };
    Adapter { backend: "Vulkan".into(), name: name.into(), kind: kind.into(), driver: String::new(), software }
}

/// The page for `hardware` with three apps installed: Files (declares
/// nothing), Gallery (wants a real GPU) and Z (wants 8 GB, needs 2).
fn show(hello: &Hello, hardware: &Hardware) {
    let gallery = Needs { gpu: Lean::Wants, ..Needs::default() };
    let z = Needs { wants_ram: Some(8.0), needs_ram: Some(2.0), ..Needs::default() };
    let apps = [("Files", &Needs::default()), ("Gallery", &gallery), ("Z", &z)];
    super::fill(hello, hardware, &verdict::rows(apps, &hardware.machine()));
}

#[test]
fn the_page_shows_the_machine_and_warns_for_gallery_in_software() {
    let hello = window();
    show(&hello, &laptop(vec![adapter("llvmpipe (LLVM 19)", true)]));

    for fact in [
        "Stand-in CPU · 4 cores, 8 threads",
        "7.6 GB",
        "100 GB free",
        "llvmpipe (LLVM 19) · Vulkan · software rendering",
    ] {
        assert!(element(&hello, fact).is_some(), "{fact} shows");
    }

    // Every app is listed, Gallery first with its warning and why.
    assert!(hello.get_warned());
    assert!(element(&hello, "1 app may run badly on this machine.").is_some());
    assert!(element(&hello, "may be slow").is_some());
    assert!(element(&hello, "no graphics card: drawn in software").is_some());
    assert!(top(&hello, "Gallery") < top(&hello, "Files"), "the app that warns comes first");
    assert!(top(&hello, "Files") < top(&hello, "Z"), "the rest by name");
    assert!(top(&hello, "may be slow") < top(&hello, "runs well"));
}

#[test]
fn a_machine_with_no_warnings_says_so_in_one_line() {
    let hello = window();
    show(&hello, &laptop(vec![adapter("Iris Plus", false)]));
    assert!(!hello.get_warned());
    assert!(element(&hello, "Every app runs well on this machine.").is_some());
    assert!(element(&hello, "Iris Plus · Vulkan · graphics card").is_some());
    assert!(element(&hello, "may be slow").is_none() && element(&hello, "won't run").is_none());
    assert!(top(&hello, "Files") < top(&hello, "Gallery"), "by name");

    // The same machine with 1 GB: Z won't run, and says how much it needs.
    let small = Hardware { ram: Some(GIB), ..laptop(vec![adapter("Iris Plus", false)]) };
    show(&hello, &small);
    assert!(hello.get_warned());
    assert!(element(&hello, "won't run").is_some());
    assert!(element(&hello, "1 GB of memory: it needs 2 GB").is_some());
    assert!(top(&hello, "Z") < top(&hello, "Files"));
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
    store(r##"{"theme": {"ground": "#8a3b2e", "own_colour": "#8a3b2e"}}"##);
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

/// The window stops at its minimum size and nothing is cut off there
/// (`core/app-feel.md` §3.15): an empty page, the stand-in laptop, and a
/// machine with long names and more apps than the window holds, every one
/// warning.
#[test]
fn nothing_is_cut_off_at_the_minimum_size() {
    let hello = window();
    zyme_app::testing::assert_fits_at_minimum(&hello);
    show(&hello, &laptop(vec![adapter("llvmpipe", true)]));
    zyme_app::testing::assert_fits_at_minimum(&hello);

    let long = "A graphics card with a very long name that runs on and on past the window";
    let hardware = Hardware {
        cpu: Some("A stand-in CPU with a very long model name that runs on and on past the window".into()),
        ram: Some(GIB),
        ..laptop(vec![adapter(long, true), adapter(long, false)])
    };
    let needs = Needs { gpu: Lean::Needs, wants_ram: Some(64.0), needs_ram: Some(32.0), network: false };
    let names: Vec<String> = (0..40).map(|index| format!("An app with a long name {index}")).collect();
    let apps = names.iter().map(|name| (name.as_str(), &needs));
    super::fill(&hello, &hardware, &verdict::rows(apps, &hardware.machine()));
    assert!(hello.get_warned());
    zyme_app::testing::assert_fits_at_minimum(&hello);
}

/// The welcome ([341]) in the window: each step in turn, every one fitting
/// at the minimum size, the theme chosen written as Settings reads it, and
/// past the last step the "this machine" page, with the welcome kept as
/// seen.
#[test]
fn the_welcome_walks_its_steps_then_shows_the_machine() {
    use std::cell::RefCell;

    use slint::Model;

    use super::welcome::{self, STEPS, Welcome};

    let hello = window();
    show(&hello, &laptop(vec![adapter("Iris Plus", false)]));
    let dir = std::env::temp_dir().join(format!("zyme-hello-welcome-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    let store = zyme_settings::Store::at(dir.join("settings.json"));
    let state = Rc::new(RefCell::new(Welcome::new(Some(store.clone()))));
    super::wire_welcome(&hello, &state);
    // 1.0 ships Floating only ([466]): no Floating or tiled step.
    let shown = state.borrow().steps().len();
    assert_eq!(shown, STEPS.len() - 1);

    assert!(element(&hello, "THIS MACHINE").is_some(), "the page until the welcome opens");
    hello.invoke_welcome_open();
    assert!(hello.get_welcoming());
    assert!(element(&hello, "THIS MACHINE").is_none());
    assert!(element(&hello, "Pick a colour").is_some());
    assert_eq!(hello.get_welcome_place(), format!("1 of {shown}"));
    assert!(hello.get_welcome_first());

    hello.invoke_welcome_choose(1);
    let blue = zyme_settings::theme::Theme::read(&store.read().expect("read")).ground();
    assert_eq!(blue, zyme_settings::theme::RESEARCH_BLUE.ground);
    assert!(hello.get_welcome_choices().row_data(1).is_some_and(|choice| choice.active));

    let mut titles = vec![hello.get_welcome_title().to_string()];
    zyme_app::testing::assert_fits_at_minimum(&hello);
    while !hello.get_welcome_last() {
        assert!(element(&hello, "open Docs").is_none(), "Docs on the last step only");
        hello.invoke_welcome_next();
        titles.push(hello.get_welcome_title().to_string());
        assert!(element(&hello, hello.get_welcome_title().as_str()).is_some());
        zyme_app::testing::assert_fits_at_minimum(&hello);
    }
    assert_eq!(titles.len(), shown);
    assert!(titles.iter().all(|title| !title.to_lowercase().contains("tour")), "no tour step: {titles:?}");
    assert!(!titles.iter().any(|title| title == "Floating or tiled"), "no mode step: {titles:?}");
    let pull = titles.iter().position(|title| title == "Pull your first pictures").expect("a pull step");
    assert_eq!(pull, titles.len() - 1, "the welcome ends on the pull");
    if cfg!(target_os = "linux") {
        assert_eq!(titles[pull - 1], "Get online", "the pull right after the network");
    }

    // The last step points to Docs: its line, and the button opening
    // Docs' own page (started through the tests' stand-in).
    // At the full size again, so the whole step shows.
    hello.window().set_size(slint::LogicalSize::new(760.0, 560.0));
    assert!(!hello.get_welcome_docs().is_empty());
    assert!(element(&hello, hello.get_welcome_docs().as_str()).is_some());
    // And, on Linux, one line pointing to Settings ▸ Updates ([464]).
    if cfg!(target_os = "linux") {
        assert!(hello.get_welcome_updates().contains("Settings ▸ Updates"));
        assert!(element(&hello, hello.get_welcome_updates().as_str()).is_some());
    } else {
        assert!(hello.get_welcome_updates().is_empty());
    }
    let docs = element(&hello, "open Docs").expect("the Docs button shows");
    assert!(docs_asked().is_empty());
    docs.invoke_accessible_default_action();
    assert_eq!(docs_asked(), [welcome::DOCS]);
    assert!(hello.get_welcome_status().is_empty(), "nothing went wrong");
    assert!(hello.get_welcoming(), "opening Docs leaves the welcome where it is");
    assert!(!welcome::welcomed(&store), "not before it's over");

    hello.invoke_welcome_next();
    assert!(!hello.get_welcoming());
    assert!(element(&hello, "THIS MACHINE").is_some());
    assert!(welcome::welcomed(&store));
    let _ = std::fs::remove_dir_all(&dir);
}

thread_local! {
    /// The Docs entries this test's window asked for, in order: no program
    /// is ever started (`start_docs`).
    static DOCS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The tests' stand-in for starting Docs: the entry noted.
pub fn docs_started(entry: &str) -> std::io::Result<()> {
    DOCS.with(|docs| docs.borrow_mut().push(entry.to_owned()));
    Ok(())
}

/// The Docs entries asked for since the last look.
fn docs_asked() -> Vec<String> {
    DOCS.with(|docs| std::mem::take(&mut *docs.borrow_mut()))
}

/// Renders each step of the welcome on Qt, offscreen, in each look, to
/// look at by hand ([465]: no tour step, the last page's Docs line and
/// button), as `look-354-welcome-<step>-<look>.png`:
/// `ZYME_LOOK_SHOT=<folder> QT_QPA_PLATFORM=offscreen cargo test -p zyme-hello -- --ignored the_welcome_rendered_step_by_step`.
/// Nothing is written to settings: the welcome has no store.
#[test]
#[ignore = "renders on Qt, by hand"]
fn the_welcome_rendered_step_by_step() {
    use std::cell::RefCell;

    use super::welcome::Welcome;

    if std::env::var("ZYME_LOOK_SHOT").is_err() {
        return;
    }
    zyme_app::init("zyme-hello").expect("Qt");
    let hello = Hello::new().expect("window");
    hello.window().set_size(slint::LogicalSize::new(760.0, 560.0));
    let state = Rc::new(RefCell::new(Welcome::new(None)));
    super::wire_welcome(&hello, &state);
    hello.invoke_welcome_open();
    let shown = state.borrow().steps().len();
    for step in 1..=shown {
        zyme_app::testing::render_each_look(&hello, &format!("welcome-{step}"));
        hello.invoke_welcome_next();
    }
}

/// Renders the window on Qt in each look ([354]), to compare Original with
/// master's and look at Tight bevel (`zyme_app::testing::render_each_look`):
/// `ZYME_LOOK_SHOT=/tmp/shots QT_QPA_PLATFORM=offscreen cargo test -p zyme-hello -- --ignored the_window_rendered_in_each_look`.
#[test]
#[ignore = "renders on Qt, by hand"]
fn the_window_rendered_in_each_look() {
    if std::env::var("ZYME_LOOK_SHOT").is_err() {
        return;
    }
    zyme_app::init("zyme-hello").expect("Qt");
    let hello = Hello::new().expect("window");
    hello.window().set_size(slint::LogicalSize::new(760.0, 560.0));
    zyme_app::testing::render_each_look(&hello, "hello");
}
