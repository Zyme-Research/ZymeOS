//! Foundry's graffiti rounds and the Proof at the table ([369]): what
//! `FoundryEditor.jsx` does after the Press. The working deck is the
//! button, as a session's is (`handleAdvance`): one press, or Enter,
//! commits the card in hand, flattens the face to one layer with no
//! history, and deals the next. Each card is Deck's own, taken up, begun,
//! committed and cleaned up exactly as in a session's round (its grid, its
//! pictures from the input folder, its tools, keys and undo), on the face
//! rather than the 2400 × 3000 page. A Proof dealt ends the cast at once:
//! the face and its master are written to the casts folder on the worker,
//! and the panel says where, and where to copy the face for a deck to wear
//! it. With impressions left, the next starts from the sealed base with a
//! fresh working deck.

use image::RgbaImage;
use zyme_format::{Document, Layer};

use super::{COMMITTING, Dock, Face, Panel, Said, Studio, Work, stamp_now};
use crate::card;
use crate::deck::{self, Kind as CardKind};
use crate::foundry::{Action, Foundry, PROOF, Phase, casts};

/// `uiText.json`'s `foundry.working`, `foundry.proof` and `deckPanel`'s
/// words the rounds share with a session's.
pub const WORKING_TITLE: &str = "THE WORKING DECK";
const ROUND_TITLE: &str = "THIS ROUND";
pub const PROOF_NAME: &str = "Proof";
const PROOF_TITLE: &str = "THE PROOF";
const EXPORTING: &str = "Writing the cast to your casts folder…";
pub const NEXT_IMPRESSION: &str = "Next impression: return to the base";
pub const CAST_ANOTHER: &str = "Cast another";
const IDLE_HINT: &str = "Draw from the deck to turn the next card.";
const IDLE_ACTION: &str = "Draw the next card";
const ACTIVE_HINT: &str =
    "Draw from the deck when this round is done: it bakes in for good, and the next card turns over.";
const ACTIVE_ACTION: &str = "Commit this round and draw";
const SETTING_UP: &str = "Setting up…";

impl Studio {
    /// The graffiti rounds are under way: the face sealed, no Proof yet.
    pub(super) fn casting_rounds(&self) -> bool {
        self.foundry.as_ref().is_some_and(|foundry| foundry.cast.phase() == Phase::Working)
    }

    /// A Proof has been dealt: the face is cast.
    pub fn proofed(&self) -> bool {
        self.foundry.as_ref().is_some_and(|foundry| foundry.cast.phase() == Phase::Complete)
    }

    /// The round over (`COMMIT`, then `DEAL`): the cast told, and the next
    /// card dealt.
    pub(super) fn round_cast(&mut self) -> Option<Work> {
        if self.hand.take().is_some()
            && let Some(foundry) = &mut self.foundry
        {
            foundry.cast.apply(Action::Commit);
        }
        self.reviewing = false;
        self.begun = false;
        self.dealt = None;
        self.deal_cast()
    }

    /// The next card off the working deck: taken up as a session's is, or
    /// a Proof, which ends the cast.
    fn deal_cast(&mut self) -> Option<Work> {
        let foundry = self.foundry.as_mut()?;
        if !foundry.cast.apply(Action::Deal) {
            self.sync_tool();
            return None;
        }
        self.deals += 1;
        match foundry.cast.current() {
            Some(PROOF) | None => {
                // The Proof lies in the panel, flipping in.
                self.beats += 1;
                self.cast_out()
            }
            Some(id) => self.take_up(deck::Card { id, kind: CardKind::Mod, variant: 1 }),
        }
    }

    /// The Proof's export: the face as it stands, its thumbnail kept for
    /// the panel, and the two files asked of the worker.
    fn cast_out(&mut self) -> Option<Work> {
        self.hand = None;
        self.sync_tool();
        let master = zyme_format::flatten(&self.canvas.piece.doc);
        let settings = self.settings_file();
        let home = std::env::home_dir();
        let foundry = self.foundry.as_mut()?;
        foundry.thumb = Some(casts::thumb(&master));
        let id = foundry.cast.commission().map_or("card", |commission| commission.id);
        let stem = casts::stem(id, foundry.cast.impression(), foundry.cast.run(), &stamp_now());
        let Some(io) = &mut self.io else {
            self.exported = Some(Err("there's no home folder to write it to".to_owned()));
            return None;
        };
        io.refresh();
        let folder = casts::folder(settings.as_deref(), &io.export_folder(), home.as_deref());
        self.ticket += 1;
        self.exporting = true;
        self.exported = None;
        Some(Work::Cast { ticket: self.ticket, job: casts::Job { master, folder, stem } })
    }

    /// The Proof's button, or Enter on it: the next impression while the
    /// run has more, else another cast.
    pub(super) fn after_proof(&mut self) -> Option<Work> {
        let foundry = self.foundry.as_ref().filter(|foundry| foundry.cast.phase() == Phase::Complete)?;
        if foundry.cast.impression() < foundry.cast.run() {
            self.next_impression();
        } else {
            self.recast();
        }
        None
    }

    /// Back to the base (`handleNextImpression`): the face is a copy of
    /// the sealed master, with no history, and a fresh working deck waits.
    /// A write still under way runs on to its end, its answer dropped.
    fn next_impression(&mut self) {
        let Some(foundry) = &mut self.foundry else { return };
        let Some(base) = foundry.base.clone() else { return };
        if !foundry.cast.apply(Action::NextImpression) {
            return;
        }
        foundry.thumb = None;
        self.exporting = false;
        self.exported = None;
        self.ticket += 1;
        self.notice.clear();
        let (width, height) = base.dimensions();
        let mut doc = Document::new(width, height);
        doc.layers.push(Layer::new("face", base));
        card::reopen(&mut self.canvas, doc);
        self.sync_tool();
    }

    /// The panel after the Press (`FoundryPanel.jsx`'s WORKING): a round's
    /// title, the card's name and its tools, or, with nothing in hand,
    /// THE WORKING DECK and where the rounds stand.
    pub(super) fn working_rows(&self, foundry: &Foundry, panel: &mut Panel) {
        match self.dealt {
            Some(card) => {
                panel.title = ROUND_TITLE.to_owned();
                panel.name = card.name().to_owned();
                self.hand_rows(panel);
            }
            None => {
                panel.title = WORKING_TITLE.to_owned();
                panel.lines.extend(foundry.cast.progress().map(Said::hint));
            }
        }
    }

    /// The Proof's panel (`Proofed`): its title, the Proof face up, what
    /// was cast, the write and where it went, where to copy the face, and
    /// the run's next step.
    pub(super) fn proof_rows(&self, foundry: &Foundry, panel: &mut Panel) {
        let cast = &foundry.cast;
        let (impression, run) = (cast.impression(), cast.run());
        let label = cast.commission().map_or("", |commission| commission.name);
        let remaining = impression < run;
        panel.title = if run > 1 { format!("{PROOF_TITLE} · {impression} OF {run}") } else { PROOF_TITLE.to_owned() };
        panel.card = Some(Face { id: PROOF, variant: 1, name: PROOF_NAME });
        panel.name = PROOF_NAME.to_owned();
        panel.lines.push(Said::hint(if run > 1 {
            let tail = if remaining { ". The base waits for the next." } else { ". The run is complete." };
            format!("Impression {impression} of {label} is cast{tail}")
        } else {
            format!("The face of {label} is cast.")
        }));
        match &self.exported {
            None if self.exporting => panel.lines.push(Said::hint(EXPORTING)),
            Some(Err(e)) => panel.lines.push(Said::error(format!("Export failed: {e}"))),
            _ => {}
        }
        panel.saved = self.exported.as_ref().and_then(|result| result.as_ref().ok()).cloned();
        if panel.saved.is_some() {
            let id = cast.commission().map_or("card", |commission| commission.id);
            panel.saved_note = format!(
                "Drop-in ready: to put it in play, copy it into a set in your card faces folder as {}, and choose that set on the setup page. The full-res master sits alongside.",
                casts::drop_in(id, impression)
            );
        }
        panel.primary = if remaining { NEXT_IMPRESSION } else { CAST_ANOTHER }.to_owned();
    }

    /// The dock in a cast: only in the rounds, the card dealt beside the
    /// deck (`DeckDock` in `RoundPanel`, or the waiting beat's).
    pub(super) fn cast_dock(&self, foundry: &Foundry) -> Dock {
        let working = foundry.cast.phase() == Phase::Working;
        let remaining = foundry.cast.remaining();
        let ready = self.begun && !self.reading && self.grid.is_none();
        let (hint, action) = match &self.hand {
            Some(_) if self.committing => (COMMITTING, ACTIVE_ACTION),
            Some(hand) if !ready || !hand.ready(&self.session) => (SETTING_UP, ACTIVE_ACTION),
            Some(_) => (ACTIVE_HINT, ACTIVE_ACTION),
            None => (IDLE_HINT, IDLE_ACTION),
        };
        Dock {
            shown: working,
            face: self.dealt.filter(|_| working).map(Face::from),
            top: None,
            count: format!("{remaining} card{} remain", if remaining == 1 { "" } else { "s" }),
            hint: if working { hint } else { "" }.to_owned(),
            action: if working { action } else { "" }.to_owned(),
            enabled: self.can_draw(),
            notice: String::new(),
            delay_held: false,
            notices: self.notices,
            deals: self.deals,
        }
    }

    /// The cast's thumbnail for the Proof's panel, once it's written, and
    /// a version that changes with each cast.
    pub fn cast_thumb(&self) -> Option<(&RgbaImage, u64)> {
        let foundry = self.foundry.as_ref()?;
        let written = matches!(self.exported, Some(Ok(_)));
        foundry.thumb.as_ref().filter(|_| written).map(|thumb| (thumb, self.ticket))
    }
}
