//! [331]: Closer's frame and crop, held open for review, and Reverberate's
//! rope of impressions; [333]: Deeper's crop with its detail restored,
//! played through the window as a person would.

use std::sync::Arc;

use zyme_canvas::Kind;
use zyme_canvas::scale::Handle;
use zyme_canvas::shapes::{Frame, Primitive, Stencil};
use zyme_deck::card::closer::{self, COMMIT_NOTE};
use zyme_deck::card::deeper::{self, RESTORING};
use zyme_deck::card::reverberate::{self, DEGRADED};
use zyme_deck::card::{COMMITTED, Control};
use zyme_deck::cards;
use zyme_deck::studio::{COMMITTING, REVIEW_ACTION, REVIEW_HINT};

use super::*;

/// Deck at the table from the first seed from `from` whose session deals
/// `id`, stepped on to that round (its grid, if it has one, still open).
fn reached(from: u64, name: &str, id: &str, kit: Kit) -> (u64, App, Rc<RefCell<Studio>>, Scratch) {
    for seed in from..from + 40 {
        let (app, studio, scratch) = table_with(seed, name, kit);
        for _ in 0..400 {
            if studio.borrow().dealt().is_some_and(|card| card.id == id) {
                return (seed, app, studio, scratch);
            }
            if !step(&app) {
                break;
            }
        }
    }
    panic!("{name}: no session dealt {id}");
}

/// The same, its grid taken and the card begun.
fn first_dealt(from: u64, name: &str, id: &str, kit: Kit) -> (u64, App, Rc<RefCell<Studio>>, Scratch) {
    let (seed, app, studio, scratch) = reached(from, name, id, kit);
    if app.get_grid_open() {
        step(&app);
    }
    (seed, app, studio, scratch)
}

fn described(id: &str) -> &'static str {
    cards::design(id).map_or("", |design| design.description)
}

/// The panel's hint rows as they read.
fn hints(app: &App) -> Vec<String> {
    app.get_controls().iter().filter(|row| row.kind == 0).map(|row| row.label.to_string()).collect()
}

fn piece(studio: &Rc<RefCell<Studio>>) -> RgbaImage {
    zyme_format::flatten(&studio.borrow().canvas.piece.doc)
}

/// Done when (#575, Closer): the frame opens centred at 70% of the piece,
/// its corners and knob its only handles; a corner scales it at the
/// piece's 4 : 5, and a press off it drags nothing out. The deck commits
/// the crop (Zyme Draw's arithmetic, `closer::reframe`, worked from the
/// piece as it stood), and the round holds open on it with Zyme Draw's
/// words, the panel and Continue fitting the window at its minimum size,
/// until Continue deals the next card.
#[test]
fn closer_frames_crops_and_holds_the_round_open() {
    let (_, app, studio, _scratch) = first_dealt(331, "closer", "closer", kit());
    assert_eq!(hints(&app), [format!("{} {COMMIT_NOTE}", described("closer"))]);
    assert_eq!(studio.borrow().tool(), Some(Kind::Shape));
    assert!(!app.get_show_undo(), "Zyme Draw's Closer has no Undo");
    zyme_app::testing::assert_fits_at_minimum(&app);
    let opened = studio.borrow().canvas.placement().expect("the frame").frame;
    assert_eq!(opened, closer::opening(SIZE));
    assert_eq!((opened.centre, opened.size), ((1200.0, 1500.0), (1680.0, 2100.0)));
    assert_eq!(studio.borrow().canvas.nodes().len(), 5, "four corners and the knob");

    // A corner drawn in: smaller, at the piece's aspect, its opposite
    // corner pinned. Then the frame dragged by its middle.
    let corner = opened.handle(Handle::BottomRight);
    drag(&mut studio.borrow_mut(), corner, (1..=6).map(|i| (corner.0 - 100.0 * i as f32, corner.1 - 60.0 * i as f32)));
    let drawn = studio.borrow().canvas.placement().expect("the frame").frame;
    assert!(drawn.size.0 < opened.size.0);
    assert!((drawn.size.0 / drawn.size.1 - 0.8).abs() < 1e-4, "4 : 5, {:?}", drawn.size);
    let (pinned, now) = (opened.handle(Handle::TopLeft), drawn.handle(Handle::TopLeft));
    assert!((pinned.0 - now.0).abs() < 0.01 && (pinned.1 - now.1).abs() < 0.01);
    let middle = drawn.centre;
    drag(&mut studio.borrow_mut(), middle, (1..=4).map(|i| (middle.0 - 50.0 * i as f32, middle.1 + 25.0 * i as f32)));
    let framed = studio.borrow().canvas.placement().expect("the frame").frame;
    assert_eq!(framed.size, drawn.size);
    assert!((framed.centre.0 - (middle.0 - 200.0)).abs() < 0.01 && (framed.centre.1 - (middle.1 + 100.0)).abs() < 0.01);
    // Off it, nothing.
    drag(&mut studio.borrow_mut(), (20.0, 20.0), [(300.0, 300.0)].into_iter());
    assert_eq!(studio.borrow().canvas.placement().expect("the frame").frame, framed);

    // The deck commits the crop; the round holds open on it.
    let before = piece(&studio);
    let want = closer::reframe(&before, framed);
    let deals = app.get_deals();
    app.invoke_deck_pressed();
    assert_eq!(app.get_deals(), deals, "held open: nothing dealt");
    assert_eq!(app.get_review_continue(), "Continue");
    assert_eq!(app.get_review_wait(), "", "Closer's commit is no wait");
    assert!(!app.get_deck_enabled());
    assert_eq!((app.get_deck_hint().as_str(), app.get_deck_action().as_str()), (REVIEW_HINT, REVIEW_ACTION));
    assert_eq!(hints(&app), [format!("{} {COMMITTED}", described("closer"))]);
    assert!(studio.borrow().canvas.placement().is_none(), "the frame is lifted");
    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 1, "flattened");
    assert!(piece(&studio) == want, "the crop is Zyme Draw's arithmetic");
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.invoke_review_continued();
    assert_eq!(app.get_review_continue(), "");
    assert!(app.get_deals() > deals || studio.borrow().dealt().is_none_or(|card| card.id != "closer"));
}

/// A restart mid-frame lifts the frame; a restart held open on the crop
/// ends it cleanly.
#[test]
fn closer_is_put_away_by_a_restart() {
    let (seed, app, studio, _scratch) = first_dealt(331, "closer-restart", "closer", kit());
    assert!(shift_r(&app, &studio));
    assert!(studio.borrow().canvas.placement().is_none() && app.get_grid_open());
    let (_, app, studio, _scratch) = first_dealt(seed, "closer-restart-held", "closer", kit());
    app.invoke_deck_pressed();
    assert_eq!(app.get_review_continue(), "Continue");
    assert!(shift_r(&app, &studio));
    assert_eq!(app.get_review_continue(), "");
    assert!(app.get_grid_open());
}

/// A cutter that fails, as the model's absence does: Stamp's degraded
/// mode, the whole picture the stamp.
fn no_model(_pixels: &RgbaImage) -> Result<GrayImage, String> {
    Err("no model".to_owned())
}

/// The sliders the panel shows: label, value, range and unit.
fn sliders(studio: &Rc<RefCell<Studio>>) -> Vec<(&'static str, f32, f32, f32, &'static str)> {
    studio
        .borrow()
        .panel()
        .controls
        .into_iter()
        .filter_map(|row| match row {
            Control::Slider { label, value, min, max, unit, .. } => Some((label, value, min, max, unit)),
            _ => None,
        })
        .collect()
}

/// A stroke across the piece, as a person would draw it.
fn rope(studio: &Rc<RefCell<Studio>>) {
    let from = (700.0, 900.0);
    drag(&mut studio.borrow_mut(), from, (1..=20).map(|i| (700.0 + 50.0 * i as f32, 900.0 + 35.0 * i as f32)));
}

/// Done when (#575, Reverberate): its grid is six with Zyme Draw's words;
/// its panel is the description, then Size 120 px (6 to 300), Spacing 60%
/// (1 to 250), Opacity 100% (5 to 100) and Jitter 30% (0 to 100), fitting
/// the window at its minimum size; a stroke lays the cut-out subject in
/// impressions along its path into a layer over the piece, one undo step,
/// and undo then redo lays the same rope.
#[test]
fn reverberate_lays_its_rope_and_undo_relays_it() {
    let (_, app, studio, _scratch) = reached(575, "reverberate", "reverberate", kit());
    assert!(app.get_grid_open());
    assert!((1..=6).contains(&app.get_tiles().row_count()), "six, as the folder gives them");
    assert_eq!(app.get_grid_hint(), reverberate::PICK.hint);
    assert_eq!(app.get_grid_title(), reverberate::PICK.title);
    assert_eq!(app.get_grid_confirm(), reverberate::PICK.confirm);
    zyme_app::testing::assert_fits_at_minimum(&app);
    step(&app);
    assert_eq!(hints(&app), [described("reverberate")]);
    assert_eq!(
        sliders(&studio),
        [
            ("Size", 120.0, 6.0, 300.0, "px"),
            ("Spacing", 60.0, 1.0, 250.0, "%"),
            ("Opacity", 100.0, 5.0, 100.0, "%"),
            ("Jitter", 30.0, 0.0, 100.0, "%"),
        ]
    );
    assert_eq!(studio.borrow().tool(), Some(Kind::Brush), "the ring, [ ] and Shift + drag");
    assert!(app.get_show_undo());
    zyme_app::testing::assert_fits_at_minimum(&app);

    let layers = studio.borrow().canvas.piece.doc.layers.len();
    assert_eq!(layers, 2, "the rope's layer over the piece");
    let blank = piece(&studio);
    rope(&studio);
    let laid = piece(&studio);
    let changed = laid.pixels().zip(blank.pixels()).filter(|(a, b)| a != b).count();
    assert!(changed > 10_000, "the rope is laid: {changed}");
    {
        let s = studio.borrow();
        assert!(s.canvas.piece.can_undo());
        let top = s.canvas.piece.doc.layers[layers - 1].pixels();
        assert!(top.pixels().any(|pixel| pixel[3] == 255), "the stamp at full opacity");
    }
    assert!(studio.borrow_mut().undo(false));
    assert!(piece(&studio) == blank, "undone");
    assert!(!studio.borrow().canvas.piece.can_undo(), "one step");
    assert!(studio.borrow_mut().undo(true));
    assert!(piece(&studio) == laid, "redone: the same rope");

    // A slider moved is the next stroke's: Opacity at 5% lays a fainter one.
    let row = app.get_controls().iter().position(|row| row.label == "Opacity").expect("Opacity");
    app.invoke_control_slid(row as i32, 5.0);
    app.invoke_control_released(row as i32);
    assert_eq!(sliders(&studio)[2].1, 5.0);
    assert!(piece(&studio) == laid, "nothing changes until the next stroke");
    let size = app.get_controls().iter().position(|row| row.label == "Size").expect("Size");
    app.invoke_control_slid(size as i32, 40.0);
    assert_eq!(studio.borrow().canvas.settings().size, 40.0);

    // Committed: the braid baked into the piece.
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 1);
}

/// The rope's layer as its coverage: where the impressions lie, whatever
/// picture the stamp was cut from.
fn rope_alpha(studio: &Rc<RefCell<Studio>>) -> Vec<u8> {
    let s = studio.borrow();
    let layers = &s.canvas.piece.doc.layers;
    layers.last().map_or_else(Vec::new, |layer| layer.pixels().pixels().map(|pixel| pixel[3]).collect())
}

/// A seed replays a session with Reverberate exactly: the same gestures
/// lay the same ropes, each stroke's seed drawn from the studio's dice.
/// (The pictures are drawn from the folder apart from the seed, so the
/// rope is compared by where its impressions lie: the stand-in cutter
/// cuts the same shape from every picture.) Another seed, another rope.
#[test]
fn a_seed_replays_reverberate_s_ropes() {
    let (seed, app, studio, _scratch) = first_dealt(575, "reverberate-replay", "reverberate", kit());
    rope(&studio);
    rope(&studio);
    let first = rope_alpha(&studio);
    assert!(first.iter().any(|&alpha| alpha > 0));
    drop((app, studio));
    let (again, app, studio, _scratch) = first_dealt(seed, "reverberate-replay-again", "reverberate", kit());
    assert_eq!(again, seed);
    rope(&studio);
    rope(&studio);
    assert!(rope_alpha(&studio) == first, "the same session, the same ropes");
    drop((app, studio));
    let (_, _app, other, _scratch) = first_dealt(seed + 1, "reverberate-replay-other", "reverberate", kit());
    rope(&other);
    rope(&other);
    assert!(rope_alpha(&other) != first, "another session, another rope");
}

/// With no cutout to be had, the whole picture is the stamp, and the
/// panel says so in Reverberate's own words.
#[test]
fn reverberate_degrades_to_the_whole_picture() {
    let kit = Kit { cutter: no_model, ..kit() };
    let (_, app, studio, _scratch) = first_dealt(575, "reverberate-degraded", "reverberate", kit);
    assert_eq!(hints(&app), [DEGRADED]);
    let blank = piece(&studio);
    rope(&studio);
    assert!(piece(&studio) != blank, "the whole picture stamps");
    zyme_app::testing::assert_fits_at_minimum(&app);
}

/// The model's body stood in for: no features, so the Upscaler's ×4 is the
/// picture enlarged by nearest neighbour, through its own tiles.
struct Flat;

impl zyme_upscaler::Network for Flat {
    fn features(&self, _input: Vec<f32>, height: usize, width: usize) -> Result<Vec<f32>, zyme_upscaler::Error> {
        Ok(vec![0.0; 48 * height * width])
    }
}

/// Deeper's Upscaler with the stand-in engine: the library's path, no model.
fn flat_upscaler(_: zyme_upscaler::Options) -> Result<zyme_upscaler::Upscaler, zyme_upscaler::Error> {
    Ok(zyme_upscaler::Upscaler::with_network(Box::new(Flat)))
}

/// A custom deck dealing Deeper (with a Blur after, so it isn't the last),
/// the opening's two placed, and Deeper in hand.
fn deeper_dealt(seed: u64, name: &str, kit: Kit) -> (App, Rc<RefCell<Studio>>, Scratch) {
    let (app, studio, scratch) = table_of_with(&[("deeper", 1), ("blur", 1)], seed, name, kit);
    place_both(&app);
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().dealt().map(|card| card.id), Some("deeper"));
    (app, studio, scratch)
}

/// The frame laid again at `frame`, as a person's drags would leave it.
fn frame_at(studio: &Rc<RefCell<Studio>>, frame: Frame) {
    let mut s = studio.borrow_mut();
    s.canvas.lift_frame();
    s.canvas.lay_frame(Arc::new(Stencil::primitive(Primitive::Rectangle)), frame, (SIZE.0 as f32, SIZE.1 as f32));
}

/// A frame a quarter of the piece each way: a zoom of 4, so the model's
/// input is 600 × 750 and its ×4 the master's own size.
const QUARTER: Frame = Frame { centre: (1000.0, 1400.0), size: (600.0, 750.0), angle: 0.0 };

/// Done when (#577, with the model): a custom deck deals Deeper, with
/// Closer's frame and Zyme Draw's words; past the zoom threshold the deck
/// commits the crop at once (always smoothed), the worker restores its
/// detail through the Upscaler's library while the deck says
/// "Committing…" and the wait note stands, and the restored crop is the
/// piece when the round holds open on it.
#[test]
fn deeper_restores_detail_through_the_upscaler() {
    let kit = Kit { upscaler: flat_upscaler, ..kit() };
    let (app, studio, _scratch) = deeper_dealt(333, "deeper", kit);
    assert_eq!(hints(&app), [format!("{} {}", described("deeper"), deeper::COMMIT_NOTE)]);
    assert_eq!(studio.borrow().tool(), Some(Kind::Shape));
    assert!(!app.get_show_undo(), "Zyme Draw's Deeper has no Undo");
    assert_eq!(studio.borrow().canvas.placement().expect("the frame").frame, closer::opening(SIZE));
    zyme_app::testing::assert_fits_at_minimum(&app);

    frame_at(&studio, QUARTER);
    let before = piece(&studio);
    let (crop, zoom) = deeper::reframed(&before, QUARTER);
    assert_eq!(zoom, 4.0);
    let flat = zyme_upscaler::Upscaler::with_network(Box::new(Flat));
    let want = deeper::restore(&crop, zoom, &flat).expect("restored");
    assert_eq!(want.dimensions(), SIZE);
    assert!(want != crop, "the restore is its own picture");

    let work = studio.borrow_mut().draw_pressed();
    assert!(matches!(work, Some(Work::Card { .. })), "the restore, for the worker");
    show(&app, &studio.borrow());
    assert!(piece(&studio) == crop, "the crop lands at once");
    assert_eq!(app.get_review_wait(), RESTORING);
    assert_eq!(app.get_deck_hint(), COMMITTING);
    assert_eq!(app.get_review_continue(), "");
    zyme_app::testing::assert_fits_at_minimum(&app);

    perform(&app, &studio, work);
    assert_eq!(app.get_review_wait(), "");
    assert_eq!(app.get_review_continue(), "Continue");
    assert_eq!(hints(&app), [format!("{} {COMMITTED}", described("deeper"))]);
    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 1, "flattened");
    assert!(piece(&studio) == want, "the detail restored into the crop");
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.invoke_review_continued();
    assert_eq!(studio.borrow().dealt().map(|card| card.id), Some("blur"));
}

/// Done when (#577, without the model): the same zoom gives the plain
/// re-frame, Zyme Draw's degraded path, and the round holds open on it.
#[test]
fn deeper_without_the_model_keeps_the_plain_re_frame() {
    let (app, studio, _scratch) = deeper_dealt(333, "deeper-degraded", kit());
    frame_at(&studio, QUARTER);
    let (crop, _) = deeper::reframed(&piece(&studio), QUARTER);
    app.invoke_deck_pressed();
    assert_eq!(app.get_review_continue(), "Continue");
    assert!(piece(&studio) == crop, "the plain re-frame stands");
    assert_eq!(hints(&app), [format!("{} {COMMITTED}", described("deeper"))]);
}

/// At the threshold and under (`zoom > 1.05` restores), nothing is asked
/// of the model; the whole piece framed is the piece again.
#[test]
fn deeper_at_the_threshold_asks_nothing_of_the_model() {
    let kit = Kit { upscaler: flat_upscaler, ..kit() };
    let (app, studio, _scratch) = deeper_dealt(333, "deeper-threshold", kit);
    // Just under the threshold, clear of f32's rounding at it.
    let width = SIZE.0 as f32 / 1.04;
    frame_at(&studio, Frame { centre: (1200.0, 1500.0), size: (width, width * 1.25), angle: 0.0 });
    assert!(studio.borrow_mut().draw_pressed().is_none(), "no work for the worker");
    show(&app, &studio.borrow());
    assert_eq!(app.get_review_wait(), "");
    assert_eq!(app.get_review_continue(), "Continue");

    let (app, studio, _scratch) = deeper_dealt(333, "deeper-whole", kit);
    let before = piece(&studio);
    frame_at(&studio, Frame { centre: (1200.0, 1500.0), size: (2400.0, 3000.0), angle: 0.0 });
    app.invoke_deck_pressed();
    assert_eq!(app.get_review_continue(), "Continue");
    assert!(piece(&studio) == before, "the whole piece framed is the piece");
}
