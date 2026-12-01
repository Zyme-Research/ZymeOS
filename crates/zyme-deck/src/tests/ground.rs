//! [443]: the ground picker, Zyme Draw's `GroundPicker.jsx`. The opening
//! chooses the colour its placement sits on; it is the master's pixels
//! from then on, carried to the export, and each new composition opens
//! on paper white again.

use zyme_deck::ground::{PAPER, SWATCHES};

use super::*;

/// The flattened piece's pixel at `(x, y)`.
fn master_at(studio: &Rc<RefCell<Studio>>, x: u32, y: u32) -> [u8; 4] {
    zyme_format::flatten(&studio.borrow().canvas.piece.doc).get_pixel(x, y).0
}

/// The one picture the session wrote, read back.
fn exported(scratch: &Scratch) -> RgbaImage {
    let written: Vec<PathBuf> =
        std::fs::read_dir(scratch.output()).expect("output").map(|entry| entry.expect("entry").path()).collect();
    assert_eq!(written.len(), 1, "{written:?}");
    image::open(&written[0]).expect("the export").to_rgba8()
}

/// A short session at its opening's placement: a deck of one Blur.
fn at_the_placement(name: &str) -> (App, Rc<RefCell<Studio>>, Scratch) {
    let (app, studio, scratch) = table_of(&[("blur", 1)], 443, name);
    assert!(!app.get_ground_shown(), "no ground on the opening grid");
    step(&app);
    assert_eq!(app.get_phase_title(), "PLACEMENT");
    (app, studio, scratch)
}

/// Played to the Plinth with nothing else done.
fn to_the_end(app: &App) {
    for _ in 0..50 {
        if !step(app) {
            break;
        }
    }
    assert_eq!(app.get_phase_title(), "FINISHED");
}

/// Done when: a session can be made on each of Zyme Draw's grounds, and
/// a free colour, and the master and the export carry it.
#[test]
fn a_session_is_made_on_each_ground_and_the_export_carries_it() {
    let custom = [0x12, 0xab, 0xef];
    let grounds = SWATCHES.iter().map(|swatch| swatch.colour).chain([custom]);
    for (n, colour) in grounds.enumerate() {
        let (app, studio, scratch) = at_the_placement(&format!("ground-{n}"));
        assert!(app.get_ground_shown());
        assert_eq!(app.get_ground_swatches().row_count(), 8);
        if n < SWATCHES.len() {
            app.invoke_ground_swatch(n as i32);
            assert_eq!(app.get_ground_chosen(), n as i32, "the swatch is ringed");
        } else {
            app.invoke_ground_picked("#12ABEF".into());
            assert_eq!(app.get_ground_chosen(), -1, "a free colour is no swatch");
        }
        assert_eq!(app.get_ground_hex(), card::hex(colour));
        let [r, g, b] = colour;
        let ground = [r, g, b, 255];
        assert_eq!(master_at(&studio, 0, 0), ground, "the master is the ground under the pictures");
        assert_eq!(master_at(&studio, SIZE.0 - 1, SIZE.1 - 1), ground);
        to_the_end(&app);
        let piece = exported(&scratch);
        assert_eq!(piece.dimensions(), SIZE);
        assert_eq!(piece.get_pixel(0, 0).0, ground, "the export carries it");
        assert_eq!(piece.get_pixel(SIZE.0 - 1, 0).0, ground);
    }
}

/// The picker is the opening's alone (Zyme Draw's `!returning`): gone
/// once the opening is drawn, at the stash's return and on the Plinth;
/// Undo doesn't take a ground back, as `fillMaster` is no mask step;
/// hex that isn't a colour changes nothing; and a new composition opens
/// on paper white again, as Zyme Draw's restart sets it.
#[test]
fn the_ground_is_the_opening_s_and_a_new_composition_is_paper_again() {
    let (app, studio, _scratch) = at_the_placement("ground-only");
    assert_eq!((app.get_ground_chosen(), app.get_ground_hex().as_str()), (0, "#ffffff"), "Paper, by default");
    assert!(work(&app, &studio), "a stroke at the placement");
    app.invoke_ground_swatch(4);
    assert!(studio.borrow_mut().undo(false), "the stroke undone");
    assert_eq!(app.get_ground_chosen(), 4, "the ground stays");
    assert_eq!(master_at(&studio, 0, 0), [0x14, 0x16, 0x1a, 255]);
    app.invoke_ground_picked("not a colour".into());
    app.invoke_ground_swatch(99);
    assert_eq!(app.get_ground_chosen(), 4, "nothing changed");
    // Drawn: the ground is baked in, and nothing chooses it any more.
    app.invoke_deck_pressed();
    assert!(!app.get_ground_shown(), "not after the opening");
    assert!(!studio.borrow_mut().set_ground(PAPER));
    assert_eq!(master_at(&studio, 0, 0), [0x14, 0x16, 0x1a, 255]);
    for _ in 0..50 {
        if app.get_phase_title() == "FINISHED" {
            break;
        }
        assert!(!app.get_ground_shown(), "{} shows no ground", app.get_phase_title());
        step(&app);
    }
    assert!(!app.get_ground_shown());
    app.invoke_primary_pressed();
    step(&app);
    assert_eq!(app.get_phase_title(), "PLACEMENT");
    assert_eq!((app.get_ground_chosen(), app.get_ground_hex().as_str()), (0, "#ffffff"), "Paper again");
    assert_eq!(master_at(&studio, 0, 0), [255, 255, 255, 255]);
}
