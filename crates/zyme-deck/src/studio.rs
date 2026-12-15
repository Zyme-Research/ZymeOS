//! A session at the table ([322]): the rules (`deck`), the canvas the
//! cards work on, the card in hand (`card`, made by `registry`), the grids
//! pictures are taken from and the folders they come from. Zyme Draw's
//! `Editor.jsx` lifecycle, with no window: the window (`main.rs`) hands
//! it what the user did, runs the work it asks for on a thread
//! (`Work::run`), hands back what that found (`Studio::finish`), and shows
//! what it reads (`panel`, `dock`, `grid`, and a card's page over the
//! canvas, `page_view`). It never names a card.
//!
//! The arc: the opening grid (take two), the placement, then rounds. The
//! deck is the button: one press commits the card in hand, flattens the
//! piece to a single layer at full resolution (clearing the undo history,
//! so undo never reaches past a commit) and deals the next card, until a
//! Coda ends the piece and it's exported, stamped, to the output folder.
//!
//! Around the arc, the opening page ([356], `opening`): Deck starts on it,
//! a session begins from it, and "← setup" goes back to it from anywhere
//! in a session, the piece in progress abandoned, as Zyme Draw's does.
//! Off the page, the deck editor ([357], `editor`): the deck it hands back
//! is the one the next Begin session deals.
//!
//! At the end, the Plinth ([358]): once the Coda lands, the finished piece
//! stands large over the canvas on a plain ground, flat where Zyme Draw's
//! is a three.js room (the author's one departure, 20 November 2026). It
//! only looks: C leafs back through the states each commit kept (`State`),
//! then to the piece again, and nothing there exports or re-enters one.
//!
//! A card may hold its round open on what its commit made ([438], Zyme
//! Draw's `postCommitReview`): the commit runs in full, the deck goes
//! inert, and Continue on the canvas, click-only, ends the round. A slow
//! commit's work runs on the worker meanwhile (`Work::Card`), the deck
//! saying "Committing…".
//!
//! Over all of it, the deck overlay and the card zoom ([429]): Zyme Draw's
//! `HistoryOverlay` (what's been spent, in order, and what remains, in no
//! order, the Codas hidden, as `deck` alone can say), and `CardZoom`, a
//! face seen larger from the six places Zyme Draw allows (`Zoom`). Both
//! are modal: Esc backs out of the zoom first, then the overlay.

use std::ops::Range;
use std::path::{Path, PathBuf};

use chrono::{Local, NaiveDateTime};
use image::{RgbaImage, imageops};
use zyme_canvas::canvas::HANDLE_REACH;
use zyme_canvas::export;
use zyme_canvas::scale::Handle;
use zyme_canvas::{Arrange, Cap, Kind, Moved, piece, transform};
use zyme_format::{Document, Layer};
use zyme_io::{AppIo, Draw, Drawn};

use crate::card::graft::{self, Graft};
use crate::card::reveal::MASTER_SCALE;
use crate::card::{
    self, Canvas, Card, Control, Ctx, Cutter, Gate, Hotkey, Input, Picture, Placed, Reply, TOOLS, Touch,
};
use crate::cards;
use crate::deck::{self, ACT_ONE_ROUNDS, Action, Kind as CardKind, OPENING_GRID, Phase, Session};
use crate::editor::{self, Chosen, Editor};
use crate::foundry::{self, Foundry};
use crate::ground::{self, Ground};
use crate::guide::{self, Area};
use crate::opening::{Field, Opening};
use crate::registry::{self, Kit};
use crate::shatter::Reading;

/// Foundry at the table ([367]): the cast's canvas, its worker's reads and
/// the panel it shows.
mod casting;
mod rounds;
mod typeset;

pub use casting::{ART_FOLDER, PlatesView};
pub use rounds::{CAST_ANOTHER, NEXT_IMPRESSION};
#[cfg(test)]
pub use typeset::laid;
pub use typeset::{CONTINUE, Editing, INK_KEY, PRESS, TypeView};

/// The canvas, fixed: Zyme Draw's master, 2400 × 3000 (the author, 19
/// November 2026). Deck's limit.
pub const SIZE: (u32, u32) = (2400, 3000);

/// Deck's slug in `io.json`.
pub const SLUG: &str = "deck";

/// Foundry's face: white, as Zyme Draw's `createMaster` lays it. A
/// session's ground is the opening's choice (`ground`, [443]).
const GROUND: [u8; 4] = [255, 255, 255, 255];

/// A grid tile's longest side, in pixels.
const THUMB: u32 = 360;

/// The flattened piece's one layer.
const PIECE: &str = "piece";

/// What the export is called: Zyme Draw's `composition_<stamp>.png`
/// (`server.js`'s save route), not the suite's `<name>-<stamp>.png`.
const EXPORT: &str = "composition";

/// The Plinth's finished piece, its longer side: sharp on the canvas area
/// of a large screen, where Zyme Draw shows the master itself.
const FACE: u32 = 1500;

/// A kept state, its longer side. Zyme Draw keeps each as a full-size JPEG;
/// Deck keeps it small and raw, so a session of twenty commits stays near
/// 60 MB, and leafing to one is a little softer than the piece, as a JPEG is.
const PLATE: u32 = 960;

/// The Plinth's caption on the piece, when there are earlier states to leaf
/// through: `uiText.json`'s `plinth.leafHint`.
const LEAF_HINT: &str = "C: step through earlier states";

/// The dock's one-shot lines (`uiText.json`'s `deckPanel`): the arc's two
/// hinges and Delay's loss. Each shows once, in the slot above the deck,
/// and the next draw clears it.
pub const ACT_TWO_BEGINS: &str = "Act II. The last rounds before the Coda is shuffled into the deck.";
pub const CODA_IN_DECK: &str = "The Coda is in the deck. Any draw from here could finish the piece.";
pub const DELAY_SPENT: &str = "Delay is spent — the next Coda ends the piece.";

/// The dock's lines while a commit's work runs and while the round is
/// held open on its result (`uiText.json`'s `deckPanel`): the deck inert,
/// the round ending on the canvas.
pub const COMMITTING: &str = "Committing…";
pub const REVIEW_HINT: &str =
    "Committed. Look at what it did, then press Continue on the canvas; the next card follows.";
pub const REVIEW_ACTION: &str = "Continue on the canvas first";

/// The nothing-in-hand panel's door to the deck overlay
/// (`uiText.json`'s `deckPanel.viewDeck`).
pub const VIEW_THE_DECK: &str = "View the deck";

/// The deck overlay's words (`uiText.json`'s `deckOverlay`): the card in
/// hand's tag, and the three end states of its two lists.
pub const IN_HAND: &str = "in hand";
pub const SPENT_EMPTY: &str = "Nothing yet. The sequence begins with the first committed card.";
pub const ONLY_CODA: &str = "Only the Coda remains.";
pub const MODS_SPENT: &str = "The modifications are spent.";

/// The opening grid's shape: six across, four down.
pub const OPENING_COLUMNS: usize = 6;

/// What an arranging key asks of the picture being arranged ([431],
/// `sessionBindings.js`'s `arrangeBindings`), in Zyme Draw's own units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Arranging {
    /// Moved by this many of Zyme Draw's working pixels, across and down.
    Nudge(i32, i32),
    /// Turned by this many degrees, clockwise on screen.
    Rotate(f32),
    /// Scaled by this factor both ways: 1.02 up, 0.98 down (Fabric's
    /// `scaleX *= f`).
    Scale(f32),
}

/// How a picture in the opening grid is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Take {
    Place,
    Stash,
}

/// Pictures dealt to take from: the opening's 24, or a card's own.
pub struct Grid {
    pub pictures: Vec<Drawn>,
    /// Each picture's tile once it's read; the version counts the reads,
    /// so the window remakes its images only when they change.
    pub thumbs: Vec<Option<RgbaImage>>,
    pub version: u64,
    pub takes: Vec<Option<Take>>,
    pub opening: bool,
}

impl Grid {
    fn new(pictures: Vec<Drawn>, opening: bool) -> Grid {
        let count = pictures.len();
        Grid { pictures, thumbs: vec![None; count], version: 0, takes: vec![None; count], opening }
    }

    fn taken(&self) -> usize {
        self.takes.iter().flatten().count()
    }

    fn with(&self, take: Take) -> Vec<String> {
        self.pictures
            .iter()
            .zip(&self.takes)
            .filter(|(_, taken)| **taken == Some(take))
            .map(|(drawn, _)| name(&drawn.path))
            .collect()
    }
}

/// How the rules know a picture: its path.
fn name(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Work the studio asks for that runs on a thread of its own: reading a
/// grid's tiles, reading (and cutting) the pictures taken, writing the
/// export. Each carries the ticket it was asked under; what comes back
/// under an old one (a restart since) is dropped.
pub enum Work {
    Thumbs {
        ticket: u64,
        paths: Vec<PathBuf>,
    },
    Pictures {
        ticket: u64,
        paths: Vec<PathBuf>,
        cutter: Option<Cutter>,
        /// Each is read for its shatter reading too (`Card::shatters`).
        shatter: bool,
        /// Each is fitted whole inside this size instead of landing at
        /// 65% of the canvas: Foundry's panel picture, inside the face.
        contain: Option<(u32, u32)>,
        /// The canvas each lands on: 2400 × 3000, or a cast's face.
        size: (u32, u32),
    },
    /// Foundry's plates read for their tiles on the plate deal.
    Plates {
        ticket: u64,
        paths: Vec<PathBuf>,
    },
    /// The plate taken, read to lie over the face.
    Plate {
        ticket: u64,
        path: PathBuf,
        /// The face's size, which it's brought to.
        size: (u32, u32),
    },
    Export {
        ticket: u64,
        job: Export,
    },
    /// Foundry's Proof: the face and its master written to the casts
    /// folder.
    Cast {
        ticket: u64,
        job: foundry::casts::Job,
    },
    /// The card in hand's commit's own work (`Card::commit_work`).
    Card {
        ticket: u64,
        job: card::Job,
    },
}

/// What a `Work` found.
pub enum Done {
    Thumbs { ticket: u64, thumbs: Vec<Option<RgbaImage>> },
    Pictures { ticket: u64, pictures: Vec<Picture>, note: Option<String> },
    Plates { ticket: u64, thumbs: Vec<Option<RgbaImage>> },
    Plate { ticket: u64, pixels: Result<RgbaImage, String> },
    Exported { ticket: u64, result: Result<PathBuf, String> },
    Card { ticket: u64, answer: card::Answer },
}

impl Work {
    /// Does it: on a worker thread in the program, inline in the tests.
    pub fn run(self) -> Done {
        match self {
            Work::Thumbs { ticket, paths } => Done::Thumbs { ticket, thumbs: paths.iter().map(|p| thumb(p)).collect() },
            Work::Pictures { ticket, paths, cutter, shatter, contain, size } => {
                let mut notes = Vec::new();
                let pictures = paths
                    .iter()
                    .filter_map(|path| match read(path, cutter, shatter, contain, size) {
                        Ok((picture, note)) => {
                            notes.extend(note);
                            Some(picture)
                        }
                        Err(e) => {
                            notes.push(format!("Couldn't read {}: {e}", file_name(path)));
                            None
                        }
                    })
                    .collect();
                Done::Pictures { ticket, pictures, note: notes.into_iter().next() }
            }
            Work::Plates { ticket, paths } => Done::Plates { ticket, thumbs: paths.iter().map(|p| thumb(p)).collect() },
            Work::Plate { ticket, path, size } => Done::Plate { ticket, pixels: foundry::plates::read(&path, size) },
            Work::Export { ticket, job } => Done::Exported { ticket, result: job.run() },
            Work::Cast { ticket, job } => Done::Exported { ticket, result: job.run() },
            Work::Card { ticket, job } => Done::Card { ticket, answer: job() },
        }
    }
}

/// The finished piece as the worker writes it: flattened, encoded and
/// written whole into the output folder under Zyme Draw's name. A name
/// already taken moves on to `-2`, `-3`…, where Zyme Draw's would write
/// over it.
pub struct Export {
    pub doc: Document,
    /// The output folder as `io.json` names it; made if it's missing.
    pub folder: PathBuf,
    pub stamp: String,
}

impl Export {
    fn run(self) -> Result<PathBuf, String> {
        std::fs::create_dir_all(&self.folder).map_err(|e| e.to_string())?;
        let png = export::encode(&zyme_format::flatten(&self.doc))?;
        let stamp = zyme_io::unclaimed(&self.stamp, |stamp| self.folder.join(export_name(stamp)).exists());
        let path = self.folder.join(export_name(&stamp));
        zyme_io::write_whole(&path, &png).map_err(|e| e.to_string())?;
        Ok(path)
    }
}

/// The export's file name for a stamp: `composition_<stamp>.png`.
pub fn export_name(stamp: &str) -> String {
    format!("{EXPORT}_{stamp}.png")
}

/// A moment as the export's stamp, `YYYYMMDD_HHMMSS`, as Zyme Draw's
/// `timestampSlug` writes it: the clock on the wall, not UTC.
pub fn stamp(at: NaiveDateTime) -> String {
    at.format("%Y%m%d_%H%M%S").to_string()
}

/// Now as the export's stamp, in local time.
fn stamp_now() -> String {
    stamp(Local::now().naive_local())
}

/// A card's grid's shape for `count` pictures, as Zyme Draw's `gridShape`:
/// the biggest cells the canvas area allows, it being wider than tall.
/// Up to 3 in one row, up to 8 in two, then three rows (12 is 4 × 3). The
/// opening keeps its own 6 × 4.
/// The stash's page at its notice, Zyme Draw's `StashReturnPreview` and its
/// words (`uiText.json`'s `cardHints.stashReturn`): the stashed picture
/// whole, and the one button, with no way to put it back.
fn stash_page() -> card::Page {
    let foot = "It joins the piece either way; it can't be stashed again.";
    card::Page {
        title: "THE STASH RETURNS",
        hint: "This is the image you stashed at the opening. Compare it with the piece as it now stands, then bring it in and place it.".to_owned(),
        body: card::Body::Picture,
        foot: [foot, foot],
        confirm: "Bring it in",
    }
}

pub fn grid_shape(count: usize) -> (usize, usize) {
    match count {
        0..=3 => (count.max(1), 1),
        4..=8 => (count.div_ceil(2), 2),
        _ => (count.div_ceil(3), 3),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| name(path), |name| name.to_string_lossy().into_owned())
}

/// A copy of `pixels` no more than `side` on its longer side.
fn plate(pixels: &RgbaImage, side: u32) -> RgbaImage {
    let (width, height) = pixels.dimensions();
    let scale = (side as f32 / width.max(height) as f32).min(1.0);
    let fit = |s: u32| ((s as f32 * scale).round() as u32).max(1);
    imageops::thumbnail(pixels, fit(width), fit(height))
}

/// A picture as a grid shows it: no more than `THUMB` on its longer side.
fn thumb(path: &Path) -> Option<RgbaImage> {
    piece::read(path).ok().map(|pixels| plate(&pixels, THUMB))
}

/// A picture taken, read and fitted to land, cut out if the card cuts and
/// read for its most shattered form if it shatters (at its own size, as
/// Zyme Draw's `maskFor` reads the image, then fitted with it); the note
/// says when a cutout couldn't be made. Foundry's panel picture is fitted
/// whole inside the face instead (`contain`).
fn read(
    path: &Path,
    cutter: Option<Cutter>,
    shatter: bool,
    contain: Option<(u32, u32)>,
    size: (u32, u32),
) -> Result<(Picture, Option<String>), String> {
    let native = piece::read(path)?;
    let reading = shatter.then(|| Reading::of(&native));
    let pixels = match contain {
        Some(size) => foundry::panel::contain(native, size),
        None => piece::fit(native, size),
    };
    let reading = reading.map(|reading| reading.fitted(pixels.dimensions()));
    let (pixels, note) = match cutter {
        None => (pixels, None),
        Some(cut) => match cut(&pixels).ok().and_then(|mask| zyme_matte::cut(&pixels, &mask, true)) {
            Some(cutout) => (cutout, None),
            None => (pixels, Some(registry::DEGRADED.to_owned())),
        },
    };
    let name = path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    Ok((Picture { name, pixels, derived_from: self::name(path), reading }, note))
}

/// What the side panel shows, in Zyme Draw's `DeckPanel` order: the
/// moment's title, a card's face and its name, the words, the card's
/// controls, and the buttons a beat offers.
pub struct Panel {
    pub title: String,
    /// A card's face in the panel itself, at the panel's size: the Coda's,
    /// at its choice and once the piece is finished (there's no dock then).
    pub card: Option<Face>,
    /// How many times a card has come to lie in the panel: each one flips
    /// in, as Zyme Draw's `Card flip` does on its mount.
    pub beats: u64,
    /// The card's name as its own line: under "THIS ROUND" in a round,
    /// under its face at the Coda.
    pub name: String,
    pub lines: Vec<Said>,
    pub controls: Vec<Control>,
    /// Click-only choices in the panel's rows: the stash's return, setting
    /// the Coda aside.
    pub choices: Vec<String>,
    /// The one button pinned at the panel's foot where there's no dock:
    /// accepting the Coda, or a new piece once it's finished.
    pub primary: String,
    /// Undo and redo, while a card that works the canvas is in hand.
    pub undo: bool,
    /// Where the finished piece was written, once it has been: Zyme Draw's
    /// "Saved to:", its thumbnail and Open output folder go with it.
    pub saved: Option<PathBuf>,
    /// A line under the path written: a cast's drop-in words.
    pub saved_note: String,
    /// A placement's layers list ([428]), topmost first, under the card's
    /// rows; "Drag to reorder the stack." goes over it with two pictures.
    pub layers: Vec<Placed>,
}

/// A line the panel says: a hint, or an error (Zyme Draw's `.error`, at
/// full strength).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    pub error: bool,
}

impl Said {
    fn hint(text: impl Into<String>) -> Said {
        Said { text: text.into(), error: false }
    }

    fn error(text: impl Into<String>) -> Said {
        Said { text: text.into(), error: true }
    }
}

/// Why the opening has no pictures to deal: Zyme Draw's two states of the
/// image list, an error reading the folder or a folder with none, and an
/// input folder that's missing from disk (it draws nothing, 10 December
/// 2026).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shortage {
    Error(String),
    Empty(PathBuf),
    Missing(PathBuf),
}

impl Shortage {
    /// What a card's grid says, in the notice, when it has nothing to deal.
    fn notice(&self) -> String {
        match self {
            Shortage::Error(e) => e.clone(),
            Shortage::Empty(folder) => {
                format!(
                    "No images found: add some .png, .jpg or .webp files to {}, then start again.",
                    folder.display()
                )
            }
            Shortage::Missing(folder) => zyme_io::missing_notice(&folder.display().to_string()),
        }
    }
}

/// A state of the piece, kept at each commit that changed it (Zyme Draw's
/// state cache): a small copy, and what had just committed.
pub struct State {
    pub plate: RgbaImage,
    pub label: String,
}

/// The Plinth as the window shows it: the plate on it (the finished piece,
/// or a state leafed back to) and its caption.
pub struct PlinthView<'a> {
    pub plate: &'a RgbaImage,
    /// The finished piece, whichever plate is up: the panel's thumbnail.
    pub finished: &'a RgbaImage,
    pub caption: String,
    /// Which plate: none for the piece, else the state's index. With
    /// `version`, the window remakes its image only when one changes.
    pub view: Option<usize>,
    pub version: u64,
}

/// A card as the dock shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Face {
    pub id: &'static str,
    pub variant: u32,
    pub name: &'static str,
}

impl From<deck::Card> for Face {
    fn from(card: deck::Card) -> Face {
        Face { id: card.id, variant: card.variant, name: card.name() }
    }
}

/// The deck dock: the deck, which is the button, and the card dealt from
/// it face up beside it. Drawn where Zyme Draw's panel has one: a
/// placement and a round, never the opening, the stash's notice, the
/// Coda's choice or the finished piece.
pub struct Dock {
    pub shown: bool,
    pub face: Option<Face>,
    /// A card turned off the top of the deck (Skim's): shown large in the
    /// panel, named under it, while the deck shows the next back ([456]).
    pub top: Option<Face>,
    pub count: String,
    pub hint: String,
    pub action: String,
    pub enabled: bool,
    /// The slot above the deck: a one-shot line while one stands, else the
    /// Delay token while its right is held.
    pub notice: String,
    pub delay_held: bool,
    /// How many one-shot lines have been said: each new one animates in.
    pub notices: u64,
    /// How many cards have turned over: each new one flips.
    pub deals: u64,
}

/// The Delay token's card, face up above the deck.
pub const DELAY_TOKEN: Face = Face { id: "delay", variant: 1, name: "Delay" };

/// A grid as the window shows it.
pub struct GridView<'a> {
    pub title: String,
    pub hint: String,
    pub confirm: String,
    pub foot: String,
    pub ready: bool,
    pub columns: usize,
    pub rows: usize,
    pub tiles: Vec<(Option<&'a RgbaImage>, &'static str)>,
    pub version: u64,
}

/// The card's page as the window shows it (`card::Page`): its words, the
/// piece as it stands beside a choice, and its cards, the chosen one
/// marked.
pub struct PageView<'a> {
    pub title: &'static str,
    pub hint: String,
    /// The piece as it stands (Zyme Draw's `workUrl`, the last state kept),
    /// beside the cards; none with nothing to choose. With `version`, the
    /// window remakes its image only when it changes.
    pub glance: Option<&'a RgbaImage>,
    pub version: (u64, usize),
    /// The page's body is one picture shown whole (the stash's return):
    /// `picture` is it, once it has been read.
    pub whole: bool,
    pub picture: Option<&'a RgbaImage>,
    pub cards: Vec<deck::Count>,
    pub chosen: Option<usize>,
    /// The foot's line and button; empty with nothing to choose, which
    /// has no foot.
    pub foot: &'static str,
    pub confirm: &'static str,
    pub ready: bool,
}

/// Where a face was clicked to be seen larger: Zyme Draw's six places
/// (`CardZoom`'s callers), and Skim's turned card in the panel ([456]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zoom {
    /// The card lying in the panel: the Coda at its choice and once the
    /// piece is finished, Stash Return at its notice.
    Panel,
    /// The card dealt, beside the deck.
    Dealt,
    /// The card a card has turned off the deck (Skim's), lying large in
    /// the panel: a departure from Zyme Draw, whose turned card lies on
    /// the deck and doesn't open ([456]).
    Turned,
    /// A tile on the deck overlay: one spent (the card in hand last), or
    /// one of what remains.
    Spent(usize),
    Remaining(usize),
    /// A face in the deck editor's pool.
    Pool(usize),
}

/// A card on the deck overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeckTile {
    pub face: Face,
    /// "searched", "set aside", "in hand", or none.
    pub tag: &'static str,
    /// How many of it remain: the ×count chip.
    pub count: Option<usize>,
    /// The card in hand: dealt, not yet spent.
    pub dimmed: bool,
}

/// The deck overlay as the window shows it (Zyme Draw's `HistoryOverlay`):
/// what's been spent, in order, and what remains, in no order and without
/// the Codas, each list's end state where it's empty.
pub struct DeckView {
    pub spent: Vec<DeckTile>,
    /// "Nothing yet…" with nothing spent and nothing in hand, else empty.
    pub spent_empty: &'static str,
    pub remaining: Vec<DeckTile>,
    /// "Only the Coda remains." or "The modifications are spent." with
    /// nothing left to show, else empty.
    pub remains_empty: &'static str,
    /// "…and the Coda is somewhere in here.", once the Codas are in.
    pub coda_somewhere: bool,
}

pub struct Studio {
    pub canvas: Canvas,
    pub session: Session,
    pub io: Option<AppIo>,
    draw: Draw,
    kit: Kit,
    pub grid: Option<Grid>,
    /// The pictures taken are being read (and cut).
    reading: bool,
    /// The card in hand: a dealt card's behaviour, or a placement's. Its
    /// `begun` is false while its grid or its pictures are still to come.
    hand: Option<Box<dyn Card>>,
    begun: bool,
    /// The dealt card the hand is for; none for a placement.
    dealt: Option<deck::Card>,
    /// What `Restart` and each new request count up, so work asked for
    /// before is dropped when it comes back.
    ticket: u64,
    /// The stashed picture, until it comes home.
    stash: Vec<PathBuf>,
    /// The stash, read at its notice for the page to show, until "Bring it
    /// in" hands it to its placement, with what reading it said.
    returning: Option<(Vec<Picture>, Option<String>)>,
    /// The export: under way, or how it went.
    exporting: bool,
    pub exported: Option<Result<PathBuf, String>>,
    /// The one-line notice: cleared by the next thing the user does.
    pub notice: String,
    /// The dock's one-shot line (the arc's beats, Delay's loss): cleared by
    /// the next draw. Counted, so each new one animates in.
    dock_notice: String,
    notices: u64,
    deals: u64,
    /// The cards that have come to lie in the panel (the Coda's).
    beats: u64,
    /// Why the opening has nothing to deal, when it hasn't.
    shortage: Option<Shortage>,
    /// The opening page, while it shows: no session is under way.
    pub opening: Option<Opening>,
    /// Where the card faces come from: the opening page's active set, or
    /// none for the built-in faces.
    pub face_set: Option<PathBuf>,
    /// The deck the next session is dealt from: the house deck until the
    /// deck editor hands back another, for this run of Deck.
    pub chosen: Chosen,
    /// The deck editor, while it's open over the opening page.
    pub editor: Option<Editor>,
    /// The ground the opening's placement sits on ([443]), until its
    /// commit bakes it in: paper white for each new composition.
    ground: card::Rgb,
    /// A first session and a first visit to the deck editor open their
    /// guide page by themselves ([435]); never in `--screenshot`, which
    /// turns this off so it writes nothing either.
    pub greet: bool,
    /// The guide page a first visit has just asked for, until the window
    /// takes it to start Docs.
    greeting: Option<Area>,
    /// The states kept at each commit, for the Plinth to leaf through.
    states: Vec<State>,
    /// The finished piece on the Plinth, made once the Coda lands.
    finished: Option<RgbaImage>,
    /// The state the Plinth shows: none for the finished piece.
    leaf: Option<usize>,
    /// The tile chosen on the card's page, under the deal it was chosen
    /// in: a choice from an earlier deal is no choice.
    page_chosen: Option<(u64, usize)>,
    /// Esc dropped the selection ([430], Zyme Draw's `discardActiveObject`),
    /// or a press with Move off every placed picture did (Fabric's): Move's
    /// handles are put away and Move is put down until a press picks a
    /// picture again, or the card's next key or mode takes it up.
    deselected: bool,
    /// A mask stroke pressed where the brush's circle touches no placed
    /// picture: its path in the view so far, waiting for the first picture
    /// it reaches to take the whole stroke (Zyme Draw's `onMouseDown`).
    pending: Option<Vec<(f32, f32)>>,
    /// A stroke the card in hand lays itself is under way (`Card::strokes`).
    stroking: bool,
    /// The file names of the pictures being read for a placement, which
    /// its layers list shows until they land (Zyme Draw's `placed-files`).
    loading: Vec<String>,
    /// The deck overlay is up.
    deck_open: bool,
    /// The face seen larger, over everything.
    zoomed: Option<Face>,
    /// The card in hand's commit is waiting on its work from the worker.
    committing: bool,
    /// The card in hand is committed, its round held open on the result
    /// until Continue (`Card::review`).
    reviewing: bool,
    /// What a card's random opening and its colour are drawn from:
    /// seeded with the session, so a test replays them.
    dice: fastrand::Rng,
    /// Foundry ([367]), while it's open in place of a session: the cast,
    /// and what the table found for it (`casting`).
    pub foundry: Option<Foundry>,
}

impl Studio {
    /// A session dealt from `seed`, the canvas laid with its ground, its
    /// folders `io`'s.
    pub fn new(io: Option<AppIo>, seed: u64, kit: Kit) -> Studio {
        // The piece lies on its own ground layer; past it, white, as Deck
        // always showed ([485] made the checkerboard the default).
        let mut canvas =
            Canvas::new(&TOOLS, Gate::default(), SIZE).with_undo(Cap::DEFAULT).on_ground(zyme_canvas::Ground::White);
        // Move turns and distorts (Zyme Draw's rotate handle); Hue is an
        // adjustment layer. A single press picks which placed picture to
        // arrange (`press`, [428]), as Fabric's does.
        canvas.transforms = true;
        canvas.adjustments = true;
        // Every stroke that reaches the piece is a step, even one that
        // changed nothing, as Zyme Draw's stroke engine records it ([445]).
        canvas.steps_every_stroke = true;
        let mut studio = Studio {
            canvas,
            session: Session::new(&registry::deck(), seed),
            io,
            draw: Draw::new(),
            kit,
            grid: None,
            reading: false,
            hand: None,
            begun: false,
            dealt: None,
            ticket: 0,
            stash: Vec::new(),
            returning: None,
            exporting: false,
            exported: None,
            notice: String::new(),
            dock_notice: String::new(),
            notices: 0,
            deals: 0,
            beats: 0,
            shortage: None,
            opening: None,
            face_set: None,
            chosen: Chosen::default(),
            editor: None,
            ground: ground::PAPER,
            greet: true,
            greeting: None,
            states: Vec::new(),
            finished: None,
            leaf: None,
            page_chosen: None,
            deselected: false,
            pending: None,
            stroking: false,
            loading: Vec::new(),
            deck_open: false,
            zoomed: None,
            committing: false,
            reviewing: false,
            dice: fastrand::Rng::with_seed(seed ^ 0xd1ce),
            foundry: None,
        };
        studio.lay_ground();
        studio
    }

    /// The piece back to paper white alone, with no history.
    fn lay_ground(&mut self) {
        self.ground = ground::PAPER;
        let [r, g, b] = self.ground;
        let mut doc = Document::new(SIZE.0, SIZE.1);
        doc.layers.push(Layer::new("ground", RgbaImage::from_pixel(SIZE.0, SIZE.1, image::Rgba([r, g, b, 255]))));
        card::reopen(&mut self.canvas, doc);
        self.sync_tool();
    }

    /// The opening: 24 pictures drawn from the input folder into the grid.
    /// With none to deal, there's no grid: the panel says why, as Zyme
    /// Draw's says INPUT FOLDER ERROR or NO IMAGES FOUND.
    pub fn start(&mut self) -> Option<Work> {
        let pictures = match self.deal_pictures(OPENING_GRID) {
            Ok(pictures) => pictures,
            Err(shortage) => {
                self.shortage = Some(shortage);
                Vec::new()
            }
        };
        let names = pictures.iter().map(|drawn| name(&drawn.path)).collect();
        self.session.apply(Action::SetGrid(names));
        if pictures.is_empty() {
            self.sync_tool();
            return None;
        }
        self.open_grid(pictures, true)
    }

    fn open_grid(&mut self, pictures: Vec<Drawn>, opening: bool) -> Option<Work> {
        self.ticket += 1;
        let paths: Vec<PathBuf> = pictures.iter().map(|drawn| drawn.path.clone()).collect();
        self.grid = Some(Grid::new(pictures, opening));
        self.sync_tool();
        (!paths.is_empty()).then_some(Work::Thumbs { ticket: self.ticket, paths })
    }

    /// Up to `count` different pictures from the input folder, as it is now,
    /// or why there are none. A folder that fails partway gives what it
    /// gave, and the notice says what went wrong.
    fn deal_pictures(&mut self, count: usize) -> Result<Vec<Drawn>, Shortage> {
        let Some(io) = &mut self.io else {
            return Err(Shortage::Error("No home folder: there are no pictures to deal.".to_owned()));
        };
        io.refresh();
        // Zyme Draw's server's words for a folder it can't list.
        let Some(input) = io.input() else {
            return Err(Shortage::Error("Input folder is not configured.".to_owned()));
        };
        if input.missing {
            return Err(Shortage::Missing(input.folder));
        }
        let skipped = io.config().skipped();
        let mut pictures: Vec<Drawn> = Vec::new();
        // The draw starts a new round once every picture's been seen: a
        // picture already here means the folder has no more to give.
        for _ in 0..count {
            match self.draw.draw(&input.folder, &skipped) {
                Ok(Some(drawn)) if !pictures.contains(&drawn) => pictures.push(drawn),
                Ok(_) => break,
                Err(e) => {
                    let error = format!("Cannot read input folder: {e}");
                    if pictures.is_empty() {
                        return Err(Shortage::Error(error));
                    }
                    self.notice = error;
                    break;
                }
            }
        }
        if pictures.is_empty() {
            return Err(Shortage::Empty(input.folder));
        }
        Ok(pictures)
    }

    /// A tile clicked: the opening's take cycles (place, stash, both
    /// placed, back), as Zyme Draw's `GridPicker`; a card's grid takes one.
    pub fn tile(&mut self, index: usize) {
        self.notice.clear();
        let Some(grid) = &mut self.grid else { return };
        if index >= grid.takes.len() || self.reading {
            return;
        }
        if !grid.opening {
            let chosen = grid.takes[index].is_some();
            grid.takes.iter_mut().for_each(|take| *take = None);
            if !chosen {
                grid.takes[index] = Some(Take::Place);
            }
            return;
        }
        match grid.takes[index] {
            // The second pick's cycle: stash, then both placed.
            Some(Take::Stash) => grid.takes[index] = Some(Take::Place),
            Some(Take::Place) => {
                grid.takes[index] = None;
                // Never a stash without a place: the other pick steps up.
                for take in grid.takes.iter_mut().flatten() {
                    *take = Take::Place;
                }
            }
            None => {
                let taken = grid.taken();
                if taken < 2 {
                    grid.takes[index] = Some(if taken == 0 { Take::Place } else { Take::Stash });
                }
            }
        }
    }

    /// Esc on a grid: the picks put back.
    pub fn clear_grid(&mut self) -> bool {
        let Some(grid) = &mut self.grid else { return false };
        grid.takes.iter_mut().for_each(|take| *take = None);
        true
    }

    fn grid_ready(&self) -> bool {
        self.grid.as_ref().is_some_and(|grid| grid.taken() == if grid.opening { 2 } else { 1 })
    }

    /// The grid's choice confirmed: its pictures are read (and cut) on a
    /// worker, and land when they come back (`finish`).
    pub fn confirm_grid(&mut self) -> Option<Work> {
        if !self.grid_ready() || self.reading {
            return None;
        }
        let grid = self.grid.take()?;
        let placed = grid.with(Take::Place);
        self.panel_taken(&grid, &placed);
        let (cutter, shatter) = if grid.opening {
            let stashed = grid.with(Take::Stash);
            if !self.session.apply(Action::ConfirmPick { placed: placed.clone(), stashed: stashed.clone() }) {
                self.grid = Some(grid);
                return None;
            }
            self.stash = stashed.iter().map(PathBuf::from).collect();
            self.hand = Some(Box::new(Graft::opening()));
            self.begun = false;
            self.dealt = None;
            (None, false)
        } else {
            self.hand.as_ref().map_or((None, false), |hand| (hand.cutter(), hand.shatters()))
        };
        self.read_pictures(placed.iter().map(PathBuf::from).collect(), cutter, shatter)
    }

    fn read_pictures(&mut self, paths: Vec<PathBuf>, cutter: Option<Cutter>, shatter: bool) -> Option<Work> {
        self.ticket += 1;
        self.reading = true;
        self.loading = paths.iter().map(|path| graft::file_name(&name(path))).collect();
        self.sync_tool();
        // Foundry's panel picture is fitted whole inside the face; a
        // graffiti card's land as a session's do, on the face.
        let panel = self.foundry.as_ref().filter(|foundry| foundry.cast.phase() == foundry::Phase::PanelPick);
        let contain = panel.map(|foundry| foundry.master);
        let size = self.canvas.piece.size();
        Some(Work::Pictures { ticket: self.ticket, paths, cutter, shatter, contain, size })
    }

    /// What a worker found comes back, and the work it leads to, if any
    /// (a commit's work landing deals the next card).
    pub fn finish(&mut self, done: Done) -> Option<Work> {
        match done {
            Done::Thumbs { ticket, thumbs } if ticket == self.ticket => {
                if let Some(grid) = &mut self.grid {
                    grid.thumbs = thumbs;
                    grid.version += 1;
                }
            }
            Done::Pictures { ticket, pictures, note } if ticket == self.ticket => {
                self.reading = false;
                self.loading.clear();
                // The stash, read for its page: it waits there for "Bring
                // it in".
                if self.hand.is_none() && self.session.phase() == Phase::StashReturnNotice {
                    self.returning = Some((pictures, note));
                } else if let Some(hand) = &mut self.hand {
                    hand.begin(Ctx { canvas: &mut self.canvas, session: &self.session }, pictures, note);
                    self.begun = true;
                    self.deselected = false;
                }
                self.sync_tool();
            }
            Done::Plates { ticket, thumbs } if ticket == self.ticket => self.plates_read(thumbs),
            Done::Plate { ticket, pixels } if ticket == self.ticket => return self.plate_landed(pixels),
            Done::Exported { ticket, result } if ticket == self.ticket => {
                self.exporting = false;
                self.exported = Some(result);
            }
            Done::Card { ticket, answer } if ticket == self.ticket && self.committing => {
                self.committing = false;
                if let Some(hand) = &mut self.hand {
                    hand.landed(Ctx { canvas: &mut self.canvas, session: &self.session }, answer);
                }
                return self.committed();
            }
            _ => {}
        }
        None
    }

    /// The card in hand's tool, taken up; the gate open only while it
    /// has one and nothing is in the way (a grid, a read under way).
    fn sync_tool(&mut self) {
        let tool = self
            .hand
            .as_ref()
            .filter(|_| self.live())
            .and_then(|h| h.tool())
            // Deselected, Move is put down as nothing in hand is.
            .filter(|&tool| !(self.deselected && tool == Kind::Move));
        // With nothing to work by hand, a tool with no handles is held
        // behind the shut gate, so Move's handles don't hang over a piece
        // nothing can move (the window hides its ring).
        self.canvas.budget.open = true;
        self.canvas.choose_tool(tool.unwrap_or(Kind::Noise));
        self.canvas.budget.open = tool.is_some();
        // The mask brush paints the current picture's mask; anything else
        // works its pixels.
        self.canvas.piece.target_mask(tool == Some(Kind::Brush));
    }

    /// A press in the view at (`x`, `y`), `control` as the canvas's
    /// `pointer_down` has it ([428]). A pan or a brush resize goes straight
    /// to the canvas. Otherwise, with a card's pictures placed, Zyme Draw's
    /// picking comes first: with Move, a press on the current picture's
    /// handles takes them, else the topmost placed picture under the press
    /// is picked and the same press drags it (Fabric's `findTarget`), and a
    /// press off every one drops the selection, as Fabric's does, moving
    /// nothing. With the mask brush, the topmost placed picture its circle
    /// touches takes the whole stroke (`brushCore.js`'s `resolveTarget`);
    /// touching none, the stroke waits for the first it reaches (`moved`).
    pub fn press(&mut self, x: f32, y: f32, control: bool) {
        self.sync_tool();
        self.pending = None;
        // Foundry's type, over the picture, takes the press first.
        if !control && self.type_press(x, y) {
            return;
        }
        let sized = self.canvas.shift.held() && self.canvas.tool().sized();
        if !(control || self.canvas.hand_out() || sized) {
            let at = self.canvas.camera.to_canvas(x, y);
            // A card that lays its own strokes takes the whole press.
            let live = self.live();
            if let Some(hand) = self.hand.as_mut().filter(|hand| live && hand.strokes()) {
                self.stroking = true;
                hand.stroke(Ctx { canvas: &mut self.canvas, session: &self.session }, Touch::Down(at.0, at.1));
                return;
            }
            match self.hand_tool() {
                // The current picture's handles are its own; past them,
                // the picture under the press; past that, the turn just
                // outside a corner, which is the empty canvas there.
                Some(Kind::Move) if !self.on_handle(at) => match graft::under(&self.canvas, self.placed(), at, 0.0) {
                    Some(index) => {
                        self.deselected = false;
                        self.canvas.piece.choose(index);
                        self.sync_tool();
                    }
                    None if self.turns_at(at) => {}
                    None => {
                        self.deselect();
                        return;
                    }
                },
                Some(Kind::Brush) => match graft::under(&self.canvas, self.placed(), at, self.brush_radius()) {
                    Some(index) => {
                        self.canvas.piece.choose(index);
                        self.sync_tool();
                    }
                    None => {
                        self.pending = Some(vec![(x, y)]);
                        return;
                    }
                },
                _ => {}
            }
        }
        self.canvas.pointer_down(x, y, control);
    }

    /// The pointer moved in the view. A mask stroke waiting for a picture
    /// keeps its path, and the first placed picture the brush's circle
    /// touches takes the stroke from where it was pressed (Zyme Draw's
    /// `onMouseMove`); otherwise it's the canvas's.
    pub fn moved(&mut self, x: f32, y: f32) -> Moved {
        if self.type_moved(x, y) {
            return Moved::Nothing;
        }
        if self.stroking {
            let (x, y) = self.canvas.camera.to_canvas(x, y);
            let Some(hand) = &mut self.hand else { return Moved::Nothing };
            let changed = hand.stroke(Ctx { canvas: &mut self.canvas, session: &self.session }, Touch::To(x, y));
            return if changed { Moved::Frame } else { Moved::Nothing };
        }
        // A card that follows the pointer (Lift's copy in hand) takes its
        // moves with no press, unless a pan or a resize is the canvas's.
        let live = self.live();
        if !self.canvas.pressing()
            && let Some(hand) = self.hand.as_mut().filter(|hand| live && hand.strokes() && hand.follows())
        {
            let (x, y) = self.canvas.camera.to_canvas(x, y);
            let changed = hand.stroke(Ctx { canvas: &mut self.canvas, session: &self.session }, Touch::To(x, y));
            return if changed { Moved::Frame } else { Moved::Nothing };
        }
        let Some(path) = self.pending.as_mut() else { return self.canvas.pointer_moved(x, y) };
        path.push((x, y));
        let at = self.canvas.camera.to_canvas(x, y);
        let Some(index) = graft::under(&self.canvas, self.placed(), at, self.brush_radius()) else {
            return Moved::Nothing;
        };
        let path = self.pending.take().unwrap_or_default();
        self.canvas.piece.choose(index);
        self.sync_tool();
        let mut path = path.into_iter();
        if let Some((x, y)) = path.next() {
            self.canvas.pointer_down(x, y, false);
        }
        for (x, y) in path {
            self.canvas.pointer_moved(x, y);
        }
        Moved::Frame
    }

    /// The press ends: a mask stroke that never reached a picture leaves
    /// nothing. True when the canvas's gesture marked pixels.
    pub fn release(&mut self) -> bool {
        if self.type_release() {
            return false;
        }
        if self.pending.take().is_some() {
            return false;
        }
        if std::mem::take(&mut self.stroking) {
            let Some(hand) = &mut self.hand else { return false };
            return hand.stroke(Ctx { canvas: &mut self.canvas, session: &self.session }, Touch::Up);
        }
        self.canvas.pointer_up()
    }

    /// The card in hand's tool while it works the canvas, whether or not
    /// Esc has put Move down.
    fn hand_tool(&self) -> Option<Kind> {
        self.hand.as_ref().filter(|_| self.live()).and_then(|hand| hand.tool())
    }

    /// A press is under way: the canvas's, or a stroke the card lays.
    fn pressing(&self) -> bool {
        self.canvas.pressing() || self.stroking
    }

    /// The card in hand works now: begun, nothing in the way (a grid, a
    /// read), and not committed (its work landing, or its result held
    /// open for review).
    fn live(&self) -> bool {
        self.begun && self.grid.is_none() && !self.reading && !self.committing && !self.reviewing
    }

    /// The layers of the pictures the card in hand placed, bottom first.
    fn placed(&self) -> Range<usize> {
        self.hand.as_ref().map_or(0..0, |hand| hand.placed(&self.canvas))
    }

    /// Half the brush's size in canvas pixels, at the zoom now.
    fn brush_radius(&self) -> f32 {
        self.canvas.settings().size / 2.0 / self.canvas.camera.zoom()
    }

    /// A Move press at (`x`, `y`) on the canvas takes one of the current
    /// picture's handles, as the canvas's Move does (`HANDLE_REACH`):
    /// Fabric's controls come before any picture under them.
    fn on_handle(&self, (x, y): (f32, f32)) -> bool {
        let Some(rect) = self.canvas.grips() else { return false };
        let reach = HANDLE_REACH / self.canvas.camera.zoom();
        Handle::ALL.into_iter().any(|handle| {
            let (hx, hy) = handle.on(rect);
            (hx - x).hypot(hy - y) <= reach
        })
    }

    /// A Move press at (`x`, `y`) on the canvas turns the current picture
    /// from just outside a corner, as the canvas's Move does (`TURN_REACH`).
    fn turns_at(&self, (x, y): (f32, f32)) -> bool {
        let reach = transform::TURN_REACH / self.canvas.camera.zoom();
        self.canvas.quad().is_some_and(|quad| transform::turns_at(&quad, x, y, reach))
    }

    /// The layers list's drag ([428], Zyme Draw's `handleReorderLayer`):
    /// row `from` dropped on row `to`, both counted from the top, and the
    /// pictures restacked to match, an undo step for each place moved. The
    /// picture being arranged stays the one arranged. Not during a press.
    /// True if anything moved.
    pub fn reorder(&mut self, from: usize, to: usize) -> bool {
        let placed = self.placed();
        if from == to || from >= placed.len() || to >= placed.len() || !self.begun || self.pressing() {
            return false;
        }
        let current = self.canvas.piece.current();
        let (layer, target) = (placed.end - 1 - from, placed.end - 1 - to);
        self.canvas.piece.choose(layer);
        let step = if target > layer { Arrange::Up } else { Arrange::Down };
        let mut moved = false;
        for _ in 0..layer.abs_diff(target) {
            moved |= self.canvas.arrange(step);
        }
        // Where the one arranged before has gone: the dragged one to its
        // drop, each it passed one place towards where that one was.
        if let Some(current) = current {
            let now = if current == layer {
                target
            } else if layer < current && current <= target {
                current - 1
            } else if target <= current && current < layer {
                current + 1
            } else {
                current
            };
            self.canvas.piece.choose(now);
        }
        self.sync_tool();
        moved
    }

    /// A control in the panel, or a key the card takes, moved.
    pub fn control(&mut self, input: Input) -> Option<Work> {
        if !matches!(input, Input::Slide { .. }) {
            self.notice.clear();
        }
        // Foundry's own rows (the run, the plate's tint, the panel's
        // buttons) before the picture in hand's.
        if let Some(work) = self.type_control(input).or_else(|| self.cast_control(input)) {
            return work;
        }
        // A card's own key still reaches it while it lays a stroke, as
        // Zyme Draw's keys do mid-drag (Gwarp's Esc backing a drag out).
        let own_key = self.stroking && matches!(input, Input::Hotkey(_));
        if !self.begun || self.committing || self.reviewing || (self.pressing() && !own_key) {
            return None;
        }
        // A key or a mode for the card takes its tool up again, Move's
        // handles with it, as the canvas's own rule has it ([129]).
        if matches!(input, Input::Key(_) | Input::Choose { .. }) {
            self.deselected = false;
        }
        let hand = self.hand.as_mut()?;
        let reply = hand.update(Ctx { canvas: &mut self.canvas, session: &self.session }, input);
        match reply {
            Reply::Deck(action) if hand.may(&action) => {
                self.session.apply(action);
                // Searcher took a card: it's this round's now.
                let current = self.session.current();
                if current != self.dealt
                    && let Some(card) = current
                {
                    if let Some(mut old) = self.hand.take() {
                        old.cleanup(Ctx { canvas: &mut self.canvas, session: &self.session });
                    }
                    return self.take_up(card);
                }
            }
            Reply::Changed | Reply::Deck(_) | Reply::Nothing => {}
        }
        self.sync_tool();
        None
    }

    /// The deck can be drawn now: the round's work is ready to commit, or
    /// there's nothing in hand and a card to deal.
    pub fn can_draw(&self) -> bool {
        if self.opening.is_some()
            || self.grid.is_some()
            || self.reading
            || self.committing
            || self.reviewing
            || self.pressing()
        {
            return false;
        }
        // Foundry's working deck is drawn as a round's, and nothing else
        // in a cast is a draw.
        let phase = match &self.foundry {
            Some(foundry) if foundry.cast.phase() == foundry::Phase::Working => Phase::Working,
            Some(_) => return false,
            None => self.session.phase(),
        };
        match (phase, &self.hand) {
            (Phase::Placement | Phase::StashReturn, Some(_)) => self.begun,
            (Phase::Working, Some(hand)) => self.begun && hand.ready(&self.session),
            (Phase::Working, None) => true,
            _ => false,
        }
    }

    /// The deck pressed: the card in hand committed, the piece flattened
    /// (its history with it), and the next card dealt; or, for a card
    /// whose commit leaves work for the worker, that work asked for, the
    /// rest when it lands (`finish`).
    pub fn draw_pressed(&mut self) -> Option<Work> {
        // Foundry's deck is its working deck, after the Press: before it,
        // Enter at the panel is Continue to the type; on the Proof, the
        // next impression or another cast.
        if let Some(foundry) = &self.foundry {
            match foundry.cast.phase() {
                foundry::Phase::Working => {}
                foundry::Phase::Complete => return self.after_proof(),
                _ => return self.continue_to_type(),
            }
        }
        if !self.can_draw() {
            return None;
        }
        self.notice.clear();
        // Any draw is the next thing done: whatever the dock was saying has
        // been seen.
        self.dock_notice.clear();
        if let Some(hand) = &mut self.hand {
            hand.commit(Ctx { canvas: &mut self.canvas, session: &self.session });
            if let Some(job) = hand.commit_work(Ctx { canvas: &mut self.canvas, session: &self.session }) {
                self.committing = true;
                self.ticket += 1;
                self.sync_tool();
                return Some(Work::Card { ticket: self.ticket, job });
            }
        }
        self.committed()
    }

    /// The card's commit done: the piece flattened, then the round held
    /// open on the result for a card with a review (the camera fitted and
    /// its band the default, as Zyme Draw's re-fit by hand there), or
    /// ended and the next card dealt.
    fn committed(&mut self) -> Option<Work> {
        let Some(hand) = &self.hand else { return self.end_round() };
        let (touches, review) = (hand.touches(), hand.review());
        // A card that never touches the canvas is never flattened, and
        // keeps no state: nothing changed (Zyme Draw's `skipBake`).
        if touches {
            let label = match (self.session.phase(), self.dealt) {
                (Phase::Placement, _) => "the opening".to_owned(),
                (Phase::StashReturn, _) => "the stash return".to_owned(),
                (_, Some(card)) => format!("after {}", card.name()),
                (_, None) => String::new(),
            };
            self.flatten(label);
        }
        if review.is_some() {
            self.reviewing = true;
            self.canvas.camera.set_zoom_bounds(None);
            self.canvas.camera.fit();
            self.sync_tool();
            return None;
        }
        self.end_round()
    }

    /// The round over: the rules told, and the next card dealt.
    fn end_round(&mut self) -> Option<Work> {
        if self.foundry.is_some() {
            return self.round_cast();
        }
        let before = (self.session.rounds_dealt(), self.session.codas_shuffled());
        if self.hand.take().is_some() {
            let action = if self.session.phase() == Phase::Working { Action::Commit } else { Action::EndPlacement };
            self.session.apply(action);
        }
        self.reviewing = false;
        self.begun = false;
        self.dealt = None;
        let work = self.deal();
        self.arc(before);
        work
    }

    /// Continue on the canvas, click-only ([438], Zyme Draw's
    /// `handleReviewContinue`): the round held open on its result ends,
    /// and the next card is dealt.
    pub fn continue_review(&mut self) -> Option<Work> {
        if !self.reviewing {
            return None;
        }
        self.notice.clear();
        self.end_round()
    }

    /// The button the canvas area floats while the round is held open on
    /// its result, if it is.
    pub fn review(&self) -> Option<&'static str> {
        self.hand.as_ref().filter(|_| self.reviewing).and_then(|hand| hand.review()).map(|review| review.label)
    }

    /// The line in the canvas area's corner while a commit's work runs,
    /// for a card with a review that says why (Zyme Draw's `waitNote`);
    /// empty otherwise.
    pub fn wait_note(&self) -> &'static str {
        self.hand.as_ref().filter(|_| self.committing).and_then(|hand| hand.review()).map_or("", |review| review.wait)
    }

    /// The card in hand's keys are open: in a round, the card dealt and
    /// working, never committed (Zyme Draw's `cardLive`).
    fn keys_open(&self) -> bool {
        (self.session.phase() == Phase::Working || self.casting_rounds()) && self.dealt.is_some() && self.live()
    }

    /// The card in hand's own keys now (`Card::hotkeys`), while its keys
    /// are open.
    pub fn hotkeys(&self) -> Vec<Hotkey> {
        self.hand.as_ref().filter(|_| self.keys_open()).map_or_else(Vec::new, |hand| hand.hotkeys())
    }

    /// The card in hand has a colour control N rolls again, now.
    pub fn has_colour(&self) -> bool {
        self.keys_open() && self.hand.as_ref().is_some_and(|hand| hand.colour().is_some())
    }

    /// The colour of the card in hand's colour control, for a card with one.
    pub fn hand_colour(&self) -> Option<card::Rgb> {
        self.hand.as_ref().and_then(|hand| hand.colour())
    }

    /// N ([438], Zyme Draw's): a new random hue for the card's colour
    /// control.
    pub fn recolour(&mut self) -> Option<Work> {
        if !self.has_colour() {
            return None;
        }
        let colour = card::random_colour(&mut self.dice);
        self.control(Input::Colour(colour))
    }

    /// A colour chosen in the picker the card's colour row opens, as hex:
    /// the card's colour, as N's is. Hex that isn't a colour changes
    /// nothing, and the picker reads back the colour the card has.
    pub fn pick_colour(&mut self, hex: &str) -> Option<Work> {
        let colour = card::parse_hex(hex).filter(|_| self.has_colour() || self.inking())?;
        self.control(Input::Colour(colour))
    }

    /// The ground picker, while it shows: the opening's placement, not
    /// the stash's return, whose ground is already the piece's pixels
    /// (Zyme Draw's `!returning`).
    pub fn ground(&self) -> Option<Ground> {
        let open = self.foundry.is_none() && self.session.phase() == Phase::Placement;
        open.then(|| Ground::on(self.ground))
    }

    /// A ground chosen (a swatch, or Custom's picker): painted straight
    /// onto the piece's ground layer, under the pictures, with no undo
    /// step, as Zyme Draw's `fillMaster` floods the master. Nothing while
    /// a stroke is under way or the opening is committing.
    pub fn set_ground(&mut self, colour: card::Rgb) -> bool {
        if self.ground().is_none() || self.committing || self.pressing() || colour == self.ground {
            return false;
        }
        // The opening's piece is its ground with the pictures over it.
        let Some(layer) = self.canvas.piece.doc.layers.first_mut() else { return false };
        let [r, g, b] = colour;
        layer.set_pixels(RgbaImage::from_pixel(SIZE.0, SIZE.1, image::Rgba([r, g, b, 255])));
        self.canvas.piece.touch(zyme_canvas::rect::Rect::sized(0, 0, SIZE.0, SIZE.1));
        self.ground = colour;
        true
    }

    /// Custom's picker, as hex: hex that isn't a colour changes nothing.
    pub fn pick_ground(&mut self, hex: &str) -> bool {
        card::parse_hex(hex).is_some_and(|colour| self.set_ground(colour))
    }

    /// The arc's two hinges, read off what the draw changed, as Zyme Draw's
    /// `Editor.jsx` reads them (there's no arc meter): Act I ended, or the
    /// Codas went into the deck, which outranks it.
    fn arc(&mut self, (rounds, shuffled): (u32, bool)) {
        if !shuffled && self.session.codas_shuffled() {
            self.say(CODA_IN_DECK);
        } else if rounds < ACT_ONE_ROUNDS && self.session.rounds_dealt() >= ACT_ONE_ROUNDS {
            self.say(ACT_TWO_BEGINS);
        }
    }

    /// A one-shot line in the dock's slot above the deck.
    fn say(&mut self, line: &str) {
        self.dock_notice = line.to_owned();
        self.notices += 1;
    }

    /// The piece flattened to one layer at full resolution, with no
    /// history: what's committed can't be undone. A small copy is kept as
    /// a state, under `label`.
    fn flatten(&mut self, label: String) {
        let flat = zyme_format::flatten(&self.canvas.piece.doc);
        // A cast keeps no states: it has no Plinth to leaf them on.
        if self.foundry.is_none() {
            self.states.push(State { plate: plate(&flat, PLATE), label });
        }
        let (width, height) = flat.dimensions();
        let mut doc = Document::new(width, height);
        doc.layers.push(Layer::new(PIECE, flat));
        card::reopen(&mut self.canvas, doc);
    }

    /// The next card, and whatever it opens.
    fn deal(&mut self) -> Option<Work> {
        loop {
            if !self.session.apply(Action::Deal) {
                self.sync_tool();
                return None;
            }
            self.deals += 1;
            match (self.session.phase(), self.session.current()) {
                (Phase::Working, Some(card)) => return self.take_up(card),
                // A Stash Return with nothing stashed is simply gone.
                (Phase::Working, None) => continue,
                (Phase::Complete, _) => return self.export(),
                // The Stash Return: its card lies in the panel, and the stash
                // is read for the page that shows it whole before it comes
                // home (Zyme Draw's `StashReturnPreview`).
                (Phase::StashReturnNotice, _) => {
                    self.beats += 1;
                    let stash = std::mem::take(&mut self.stash);
                    return self.read_pictures(stash, None, false);
                }
                (phase, _) => {
                    // The Coda's choice lays its card in the panel.
                    if phase == Phase::CodaChoice {
                        self.beats += 1;
                    }
                    self.sync_tool();
                    return None;
                }
            }
        }
    }

    /// `card` becomes the one in hand: its grid dealt, or begun at once.
    fn take_up(&mut self, card: deck::Card) -> Option<Work> {
        let mut hand = (self.kit.cards)(card.id, self.kit);
        // Zyme Draw's fresh defaults per deal: a colour control on a random
        // hue first, then the card's own random opening.
        if hand.colour().is_some() {
            hand.seed_colour(card::random_colour(&mut self.dice));
        }
        hand.randomize(&mut self.dice);
        // The last card's band on the zoom never reaches this one.
        self.canvas.camera.set_zoom_bounds(None);
        let (pick, sample) = (hand.pick(), hand.sample());
        let (cutter, shatter) = (hand.cutter(), hand.shatters());
        self.hand = Some(hand);
        self.dealt = Some(card);
        self.begun = false;
        let dealt = match (pick, sample) {
            (Some(pick), _) => self.deal_pictures(pick.count).map(|pictures| self.open_grid(pictures, false)),
            // Pictures dealt with no grid (Rails, Char): read, then begun.
            (None, 1..) => self.deal_pictures(sample).map(|pictures| {
                let paths = pictures.into_iter().map(|drawn| drawn.path).collect();
                self.read_pictures(paths, cutter, shatter)
            }),
            (None, 0) => {
                self.finish_begin(Vec::new());
                Ok(None)
            }
        };
        dealt.unwrap_or_else(|shortage| {
            // Nothing to take: the round begins with nothing placed.
            self.notice = shortage.notice();
            self.finish_begin(Vec::new());
            None
        })
    }

    fn finish_begin(&mut self, pictures: Vec<Picture>) {
        if let Some(hand) = &mut self.hand {
            hand.begin(Ctx { canvas: &mut self.canvas, session: &self.session }, pictures, None);
            self.begun = true;
            self.deselected = false;
        }
        self.sync_tool();
    }

    /// A choice a beat offers: the stash brought in (its page's button), or
    /// the Coda set aside (the panel's row).
    pub fn choose(&mut self, index: usize) -> Option<Work> {
        self.notice.clear();
        match (self.session.phase(), index) {
            (Phase::StashReturnNotice, 0) => {
                if !self.session.apply(Action::AckStashReturn) {
                    return None;
                }
                self.hand = Some(Box::new(Graft::stash_return()));
                self.begun = false;
                self.dealt = None;
                // Read already: it begins at once. Still being read: it
                // begins when it lands, the dock saying "Loading images…".
                if let Some((pictures, note)) = self.returning.take()
                    && let Some(hand) = &mut self.hand
                {
                    hand.begin(Ctx { canvas: &mut self.canvas, session: &self.session }, pictures, note);
                    self.begun = true;
                    self.deselected = false;
                }
                self.sync_tool();
                None
            }
            // Nothing in hand: the moment you're deciding is the moment to
            // consult the deck.
            (Phase::Working, 0) if self.dealt.is_none() => {
                self.open_deck();
                None
            }
            (Phase::CodaChoice, 0) => {
                if self.session.apply(Action::DelayCoda) {
                    // Delay's token leaves the dock, and the line says why.
                    self.say(DELAY_SPENT);
                }
                None
            }
            _ => None,
        }
    }

    /// The button at the panel's foot: accepting the Coda, or a new piece
    /// once it's finished.
    pub fn primary(&mut self) -> Option<Work> {
        self.notice.clear();
        if self.foundry.is_some() {
            return self.cast_primary();
        }
        match self.session.phase() {
            Phase::CodaChoice => {
                self.session.apply(Action::AcceptCoda);
                self.export()
            }
            Phase::Complete => self.new_composition(),
            _ => None,
        }
    }

    /// Start a new composition (or Enter on the Plinth): the same deck,
    /// shuffled again, back at the opening grid, as Zyme Draw's restart.
    /// Not while the piece is still being written.
    pub fn new_composition(&mut self) -> Option<Work> {
        if self.session.phase() != Phase::Complete || self.exporting {
            return None;
        }
        self.restart()
    }

    /// Shift+R ([430], Zyme Draw's `handleRestart`): from anywhere in a
    /// session, with no confirm, the piece let go and the same deck dealt
    /// again at the opening grid; the folders, the face set and the deck
    /// chosen stay. Work under way is never cut short: an export or a
    /// cutout runs on to its end on its worker (the export is written whole
    /// into the output folder), and its answer, asked under an old ticket,
    /// is dropped when it comes back, so nothing of it lands in the new
    /// session. Nothing on the opening page or in the deck editor.
    pub fn restart_pressed(&mut self) -> Option<Work> {
        if self.opening.is_some() || self.editor.is_some() {
            return None;
        }
        if self.foundry.is_some() {
            self.recast();
            return None;
        }
        self.restart()
    }

    /// Esc ([430], Zyme Draw's): the selection dropped, Move's handles put
    /// away. Never ends or commits anything. False with none to drop.
    pub fn deselect(&mut self) -> bool {
        if self.type_deselect() {
            return true;
        }
        if !self.selected() {
            return false;
        }
        self.deselected = true;
        self.sync_tool();
        true
    }

    /// Whether Esc has something to drop: Move's handles showing.
    pub fn selected(&self) -> bool {
        self.slot_picked() || self.tool() == Some(Kind::Move) && self.canvas.grips().is_some()
    }

    /// The arranging keys reach a picture now ([431], Zyme Draw's
    /// `arranging`): the card in hand is in Arrange (a placement's or a
    /// graft card's mask modes on W, or Move by any other way), it works
    /// the canvas, its pictures have landed and no press is under way.
    /// Never with a brush in hand.
    pub fn arrangeable(&self) -> bool {
        self.slot_picked()
            || self.hand_tool() == Some(Kind::Move) && !self.placed().is_empty() && !self.canvas.pressing()
    }

    /// An arranging key ([431], `sessionBindings.js`'s `arrangeBindings`):
    /// the picture being arranged, or with none picked (Esc, or a click
    /// off every picture) the topmost placed one, as Zyme Draw's falls back
    /// to the topmost interactive object, nudged, turned or scaled; picked
    /// or not, its handles stay as they were. Zyme Draw's nudge is in its
    /// 800 × 1000 working pixels, so here each is `MASTER_SCALE` master
    /// pixels; a turn and a scale are about the picture's centre (its
    /// `originX: 'center'`). Each press is one undo step, as a drag is.
    /// False when nothing changed.
    pub fn arrange_key(&mut self, key: Arranging) -> bool {
        if let Some(done) = self.type_arrange(key) {
            return done;
        }
        if !self.arrangeable() {
            return false;
        }
        let placed = self.placed();
        let current = self.canvas.piece.current().filter(|index| !self.deselected && placed.contains(index));
        let Some(index) = current.or(placed.end.checked_sub(1)) else { return false };
        self.canvas.piece.choose(index);
        self.notice.clear();
        let step = MASTER_SCALE as i32;
        match key {
            Arranging::Nudge(dx, dy) => self.canvas.nudge(dx * step, dy * step),
            Arranging::Rotate(degrees) => self.canvas.rotate_by(degrees),
            Arranging::Scale(factor) => self.canvas.scale_by(factor),
        }
    }

    /// The finished piece onto the Plinth, and written to the output
    /// folder, stamped.
    fn export(&mut self) -> Option<Work> {
        self.hand = None;
        self.sync_tool();
        // The Coda lies in the panel again, FINISHED's.
        self.beats += 1;
        self.finished = Some(plate(&zyme_format::flatten(&self.canvas.piece.doc), FACE));
        self.leaf = None;
        let Some(io) = &mut self.io else {
            self.exported = Some(Err("there's no home folder to write it to".to_owned()));
            return None;
        };
        io.refresh();
        self.ticket += 1;
        self.exporting = true;
        let job = Export { doc: self.canvas.piece.doc.clone(), folder: io.export_folder(), stamp: stamp_now() };
        Some(Work::Export { ticket: self.ticket, job })
    }

    /// A new composition: the same deck, shuffled again, on a fresh ground.
    fn restart(&mut self) -> Option<Work> {
        self.reset();
        self.start()
    }

    /// The session put away: the card in hand cleaned up, work asked for
    /// dropped when it comes back, the deck shuffled again and the ground
    /// laid fresh.
    fn reset(&mut self) {
        // A card already committed (its work landing, or its result held
        // open) has nothing of its own left to put away.
        if let Some(mut hand) = self.hand.take()
            && !self.committing
            && !self.reviewing
        {
            hand.cleanup(Ctx { canvas: &mut self.canvas, session: &self.session });
        }
        self.committing = false;
        self.reviewing = false;
        self.session.apply(Action::Restart);
        self.ticket += 1;
        self.grid = None;
        self.begun = false;
        self.dealt = None;
        self.reading = false;
        self.stash.clear();
        self.returning = None;
        self.exported = None;
        self.exporting = false;
        self.notice.clear();
        self.dock_notice.clear();
        self.shortage = None;
        self.states.clear();
        self.finished = None;
        self.leaf = None;
        self.deselected = false;
        self.pending = None;
        self.stroking = false;
        self.loading.clear();
        self.deck_open = false;
        self.zoomed = None;
        self.foundry = None;
        self.lay_ground();
    }

    // The Plinth.

    /// C on the Plinth: the piece, then each earlier state in order, then
    /// the piece again. The last state kept is the piece itself, so it's
    /// never leafed to; with no earlier one, C does nothing.
    pub fn leaf(&mut self) -> bool {
        if self.plinth().is_none() {
            return false;
        }
        let past = self.states.len().saturating_sub(1);
        if past < 1 {
            return false;
        }
        self.leaf = match self.leaf {
            None => Some(0),
            Some(view) if view + 1 >= past => None,
            Some(view) => Some(view + 1),
        };
        true
    }

    /// The Plinth, once the Coda has landed: what's on it, and its caption
    /// (`uiText.json`'s `plinth`), only while there are earlier states to
    /// leaf through.
    pub fn plinth(&self) -> Option<PlinthView<'_>> {
        if self.session.phase() != Phase::Complete {
            return None;
        }
        let finished = self.finished.as_ref()?;
        let total = self.states.len();
        let (plate, caption) = match self.leaf.and_then(|view| self.states.get(view).map(|state| (view, state))) {
            Some((view, state)) => (&state.plate, format!("state {} of {total} · {}", view + 1, state.label)),
            None => (finished, if total > 1 { LEAF_HINT.to_owned() } else { String::new() }),
        };
        Some(PlinthView { plate, finished, caption, view: self.leaf, version: self.ticket })
    }

    /// The states kept so far, in order.
    pub fn states(&self) -> &[State] {
        &self.states
    }

    /// The folder the finished piece was written into, for Open output
    /// folder.
    pub fn saved_folder(&self) -> Option<PathBuf> {
        match &self.exported {
            Some(Ok(path)) => path.parent().map(Path::to_path_buf),
            _ => None,
        }
    }

    // The opening page.

    /// Deck's own settings file, `deck.json` beside `io.json`.
    pub fn settings_file(&self) -> Option<PathBuf> {
        self.io.as_ref().and_then(|io| zyme_io::settings::beside(io.config().file(), SLUG))
    }

    /// "← setup": back to the opening page, from anywhere in a session or
    /// at its end. The piece in progress is abandoned, with no confirm, as
    /// Zyme Draw's link does; what was exported stays exported.
    pub fn open_setup(&mut self) {
        let notice = std::mem::take(&mut self.notice);
        self.reset();
        // A notice from before (Settings couldn't be read) stays on the page.
        self.notice = notice;
        let page = Opening::new(self.io.as_ref(), self.settings_file().as_deref());
        self.face_set = page.set_folder();
        self.opening = Some(page);
        self.editor = None;
        self.sync_tool();
    }

    /// Begin session: the folders checked and written, then the opening
    /// grid dealt from them. Nothing happens while either is wrong; the
    /// page says what under its field.
    pub fn begin(&mut self) -> Option<Work> {
        if !self.take_folders() {
            return None;
        }
        // A deck holding a card Deck can't deal goes back to the editor,
        // which says which, as Zyme Draw's session start turns one away.
        let unbuilt = self.chosen.unbuilt();
        if !unbuilt.is_empty() {
            self.open_editor(unbuilt);
            return None;
        }
        self.opening = None;
        self.notice.clear();
        self.visit(Area::Session);
        // The deck chosen, dealt from this session's next seed; the house
        // deck, chosen all along, is dealt as it always was.
        let lines = self.chosen.lines();
        if self.session.spec() != lines.as_slice() {
            self.session.redeal(&lines);
        }
        self.start()
    }

    /// The opening page's folders checked and, when both pass, written:
    /// what Begin session and the Foundry door both run first, as Zyme
    /// Draw's two doors share one submit.
    fn take_folders(&mut self) -> bool {
        let Some(page) = self.opening.as_mut() else { return false };
        let Some(io) = &mut self.io else {
            page.input_error = Some("No home folder: there are no pictures to deal.".to_owned());
            return false;
        };
        page.begin(io, std::env::home_dir().as_deref())
    }

    // The deck editor.

    /// Deck editor pressed (or a session turned back, `blocked` the cards
    /// that did it): the room opens on the deck chosen now, the saved decks
    /// read from Deck's settings file.
    pub fn open_editor(&mut self, blocked: Vec<&'static str>) {
        if self.opening.is_none() {
            return;
        }
        let saved = editor::saved(self.settings_file().as_deref());
        self.editor = Some(Editor::new(&self.chosen, saved, blocked));
        self.visit(Area::Editor);
    }

    // The guide.

    /// An area visited: its guide page asked for if it hasn't been seen on
    /// this machine, as Zyme Draw's `useState(() => !guideSeen(page))`.
    fn visit(&mut self, area: Area) {
        if self.greet && !guide::seen(self.settings_file().as_deref(), area) {
            self.greeting = Some(area);
        }
    }

    /// The guide page a first visit asked for, taken once, for the window
    /// to open in Docs.
    pub fn take_greeting(&mut self) -> Option<Area> {
        self.greeting.take()
    }

    /// Docs started on an area's page, by itself or from its link: the page
    /// is seen, and never opens itself again. Unwritten, it opens itself
    /// again next time, as Zyme Draw's with no storage to write to.
    pub fn guide_shown(&mut self, area: Area) {
        if self.greet {
            let _ = guide::mark(self.settings_file().as_deref(), area);
        }
    }

    /// "← back": the opening page again, the deck chosen as it was.
    pub fn close_editor(&mut self) {
        self.editor = None;
    }

    /// Use this deck: it's the one the next session deals, and the opening
    /// page shows it. Nothing while it isn't legal.
    pub fn use_deck(&mut self) {
        let Some(chosen) = self.editor.as_ref().and_then(Editor::chosen) else { return };
        self.chosen = chosen;
        self.editor = None;
    }

    /// Save deck, or a saved deck deleted: the list written to Deck's
    /// settings file.
    pub fn save_deck(&mut self) {
        let settings = self.settings_file();
        if let Some(editor) = &mut self.editor {
            editor.save(settings.as_deref());
        }
    }

    pub fn delete_deck(&mut self, index: usize) {
        let settings = self.settings_file();
        if let Some(editor) = &mut self.editor {
            editor.delete(index, settings.as_deref());
        }
    }

    /// A field on the page typed in.
    pub fn edit(&mut self, field: Field, text: String) {
        if let Some(page) = &mut self.opening {
            page.edit(field, text);
        }
    }

    /// A folder browser closed on the page: its folder in the field.
    pub fn picked(&mut self, chosen: Option<PathBuf>) {
        let settings = self.settings_file();
        let Some(page) = &mut self.opening else { return };
        page.picked(chosen, settings.as_deref(), std::env::home_dir().as_deref());
        self.face_set = page.set_folder();
    }

    /// The card faces field left: the folder taken, if it can be read.
    pub fn commit_faces(&mut self) {
        let settings = self.settings_file();
        let Some(page) = &mut self.opening else { return };
        page.commit_faces(settings.as_deref(), std::env::home_dir().as_deref());
        self.face_set = page.set_folder();
    }

    /// The active set chosen (0 the built-in faces).
    pub fn choose_set(&mut self, index: usize) {
        let settings = self.settings_file();
        let Some(page) = &mut self.opening else { return };
        page.choose_set(index, settings.as_deref());
        self.face_set = page.set_folder();
    }

    /// Undo or redo inside the card in hand: never past its commit. The
    /// canvas's history, or the card's own while it keeps one
    /// (`Card::history`: Lift's held while a copy is in hand).
    pub fn undo(&mut self, redo: bool) -> bool {
        // The type has no undo, as Zyme Draw's TYPE_SETTING binds none.
        if self.stroking || self.setting_type() {
            return false;
        }
        self.notice.clear();
        let live = self.live();
        if let Some(hand) = self.hand.as_mut().filter(|hand| live && hand.history(&self.canvas).is_some()) {
            return hand.step(Ctx { canvas: &mut self.canvas, session: &self.session }, redo);
        }
        if redo { self.canvas.redo() } else { self.canvas.undo() }
    }

    /// Whether Undo and Redo can be pressed now: the card's own, or the
    /// canvas's history.
    pub fn can_undo(&self) -> (bool, bool) {
        let own = self.hand.as_ref().filter(|_| self.live()).and_then(|hand| hand.history(&self.canvas));
        own.unwrap_or((self.canvas.piece.can_undo(), self.canvas.piece.can_redo()))
    }

    /// The card in hand takes the pointer's moves with no press
    /// (`Card::follows`): the view sends them while it does.
    pub fn follows(&self) -> bool {
        self.hand.as_ref().filter(|_| self.live()).is_some_and(|hand| hand.strokes() && hand.follows())
    }

    /// The rectangle the card in hand shows over the canvas now
    /// (`Card::marquee`).
    pub fn marquee(&self) -> Option<[f32; 4]> {
        self.hand.as_ref().filter(|_| self.live()).and_then(|hand| hand.marquee())
    }

    /// The lattice the card in hand shows over the canvas now
    /// (`Card::lattice`, Gwarp's).
    pub fn lattice(&self) -> Option<crate::card::Guides> {
        self.hand.as_ref().filter(|_| self.live()).and_then(|hand| hand.lattice(&self.canvas))
    }

    // What the window shows.

    pub fn panel(&self) -> Panel {
        if let Some(foundry) = &self.foundry {
            return self.cast_panel(foundry);
        }
        let phase = self.session.phase();
        let mut panel = Panel {
            title: String::new(),
            card: None,
            beats: self.beats,
            name: String::new(),
            lines: Vec::new(),
            controls: Vec::new(),
            choices: Vec::new(),
            primary: String::new(),
            undo: false,
            saved: None,
            saved_note: String::new(),
            layers: Vec::new(),
        };
        let say = |text: &str| text.to_owned();
        // The Coda, as it lies in the panel at its choice and at the end.
        let coda =
            || self.session.current().map_or(Face { id: cards::CODA, variant: 1, name: cards::CODA_NAME }, Face::from);
        match phase {
            // Zyme Draw's `OpeningPickPanel`: the opening, or why there's
            // nothing to pick from.
            Phase::OpeningPick => match &self.shortage {
                None => {
                    panel.title = say("THE OPENING");
                    panel.lines.push(Said::hint(
                        "Take two from the grid: one placed now, one stashed. Its return card is shuffled into the deck straight away, and the stash comes home when that card is drawn.",
                    ));
                }
                Some(Shortage::Error(e)) => {
                    panel.title = say("INPUT FOLDER ERROR");
                    panel.lines.push(Said::error(e.as_str()));
                    panel.lines.push(Said::hint("Go back to setup to pick a different folder."));
                }
                Some(shortage @ Shortage::Missing(_)) => {
                    panel.title = say("INPUT FOLDER MISSING");
                    panel.lines.push(Said::error(shortage.notice()));
                }
                Some(Shortage::Empty(_)) => {
                    panel.title = say("NO IMAGES FOUND");
                    panel.lines.push(Said::hint(
                        "Add some .png / .jpg / .jpeg / .webp files to your input folder, then reload.",
                    ));
                }
            },
            Phase::Placement | Phase::StashReturn => {
                panel.title = say(if phase == Phase::Placement { "PLACEMENT" } else { "THE STASH RETURNS" });
                self.hand_rows(&mut panel);
                // Zyme Draw's layers list: the file names alone until the
                // pictures land, then a row for each, topmost first.
                panel.layers = if self.reading {
                    self.loading.iter().map(|name| Placed { name: name.clone(), thumb: None }).collect()
                } else {
                    self.hand.as_ref().filter(|_| self.begun).map_or_else(Vec::new, |hand| hand.layers(&self.canvas))
                };
            }
            // Zyme Draw's `StashReturnNotice`: the card that did this, face
            // up, its name and what it means. The page over the canvas
            // holds the picture and "Bring it in"; the panel only reports.
            Phase::StashReturnNotice => {
                panel.title = say("THE STASH RETURNS");
                let card = self
                    .session
                    .current()
                    .map_or(Face { id: cards::STASH_RETURN, variant: 1, name: cards::STASH_RETURN_NAME }, Face::from);
                panel.name = say(card.name);
                panel.card = Some(card);
                panel.lines.push(Said::hint(
                    "The Stash Return card has come up: the image you held back is ready to rejoin the piece. Bring it in when you're ready to place it.",
                ));
            }
            // A round: "THIS ROUND", the card's name, then its tools.
            Phase::Working => match self.dealt {
                Some(card) => {
                    panel.title = say("THIS ROUND");
                    panel.name = say(card.name());
                    self.hand_rows(&mut panel);
                }
                // Nothing in hand: the one place the act and round are named.
                None => {
                    panel.title = say("THE DECK");
                    panel.lines.extend(self.session.progress().map(Said::hint));
                    panel.choices = vec![say(VIEW_THE_DECK)];
                }
            },
            Phase::CodaChoice => {
                panel.title = say("THE CODA");
                let card = coda();
                panel.name = say(card.name);
                panel.card = Some(card);
                panel.lines.push(Said::hint(
                    "The Coda has been dealt. Accepting it finishes the piece and ends the session. You still hold Delay: set the Coda aside and it shuffles back into the deck. It can come straight back on the very next draw, and Delay only works once.",
                ));
                panel.choices = vec![say("Not yet: set it aside")];
                panel.primary = say("Accept: the piece is finished");
            }
            // Zyme Draw's FINISHED panel, beside the Plinth: the Coda, its
            // name, then how the export went.
            Phase::Complete => {
                panel.title = say("FINISHED");
                let card = coda();
                panel.name = say(card.name);
                panel.card = Some(card);
                panel.lines.push(Said::hint("The piece is complete."));
                match &self.exported {
                    None if self.exporting => panel.lines.push(Said::hint("Writing PNG to your output folder…")),
                    Some(Err(e)) => panel.lines.push(Said::error(format!("Export failed: {e}"))),
                    _ => {}
                }
                panel.saved = self.exported.as_ref().and_then(|result| result.as_ref().ok()).cloned();
                if !self.exporting {
                    panel.primary = say("Start a new composition");
                }
            }
        }
        panel
    }

    /// The card in hand's part of the panel: its grid's hint, the wait, or
    /// its controls.
    fn hand_rows(&self, panel: &mut Panel) {
        let Some(hand) = &self.hand else { return };
        if self.grid.is_some() {
            panel.lines.push(Said::hint("Take one image from the grid."));
        } else if self.reading {
            panel.lines.push(Said::hint(hand.waiting()));
        } else if self.reviewing {
            // Committed: the card's words for its result, and no undo.
            panel.controls = hand.reviewing(&self.canvas, &self.session);
        } else if self.begun {
            panel.controls = hand.controls(&self.canvas, &self.session);
            panel.undo = hand.undoes();
        }
    }

    pub fn dock(&self) -> Dock {
        if let Some(foundry) = &self.foundry {
            return self.cast_dock(foundry);
        }
        let phase = self.session.phase();
        let shown = matches!(phase, Phase::Placement | Phase::StashReturn | Phase::Working);
        // The card face up beside the deck: the one dealt. A placement has
        // none: the Stash Return is spent once "Bring it in" is pressed.
        let face = match phase {
            Phase::Working => self.session.current().map(Face::from),
            _ => None,
        };
        let top = self.hand.as_ref().filter(|_| self.begun).and_then(|hand| hand.dock(&self.session)).map(Face::from);
        let remaining: usize = self.session.remaining().iter().map(|count| count.count).sum();
        let mut count = format!("{remaining} card{} remain", if remaining == 1 { "" } else { "s" });
        if !self.session.stash().is_empty() && !matches!(phase, Phase::OpeningPick | Phase::StashReturn) {
            count.push_str(" · 1 stashed");
        }
        // Zyme Draw's standing lines: what the deck will do, or why it
        // won't yet.
        let ready = self.begun && !self.reading && self.grid.is_none();
        let (hint, action) = match phase {
            // The deck inert: the commit's work landing, or the round
            // ending on the canvas.
            Phase::Working if self.committing => (COMMITTING, "Commit this round and draw"),
            Phase::Working if self.reviewing => (REVIEW_HINT, REVIEW_ACTION),
            Phase::Placement | Phase::StashReturn if !ready => ("Loading images…", "Commit this round and draw"),
            Phase::Placement | Phase::StashReturn => (
                "Draw from the deck when the arrangement is right: it bakes in for good, and the next card turns over.",
                "Commit this round and draw",
            ),
            Phase::Working if top.is_some() => (
                "The top card is turned over. Make the choice above; the deck deals again after.",
                "Commit this round and draw",
            ),
            Phase::Working if self.hand.as_ref().is_some_and(|hand| !ready || !hand.ready(&self.session)) => {
                ("Setting up…", "Commit this round and draw")
            }
            Phase::Working if self.hand.is_some() => (
                "Draw from the deck when this round is done: it bakes in for good, and the next card turns over.",
                "Commit this round and draw",
            ),
            Phase::Working => ("Draw from the deck to turn the next card.", "Draw the next card"),
            _ => ("", ""),
        };
        Dock {
            shown,
            face,
            top,
            count,
            hint: hint.to_owned(),
            action: action.to_owned(),
            enabled: self.can_draw(),
            notice: self.dock_notice.clone(),
            delay_held: self.session.delay_held(),
            notices: self.notices,
            deals: self.deals,
        }
    }

    pub fn grid_view(&self) -> Option<GridView<'_>> {
        let grid = self.grid.as_ref()?;
        let (title, hint, confirm, columns, rows) = if grid.opening {
            (
                "THE OPENING".to_owned(),
                "Take two: one to place now, one to stash for later. Or click the stashed one again to place both, holding nothing back.".to_owned(),
                "Continue: begin placement".to_owned(),
                OPENING_COLUMNS,
                OPENING_GRID.div_ceil(OPENING_COLUMNS),
            )
        } else {
            let pick = self.hand.as_ref().and_then(|hand| hand.pick());
            let (columns, rows) = grid_shape(grid.pictures.len());
            (
                pick.map_or_else(String::new, |pick| pick.title.to_owned()),
                pick.map_or_else(String::new, |pick| pick.hint.to_owned()),
                pick.map_or_else(|| "Continue".to_owned(), |pick| pick.confirm.to_owned()),
                columns,
                rows,
            )
        };
        let foot = if grid.opening {
            let placed = grid.takes.iter().filter(|take| **take == Some(Take::Place)).count();
            let stashed = grid.takes.contains(&Some(Take::Stash));
            let place = if placed > 0 { format!("{placed} to place") } else { "place —".to_owned() };
            let stash = match (stashed, placed) {
                (true, _) => "1 stashed",
                (false, 2) => "no stash",
                (false, _) => "stash —",
            };
            format!("{place} · {stash}")
        } else if grid.taken() == 1 {
            "1 taken".to_owned()
        } else {
            "take one".to_owned()
        };
        let badge = |take: &Option<Take>| match (take, grid.opening) {
            (None, _) => "",
            (Some(Take::Stash), _) => "STASH",
            (Some(Take::Place), true) => "PLACE",
            (Some(Take::Place), false) => "TAKE",
        };
        let tiles = grid.thumbs.iter().zip(&grid.takes).map(|(thumb, take)| (thumb.as_ref(), badge(take))).collect();
        Some(GridView {
            title,
            hint,
            confirm,
            foot,
            ready: self.grid_ready(),
            columns,
            rows,
            tiles,
            version: grid.version,
        })
    }

    // The card's page ([427]).

    /// The page the card in hand lays over the canvas now: once it's begun,
    /// in a round, with no grid up and nothing being read.
    fn page(&self) -> Option<card::Page> {
        if self.session.phase() == Phase::StashReturnNotice {
            return Some(stash_page());
        }
        if self.session.phase() != Phase::Working || !self.live() {
            return None;
        }
        self.hand.as_ref()?.page(&self.session)
    }

    /// A page covers the canvas.
    pub fn page_open(&self) -> bool {
        self.page().is_some()
    }

    /// The tile chosen on the page, if one is in this deal.
    pub fn page_choice(&self) -> Option<usize> {
        self.page_chosen.filter(|(deal, _)| *deal == self.deals).map(|(_, index)| index)
    }

    /// A tile on the page clicked: chosen, or put back if it was chosen, as
    /// Zyme Draw's second click. Nothing is taken until the button or Enter.
    pub fn page_tile(&mut self, index: usize) -> bool {
        self.notice.clear();
        let Some(card::Body::Cards(cards)) = self.page().map(|page| page.body) else { return false };
        if index >= cards.len() {
            return false;
        }
        self.page_chosen = (self.page_choice() != Some(index)).then_some((self.deals, index));
        true
    }

    /// Esc on the page: the choice put back.
    pub fn page_put_back(&mut self) -> bool {
        let chosen = self.page_choice().is_some();
        self.page_chosen = None;
        chosen
    }

    /// The page's button, or Enter: the tile chosen handed to the card,
    /// which takes it (Searcher's card becomes this round's).
    pub fn page_take(&mut self) -> Option<Work> {
        // The stash's page: its button brings it in. Enter never reaches
        // here with nothing chosen, so the return stays click-only.
        if self.page().is_some_and(|page| page.body == card::Body::Picture) {
            return self.choose(0);
        }
        let option = self.page_choice()?;
        if !self.page_open() {
            return None;
        }
        self.page_chosen = None;
        self.control(Input::Choose { key: card::PAGE, option })
    }

    /// The page as the window shows it.
    pub fn page_view(&self) -> Option<PageView<'_>> {
        let page = self.page()?;
        let chosen = self.page_choice();
        let whole = page.body == card::Body::Picture;
        let (cards, glance, foot, confirm) = match page.body {
            card::Body::Empty => (Vec::new(), None, "", ""),
            card::Body::Cards(cards) => (
                cards,
                self.states.last().map(|state| &state.plate),
                page.foot[usize::from(chosen.is_some())],
                page.confirm,
            ),
            card::Body::Picture => (Vec::new(), None, page.foot[0], page.confirm),
        };
        let picture = self.returning.as_ref().filter(|_| whole).and_then(|(pictures, _)| pictures.first());
        Some(PageView {
            title: page.title,
            hint: page.hint,
            glance,
            version: (self.ticket, self.states.len()),
            whole,
            picture: picture.map(|picture| &picture.pixels),
            cards,
            chosen,
            foot,
            confirm,
            ready: whole || chosen.is_some(),
        })
    }

    // The deck overlay and the card zoom ([429]).

    /// The header's `deck`, or "View the deck": the overlay over the
    /// session. Not from the opening page, where there's no session.
    pub fn open_deck(&mut self) -> bool {
        if self.opening.is_some() {
            return false;
        }
        self.deck_open = true;
        true
    }

    /// A click anywhere on the overlay: it closes.
    pub fn close_deck(&mut self) {
        self.deck_open = false;
    }

    pub fn deck_open(&self) -> bool {
        self.deck_open
    }

    /// The overlay as the window shows it, while it's up. What it may show
    /// is `deck`'s: the spent cards in order, and what remains as counts
    /// with no order and no Codas. The one extra is the card in hand,
    /// dealt and not yet spent, dimmed at the end of the spent row. Every
    /// tile wears its design's first face, as Zyme Draw's do.
    pub fn deck_view(&self) -> Option<DeckView> {
        if !self.deck_open {
            return None;
        }
        let tile = |id: &'static str, tag: &'static str, count: Option<usize>, dimmed: bool| DeckTile {
            face: Face { id, variant: 1, name: cards::name(id) },
            tag,
            count,
            dimmed,
        };
        let mut spent: Vec<DeckTile> =
            self.session.spent().iter().map(|card| tile(card.id, card.tag.unwrap_or_default(), None, false)).collect();
        let in_hand = self.session.current().filter(|_| self.session.phase() == Phase::Working);
        spent.extend(in_hand.map(|card| tile(card.id, IN_HAND, None, true)));
        let remaining: Vec<DeckTile> =
            self.session.remaining().iter().map(|count| tile(count.id, "", Some(count.count), false)).collect();
        // Zyme Draw's "only the Coda" asks whether the deck still holds a
        // card once nothing else remains. Once they're in, it always holds
        // a Coda: one leaves only to end the piece (two stay) or to come
        // back in after Delay. So the Codas being in says it.
        let shuffled = self.session.codas_shuffled();
        Some(DeckView {
            spent_empty: if spent.is_empty() { SPENT_EMPTY } else { "" },
            remains_empty: match (remaining.is_empty(), shuffled) {
                (false, _) => "",
                (true, true) => ONLY_CODA,
                (true, false) => MODS_SPENT,
            },
            coda_somewhere: shuffled && !remaining.is_empty(),
            spent,
            remaining,
        })
    }

    /// A face clicked, seen larger over everything (Zyme Draw's
    /// `CardZoom`). False, and nothing opens, where there's no face there.
    pub fn zoom(&mut self, from: Zoom) -> bool {
        let tile = |pick: fn(DeckView) -> Vec<DeckTile>, index: usize| {
            self.deck_view().and_then(|view| pick(view).get(index).map(|tile| tile.face))
        };
        let face = match from {
            Zoom::Panel => self.panel().card,
            Zoom::Dealt => self.dock().face,
            Zoom::Turned => self.dock().top,
            Zoom::Spent(index) => tile(|view| view.spent, index),
            Zoom::Remaining(index) => tile(|view| view.remaining, index),
            Zoom::Pool(index) => self
                .editor
                .as_ref()
                .and_then(|editor| editor.rows().get(index).map(|row| Face { id: row.id, variant: 1, name: row.name })),
        };
        let Some(face) = face else { return false };
        self.zoomed = Some(face);
        true
    }

    /// The face seen larger, if one is.
    pub fn zoomed(&self) -> Option<Face> {
        self.zoomed
    }

    /// A click anywhere on the zoom: it closes, and only it (the overlay
    /// under it stays).
    pub fn close_zoom(&mut self) {
        self.zoomed = None;
    }

    /// Esc while either is up: the zoom first, the overlay only when
    /// nothing is zoomed. False with neither up.
    pub fn back_out(&mut self) -> bool {
        if self.zoomed.take().is_some() {
            return true;
        }
        std::mem::replace(&mut self.deck_open, false)
    }

    /// The card in hand works the canvas by hand now.
    pub fn tool(&self) -> Option<Kind> {
        self.canvas.budget.open.then(|| self.canvas.tool())
    }

    /// Which kind of card is in hand, for a test to know what to do with
    /// it: the rules' card, never its behaviour.
    pub fn dealt(&self) -> Option<deck::Card> {
        self.dealt
    }

    pub fn reading(&self) -> bool {
        self.reading
    }

    /// The beat waiting on a choice, if one is.
    pub fn beat(&self) -> Option<CardKind> {
        match self.session.phase() {
            Phase::StashReturnNotice => Some(CardKind::Stash),
            Phase::CodaChoice | Phase::Complete => Some(CardKind::Coda),
            _ => None,
        }
    }
}
