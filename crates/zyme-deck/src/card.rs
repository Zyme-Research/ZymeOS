//! What a card is to the window ([322]): a trait object with Zyme Draw's
//! lifecycle (`cards/registry.jsx`): `begin` when it's dealt (after its
//! grid, if it has one), `update` as its controls move, `commit` before the
//! universal flatten, `cleanup` if it's abandoned, and `controls`, which the
//! panel draws without knowing what they're for. The window never names a
//! card (Zyme Draw's `CLAUDE.md` §5): it asks the registry
//! (`crate::registry`) for the one dealt and works it through this trait.
//!
//! A card never flattens the piece: the host does, after `commit`
//! (`crate::studio`), unless the card never touches the canvas
//! (`touches`). Undo works inside a card; the history is cleared at each
//! commit.
//!
//! The rest of Zyme Draw's registry is here too ([438]), each a default a
//! card overrides: a review held open on the commit's result
//! (`postCommitReview`, `review`), work a commit leaves for the worker
//! (an async `commit`, `commit_work`), a random opening (`randomize`) and
//! a colour control seeded on a random hue that N rolls again (`color`,
//! `colour`), and the card's own keys, dispatched ahead of the shared
//! ones (`hotkeys`). A card commands the camera through its canvas
//! (`Camera::focus`, `Camera::set_zoom_bounds`, Zyme Draw's `ctx.nav`),
//! which the studio puts back at every deal and commit; the mask brush
//! without Arrange and the brush block alone are `graft::MaskModes` and
//! `reveal::Brush::sliders`.

pub mod bruise;
pub mod closer;
pub mod cure;
pub mod deckwise;
pub mod deeper;
pub mod etch;
pub mod fracture;
pub mod graft;
pub mod gwarp;
pub mod hue;
pub mod lift;
pub mod reveal;
pub mod reverberate;
pub mod smieer;
pub mod steep;
pub mod stencil;
pub mod wash;

use std::any::Any;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use image::{GrayImage, RgbaImage};
use zyme_canvas::{Budget, Kind};
use zyme_format::Document;

use crate::deck::{Action, Count, Session};

/// The canvas a card works on: every gesture the canvas knows, behind a
/// gate the card in hand opens (`Gate`).
pub type Canvas = zyme_canvas::Canvas<Kind, Gate>;

/// The tools the canvas carries; a card takes one of them up (`Card::tool`):
/// Shape for Closer's frame (`Canvas::lay_frame`).
pub const TOOLS: [Kind; 5] = [Kind::Move, Kind::Brush, Kind::Blur, Kind::Noise, Kind::Shape];

/// Whether a press may reach the tool: shut while the card in hand works no
/// pixels by hand (Hue, the deck cards, a grid still open), so a press
/// there does nothing. A pan still works: the canvas takes it before it
/// asks the gate.
#[derive(Debug, Default, Clone, Copy)]
pub struct Gate {
    pub open: bool,
}

impl Budget<Kind> for Gate {
    fn can_use(&self, _: Kind) -> bool {
        self.open
    }

    fn spend(&mut self, _: Kind) {}
}

/// A picture taken from a grid, read and fitted on a worker: as it lands,
/// at most 65% of the canvas on each side (`zyme_canvas::piece::fit`).
#[derive(Debug, Clone)]
pub struct Picture {
    pub name: String,
    pub pixels: RgbaImage,
    pub derived_from: String,
    /// Its shatter reading, for a card that `shatters`: read at the
    /// picture's own size on the worker, its mask fitted with it.
    pub reading: Option<crate::shatter::Reading>,
}

/// A row of the placement's layers list (Zyme Draw's `PlacementLayers`):
/// a placed picture's file name and its thumbnail, none until it's read.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub name: String,
    pub thumb: Option<Arc<RgbaImage>>,
}

/// A cutout's mask for a picture (white is the subject), run on the
/// worker that read it: `zyme_matte::subject` in the program, a stand-in in
/// the tests. An error places the whole picture instead.
pub type Cutter = fn(&RgbaImage) -> Result<GrayImage, String>;

/// A card that deals its own grid of pictures before it begins (Ghost,
/// Stain, Stamp): how many, and its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pick {
    pub count: usize,
    pub title: &'static str,
    pub hint: &'static str,
    pub confirm: &'static str,
}

/// One row of a card's controls, as the panel draws it. `key` is how the
/// card knows the row again when it's moved.
#[derive(Debug, Clone, PartialEq)]
pub enum Control {
    /// A sentence about what happens next.
    Hint(String),
    /// A value along a track, in the units it shows (`px`, `%`, `°`).
    Slider { key: &'static str, label: &'static str, value: f32, min: f32, max: f32, unit: &'static str },
    /// One of a few modes: icons, or words where a mode has none.
    Modes { key: &'static str, options: Vec<Choice>, chosen: usize },
    /// A button.
    Button { key: &'static str, label: String },
    /// A colour, Zyme Draw's `color` control (Steep's Dye): its swatch,
    /// which opens the picker, and its hex. Chosen there, or rolled by N,
    /// it comes back as `Input::Colour`.
    Colour { key: &'static str, label: &'static str, value: Rgb },
    /// A whole number stepped down or up, never under `min` (Foundry's
    /// Run, `RunSizeControl`): a step down comes back as `Input::Choose`
    /// with option 0, a step up with 1.
    Stepper { key: &'static str, label: &'static str, value: u32, min: u32 },
}

/// One option of a `Control::Modes` row ([432], Zyme Draw's mode buttons):
/// its name, the `zyme-app` icon drawn for it (`ZIcon`'s name; empty for
/// one shown by name), and what it says on hover.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub name: &'static str,
    pub icon: &'static str,
    pub tip: String,
}

impl Choice {
    /// An option shown by its name.
    pub fn named(name: &'static str, tip: &str) -> Choice {
        Choice { name, icon: "", tip: tip.to_owned() }
    }
}

impl Control {
    /// The row's key, for a row that takes input.
    pub fn key(&self) -> Option<&'static str> {
        match self {
            Control::Hint(_) => None,
            Control::Slider { key, .. }
            | Control::Modes { key, .. }
            | Control::Button { key, .. }
            | Control::Colour { key, .. }
            | Control::Stepper { key, .. } => Some(key),
        }
    }

    /// What a row says on hover, as Zyme Draw's `title` ([430]): the
    /// brush block's Size and Softness, Reverberate's Spacing and Jitter,
    /// Fracture's Seed, Scale and Influence, Etch's Pixel and Zoom in,
    /// Gwarp's Grid and Reset, a colour's N and Foundry's ink; none for
    /// the rest, as there.
    pub fn tip(&self) -> &'static str {
        match self {
            Control::Slider { key: "size", .. } => reveal::SIZE_TIP,
            Control::Slider { key: "softness", .. } => reveal::SOFTNESS_TIP,
            Control::Slider { key: "spacing", .. } => reverberate::SPACING_TIP,
            Control::Slider { key: "jitter", .. } => reverberate::JITTER_TIP,
            Control::Slider { key: "seed", .. } => fracture::SEED_TIP,
            Control::Slider { key: "scale", .. } => fracture::SCALE_TIP,
            Control::Slider { key: "overlay", .. } => fracture::INFLUENCE_TIP,
            Control::Slider { key: "pixel", .. } => etch::PIXEL_TIP,
            Control::Slider { key: "grid", .. } => gwarp::GRID_TIP,
            Control::Button { key: "reset", .. } => gwarp::RESET_TIP,
            Control::Button { key: "zoom", .. } => "Enter",
            // Foundry's ink: N deals the type's faces there, not a hue.
            Control::Colour { key: "ink", .. } => "Ink color",
            Control::Colour { .. } => NEW_HUE,
            _ => "",
        }
    }
}

/// A page a card lays over the canvas while it's in hand, Zyme Draw's
/// registry `Overlay` ([427]): Searcher's remains view, and the stash's
/// return's preview ([426], which the studio lays at the notice, a phase
/// with no card in hand, as Zyme Draw's `StashReturnPreview` is a phase
/// view rather than a card's overlay). It has the card grids' page
/// chrome, as Zyme Draw's has: a title and a line under it, a body, and a
/// foot with its line and one button. The card says what's on it; the
/// studio keeps which tile is chosen, as it keeps a grid's takes, and
/// hands the card the take, `Input::Choose { key: PAGE, option }`, on the
/// button or Enter. The canvas is covered while it's open.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub title: &'static str,
    pub hint: String,
    pub body: Body,
    /// The foot's line, with nothing chosen and with a tile chosen.
    pub foot: [&'static str; 2],
    pub confirm: &'static str,
}

/// What a page holds under its head.
#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    /// Nothing: the page is its head alone, with no foot (Searcher with
    /// nothing left to take).
    Empty,
    /// Cards face up with their counts, the piece as it stands beside them
    /// (Zyme Draw's work glance), one to choose before the button: a
    /// second click on it puts it back, and so does Esc.
    Cards(Vec<Count>),
    /// One picture shown whole, contained in the page rather than cropped
    /// (the stash, before it comes home): nothing to choose, so the button
    /// is always ready. The studio lays the picture in.
    Picture,
}

/// The key a page's take comes back under.
pub const PAGE: &str = "page";

/// What the user did to a card's controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    /// A slider moved: live.
    Slide { key: &'static str, value: f32 },
    /// A slider was let go.
    Release { key: &'static str },
    /// A mode, a button (option 0) or a card was chosen.
    Choose { key: &'static str, option: usize },
    /// A letter key the window didn't take (the mask grammar's W, E, R).
    Key(char),
    /// One of the card's own keys (`Card::hotkeys`), by its name.
    Hotkey(&'static str),
    /// N rolled a new colour for the card's colour control (`Card::colour`).
    Colour(Rgb),
}

/// A press, a drag's step and its release, in canvas pixels, for a card
/// that lays its own strokes (`Card::strokes`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Touch {
    Down(f32, f32),
    To(f32, f32),
    Up,
}

/// A lattice a card shows over the canvas (Gwarp's, `Card::lattice`), as
/// the canvas shows its own warp's: its lines along the surface, as path
/// commands, and its nodes, both in canvas pixels. Empty, nothing shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Guides {
    pub nodes: Vec<(f32, f32)>,
    pub lines: String,
}

/// A colour, red, green and blue.
pub type Rgb = [u8; 3];

/// What a colour control says on hover (Zyme Draw's `title`).
pub const NEW_HUE: &str = "N — new hue";

/// A colour as `#rrggbb`, as a native colour input gives it.
pub fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// `#rrggbb` (the `#` optional, either case) as a colour; anything else is
/// none.
pub fn parse_hex(text: &str) -> Option<Rgb> {
    let digits = text.trim();
    let digits = digits.strip_prefix('#').unwrap_or(digits);
    if digits.len() != 6 || !digits.is_ascii() {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

/// The colour a hue `degrees` round the wheel makes at Zyme Draw's fixed
/// 65% saturation and 55% lightness (`colorSeed.js`'s `randomHexColor`):
/// vivid rather than muddy.
pub fn hue_colour(degrees: u32) -> Rgb {
    let h = (degrees % 360) as f32;
    let (s, l) = (0.65_f32, 0.55_f32);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match degrees % 360 {
        0..60 => (c, x, 0.0),
        60..120 => (x, c, 0.0),
        120..180 => (0.0, c, x),
        180..240 => (0.0, x, c),
        240..300 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r, g, b].map(|v| ((v + m) * 255.0).round() as u8)
}

/// A random hue's colour (`hue_colour`), as Zyme Draw's `randomHexColor`
/// draws one: a whole degree, any of the 360.
pub fn random_colour(dice: &mut fastrand::Rng) -> Rgb {
    hue_colour(dice.u32(0..360))
}

/// One of a card's own keys (Zyme Draw's `hotkeys`, `hotkeys.md` §5.4):
/// dispatched ahead of the shared ones, the brush's, the canvas's and the
/// deck's, while the card is in hand and not under review. `key` is the
/// key's text, matched without case (a letter, or Slint's `Key` as a char:
/// Enter, Esc); one Shift changes (`[` to `{`) is declared in each form.
/// `shift` asks for Shift held or not, or either; Ctrl/Cmd and Alt never
/// match, as Zyme Draw's `keymap.js` has it. A key the card would pass
/// along in its state now (Etch's Enter past its frame stage, Zyme Draw's
/// `run` returning false) is one it doesn't list now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey {
    pub key: char,
    pub shift: Option<bool>,
    /// What the card gets back, `Input::Hotkey(name)`.
    pub name: &'static str,
    /// Zyme Draw's Keys sheet lists it ("Etch: pixel size."), so Deck's must
    /// (`the_keys_sheet_lists_every_key_deck_binds` holds it there once the
    /// card is dealt); a key Zyme Draw's sheet leaves out (Gwarp's G,
    /// Rack's F, Lift's Esc) isn't held to it.
    pub sheet: bool,
}

impl Hotkey {
    /// It takes a key-down whose text is `text`, Shift held or not, with no
    /// Ctrl/Cmd.
    pub fn takes(&self, text: &str, shift: bool, command: bool) -> bool {
        let mut chars = text.chars();
        let one = match (chars.next(), chars.next()) {
            (Some(c), None) => c.to_lowercase().eq(self.key.to_lowercase()),
            _ => false,
        };
        one && !command && self.shift.is_none_or(|wanted| wanted == shift)
    }
}

/// A card's round held open on its result after the commit (Zyme Draw's
/// `postCommitReview`, issue #128): the commit runs in full (the card's
/// own, then the flatten and the state kept), then the deck goes inert and
/// a button with `label` floats in the canvas area, click-only, and only it
/// ends the round and deals the next card. `wait` is shown in that corner
/// while a slow commit (`Card::commit_work`) still runs, empty for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Review {
    pub label: &'static str,
    pub wait: &'static str,
}

/// `uiText.json`'s `cardReview`: the button, and what a card under review
/// says by default.
pub const CONTINUE: &str = "Continue";
pub const COMMITTED: &str =
    "Committed — the piece now stands as you see it. Press Continue on the canvas to turn the next card.";

/// Work a commit leaves for the worker (Deeper's detail pass, Zyme Draw's
/// async `commit`), and what it hands back.
pub type Job = Box<dyn FnOnce() -> Answer + Send>;
pub type Answer = Box<dyn Any + Send>;

/// What an update asks of the window.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Nothing,
    /// The canvas or the controls changed: show them.
    Changed,
    /// A deck action, sent through the card's fence (`Card::may`): the
    /// rules still decide whether it's legal now.
    Deck(Action),
}

/// What a card's hooks are handed: the canvas, and the session to read
/// (its selectors only: the deck's order stays private).
pub struct Ctx<'a> {
    pub canvas: &'a mut Canvas,
    pub session: &'a Session,
}

/// One card's behaviour, Zyme Draw's registry entry as a trait.
pub trait Card {
    /// A grid of pictures to take one from before it begins, if it has one.
    fn pick(&self) -> Option<Pick> {
        None
    }

    /// Work on the picture taken, on the worker that reads it (Stamp's
    /// cutout).
    fn cutter(&self) -> Option<Cutter> {
        None
    }

    /// How many pictures it's dealt at random as it's dealt, with no grid
    /// (Zyme Draw's `sampleImages(n)` in a card's `begin`: Rails' and
    /// Char's one), read on the worker before it begins.
    fn sample(&self) -> usize {
        0
    }

    /// The pictures it's dealt are read for their most shattered form on
    /// the worker that reads them (`shatter`, Rails' and Char's).
    fn shatters(&self) -> bool {
        false
    }

    /// What the panel says while the picture taken is read (and cut).
    fn waiting(&self) -> &'static str {
        "Preparing…"
    }

    /// The card is dealt (and its picture taken): it sets up what it works
    /// on. `pictures` are what its grid gave, read; a note says what
    /// went wrong reading them, if anything did.
    fn begin(&mut self, ctx: Ctx, pictures: Vec<Picture>, note: Option<String>);

    /// A control moved.
    fn update(&mut self, _ctx: Ctx, _input: Input) -> Reply {
        Reply::Nothing
    }

    /// The round ends: anything of its own put away before the flatten.
    fn commit(&mut self, _ctx: Ctx) {}

    /// Work the commit leaves for the worker, asked right after `commit`
    /// (Zyme Draw's async `commit`, Deeper's): while it runs the deck says
    /// "Committing…" and can't be drawn, and its answer comes back to
    /// `landed`, then the flatten. A restart meanwhile drops the answer.
    fn commit_work(&mut self, _ctx: Ctx) -> Option<Job> {
        None
    }

    /// The commit's work came back: put it into the piece before the
    /// flatten.
    fn landed(&mut self, _ctx: Ctx, _answer: Answer) {}

    /// The round holds open on the commit's result until Continue (`Review`).
    fn review(&self) -> Option<Review> {
        None
    }

    /// The panel's rows while the round is held open on the result, Zyme
    /// Draw's Tools with `reviewing`: by default its `committedNote`.
    fn reviewing(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        vec![Control::Hint(COMMITTED.to_owned())]
    }

    /// The card is dealt: its random opening drawn from `dice`, before
    /// `begin` (Zyme Draw's `randomize`, Bruise's ±20° of hue, Fracture's
    /// seed), after its colour is seeded.
    fn randomize(&mut self, _dice: &mut fastrand::Rng) {}

    /// Its colour control's colour now (Zyme Draw's `color`), for a card
    /// with one: seeded on a random hue at each deal (`seed_colour`), and N
    /// rolls another while it's in hand (`Input::Colour`).
    fn colour(&self) -> Option<Rgb> {
        None
    }

    /// The colour it opens on, a random hue drawn as it's dealt, before
    /// `randomize` and `begin`: its own default is only a placeholder.
    fn seed_colour(&mut self, _colour: Rgb) {}

    /// Its own keys now (`Hotkey`), ahead of the shared ones.
    fn hotkeys(&self) -> Vec<Hotkey> {
        Vec::new()
    }

    /// The round is abandoned (a restart, or Searcher's card taking its
    /// place): the canvas as it was before `begin`.
    fn cleanup(&mut self, _ctx: Ctx) {}

    /// The panel's rows for it now.
    fn controls(&self, canvas: &Canvas, session: &Session) -> Vec<Control>;

    /// The tool in hand, if a press on the canvas works it.
    fn tool(&self) -> Option<Kind> {
        None
    }

    /// It lays its own strokes (Reverberate's impressions, a stamp the
    /// canvas has no tip for): a press, its drag and its release go to
    /// `stroke` rather than to the tool, which is in hand for its ring, its
    /// size keys and Shift + drag. A pan or a resize is still the canvas's.
    fn strokes(&self) -> bool {
        false
    }

    /// A stroke's press, step or release, for a card that `strokes`: true
    /// when it changed the canvas.
    fn stroke(&mut self, _ctx: Ctx, _touch: Touch) -> bool {
        false
    }

    /// The pointer's moves with no press come to `stroke` too, as
    /// `Touch::To` (Lift's copy in hand, following the cursor, Fabric's
    /// `mouse:move`), for a card that `strokes`.
    fn follows(&self) -> bool {
        false
    }

    /// A rectangle it shows over the canvas now, in canvas pixels
    /// (`[x0, y0, x1, y1]`), drawn as the canvas's marching ants: Lift's
    /// marquee while it's dragged.
    fn marquee(&self) -> Option<[f32; 4]> {
        None
    }

    /// A lattice it shows over the canvas now (Gwarp's), drawn as the
    /// canvas draws its own warp's (`Guides`).
    fn lattice(&self, _canvas: &Canvas) -> Option<Guides> {
        None
    }

    /// Whose Undo and Redo they are now (Zyme Draw's `info.undo` and
    /// `info.redo`, which a card reports through its ctx): `None`, the
    /// canvas's history, as for every brush; `Some((can_undo, can_redo))`,
    /// the card's own (`step`), the buttons and Ctrl+Z, Ctrl+Shift+Z going
    /// to it. Lift's are held, both false, while a copy is in hand.
    fn history(&self, _canvas: &Canvas) -> Option<(bool, bool)> {
        None
    }

    /// Undo (or redo) the card's own last step, while `history` says Undo
    /// is the card's: true when it changed anything.
    fn step(&mut self, _ctx: Ctx, _redo: bool) -> bool {
        false
    }

    /// The panel offers Undo and Redo while it's in hand: by default when
    /// it works the canvas by hand or changes the piece. Closer's frame is
    /// no step, and Zyme Draw's has no Undo.
    fn undoes(&self) -> bool {
        self.tool().is_some() || self.touches()
    }

    /// The layers of the pictures it placed over the piece, bottom first:
    /// the ones a press with Move picks and the mask brush paints (Zyme
    /// Draw's placed images, [428]). None for a card that places none.
    fn placed(&self, _canvas: &Canvas) -> Range<usize> {
        0..0
    }

    /// Its placed pictures as the placement's layers list shows them,
    /// topmost first (Zyme Draw's `PlacementLayers`, [428]).
    fn layers(&self, _canvas: &Canvas) -> Vec<Placed> {
        Vec::new()
    }

    /// It changes the piece, so its commit flattens it (Zyme Draw's
    /// `skipBake` is the opposite).
    fn touches(&self) -> bool {
        true
    }

    /// The deck may be drawn: its choice is made, if it has one.
    fn ready(&self, _session: &Session) -> bool {
        true
    }

    /// The page it lays over the canvas now, if it has one (`Page`).
    fn page(&self, _session: &Session) -> Option<Page> {
        None
    }

    /// The deck actions it may send (Zyme Draw's `deckActions`): its fence.
    fn may(&self, _action: &Action) -> bool {
        false
    }

    /// A card it turns face up off the deck this round (Skim's top card,
    /// Zyme Draw's `dockCard`), shown large in the panel ([456]).
    fn dock(&self, _session: &Session) -> Option<crate::deck::Card> {
        None
    }
}

/// `doc` becomes the piece, with no history: the start of a card's own,
/// which undo can't reach past. The canvas refits and the zoom's band is
/// the default again, as Zyme Draw's re-fit at each change of phase
/// restores both, so a card's camera never outlives its round.
pub fn reopen(canvas: &mut Canvas, doc: Document) {
    canvas.camera.set_zoom_bounds(None);
    canvas.open(doc, PathBuf::new());
    // Deck never saves a `.zyme`: the Coda exports a PNG.
    canvas.piece.saved_to = None;
}

/// The piece as it stands, taken out of the canvas to build on (a card's
/// new layers over it), the canvas left an empty one its size until
/// `reopen` puts a document back.
pub fn take_doc(canvas: &mut Canvas) -> Document {
    let (width, height) = canvas.piece.size();
    std::mem::replace(&mut canvas.piece.doc, Document::new(width, height))
}

/// A percentage as a share, clamped.
pub(crate) fn share(percent: f32) -> f32 {
    (percent / 100.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_reads_and_writes_as_hex() {
        assert_eq!(hex([0xa0, 0x6a, 0x3a]), "#a06a3a");
        assert_eq!(parse_hex("#A06A3A"), Some([0xa0, 0x6a, 0x3a]));
        assert_eq!(parse_hex(" 0e0e0f "), Some([0x0e, 0x0e, 0x0f]));
        for bad in ["", "#fff", "#12345", "#1234567", "#gg0000", "#ééé"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }
}
