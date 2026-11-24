//! A session at the table ([322]): the rules (`deck`), the canvas the
//! cards work on, the card in hand (`card`, made by `registry`), the grids
//! pictures are taken from and the folders they come from. Zyme Draw's
//! `Editor.jsx` lifecycle, with no window: the window (`main.rs`) hands
//! it what the user did, runs the work it asks for on a thread
//! (`Work::run`), hands back what that found (`Studio::finish`), and shows
//! what it reads (`panel`, `dock`, `grid`). It never names a card.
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

use std::path::{Path, PathBuf};

use image::{RgbaImage, imageops};
use zyme_canvas::export::{Job, What};
use zyme_canvas::{Cap, Kind, piece};
use zyme_format::{Document, Layer};
use zyme_io::{AppIo, Draw, Drawn};

use crate::card::graft::Graft;
use crate::card::{self, Canvas, Card, Control, Ctx, Cutter, Gate, Input, Picture, Reply, TOOLS};
use crate::cards;
use crate::deck::{self, Action, Kind as CardKind, OPENING_GRID, Phase, Session};
use crate::editor::{self, Chosen, Editor};
use crate::opening::{Field, Opening};
use crate::registry::{self, Kit};

/// The canvas, fixed: Zyme Draw's master, 2400 × 3000 (the author, 19
/// November 2026). Deck's limit.
pub const SIZE: (u32, u32) = (2400, 3000);

/// Deck's slug in `io.json`.
pub const SLUG: &str = "deck";

/// The ground the opening's placement sits on: Zyme Draw's default, paper
/// white.
const GROUND: [u8; 4] = [255, 255, 255, 255];

/// A grid tile's longest side, in pixels.
const THUMB: u32 = 360;

/// The flattened piece's one layer.
const PIECE: &str = "piece";

/// What the export is called: `deck-<stamp>.png`.
const EXPORT: &str = "deck";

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

/// The opening grid's shape: six across, four down.
pub const OPENING_COLUMNS: usize = 6;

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
    Thumbs { ticket: u64, paths: Vec<PathBuf> },
    Pictures { ticket: u64, paths: Vec<PathBuf>, cutter: Option<Cutter> },
    Export { ticket: u64, job: Job },
}

/// What a `Work` found.
pub enum Done {
    Thumbs { ticket: u64, thumbs: Vec<Option<RgbaImage>> },
    Pictures { ticket: u64, pictures: Vec<Picture>, note: Option<String> },
    Exported { ticket: u64, result: Result<PathBuf, String> },
}

impl Work {
    /// Does it: on a worker thread in the program, inline in the tests.
    pub fn run(self) -> Done {
        match self {
            Work::Thumbs { ticket, paths } => Done::Thumbs { ticket, thumbs: paths.iter().map(|p| thumb(p)).collect() },
            Work::Pictures { ticket, paths, cutter } => {
                let mut notes = Vec::new();
                let pictures = paths
                    .iter()
                    .filter_map(|path| match read(path, cutter) {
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
            Work::Export { ticket, job } => Done::Exported { ticket, result: job.run() },
        }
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

/// A picture taken, read and fitted to land, and cut out if the card cuts;
/// the note says when a cutout couldn't be made.
fn read(path: &Path, cutter: Option<Cutter>) -> Result<(Picture, Option<String>), String> {
    let pixels = piece::fit(piece::read(path)?, SIZE);
    let (pixels, note) = match cutter {
        None => (pixels, None),
        Some(cut) => match cut(&pixels).ok().and_then(|mask| zyme_matte::cut(&pixels, &mask, true)) {
            Some(cutout) => (cutout, None),
            None => (pixels, Some(registry::DEGRADED.to_owned())),
        },
    };
    let name = path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    Ok((Picture { name, pixels, derived_from: self::name(path) }, note))
}

/// What the side panel shows: the moment's title and words, the card's
/// controls, and the buttons a beat offers.
pub struct Panel {
    pub title: String,
    pub progress: String,
    pub hint: String,
    pub controls: Vec<Control>,
    /// Click-only choices: the stash's return, the Coda's, a new piece.
    pub choices: Vec<String>,
    /// Undo and redo, while a card that works the canvas is in hand.
    pub undo: bool,
    /// Where the finished piece was written, once it has been: Zyme Draw's
    /// "Saved to:", its thumbnail and Open output folder go with it.
    pub saved: Option<PathBuf>,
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
/// it face up beside it.
pub struct Dock {
    pub face: Option<Face>,
    /// A card turned face up on the deck itself (Skim's).
    pub top: Option<Face>,
    pub count: String,
    pub hint: String,
    pub action: String,
    pub enabled: bool,
    /// Delay's right is held.
    pub delay_held: bool,
    /// How many cards have turned over: each new one flips.
    pub deals: u64,
}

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
    /// The export: under way, or how it went.
    exporting: bool,
    pub exported: Option<Result<PathBuf, String>>,
    /// The one-line notice: cleared by the next thing the user does.
    pub notice: String,
    deals: u64,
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
    /// The states kept at each commit, for the Plinth to leaf through.
    states: Vec<State>,
    /// The finished piece on the Plinth, made once the Coda lands.
    finished: Option<RgbaImage>,
    /// The state the Plinth shows: none for the finished piece.
    leaf: Option<usize>,
}

impl Studio {
    /// A session dealt from `seed`, the canvas laid with its ground, its
    /// folders `io`'s.
    pub fn new(io: Option<AppIo>, seed: u64, kit: Kit) -> Studio {
        let mut canvas = Canvas::new(&TOOLS, Gate::default(), SIZE).with_undo(Cap::DEFAULT);
        // Move turns and distorts (Zyme Draw's rotate handle); Hue is an
        // adjustment layer. A double-click picks which placed picture to
        // arrange: the canvas's own, as every app's ([385]).
        canvas.transforms = true;
        canvas.adjustments = true;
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
            exporting: false,
            exported: None,
            notice: String::new(),
            deals: 0,
            opening: None,
            face_set: None,
            chosen: Chosen::default(),
            editor: None,
            states: Vec::new(),
            finished: None,
            leaf: None,
        };
        studio.lay_ground();
        studio
    }

    /// The piece back to its ground alone, with no history.
    fn lay_ground(&mut self) {
        let mut doc = Document::new(SIZE.0, SIZE.1);
        doc.layers.push(Layer::new("ground", RgbaImage::from_pixel(SIZE.0, SIZE.1, image::Rgba(GROUND))));
        card::reopen(&mut self.canvas, doc);
        self.sync_tool();
    }

    /// The opening: 24 pictures drawn from the input folder into the grid.
    pub fn start(&mut self) -> Option<Work> {
        let pictures = self.deal_pictures(OPENING_GRID);
        let names = pictures.iter().map(|drawn| name(&drawn.path)).collect();
        self.session.apply(Action::SetGrid(names));
        self.open_grid(pictures, true)
    }

    fn open_grid(&mut self, pictures: Vec<Drawn>, opening: bool) -> Option<Work> {
        self.ticket += 1;
        let paths: Vec<PathBuf> = pictures.iter().map(|drawn| drawn.path.clone()).collect();
        self.grid = Some(Grid::new(pictures, opening));
        self.sync_tool();
        (!paths.is_empty()).then_some(Work::Thumbs { ticket: self.ticket, paths })
    }

    /// Up to `count` different pictures from the input folder, as it is now.
    /// What went wrong, or an empty folder, goes in the notice.
    fn deal_pictures(&mut self, count: usize) -> Vec<Drawn> {
        let Some(io) = &mut self.io else {
            self.notice = "No home folder: there are no pictures to deal.".to_owned();
            return Vec::new();
        };
        io.refresh();
        let Some(input) = io.input() else {
            self.notice = "No input folder is set: choose one in Settings ▸ Nodes.".to_owned();
            return Vec::new();
        };
        let skipped = io.config().skipped();
        let mut pictures: Vec<Drawn> = Vec::new();
        // The draw starts a new round once every picture's been seen: a
        // picture already here means the folder has no more to give.
        for _ in 0..count {
            match self.draw.draw(&input.folder, &skipped) {
                Ok(Some(drawn)) if !pictures.contains(&drawn) => pictures.push(drawn),
                Ok(_) => break,
                Err(e) => {
                    self.notice = format!("Couldn't read {}: {e}", input.folder.display());
                    break;
                }
            }
        }
        if pictures.is_empty() && self.notice.is_empty() {
            self.notice = format!(
                "No images found: add some .png, .jpg or .webp files to {}, then start again.",
                input.folder.display()
            );
        }
        pictures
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
        let cutter = if grid.opening {
            let stashed = grid.with(Take::Stash);
            if !self.session.apply(Action::ConfirmPick { placed: placed.clone(), stashed: stashed.clone() }) {
                self.grid = Some(grid);
                return None;
            }
            self.stash = stashed.iter().map(PathBuf::from).collect();
            self.hand = Some(Box::new(Graft::placement("Arrange your image.")));
            self.begun = false;
            self.dealt = None;
            None
        } else {
            self.hand.as_ref().and_then(|hand| hand.cutter())
        };
        self.read_pictures(placed.iter().map(PathBuf::from).collect(), cutter)
    }

    fn read_pictures(&mut self, paths: Vec<PathBuf>, cutter: Option<Cutter>) -> Option<Work> {
        self.ticket += 1;
        self.reading = true;
        self.sync_tool();
        Some(Work::Pictures { ticket: self.ticket, paths, cutter })
    }

    /// What a worker found comes back.
    pub fn finish(&mut self, done: Done) {
        match done {
            Done::Thumbs { ticket, thumbs } if ticket == self.ticket => {
                if let Some(grid) = &mut self.grid {
                    grid.thumbs = thumbs;
                    grid.version += 1;
                }
            }
            Done::Pictures { ticket, pictures, note } if ticket == self.ticket => {
                self.reading = false;
                if let Some(hand) = &mut self.hand {
                    hand.begin(Ctx { canvas: &mut self.canvas, session: &self.session }, pictures, note);
                    self.begun = true;
                }
                self.sync_tool();
            }
            Done::Exported { ticket, result } if ticket == self.ticket => {
                self.exporting = false;
                self.exported = Some(result);
            }
            _ => {}
        }
    }

    /// The card in hand's tool, taken up; the gate open only while it
    /// has one and nothing is in the way (a grid, a read under way).
    fn sync_tool(&mut self) {
        let tool =
            self.hand.as_ref().filter(|_| self.begun && self.grid.is_none() && !self.reading).and_then(|h| h.tool());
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

    /// Before a press reaches the canvas: the mask brush on whichever
    /// placed picture is current now (a double-click may have picked
    /// another).
    pub fn before_press(&mut self) {
        self.sync_tool();
    }

    /// After a double-click's pick: the piece under the pictures (the
    /// ground, or the flattened piece) is never the one arranged.
    pub fn after_pick(&mut self, before: Option<usize>) {
        let count = self.canvas.piece.doc.layers.len();
        if self.canvas.piece.current() == Some(0)
            && count > 1
            && let Some(before) = before
        {
            self.canvas.piece.choose(before);
        }
        self.sync_tool();
    }

    /// A control in the panel, or a key the card takes, moved.
    pub fn control(&mut self, input: Input) -> Option<Work> {
        if !matches!(input, Input::Slide { .. }) {
            self.notice.clear();
        }
        if !self.begun || self.canvas.pressing() {
            return None;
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
        if self.opening.is_some() || self.grid.is_some() || self.reading || self.canvas.pressing() {
            return false;
        }
        match (self.session.phase(), &self.hand) {
            (Phase::Placement | Phase::StashReturn, Some(_)) => self.begun,
            (Phase::Working, Some(hand)) => self.begun && hand.ready(&self.session),
            (Phase::Working, None) => true,
            _ => false,
        }
    }

    /// The deck pressed: the card in hand committed, the piece flattened
    /// (its history with it), and the next card dealt.
    pub fn draw_pressed(&mut self) -> Option<Work> {
        if !self.can_draw() {
            return None;
        }
        self.notice.clear();
        if let Some(mut hand) = self.hand.take() {
            hand.commit(Ctx { canvas: &mut self.canvas, session: &self.session });
            // A card that never touches the canvas is never flattened, and
            // keeps no state: nothing changed (Zyme Draw's `skipBake`).
            if hand.touches() {
                let label = match (self.session.phase(), self.dealt) {
                    (Phase::Placement, _) => "the opening".to_owned(),
                    (Phase::StashReturn, _) => "the stash return".to_owned(),
                    (_, Some(card)) => format!("after {}", card.name()),
                    (_, None) => String::new(),
                };
                self.flatten(label);
            }
            let action = if self.session.phase() == Phase::Working { Action::Commit } else { Action::EndPlacement };
            self.session.apply(action);
        }
        self.begun = false;
        self.dealt = None;
        self.deal()
    }

    /// The piece flattened to one layer at full resolution, with no
    /// history: what's committed can't be undone. A small copy is kept as
    /// a state, under `label`.
    fn flatten(&mut self, label: String) {
        let flat = zyme_format::flatten(&self.canvas.piece.doc);
        self.states.push(State { plate: plate(&flat, PLATE), label });
        let mut doc = Document::new(SIZE.0, SIZE.1);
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
                _ => {
                    self.sync_tool();
                    return None;
                }
            }
        }
    }

    /// `card` becomes the one in hand: its grid dealt, or begun at once.
    fn take_up(&mut self, card: deck::Card) -> Option<Work> {
        let hand = registry::card(card.id, self.kit);
        let pick = hand.pick();
        self.hand = Some(hand);
        self.dealt = Some(card);
        self.begun = false;
        match pick {
            Some(pick) => {
                let pictures = self.deal_pictures(pick.count);
                if pictures.is_empty() {
                    // Nothing to take: the round begins with nothing placed.
                    self.finish_begin(Vec::new());
                    return None;
                }
                self.open_grid(pictures, false)
            }
            None => {
                self.finish_begin(Vec::new());
                None
            }
        }
    }

    fn finish_begin(&mut self, pictures: Vec<Picture>) {
        if let Some(hand) = &mut self.hand {
            hand.begin(Ctx { canvas: &mut self.canvas, session: &self.session }, pictures, None);
            self.begun = true;
        }
        self.sync_tool();
    }

    /// A choice the panel offers at a beat: the stash's return, the
    /// Coda's, or a new piece once it's finished.
    pub fn choose(&mut self, index: usize) -> Option<Work> {
        self.notice.clear();
        match (self.session.phase(), index) {
            (Phase::StashReturnNotice, 0) => {
                if !self.session.apply(Action::AckStashReturn) {
                    return None;
                }
                self.hand =
                    Some(Box::new(Graft::placement("Your stashed image comes back. Arrange it like the opening.")));
                self.begun = false;
                self.dealt = None;
                let stash = std::mem::take(&mut self.stash);
                self.read_pictures(stash, None)
            }
            (Phase::CodaChoice, 0) => {
                self.session.apply(Action::DelayCoda);
                self.notice = "Delay is spent — the next Coda ends the piece.".to_owned();
                None
            }
            (Phase::CodaChoice, 1) => {
                self.session.apply(Action::AcceptCoda);
                self.export()
            }
            (Phase::Complete, 0) => self.new_composition(),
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

    /// The finished piece onto the Plinth, and written to the output
    /// folder, stamped.
    fn export(&mut self) -> Option<Work> {
        self.hand = None;
        self.sync_tool();
        self.finished = Some(plate(&zyme_format::flatten(&self.canvas.piece.doc), FACE));
        self.leaf = None;
        let Some(io) = &mut self.io else {
            self.exported = Some(Err("there's no home folder to write it to".to_owned()));
            return None;
        };
        io.refresh();
        self.ticket += 1;
        self.exporting = true;
        let job = Job {
            what: What::Canvas(self.canvas.piece.doc.clone()),
            folder: io.export_folder(),
            name: EXPORT.to_owned(),
            stamp: zyme_io::stamp_now(),
        };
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
        if let Some(mut hand) = self.hand.take() {
            hand.cleanup(Ctx { canvas: &mut self.canvas, session: &self.session });
        }
        self.session.apply(Action::Restart);
        self.ticket += 1;
        self.grid = None;
        self.begun = false;
        self.dealt = None;
        self.reading = false;
        self.stash.clear();
        self.exported = None;
        self.exporting = false;
        self.notice.clear();
        self.states.clear();
        self.finished = None;
        self.leaf = None;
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
        let page = self.opening.as_mut()?;
        let Some(io) = &mut self.io else {
            page.input_error = Some("No home folder: there are no pictures to deal.".to_owned());
            return None;
        };
        if !page.begin(io, std::env::home_dir().as_deref()) {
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
        // The deck chosen, dealt from this session's next seed; the house
        // deck, chosen all along, is dealt as it always was.
        let lines = self.chosen.lines();
        if self.session.spec() != lines.as_slice() {
            self.session.redeal(&lines);
        }
        self.start()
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

    /// Undo or redo inside the card in hand: never past its commit.
    pub fn undo(&mut self, redo: bool) -> bool {
        self.notice.clear();
        if redo { self.canvas.redo() } else { self.canvas.undo() }
    }

    // What the window shows.

    pub fn panel(&self) -> Panel {
        let phase = self.session.phase();
        let progress = self.session.progress().unwrap_or_default();
        let mut panel = Panel {
            title: String::new(),
            progress,
            hint: String::new(),
            controls: Vec::new(),
            choices: Vec::new(),
            undo: false,
            saved: None,
        };
        let say = |text: &str| text.to_owned();
        match phase {
            Phase::OpeningPick => {
                panel.title = say("THE OPENING");
                panel.hint = say(
                    "Take two from the grid: one placed now, one stashed. Its return card is shuffled into the deck straight away, and the stash comes home when that card is drawn.",
                );
            }
            Phase::Placement | Phase::StashReturn => {
                panel.title = say(if phase == Phase::Placement { "PLACEMENT" } else { "THE STASH RETURNS" });
                self.hand_rows(&mut panel);
            }
            Phase::StashReturnNotice => {
                panel.title = say("THE STASH RETURNS");
                panel.hint = say(
                    "The Stash Return card has come up: the image you held back is ready to rejoin the piece. Bring it in when you're ready to place it.",
                );
                panel.choices = vec![say("Bring it in")];
            }
            Phase::Working => match self.dealt {
                Some(card) => {
                    panel.title = card.name().to_uppercase();
                    self.hand_rows(&mut panel);
                }
                None => {
                    panel.title = say("THE DECK");
                    panel.hint = say("Draw from the deck to turn the next card.");
                }
            },
            Phase::CodaChoice => {
                panel.title = say("THE CODA");
                panel.hint = say(
                    "The Coda has been dealt. Accepting it finishes the piece and ends the session. You still hold Delay: set the Coda aside and it shuffles back into the deck. It can come straight back on the very next draw, and Delay only works once.",
                );
                panel.choices = vec![say("Not yet: set it aside"), say("Accept: the piece is finished")];
            }
            Phase::Complete => {
                panel.title = say("FINISHED");
                // Zyme Draw's FINISHED panel, beside the Plinth.
                panel.hint = match &self.exported {
                    None if self.exporting => say("The piece is complete. Writing PNG to your output folder…"),
                    None | Some(Ok(_)) => say("The piece is complete."),
                    Some(Err(e)) => format!("The piece is complete. Export failed: {e}"),
                };
                panel.saved = self.exported.as_ref().and_then(|result| result.as_ref().ok()).cloned();
                if !self.exporting {
                    panel.choices = vec![say("Start a new composition")];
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
            panel.hint = "Take one image from the grid.".to_owned();
        } else if self.reading {
            panel.hint = hand.waiting().to_owned();
        } else if self.begun {
            panel.controls = hand.controls(&self.canvas, &self.session);
            panel.undo = hand.tool().is_some() || hand.touches();
        }
    }

    pub fn dock(&self) -> Dock {
        let phase = self.session.phase();
        // The card face up beside the deck: the one dealt, or the beat's.
        let face = match phase {
            Phase::OpeningPick | Phase::Placement => None,
            Phase::StashReturn => Some(Face { id: cards::STASH_RETURN, variant: 1, name: cards::STASH_RETURN_NAME }),
            _ => self.session.current().map(Face::from),
        };
        let top = self.hand.as_ref().filter(|_| self.begun).and_then(|hand| hand.dock(&self.session)).map(Face::from);
        let remaining: usize = self.session.remaining().iter().map(|count| count.count).sum();
        let mut count = format!("{remaining} card{} remain", if remaining == 1 { "" } else { "s" });
        if !self.session.stash().is_empty() && !matches!(phase, Phase::OpeningPick | Phase::StashReturn) {
            count.push_str(" · 1 stashed");
        }
        let (hint, action) = match phase {
            Phase::Placement | Phase::StashReturn => (
                "Draw from the deck when the arrangement is right: it bakes in for good, and the next card turns over.",
                "Commit this round and draw",
            ),
            Phase::Working if self.hand.is_some() && top.is_some() => (
                "The top card is turned over. Make the choice above; the deck deals again after.",
                "Commit this round and draw",
            ),
            Phase::Working if self.hand.is_some() => (
                "Draw from the deck when this round is done: it bakes in for good, and the next card turns over.",
                "Commit this round and draw",
            ),
            Phase::Working => ("Draw from the deck to turn the next card.", "Draw the next card"),
            _ => ("", ""),
        };
        let hint = if self.session.codas_shuffled() && phase == Phase::Working {
            "The Coda is in the deck. Any draw from here could finish the piece."
        } else {
            hint
        };
        Dock {
            face,
            top,
            count,
            hint: hint.to_owned(),
            action: action.to_owned(),
            enabled: self.can_draw(),
            delay_held: self.session.delay_held(),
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
            let count = grid.pictures.len().max(1);
            // The biggest cells the area allows: two rows up to eight.
            let (columns, rows) = if count <= 3 { (count, 1) } else { (count.div_ceil(2), 2) };
            (
                pick.map_or_else(String::new, |pick| pick.title.to_owned()),
                pick.map_or_else(String::new, |pick| pick.hint.to_owned()),
                pick.map_or_else(|| "Continue".to_owned(), |pick| pick.confirm.to_owned()),
                columns,
                rows,
            )
        };
        let foot = if grid.pictures.is_empty() {
            self.notice.clone()
        } else if grid.opening {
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
