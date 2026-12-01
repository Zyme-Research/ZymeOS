//! [438]: the rest of Zyme Draw's registry (`cards/registry.jsx`) in the
//! `Card` trait, each piece proved by a card of the tests' own, dealt in a
//! built image card's place through the kit (`Kit::cards`). No card is
//! built for them, and the house deck is the one it was: the cards to come
//! ([328]–[333]) port a card and nothing else.
//!
//! - G-57, a round held open on the commit's result (`postCommitReview`):
//!   `Reviewer`, and `Restorer`, whose commit's work runs on the worker.
//! - G-58 and G-43, a random opening and the colour seed with N (`randomize`,
//!   `color`): `Seeded`.
//! - G-59, the card's own keys ahead of the shared ones (`hotkeys`): `Keyed`.
//! - G-61, a brush with no Arrange (`MaskBrushControls`, `BrushSliders`):
//!   `Erasing` and `Smearing`.
//! - G-60, the camera commanded (`nav.focusRect`, `setZoomBounds`): `Diving`.
//! - [332], a card's own Undo and Redo (`info.undo`, `info.redo`): `Historian`.

use image::{GrayImage, Luma, Rgba};
use zyme_canvas::Kind;
use zyme_deck::card::graft::MaskModes;
use zyme_deck::card::reveal::Brush;
use zyme_deck::card::{
    self, Answer, COMMITTED, CONTINUE, Canvas, Card, Ctx, Gate, Hotkey, Job, Picture, Reply, Review, Rgb, TOOLS,
    hue_colour,
};
use zyme_deck::deck::Session;
use zyme_deck::studio::{COMMITTING, REVIEW_ACTION, REVIEW_HINT};
use zyme_format::{Layer, Mask};

use super::*;

/// The image cards the house deck deals, whose place a test card takes.
const IMAGE_CARDS: [&str; 6] = ["ghost", "stain", "stamp", "blur", "dust", "hue"];

/// Deck at the table with `cards` for its registry, stepped on to the first
/// round one of `ids` is dealt in, its card begun.
fn dealt_in(
    seed: u64,
    name: &str,
    ids: &[&str],
    cards: fn(&str, Kit) -> Box<dyn Card>,
) -> (App, Rc<RefCell<Studio>>, Scratch) {
    let (app, studio, scratch) = table_with(seed, name, Kit { cards, ..kit() });
    for _ in 0..200 {
        if studio.borrow().dealt().is_some_and(|card| ids.contains(&card.id)) {
            return (app, studio, scratch);
        }
        assert!(step(&app), "{name}: a test card was dealt before the piece ended");
    }
    panic!("{name}: no test card dealt");
}

/// The first round a test card is dealt in, in an image card's place.
fn dealt(seed: u64, name: &str, cards: fn(&str, Kit) -> Box<dyn Card>) -> (App, Rc<RefCell<Studio>>, Scratch) {
    dealt_in(seed, name, &IMAGE_CARDS, cards)
}

/// The panel's hint rows as they read.
fn hints(app: &App) -> Vec<String> {
    app.get_controls().iter().filter(|row| row.kind == 0).map(|row| row.label.to_string()).collect()
}

/// A key-down as the dispatcher has it.
fn key(text: &str, shift: bool, command: bool) -> canvas_keys::KeyPress {
    canvas_keys::KeyPress { text: text.to_owned(), command, shift, alt: false, repeat: false, typing: false }
}

/// `pixels` laid over the piece as a layer of its own, at the canvas's
/// top left, with a white mask: what a card's commit or `landed` leaves.
fn lay(canvas: &mut Canvas, pixels: RgbaImage) -> usize {
    let mut doc = card::take_doc(canvas);
    let (width, height) = pixels.dimensions();
    let mut layer = Layer::new("test", pixels);
    layer.mask = Some(Mask::new(0, 0, GrayImage::from_pixel(width, height, Luma([255])), 0));
    doc.layers.push(layer);
    let index = doc.layers.len() - 1;
    card::reopen(canvas, doc);
    index
}

/// The piece's pixel at (`x`, `y`), flattened.
fn piece_at(studio: &Rc<RefCell<Studio>>, x: u32, y: u32) -> [u8; 4] {
    zyme_format::flatten(&studio.borrow().canvas.piece.doc).get_pixel(x, y).0
}

// G-57: a round held open on its result.

/// A card whose commit marks the piece red in its corner and holds the
/// round open on it, as Closer's crop does.
struct Reviewer;

impl Card for Reviewer {
    fn begin(&mut self, _ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {}

    fn commit(&mut self, ctx: Ctx) {
        lay(ctx.canvas, RgbaImage::from_pixel(200, 200, Rgba([255, 0, 0, 255])));
    }

    fn review(&self) -> Option<Review> {
        Some(Review { label: CONTINUE, wait: "" })
    }

    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        vec![Control::Hint("Draw from the deck to commit it.".to_owned())]
    }
}

fn reviewers(id: &str, kit: Kit) -> Box<dyn Card> {
    if IMAGE_CARDS.contains(&id) { Box::new(Reviewer) } else { zyme_deck::registry::card(id, kit) }
}

/// Done when (G-57): the deck commits the card in full (its own commit,
/// the flatten, the state kept), then the round holds open on the result:
/// the deck inert with Zyme Draw's lines, the panel its `committedNote`,
/// nothing in hand to work, no key reaching the card, Enter drawing
/// nothing, and Continue in the canvas area, which fits at the window's
/// minimum size and alone deals the next card.
#[test]
fn a_card_holds_its_round_open_on_the_commit() {
    let (app, studio, _scratch) = dealt(438, "review", reviewers);
    assert!(app.get_deck_enabled());
    assert_eq!(app.get_review_continue(), "", "no Continue before the commit");
    let (deals, states) = (app.get_deals(), studio.borrow().states().len());
    let dealt = studio.borrow().dealt();
    app.invoke_deck_pressed();
    assert_eq!(app.get_deals(), deals, "held open: nothing dealt");
    assert_eq!(studio.borrow().dealt(), dealt, "the same card in hand");
    assert_eq!(app.get_review_continue(), "Continue");
    assert_eq!(app.get_review_wait(), "");
    assert!(!app.get_deck_enabled(), "the deck is inert");
    assert_eq!(app.get_deck_hint(), REVIEW_HINT);
    assert_eq!(app.get_deck_action(), REVIEW_ACTION);
    assert_eq!(hints(&app), [COMMITTED]);
    assert!(!app.get_show_undo());
    // Committed in full: the card's own mark in the piece, flattened, and
    // its state kept.
    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 1, "flattened");
    assert_eq!(piece_at(&studio, 50, 50), [255, 0, 0, 255]);
    assert_eq!(studio.borrow().states().len(), states + 1);
    assert_eq!(studio.borrow().tool(), None, "nothing to work");
    zyme_app::testing::assert_fits_at_minimum(&app);
    // Enter is the deck's, and the deck is inert: Continue is click-only.
    app.invoke_dispatch(enter());
    app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
    assert_eq!(app.get_deals(), deals);
    assert_eq!(app.get_review_continue(), "Continue");
    assert!(studio.borrow().hotkeys().is_empty() && !studio.borrow().has_colour());
    app.invoke_review_continued();
    assert_eq!(app.get_deals(), deals + 1, "Continue deals the next card");
    assert_eq!(app.get_review_continue(), "");
    assert_eq!(studio.borrow().states().len(), states + 1, "and commits nothing twice");
}

/// G-57 with Shift+R ([430]): a round held open on its result ends cleanly
/// on a restart, the piece let go, back at the opening grid with no
/// Continue left over.
#[test]
fn a_restart_ends_a_held_round_cleanly() {
    let (app, studio, _scratch) = dealt(438, "review-restart", reviewers);
    app.invoke_deck_pressed();
    assert_eq!(app.get_review_continue(), "Continue");
    assert!(shift_r(&app, &studio), "Shift+R is taken");
    assert!(app.get_grid_open(), "the opening grid");
    assert_eq!(app.get_review_continue(), "");
    assert_eq!(studio.borrow().states().len(), 0);
    assert_eq!(piece_at(&studio, 50, 50), [255, 255, 255, 255], "the ground again");
    assert!(studio.borrow_mut().continue_review().is_none(), "nothing to continue");
}

/// What `Restorer` says while its commit's work runs: Deeper's.
const RESTORING: &str = "Restoring detail into the enlargement…";

/// A card whose commit leaves work for the worker, as Deeper's detail pass
/// does: the worker answers with a grey, which `landed` lays into the
/// piece before the flatten.
struct Restorer;

impl Card for Restorer {
    fn begin(&mut self, _ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {}

    fn commit_work(&mut self, _ctx: Ctx) -> Option<Job> {
        Some(Box::new(|| -> Answer { Box::new(77_u8) }))
    }

    fn landed(&mut self, ctx: Ctx, answer: Answer) {
        let grey = answer.downcast::<u8>().map_or(0, |grey| *grey);
        lay(ctx.canvas, RgbaImage::from_pixel(200, 200, Rgba([grey, grey, grey, 255])));
    }

    fn review(&self) -> Option<Review> {
        Some(Review { label: CONTINUE, wait: RESTORING })
    }

    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        Vec::new()
    }
}

fn restorers(id: &str, kit: Kit) -> Box<dyn Card> {
    if IMAGE_CARDS.contains(&id) { Box::new(Restorer) } else { zyme_deck::registry::card(id, kit) }
}

/// G-57's wait line: while a slow commit's work runs, the deck says
/// "Committing…" and can't be drawn, and the card's line stands in the
/// canvas area's corner (fitting at the window's minimum size), Continue
/// not yet there; the work's answer lands in the piece before the flatten,
/// then the round holds open. A restart meanwhile drops the answer.
#[test]
fn a_slow_commit_says_why_while_it_runs() {
    let (app, studio, _scratch) = dealt(438, "review-wait", restorers);
    let work = studio.borrow_mut().draw_pressed();
    assert!(matches!(work, Some(Work::Card { .. })), "the commit's work, for the worker");
    show(&app, &studio.borrow());
    assert_eq!(app.get_review_wait(), RESTORING);
    assert_eq!(app.get_review_continue(), "");
    assert_eq!(app.get_deck_hint(), COMMITTING);
    assert!(!app.get_deck_enabled());
    zyme_app::testing::assert_fits_at_minimum(&app);
    perform(&app, &studio, work);
    assert_eq!(app.get_review_wait(), "");
    assert_eq!(app.get_review_continue(), "Continue");
    assert_eq!(piece_at(&studio, 50, 50), [77, 77, 77, 255], "landed before the flatten");
    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 1);

    let (app, studio, _scratch) = dealt(438, "review-wait-restart", restorers);
    let late = studio.borrow_mut().draw_pressed().map(Work::run);
    assert!(shift_r(&app, &studio));
    let next = late.and_then(|done| studio.borrow_mut().finish(done));
    assert!(next.is_none(), "the old answer is dropped");
    show(&app, &studio.borrow());
    assert!(app.get_grid_open());
    assert_eq!(app.get_review_continue(), "");
    assert_eq!(piece_at(&studio, 50, 50), [255, 255, 255, 255]);
}

// G-58 and G-43: a random opening, and the colour seed with N.

/// A card with a colour control and a random opening, as Steep's and
/// Fracture's: it says what it opened on, and counts N's rolls.
struct Seeded {
    colour: Rgb,
    seed: u32,
    rolls: u32,
}

impl Card for Seeded {
    fn begin(&mut self, _ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {}

    fn randomize(&mut self, dice: &mut fastrand::Rng) {
        self.seed = dice.u32(0..100);
    }

    fn colour(&self) -> Option<Rgb> {
        Some(self.colour)
    }

    fn seed_colour(&mut self, colour: Rgb) {
        self.colour = colour;
    }

    fn update(&mut self, _ctx: Ctx, input: Input) -> Reply {
        let Input::Colour(colour) = input else { return Reply::Nothing };
        self.colour = colour;
        self.rolls += 1;
        Reply::Changed
    }

    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let [r, g, b] = self.colour;
        vec![Control::Hint(format!("#{r:02x}{g:02x}{b:02x} seed {} rolls {}", self.seed, self.rolls))]
    }
}

fn seeded(id: &str, kit: Kit) -> Box<dyn Card> {
    // The registry's placeholder colour, which the seed replaces.
    let card = Seeded { colour: [0xa0, 0x6a, 0x3a], seed: 1000, rolls: 0 };
    if IMAGE_CARDS.contains(&id) { Box::new(card) } else { zyme_deck::registry::card(id, kit) }
}

/// What `Seeded` says: its colour, its seed and N's rolls.
fn opened(app: &App) -> (Rgb, u32, u32) {
    let hint = hints(app).into_iter().next().expect("the card's line");
    let words: Vec<&str> = hint.split(' ').collect();
    let hex = u32::from_str_radix(words[0].trim_start_matches('#'), 16).expect("hex");
    let [_, r, g, b] = hex.to_be_bytes();
    ([r, g, b], words[2].parse().expect("seed"), words[4].parse().expect("rolls"))
}

/// Done when (G-58, G-43): a card with a colour control opens on a random
/// hue at Zyme Draw's 65% saturation and 55% lightness, never its
/// placeholder, and its own random opening is drawn as it's dealt; N rolls
/// another hue while it's in hand, and no other card takes N.
#[test]
fn a_colour_opens_on_a_random_hue_and_n_rolls_another() {
    assert_eq!(hue_colour(0), [215, 66, 66], "#d74242, Zyme Draw's red at 0°");
    assert_eq!(hue_colour(120), [66, 215, 66]);
    assert_eq!(hue_colour(240), [66, 66, 215]);
    let wheel: Vec<Rgb> = (0..360).map(hue_colour).collect();
    let (app, studio, _scratch) = dealt(438, "colour", seeded);
    let (colour, seed, rolls) = opened(&app);
    assert_ne!(colour, [0xa0, 0x6a, 0x3a], "never the placeholder");
    assert!(wheel.contains(&colour), "a hue on Zyme Draw's wheel: {colour:?}");
    assert!(seed < 100, "randomized as it was dealt");
    assert_eq!(rolls, 0);
    let n = key("n", false, false);
    assert_eq!(dispatch(&n, &studio.borrow(), false), Some(Command::Recolour));
    assert!(app.invoke_dispatch(KeyPress { text: "n".into(), ..KeyPress::default() }));
    let (rolled, again, rolls) = opened(&app);
    assert_eq!((again, rolls), (seed, 1), "N rolls the colour alone");
    assert!(wheel.contains(&rolled));
    assert_ne!(rolled, colour, "another hue");
    // The next of its kind dealt opens afresh: its own hue, no rolls.
    app.invoke_deck_pressed();
    for _ in 0..200 {
        if studio.borrow().dealt().is_some_and(|card| IMAGE_CARDS.contains(&card.id)) {
            break;
        }
        assert!(step(&app), "another was dealt");
    }
    let (next, _, rolls) = opened(&app);
    assert!(wheel.contains(&next) && rolls == 0, "{next:?}, {rolls}");
    // N is a built card's key only while it has a colour (Steep's, Rails').
    let (_app, house, _scratch) = table(438, "colour-house");
    for _ in 0..200 {
        let colour = house.borrow().has_colour();
        assert_eq!(dispatch(&n, &house.borrow(), false), colour.then_some(Command::Recolour));
        if !step(&_app) {
            break;
        }
    }
}

// G-59: the card's own keys.

/// A card with keys of its own, as Gwarp's G and Esc and Etch's Enter and
/// brackets: G shows its marks (and either case takes it), Esc hides them
/// only while they show (else it's passed along), Enter confirms once,
/// then belongs to the deck again, and `]` is a key Zyme Draw's sheet
/// lists.
#[derive(Default)]
struct Keyed {
    marks: bool,
    confirmed: bool,
    pixel: u32,
}

impl Card for Keyed {
    fn begin(&mut self, _ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {}

    fn hotkeys(&self) -> Vec<Hotkey> {
        let mut keys = vec![
            Hotkey { key: 'g', shift: None, name: "marks", sheet: false },
            Hotkey { key: ']', shift: Some(false), name: "bigger", sheet: true },
        ];
        if self.marks {
            keys.push(Hotkey {
                key: char::from(slint::platform::Key::Escape),
                shift: None,
                name: "hide",
                sheet: false,
            });
        }
        if !self.confirmed {
            keys.push(Hotkey {
                key: char::from(slint::platform::Key::Return),
                shift: None,
                name: "confirm",
                sheet: true,
            });
        }
        keys
    }

    fn update(&mut self, _ctx: Ctx, input: Input) -> Reply {
        match input {
            Input::Hotkey("marks") => self.marks = !self.marks,
            Input::Hotkey("hide") => self.marks = false,
            Input::Hotkey("confirm") => self.confirmed = true,
            Input::Hotkey("bigger") => self.pixel += 1,
            _ => return Reply::Nothing,
        }
        Reply::Changed
    }

    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        vec![Control::Hint(format!("marks {} confirmed {} pixel {}", self.marks, self.confirmed, self.pixel))]
    }

    // A brush in hand, so `]` would otherwise be the brush's size.
    fn tool(&self) -> Option<Kind> {
        Some(Kind::Blur)
    }
}

fn keyed(id: &str, kit: Kit) -> Box<dyn Card> {
    if IMAGE_CARDS.contains(&id) { Box::<Keyed>::default() } else { zyme_deck::registry::card(id, kit) }
}

/// Done when (G-59): the card's own keys are dispatched ahead of the
/// shared ones (`]` before the brush's size, Enter before the deck's, Esc
/// before the deselect), beyond single letters, either case of a letter
/// whose Shift isn't asked; a key it doesn't list now is passed along, as
/// Zyme Draw's `run` returning false; Ctrl never matches. Each key Zyme
/// Draw's Keys sheet lists is on Deck's; the ones it leaves out aren't held
/// to it.
#[test]
fn a_card_s_own_keys_come_before_the_shared_ones() {
    let (app, studio, _scratch) = dealt(438, "keys", keyed);
    let taken = |press: &canvas_keys::KeyPress| dispatch(press, &studio.borrow(), false);
    let esc = char::from(slint::platform::Key::Escape).to_string();
    assert_eq!(taken(&key("g", false, false)), Some(Command::Hotkey("marks")));
    assert_eq!(taken(&key("G", true, false)), Some(Command::Hotkey("marks")), "Shift either way");
    assert_eq!(taken(&key("]", false, false)), Some(Command::Hotkey("bigger")), "ahead of the brush's size");
    assert!(matches!(taken(&key("]", false, true)), Some(Command::Canvas(_)) | None), "never with Ctrl");
    assert_eq!(taken(&key("\n", false, false)), Some(Command::Hotkey("confirm")), "ahead of the deck");
    assert_eq!(taken(&key(&esc, false, false)), None, "Esc isn't listed yet: passed along");
    let deals = app.get_deals();
    assert!(app.invoke_dispatch(KeyPress { text: "g".into(), ..KeyPress::default() }));
    assert_eq!(hints(&app), ["marks true confirmed false pixel 0"]);
    assert_eq!(taken(&key(&esc, false, false)), Some(Command::Hotkey("hide")));
    assert!(app.invoke_dispatch(escape()));
    assert!(app.invoke_dispatch(KeyPress { text: "]".into(), ..KeyPress::default() }));
    assert!(app.invoke_dispatch(enter()));
    assert_eq!(hints(&app), ["marks false confirmed true pixel 1"]);
    assert_eq!(app.get_deals(), deals, "Enter was the card's");
    // Confirmed, Enter is the deck's again.
    assert_eq!(taken(&key("\n", false, false)), Some(Command::Draw));
    // The sheet: G isn't on Zyme Draw's, so isn't held to Deck's; `]` and
    // Enter are, and are there.
    let listed: HashSet<String> = sheet().into_iter().map(|(keys, _)| keys).collect();
    for (press, held) in [(key("g", false, false), false), (key("]", false, false), true)] {
        let command = taken(&press).expect("taken");
        assert_eq!(on_zyme_draw_s_sheet(command, &studio.borrow()), held, "{:?}", press.text);
        assert!(!held || listed.contains(&sheet_label(&press)), "{:?} is on the sheet", press.text);
    }
}

// G-61: a brush with no Arrange.

/// A card whose mask brush is always in hand, as Fracture's and Transfer's
/// (`MaskBrushControls`): its own layer over the piece, Erase and Restore
/// with no Arrange, opening on Erase at 60 px.
struct Erasing {
    modes: MaskModes,
    brush: Brush,
    layer: usize,
}

impl Card for Erasing {
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        let (width, height) = ctx.canvas.piece.size();
        self.layer = lay(ctx.canvas, RgbaImage::from_pixel(width, height, Rgba([0, 0, 255, 255])));
        self.brush = Brush::sliders(Kind::Brush, ctx.canvas, 60.0, 1.0);
        self.modes.open(ctx.canvas);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        if self.brush.update(ctx.canvas, input) {
            return Reply::Changed;
        }
        self.modes.update(ctx.canvas, input).unwrap_or(Reply::Nothing)
    }

    fn controls(&self, canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let mut rows = vec![self.modes.row()];
        rows.extend(self.brush.rows(canvas));
        rows
    }

    fn tool(&self) -> Option<Kind> {
        Some(self.modes.tool())
    }

    fn placed(&self, _canvas: &Canvas) -> std::ops::Range<usize> {
        self.layer..self.layer + 1
    }
}

fn erasing(id: &str, kit: Kit) -> Box<dyn Card> {
    let card = Erasing { modes: MaskModes::brushing(), brush: Brush::new(Kind::Brush), layer: 0 };
    if IMAGE_CARDS.contains(&id) { Box::new(card) } else { zyme_deck::registry::card(id, kit) }
}

/// The panel's mode row, as its names and the one chosen.
fn mode_row(app: &App) -> Option<(Vec<String>, i32)> {
    app.get_controls()
        .iter()
        .find(|row| row.kind == 2 && row.options.iter().any(|name| name == "Erase"))
        .map(|row| (row.options.iter().map(|name| name.to_string()).collect(), row.chosen))
}

/// Done when (G-61, [442]): a card's mask brush opens in hand on Erase, its row
/// Erase, Restore and Soften with no Arrange, the brush block under it at the
/// card's own size; W does nothing, X swaps, and a stroke erases its
/// layer's mask from the first press, with no picking a picture first.
#[test]
fn a_mask_brush_opens_on_erase_with_no_arrange() {
    let (app, studio, _scratch) = dealt(438, "no-arrange", erasing);
    let erase_restore = vec!["Erase".to_owned(), "Restore".to_owned(), "Soften".to_owned()];
    assert_eq!(mode_row(&app), Some((erase_restore.clone(), 0)));
    assert_eq!(studio.borrow().tool(), Some(Kind::Brush), "the brush in hand from the deal");
    let size = app.get_controls().iter().find(|row| row.label == "Size").map(|row| row.value);
    assert_eq!(size, Some(60.0));
    let strength = app.get_controls().iter().find(|row| row.label == "Strength").map(|row| (row.value, row.minimum));
    assert_eq!(strength, Some((100.0, 5.0)));
    let letter = |text: &str| app.invoke_dispatch(KeyPress { text: text.into(), ..KeyPress::default() });
    letter("w");
    assert_eq!(mode_row(&app), Some((erase_restore.clone(), 0)), "W: nothing to arrange");
    assert_eq!(studio.borrow().tool(), Some(Kind::Brush));
    letter("x");
    assert_eq!(mode_row(&app), Some((erase_restore.clone(), 1)), "X: Restore");
    letter("x");
    assert_eq!(mode_row(&app), Some((erase_restore, 0)), "X: Erase again");
    assert!(work(&app, &studio), "a stroke");
    let s = studio.borrow();
    let mask = s.canvas.piece.doc.layers.last().and_then(|layer| layer.mask.as_ref()).expect("its mask");
    assert!(mask.pixels().pixels().any(|grey| grey.0[0] < 128), "erased");
}

/// A one-op brush with nothing to switch between (Smieer's, `BrushSliders`
/// with no op row), at its own opening: Size 120, Strength 60% (5 to 100,
/// whatever the tool), Soft / Hard and Softness; no mode row, W, E, R and X
/// doing nothing, H still swapping Soft and Hard.
#[test]
fn a_one_op_brush_is_the_sliders_alone() {
    let mut canvas = Canvas::new(&TOOLS, Gate { open: true }, zyme_deck::studio::SIZE);
    let mut brush = Brush::sliders(Kind::Noise, &mut canvas, 120.0, 0.6);
    canvas.choose_tool(Kind::Noise);
    let rows: Vec<(Option<&str>, f32, f32)> = brush
        .rows(&canvas)
        .iter()
        .map(|row| match *row {
            Control::Slider { key, value, min, .. } => (Some(key), value, min),
            Control::Modes { key, chosen, .. } => (Some(key), chosen as f32, 0.0),
            _ => (None, 0.0, 0.0),
        })
        .collect();
    assert_eq!(
        rows,
        [
            (Some("size"), 120.0, 6.0),
            (Some("strength"), 60.0, 5.0),
            (Some("hardness"), 0.0, 0.0),
            (Some("softness"), 50.0, 0.0)
        ]
    );
    let labels: Vec<&str> = brush
        .rows(&canvas)
        .iter()
        .filter_map(|row| if let Control::Slider { label, .. } = row { Some(*label) } else { None })
        .collect();
    assert_eq!(labels, ["Size", "Strength", "Softness"], "Strength, not an effect's Influence");
    for letter in ['w', 'e', 'r', 'x'] {
        assert!(!brush.update(&mut canvas, Input::Key(letter)), "{letter}: no ops to switch");
    }
    assert!(brush.update(&mut canvas, Input::Key('h')));
    assert_eq!(canvas.settings().softness, 0.0, "Hard");
}

// G-60: the camera commanded.

/// A card that dives to a square of the canvas and narrows the zoom's band
/// around where it landed, as Etch dives to the grain.
struct Diving;

impl Card for Diving {
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        if let Some(zoom) = ctx.canvas.camera.focus([1150.0, 1450.0, 100.0, 100.0], 0.9) {
            ctx.canvas.camera.set_zoom_bounds(Some((zoom * 0.5, zoom * 2.0)));
        }
    }

    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        Vec::new()
    }
}

fn diving(id: &str, kit: Kit) -> Box<dyn Card> {
    if id == "hue" { Box::new(Diving) } else { zyme_deck::registry::card(id, kit) }
}

/// Done when (G-60): a card commands the camera from its `begin`, framing
/// a square of the canvas past the wheel's usual band and holding the
/// wheel to a band around it; the commit puts both back, the canvas fitted
/// and the band the default, so neither outlives the round.
#[test]
fn a_card_commands_the_camera_for_its_round() {
    let (app, studio, _scratch) = {
        let (app, studio, scratch) = table_with(430, "camera", Kit { cards: diving, ..kit() });
        studio.borrow_mut().canvas.camera.set_view(900.0, 800.0);
        for _ in 0..200 {
            if studio.borrow().dealt().is_some_and(|card| card.id == "hue") {
                break;
            }
            assert!(step(&app), "Hue was dealt");
        }
        (app, studio, scratch)
    };
    let (view, fitted) = {
        let s = studio.borrow();
        let (vw, vh) = s.canvas.camera.view();
        ((vw, vh), (vw / SIZE.0 as f32).min(vh / SIZE.1 as f32) * 0.9)
    };
    let landed = (view.0 / 100.0).min(view.1 / 100.0) * 0.9;
    let zoom = studio.borrow().canvas.camera.zoom();
    assert!((zoom - landed).abs() < 1e-3, "dived: {zoom} for {landed}");
    let centre = studio.borrow().canvas.camera.to_screen(1200.0, 1500.0);
    assert!((centre.0 - view.0 / 2.0).abs() < 0.5 && (centre.1 - view.1 / 2.0).abs() < 0.5, "{centre:?}");
    assert_eq!(studio.borrow().canvas.camera.zoom_bounds(), (landed * 0.5, landed * 2.0));
    {
        let mut s = studio.borrow_mut();
        (0..200).for_each(|_| s.canvas.camera.wheel((450.0, 400.0), 120.0));
        assert!((s.canvas.camera.zoom() - landed * 2.0).abs() < 1e-3, "held to the band, past the default 8");
        (0..200).for_each(|_| s.canvas.camera.wheel((450.0, 400.0), -120.0));
        assert!((s.canvas.camera.zoom() - landed * 0.5).abs() < 1e-3);
    }
    app.invoke_deck_pressed();
    let s = studio.borrow();
    assert_eq!(s.canvas.camera.zoom_bounds(), (0.1, 8.0), "the default band again");
    assert!((s.canvas.camera.zoom() - fitted).abs() < 1e-4, "fitted again: {}", s.canvas.camera.zoom());
}

/// A card that keeps its own history of steps, as Gwarp's lattice does:
/// a button press is a step, and Undo and Redo are its own.
#[derive(Default)]
struct Historian {
    done: u32,
    undone: u32,
}

impl Card for Historian {
    fn begin(&mut self, _ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {}

    fn update(&mut self, _ctx: Ctx, input: card::Input) -> Reply {
        if let card::Input::Choose { key: "step", .. } = input {
            (self.done, self.undone) = (self.done + 1, 0);
            return Reply::Changed;
        }
        Reply::Nothing
    }

    fn history(&self, _canvas: &Canvas) -> Option<(bool, bool)> {
        Some((self.done > 0, self.undone > 0))
    }

    fn step(&mut self, _ctx: Ctx, redo: bool) -> bool {
        let (from, to) = if redo { (&mut self.undone, &mut self.done) } else { (&mut self.done, &mut self.undone) };
        if *from == 0 {
            return false;
        }
        (*from, *to) = (*from - 1, *to + 1);
        true
    }

    fn undoes(&self) -> bool {
        true
    }

    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        vec![
            Control::Hint(format!("{} done, {} undone", self.done, self.undone)),
            Control::Button { key: "step", label: "Step".to_owned() },
        ]
    }
}

fn historians(id: &str, kit: Kit) -> Box<dyn Card> {
    if IMAGE_CARDS.contains(&id) { Box::new(Historian::default()) } else { zyme_deck::registry::card(id, kit) }
}

/// [332] (Zyme Draw's `info.undo` and `info.redo`): a card that keeps its
/// own history takes Undo and Redo, the buttons and Ctrl+Z and
/// Ctrl+Shift+Z alike, and the buttons are enabled by its history, not
/// the canvas's.
#[test]
fn a_card_s_own_history_takes_undo_and_redo() {
    let (app, studio, _scratch) = dealt(332, "history", historians);
    assert!(app.get_show_undo() && !app.get_can_undo() && !app.get_can_redo());
    let button = app.get_controls().iter().position(|row| row.kind == 3).expect("the step button");
    app.invoke_control_chosen(button as i32, 0);
    app.invoke_control_chosen(button as i32, 0);
    assert_eq!(hints(&app), ["2 done, 0 undone"]);
    assert!(app.get_can_undo() && !app.get_can_redo());
    app.invoke_undo(false);
    assert_eq!(hints(&app), ["1 done, 1 undone"]);
    assert!(app.invoke_dispatch(KeyPress { text: "z".into(), command: true, ..KeyPress::default() }));
    assert_eq!(hints(&app), ["0 done, 2 undone"]);
    assert!(!app.get_can_undo() && app.get_can_redo());
    redo_key(&app, &studio);
    assert_eq!(hints(&app), ["1 done, 1 undone"]);
}

/// Ctrl+Shift+Z, Shift held as the canvas keeps it.
fn redo_key(app: &App, studio: &Rc<RefCell<Studio>>) {
    studio.borrow_mut().canvas.shift.set(true);
    app.invoke_dispatch(KeyPress { text: "Z".into(), command: true, ..KeyPress::default() });
    studio.borrow_mut().canvas.shift.set(false);
}
