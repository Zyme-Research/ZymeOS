//! Deck driven headless: the real window on Slint's testing backend, its
//! callbacks invoked as a person's clicks would, over a temp input folder
//! of generated pictures. The work the studio asks for runs at once here
//! (`perform`), so a whole session runs with no event loop.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use chrono::Timelike;
use image::{GrayImage, Luma, Rgba};
use zyme_deck::deck::{Event, Line};
use zyme_deck::editor::Chosen;
use zyme_deck::studio::{ACT_TWO_BEGINS, CODA_IN_DECK, DELAY_SPENT, Grid, SIZE, export_name, grid_shape, stamp};
use zyme_io::Drawn;

use super::*;

/// The rest of Zyme Draw's registry, each piece with a test card ([438]).
mod registry;

/// Closer and Reverberate ([331]).
mod frames;

/// The light pool cards ([332]).
mod pool;

/// A card's tools above the dock at the minimum size ([440]).
mod room;

/// The opening's ground ([443]).
mod ground;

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

/// Deeper's Upscaler, standing in for the model's absence: no test loads
/// it. Deeper then keeps the plain re-frame.
fn no_upscaler(_: zyme_upscaler::Options) -> Result<zyme_upscaler::Upscaler, zyme_upscaler::Error> {
    Err(zyme_upscaler::Error::Missing(PathBuf::from("realesr-general-x4v3.onnx")))
}

/// The cards as the tests make them: Stamp's cutter and Deeper's Upscaler
/// stood in for.
fn kit() -> Kit {
    Kit { cutter: stand_in, upscaler: no_upscaler, ..Kit::default() }
}

/// Deck at the table: the window wired to a session dealt from `seed`,
/// its folders in a scratch folder, the opening grid up.
fn table(seed: u64, name: &str) -> (App, Rc<RefCell<Studio>>, Scratch) {
    table_with(seed, name, kit())
}

/// The same, the cards made with `kit`.
fn table_with(seed: u64, name: &str, kit: Kit) -> (App, Rc<RefCell<Studio>>, Scratch) {
    table_in(window(), seed, name, kit)
}

/// The same, at `app`'s window (Qt's, for a test that renders).
fn table_in(app: App, seed: u64, name: &str, kit: Kit) -> (App, Rc<RefCell<Studio>>, Scratch) {
    let scratch = Scratch::new(name);
    let input = scratch.0.join("in");
    pictures(&input);
    let config = Config::at(scratch.0.join("io.json"), scratch.0.join("Zyme"));
    let (mut io, error) = config.join(SLUG, true);
    assert!(error.is_none(), "{error:?}");
    io.set_input(input).expect("input set");
    io.set_output(scratch.output()).expect("output set");
    let studio = Rc::new(RefCell::new(Studio::new(Some(io), seed, kit)));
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
        let (x, y) = (SIZE.0 as f32 / 2.0, SIZE.1 as f32 / 2.0);
        drag(&mut s, (x, y), (0..=12).map(|step| (x + 20.0 * step as f32, y + 10.0 * step as f32)));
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

/// The obvious next thing (`step_placing`), the opening's second picture
/// stashed.
fn step(app: &App) -> bool {
    step_placing(app, false)
}

/// A press at `from` on the canvas, a drag through `path` and the release,
/// as the view sends them: in the view's pixels, through the studio.
fn drag(s: &mut Studio, from: (f32, f32), path: impl Iterator<Item = (f32, f32)>) {
    let screen = |s: &Studio, (x, y): (f32, f32)| s.canvas.camera.to_screen(x, y);
    let (x, y) = screen(s, from);
    s.press(x, y, false);
    for at in path {
        let (x, y) = screen(s, at);
        s.moved(x, y);
    }
    s.release();
}

/// A whole session, from the opening pick through every card dealt to
/// the Coda's export, for as many seeds as it takes to work each of the
/// nine image cards at least once. Every commit leaves no history behind,
/// and the export is the whole canvas.
#[test]
fn whole_sessions_run_from_the_opening_to_the_export() {
    let image_cards = ["ghost", "stain", "stamp", "reverberate", "closer", "blur", "dust", "bruise", "hue"];
    let mut worked: HashSet<&'static str> = HashSet::new();
    let mut dealt_deckwise: HashSet<&'static str> = HashSet::new();
    // The cards offering no Undo.
    let mut offers_none: HashSet<&'static str> = HashSet::new();
    for seed in 0..40 {
        let (app, studio, scratch) = table(seed, &format!("session-{seed}"));
        assert!(app.get_grid_open(), "the opening grid is up");
        assert_eq!(app.get_tiles().row_count(), 24, "the opening is 6 × 4");
        let mut finished = false;
        for _ in 0..200 {
            let card = studio.borrow().dealt();
            // Undo works inside a card: the card's work is a step, for a
            // card whose panel offers Undo (Closer's frame is no step, and
            // offers none), even a stroke that changed nothing (Blur's over
            // one flat colour), as Zyme Draw records every stroke that
            // reaches its target ([445]).
            if work(&app, &studio)
                && let Some(card) = card
            {
                let s = studio.borrow();
                if app.get_show_undo() {
                    // Asked through the studio, whose Undo is the card's own
                    // for a card that keeps one (`Card::history`, [332]).
                    assert!(s.can_undo().0, "seed {seed}: undo works inside a card ({card:?})");
                } else {
                    offers_none.insert(card.id);
                }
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
        assert!(written[0].file_name().is_some_and(|name| name.to_string_lossy().starts_with("composition_")));
        if image_cards.iter().all(|id| worked.contains(id)) && dealt_deckwise.len() >= 2 {
            // Closer is the one card that offers no Undo.
            assert_eq!(offers_none.iter().copied().collect::<Vec<_>>(), ["closer"]);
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

/// [432], G-22, G-25: the placement's modes are icons named on hover, and
/// H, a key the window passes to the card, swaps the brush's Soft and
/// Hard, Softness showing only while Soft.
#[test]
fn the_mode_row_is_icons_and_h_swaps_soft_and_hard() {
    let (app, _studio, _scratch) = table(5, "hardness");
    step(&app);
    assert_eq!(app.get_phase_title(), "PLACEMENT");
    let modes = |app: &App| -> Vec<ControlRow> { app.get_controls().iter().filter(|row| row.kind == 2).collect() };
    let row = &modes(&app)[0];
    let icons: Vec<String> = row.icons.iter().map(String::from).collect();
    let tips: Vec<String> = row.tips.iter().map(String::from).collect();
    assert_eq!(icons, ["move", "erase", "brush", "blur"]);
    assert_eq!(tips, ["Arrange — W", "Erase — E", "Restore — R", "Soften — S"]);
    let labels = |app: &App| -> Vec<String> { app.get_controls().iter().map(|row| row.label.to_string()).collect() };
    app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
    assert!(labels(&app).iter().any(|label| label == "Softness"), "Soft: {:?}", labels(&app));
    assert_eq!(modes(&app)[1].chosen, 0);
    app.invoke_dispatch(KeyPress { text: "h".into(), ..KeyPress::default() });
    assert_eq!(modes(&app)[1].chosen, 1, "Hard");
    assert!(!labels(&app).iter().any(|label| label == "Softness"));
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.invoke_dispatch(KeyPress { text: "h".into(), ..KeyPress::default() });
    assert_eq!(modes(&app)[1].chosen, 0, "Soft again");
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
    let mut studio = Studio::new(Some(io), 9, kit());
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
    assert_eq!(app.get_editor_count(), "20 of 20 cards · minimum 12");
    assert_eq!(app.get_editor_rows().row_count(), zyme_deck::cards::DESIGNS.len());
    assert_eq!(app.get_editor_saved().row_count(), 0);
    // Three Ghosts, no Hue, Searcher, Stain, Bruise, Steep, Cure, Rails,
    // Char, Closer or Reverberate: 20 + 2 − 10 = 12, the floor.
    app.invoke_editor_step(pool_row("ghost"), true);
    app.invoke_editor_step(pool_row("ghost"), true);
    for id in ["hue", "searcher", "stain", "bruise", "steep", "cure", "rails", "char", "closer", "reverberate"] {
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
        // Room under the cap first: the house deck is the whole 20.
        app.invoke_editor_step(pool_row("closer"), false);
        app.invoke_editor_step(pool_row("reverberate"), false);
        for _ in 0..2 {
            app.invoke_editor_step(pool_row("dust"), true);
        }
        app.invoke_editor_use();
        assert_eq!(app.get_deck_line(), "Custom deck · 19 cards");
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

/// The deck a carried-in deck would be: the house deck and a Splatt, the
/// card left out of Deck ([454]), which no list knows.
fn carried() -> Chosen {
    let mut spec = zyme_deck::registry::deck();
    spec.push(Line { id: "splatt".into(), copies: 1 });
    Chosen { name: "carried".into(), spec: Some(spec) }
}

/// A deck naming a card Deck left out begins with it dropped, nothing
/// said. The editor opened on it fits at the minimum size with an error
/// showing and a deck it can't use; with the house deck, it begins.
#[test]
fn a_deck_naming_a_card_left_out_begins_without_it() {
    let (app, studio, _scratch) = page("editor-blocked");
    studio.borrow_mut().chosen = carried();
    assert!(studio.borrow().chosen.unbuilt().is_empty());
    app.invoke_begin();
    assert!(app.get_grid_open(), "begun, the card dropped");

    let (app, studio, _scratch) = page("editor-carried");
    studio.borrow_mut().chosen = carried();
    app.invoke_open_editor();
    assert_eq!(app.get_editor_notice(), "");
    studio.borrow_mut().editor.as_mut().expect("open").save_error = Some("Could not save: no room".into());
    for id in ["ghost", "stain", "hue", "searcher", "delay", "steep", "cure", "rails", "char", "closer", "reverberate"]
    {
        app.invoke_editor_step(pool_row(id), false);
    }
    assert!(!app.get_editor_legal());
    assert_ne!(app.get_editor_count_note(), "");
    assert_ne!(app.get_editor_error(), "");
    zyme_app::testing::assert_fits_at_minimum(&app);

    app.invoke_editor_house();
    app.invoke_editor_use();
    assert_eq!(app.get_deck_line(), "House deck · 20 cards");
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
    assert_eq!(app.get_choices().row_count(), 0);
    assert_eq!(app.get_primary(), "Start a new composition", "at the panel's foot, as Zyme Draw's");
    assert!(app.invoke_dispatch(KeyPress { text: "\n".into(), ..KeyPress::default() }), "Enter starts anew");
    assert!(!app.get_plinth_open());
    assert!(app.get_grid_open());
    assert_eq!(app.get_phase_title(), "THE OPENING");
    assert_eq!(app.get_saved_path(), "");
    assert!(studio.borrow().states().is_empty());
    finish(&app, &studio);
    app.invoke_primary_pressed();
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

/// The panel's lines, as the window shows them.
fn lines(app: &App) -> Vec<String> {
    app.get_lines().iter().map(|line| line.text.to_string()).collect()
}

/// Done when ([425]): the header, the panel and the dock say Zyme Draw's
/// titles, lines and cards at each phase. A round is "THIS ROUND" and the
/// card's name; the act and round are named only with nothing in hand;
/// the arc's two beats and Delay's loss are one-shot lines above the deck,
/// cleared by the next draw, with the standing hint never replaced; the
/// Coda lies in the panel at its choice and at the end, with no dock.
#[test]
fn the_panel_and_the_dock_read_as_zyme_draws() {
    let (mut act_two, mut coda_in, mut set_aside, mut finished) = (false, false, false, false);
    for seed in 0..80 {
        let (app, studio, _scratch) = table(seed, &format!("mirror-{seed}"));
        assert_eq!(app.get_phase_title(), "THE OPENING");
        assert!(!app.get_dock_shown(), "no dock at the opening");
        for _ in 0..200 {
            let title = app.get_phase_title().to_string();
            let notice = app.get_dock_notice().to_string();
            let hint = app.get_deck_hint().to_string();
            assert_ne!(hint, CODA_IN_DECK, "the Coda line never takes the standing hint's place");
            if let Some(card) = studio.borrow().dealt() {
                assert_eq!(title, "THIS ROUND");
                assert_eq!(app.get_card_name(), card.name(), "the card's name is its own line");
                assert!(!app.get_panel_card_shown(), "a round's card lies in the dock");
            }
            act_two |= notice == ACT_TWO_BEGINS;
            coda_in |= notice == CODA_IN_DECK;
            if title == "THE CODA" {
                assert!(app.get_panel_card_shown() && !app.get_dock_shown());
                assert_eq!(app.get_card_name(), "Coda");
                assert_eq!(app.get_primary(), "Accept: the piece is finished");
                assert_eq!(app.get_choices().row_data(0).as_deref(), Some("Not yet: set it aside"));
                if !set_aside {
                    // Set aside: the dock comes back, says why the token
                    // left, and the panel names where the session stands.
                    app.invoke_choice(0);
                    assert_eq!(app.get_phase_title(), "THE DECK");
                    assert!(app.get_dock_shown() && !app.get_delay_held());
                    assert_eq!(app.get_dock_notice(), DELAY_SPENT);
                    assert_eq!(lines(&app), ["late: the Coda is in the deck"]);
                    assert_eq!(app.get_deck_hint(), "Draw from the deck to turn the next card.");
                    app.invoke_deck_pressed();
                    assert_eq!(app.get_dock_notice(), "", "the next draw clears it");
                    set_aside = true;
                    continue;
                }
            }
            if !notice.is_empty() && app.get_deck_enabled() {
                app.invoke_deck_pressed();
                assert_ne!(app.get_dock_notice(), notice, "a line shows once, and the next draw clears it");
                continue;
            }
            if !step(&app) {
                break;
            }
        }
        assert_eq!(app.get_phase_title(), "FINISHED");
        assert!(app.get_panel_card_shown() && !app.get_dock_shown(), "the Coda in the panel, no dock");
        assert_eq!(app.get_card_name(), "Coda");
        assert_eq!(lines(&app).first().map(String::as_str), Some("The piece is complete."));
        finished = true;
        if act_two && coda_in && set_aside {
            break;
        }
    }
    assert!(finished && act_two && coda_in && set_aside, "{act_two} {coda_in} {set_aside}");
}

/// The placement says Zyme Draw's two sentences joined, and the brush's
/// with the first; the dock, not the panel, says the pictures are loading.
#[test]
fn the_placement_says_both_sentences() {
    let (app, studio, _scratch) = table(2, "placement-words");
    app.invoke_tile_clicked(0);
    app.invoke_tile_clicked(1);
    let work = studio.borrow_mut().confirm_grid();
    show(&app, &studio.borrow());
    assert_eq!(app.get_phase_title(), "PLACEMENT");
    assert_eq!(app.get_deck_hint(), "Loading images…");
    assert!(!app.get_face_shown());
    perform(&app, &studio, work);
    let first = |app: &App| app.get_controls().row_data(0).map(|row| row.label.to_string());
    assert_eq!(
        first(&app).as_deref(),
        Some("Arrange your image. Drag to move, corner handles to scale, top handle to rotate.")
    );
    assert!(app.get_deck_hint().starts_with("Draw from the deck when the arrangement is right"));
    app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
    assert_eq!(first(&app).as_deref(), Some("Arrange your image. Paint over an image to erase it."));
}

/// Skim's turned card lies large in the panel, named, only while the
/// choice is open, and opens larger from there, Esc or a click closing it
/// ([456]): kept, it goes face down again. Delay's words are its
/// description and then what it holds, and its token is a card above the
/// deck.
#[test]
fn skim_turns_its_card_into_the_panel_and_delay_is_held_as_a_card() {
    let (mut skimmed, mut delayed) = (false, false);
    for seed in 0..60 {
        let (app, studio, _scratch) = table(seed, &format!("deckwise-{seed}"));
        for _ in 0..200 {
            let card = studio.borrow().dealt().map(|card| card.id);
            let rows = app.get_controls();
            let first = rows.row_data(0).map(|row| row.label.to_string()).unwrap_or_default();
            if card == Some("skim") && !skimmed && rows.iter().any(|row| row.label == "Turn the top card") {
                assert!(first.starts_with("Turn the deck's top card face-up."), "{first}");
                assert_eq!(app.get_deck_hint(), "Setting up…");
                let turn = rows.iter().position(|row| row.label == "Turn the top card").expect("turn");
                app.invoke_control_chosen(turn as i32, 0);
                if app.get_top_shown() {
                    let name = app.get_top_name().to_string();
                    assert_ne!(name, "", "named under its face");
                    assert!(app.get_turned_room() >= 96.0, "room for its face in the panel");
                    assert_eq!(
                        app.get_deck_hint(),
                        "The top card is turned over. Make the choice above; the deck deals again after."
                    );
                    // The face in the panel opens larger; Esc closes it,
                    // and so does a click, the choice still open.
                    app.invoke_zoom_turned();
                    assert_eq!(zoomed(&app).map(|zoom| zoom.0), Some(name.clone()));
                    zyme_app::testing::assert_fits_at_minimum(&app);
                    assert!(app.invoke_dispatch(escape()), "the zoom takes Esc");
                    assert_eq!(zoomed(&app), None, "Esc closes it");
                    app.invoke_zoom_turned();
                    assert_eq!(zoomed(&app).map(|zoom| zoom.0), Some(name));
                    app.invoke_close_zoom();
                    assert_eq!(zoomed(&app), None, "a click closes it");
                    assert!(app.get_top_shown(), "and the turned card still lies there");
                    let keep =
                        app.get_controls().iter().position(|row| row.label.starts_with("Keep it:")).expect("keep");
                    app.invoke_control_chosen(keep as i32, 0);
                    assert!(!app.get_top_shown(), "face down again once kept");
                    assert!(app.get_deck_hint().starts_with("Draw from the deck when this round is done"));
                    skimmed = true;
                }
            }
            if card == Some("delay") {
                assert!(first.starts_with("The first Coda dealt can be set aside, once."), "{first}");
                assert!(first.ends_with(
                    "Delay is now held: when the first Coda is dealt, you can set it aside once. Draw to end the round."
                ));
                app.invoke_deck_pressed();
                if app.get_dock_shown() {
                    assert!(app.get_delay_held());
                    assert!(app.get_delay_face().size().width > 0, "the token is Delay's face");
                    zyme_app::testing::assert_fits_at_minimum(&app);
                }
                delayed = true;
                continue;
            }
            if !step(&app) {
                break;
            }
        }
        if skimmed && delayed {
            return;
        }
    }
    panic!("not every deck card was dealt: skim {skimmed}, delay {delayed}");
}

/// The opening with nothing to deal says why, under Zyme Draw's titles,
/// and opens no grid: a folder with no pictures, or one that can't be read.
#[test]
fn an_opening_with_nothing_to_deal_says_why() {
    let scratch = Scratch::new("shortage");
    let empty = scratch.0.join("empty");
    std::fs::create_dir_all(&empty).expect("empty");
    let config = Config::at(scratch.0.join("io.json"), scratch.0.join("Zyme"));
    let (mut io, _) = config.join(SLUG, true);
    io.set_input(empty.clone()).expect("input set");
    io.set_output(scratch.output()).expect("output set");
    let app = window();
    let studio = Rc::new(RefCell::new(Studio::new(Some(io), 1, kit())));
    wire(&app, &studio);
    let work = studio.borrow_mut().start();
    perform(&app, &studio, work);
    show(&app, &studio.borrow());
    assert!(!app.get_grid_open());
    assert_eq!(app.get_phase_title(), "NO IMAGES FOUND");
    assert_eq!(lines(&app), ["Add some .png / .jpg / .jpeg / .webp files to your input folder, then reload."]);
    zyme_app::testing::assert_fits_at_minimum(&app);

    // The folder unreadable under it: the opening dealt again.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |bits| std::fs::set_permissions(&empty, std::fs::Permissions::from_mode(bits)).expect("mode");
        mode(0o000);
        let unreadable = std::fs::read_dir(&empty).is_err();
        let work = studio.borrow_mut().start();
        perform(&app, &studio, work);
        show(&app, &studio.borrow());
        mode(0o755);
        // Run as root, every folder can be read: nothing to see.
        if unreadable {
            assert_eq!(app.get_phase_title(), "INPUT FOLDER ERROR");
            let said = app.get_lines();
            assert!(
                said.row_data(0).is_some_and(|line| line.error && line.text.starts_with("Cannot read input folder: ")),
                "the error first, at full strength"
            );
            assert_eq!(
                said.row_data(1).map(|line| line.text.to_string()).as_deref(),
                Some("Go back to setup to pick a different folder.")
            );
        }
    }
}

/// [436], G-53: a finished piece is written under Zyme Draw's name,
/// `composition_YYYYMMDD_HHMMSS.png`, stamped in local time.
#[test]
fn a_finished_piece_is_written_under_zyme_draws_name() {
    let at = chrono::NaiveDate::from_ymd_opt(2026, 11, 28).and_then(|day| day.and_hms_opt(9, 5, 7)).expect("a date");
    assert_eq!(export_name(&stamp(at)), "composition_20261128_090507.png");

    let (app, _studio, scratch) = table(3, "named");
    // To the second, as the stamp is.
    let before = chrono::Local::now().naive_local().with_nanosecond(0).expect("a time");
    for _ in 0..200 {
        if !step(&app) {
            break;
        }
    }
    let after = chrono::Local::now().naive_local();
    assert_eq!(app.get_phase_title(), "FINISHED");
    let written: Vec<String> = std::fs::read_dir(scratch.output())
        .expect("output")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(written.len(), 1);
    let stamped = written[0].strip_prefix("composition_").and_then(|rest| rest.strip_suffix(".png")).expect("the name");
    let when = chrono::NaiveDateTime::parse_from_str(stamped, "%Y%m%d_%H%M%S").expect("YYYYMMDD_HHMMSS");
    assert!(before <= when && when <= after, "{when} is local time, between {before} and {after}");
}

/// [436], G-38: a card's grid is Zyme Draw's `gridShape`, and a grid of 9
/// to 12 lays out in three rows, which fit at the minimum size.
#[test]
fn a_grid_of_twelve_lays_out_in_three_rows() {
    let shapes: Vec<(usize, usize)> = [1, 3, 4, 6, 8, 9, 12].into_iter().map(grid_shape).collect();
    assert_eq!(shapes, [(1, 1), (3, 1), (2, 2), (3, 2), (4, 2), (3, 3), (4, 3)]);

    let (app, studio, scratch) = table(2, "twelve");
    let pictures: Vec<Drawn> = (0..12)
        .map(|n| {
            let path = scratch.0.join("in").join(format!("picture-{n:02}.png"));
            Drawn { derived_from: path.display().to_string(), path }
        })
        .collect();
    studio.borrow_mut().grid = Some(Grid {
        thumbs: vec![None; pictures.len()],
        takes: vec![None; pictures.len()],
        pictures,
        version: 0,
        opening: false,
    });
    show(&app, &studio.borrow());
    assert!(app.get_grid_open());
    assert_eq!((app.get_grid_columns(), app.get_grid_rows()), (4, 3));
    assert_eq!(app.get_tiles().row_count(), 12);
    zyme_app::testing::assert_fits_at_minimum(&app);
}

/// Typed into the window as a person would, to whatever has the caret.
fn type_text(app: &App, text: &str) {
    app.window().dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.into() });
    app.window().dispatch_event(slint::platform::WindowEvent::KeyReleased { text: text.into() });
}

/// [436], G-49: the input folder has the caret when the opening page
/// shows, as Zyme Draw's `autoFocus`: at the start, and back from a
/// session; what's typed lands at the end of its path.
#[test]
fn the_input_folder_has_the_caret_when_the_page_shows() {
    let (app, _studio, scratch) = page("caret");
    let input = scratch.0.join("in").display().to_string();
    type_text(&app, "x");
    assert_eq!(app.get_input_text(), format!("{input}x"));

    app.invoke_opening_edited(0, input.clone().into());
    app.invoke_begin();
    assert!(app.get_grid_open());
    app.invoke_back_to_setup();
    assert!(app.get_opening());
    type_text(&app, "y");
    assert_eq!(app.get_input_text(), format!("{input}y"));
}

/// The key Esc, as the window hands it to the dispatcher.
fn escape() -> KeyPress {
    KeyPress { text: char::from(slint::platform::Key::Escape).to_string().into(), ..KeyPress::default() }
}

fn enter() -> KeyPress {
    KeyPress { text: "\n".into(), ..KeyPress::default() }
}

/// Steps on until Searcher is in hand with its page up, or the session
/// ends: true if it came.
fn until_searcher(app: &App, studio: &Rc<RefCell<Studio>>) -> bool {
    for _ in 0..200 {
        if studio.borrow().dealt().is_some_and(|card| card.id == "searcher") && app.get_page_open() {
            return true;
        }
        if !step(app) {
            return false;
        }
    }
    false
}

/// The page's tiles: their names and chips, and which is chosen.
fn page_cards(app: &App) -> Vec<(String, String, bool)> {
    app.get_page_cards().iter().map(|card| (card.name.to_string(), card.count.to_string(), card.chosen)).collect()
}

/// Done when ([427]): Searcher's round shows its page over the canvas, the
/// piece as it stands beside the cards left, each with its ×count chip; a
/// click chooses, a second puts it back, Esc puts it back too, and a card
/// is taken only on the button or Enter, as Zyme Draw's `SearcherOverlay`.
#[test]
fn searcher_s_page_chooses_puts_back_and_takes() {
    let (mut by_enter, mut by_button) = (false, false);
    for seed in 0..60 {
        let (app, studio, _scratch) = table(seed, &format!("searcher-{seed}"));
        if !until_searcher(&app, &studio) {
            continue;
        }
        // The page: Zyme Draw's words, the piece beside the cards.
        assert_eq!(app.get_page_title(), "Searcher");
        assert_eq!(
            app.get_page_hint(),
            "Look through everything left in the deck and take any card. The chosen card is the next action."
        );
        assert!(app.get_page_glance_shown() && app.get_page_glance().size().width > 0, "the piece as it stands");
        let findable = studio.borrow().session.findable();
        let cards = page_cards(&app);
        assert!(!cards.is_empty());
        assert_eq!(cards.len(), findable.len());
        for ((name, count, chosen), left) in cards.iter().zip(&findable) {
            assert_eq!(
                (name.as_str(), count.as_str(), *chosen),
                (left.name, format!("×{}", left.count).as_str(), false)
            );
        }
        assert_eq!(app.get_page_foot(), "take one");
        assert_eq!(app.get_page_confirm(), "Continue with chosen card");
        assert!(!app.get_page_ready() && !app.get_deck_enabled(), "nothing taken, nothing drawn");
        assert_eq!(
            app.get_controls().row_data(0).map(|row| row.label.to_string()).as_deref(),
            Some("Pick any card from the deck. It becomes this round's card.")
        );
        zyme_app::testing::assert_fits_at_minimum(&app);

        // Choose, then put back with a second click.
        app.invoke_page_tile_clicked(0);
        assert!(page_cards(&app)[0].2 && app.get_page_ready());
        assert_eq!(app.get_page_foot(), "take it, or click again to put it back");
        assert_eq!(studio.borrow().dealt().map(|card| card.id), Some("searcher"), "a click takes nothing");
        app.invoke_page_tile_clicked(0);
        assert!(!app.get_page_ready() && page_cards(&app).iter().all(|card| !card.2));
        assert_eq!(app.get_page_foot(), "take one");
        // Enter with nothing chosen takes nothing.
        app.invoke_dispatch(enter());
        assert!(app.get_page_open());
        // Choose, then put back with Esc.
        let last = cards.len() - 1;
        app.invoke_page_tile_clicked(last as i32);
        assert!(page_cards(&app)[last].2);
        assert!(app.invoke_dispatch(escape()));
        assert!(!app.get_page_ready());
        // Choose, then take: on Enter the first time, on the button the next.
        app.invoke_page_tile_clicked(last as i32);
        zyme_app::testing::assert_fits_at_minimum(&app);
        let enter_takes = !by_enter;
        if enter_takes {
            assert!(app.invoke_dispatch(enter()));
        } else {
            app.invoke_page_confirmed();
        }
        assert!(!app.get_page_open(), "the page goes with Searcher");
        let taken = studio.borrow().dealt().expect("a card in hand");
        assert_eq!(taken.name(), findable[last].name);
        assert_eq!(app.get_card_name(), findable[last].name, "the card taken is this round's");
        if enter_takes {
            by_enter = true;
        } else {
            by_button = true;
        }
        if by_enter && by_button {
            return;
        }
    }
    panic!("Searcher wasn't dealt twice: enter {by_enter}, button {by_button}");
}

/// Searcher with nothing left to take: the page says so, with no cards or
/// foot, and the deck ends the round, as Zyme Draw's empty round.
#[test]
fn searcher_s_page_says_when_the_deck_is_empty() {
    use zyme_deck::deck::{Line, Session};
    for seed in 0..20 {
        let (app, studio, _scratch) = table(seed, &format!("searcher-empty-{seed}"));
        let work = {
            let mut s = studio.borrow_mut();
            s.session = Session::new(&[Line { id: "searcher".to_owned(), copies: 1 }], seed);
            s.start()
        };
        perform(&app, &studio, work);
        show(&app, &studio.borrow());
        if !until_searcher(&app, &studio) {
            continue;
        }
        assert_eq!(app.get_page_title(), "Searcher");
        assert_eq!(app.get_page_hint(), "The deck is empty.");
        assert_eq!(app.get_page_cards().row_count(), 0);
        assert!(!app.get_page_glance_shown());
        assert_eq!(
            app.get_controls().row_data(0).map(|row| row.label.to_string()).as_deref(),
            Some("The deck was empty, so this round changes nothing. Draw to end it.")
        );
        assert!(app.get_deck_enabled(), "the deck ends the round");
        zyme_app::testing::assert_fits_at_minimum(&app);
        assert!(app.invoke_dispatch(enter()), "Enter is the deck's");
        assert_ne!(studio.borrow().dealt().map(|card| card.id), Some("searcher"));
        return;
    }
    panic!("Searcher was never dealt from a deck of one");
}

/// Shift+R, as the window hands it to the dispatcher: Shift held as the
/// canvas keeps it, then the letter.
fn shift_r(app: &App, studio: &Rc<RefCell<Studio>>) -> bool {
    studio.borrow_mut().canvas.shift.set(true);
    let taken = app.invoke_dispatch(KeyPress { text: "R".into(), ..KeyPress::default() });
    studio.borrow_mut().canvas.shift.set(false);
    taken
}

/// Done when ([430], G-39): Shift+R mid-round lets the piece go and deals
/// the same deck again at the opening grid, with no confirm; plain R stays
/// Restore. It works from a round, the opening grid and the Plinth, never
/// on the opening page.
#[test]
fn shift_r_deals_the_same_deck_again_at_the_opening_grid() {
    let (app, studio, _scratch) = table(8, "restart");
    let deck: Vec<Line> = studio.borrow().session.spec().to_vec();
    let folder = || studio.borrow().io.as_ref().and_then(|io| io.input()).map(|input| input.folder);
    let input = folder();
    step(&app);
    assert_eq!(app.get_phase_title(), "PLACEMENT");
    app.invoke_dispatch(KeyPress { text: "r".into(), ..KeyPress::default() });
    assert_eq!(app.get_phase_title(), "PLACEMENT", "plain R is Restore, never Restart");
    // On into the rounds, the piece marked.
    for _ in 0..4 {
        work(&app, &studio);
        step(&app);
    }
    assert!(!studio.borrow().states().is_empty(), "a commit was kept");
    assert!(shift_r(&app, &studio), "Shift+R is taken");
    let check = |app: &App| {
        assert!(app.get_grid_open());
        // The draw goes on through the folder, so the grid may hold fewer.
        assert!((1..=24).contains(&app.get_tiles().row_count()));
        assert_eq!(app.get_phase_title(), "THE OPENING");
        let s = studio.borrow();
        assert!(s.dealt().is_none() && s.states().is_empty());
        assert_eq!(s.session.spec(), deck.as_slice(), "the same deck");
        assert_eq!(s.session.rounds_dealt(), 0);
        assert_eq!(s.canvas.piece.doc.layers.len(), 1, "the piece let go: the ground alone");
    };
    check(&app);
    assert_eq!(folder(), input, "the folders stay");
    // From the opening grid itself, with a pick taken.
    app.invoke_tile_clicked(2);
    assert!(shift_r(&app, &studio));
    check(&app);
    assert!(app.get_tiles().iter().all(|tile| tile.badge.is_empty()), "a fresh grid");
    // From the Plinth.
    finish(&app, &studio);
    assert!(shift_r(&app, &studio));
    check(&app);
    // Never on the opening page.
    app.invoke_back_to_setup();
    assert!(!shift_r(&app, &studio));
    assert!(app.get_opening());
}

/// [430]: Shift+R while work is under way cuts none of it short and lets
/// none of it land in the new session: the export runs on to its end and
/// is written whole, and a read's (or a cutout's) late answer is dropped.
#[test]
fn shift_r_lets_work_under_way_finish_and_drops_its_answer() {
    let (app, studio, scratch) = table(12, "restart-work");
    // The pictures taken at the opening, being read: asked for, not done.
    app.invoke_tile_clicked(0);
    app.invoke_tile_clicked(1);
    let reading = studio.borrow_mut().confirm_grid();
    assert!(matches!(reading, Some(Work::Pictures { .. })) && studio.borrow().reading());
    let thumbs = studio.borrow_mut().restart_pressed();
    if let Some(late) = reading.map(Work::run) {
        studio.borrow_mut().finish(late);
    }
    {
        let s = studio.borrow();
        assert!(!s.reading() && s.grid.is_some(), "the new opening grid, untouched by the late read");
        assert_eq!(s.canvas.piece.doc.layers.len(), 1);
    }
    perform(&app, &studio, thumbs);
    show(&app, &studio.borrow());
    // Played to the Coda, the export asked for and not yet done.
    let mut export = None;
    for _ in 0..300 {
        work(&app, &studio);
        let asked = if app.get_deck_enabled() {
            studio.borrow_mut().draw_pressed()
        } else if studio.borrow().session.phase() == zyme_deck::deck::Phase::CodaChoice {
            studio.borrow_mut().primary()
        } else {
            if !step(&app) {
                break;
            }
            continue;
        };
        match asked {
            Some(job @ Work::Export { .. }) => {
                export = Some(job);
                break;
            }
            other => perform(&app, &studio, other),
        }
        show(&app, &studio.borrow());
    }
    let export = export.expect("the Coda asked for the export");
    show(&app, &studio.borrow());
    assert!(app.get_plinth_open());
    assert!(shift_r(&app, &studio), "Shift+R during the write");
    assert!(app.get_grid_open() && !app.get_plinth_open());
    // The worker finishes: the piece is written whole, and its answer
    // lands nowhere.
    let done = export.run();
    studio.borrow_mut().finish(done);
    show(&app, &studio.borrow());
    let written: Vec<PathBuf> =
        std::fs::read_dir(scratch.output()).expect("output").map(|entry| entry.expect("entry").path()).collect();
    assert_eq!(written.len(), 1, "the write in progress was kept");
    assert_eq!(image::open(&written[0]).map(|png| (png.width(), png.height())).ok(), Some(SIZE));
    assert!(studio.borrow().exported.is_none(), "nothing of it in the new session");
    assert_eq!(app.get_saved_path(), "");
    assert!(app.get_grid_open());
}

/// [430], G-41: X swaps Erase and Restore, and does nothing from Arrange.
#[test]
fn x_swaps_erase_and_restore() {
    let (app, _studio, _scratch) = table(5, "swap");
    step(&app);
    let mode = |app: &App| app.get_controls().iter().find(|row| row.kind == 2).map(|row| row.chosen);
    let press = |app: &App, text: &str| app.invoke_dispatch(KeyPress { text: text.into(), ..KeyPress::default() });
    assert_eq!(mode(&app), Some(0), "Arrange");
    assert!(press(&app, "x"));
    assert_eq!(mode(&app), Some(0), "X from Arrange does nothing");
    press(&app, "e");
    assert_eq!(mode(&app), Some(1), "Erase");
    press(&app, "x");
    assert_eq!(mode(&app), Some(2), "Restore");
    press(&app, "X");
    assert_eq!(mode(&app), Some(1), "Erase again");
}

/// [430], G-42: Esc drops the selection (Move's handles put away, Move
/// taking no press) and never ends anything; with nothing selected it
/// isn't taken. W takes Move up again. A grid's Esc still puts its picks
/// back, and a page's its choice (`searcher_s_page_chooses_puts_back_and_takes`).
#[test]
fn esc_deselects_and_never_ends_anything() {
    let (app, studio, _scratch) = table(5, "deselect");
    app.invoke_tile_clicked(0);
    assert!(app.invoke_dispatch(escape()), "a grid's Esc");
    assert!(app.get_tiles().iter().all(|tile| tile.badge.is_empty()), "the picks put back");
    assert!(app.get_grid_open(), "the grid stays");
    step(&app);
    assert_eq!(app.get_phase_title(), "PLACEMENT");
    assert!(studio.borrow().selected(), "the picture's handles show");
    assert!(app.global::<CanvasState>().get_grips());
    assert!(app.invoke_dispatch(escape()), "Esc deselects");
    {
        let s = studio.borrow();
        assert!(!s.selected() && s.tool().is_none(), "Move put down");
    }
    assert!(!app.global::<CanvasState>().get_grips(), "no handles");
    assert_eq!(app.get_phase_title(), "PLACEMENT", "nothing ended");
    assert!(app.get_deck_enabled(), "the deck still commits the placement");
    assert!(!app.invoke_dispatch(escape()), "nothing more to drop");
    app.invoke_dispatch(KeyPress { text: "w".into(), ..KeyPress::default() });
    assert!(studio.borrow().selected(), "W takes Move up again");
}

/// The placed pictures' rows on the layers list: name, loaded.
fn placed_rows(app: &App) -> Vec<(String, bool)> {
    app.get_placed().iter().map(|row| (row.name.to_string(), row.loaded)).collect()
}

/// Each layer's name and the centre of its pixels on the canvas, bottom
/// first.
fn centres(studio: &Rc<RefCell<Studio>>) -> Vec<(String, (i32, i32))> {
    let s = studio.borrow();
    s.canvas
        .piece
        .doc
        .layers
        .iter()
        .map(|layer| {
            let (width, height) = layer.pixels().dimensions();
            (layer.props.name.clone(), (layer.props.x + width as i32 / 2, layer.props.y + height as i32 / 2))
        })
        .collect()
}

/// Whether layer `index`'s mask has been painted anywhere.
fn painted(studio: &Rc<RefCell<Studio>>, index: usize) -> bool {
    let s = studio.borrow();
    let mask = s.canvas.piece.doc.layers[index].mask.as_ref().expect("a placed picture's mask");
    mask.pixels().pixels().any(|grey| grey[0] < 255)
}

/// [428], G-17, G-20: two pictures placed land centred as a pair, 108
/// master pixels apart (Zyme Draw's 36 working pixels, −54 and +54), and
/// the placement lists them topmost first, their file names alone while
/// they're read; "Drag to reorder the stack." goes over two, and a row
/// dropped on another restacks them, the one being arranged kept.
#[test]
fn two_placed_pictures_are_listed_and_restack_by_drag() {
    let (app, studio, _scratch) = table(5, "layers");
    app.invoke_tile_clicked(0);
    app.invoke_tile_clicked(1);
    app.invoke_tile_clicked(1);
    let work = studio.borrow_mut().confirm_grid();
    show(&app, &studio.borrow());
    let reading = placed_rows(&app);
    assert_eq!(reading.len(), 2, "the names while they're read");
    assert!(reading.iter().all(|(name, loaded)| name.ends_with(".png") && !loaded), "{reading:?}");
    assert!(!app.get_reorder());
    perform(&app, &studio, work);
    show(&app, &studio.borrow());
    let rows = placed_rows(&app);
    assert!(rows.iter().all(|(_, loaded)| *loaded) && app.get_reorder(), "{rows:?}");
    let stack = centres(&studio);
    assert_eq!(stack.len(), 3, "the ground and the two");
    let (centre_x, centre_y) = (SIZE.0 as i32 / 2, SIZE.1 as i32 / 2);
    assert_eq!(stack[1].1, (centre_x - 54, centre_y - 54), "the first down a step from centre");
    assert_eq!(stack[2].1, (centre_x + 54, centre_y + 54), "the second, up");
    // Topmost first, by file name ("picture-03.png" for "picture-03").
    let names: Vec<String> = rows.iter().map(|(name, _)| name.trim_end_matches(".png").to_owned()).collect();
    assert_eq!(names, [stack[2].0.clone(), stack[1].0.clone()]);
    assert_eq!(studio.borrow().canvas.piece.current(), Some(2), "the top one is arranged");
    // The top row dragged onto the one under it: it goes under.
    app.invoke_reorder_layer(0, 1);
    let restacked = centres(&studio);
    assert_eq!((restacked[1].0.as_str(), restacked[2].0.as_str()), (stack[2].0.as_str(), stack[1].0.as_str()));
    let names: Vec<String> =
        placed_rows(&app).into_iter().map(|(name, _)| name.trim_end_matches(".png").to_owned()).collect();
    assert_eq!(names, [stack[1].0.clone(), stack[2].0.clone()], "the list follows");
    assert_eq!(studio.borrow().canvas.piece.current(), Some(1), "still the one arranged");
    // Undo puts the stack back, and the list with it.
    app.invoke_undo(false);
    assert_eq!(centres(&studio)[2].0, stack[2].0);
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
    zyme_app::testing::assert_fits_at_minimum(&app);
}

/// [428], G-18: one press picks either placed picture, the topmost under
/// it by its bounds, and the same press drags it, as Fabric's does; a
/// press off both drops the selection and moves nothing, and the next on
/// a picture picks it again.
#[test]
fn one_click_picks_either_picture() {
    let (app, studio, _scratch) = table(5, "pick");
    place_both(&app);
    assert_eq!(app.get_phase_title(), "PLACEMENT");
    // 1560 × 1950 each, at −54 and +54: the lower one's top left and the
    // upper one's bottom right are their own.
    let (lower, upper) = ((420.0, 520.0), (1980.0, 2480.0));
    let click = |at: (f32, f32)| {
        drag(&mut studio.borrow_mut(), at, std::iter::empty());
    };
    click(lower);
    assert_eq!(studio.borrow().canvas.piece.current(), Some(1), "the lower one, picked");
    assert!(studio.borrow().selected());
    click(upper);
    assert_eq!(studio.borrow().canvas.piece.current(), Some(2), "the upper one");
    // A press on the lower one drags it.
    let before = centres(&studio);
    drag(&mut studio.borrow_mut(), lower, [(470.0, 520.0)].into_iter());
    let after = centres(&studio);
    assert_eq!(studio.borrow().canvas.piece.current(), Some(1));
    assert_eq!(after[1].1.0 - before[1].1.0, 50, "dragged by the press that picked it");
    assert_eq!(after[2], before[2], "the other stays");
    // Off both: deselected, nothing moved.
    drag(&mut studio.borrow_mut(), (60.0, 60.0), [(300.0, 300.0)].into_iter());
    assert!(!studio.borrow().selected(), "the selection dropped");
    assert_eq!(centres(&studio), after, "nothing moved");
    click(upper);
    assert!(studio.borrow().selected(), "picked again by one press");
    assert_eq!(studio.borrow().canvas.piece.current(), Some(2));
}

/// An arranging key through the window's dispatcher, Shift held if
/// `shift`: true if it was taken.
fn arrange_key(app: &App, studio: &Rc<RefCell<Studio>>, text: &str, shift: bool) -> bool {
    studio.borrow_mut().canvas.shift.set(shift);
    let taken = app.invoke_dispatch(KeyPress { text: text.into(), ..KeyPress::default() });
    studio.borrow_mut().canvas.shift.set(false);
    taken
}

fn arrow(key: slint::platform::Key) -> String {
    char::from(key).to_string()
}

/// Layer `index`'s rectangle on the canvas: its corner and size.
fn rect_of(studio: &Rc<RefCell<Studio>>, index: usize) -> (i32, i32, u32, u32) {
    let s = studio.borrow();
    let layer = &s.canvas.piece.doc.layers[index];
    (layer.props.x, layer.props.y, layer.pixels().width(), layer.pixels().height())
}

/// [431], G-40, `sessionBindings.js`'s `arrangeBindings`: with a picture
/// arrangeable the arrows nudge it 1 of Zyme Draw's working pixels (3 on
/// the master), 10 with Shift (30); `,` and `.` turn it 1° anticlockwise
/// and clockwise (15° with Shift) about its centre; `-` and `=` scale it
/// by 0.98 and 1.02 (0.9 and 1.1 with Shift). The other picture stays;
/// Mod with them is not theirs.
#[test]
fn the_arranging_keys_nudge_turn_and_scale_the_picture() {
    use slint::platform::Key;
    let (app, studio, _scratch) = table(5, "arranging");
    place_both(&app);
    assert_eq!(studio.borrow().canvas.piece.current(), Some(2), "the upper one is being arranged");
    let (x, y, width, height) = rect_of(&studio, 2);
    let lower = rect_of(&studio, 1);
    assert!(arrange_key(&app, &studio, &arrow(Key::RightArrow), false));
    assert_eq!(rect_of(&studio, 2), (x + 3, y, width, height), "1 working pixel, 3 on the master");
    assert!(arrange_key(&app, &studio, &arrow(Key::DownArrow), true));
    assert!(arrange_key(&app, &studio, &arrow(Key::LeftArrow), false));
    assert!(arrange_key(&app, &studio, &arrow(Key::UpArrow), false));
    assert_eq!(rect_of(&studio, 2), (x, y + 27, width, height), "10 with Shift");
    assert_eq!(rect_of(&studio, 1), lower, "the other stays");
    let command = KeyPress { text: arrow(Key::LeftArrow).into(), command: true, ..KeyPress::default() };
    assert!(!app.invoke_dispatch(command), "never with Mod");

    // Scale: 2% up, about the centre; 10% down with Shift.
    assert!(arrange_key(&app, &studio, "=", false));
    let (_, _, up, _) = rect_of(&studio, 2);
    assert!((1590..=1593).contains(&up), "2% up: {up}");
    assert!(arrange_key(&app, &studio, "_", true), "Shift's character is the same key");
    let (_, _, down, _) = rect_of(&studio, 2);
    assert!((1430..=1434).contains(&down), "× 0.9: {down}");
    assert!(arrange_key(&app, &studio, "+", true));
    assert!(arrange_key(&app, &studio, "-", false));

    // Turn: clockwise on screen with `.`, back with `,`.
    let start = studio.borrow().canvas.quad().expect("the corners");
    let centre = zyme_canvas::transform::centre(&start);
    assert!(arrange_key(&app, &studio, ">", true));
    let turned = studio.borrow().canvas.quad().expect("the corners");
    assert!(turned[0].0 > start[0].0 && turned[0].1 < start[0].1, "15° clockwise: {start:?} → {turned:?}");
    let now = zyme_canvas::transform::centre(&turned);
    assert!((now.0 - centre.0).abs() < 1.0 && (now.1 - centre.1).abs() < 1.0, "about the centre");
    assert!(arrange_key(&app, &studio, ",", true));
    assert!(arrange_key(&app, &studio, ".", false));
    assert!(arrange_key(&app, &studio, "<", false));
    let back = studio.borrow().canvas.quad().expect("the corners");
    for (a, b) in back.iter().zip(start) {
        assert!((a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5, "turned back: {back:?} against {start:?}");
    }
    assert_eq!(rect_of(&studio, 1), lower, "the other still stays");
}

/// [431]: the keys are Arrange's, as Zyme Draw's are only while the mask
/// brush is on Arrange: with Erase in hand they aren't taken and nothing
/// moves; W takes them back. With nothing picked (Esc), they reach the
/// topmost placed picture, as Zyme Draw's fall back to the topmost
/// object, and its handles stay away; a picture picked takes them.
#[test]
fn the_arranging_keys_are_arrange_s_and_reach_the_topmost_with_none_picked() {
    use slint::platform::Key;
    let (app, studio, _scratch) = table(5, "arranging-when");
    place_both(&app);
    let (upper, lower) = (rect_of(&studio, 2), rect_of(&studio, 1));
    app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
    for key in [arrow(Key::RightArrow), ".".to_owned(), "=".to_owned()] {
        assert!(!arrange_key(&app, &studio, &key, false), "{key:?} with the brush in hand");
    }
    assert_eq!((rect_of(&studio, 2), rect_of(&studio, 1)), (upper, lower), "nothing moved");
    app.invoke_dispatch(KeyPress { text: "w".into(), ..KeyPress::default() });
    assert!(arrange_key(&app, &studio, &arrow(Key::RightArrow), false));
    assert_eq!(rect_of(&studio, 2).0, upper.0 + 3);

    // The lower one picked takes them.
    drag(&mut studio.borrow_mut(), (420.0, 520.0), std::iter::empty());
    assert_eq!(studio.borrow().canvas.piece.current(), Some(1));
    assert!(arrange_key(&app, &studio, &arrow(Key::LeftArrow), true));
    assert_eq!(rect_of(&studio, 1).0, lower.0 - 30);
    // None picked: the topmost, its handles still away.
    assert!(app.invoke_dispatch(escape()));
    assert!(!studio.borrow().selected());
    assert!(arrange_key(&app, &studio, &arrow(Key::DownArrow), false));
    assert_eq!(rect_of(&studio, 2), (upper.0 + 3, upper.1 + 3, upper.2, upper.3), "the topmost");
    assert_eq!(rect_of(&studio, 1).0, lower.0 - 30, "not the one last picked");
    assert!(!studio.borrow().selected(), "its handles stay away");
}

/// [431]: each press is one undo step, as a dragged move is (Zyme Draw's
/// undo reaches strokes only; Deck's takes moves and transforms, so a key
/// beside a drag undoes as the drag does): Ctrl+Z takes back the key's
/// nudge, then the drag, then a turn before it, one each.
#[test]
fn each_arranging_key_is_one_undo_step() {
    use slint::platform::Key;
    let (app, studio, _scratch) = table(5, "arranging-undo");
    place_both(&app);
    let before = rect_of(&studio, 2);
    assert!(arrange_key(&app, &studio, ".", true));
    let turned = rect_of(&studio, 2);
    drag(&mut studio.borrow_mut(), (1980.0, 2480.0), [(2030.0, 2480.0)].into_iter());
    let dragged = rect_of(&studio, 2);
    assert_eq!(dragged.0, turned.0 + 50);
    assert!(arrange_key(&app, &studio, &arrow(Key::RightArrow), false));
    assert!(arrange_key(&app, &studio, &arrow(Key::RightArrow), false));
    let undo = || app.invoke_undo(false);
    undo();
    assert_eq!(rect_of(&studio, 2).0, dragged.0 + 3, "one press");
    undo();
    assert_eq!(rect_of(&studio, 2), dragged, "the other");
    undo();
    assert_eq!(rect_of(&studio, 2), turned, "the drag");
    undo();
    assert_eq!(rect_of(&studio, 2), before, "the turn");
    app.invoke_undo(true);
    assert_eq!(rect_of(&studio, 2), turned, "and redone");
}

/// [428], G-19: the mask brush paints the topmost placed picture its
/// circle touches, for the whole stroke, whichever was picked last; a
/// stroke begun on empty canvas goes to the first picture it reaches, and
/// one that reaches none paints nothing.
#[test]
fn the_mask_brush_paints_the_picture_under_it() {
    let (app, studio, _scratch) = table(5, "under");
    place_both(&app);
    assert_eq!(studio.borrow().canvas.piece.current(), Some(2), "the upper one is current");
    app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
    // Over the lower one's uncovered part.
    drag(&mut studio.borrow_mut(), (420.0, 520.0), [(440.0, 560.0), (460.0, 600.0)].into_iter());
    assert!(painted(&studio, 1), "the lower one's mask changed");
    assert!(!painted(&studio, 2), "not the other's");
    app.invoke_undo(false);
    assert!(!painted(&studio, 1));
    // Begun off both, below and right: the upper one is reached first and
    // keeps the stroke over where both lie.
    let path = [(2300.0, 2800.0), (2000.0, 2450.0), (1700.0, 2000.0), (1500.0, 1600.0)];
    drag(&mut studio.borrow_mut(), (2390.0, 2990.0), path.into_iter());
    assert!(painted(&studio, 2), "the first one reached");
    assert!(!painted(&studio, 1), "the whole stroke is its");
    app.invoke_undo(false);
    // Off both all the way: nothing.
    drag(&mut studio.borrow_mut(), (20.0, 20.0), [(60.0, 40.0), (100.0, 30.0)].into_iter());
    assert!(!painted(&studio, 1) && !painted(&studio, 2));
}

/// [442]: S is Soften, the mask brush's fourth mode, as Zyme Draw's: a
/// stroke along an erased edge feathers it (`brushCore.js`'s `soften`,
/// the canvas's `soften`, held to the JS maths there), the panel says
/// `brush.soften`'s words, X does nothing from it, it undoes as a stroke
/// does, and E puts the Brush back to laying its grey.
#[test]
fn s_softens_an_erased_edge() {
    let (app, studio, _scratch) = table(5, "soften");
    place_both(&app);
    app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
    drag(&mut studio.borrow_mut(), (420.0, 520.0), [(440.0, 560.0), (460.0, 600.0)].into_iter());
    let mask = |studio: &Rc<RefCell<Studio>>| {
        let s = studio.borrow();
        s.canvas.piece.doc.layers[1].mask.as_ref().map(|mask| mask.pixels().clone()).expect("a placed picture's mask")
    };
    let between = |mask: &image::GrayImage| mask.pixels().filter(|grey| (1..255).contains(&grey[0])).count();
    let erased = mask(&studio);
    app.invoke_dispatch(KeyPress { text: "s".into(), ..KeyPress::default() });
    assert!(studio.borrow().canvas.soften, "S softens");
    let hints: Vec<String> = app.get_controls().iter().map(|row| row.label.to_string()).collect();
    assert!(hints.iter().any(|hint| hint.contains("Paint along an erased edge to feather it.")), "{hints:?}");
    let chosen = app.get_controls().iter().find(|row| row.kind == 2).map(|row| row.chosen);
    assert_eq!(chosen, Some(3), "Soften, fourth");
    app.invoke_dispatch(KeyPress { text: "x".into(), ..KeyPress::default() });
    assert!(studio.borrow().canvas.soften, "X does nothing from Soften");
    // Across the erased stroke.
    drag(&mut studio.borrow_mut(), (380.0, 600.0), [(440.0, 560.0), (500.0, 520.0)].into_iter());
    let softened = mask(&studio);
    assert!(softened != erased, "the mask changed");
    assert!(between(&softened) > between(&erased), "the edge feathered");
    app.invoke_undo(false);
    assert!(mask(&studio) == erased, "one stroke, undone");
    app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
    assert!(!studio.borrow().canvas.soften, "E lays the grey again");
}

/// A card's own key that Zyme Draw's Keys sheet leaves out (Gwarp's G,
/// Rack's F, `Hotkey::sheet`) isn't held to Deck's ([438]); every other key
/// the dispatcher takes is.
fn on_zyme_draw_s_sheet(command: Command, studio: &Studio) -> bool {
    let Command::Hotkey(name) = command else { return true };
    studio.hotkeys().iter().any(|key| key.name == name && key.sheet)
}

/// The label the Keys sheet gives a key the dispatcher takes.
fn sheet_label(press: &canvas_keys::KeyPress) -> String {
    use slint::platform::Key;
    let command = canvas_keys::MOD;
    if press.is(Key::Return) {
        return "Enter".to_owned();
    }
    if press.is(Key::Escape) {
        return "Esc".to_owned();
    }
    if press.is(Key::Control) {
        return format!("{command} + drag");
    }
    // Arranging's keys share a row, as X and H do, and 0 shares Ctrl +
    // scroll's, so the sheet fits the window ([431]).
    if [Key::LeftArrow, Key::RightArrow, Key::UpArrow, Key::DownArrow].into_iter().any(|key| press.is(key)) {
        return "Arrows  , .  - =".to_owned();
    }
    match press.text.as_str() {
        "," | "." | "<" | ">" | "-" | "=" | "_" | "+" => "Arrows  , .  - =".to_owned(),
        "x" | "X" | "h" | "H" => "X  H".to_owned(),
        // N shares a grid's Enter's row ([329]).
        "n" | "N" => "Enter  N".to_owned(),
        "0" => format!("{command} + scroll  0"),
        " " => "Hold Space + drag".to_owned(),
        "[" | "]" | "{" | "}" => "[ ]".to_owned(),
        "z" | "Z" if press.command => format!("{command}+Z"),
        "r" | "R" if press.shift => "Shift+R".to_owned(),
        // The four modes share a row, so the sheet fits the window.
        "w" | "W" | "e" | "E" | "r" | "R" | "s" | "S" => "W  E  R  S".to_owned(),
        text => text.to_uppercase(),
    }
}

/// Done when ([430], G-28): the Keys sheet lists every key Deck binds, held
/// against the dispatch table: every key the dispatcher takes, in each
/// state of a session, is on the sheet, and every key on the sheet is
/// taken somewhere (zoom is the wheel's, not a key's). Its sections are
/// `uiText.json`'s, in Zyme Draw's order.
#[test]
fn the_keys_sheet_lists_every_key_deck_binds() {
    use slint::platform::Key;
    let listed: Vec<(String, String)> = sheet();
    let titles: Vec<&str> = listed.iter().filter(|(keys, _)| keys.is_empty()).map(|(_, what)| what.as_str()).collect();
    assert_eq!(titles, ["BRUSH IN HAND", "ARRANGING", "ON CERTAIN CARDS", "AT THE CODA"]);
    let keys: HashSet<String> =
        listed.iter().filter(|(keys, _)| !keys.is_empty()).map(|(keys, _)| keys.clone()).collect();
    let named = [
        Key::Return,
        Key::Escape,
        Key::Control,
        Key::Tab,
        Key::Backspace,
        Key::Delete,
        Key::LeftArrow,
        Key::RightArrow,
        Key::UpArrow,
        Key::DownArrow,
    ];
    let texts: Vec<String> = (0x20u8..0x7f)
        .map(|byte| char::from(byte).to_string())
        .chain(named.map(|key| char::from(key).to_string()))
        .collect();
    let mut presses: Vec<canvas_keys::KeyPress> = Vec::new();
    for text in &texts {
        for (shift, command) in [(false, false), (true, false), (false, true), (true, true)] {
            presses.push(canvas_keys::KeyPress {
                text: text.clone(),
                command,
                shift,
                alt: false,
                repeat: false,
                typing: false,
            });
        }
    }
    let mut taken: HashSet<String> = HashSet::new();
    let mut try_all = |studio: &Studio, sheet_open: bool, state: &str| {
        for press in &presses {
            let Some(command) = dispatch(press, studio, sheet_open) else { continue };
            if command == Command::Swallow || !on_zyme_draw_s_sheet(command, studio) {
                continue;
            }
            let label = sheet_label(press);
            assert!(keys.contains(&label), "{state}: {:?} ({command:?}) is bound but not on the sheet", press.text);
            taken.insert(label);
        }
    };
    let (app, studio, _scratch) = table(5, "keys-table");
    try_all(&studio.borrow(), false, "the opening grid");
    try_all(&studio.borrow(), true, "the sheet open");
    step(&app);
    try_all(&studio.borrow(), false, "a placement, arranging");
    app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
    try_all(&studio.borrow(), false, "a placement, erasing");
    // A card's grid, a page, a round: as each comes.
    for _ in 0..200 {
        try_all(&studio.borrow(), false, "a round");
        work(&app, &studio);
        if !step(&app) {
            break;
        }
    }
    assert!(app.get_plinth_open());
    try_all(&studio.borrow(), false, "the Plinth");
    // The deck overlay ([429]), and a face seen larger over it: Esc only.
    studio.borrow_mut().open_deck();
    try_all(&studio.borrow(), false, "the deck overlay");
    studio.borrow_mut().zoom(zyme_deck::studio::Zoom::Spent(0));
    assert!(studio.borrow().zoomed().is_some());
    try_all(&studio.borrow(), false, "a face seen larger");
    // Bruise's round ([328]), whichever cards the house deck's seed deals
    // before its Coda: its brush in hand, its keys the brush's grammar.
    let (bruise, bruising, _bruise_scratch) = table_of(&[("bruise", 1)], 328, "keys-bruise");
    place_both(&bruise);
    bruise.invoke_deck_pressed();
    assert_eq!(bruising.borrow().dealt().map(|card| card.id), Some("bruise"));
    try_all(&bruising.borrow(), false, "Bruise in hand");
    // Steep's ([329]): its colour control's N.
    let (steep, steeping, _steep_scratch) = table_of(&[("steep", 1)], 329, "keys-steep");
    place_both(&steep);
    steep.invoke_deck_pressed();
    assert_eq!(steeping.borrow().dealt().map(|card| card.id), Some("steep"));
    try_all(&steeping.borrow(), false, "Steep in hand");
    let mut unbound: Vec<&String> =
        keys.iter().filter(|key| !taken.contains(*key) && !key.ends_with("scroll")).collect();
    unbound.sort();
    assert!(unbound.is_empty(), "on the sheet but never taken: {unbound:?}");
}

/// [430], G-28: the header's `keys` opens the sheet; it's modal (Enter
/// doesn't draw behind it), Esc closes it, and nothing of it is cut off at
/// the window's minimum size.
#[test]
fn the_keys_sheet_opens_is_modal_and_fits() {
    let (app, _studio, _scratch) = table(5, "keys-sheet");
    step(&app);
    assert!(app.get_deck_enabled());
    assert!(app.get_key_rows().row_count() > 10);
    app.set_keys_open(true);
    zyme_app::testing::assert_fits_at_minimum(&app);
    let deals = app.get_deals();
    assert!(app.invoke_dispatch(enter()), "taken");
    assert_eq!(app.get_deals(), deals, "and nothing drawn behind the sheet");
    assert!(app.get_keys_open());
    assert!(app.invoke_dispatch(escape()));
    assert!(!app.get_keys_open(), "Esc closes it");
    assert_eq!(app.get_phase_title(), "PLACEMENT");
}

/// [430], G-7: the controls Zyme Draw titles name themselves on hover with
/// their key, so the standing key line under the deck is gone: Size and
/// Softness, a card's grid's confirm, Start a new composition.
#[test]
fn controls_are_named_on_hover() {
    let (app, studio, _scratch) = table(5, "hover");
    assert_eq!(app.get_grid_confirm_tip(), "", "the opening's confirm is click-only");
    step(&app);
    app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
    let tips: Vec<(String, String)> = app
        .get_controls()
        .iter()
        .filter(|row| row.kind == 1)
        .map(|row| (row.label.to_string(), row.tip.to_string()))
        .collect();
    assert!(tips.contains(&("Size".to_owned(), "[ and ] — or Shift+drag on the canvas".to_owned())), "{tips:?}");
    assert!(tips.contains(&("Softness".to_owned(), "0% is the plain soft brush; higher is all feather".to_owned())));
    assert!(tips.contains(&("Strength".to_owned(), String::new())), "Strength has none, as Zyme Draw's");
    assert_eq!(app.get_deck_action(), "Commit this round and draw");
    let mut grid_seen = false;
    for _ in 0..200 {
        if app.get_grid_open() && studio.borrow().dealt().is_some() {
            assert_eq!(app.get_grid_confirm_tip(), "Enter");
            grid_seen = true;
        }
        work(&app, &studio);
        if !step(&app) {
            break;
        }
    }
    assert!(grid_seen, "a card's grid came");
    assert_eq!(app.get_primary(), "Start a new composition");
    assert_eq!(app.get_primary_tip(), "Enter");
}

/// Steps on until the Stash Return's notice is up, or the session ends:
/// true if it came.
fn until_stash(app: &App, studio: &Rc<RefCell<Studio>>) -> bool {
    use zyme_deck::deck::Phase;
    for _ in 0..200 {
        if studio.borrow().session.phase() == Phase::StashReturnNotice {
            return true;
        }
        if !step(app) {
            return false;
        }
    }
    false
}

/// Done when ([426], G-15, G-16): drawing the Stash Return covers the
/// canvas with Zyme Draw's page, the stashed picture whole on it, and
/// "Bring it in" there, click-only; the panel lays the card face up with
/// its name and the notice, no dock. Bring it in starts the placement,
/// whose Hue and Saturation change the returning picture live and are
/// what the commit keeps.
#[test]
fn the_stash_returns_on_its_page_with_its_tone() {
    for seed in 0..40 {
        let (app, studio, _scratch) = table(seed, &format!("stash-{seed}"));
        if !until_stash(&app, &studio) {
            continue;
        }
        // The page: Zyme Draw's words, the picture whole, the one button.
        assert!(app.get_page_open() && app.get_page_whole());
        assert_eq!(app.get_page_title(), "THE STASH RETURNS");
        assert_eq!(
            app.get_page_hint(),
            "This is the image you stashed at the opening. Compare it with the piece as it now stands, then bring it in and place it."
        );
        assert_eq!(app.get_page_foot(), "It joins the piece either way; it can't be stashed again.");
        assert_eq!(app.get_page_confirm(), "Bring it in");
        assert!(app.get_page_ready(), "nothing to choose: always ready");
        assert_eq!(app.get_page_cards().row_count(), 0);
        assert!(!app.get_page_glance_shown());
        let size = app.get_page_picture().size();
        assert!(size.width > 0 && size.height > 0, "the stashed picture, read");
        // The panel: the card face up, its name, the notice; no dock and
        // no button of its own.
        assert_eq!(app.get_phase_title(), "THE STASH RETURNS");
        assert!(app.get_panel_card_shown() && !app.get_dock_shown() && !app.get_deck_enabled());
        assert_eq!(app.get_card_name(), "Stash Return");
        assert_eq!(
            lines(&app),
            [
                "The Stash Return card has come up: the image you held back is ready to rejoin the piece. Bring it in when you're ready to place it."
            ]
        );
        assert_eq!(app.get_choices().row_count(), 0);
        assert!(app.get_primary().is_empty());
        zyme_app::testing::assert_fits_at_minimum(&app);
        // Click-only: Enter and Esc leave it where it is.
        app.invoke_dispatch(enter());
        app.invoke_dispatch(escape());
        assert!(app.get_page_open() && app.get_page_whole(), "Enter and Esc bring nothing in");

        // Bring it in: the placement, with the tone under the brush.
        app.invoke_page_confirmed();
        assert!(!app.get_page_open(), "the page goes");
        assert_eq!(app.get_phase_title(), "THE STASH RETURNS");
        assert!(app.get_dock_shown() && app.get_deck_enabled());
        let rows: Vec<(String, f32, f32, f32, String)> = app
            .get_controls()
            .iter()
            .filter(|row| row.kind == 1)
            .map(|row| (row.label.to_string(), row.value, row.minimum, row.maximum, row.unit.to_string()))
            .collect();
        assert_eq!(
            rows,
            [
                ("Hue".to_owned(), 0.0, -180.0, 180.0, "°".to_owned()),
                ("Saturation".to_owned(), 100.0, 0.0, 200.0, "%".to_owned())
            ]
        );
        app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
        zyme_app::testing::assert_fits_at_minimum(&app);
        let row = |label: &str| {
            app.get_controls().iter().position(|row| row.kind == 1 && row.label == label).expect("its slider") as i32
        };
        let before = zyme_format::flatten(&studio.borrow().canvas.piece.doc);
        for (label, value) in [("Hue", 120.0), ("Saturation", 40.0)] {
            let at = row(label);
            app.invoke_control_slid(at, value);
            app.invoke_control_released(at);
        }
        let filter = studio.borrow().canvas.piece.doc.layers.last().map(|layer| layer.props.filter);
        assert_eq!(filter.map(|f| (f.hue_rotate, f.saturate)), Some((120.0, 40.0)), "live on the stashed picture");
        let toned = zyme_format::flatten(&studio.borrow().canvas.piece.doc);
        assert!(toned != before, "the tone shows");
        // Committed: the flattened piece is what the tone made.
        app.invoke_deck_pressed();
        let s = studio.borrow();
        // The piece is one layer, under whatever the next card lays over
        // it as it begins (Steep's and Cure's washes, [329]).
        let layers = &s.canvas.piece.doc.layers;
        assert!(!layers.is_empty());
        assert!(layers[0].pixels() == &toned, "the tone is part of what commits");
        return;
    }
    panic!("the Stash Return was never drawn");
}

/// [430] with [426]: Shift+R on the stash's notice, its picture still being
/// read on the worker, deals the opening grid again, and the read's late
/// answer is dropped: no stash waits in the new session.
#[test]
fn shift_r_on_the_stash_s_notice_drops_the_read_under_way() {
    use zyme_deck::deck::Phase;
    for seed in 0..20 {
        let (app, studio, _scratch) = table(seed, &format!("restart-stash-{seed}"));
        let mut read = None;
        for _ in 0..200 {
            if app.get_deck_enabled() {
                let asked = studio.borrow_mut().draw_pressed();
                if studio.borrow().session.phase() == Phase::StashReturnNotice {
                    read = asked;
                    show(&app, &studio.borrow());
                    break;
                }
                perform(&app, &studio, asked);
                show(&app, &studio.borrow());
                continue;
            }
            work(&app, &studio);
            if !step(&app) {
                break;
            }
        }
        let Some(read) = read else { continue };
        assert!(matches!(read, Work::Pictures { .. }), "the stash is read on the worker");
        assert!(app.get_page_open(), "the stash's page is up");
        assert!(shift_r(&app, &studio), "Shift+R on the notice");
        assert!(app.get_grid_open() && !app.get_page_open());
        assert_eq!(app.get_phase_title(), "THE OPENING");
        studio.borrow_mut().finish(read.run());
        show(&app, &studio.borrow());
        let s = studio.borrow();
        assert!(s.page_view().is_none(), "no stash waits in the new session");
        assert_eq!(s.session.phase(), Phase::OpeningPick);
        assert!(s.grid.is_some() && !s.reading());
        return;
    }
    panic!("the Stash Return was never drawn");
}

/// Deck at the table as `table`, its session dealt from `spec` alone.
fn table_of(spec: &[(&str, u32)], seed: u64, name: &str) -> (App, Rc<RefCell<Studio>>, Scratch) {
    table_of_with(spec, seed, name, kit())
}

/// The same, the cards made with `kit`.
fn table_of_with(spec: &[(&str, u32)], seed: u64, name: &str, kit: Kit) -> (App, Rc<RefCell<Studio>>, Scratch) {
    use zyme_deck::deck::Session;
    let (app, studio, scratch) = table_with(seed, name, kit);
    let lines: Vec<Line> = spec.iter().map(|&(id, copies)| Line { id: id.to_owned(), copies }).collect();
    let work = {
        let mut s = studio.borrow_mut();
        s.session = Session::new(&lines, seed);
        s.start()
    };
    perform(&app, &studio, work);
    show(&app, &studio.borrow());
    (app, studio, scratch)
}

/// [328], [447]: a session with Bruise in the deck deals it with Zyme
/// Draw's controls, nothing cut off at the minimum size, its adjustment
/// over the piece fully masked out; a drag paints the mask in, a slider
/// moved after it changes what was painted, and the commit keeps what
/// shows.
#[test]
fn bruise_paints_its_shift_in_and_commits_it() {
    let (app, studio, _scratch) = table_of(&[("bruise", 1)], 328, "bruise");
    place_both(&app);
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().dealt().map(|card| card.id), Some("bruise"));
    let labels: Vec<String> = app.get_controls().iter().map(|row| row.label.to_string()).collect();
    for label in ["Hue", "Saturation", "Brightness", "Size", "Influence", "Softness"] {
        assert!(labels.iter().any(|shown| shown == label), "{label} in {labels:?}");
    }
    zyme_app::testing::assert_fits_at_minimum(&app);
    let before = zyme_format::flatten(&studio.borrow().canvas.piece.doc);
    let masked = studio.borrow().canvas.piece.doc.layers.last().and_then(|layer| layer.mask.clone());
    assert!(masked.is_some_and(|mask| mask.pixels().pixels().all(|grey| grey.0 == [0])), "fully masked out");
    assert_eq!(studio.borrow().tool(), Some(zyme_canvas::Kind::Brush), "the mask Brush in hand");
    assert!(work(&app, &studio), "Bruise's brush is in hand");
    let painted = zyme_format::flatten(&studio.borrow().canvas.piece.doc);
    let changed = before.pixels().zip(painted.pixels()).filter(|(a, b)| a != b).count();
    assert!(changed > 1000, "the stroke painted the shift in: {changed} pixels");
    assert!(studio.borrow().canvas.piece.can_undo(), "one undo step");
    let hue = app.get_controls().iter().position(|row| row.label == "Hue").unwrap_or_default();
    app.invoke_control_slid(hue as i32, 120.0);
    app.invoke_control_released(hue as i32);
    let after = zyme_format::flatten(&studio.borrow().canvas.piece.doc);
    let moved = painted.pixels().zip(after.pixels()).filter(|(a, b)| a != b).count();
    assert!(moved > 1000, "the slider re-renders what was painted: {moved} pixels");
    let mask = studio.borrow().canvas.piece.doc.layers.last().and_then(|layer| layer.mask.clone());
    let mask = mask.map(|mask| mask.pixels().clone()).unwrap_or_default();
    let mut unpainted = mask.pixels().zip(before.pixels().zip(after.pixels())).filter(|(grey, _)| grey.0 == [0]);
    assert!(unpainted.all(|(_, (a, b))| a == b), "and only that");
    app.invoke_deck_pressed();
    let s = studio.borrow();
    assert_eq!(app.get_phase_title(), "FINISHED");
    assert_eq!(zyme_format::flatten(&s.canvas.piece.doc), after, "committed as it shows");
}

/// [329]: a session with Steep in the deck deals it on a random dye with
/// Zyme Draw's rows (the Dye's swatch and hex, named "N — new hue" on
/// hover; Influence at 35%; the four blends), nothing cut off at the
/// minimum size; N rolls another dye, the picker's hex sets one, a blend
/// changes the wash, and the commit keeps what shows.
#[test]
fn steep_washes_the_piece_in_its_dye_and_commits_it() {
    let (app, studio, _scratch) = table_of(&[("steep", 1)], 329, "steep");
    place_both(&app);
    let placed = zyme_format::flatten(&studio.borrow().canvas.piece.doc);
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().dealt().map(|card| card.id), Some("steep"));
    let rows: Vec<ControlRow> = app.get_controls().iter().collect();
    let kinds: Vec<i32> = rows.iter().map(|row| row.kind).collect();
    assert_eq!(kinds, [0, 4, 1, 2]);
    let dye = &rows[1];
    assert_eq!((dye.label.as_str(), dye.tip.as_str()), ("Dye", "N — new hue"));
    let seeded = studio.borrow().hand_colour().expect("a colour");
    assert_eq!(dye.hex.as_str(), zyme_deck::card::hex(seeded));
    assert_eq!(app.get_dye(), slint::Color::from_rgb_u8(seeded[0], seeded[1], seeded[2]), "what the picker opens on");
    assert_eq!((rows[2].label.as_str(), rows[2].value), ("Influence", 35.0));
    let blends: Vec<String> = rows[3].options.iter().map(|name| name.to_string()).collect();
    assert_eq!(blends, ["multiply", "screen", "overlay", "color"]);
    zyme_app::testing::assert_fits_at_minimum(&app);
    let piece = |studio: &Rc<RefCell<Studio>>| zyme_format::flatten(&studio.borrow().canvas.piece.doc);
    assert!(piece(&studio) != placed, "the dye shows at once");
    // N: another dye.
    assert!(app.invoke_dispatch(KeyPress { text: "n".into(), ..KeyPress::default() }));
    assert_ne!(studio.borrow().hand_colour(), Some(seeded));
    // The picker's hex: that dye, and hex that isn't one changes nothing.
    app.invoke_colour_picked("#0000ff".into());
    assert_eq!(studio.borrow().hand_colour(), Some([0, 0, 255]));
    assert_eq!(app.get_controls().row_data(1).map(|row| row.hex.to_string()).as_deref(), Some("#0000ff"));
    app.invoke_colour_picked("blue".into());
    assert_eq!(studio.borrow().hand_colour(), Some([0, 0, 255]));
    let multiplied = piece(&studio);
    app.invoke_control_chosen(3, 1);
    assert_eq!(app.get_controls().row_data(3).map(|row| row.chosen), Some(1));
    let screened = piece(&studio);
    assert!(screened != multiplied, "screen lightens where multiply darkened");
    app.invoke_deck_pressed();
    let s = studio.borrow();
    assert_eq!(app.get_phase_title(), "FINISHED");
    assert_eq!(s.canvas.piece.doc.layers.len(), 1);
    assert!(s.canvas.piece.doc.layers[0].pixels() == &screened, "committed as shown");
}

/// [329]: Cure is dealt with its one slider, Influence at 50%, nothing cut
/// off at the minimum size; the influence moves the cure and the commit
/// keeps it.
#[test]
fn cure_lays_the_piece_over_itself_and_commits_it() {
    let (app, studio, _scratch) = table_of(&[("cure", 1)], 329, "cure");
    place_both(&app);
    let placed = zyme_format::flatten(&studio.borrow().canvas.piece.doc);
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().dealt().map(|card| card.id), Some("cure"));
    let rows: Vec<(i32, String, f32)> =
        app.get_controls().iter().map(|row| (row.kind, row.label.to_string(), row.value)).collect();
    assert_eq!(rows[1..], [(1, "Influence".to_owned(), 50.0)]);
    assert!(!app.invoke_dispatch(KeyPress { text: "n".into(), ..KeyPress::default() }), "no colour for N");
    zyme_app::testing::assert_fits_at_minimum(&app);
    let half = zyme_format::flatten(&studio.borrow().canvas.piece.doc);
    assert!(half != placed, "the cure shows at once");
    app.invoke_control_slid(1, 100.0);
    app.invoke_control_released(1);
    let full = zyme_format::flatten(&studio.borrow().canvas.piece.doc);
    assert!(full != half);
    app.invoke_deck_pressed();
    let s = studio.borrow();
    assert_eq!(s.canvas.piece.doc.layers.len(), 1);
    assert!(s.canvas.piece.doc.layers[0].pixels() == &full, "committed as shown");
}

/// The stencil Rails or Char laid over the piece: its layer, the one over
/// the ground.
fn stencil(studio: &Rc<RefCell<Studio>>) -> zyme_format::Layer {
    let s = studio.borrow();
    assert_eq!(s.canvas.piece.doc.layers.len(), 2, "the piece and the stencil");
    s.canvas.piece.doc.layers[1].clone()
}

/// The panel's rows as (label, value) pairs, past the hint.
fn rows_of(app: &App) -> Vec<(String, f32)> {
    app.get_controls().iter().skip(1).map(|row| (row.label.to_string(), row.value)).collect()
}

/// The panel's first row, the hint.
fn first_hint(app: &App) -> String {
    app.get_controls().row_data(0).map(|row| row.label.to_string()).unwrap_or_default()
}

/// [330]: a session with Rails deals it one picture with no grid, read for
/// its most shattered form, and lays the fragments down in one colour on
/// a random hue: the panel says what the picture shattered along, then
/// Zyme Draw's rows (the mask brush's modes, Color, Opacity 5…100% at
/// 100%), nothing cut off at the minimum size. N lays a new colour into
/// the stencil as it stands, nudged and turned, its alpha kept; the hint
/// stays the reading's while it erases; the commit bakes it in.
#[test]
fn rails_lays_the_shattered_picture_down_in_one_colour() {
    let (app, studio, scratch) = table_of(&[("rails", 1)], 330, "rails");
    place_both(&app);
    // One picture left to draw: four dark squares on white, which read
    // along their darks, four fragments.
    let input = scratch.0.join("in");
    std::fs::remove_dir_all(&input).expect("input emptied");
    std::fs::create_dir_all(&input).expect("input");
    let squares = RgbaImage::from_fn(64, 64, |x, y| {
        let dark =
            [8, 40].iter().any(|&at| (at..at + 8).contains(&x)) && [8, 40].iter().any(|&at| (at..at + 8).contains(&y));
        Rgba(if dark { [20, 20, 20, 255] } else { [240, 240, 240, 255] })
    });
    squares.save(input.join("squares.png")).expect("picture");
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().dealt().map(|card| card.id), Some("rails"));
    assert!(!app.get_grid_open(), "no grid: one picture at random");
    let hint = first_hint(&app);
    assert!(hint.starts_with("This image shattered along its darks. "), "{hint}");
    assert!(hint.ends_with(zyme_deck::cards::design("rails").map_or("?", |design| design.description)));
    let rows = rows_of(&app);
    let labels: Vec<&str> = rows.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(labels[labels.len() - 2..], ["Color", "Opacity"]);
    assert_eq!(rows.last().map(|row| row.1), Some(100.0));
    let colour = studio.borrow().hand_colour().expect("a colour");
    assert_ne!(colour, [0xc4, 0x3c, 0x28], "a random hue, never the placeholder");
    zyme_app::testing::assert_fits_at_minimum(&app);
    let laid = stencil(&studio);
    assert!(laid.pixels().pixels().all(|pixel| pixel.0[..3] == colour), "one colour");
    let alphas: HashSet<u8> = laid.pixels().pixels().map(|pixel| pixel.0[3]).collect();
    assert!(alphas.contains(&0) && alphas.contains(&255), "fragments, and gaps between them");

    // Nudged and turned, then a new colour: where it was put, its alpha kept.
    assert!(arrange_key(&app, &studio, &arrow(slint::platform::Key::RightArrow), true));
    assert!(arrange_key(&app, &studio, ".", true));
    let turned = stencil(&studio);
    assert_ne!(turned.pixels().dimensions(), laid.pixels().dimensions(), "turned 15°");
    assert!(app.invoke_dispatch(KeyPress { text: "n".into(), ..KeyPress::default() }));
    let rolled = studio.borrow().hand_colour().expect("a colour");
    assert_ne!(rolled, colour);
    let tinted = stencil(&studio);
    assert_eq!((tinted.props.x, tinted.props.y), (turned.props.x, turned.props.y));
    assert_eq!(tinted.pixels().dimensions(), turned.pixels().dimensions());
    assert!(
        tinted
            .pixels()
            .pixels()
            .zip(turned.pixels().pixels())
            .all(|(now, was)| now.0 == [rolled[0], rolled[1], rolled[2], was.0[3]])
    );
    // Erasing, the hint is still the reading's, as `RailsTools` says it.
    assert!(app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() }));
    assert_eq!(first_hint(&app), hint);
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 1, "baked in");
}

/// [330]: Char keeps the photo's pixels in its fragments, with Zyme Draw's
/// Darken and Saturation (0…100% at 50%) and Opacity, its scorch the
/// layer's filter, nothing cut off at the minimum size; the brush's hint
/// while it erases, no colour for N, and the commit bakes it in.
#[test]
fn char_scorches_the_shattered_picture_and_commits_it() {
    let (app, studio, _scratch) = table_of(&[("char", 1)], 330, "char");
    place_both(&app);
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().dealt().map(|card| card.id), Some("char"));
    assert!(first_hint(&app).starts_with("This image shattered along its "));
    let rows = rows_of(&app);
    assert_eq!(
        rows[rows.len() - 3..],
        [("Darken".to_owned(), 50.0), ("Saturation".to_owned(), 50.0), ("Opacity".to_owned(), 100.0)]
    );
    zyme_app::testing::assert_fits_at_minimum(&app);
    let filter = |studio: &Rc<RefCell<Studio>>| stencil(studio).props.filter;
    let defaults = zyme_format::Filter { saturate: 50.0, brightness: 50.0, ..zyme_format::Filter::NONE };
    assert_eq!(filter(&studio), zyme_format::Filter { luma: zyme_format::Luma::Rec601, ..defaults });
    assert!(!app.invoke_dispatch(KeyPress { text: "n".into(), ..KeyPress::default() }), "no colour for N");
    let row = app.get_controls().iter().position(|row| row.label == "Darken").expect("Darken") as i32;
    app.invoke_control_slid(row, 100.0);
    app.invoke_control_released(row);
    assert_eq!(filter(&studio).brightness, 0.0, "Darken 100%: black");
    assert!(app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() }));
    assert_eq!(first_hint(&app), "Paint over the char to erase it.");
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 1, "baked in");
}

/// [330]: a seed replays a session with Rails and Char exactly: the same
/// cards in the same order, and Rails on the same colours.
#[test]
fn a_seed_replays_rails_and_char() {
    let play = |name: &str| {
        let (app, studio, _scratch) = table_of(&[("rails", 2), ("char", 1), ("blur", 1)], 3300, name);
        place_both(&app);
        let mut colours = Vec::new();
        for _ in 0..40 {
            colours.extend(studio.borrow().hand_colour());
            if !step(&app) {
                break;
            }
        }
        let s = studio.borrow();
        let events: Vec<Event> =
            s.session.history().iter().filter(|event| !matches!(event, Event::Pick { .. })).cloned().collect();
        (events, colours)
    };
    let (events, colours) = play("replay-rails-a");
    assert!(colours.len() >= 2, "Rails was dealt twice: {colours:?}");
    assert_eq!((events, colours), play("replay-rails-b"));
}

/// The opening's first two pictures both placed: no stash, so no Stash
/// Return in the deck.
fn place_both(app: &App) {
    app.invoke_tile_clicked(0);
    app.invoke_tile_clicked(1);
    app.invoke_tile_clicked(1);
    assert_eq!(app.get_grid_foot(), "2 to place · no stash");
    app.invoke_grid_confirmed();
}

/// One of the overlay's tiles: its name, tag, chip and dimming.
type Shown = (String, String, String, bool);

/// The overlay's two rows.
fn deck_rows(app: &App) -> [Vec<Shown>; 2] {
    let row = |cards: ModelRc<DeckCard>| {
        cards
            .iter()
            .map(|card| (card.name.to_string(), card.tag.to_string(), card.count.to_string(), card.dimmed))
            .collect()
    };
    [row(app.get_deck_spent()), row(app.get_deck_remaining())]
}

/// Done when ([429], G-27): the header's `deck` lays the overlay over the
/// session, the spent cards in order with the card in hand dimmed last,
/// what remains as counts in no order with the Codas never among them,
/// and Zyme Draw's three end states; keys behind it do nothing, and a
/// click or Esc closes it.
#[test]
fn the_deck_overlay_lists_what_is_spent_and_what_remains() {
    // A deck of one: every end state comes up.
    let (app, studio, _scratch) = table_of(&[("blur", 1)], 3, "overlay-one");
    place_both(&app);
    app.invoke_open_deck();
    assert!(app.get_deck_open());
    assert_eq!(app.get_deck_spent_empty(), "Nothing yet. The sequence begins with the first committed card.");
    assert_eq!(deck_rows(&app), [vec![], vec![("Blur".into(), String::new(), "×1".into(), false)]]);
    assert!(!app.get_deck_coda_somewhere());
    // Modal: Enter draws nothing behind it.
    let deals = app.get_deals();
    assert!(app.invoke_dispatch(enter()), "the overlay takes the key");
    assert_eq!(app.get_deals(), deals);
    // Shift+R too, as Zyme Draw's overlay swallows it: no restart behind it.
    assert!(shift_r(&app, &studio), "taken");
    assert!(app.get_deck_open() && !app.get_grid_open(), "and nothing restarted");
    assert_eq!(app.get_phase_title(), "PLACEMENT");
    app.invoke_close_deck();
    assert!(!app.get_deck_open(), "a click closes it");
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().dealt().map(|card| card.id), Some("blur"));
    app.invoke_open_deck();
    assert_eq!(app.get_deck_spent_empty(), "");
    assert_eq!(deck_rows(&app)[0], [("Blur".to_owned(), "in hand".to_owned(), String::new(), true)]);
    assert_eq!(app.get_deck_remains_empty(), "The modifications are spent.");
    assert!(app.invoke_dispatch(escape()));
    assert!(!app.get_deck_open(), "Esc closes it");
    app.invoke_deck_pressed();
    assert_eq!(app.get_phase_title(), "FINISHED");
    app.invoke_open_deck();
    let names: Vec<String> = deck_rows(&app)[0].iter().map(|tile| tile.0.clone()).collect();
    assert_eq!(names, ["Blur", "Coda"], "the Coda that ended it is spent");
    assert_eq!(app.get_deck_remains_empty(), "Only the Coda remains.");
    assert!(!app.get_deck_coda_somewhere());
    zyme_app::testing::assert_fits_at_minimum(&app);

    // A whole session: the overlay says what `deck` says at every step.
    let (app, studio, _scratch) = table(11, "overlay-session");
    let mut seen_coda_line = false;
    for _ in 0..200 {
        if app.get_grid_open() {
            if !step(&app) {
                break;
            }
            continue;
        }
        app.invoke_open_deck();
        let [spent, remaining] = deck_rows(&app);
        let s = studio.borrow();
        let mut expected: Vec<(String, String)> = s
            .session
            .spent()
            .iter()
            .map(|card| (zyme_deck::cards::name(card.id).to_owned(), card.tag.unwrap_or_default().to_owned()))
            .collect();
        if let Some(card) = s.session.current().filter(|_| s.session.phase() == zyme_deck::deck::Phase::Working) {
            expected.push((card.name().to_owned(), "in hand".to_owned()));
        }
        let shown: Vec<(String, String)> = spent.iter().map(|tile| (tile.0.clone(), tile.1.clone())).collect();
        assert_eq!(shown, expected, "spent, in order");
        assert!(spent.iter().all(|tile| tile.3 == (tile.1 == "in hand")), "only the card in hand is dimmed");
        let left: Vec<(String, String)> =
            s.session.remaining().iter().map(|count| (count.name.to_owned(), format!("×{}", count.count))).collect();
        let shown: Vec<(String, String)> = remaining.iter().map(|tile| (tile.0.clone(), tile.2.clone())).collect();
        assert_eq!(shown, left, "what remains, by name, with its count");
        assert!(remaining.iter().all(|tile| tile.0 != "Coda"), "the Codas stay hidden");
        assert_eq!(app.get_deck_coda_somewhere(), s.session.codas_shuffled() && !remaining.is_empty());
        let first_coda_line = app.get_deck_coda_somewhere() && !seen_coda_line;
        seen_coda_line |= app.get_deck_coda_somewhere();
        drop(s);
        if spent.len() == 1 || first_coda_line {
            zyme_app::testing::assert_fits_at_minimum(&app);
        }
        app.invoke_close_deck();
        work(&app, &studio);
        if !step(&app) {
            break;
        }
    }
    assert_eq!(app.get_phase_title(), "FINISHED");
    assert!(seen_coda_line, "…and the Coda is somewhere in here.");
}

/// The zoom as the window shows it: the face's name and its art's width,
/// decoded at the face's own (none for the text face).
fn zoomed(app: &App) -> Option<(String, u32)> {
    app.get_zoom_open().then(|| (app.get_zoom_name().to_string(), app.get_zoom_face().size().width))
}

/// Done when ([429], G-44, G-45, G-52): a face opens larger from each of
/// Zyme Draw's six places (the dealt card, the Coda at its choice and at
/// the end, the Stash Return's notice, the overlay's tiles, the pool's
/// faces) and closes on a click or Esc; over the overlay, Esc closes the
/// zoom first. A card with no art wears the text face. "View the deck"
/// opens the overlay with nothing in hand.
#[test]
fn a_face_opens_larger_from_each_place_and_closes() {
    // Delay, then the Coda as a choice, set aside, then accepted.
    let (app, studio, _scratch) = table_of(&[("delay", 1)], 5, "zoom-delay");
    place_both(&app);
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().dealt().map(|card| card.id), Some("delay"));
    // 1. The dealt card, decoded at the face's own 745 px.
    app.invoke_zoom_dealt();
    assert_eq!(zoomed(&app), Some(("Delay".to_owned(), faces::WIDTH)));
    zyme_app::testing::assert_fits_at_minimum(&app);
    let deals = app.get_deals();
    assert!(app.invoke_dispatch(enter()), "the zoom takes the key");
    assert_eq!(app.get_deals(), deals, "and nothing behind it moves");
    app.invoke_close_zoom();
    assert_eq!(zoomed(&app), None, "a click closes it");
    app.invoke_deck_pressed();
    assert_eq!(app.get_phase_title(), "THE CODA");
    // 2. The Coda at its choice.
    app.invoke_zoom_panel();
    assert_eq!(zoomed(&app), Some(("Coda".to_owned(), faces::WIDTH)));
    assert!(app.invoke_dispatch(escape()));
    assert_eq!(zoomed(&app), None, "Esc closes it");
    // Set aside: nothing in hand, and "View the deck" opens the overlay.
    app.invoke_choice(0);
    assert_eq!(app.get_phase_title(), "THE DECK");
    assert_eq!(app.get_choices().row_data(0).as_deref(), Some("View the deck"));
    app.invoke_choice(0);
    assert!(app.get_deck_open());
    let [spent, _] = deck_rows(&app);
    assert_eq!(spent.last().map(|tile| (tile.0.as_str(), tile.1.as_str())), Some(("Coda", "set aside")));
    assert_eq!(app.get_deck_remains_empty(), "Only the Coda remains.");
    // 3. A tile on the overlay, over it; Esc backs out one at a time.
    app.invoke_deck_tile_clicked(true, 0);
    assert_eq!(zoomed(&app), Some(("Delay".to_owned(), faces::WIDTH)));
    zyme_app::testing::assert_fits_at_minimum(&app);
    assert!(app.invoke_dispatch(escape()));
    assert!(zoomed(&app).is_none() && app.get_deck_open(), "the zoom first");
    assert!(app.invoke_dispatch(escape()));
    assert!(!app.get_deck_open(), "then the overlay");
    assert!(app.invoke_dispatch(enter()), "Enter is the deck's again");
    assert_eq!(app.get_phase_title(), "FINISHED");
    // 4. The Coda once the piece is finished.
    app.invoke_zoom_panel();
    assert_eq!(zoomed(&app), Some(("Coda".to_owned(), faces::WIDTH)));
    app.invoke_close_zoom();

    // 5. The Stash Return card at its notice, face up in the panel.
    let mut noticed = false;
    for seed in 0..20 {
        let (app, studio, _scratch) = table_of(&[("blur", 2)], seed, &format!("zoom-stash-{seed}"));
        step(&app);
        app.invoke_deck_pressed();
        if studio.borrow().session.phase() != zyme_deck::deck::Phase::StashReturnNotice {
            continue;
        }
        assert!(app.get_panel_card_shown(), "the card that did this, face up");
        assert_eq!(app.get_card_name(), "Stash Return");
        app.invoke_zoom_panel();
        assert_eq!(zoomed(&app), Some(("Stash Return".to_owned(), faces::WIDTH)));
        app.invoke_close_zoom();
        app.invoke_open_deck();
        let [spent, remaining] = deck_rows(&app);
        assert_eq!(spent, [("Stash Return".to_owned(), String::new(), String::new(), false)]);
        // A tile of what remains.
        app.invoke_deck_tile_clicked(false, 0);
        assert_eq!(zoomed(&app).map(|zoom| zoom.0), remaining.first().map(|tile| tile.0.clone()));
        noticed = true;
        break;
    }
    assert!(noticed, "the stash never came home first");

    // 6. A face in the pool, Zyme Draw's 38 px icon. Every card in the
    // pool has art; its text face is set alongside, for a frame without it.
    let (app, _studio, _scratch) = page("zoom-pool");
    app.invoke_open_editor();
    app.invoke_zoom_pool(pool_row("ghost"));
    assert_eq!(zoomed(&app), Some(("Ghost".to_owned(), faces::WIDTH)));
    assert_eq!((app.get_zoom_kind().as_str(), app.get_zoom_tint()), ("modification", 1));
    zyme_app::testing::assert_fits_at_minimum(&app);
    let row = app.get_editor_rows().row_data(pool_row("skim") as usize).expect("Skim's row");
    assert_eq!((row.kind.as_str(), row.tint), ("the deck", 2));
    assert!(app.invoke_dispatch(escape()));
    assert!(!app.get_zoom_open() && app.get_editor_open(), "Esc closes the zoom, not the room");
}

thread_local! {
    /// The Docs pages this test's window asked for, in order: no program
    /// is ever started (`start_docs`).
    static DOCS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The tests' stand-in for starting Docs: the entry noted.
pub fn docs_started(entry: &str) -> io::Result<()> {
    DOCS.with(|docs| docs.borrow_mut().push(entry.to_owned()));
    Ok(())
}

/// The Docs pages asked for since the last look.
fn docs_asked() -> Vec<String> {
    DOCS.with(|docs| std::mem::take(&mut *docs.borrow_mut()))
}

thread_local! {
    /// The sounds this test's window played, in order: no player is ever
    /// started (`play_flip`).
    static FLIPS: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

/// The tests' stand-in for the player: the file noted.
pub fn flip_played(file: &Path) {
    FLIPS.with(|flips| flips.borrow_mut().push(file.to_path_buf()));
}

/// The sounds played since the last look.
fn flips_heard() -> Vec<PathBuf> {
    FLIPS.with(|flips| std::mem::take(&mut *flips.borrow_mut()))
}

/// Done when ([444]): a deal starts the player with the shipped file,
/// once a card turned over, as Zyme Draw's `sound.js` rides each flip.
#[test]
fn a_deal_plays_the_flip() {
    let (app, studio, _scratch) = table(11, "flip-sound");
    step(&app);
    flips_heard();
    app.invoke_deck_pressed();
    let heard = flips_heard();
    assert!(!heard.is_empty(), "the deal turns a card over, and it sounds");
    assert!(heard.iter().all(|file| *file == zyme_deck::sound::flip() && file.is_file()), "{heard:?}");
    // Shown again with nothing turned over: silence.
    show(&app, &studio.borrow());
    assert!(flips_heard().is_empty());
}

/// Done when ([444]): with `reduced_motion` on in `deck.json`, the flip is
/// instant, as Zyme Draw's `prefers-reduced-motion` drops it; without, it
/// turns from the card's back.
#[test]
fn reduced_motion_makes_the_flip_instant() {
    let (app, studio, _scratch) = table(11, "reduced-motion");
    step(&app);
    assert!(!app.get_reduced_motion());
    // Read before the deal, as a painted window reads it: an animation
    // runs from a value that has been seen.
    assert_eq!(app.get_dealt_flip(), 1.0);
    app.invoke_deck_pressed();
    assert!(app.get_dealt_flip() < 1.0, "the flip plays over 560 ms");
    let file = studio.borrow().settings_file().expect("deck.json");
    zyme_io::settings::store(&file, zyme_deck::sound::REDUCED_MOTION, Some(true.into())).expect("store");
    show_motion(&app, &studio.borrow());
    assert!(app.get_reduced_motion());
    step(&app);
    app.get_dealt_flip();
    app.invoke_deck_pressed();
    assert_eq!(app.get_dealt_flip(), 1.0, "no motion: the card is face up at once");
    flips_heard();
}

/// Done when ([435]): a first session opens Docs on `deck/session` once
/// and never again, and the header's `guide` opens it at any time; the deck
/// editor's first visit opens `deck/editor` the same way, as Zyme Draw's
/// sheet opens itself per area. What has been seen is kept in `deck.json`,
/// so a new run of Deck remembers it.
#[test]
fn the_guide_opens_itself_once_per_area_and_from_its_link_at_any_time() {
    for area in [Area::Session, Area::Editor, Area::Foundry] {
        assert!(zyme_app::docs::exists(area.page()), "{} is shipped", area.page());
    }
    let (app, studio, scratch) = page("guide-first");
    docs_asked();
    // The opening page never opens a guide by itself, as Zyme Draw's Setup.
    app.invoke_guide();
    assert_eq!(docs_asked(), ["deck/opening"]);

    app.invoke_begin();
    assert!(app.get_grid_open());
    assert_eq!(docs_asked(), ["deck/session"], "a first session opens its page");
    app.invoke_session_guide();
    assert_eq!(docs_asked(), ["deck/session"], "the header's link, at any time");
    app.invoke_back_to_setup();
    app.invoke_begin();
    assert_eq!(docs_asked(), Vec::<String>::new(), "a second session doesn't");

    app.invoke_back_to_setup();
    app.invoke_open_editor();
    assert_eq!(docs_asked(), ["deck/editor"], "a first deck editor opens its page");
    app.invoke_editor_guide();
    assert_eq!(docs_asked(), ["deck/editor"]);
    assert_eq!(app.get_editor_error(), "");
    app.invoke_editor_back();
    app.invoke_open_editor();
    assert_eq!(docs_asked(), Vec::<String>::new());

    // Seen in deck.json: a new run of Deck greets with neither.
    let file = studio.borrow().settings_file().expect("deck.json");
    assert!(zyme_deck::guide::seen(Some(&file), Area::Session));
    assert!(zyme_deck::guide::seen(Some(&file), Area::Editor));
    let config = Config::at(scratch.0.join("io.json"), scratch.0.join("Zyme"));
    let (io, _) = config.join(SLUG, true);
    let mut again = Studio::new(Some(io), 9, kit());
    again.open_setup();
    let again = Rc::new(RefCell::new(again));
    let app = window();
    wire(&app, &again);
    app.invoke_begin();
    assert!(app.get_grid_open());
    assert_eq!(docs_asked(), Vec::<String>::new(), "seen on this machine");
}

/// `--screenshot` (`greet` off) opens no guide by itself and writes
/// nothing of one seen, so a screenshot never quiets a first session.
#[test]
fn a_screenshot_opens_no_guide_and_marks_none_seen() {
    let (app, studio, _scratch) = page("guide-shot");
    studio.borrow_mut().greet = false;
    docs_asked();
    app.invoke_begin();
    app.invoke_session_guide();
    app.invoke_back_to_setup();
    app.invoke_open_editor();
    assert_eq!(docs_asked(), ["deck/session"], "only the link");
    let file = studio.borrow().settings_file().expect("deck.json");
    assert!(!zyme_deck::guide::seen(Some(&file), Area::Session));
    assert!(!zyme_deck::guide::seen(Some(&file), Area::Editor));
}

/// Done when ([367]), in the window: Foundry opens from the opening page
/// in the same window, its guide opening itself the first time; the
/// header says what's being cast, with no deck or keys; the commission
/// and the plates cover the canvas in turn; the run is set; the panel's
/// twelve are dealt (N deals twelve more), one placed and masked under the
/// plate, and put back; ([368]) one placed again, Enter continues to the
/// type, whose slots lie over the face, and the Press seals it; ([369])
/// Enter draws the working deck round after round to a Proof, which says
/// where the cast was written, Enter goes on to the next impression and
/// Shift+R lets the cast go; "← setup" returns. Nothing is cut off at the
/// window's minimum size at any step.
/// The cast is made on the face at 1×, so its flattens are quick.
#[test]
fn foundry_opens_from_the_opening_page_and_casts_to_the_press() {
    let (app, studio, scratch) = page("foundry");
    let plates = scratch.0.join("plates");
    std::fs::create_dir_all(&plates).expect("plates");
    for (n, colour) in [[200, 30, 30, 255], [30, 30, 200, 255]].into_iter().enumerate() {
        let plate = RgbaImage::from_fn(60, 80, |x, y| {
            let window = (10..50).contains(&x) && (10..50).contains(&y);
            Rgba(if window { [0, 0, 0, 0] } else { colour })
        });
        plate.save(plates.join(format!("{:02}.png", n + 1))).expect("plate");
    }
    let settings = studio.borrow().settings_file();
    zyme_deck::foundry::plates::choose(settings.as_deref(), &plates);
    docs_asked();

    app.invoke_open_foundry();
    assert!(!app.get_opening() && app.get_foundry() && app.get_commission_open());
    assert_eq!(docs_asked(), ["deck/foundry"], "a first visit opens Foundry's page");
    app.invoke_session_guide();
    assert_eq!(docs_asked(), ["deck/foundry"], "the header's guide is Foundry's there");
    assert_eq!(app.get_phase_title(), "THE COMMISSION");
    assert_eq!(app.get_commissions().row_count(), zyme_deck::foundry::commission::all().len());
    assert!(!app.get_dock_shown() && !app.get_deck_enabled(), "no deck in Foundry");
    zyme_app::testing::assert_fits_at_minimum(&app);
    {
        let mut s = studio.borrow_mut();
        if let Some(foundry) = &mut s.foundry {
            foundry.master = zyme_deck::foundry::FACE;
        }
    }
    // Shift+R as the window hands it on: the cast again at its
    // commission, the face laid again at that size.
    assert!(shift_r(&app, &studio), "Shift+R in Foundry");
    assert!(app.get_commission_open());
    assert_eq!(studio.borrow().canvas.piece.size(), zyme_deck::foundry::FACE);

    app.invoke_commission_chosen(0);
    assert!(!app.get_commission_open() && app.get_plates_open());
    assert_eq!(app.get_plates().row_count(), 2);
    assert_eq!(app.get_foundry_note(), "casting Ghost");
    let stepper = app.get_controls().iter().position(|row| row.kind == 5).expect("the run");
    app.invoke_control_chosen(stepper as i32, 1);
    assert_eq!(app.get_foundry_note(), "casting Ghost · impression 1 of 2");
    zyme_app::testing::assert_fits_at_minimum(&app);

    app.invoke_plate_taken(1);
    assert!(!app.get_plates_open() && app.get_grid_open());
    assert_eq!(app.get_grid_title(), "THE PANEL");
    assert_eq!(app.get_tiles().row_count(), 12);
    zyme_app::testing::assert_fits_at_minimum(&app);
    let dealt = dealt_from(&studio);
    app.invoke_dispatch(KeyPress { text: "n".into(), ..KeyPress::default() });
    assert_ne!(dealt_from(&studio), dealt, "N: twelve more");

    app.invoke_tile_clicked(0);
    app.invoke_grid_confirmed();
    assert!(!app.get_grid_open());
    assert!(app.get_show_undo());
    let labels = |app: &App| -> Vec<String> { app.get_controls().iter().map(|row| row.label.to_string()).collect() };
    assert!(labels(&app).iter().any(|label| label == "Put it back and re-pick"), "{:?}", labels(&app));
    app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
    assert!(labels(&app).iter().any(|label| label == "Size"), "the mask brush's sliders");
    zyme_app::testing::assert_fits_at_minimum(&app);
    let repick = labels(&app).iter().position(|label| label == "Put it back and re-pick").expect("repick");
    app.invoke_control_chosen(repick as i32, 0);
    assert!(app.get_grid_open(), "the same twelve on the table");

    app.invoke_tile_clicked(0);
    app.invoke_grid_confirmed();
    assert_eq!((app.get_primary().as_str(), app.get_primary_tip().as_str()), ("Continue to the type", "Enter"));
    app.invoke_dispatch(KeyPress { text: "\n".into(), ..KeyPress::default() });
    assert_eq!(app.get_phase_title(), "THE TYPE");
    assert!(app.get_type_shown() && app.get_type_pictures().row_count() == 4, "the slots over the face");
    assert_eq!((app.get_primary().as_str(), app.get_primary_tip().as_str()), ("Press: seal the foundation", ""));
    assert!(labels(&app).iter().any(|label| label == "Re-deal the fonts"), "{:?}", labels(&app));
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.invoke_dispatch(KeyPress { text: "\n".into(), ..KeyPress::default() });
    assert_eq!(app.get_phase_title(), "THE TYPE", "the Press is click-only");
    app.invoke_primary_pressed();
    assert_eq!(app.get_phase_title(), "THE WORKING DECK");
    assert!(!app.get_type_shown() && studio.borrow().canvas.piece.doc.layers.len() == 1, "sealed flat");
    assert!(app.get_dock_shown() && app.get_deck_enabled(), "the working deck is the button");
    assert_eq!(
        (app.get_deck_count().as_str(), app.get_deck_action().as_str()),
        ("14 cards remain", "Draw the next card")
    );
    zyme_app::testing::assert_fits_at_minimum(&app);

    // Enter deals and commits; a card's grid takes its first picture.
    let enter = |app: &App| app.invoke_dispatch(KeyPress { text: "\n".into(), ..KeyPress::default() });
    let mut fitted = false;
    for _ in 0..40 {
        if app.get_grid_open() {
            app.invoke_tile_clicked(0);
            app.invoke_grid_confirmed();
            continue;
        }
        if app.get_phase_title().starts_with("THE PROOF") {
            break;
        }
        if app.get_phase_title() == "THIS ROUND" && !fitted {
            assert!(app.get_face_shown(), "the card face up beside the deck");
            zyme_app::testing::assert_fits_at_minimum(&app);
            fitted = true;
        }
        assert!(enter(&app), "Enter is the deck");
    }
    assert_eq!(app.get_phase_title(), "THE PROOF · 1 OF 2");
    assert!(!app.get_dock_shown() && app.get_panel_card_shown());
    assert_eq!(app.get_panel_card_kind(), "the deck is done", "the Proof's text face");
    assert!(app.get_saved_path().ends_with(".png") && app.get_saved_note().starts_with("Drop-in ready"));
    assert_eq!(
        (app.get_primary().as_str(), app.get_primary_tip().as_str()),
        ("Next impression: return to the base", "Enter")
    );
    zyme_app::testing::assert_fits_at_minimum(&app);
    assert!(enter(&app));
    assert_eq!(app.get_phase_title(), "THE WORKING DECK");
    assert_eq!(app.get_foundry_note(), "casting Ghost · impression 2 of 2");
    assert!(enter(&app));
    assert!(shift_r(&app, &studio), "Shift+R in the rounds");
    assert!(app.get_commission_open() && !app.get_dock_shown());

    app.invoke_back_to_setup();
    assert!(app.get_opening() && !app.get_foundry());
}
