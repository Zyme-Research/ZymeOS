//! Deck driven headless: the real window on Slint's testing backend, its
//! callbacks invoked as a person's clicks would, over a temp input folder
//! of generated pictures. The work the studio asks for runs at once here
//! (`perform`), so a whole session runs with no event loop.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use image::{GrayImage, Luma, Rgba};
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
