//! [332]: the light pool cards, dealt from a deck spec as a custom deck
//! deals them, and played through the window as a person would.

use zyme_canvas::Kind;
use zyme_deck::card::Control;
use zyme_deck::cards;

use super::*;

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

/// The mode rows the panel shows: their options' names and the one chosen.
fn modes(studio: &Rc<RefCell<Studio>>) -> Vec<(Vec<&'static str>, usize)> {
    studio
        .borrow()
        .panel()
        .controls
        .into_iter()
        .filter_map(|row| match row {
            Control::Modes { options, chosen, .. } => Some((options.iter().map(|o| o.name).collect(), chosen)),
            _ => None,
        })
        .collect()
}

/// A session dealt from `spec` (with a Blur after, so the card isn't the
/// last), the opening's two placed, and its first card dealt: `id`.
fn dealt(spec: &[(&str, u32)], seed: u64, name: &str, id: &str) -> (App, Rc<RefCell<Studio>>, Scratch) {
    let (app, studio, scratch) = table_of(spec, seed, name);
    place_both(&app);
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().dealt().map(|card| card.id), Some(id));
    (app, studio, scratch)
}

/// The box `across` works in, `(x, y, width, height)`, its brush's
/// reach in.
const ACROSS: (u32, u32, u32, u32) = (900, 1200, 640, 400);

/// `piece`'s `ACROSS` box holds more than one colour. Which pictures the
/// opening deals is drawn apart from the seed, so a test whose undo step
/// rests on the stroke changing pixels says so first: every picture of
/// `pictures` is two-toned stripes (light, and a third of it), and the
/// opening's two are fitted over the whole middle, so whichever is drawn
/// this holds, and a smudge or a fracture there always changes something.
fn striped(piece: &RgbaImage) -> bool {
    let (x, y, w, h) = ACROSS;
    let first = piece.get_pixel(x, y);
    region(piece, x, y, w, h).pixels().any(|pixel| pixel != first)
}

/// A stroke across the middle of the piece, as a person would draw it.
fn across(studio: &Rc<RefCell<Studio>>) {
    let from = (900.0, 1200.0);
    drag(&mut studio.borrow_mut(), from, (1..=16).map(|i| (900.0 + 40.0 * i as f32, 1200.0 + 25.0 * i as f32)));
}

/// Done when (#576, Smieer): a deck spec deals it with Zyme Draw's panel,
/// the description, then `BrushSliders` (Size 120 px, 6 to 300; Strength
/// 60%, 5 to 100; Soft / Hard on Soft; Softness 50%), Undo and Redo,
/// nothing cut off at the minimum size; a stroke drags the piece into
/// itself, one undo step, and undo then redo gives the same smudge; the
/// commit bakes it.
#[test]
fn smieer_drags_the_piece_into_itself_and_commits_it() {
    let (app, studio, _scratch) = dealt(&[("smieer", 1), ("blur", 1)], 332, "smieer", "smieer");
    assert_eq!(hints(&app), [described("smieer")]);
    assert_eq!(
        sliders(&studio),
        [("Size", 120.0, 6.0, 300.0, "px"), ("Strength", 60.0, 5.0, 100.0, "%"), ("Softness", 50.0, 0.0, 100.0, "%")]
    );
    assert_eq!(modes(&studio), [(vec!["Soft", "Hard"], 0)]);
    assert_eq!(studio.borrow().tool(), Some(Kind::Brush), "the ring, [ ] and Shift + drag");
    assert!(app.get_show_undo());
    zyme_app::testing::assert_fits_at_minimum(&app);

    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 2, "a copy of the piece over it");
    let blank = piece(&studio);
    assert!(striped(&blank), "the stroke has something to drag");
    across(&studio);
    let smudged = piece(&studio);
    let changed = smudged.pixels().zip(blank.pixels()).filter(|(a, b)| a != b).count();
    assert!(changed > 10_000, "the stroke drags the piece: {changed}");
    assert!(studio.borrow_mut().undo(false));
    assert!(piece(&studio) == blank, "undone");
    assert!(!studio.borrow().canvas.piece.can_undo(), "one step");
    assert!(studio.borrow_mut().undo(true));
    assert!(piece(&studio) == smudged, "redone: the same smudge");

    // H is Hard, and the next stroke's.
    assert!(app.invoke_dispatch(KeyPress { text: "h".into(), ..KeyPress::default() }));
    assert_eq!(modes(&studio), [(vec!["Soft", "Hard"], 1)]);
    assert!(piece(&studio) == smudged, "nothing changes until the next stroke");

    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 1);
    assert!(piece(&studio) == smudged, "committed as smudged");
}

/// [445]: a stroke that changes nothing is still a step, as Zyme Draw's
/// stroke engine records every stroke that reaches its target: Smieer
/// over one flat colour, undone and redone, the piece the same each way.
#[test]
fn a_stroke_that_changes_nothing_is_still_a_step() {
    let (_app, studio, _scratch) = dealt(&[("smieer", 1), ("blur", 1)], 445, "unchanged", "smieer");
    // The copy Smieer smudges, laid over the whole piece, made one colour.
    if let Some(copy) = studio.borrow_mut().canvas.piece.doc.layers.last_mut() {
        let pixels = copy.pixels_mut();
        *pixels = RgbaImage::from_pixel(pixels.width(), pixels.height(), image::Rgba([90, 120, 60, 255]));
    }
    let flat = piece(&studio);
    assert!(!studio.borrow().can_undo().0);
    across(&studio);
    assert!(piece(&studio) == flat, "nothing changed");
    assert!(studio.borrow().can_undo().0, "one step");
    assert!(studio.borrow_mut().undo(false));
    assert!(!studio.borrow().can_undo().0 && studio.borrow().can_undo().1, "undone, and redo waits");
    assert!(piece(&studio) == flat);
}

/// The slider `label`'s row in the panel.
fn row_of(app: &App, label: &str) -> i32 {
    app.get_controls().iter().position(|row| row.label == label).unwrap_or_else(|| panic!("{label}")) as i32
}

/// A slider moved to `value` and let go.
fn slide(app: &App, label: &str, value: f32) {
    let row = row_of(app, label);
    app.invoke_control_slid(row, value);
    app.invoke_control_released(row);
}

/// The fractured layer's pixels, its mask and its opacity.
fn fractured(studio: &Rc<RefCell<Studio>>) -> (RgbaImage, GrayImage, f32) {
    let s = studio.borrow();
    let layer = &s.canvas.piece.doc.layers[1];
    let mask = layer.mask.as_ref().expect("a mask").pixels().clone();
    (layer.pixels().clone(), mask, layer.props.opacity)
}

/// The piece under the fractured layer, flattened: what each field is made
/// from.
fn under(studio: &Rc<RefCell<Studio>>) -> RgbaImage {
    let mut doc = studio.borrow().canvas.piece.doc.clone();
    doc.layers.truncate(1);
    zyme_format::flatten(&doc)
}

/// Done when (#576, Fracture): a deck spec deals it on a random seed with
/// Zyme Draw's panel, the description, Seed (0 to 99), Scale (600 px, 20
/// to 600) and Influence (100%, 5 to 100), each named on hover, then Erase
/// and Restore and the brush block at 60 px, full strength, Soft at 50%,
/// nothing cut off at the minimum size. The piece is fractured into a
/// layer over it by `fractureField.js`'s field; Erase cuts the piece back
/// through, one undo step; a new seed or scale lays a new field under the
/// mask kept, no undo step, so undo still takes back the stroke and only
/// it; Influence is live; the commit bakes what remains.
#[test]
fn fracture_breaks_the_piece_and_is_carved_back() {
    use zyme_deck::card::fracture::{self, INFLUENCE_TIP, SCALE_TIP, SEED_TIP};
    let (app, studio, _scratch) = dealt(&[("fracture", 1), ("blur", 1)], 332, "fracture", "fracture");
    assert_eq!(hints(&app), [described("fracture")]);
    let shown = sliders(&studio);
    let seed = shown[0].1;
    assert_eq!(
        shown,
        [
            ("Seed", seed, 0.0, 99.0, ""),
            ("Scale", 600.0, 20.0, 600.0, "px"),
            ("Influence", 100.0, 5.0, 100.0, "%"),
            ("Size", 60.0, 6.0, 300.0, "px"),
            ("Strength", 100.0, 5.0, 100.0, "%"),
            ("Softness", 50.0, 0.0, 100.0, "%"),
        ]
    );
    assert_eq!(modes(&studio), [(vec!["Erase", "Restore", "Soften"], 0), (vec!["Soft", "Hard"], 0)]);
    let tips: Vec<String> = app.get_controls().iter().map(|row| row.tip.to_string()).collect();
    for tip in [SEED_TIP, SCALE_TIP, INFLUENCE_TIP] {
        assert!(tips.iter().any(|shown| shown == tip), "{tip}");
    }
    assert_eq!(studio.borrow().tool(), Some(Kind::Brush), "the mask brush, in hand");
    assert!(app.get_show_undo());
    zyme_app::testing::assert_fits_at_minimum(&app);

    let source = under(&studio);
    let (field, mask, _) = fractured(&studio);
    assert!(field == fracture::fracture(&source, seed as u32, 600), "Zyme Draw's field");
    assert!(field != source, "it broke");
    assert!(mask.pixels().all(|grey| grey[0] == 255));

    // Erase carves the piece back through.
    let whole = piece(&studio);
    let (x, y, w, h) = ACROSS;
    assert!(region(&field, x, y, w, h) != region(&source, x, y, w, h), "the field differs where Erase goes");
    across(&studio);
    let (_, carved, _) = fractured(&studio);
    assert!(carved.pixels().filter(|grey| grey[0] < 128).count() > 10_000, "erased");
    assert!(piece(&studio) != whole);
    assert!(studio.borrow().canvas.piece.can_undo());

    // A new seed lays a new field under the mask kept, and is no step.
    let other = (seed as u32 + 1) % 100;
    slide(&app, "Seed", other as f32);
    let (reseeded, kept, _) = fractured(&studio);
    assert!(reseeded == fracture::fracture(&source, other, 600), "the new field");
    assert!(kept == carved, "the mask kept");
    slide(&app, "Scale", 200.0);
    assert!(fractured(&studio).0 == fracture::fracture(&source, other, 200));
    assert!(studio.borrow_mut().undo(false), "the stroke");
    let (field_now, unerased, _) = fractured(&studio);
    assert!(unerased.pixels().all(|grey| grey[0] == 255), "the stroke undone");
    assert!(field_now == fracture::fracture(&source, other, 200), "the field stays the new one");
    assert!(!studio.borrow().canvas.piece.can_undo(), "the seed and scale were no steps");

    // Influence is live, and no step either.
    slide(&app, "Influence", 40.0);
    assert!((fractured(&studio).2 - 0.4).abs() < 1e-6);
    assert!(!studio.borrow().canvas.piece.can_undo());

    across(&studio);
    let laid = piece(&studio);
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 1);
    assert!(piece(&studio) == laid, "committed as it stood");
}

/// A seed replays Fracture's opening seed, drawn from the studio's dice;
/// the sessions' seeds give it more than one.
#[test]
fn a_seed_replays_fracture_s_seed() {
    let opening = |seed: u64| {
        let (_app, studio, _scratch) = dealt(&[("fracture", 1)], seed, &format!("fracture-seed-{seed}"), "fracture");
        sliders(&studio)[0].1 as u32
    };
    let first = opening(5760);
    assert_eq!(first, opening(5760), "the same session, the same seed");
    let seeds: HashSet<u32> = (5760..5764).map(opening).collect();
    assert!(seeds.len() > 1, "{seeds:?}");
}

/// The pointer moved over the canvas with no press, as the view sends it
/// while the card follows, at canvas pixels (`at`).
fn hover(studio: &Rc<RefCell<Studio>>, at: (f32, f32)) {
    let mut s = studio.borrow_mut();
    let (x, y) = s.canvas.camera.to_screen(at.0, at.1);
    s.moved(x, y);
}

/// A click at `at`, canvas pixels.
fn click(studio: &Rc<RefCell<Studio>>, at: (f32, f32)) {
    drag(&mut studio.borrow_mut(), at, std::iter::empty());
}

/// `piece`'s `w` × `h` at (`x`, `y`).
fn region(piece: &RgbaImage, x: u32, y: u32, w: u32, h: u32) -> RgbaImage {
    image::imageops::crop_imm(piece, x, y, w, h).to_image()
}

/// Lift in Fracture's place: parked since [453], no spec deals it, so the
/// card is played directly, made by the kit as [438]'s test cards are.
fn lifts(id: &str, kit: Kit) -> Box<dyn zyme_deck::card::Card> {
    if id == "fracture" { Box::new(zyme_deck::card::lift::Lift::new()) } else { zyme_deck::registry::card(id, kit) }
}

/// Done when (#576, Lift, parked since [453] and played here directly): it
/// opens with Zyme Draw's take hint, Undo and Redo, nothing cut off at the
/// minimum size. A drag shows
/// its marquee; its release lifts a copy that follows the pointer with no
/// press, the carry hint showing and undo held; a click stamps it down 1:1
/// where it hangs, the source untouched, one undo step; Esc discards a
/// copy in hand; a take under 18 master pixels is a click; a second take
/// reads the copies already stamped; the commit bakes them.
#[test]
fn lift_copies_a_rectangle_and_stamps_it_down() {
    use zyme_deck::card::lift::{CARRY_HINT, TAKE_HINT};
    let kit = Kit { cards: lifts, ..kit() };
    let (app, studio, _scratch) = table_of_with(&[("fracture", 1), ("blur", 1)], 332, "lift", kit);
    place_both(&app);
    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().dealt().map(|card| card.id), Some("fracture"), "Lift in its place");
    assert_eq!(hints(&app), [TAKE_HINT]);
    assert!(sliders(&studio).is_empty());
    assert!(app.get_show_undo() && !app.get_can_undo());
    zyme_app::testing::assert_fits_at_minimum(&app);
    let blank = piece(&studio);

    // The marquee shows while it's dragged.
    {
        let mut s = studio.borrow_mut();
        let (x, y) = s.canvas.camera.to_screen(600.0, 700.0);
        s.press(x, y, false);
        let (x, y) = s.canvas.camera.to_screen(900.0, 1000.0);
        s.moved(x, y);
        assert_eq!(s.marquee().map(|rect| rect.map(f32::round)), Some([600.0, 700.0, 900.0, 1000.0]));
        s.release();
        assert_eq!(s.marquee(), None);
        assert!(s.follows(), "a copy in hand follows the pointer");
    }
    show(&app, &studio.borrow());
    assert_eq!(hints(&app), [CARRY_HINT]);
    zyme_app::testing::assert_fits_at_minimum(&app);
    assert!(!app.get_can_undo() && !app.get_can_redo(), "held while a copy is in hand");
    assert!(piece(&studio) == blank, "lifted where it lies: nothing shows yet");
    // Stripes 65 px apart moved 500 px across, over the same picture: the
    // copy differs from what it lands on, whichever picture was drawn.
    assert!(region(&blank, 600, 700, 300, 300) != region(&blank, 1100, 1600, 300, 300));
    // It follows the pointer by its offset from the release, and stamps.
    hover(&studio, (1400.0, 1900.0));
    assert!(piece(&studio) != blank, "the copy hangs where the pointer took it");
    assert!(!studio.borrow_mut().undo(false), "Undo is held");
    let hanging = piece(&studio);
    app.invoke_dispatch(KeyPress { text: "z".into(), command: true, ..KeyPress::default() });
    redo_key(&app, &studio);
    assert!(piece(&studio) == hanging && studio.borrow().follows(), "Ctrl+Z and Ctrl+Shift+Z are held too");
    click(&studio, (1400.0, 1900.0));
    show(&app, &studio.borrow());
    let stamped = piece(&studio);
    assert_eq!(hints(&app), [TAKE_HINT]);
    assert!(region(&stamped, 1100, 1600, 300, 300) == region(&blank, 600, 700, 300, 300), "1:1, where it hangs");
    assert!(region(&stamped, 600, 700, 300, 300) == region(&blank, 600, 700, 300, 300), "the source untouched");
    assert!(app.get_can_undo());
    assert!(studio.borrow_mut().undo(false));
    assert!(piece(&studio) == blank, "undo takes the copy away");
    assert!(studio.borrow_mut().undo(true));
    assert!(piece(&studio) == stamped, "redo stamps it again");

    // Esc discards a copy in hand; a small drag is a click.
    // The ground's corner over the stripes: it differs from them.
    assert!(region(&stamped, 100, 100, 300, 300) != region(&stamped, 1500, 2200, 300, 300));
    drag(&mut studio.borrow_mut(), (100.0, 100.0), [(400.0, 400.0)].into_iter());
    hover(&studio, (1800.0, 2500.0));
    assert!(piece(&studio) != stamped);
    let esc = KeyPress { text: char::from(slint::platform::Key::Escape).to_string().into(), ..KeyPress::default() };
    assert!(app.invoke_dispatch(esc.clone()), "Esc discards it");
    assert!(piece(&studio) == stamped && !studio.borrow().follows());
    assert!(!app.invoke_dispatch(esc), "with nothing in hand it passes along");
    drag(&mut studio.borrow_mut(), (100.0, 100.0), [(110.0, 112.0)].into_iter());
    assert!(!studio.borrow().follows(), "a click, not a take");

    // A take over the stamped copy takes the copy.
    drag(&mut studio.borrow_mut(), (1100.0, 1600.0), [(1400.0, 1900.0)].into_iter());
    hover(&studio, (400.0, 2800.0));
    click(&studio, (400.0, 2800.0));
    let twice = piece(&studio);
    assert!(region(&twice, 100, 2500, 300, 300) == region(&blank, 600, 700, 300, 300), "what you see is taken");

    app.invoke_deck_pressed();
    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 1);
    assert!(piece(&studio) == twice, "committed as stamped");
}

/// Ctrl+Shift+Z, Shift held as the canvas keeps it.
fn redo_key(app: &App, studio: &Rc<RefCell<Studio>>) {
    studio.borrow_mut().canvas.shift.set(true);
    app.invoke_dispatch(KeyPress { text: "Z".into(), command: true, ..KeyPress::default() });
    studio.borrow_mut().canvas.shift.set(false);
}

/// A key-down through the dispatcher, Shift as the canvas holds it.
fn press_key(app: &App, text: &str) -> bool {
    app.invoke_dispatch(KeyPress { text: text.into(), ..KeyPress::default() })
}

/// Done when (#576, Subliminal Etch): a deck spec deals it with its frame
/// at the piece's centre, 96 × 120 master pixels, shown as ants, Zyme
/// Draw's frame hint and Zoom in (named "Enter" on hover), the deck not yet
/// drawable, nothing cut off at the minimum size. A press on the frame
/// drags it, kept inside the piece; Enter dives the camera to its region
/// at 90% of the view and holds the wheel to 0.55 to 2.2 times that zoom.
/// At the grain: the grain hint, Color on a random hue (N rolls another),
/// Pixel 1 to 4 (`[` `]`), Undo and Redo, fitting the window; a stroke
/// etches squares 1:1 into the glyph, each press one step of the card's
/// own history; the commit bakes the glyph and puts the camera back.
#[test]
fn etch_dives_to_the_grain_and_etches_a_glyph() {
    use zyme_deck::card::etch::{FRAME_HINT, GLYPH, GRAIN_HINT, GRAIN_ZOOM, ZOOM_IN};
    let (app, studio, _scratch) = dealt(&[("etch", 1), ("blur", 1)], 332, "etch", "etch");
    assert_eq!(hints(&app), [FRAME_HINT]);
    let rows: Vec<ControlRow> = app.get_controls().iter().collect();
    assert_eq!((rows[1].kind, rows[1].label.as_str(), rows[1].tip.as_str()), (3, ZOOM_IN, "Enter"));
    assert!(!app.get_deck_enabled(), "the deck waits on the dive");
    assert!(!app.get_show_undo());
    assert_eq!(studio.borrow().marquee(), Some([1152.0, 1440.0, 1248.0, 1560.0]));
    zyme_app::testing::assert_fits_at_minimum(&app);

    // The frame dragged, and kept inside the piece.
    drag(&mut studio.borrow_mut(), (1200.0, 1500.0), [(1500.0, 1700.0), (1700.0, 1900.0)].into_iter());
    assert_eq!(studio.borrow().marquee(), Some([1652.0, 1840.0, 1748.0, 1960.0]));
    drag(&mut studio.borrow_mut(), (1700.0, 1900.0), [(5000.0, -400.0)].into_iter());
    assert_eq!(studio.borrow().marquee(), Some([2304.0, 0.0, 2400.0, 120.0]), "inside");
    drag(&mut studio.borrow_mut(), (2352.0, 60.0), [(1052.0, 2060.0)].into_iter());
    // A press off the frame drags nothing.
    drag(&mut studio.borrow_mut(), (200.0, 200.0), [(900.0, 900.0)].into_iter());
    assert_eq!(studio.borrow().marquee(), Some([1004.0, 2000.0, 1100.0, 2120.0]));

    // Enter dives.
    assert!(press_key(&app, "\n"));
    let (zoom, bounds, (vw, vh)) = {
        let s = studio.borrow();
        (s.canvas.camera.zoom(), s.canvas.camera.zoom_bounds(), s.canvas.camera.view())
    };
    let landed = (vw / GLYPH.0 as f32).min(vh / GLYPH.1 as f32) * 0.9;
    assert!(landed > 3.0, "one master pixel a fat square: {landed}");
    assert!((zoom - landed).abs() < 1e-3, "at the grain: {zoom}");
    assert_eq!(bounds, (landed * GRAIN_ZOOM.0, landed * GRAIN_ZOOM.1));
    assert_eq!(studio.borrow().marquee(), None);
    assert_eq!(hints(&app), [GRAIN_HINT]);
    let shown = sliders(&studio);
    assert_eq!(shown, [("Pixel", 1.0, 1.0, 4.0, "px")]);
    let rows: Vec<ControlRow> = app.get_controls().iter().collect();
    assert_eq!((rows[1].kind, rows[1].label.as_str(), rows[1].tip.as_str()), (4, "Color", "N — new hue"));
    assert!(app.get_deck_enabled() && app.get_show_undo() && !app.get_can_undo());
    zyme_app::testing::assert_fits_at_minimum(&app);
    let colour = studio.borrow().hand_colour().expect("a colour");
    assert!(press_key(&app, "n"));
    assert_ne!(studio.borrow().hand_colour(), Some(colour), "N rolls another");
    let colour = studio.borrow().hand_colour().expect("a colour");
    assert!(press_key(&app, "]") && press_key(&app, "]"));
    assert_eq!(sliders(&studio)[0].1, 3.0);
    assert!(press_key(&app, "[") && press_key(&app, "["));
    assert!(press_key(&app, "["));
    assert_eq!(sliders(&studio)[0].1, 1.0, "held to 1");

    // A stroke: (1010.5, 2010.5) is the glyph's (6, 10), on to (12, 13).
    let blank = piece(&studio);
    drag(&mut studio.borrow_mut(), (1010.5, 2010.5), [(1016.5, 2013.5)].into_iter());
    let etched = piece(&studio);
    let [r, g, b] = colour;
    for (x, y) in [(1010, 2010), (1012, 2011), (1016, 2013)] {
        assert_eq!(etched.get_pixel(x, y).0, [r, g, b, 255], "({x}, {y})");
    }
    assert!(etched.get_pixel(1010, 2013) == blank.get_pixel(1010, 2013), "only what it crossed");
    let changed = etched.pixels().zip(blank.pixels()).filter(|(a, b)| a != b).count();
    assert!(changed <= 7, "a pixel a square: {changed}");
    show(&app, &studio.borrow());
    assert!(app.get_can_undo());
    assert!(app.invoke_dispatch(KeyPress { text: "z".into(), command: true, ..KeyPress::default() }));
    assert!(piece(&studio) == blank, "undone, by the card");
    redo_key(&app, &studio);
    assert!(piece(&studio) == etched, "redone");

    app.invoke_deck_pressed();
    let s = studio.borrow();
    assert_eq!(s.canvas.piece.doc.layers.len(), 1);
    assert!(zyme_format::flatten(&s.canvas.piece.doc) == etched, "the glyph baked 1:1");
    assert_eq!(s.canvas.camera.zoom_bounds(), (0.1, 8.0), "the default band again");
}

/// The lattice Gwarp shows now, its nodes rounded to canvas pixels.
fn lattice_nodes(studio: &Rc<RefCell<Studio>>) -> Vec<(f32, f32)> {
    let guides = studio.borrow().lattice().expect("a lattice");
    guides.nodes.into_iter().map(|(x, y)| (x.round(), y.round())).collect()
}

/// The warp `warpMesh.js` draws of `piece` on a 3 × 3 lattice with each
/// node `k` moved to its place (canvas pixels), at the master's size.
fn warped(piece: &RgbaImage, moves: &[(usize, (f32, f32))]) -> RgbaImage {
    use zyme_deck::mesh::{Lattice, Point, Texture, render};
    let mut lattice = Lattice::new(3);
    for &(k, (x, y)) in moves {
        lattice.nodes[k] = Point { x: f64::from(x) / 2400.0, y: f64::from(y) / 3000.0 };
    }
    let mut out = RgbaImage::new(2400, 3000);
    render(&mut out, &Texture::new(piece.clone(), 1.0), &lattice);
    out
}

/// Done when (#780, Gwarp): a deck spec deals it with Zyme Draw's panel,
/// the description, Grid "3×3" (2 to 5), Reset, Undo and Redo, each named
/// on hover as there, nothing cut off at the minimum size, and its 4 × 4
/// lattice shown over the piece. A drag on a node bends the piece as
/// `warpMesh.js` does for that lattice, one step of the card's own
/// history; a press between nodes takes its cell's four corners; Esc
/// backs a drag out; G hides the lattice; Grid resamples it and Reset
/// flattens it, each a step; the commit bakes the warp at full size.
#[test]
fn gwarp_bends_the_piece_on_its_lattice_and_commits_it() {
    use zyme_deck::card::gwarp::{GRID_TIP, RESET_TIP};
    let (app, studio, _scratch) = dealt(&[("gwarp", 1), ("blur", 1)], 332, "gwarp", "gwarp");
    assert_eq!(hints(&app), [described("gwarp")]);
    assert_eq!(sliders(&studio), [("Grid", 3.0, 2.0, 5.0, "×3")]);
    let rows: Vec<ControlRow> = app.get_controls().iter().collect();
    assert_eq!(rows[1].tip.as_str(), GRID_TIP);
    assert_eq!((rows[2].kind, rows[2].label.as_str(), rows[2].tip.as_str()), (3, "Reset", RESET_TIP));
    assert!(app.get_show_undo() && !app.get_can_undo() && !app.get_can_redo());
    zyme_app::testing::assert_fits_at_minimum(&app);
    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 2, "the bent piece over it");
    let blank = under(&studio);
    assert!(piece(&studio) == blank, "at rest, the piece itself");
    let nodes = lattice_nodes(&studio);
    assert_eq!(nodes.len(), 16);
    assert_eq!((nodes[0], nodes[5], nodes[15]), ((0.0, 0.0), (800.0, 1000.0), (2400.0, 3000.0)));
    assert!(app.global::<CanvasState>().get_guides().starts_with("M 0.0 0.0"), "the lines shown");
    assert_eq!(app.global::<CanvasState>().get_nodes().row_count(), 16, "and the nodes");

    // A node dragged: the warp is warpMesh.js's, at the master's size.
    drag(&mut studio.borrow_mut(), (806.0, 996.0), [(1000.0, 800.0), (1106.0, 696.0)].into_iter());
    assert_eq!(lattice_nodes(&studio)[5], (1100.0, 700.0), "its offset from the press kept");
    // The drag comes in through the view, so the node lands on its target
    // only to f32 rounding (at the window's minimum size, (1100, 699.99994)):
    // the warp is checked at the node the card holds, which is that target.
    let held = studio.borrow().lattice().expect("a lattice").nodes[5];
    assert!((held.0 - 1100.0).abs() < 0.01 && (held.1 - 700.0).abs() < 0.01, "on its target: {held:?}");
    let bent = piece(&studio);
    assert!(bent == warped(&blank, &[(5, held)]), "warpMesh.js's warp");
    let (got, want) = (bent.get_pixel(1100, 700).0, blank.get_pixel(800, 1000).0);
    assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 8), "the node carries its pixel: {got:?} {want:?}");
    show(&app, &studio.borrow());
    assert!(app.get_can_undo() && !app.get_can_redo());
    assert!(app.invoke_dispatch(KeyPress { text: "z".into(), command: true, ..KeyPress::default() }));
    assert!(piece(&studio) == blank && lattice_nodes(&studio)[5] == (800.0, 1000.0), "undone, by the card");
    redo_key(&app, &studio);
    assert!(piece(&studio) == bent, "redone");

    // A press between nodes takes the cell: its four corners move together.
    drag(&mut studio.borrow_mut(), (2000.0, 2500.0), [(2050.0, 2450.0)].into_iter());
    let moved = lattice_nodes(&studio);
    assert_eq!(
        [moved[10], moved[11], moved[14], moved[15]],
        [(1650.0, 1950.0), (2450.0, 1950.0), (1650.0, 2950.0), (2450.0, 2950.0)]
    );
    assert_eq!(moved[5], (1100.0, 700.0));

    // Esc backs a drag out, and otherwise passes along.
    let esc = KeyPress { text: char::from(slint::platform::Key::Escape).to_string().into(), ..KeyPress::default() };
    let before = piece(&studio);
    {
        let mut s = studio.borrow_mut();
        let (x, y) = s.canvas.camera.to_screen(0.0, 0.0);
        s.press(x, y, false);
        let (x, y) = s.canvas.camera.to_screen(300.0, 300.0);
        s.moved(x, y);
    }
    assert_eq!(lattice_nodes(&studio)[0], (300.0, 300.0));
    assert!(app.invoke_dispatch(esc.clone()), "Esc backs it out");
    studio.borrow_mut().release();
    assert_eq!(lattice_nodes(&studio)[0], (0.0, 0.0));
    assert!(piece(&studio) == before, "as it was");
    assert!(!app.invoke_dispatch(esc), "with no drag it passes along");

    // G hides the lattice; the handles stay live.
    assert!(press_key(&app, "g"));
    assert_eq!(studio.borrow().lattice().map(|guides| guides.nodes.len()), Some(0));
    assert_eq!(app.global::<CanvasState>().get_guides(), "");
    assert!(press_key(&app, "g"));
    assert_eq!(lattice_nodes(&studio).len(), 16);

    // Grid resamples the bend onto 6 × 6 nodes, a step; Reset flattens it.
    slide(&app, "Grid", 5.0);
    assert_eq!(sliders(&studio), [("Grid", 5.0, 2.0, 5.0, "×5")]);
    assert_eq!(lattice_nodes(&studio).len(), 36);
    assert!(studio.borrow_mut().undo(false));
    assert_eq!(sliders(&studio), [("Grid", 3.0, 2.0, 5.0, "×3")], "undo crosses the grid change");
    assert!(piece(&studio) == before);
    app.invoke_control_chosen(row_of(&app, "Reset"), 0);
    assert!(piece(&studio) == blank, "flat again");
    app.invoke_control_chosen(row_of(&app, "Reset"), 0);
    assert!(studio.borrow_mut().undo(false), "one step: a flat Reset is none");
    assert!(piece(&studio) == before);

    app.invoke_deck_pressed();
    let s = studio.borrow();
    assert_eq!(s.canvas.piece.doc.layers.len(), 1);
    assert!(zyme_format::flatten(&s.canvas.piece.doc) == before, "baked at full size");
    assert_eq!(s.lattice(), None, "the lattice comes off");
}
