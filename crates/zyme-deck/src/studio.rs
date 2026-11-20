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

/// A picture as a grid shows it: no more than `THUMB` on its longer side.
fn thumb(path: &Path) -> Option<RgbaImage> {
    let pixels = piece::read(path).ok()?;
    let (width, height) = pixels.dimensions();
    let scale = (THUMB as f32 / width.max(height) as f32).min(1.0);
    let side = |s: u32| ((s as f32 * scale).round() as u32).max(1);
    Some(imageops::thumbnail(&pixels, side(width), side(height)))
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
}

impl Studio {
    /// A session dealt from `seed`, the canvas laid with its ground, its
    /// folders `io`'s.
    pub fn new(io: Option<AppIo>, seed: u64, kit: Kit) -> Studio {
        let mut canvas = Canvas::new(&TOOLS, Gate::default(), SIZE).with_undo(Cap::DEFAULT);
        // Move turns and distorts (Zyme Draw's rotate handle); Hue is an
        // adjustment layer; a double-click picks which placed picture to
        // arrange.
        canvas.transforms = true;
        canvas.adjustments = true;
        canvas.picks = true;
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
        if self.grid.is_some() || self.reading || self.canvas.pressing() {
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
            if hand.touches() {
                self.flatten();
            }
            let action = if self.session.phase() == Phase::Working { Action::Commit } else { Action::EndPlacement };
            self.session.apply(action);
        }
        self.begun = false;
        self.dealt = None;
        self.deal()
    }

    /// The piece flattened to one layer at full resolution, with no
    /// history: what's committed can't be undone.
    fn flatten(&mut self) {
        let flat = zyme_format::flatten(&self.canvas.piece.doc);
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
            (Phase::Complete, 0) if !self.exporting => self.restart(),
            _ => None,
        }
    }

    /// The finished piece written to the output folder, stamped.
    fn export(&mut self) -> Option<Work> {
        self.hand = None;
        self.sync_tool();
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
        if let Some(mut hand) = self.hand.take() {
            hand.cleanup(Ctx { canvas: &mut self.canvas, session: &self.session });
        }
        self.session.apply(Action::Restart);
        self.begun = false;
        self.dealt = None;
        self.reading = false;
        self.stash.clear();
        self.exported = None;
        self.exporting = false;
        self.lay_ground();
        self.start()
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
                panel.hint = match &self.exported {
                    None if self.exporting => say("The piece is complete. Writing PNG to your output folder…"),
                    None => say("The piece is complete."),
                    Some(Ok(path)) => format!("The piece is complete. Saved to: {}", path.display()),
                    Some(Err(e)) => format!("The piece is complete. Export failed: {e}"),
                };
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
