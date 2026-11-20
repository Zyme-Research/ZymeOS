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

pub mod deckwise;
pub mod graft;
pub mod hue;
pub mod reveal;

use std::path::PathBuf;

use image::{GrayImage, RgbaImage};
use zyme_canvas::{Budget, Kind};
use zyme_format::Document;

use crate::deck::{Action, Count, Session};

/// The canvas a card works on: every gesture the canvas knows, behind a
/// gate the card in hand opens (`Gate`).
pub type Canvas = zyme_canvas::Canvas<Kind, Gate>;

/// The tools the canvas carries; a card takes one of them up (`Card::tool`).
pub const TOOLS: [Kind; 4] = [Kind::Move, Kind::Brush, Kind::Blur, Kind::Noise];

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
    /// One of a few modes, each named with its key.
    Modes { key: &'static str, options: Vec<String>, chosen: usize },
    /// A button.
    Button { key: &'static str, label: String },
    /// Cards to choose one of, by face: what remains of the deck, in no
    /// order (Searcher).
    Cards { key: &'static str, cards: Vec<Count> },
}

impl Control {
    /// The row's key, for a row that takes input.
    pub fn key(&self) -> Option<&'static str> {
        match self {
            Control::Hint(_) => None,
            Control::Slider { key, .. }
            | Control::Modes { key, .. }
            | Control::Button { key, .. }
            | Control::Cards { key, .. } => Some(key),
        }
    }
}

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
}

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

    /// The round is abandoned (a restart, or Searcher's card taking its
    /// place): the canvas as it was before `begin`.
    fn cleanup(&mut self, _ctx: Ctx) {}

    /// The panel's rows for it now.
    fn controls(&self, canvas: &Canvas, session: &Session) -> Vec<Control>;

    /// The tool in hand, if a press on the canvas works it.
    fn tool(&self) -> Option<Kind> {
        None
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

    /// The deck actions it may send (Zyme Draw's `deckActions`): its fence.
    fn may(&self, _action: &Action) -> bool {
        false
    }

    /// A card it turns face up on the deck itself this round (Skim's top
    /// card, Zyme Draw's `dockCard`).
    fn dock(&self, _session: &Session) -> Option<crate::deck::Card> {
        None
    }
}

/// `doc` becomes the piece, with no history: the start of a card's own,
/// which undo can't reach past. The canvas refits, as Zyme Draw's re-fit
/// at each change of phase does.
pub fn reopen(canvas: &mut Canvas, doc: Document) {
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
