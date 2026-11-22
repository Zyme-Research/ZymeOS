//! Deck driven headless: the real window on Slint's testing backend, its
//! callbacks invoked as a person's clicks would, over a temp input folder
//! of generated pictures. The work the studio asks for runs at once here
//! (`perform`), so a whole session runs with no event loop.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use image::{GrayImage, Luma, Rgba};
use zyme_deck::deck::{Event, Line};
use zyme_deck::editor::Chosen;
use zyme_deck::studio::SIZE;

use super::*;

/// The window, made with no event loop and no display.
fn window() -> App {
    thread_local! {
        static INIT: std::sync::Once = const { std::sync::Once::new() };
    }
    // Once a thread: a test that sits at the table more than once makes
    // more than one window.
    INIT.with(|init| init.call_once(i_slint_backend_testing::init_no_event_loop));
    App::new().expect("window")
}

/// A folder of its own under the temp dir, gone at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let root = std::env::temp_dir().join(format!("zyme-deck-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("scratch");
        Scratch(root)
    }

    fn output(&self) -> PathBuf {
        self.0.join("out")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Thirty pictures, a colour each in stripes of light and dark, small, so
/// they read fast; Deck fits them to land as it would a photograph. The
/// stripes give a blur something to soften wherever it's painted.
fn pictures(folder: &Path) {
    std::fs::create_dir_all(folder).expect("input");
    let mut rng = fastrand::Rng::with_seed(7);
    for n in 0..30 {
        let light = Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]);
        let dark = Rgba([light[0] / 3, light[1] / 3, light[2] / 3, 255]);
        let picture = RgbaImage::from_fn(48, 60, |x, _| if x % 4 < 2 { dark } else { light });
        picture.save(folder.join(format!("picture-{n:02}.png"))).expect("picture");
    }
}

/// Stamp's cutter, standing in for the model: the middle of the picture.
fn stand_in(pixels: &RgbaImage) -> Result<GrayImage, String> {
    let (width, height) = pixels.dimensions();
    Ok(GrayImage::from_fn(width, height, |x, y| {
        let inside = (width / 4..width * 3 / 4).contains(&x) && (height / 4..height * 3 / 4).contains(&y);
        Luma([if inside { 255 } else { 0 }])
    }))
}

/// Deck at the table: the window wired to a session dealt from `seed`,
/// its folders in a scratch folder, the opening grid up.
fn table(seed: u64, name: &str) -> (App, Rc<RefCell<Studio>>, Scratch) {
    let scratch = Scratch::new(name);
    let input = scratch.0.join("in");
    pictures(&input);
    let config = Config::at(scratch.0.join("io.json"), scratch.0.join("Zyme"));
    let (mut io, error) = config.join(SLUG, true);
    assert!(error.is_none(), "{error:?}");
    io.set_input(input).expect("input set");
    io.set_output(scratch.output()).expect("output set");
    let app = window();
    let studio = Rc::new(RefCell::new(Studio::new(Some(io), seed, Kit { cutter: stand_in })));
    wire(&app, &studio);
    let work = studio.borrow_mut().start();
    perform(&app, &studio, work);
    show(&app, &studio.borrow());
    (app, studio, scratch)
}

/// The card in hand marks the piece as a person would: a drag across the
/// middle with its tool (a move, a mask stroke, a blur, grain), or its
/// first slider pushed and let go. True if it had a way to.
fn work(app: &App, studio: &Rc<RefCell<Studio>>) -> bool {
    if app.get_grid_open() {
        return false;
    }
    let tool = studio.borrow().tool();
    if tool.is_some() {
        let mut s = studio.borrow_mut();
        s.before_press();
        let (x, y) = (SIZE.0 as f32 / 2.0, SIZE.1 as f32 / 2.0);
        s.canvas.press(x, y);
        for step in 1..=12 {
            s.canvas.drag(x + 20.0 * step as f32, y + 10.0 * step as f32);
        }
        s.canvas.release();
        drop(s);
        show(app, &studio.borrow());
        return true;
    }
    let slider = app.get_controls().iter().position(|row| row.kind == 1);
    let Some(row) = slider else { return false };
    app.invoke_control_slid(row as i32, 40.0);
    app.invoke_control_released(row as i32);
    true
}

/// A whole session, from the opening pick through every card dealt to
/// the Coda's export, for as many seeds as it takes to work each of the
/// six image cards at least once. Every commit leaves no history behind,
/// and the export is the whole canvas.
#[test]
fn whole_sessions_run_from_the_opening_to_the_export() {
    let image_cards = ["ghost", "stain", "stamp", "blur", "dust", "hue"];
    let mut worked: HashSet<&'static str> = HashSet::new();
    let mut dealt_deckwise: HashSet<&'static str> = HashSet::new();
    for seed in 0..40 {
        let (app, studio, scratch) = table(seed, &format!("session-{seed}"));
        assert!(app.get_grid_open(), "the opening grid is up");
        assert_eq!(app.get_tiles().row_count(), 24, "the opening is 6 × 4");
        let mut finished = false;
        for _ in 0..200 {
            let card = studio.borrow().dealt();
            if work(&app, &studio) && card.is_some() {
                assert!(studio.borrow().canvas.piece.can_undo(), "undo works inside a card ({card:?})");
            }
            let committing = app.get_deck_enabled();
            if !step(&app) {
                finished = true;
                break;
            }
            if committing {
                let s = studio.borrow();
                assert!(!s.canvas.piece.can_undo() && !s.canvas.piece.can_redo(), "no history across a commit");
                assert_eq!(s.canvas.piece.doc.layers.len().min(1), 1);
                match card.map(|card| card.id) {
                    Some(id) if image_cards.contains(&id) => {
                        worked.insert(id);
                    }
                    Some(id) => {
                        dealt_deckwise.insert(id);
                    }
                    None => {}
                }
            }
        }
        assert!(finished, "seed {seed}: the session ends");
        assert_eq!(app.get_phase_title(), "FINISHED");
        let written: Vec<PathBuf> =
            std::fs::read_dir(scratch.output()).expect("output").map(|entry| entry.expect("entry").path()).collect();
        assert_eq!(written.len(), 1, "seed {seed}: one export");
        let export = image::open(&written[0]).expect("a PNG");
        assert_eq!((export.width(), export.height()), SIZE, "the export is the whole canvas");
        assert!(written[0].file_name().is_some_and(|name| name.to_string_lossy().starts_with("deck-")));
        if image_cards.iter().all(|id| worked.contains(id)) && dealt_deckwise.len() >= 2 {
            return;
        }
    }
    panic!("not every card was worked: {worked:?}, {dealt_deckwise:?}");
}

/// What the window shows at the opening: the grid's two takes and their
/// badges, the confirm waiting on both.
#[test]
fn the_opening_takes_two() {
    let (app, _studio, _scratch) = table(3, "opening");
    assert!(!app.get_grid_ready());
    app.invoke_tile_clicked(4);
    app.invoke_tile_clicked(9);
    let badges: Vec<String> =
        app.get_tiles().iter().map(|tile| tile.badge.to_string()).filter(|b| !b.is_empty()).collect();
    assert_eq!(badges, ["PLACE", "STASH"]);
    assert!(app.get_grid_ready());
    // The stashed one again: both placed, no stash.
    app.invoke_tile_clicked(9);
    assert_eq!(app.get_grid_foot(), "2 to place · no stash");
    // A third can't be taken.
    app.invoke_tile_clicked(11);
    assert_eq!(app.get_tiles().iter().filter(|tile| !tile.badge.is_empty()).count(), 2);
    app.invoke_grid_confirmed();
    assert!(!app.get_grid_open());
    assert_eq!(app.get_phase_title(), "PLACEMENT");
    assert!(app.get_deck_enabled(), "the deck commits the placement");
}

/// The window stops at its minimum size and nothing is cut off there
/// (`core/app-feel.md` §3.15), in each state that shows more: the opening
/// grid, the placement, a card with its controls and a brush in hand, and
/// the finished piece.
#[test]
fn nothing_is_cut_off_at_the_minimum_size() {
    let (app, studio, _scratch) = table(5, "minimum");
    // The opening grid.
    zyme_app::testing::assert_fits_at_minimum(&app);
    step(&app);
    assert_eq!(app.get_phase_title(), "PLACEMENT");
    // Erase in hand: the brush's sliders too.
    app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
    assert!(app.get_controls().iter().any(|row| row.kind == 1), "the brush's sliders show");
    zyme_app::testing::assert_fits_at_minimum(&app);
    // On to a card with its controls showing (a grid's taken first).
    let mut card_seen = false;
    let mut finished = false;
    for _ in 0..200 {
        if !card_seen && studio.borrow().dealt().is_some() && !app.get_grid_open() && app.get_controls().row_count() > 1
        {
            zyme_app::testing::assert_fits_at_minimum(&app);
            card_seen = true;
        }
        if app.get_grid_open() && studio.borrow().dealt().is_some() {
            zyme_app::testing::assert_fits_at_minimum(&app);
        }
        if !step(&app) {
            finished = true;
            break;
        }
    }
    assert!(card_seen && finished);
    // The Coda: finished, exported.
    assert_eq!(app.get_phase_title(), "FINISHED");
    zyme_app::testing::assert_fits_at_minimum(&app);
}

/// The dock flips each card dealt, and the deck never names what's next.
#[test]
fn each_deal_turns_a_card_over() {
    let (app, _studio, _scratch) = table(11, "deals");
    step(&app);
    let before = app.get_deals();
    assert!(app.get_deck_enabled());
    app.invoke_deck_pressed();
    assert!(app.get_deals() > before, "the deal counts up, so the face flips");
    assert!(app.get_face_shown());
    assert!(app.get_deck_count().ends_with("remain") || app.get_deck_count().contains("remain ·"));
}

/// Deck as it starts: the window on the opening page, its folders in a
/// scratch folder (the input holding pictures), no session yet.
fn page(name: &str) -> (App, Rc<RefCell<Studio>>, Scratch) {
    page_in(window(), name)
}

fn page_in(app: App, name: &str) -> (App, Rc<RefCell<Studio>>, Scratch) {
    let scratch = Scratch::new(name);
    let input = scratch.0.join("in");
    pictures(&input);
    std::fs::create_dir_all(scratch.output()).expect("output");
    let config = Config::at(scratch.0.join("io.json"), scratch.0.join("Zyme"));
    let (mut io, error) = config.join(SLUG, true);
    assert!(error.is_none(), "{error:?}");
    io.set_input(input).expect("input set");
    io.set_output(scratch.output()).expect("output set");
    let mut studio = Studio::new(Some(io), 9, Kit { cutter: stand_in });
    studio.open_setup();
    let studio = Rc::new(RefCell::new(studio));
    wire(&app, &studio);
    show(&app, &studio.borrow());
    (app, studio, scratch)
}

/// The paths the grid open now dealt.
fn dealt_from(studio: &Rc<RefCell<Studio>>) -> Vec<PathBuf> {
    let s = studio.borrow();
    s.grid.as_ref().map(|grid| grid.pictures.iter().map(|drawn| drawn.path.clone()).collect()).unwrap_or_default()
}

/// Deck opens on the page, and Begin session deals the opening grid from
/// the input folder the page shows; Enter does it too, as Zyme Draw's form
/// submits.
#[test]
fn deck_starts_on_the_opening_page_and_a_session_begins_from_it() {
    let (app, studio, scratch) = page("starts");
    assert!(app.get_opening());
    assert!(!app.get_grid_open(), "no session until Begin");
    assert!(!app.get_deck_enabled());
    assert_eq!(app.get_input_text(), scratch.0.join("in").display().to_string());
    assert_eq!(app.get_output_text(), scratch.output().display().to_string());
    assert!(app.get_can_begin());
    assert!(app.get_deck_line().starts_with("House deck · "));
    assert!(app.invoke_dispatch(KeyPress { text: "\n".into(), ..KeyPress::default() }), "Enter is Begin");
    assert!(!app.get_opening());
    assert!(app.get_grid_open());
    assert_eq!(app.get_tiles().row_count(), 24);
    assert!(dealt_from(&studio).iter().all(|path| path.starts_with(scratch.0.join("in"))));
}

/// A folder Begin can't use is said under its field, and nothing begins;
/// emptied, Begin can't be pressed at all.
#[test]
fn begin_says_what_is_wrong_with_a_folder() {
    let (app, _studio, scratch) = page("wrong");
    app.invoke_opening_edited(1, scratch.0.join("nowhere").display().to_string().into());
    app.invoke_begin();
    assert!(app.get_opening());
    assert_eq!(app.get_output_error(), "Folder does not exist.");
    assert_eq!(app.get_input_error(), "");
    app.invoke_opening_edited(0, "".into());
    assert!(!app.get_can_begin(), "Begin waits on both folders");
}

/// Setup changes the folders, and the next session uses them: its grid
/// deals from the new input, its export lands in the new output.
#[test]
fn setup_changes_the_folders_for_the_next_session() {
    let (app, studio, scratch) = page("changes");
    app.invoke_begin();
    assert!(app.get_grid_open());
    // Back to the page in the middle of the opening: the session is let go.
    app.invoke_back_to_setup();
    assert!(app.get_opening());
    assert!(!app.get_grid_open());
    let (other_in, other_out) = (scratch.0.join("other-in"), scratch.0.join("other-out"));
    pictures(&other_in);
    std::fs::create_dir_all(&other_out).expect("other output");
    app.invoke_opening_edited(0, other_in.display().to_string().into());
    app.invoke_opening_edited(1, other_out.display().to_string().into());
    app.invoke_begin();
    assert!(!app.get_opening());
    let dealt = dealt_from(&studio);
    assert_eq!(dealt.len(), 24);
    assert!(dealt.iter().all(|path| path.starts_with(&other_in)), "the new input deals");
    // The rest of the session, to its export.
    for _ in 0..200 {
        if !step(&app) {
            break;
        }
    }
    assert_eq!(app.get_phase_title(), "FINISHED");
    assert_eq!(std::fs::read_dir(&other_out).expect("other output").count(), 1, "the export lands in the new output");
    assert_eq!(std::fs::read_dir(scratch.output()).expect("output").count(), 0);
}

/// A finished piece goes back to the page, as Zyme Draw's "← setup", and a
/// new session begins from it on a fresh ground.
#[test]
fn a_finished_piece_comes_back_to_the_page() {
    let (app, studio, _scratch) = page("finished");
    for _ in 0..200 {
        if !step(&app) {
            break;
        }
    }
    assert_eq!(app.get_phase_title(), "FINISHED");
    app.invoke_back_to_setup();
    assert!(app.get_opening());
    {
        let s = studio.borrow();
        assert_eq!(s.canvas.piece.doc.layers.len(), 1, "the ground alone");
        assert!(s.exported.is_none());
    }
    app.invoke_begin();
    assert!(app.get_grid_open());
    assert_eq!(app.get_phase_title(), "THE OPENING");
}

/// Card faces from a set on the page: the set chosen is the one the dock
/// wears from.
#[test]
fn the_active_set_is_worn() {
    let (app, studio, scratch) = page("set");
    let faces = scratch.0.join("faces");
    std::fs::create_dir_all(faces.join("plain")).expect("set");
    app.invoke_opening_edited(2, faces.display().to_string().into());
    app.invoke_faces_left();
    assert!(app.get_sets_shown());
    assert_eq!(app.get_set_labels().row_count(), 2);
    assert_eq!(app.get_set_items().row_count(), 2);
    app.invoke_set_chosen(1);
    assert_eq!(app.get_set_index(), 1);
    assert_eq!(studio.borrow().face_set, Some(faces.join("plain")));
    zyme_app::testing::assert_fits_at_minimum(&app);
}

/// The page fits at the window's minimum size: it scrolls rather than cut
/// anything off, with both errors showing.
#[test]
fn the_opening_page_fits_at_the_minimum_size() {
    let (app, _studio, scratch) = page("page-minimum");
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.invoke_opening_edited(0, scratch.0.join("nowhere").display().to_string().into());
    app.invoke_opening_edited(1, "~/no/such/folder/at/all".into());
    app.invoke_begin();
    assert_ne!(app.get_input_error(), "");
    assert_ne!(app.get_output_error(), "");
    zyme_app::testing::assert_fits_at_minimum(&app);
}

/// Renders the opening page and Setup on Qt in each look
/// (`zyme_app::testing::render_each_look`): the page as Deck opens on it,
/// and Setup with a card faces folder taken, a set chosen and an output
/// folder Begin refused.
/// `ZYME_LOOK_SHOT=/tmp/shots QT_QPA_PLATFORM=offscreen cargo test -p zyme-deck -- --ignored the_opening_rendered_in_each_look`.
#[test]
#[ignore = "renders on Qt, by hand"]
fn the_opening_rendered_in_each_look() {
    if std::env::var("ZYME_LOOK_SHOT").is_err() {
        return;
    }
    zyme_app::init("zyme-deck").expect("Qt");
    let (app, _studio, scratch) = page_in(App::new().expect("window"), "render");
    app.window().set_size(slint::LogicalSize::new(1280.0, 880.0));
    zyme_app::testing::render_each_look(&app, "deck-opening");
    let faces = scratch.0.join("faces");
    for set in ["charcoal", "neon"] {
        std::fs::create_dir_all(faces.join(set)).expect("set");
    }
    std::fs::write(faces.join("charcoal").join("ghost.png"), b"").expect("face");
    app.invoke_opening_edited(2, faces.display().to_string().into());
    app.invoke_faces_left();
    app.invoke_set_chosen(1);
    app.invoke_opening_edited(1, scratch.0.join("Finished pieces").display().to_string().into());
    app.invoke_begin();
    zyme_app::testing::render_each_look(&app, "deck-setup");
}

/// The pool's row for a design, as the window lists it.
fn pool_row(id: &str) -> i32 {
    zyme_deck::cards::DESIGNS.iter().position(|design| design.id == id).expect("a design") as i32
}

/// A session played to its end through the window's own steps; its
/// record, but for the pictures picked (the draw from the folder is the
/// folder's chance, not the deck's).
fn played_out(app: &App, studio: &Rc<RefCell<Studio>>) -> Vec<Event> {
    for _ in 0..300 {
        if !step(app) {
            break;
        }
    }
    assert_eq!(app.get_phase_title(), "FINISHED");
    let s = studio.borrow();
    s.session.history().iter().filter(|event| !matches!(event, Event::Pick { .. })).cloned().collect()
}

/// Done when ([357]): a deck built in the editor is saved, chosen and
/// dealt. Deck editor opens it from the deck line; the deck built there is
/// kept in `deck.json`, named on the deck line once used, and the session
/// Begin deals is dealt from it alone, to its export.
#[test]
fn a_deck_built_in_the_editor_is_saved_chosen_and_dealt() {
    let (app, studio, scratch) = page("editor-deals");
    app.invoke_open_editor();
    assert!(app.get_editor_open());
    assert!(app.get_opening(), "the room is over the page");
    assert_eq!(app.get_editor_count(), "13 of 20 cards · minimum 12");
    assert_eq!(app.get_editor_rows().row_count(), zyme_deck::cards::DESIGNS.len());
    assert_eq!(app.get_editor_saved().row_count(), 0);
    // Three Ghosts, no Hue, Searcher or Stain: 13 + 2 − 3 = 12, the floor.
    app.invoke_editor_step(pool_row("ghost"), true);
    app.invoke_editor_step(pool_row("ghost"), true);
    for id in ["hue", "searcher", "stain"] {
        app.invoke_editor_step(pool_row(id), false);
    }
    assert_eq!(app.get_editor_count(), "12 of 20 cards · minimum 12");
    assert!(app.get_editor_legal());
    assert!(!app.get_editor_can_save(), "a name first");
    app.invoke_editor_name_edited("bright".into());
    assert!(app.get_editor_can_save());
    app.invoke_editor_save();
    assert_eq!(app.get_editor_error(), "");
    assert_eq!(app.get_editor_saved().row_data(0).as_deref(), Some("bright (12)"));
    let file = studio.borrow().settings_file().expect("deck.json");
    assert_eq!(zyme_deck::editor::saved(Some(&file)).len(), 1, "kept on this machine");
    app.invoke_editor_use();
    assert!(!app.get_editor_open());
    assert_eq!(app.get_deck_line(), "bright · 12 cards");

    app.invoke_begin();
    assert!(app.get_grid_open());
    let spec: Vec<(String, u32)> =
        studio.borrow().session.spec().iter().map(|line| (line.id.clone(), line.copies)).collect();
    let expected = [("ghost", 3), ("stamp", 2), ("dust", 2), ("blur", 2), ("skim", 2), ("delay", 1)];
    assert_eq!(spec, expected.map(|(id, copies)| (id.to_owned(), copies)));
    let record = played_out(&app, &studio);
    for event in &record {
        if let Event::Card(id) | Event::Searched(id) = event {
            assert!(*id == "stashReturn" || expected.iter().any(|(built, _)| built == id), "{id} isn't in the deck");
        }
    }
    assert_eq!(std::fs::read_dir(scratch.output()).expect("output").count(), 1, "the piece is exported");
    // Back on the page, the deck is still the one chosen.
    app.invoke_back_to_setup();
    assert_eq!(app.get_deck_line(), "bright · 12 cards");
}

/// The house deck is unchanged when nothing is edited: the editor opened
/// and left, or its deck used as it opened, deals exactly the session the
/// same seed deals with the editor never opened.
#[test]
fn the_house_deck_is_unchanged_when_nothing_is_edited() {
    let (plain, plain_studio, _a) = page("house-plain");
    plain.invoke_begin();
    let untouched = played_out(&plain, &plain_studio);

    let (app, studio, _b) = page("house-edited");
    app.invoke_open_editor();
    app.invoke_editor_back();
    assert!(!app.get_editor_open());
    app.invoke_open_editor();
    // Stepped away and back again, then used: still the house deck.
    app.invoke_editor_step(pool_row("blur"), false);
    app.invoke_editor_step(pool_row("blur"), true);
    app.invoke_editor_use();
    assert_eq!(app.get_deck_line(), plain.get_deck_line());
    assert_eq!(studio.borrow().chosen, Chosen::default());
    app.invoke_begin();
    assert_eq!(studio.borrow().session.spec(), zyme_deck::registry::deck());
    assert_eq!(played_out(&app, &studio), untouched, "the same seed, the same session");
}

/// A seed replays a session with a custom deck, through the window.
#[test]
fn a_seed_replays_a_session_with_a_custom_deck() {
    let custom = |name: &str| {
        let (app, studio, _scratch) = page(name);
        app.invoke_open_editor();
        for _ in 0..2 {
            app.invoke_editor_step(pool_row("dust"), true);
        }
        app.invoke_editor_use();
        assert_eq!(app.get_deck_line(), "Custom deck · 14 cards");
        app.invoke_begin();
        played_out(&app, &studio)
    };
    assert_eq!(custom("replay-a"), custom("replay-b"));
}

/// The deck editor takes no keys: Enter in it is never Begin session.
#[test]
fn enter_in_the_editor_begins_nothing() {
    let (app, _studio, _scratch) = page("editor-enter");
    app.invoke_open_editor();
    assert!(!app.invoke_dispatch(KeyPress { text: "\n".into(), ..KeyPress::default() }));
    assert!(app.get_opening() && app.get_editor_open());
}

/// The deck a carried-in deck would be: the house deck and a Cure, which
/// Deck hasn't built.
fn carried() -> Chosen {
    let mut spec = zyme_deck::registry::deck();
    spec.push(Line { id: "cure".into(), copies: 1 });
    Chosen { name: "carried".into(), spec: Some(spec) }
}

/// A deck holding a card Deck hasn't built is turned back to the editor at
/// Begin, which names it, as Zyme Draw's session start turns a deck away;
/// with the house deck, it begins. The room fits at the minimum size with
/// the notice and an error showing, and a deck it can't use.
#[test]
fn a_deck_holding_an_unbuilt_card_is_turned_back_to_the_editor() {
    let (app, studio, _scratch) = page("editor-blocked");
    studio.borrow_mut().chosen = carried();
    app.invoke_begin();
    assert!(app.get_opening() && app.get_editor_open(), "turned back");
    assert!(!app.get_grid_open());
    assert_eq!(
        app.get_editor_notice(),
        "This deck holds Cure, which this machine can't run. Take it out, then use the deck."
    );
    studio.borrow_mut().editor.as_mut().expect("open").save_error = Some("Could not save: no room".into());
    for id in ["ghost", "stain", "hue", "searcher", "delay"] {
        app.invoke_editor_step(pool_row(id), false);
    }
    assert!(!app.get_editor_legal());
    assert_ne!(app.get_editor_count_note(), "");
    assert_ne!(app.get_editor_error(), "");
    zyme_app::testing::assert_fits_at_minimum(&app);

    app.invoke_editor_house();
    app.invoke_editor_use();
    assert_eq!(app.get_deck_line(), "House deck · 13 cards");
    app.invoke_begin();
    assert!(app.get_grid_open(), "the house deck begins");
}

/// Renders the deck editor on Qt in each look: as it opens, with a deck
/// saved, and turned back with a deck it can't use; and the opening page
/// with the deck chosen beside its Deck editor door.
/// `ZYME_LOOK_SHOT=/tmp/shots QT_QPA_PLATFORM=offscreen cargo test -p zyme-deck -- --ignored the_editor_rendered_in_each_look`.
#[test]
#[ignore = "renders on Qt, by hand"]
fn the_editor_rendered_in_each_look() {
    if std::env::var("ZYME_LOOK_SHOT").is_err() {
        return;
    }
    zyme_app::init("zyme-deck").expect("Qt");
    let (app, studio, _scratch) = page_in(App::new().expect("window"), "editor-render");
    app.window().set_size(slint::LogicalSize::new(1280.0, 880.0));
    app.invoke_open_editor();
    app.invoke_editor_step(pool_row("ghost"), true);
    app.invoke_editor_name_edited("bright".into());
    app.invoke_editor_save();
    zyme_app::testing::render_each_look(&app, "deck-editor");
    // Scrolled into the pool: the count stays at the top.
    app.window().dispatch_event(slint::platform::WindowEvent::PointerScrolled {
        position: slint::LogicalPosition::new(640.0, 500.0),
        delta_x: 0.0,
        delta_y: -900.0,
    });
    zyme_app::testing::render_each_look(&app, "deck-editor-scrolled");
    // The whole room at once, down to Use this deck.
    app.window().set_size(slint::LogicalSize::new(1280.0, 3000.0));
    zyme_app::testing::render_each_look(&app, "deck-editor-whole");
    app.window().set_size(slint::LogicalSize::new(1280.0, 880.0));
    app.invoke_editor_use();
    zyme_app::testing::render_each_look(&app, "deck-editor-door");
    studio.borrow_mut().chosen = carried();
    app.invoke_begin();
    for id in ["ghost", "stain", "hue"] {
        app.invoke_editor_step(pool_row(id), false);
    }
    zyme_app::testing::render_each_look(&app, "deck-editor-turned-back");
}

/// A session played to its end, working each card as it comes.
fn finish(app: &App, studio: &Rc<RefCell<Studio>>) {
    for _ in 0..200 {
        work(app, studio);
        if !step(app) {
            break;
        }
    }
    assert_eq!(app.get_phase_title(), "FINISHED");
}

/// C, as a key-down: true if something took it.
fn press_c(app: &App) -> bool {
    app.invoke_dispatch(KeyPress { text: "c".into(), ..KeyPress::default() })
}

/// The Plinth ([358]): only once the Coda lands, the finished piece on it
/// and the export's place named beside it; C leafs through each earlier
/// state in order, captioned as Zyme Draw's, then back to the piece.
#[test]
fn the_plinth_shows_the_finished_piece_and_leafs_through_its_states() {
    let (app, studio, scratch) = table(4, "plinth");
    assert!(!app.get_plinth_open(), "no Plinth at the opening");
    step(&app);
    assert_eq!(app.get_phase_title(), "PLACEMENT");
    press_c(&app);
    assert!(!app.get_plinth_open(), "C leafs nothing before the end");
    finish(&app, &studio);
    assert!(app.get_plinth_open());
    assert!(app.get_plinth_piece().size().width > 0, "the piece is on it");
    let written: Vec<PathBuf> =
        std::fs::read_dir(scratch.output()).expect("output").map(|entry| entry.expect("entry").path()).collect();
    assert_eq!(app.get_saved_path(), written[0].display().to_string(), "the export's place is named");
    assert!(app.get_saved_thumb().size().width > 0);
    assert_eq!(studio.borrow().saved_folder(), Some(scratch.output()));
    let labels: Vec<String> = studio.borrow().states().iter().map(|state| state.label.clone()).collect();
    assert!(labels.len() > 1, "a session keeps more than one state: {labels:?}");
    assert_eq!(labels[0], "the opening");
    assert!(labels[1..].iter().all(|label| label.starts_with("after ") || label == "the stash return"), "{labels:?}");
    assert_eq!(app.get_plinth_caption(), "C: step through earlier states");
    // Every state but the last, which is the piece itself, then the piece.
    let total = labels.len();
    for (n, label) in labels.iter().enumerate().take(total - 1) {
        assert!(press_c(&app));
        assert_eq!(app.get_plinth_caption(), format!("state {} of {total} · {label}", n + 1));
        assert!(app.get_saved_thumb().size().width > 0, "the thumbnail stays the piece's");
    }
    assert!(press_c(&app));
    assert_eq!(app.get_plinth_caption(), "C: step through earlier states");
    // Nothing on the Plinth exports again.
    assert_eq!(std::fs::read_dir(scratch.output()).expect("output").count(), 1);
}

/// Leaving the Plinth goes where Zyme Draw's restart goes: Start a new
/// composition, or Enter, deals the opening grid again from the same deck,
/// on a fresh ground with no states; "← setup" goes back to the page.
#[test]
fn leaving_the_plinth_starts_a_new_composition() {
    let (app, studio, _scratch) = table(6, "plinth-leave");
    finish(&app, &studio);
    assert!(app.get_plinth_open());
    assert_eq!(app.get_choices().row_count(), 1);
    assert!(app.invoke_dispatch(KeyPress { text: "\n".into(), ..KeyPress::default() }), "Enter starts anew");
    assert!(!app.get_plinth_open());
    assert!(app.get_grid_open());
    assert_eq!(app.get_phase_title(), "THE OPENING");
    assert_eq!(app.get_saved_path(), "");
    assert!(studio.borrow().states().is_empty());
    finish(&app, &studio);
    app.invoke_choice(0);
    assert!(app.get_grid_open() && !app.get_plinth_open(), "the button does what Enter does");
    finish(&app, &studio);
    app.invoke_back_to_setup();
    assert!(app.get_opening() && !app.get_plinth_open());
}

/// Renders the Plinth on Qt in each look: the finished piece as it lands,
/// and leafed back to the opening's state.
/// `ZYME_LOOK_SHOT=/tmp/shots QT_QPA_PLATFORM=offscreen cargo test -p zyme-deck -- --ignored the_plinth_rendered_in_each_look`.
#[test]
#[ignore = "renders on Qt, by hand"]
fn the_plinth_rendered_in_each_look() {
    if std::env::var("ZYME_LOOK_SHOT").is_err() {
        return;
    }
    zyme_app::init("zyme-deck").expect("Qt");
    let (app, studio, _scratch) = page_in(App::new().expect("window"), "plinth-render");
    app.window().set_size(slint::LogicalSize::new(1280.0, 880.0));
    app.invoke_begin();
    finish(&app, &studio);
    zyme_app::testing::render_each_look(&app, "deck-plinth");
    press_c(&app);
    zyme_app::testing::render_each_look(&app, "deck-plinth-leafed");
}
