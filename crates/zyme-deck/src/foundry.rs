//! Foundry ([367]): Zyme Draw's card maker (`frontend/src/foundry/`), a
//! session that makes one 745 × 1040 card face, inside Deck as it is
//! inside Zyme Draw: one program, its door on the opening page beside
//! Begin session, and back to that page by "← setup". A cast is one
//! session for one face.
//!
//! The arc, as Zyme Draw's `foundryDeck.js` has it: THE COMMISSION (the
//! card the face is for, chosen or dealt), THE PLATE (one of the plates,
//! chosen, never dealt, and the run's size), THE PANEL (a picture under
//! the plate's window, arranged and masked), THE TYPE (the name, the type
//! line, the description and the rarity mark, live over the plate in a
//! dealt pair of faces) and the Press that seals the foundation ([368]);
//! then THE WORKING DECK, the graffiti rounds on the sealed face, one card
//! a round, until a Proof is dealt and the face is cast ([369]), and, for
//! a run of more than one, the next impression from the same base.
//!
//! This module is the rules with no canvas and no window: [`Cast`] is
//! `foundryReducer`, card ids, plate files and picture paths, never
//! pixels, so a cast's steps are tested alone. The rest is laid out the
//! way the arc is:
//!
//! - [`commission`]: every face that may be cast, its name, type line and
//!   rarity, from Deck's card data (Zyme Draw's `COMMISSIONS`).
//! - [`plates`]: the plates folder, the plates in it, and the plate's tint
//!   (`plates.js`).
//! - [`panel`]: where the panel's pictures come from, the deal of twelve,
//!   and the picture under the window with the standing mask brush
//!   (`panelArt.js`, and `FoundryEditor.jsx`'s mask session).
//! - [`fonts`]: the seven faces shipped, and the style pairing dealt
//!   (`fonts.js`).
//! - [`setting`]: the type's four slots, laid out, picked, dragged, sized,
//!   inked and drawn, and each plate's learned homes (`typeLayer.js`,
//!   `rarity.js`, `slotHomes.js`).
//! - [`casts`]: the casts folder, the two files a cast writes and their
//!   names, and the corners cut (`cardCorners.js`, the server's
//!   `/api/foundry/export`).
//!
//! The table side, the canvas and the worker, is the studio's
//! (`crate::studio`), as a session's is: [`Foundry`] is what the studio
//! keeps of a cast while it's open.

pub mod casts;
pub mod commission;
pub mod fonts;
pub mod panel;
pub mod plates;
pub mod setting;

use std::path::PathBuf;

use image::RgbaImage;

use self::commission::Commission;
use self::fonts::{Face, Pair};
use self::panel::Sources;
use self::plates::Plate;
use self::setting::Setting;

/// The working face, Zyme Draw's `FACE_WIDTH` × `FACE_HEIGHT`: the exact
/// face a card wears.
pub const FACE: (u32, u32) = (745, 1040);

/// Working pixels to master pixels, as a session's 800 × 1000 is to its
/// 2400 × 3000.
pub const MASTER_SCALE: u32 = 3;

/// The master the face is made at, 2235 × 3120: the plates' own size.
pub const MASTER: (u32, u32) = (FACE.0 * MASTER_SCALE, FACE.1 * MASTER_SCALE);

/// How many pictures the panel pick deals (`FOUNDRY_TUNING.panelGrid`).
pub const PANEL_GRID: usize = 12;

/// The graffiti rounds before the Proofs are shuffled in
/// (`FOUNDRY_TUNING.workingRounds`).
pub const WORKING_ROUNDS: u32 = 3;

/// How many Proofs are shuffled into what remains (`proofCount`).
pub const PROOFS: usize = 2;

/// The Proof's id: dealing one ends the cast.
pub const PROOF: &str = "proof";

/// The working deck (`FOUNDRY_CARDS`): each graffiti card and its copies,
/// shuffled fresh for every impression. Stamp leads at three, Char and
/// Rails at two, the rest at one: 14 cards. Each is Deck's own card.
pub const WORKING_DECK: [(&str, usize); 10] = [
    ("stamp", 3),
    ("char", 2),
    ("rails", 2),
    ("dust", 1),
    ("bruise", 1),
    ("blur", 1),
    ("smieer", 1),
    ("steep", 1),
    ("hue", 1),
    ("cure", 1),
];

/// Where a cast stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Choose (or deal) the card the face is for.
    Commission,
    /// Every plate on the table: take one, and set the run.
    PlateDeal,
    /// A picture under the plate's window.
    PanelPick,
    /// The type set over the plate, live until the Press.
    TypeSetting,
    /// The foundation sealed: the graffiti rounds, one card a round.
    Working,
    /// A Proof was dealt: the face is cast.
    Complete,
}

/// What a cast has done, in order (Zyme Draw's `history`, without its
/// timestamps).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Commission {
        id: &'static str,
        dealt: bool,
    },
    Plate {
        id: String,
    },
    Panel {
        file: String,
    },
    Press,
    /// A graffiti round committed, by its card.
    Card {
        id: &'static str,
    },
    Proof,
    /// The run went on to impression `index`.
    Impression {
        index: u32,
    },
}

/// What may be done to a cast. An action that isn't legal now changes
/// nothing, as Zyme Draw's reducer returns the state unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// A commission chosen by its card id.
    ChooseCommission(String),
    /// "Deal me a commission": the deck decides.
    DealCommission,
    /// The plates on the table: the whole folder, as the table listed it.
    SetPlateOffer(Vec<Plate>),
    /// The run's size, a whole number, 1 or more; fixed when the plate is
    /// taken.
    SetRunSize(i64),
    /// A plate taken from the table, by its id.
    TakePlate(String),
    /// The panel pick's pictures, as the table dealt them.
    SetPanelGrid(Vec<String>),
    /// A picture of the panel grid placed under the window.
    PickPanel(String),
    /// The picture put back, the grid as it was dealt.
    RepickPanel,
    /// "Continue to the type": not a commit, everything stays live.
    EndPanel,
    /// The faces dealt for the type, first and at every N.
    SetTypeFonts(Pair),
    /// The Press: the foundation sealed, once.
    Press,
    /// The next card off the working deck, with nothing in hand.
    Deal,
    /// The round in hand committed: after the third, the Proofs go in.
    Commit,
    /// A cast Proof, with impressions still to make: back to the base,
    /// with a fresh working deck.
    NextImpression,
    /// Everything let go: the commission again.
    Restart,
}

/// One cast's rules: Zyme Draw's `foundryDeck.js`, a pure reducer. Its
/// randomness (the dealt commission) is its own dice, seeded, so a seed
/// replays a cast.
#[derive(Debug, Clone)]
pub struct Cast {
    phase: Phase,
    commission: Option<Commission>,
    /// The plates on the table at the plate deal: the whole folder, face up.
    plate_offer: Vec<Plate>,
    plate: Option<Plate>,
    panel_grid: Vec<String>,
    panel_art: Option<String>,
    type_fonts: Option<Pair>,
    /// The print run: how many impressions the one sealed base gives.
    run: u32,
    /// Which impression is being made (Zyme Draw's `copyIndex`).
    impression: u32,
    /// The working deck as it lies, shuffled at the Press and again for
    /// each impression; the card in hand; the rounds committed.
    deck: Vec<&'static str>,
    current: Option<&'static str>,
    rounds: u32,
    proofs_shuffled: bool,
    history: Vec<Event>,
    dice: fastrand::Rng,
}

impl Cast {
    pub fn new(seed: u64) -> Cast {
        Cast {
            phase: Phase::Commission,
            commission: None,
            plate_offer: Vec::new(),
            plate: None,
            panel_grid: Vec::new(),
            panel_art: None,
            type_fonts: None,
            run: 1,
            impression: 1,
            deck: Vec::new(),
            current: None,
            rounds: 0,
            proofs_shuffled: false,
            history: Vec::new(),
            dice: fastrand::Rng::with_seed(seed),
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The card being cast, once chosen.
    pub fn commission(&self) -> Option<&Commission> {
        self.commission.as_ref()
    }

    pub fn plate_offer(&self) -> &[Plate] {
        &self.plate_offer
    }

    pub fn plate(&self) -> Option<&Plate> {
        self.plate.as_ref()
    }

    pub fn panel_grid(&self) -> &[String] {
        &self.panel_grid
    }

    pub fn panel_art(&self) -> Option<&str> {
        self.panel_art.as_deref()
    }

    /// The faces the type is set in, once dealt.
    pub fn type_fonts(&self) -> Option<&Pair> {
        self.type_fonts.as_ref()
    }

    pub fn run(&self) -> u32 {
        self.run
    }

    pub fn impression(&self) -> u32 {
        self.impression
    }

    pub fn history(&self) -> &[Event] {
        &self.history
    }

    /// The card in hand in a round, or the Proof that ended the cast.
    pub fn current(&self) -> Option<&'static str> {
        self.current
    }

    /// How many cards are left in the working deck, the Proofs among them.
    /// Its order is the deck's own.
    pub fn remaining(&self) -> usize {
        self.deck.len()
    }

    /// The rounds committed this impression.
    pub fn rounds(&self) -> u32 {
        self.rounds
    }

    pub fn proofs_shuffled(&self) -> bool {
        self.proofs_shuffled
    }

    /// Where the rounds stand (`foundryProgressLabel`): "round 2 of 3",
    /// or, once the Proofs are in, that they are. Only while working.
    pub fn progress(&self) -> Option<String> {
        if self.phase != Phase::Working {
            return None;
        }
        Some(if self.proofs_shuffled {
            "late: the Proofs are in the deck".to_owned()
        } else {
            format!("round {} of {WORKING_ROUNDS}", self.rounds + 1)
        })
    }

    /// A fresh working deck, shuffled from the cast's dice.
    fn shuffle_deck(&mut self) {
        self.deck = WORKING_DECK.iter().flat_map(|&(id, copies)| std::iter::repeat_n(id, copies)).collect();
        self.dice.shuffle(&mut self.deck);
        self.current = None;
        self.rounds = 0;
        self.proofs_shuffled = false;
    }

    /// Does `action` if it's legal now. True if it changed the cast.
    pub fn apply(&mut self, action: Action) -> bool {
        match action {
            Action::ChooseCommission(id) if self.phase == Phase::Commission => {
                let Some(commission) = commission::find(&id) else { return false };
                self.commissioned(commission, false);
            }
            Action::DealCommission if self.phase == Phase::Commission => {
                let all = commission::all();
                let commission = all[self.dice.usize(..all.len())];
                self.commissioned(commission, true);
            }
            Action::SetPlateOffer(plates) if self.phase == Phase::PlateDeal => self.plate_offer = plates,
            // Any whole number, 1 or more, while the plates are on the table.
            Action::SetRunSize(size) if self.phase == Phase::PlateDeal => {
                let Some(size) = u32::try_from(size).ok().filter(|&size| size >= 1) else { return false };
                if size == self.run {
                    return false;
                }
                self.run = size;
            }
            Action::TakePlate(id) if self.phase == Phase::PlateDeal => {
                let Some(plate) = self.plate_offer.iter().find(|plate| plate.id == id).cloned() else { return false };
                self.history.push(Event::Plate { id: plate.id.clone() });
                self.plate = Some(plate);
                self.plate_offer.clear();
                self.phase = Phase::PanelPick;
            }
            Action::SetPanelGrid(files) if self.phase == Phase::PanelPick => self.panel_grid = files,
            Action::PickPanel(file) if self.phase == Phase::PanelPick => {
                if !self.panel_grid.contains(&file) {
                    return false;
                }
                self.history.push(Event::Panel { file: file.clone() });
                self.panel_art = Some(file);
            }
            // Before the Press the picture can go back on the table: the
            // grid stays as it was dealt, a change of mind within the deal.
            Action::RepickPanel if self.phase == Phase::PanelPick => {
                if self.panel_art.take().is_none() {
                    return false;
                }
            }
            // Not a commit: the whole foundation stays live until the
            // Press. The table only asks once a picture is placed; the
            // rules stay permissive, as Zyme Draw's do.
            Action::EndPanel if self.phase == Phase::PanelPick => self.phase = Phase::TypeSetting,
            Action::SetTypeFonts(pair) if self.phase == Phase::TypeSetting => self.type_fonts = Some(pair),
            Action::Press if self.phase == Phase::TypeSetting => {
                self.history.push(Event::Press);
                self.shuffle_deck();
                self.phase = Phase::Working;
            }
            Action::Deal if self.phase == Phase::Working && self.current.is_none() => {
                if self.deck.is_empty() {
                    return false;
                }
                let card = self.deck.remove(0);
                self.current = Some(card);
                // Like the Coda: an end at once, with no last round.
                if card == PROOF {
                    self.history.push(Event::Proof);
                    self.phase = Phase::Complete;
                }
            }
            Action::Commit if self.phase == Phase::Working => {
                let Some(card) = self.current.take() else { return false };
                self.rounds += 1;
                self.history.push(Event::Card { id: card });
                // Enough rounds worked, or the deck ran dry: the Proofs join
                // what remains, and from here any deal may end the cast.
                if !self.proofs_shuffled && (self.rounds >= WORKING_ROUNDS || self.deck.is_empty()) {
                    self.deck.extend(std::iter::repeat_n(PROOF, PROOFS));
                    self.dice.shuffle(&mut self.deck);
                    self.proofs_shuffled = true;
                }
            }
            // The run goes on: the same sealed base, a fresh working deck.
            Action::NextImpression if self.phase == Phase::Complete && self.impression < self.run => {
                self.impression += 1;
                self.history.push(Event::Impression { index: self.impression });
                self.shuffle_deck();
                self.phase = Phase::Working;
            }
            Action::Restart => *self = Cast { dice: self.dice.clone(), ..Cast::new(0) },
            _ => return false,
        }
        true
    }

    /// The commission taken, chosen or `dealt`: the run is one again.
    fn commissioned(&mut self, commission: Commission, dealt: bool) {
        self.history.push(Event::Commission { id: commission.id, dealt });
        self.commission = Some(commission);
        self.run = 1;
        self.phase = Phase::PlateDeal;
    }
}

/// What the studio keeps of a cast while Foundry is open: the rules, and
/// what the table found for them (the plates folder and its tiles, the
/// plate taken, the panel's sources and its grid as dealt), with the
/// plate's tint.
pub struct Foundry {
    pub cast: Cast,
    /// The plates folder: the one shipped, or the one chosen.
    pub plates_folder: PathBuf,
    /// The plates in it, or why there are none (Zyme Draw's plate list).
    pub plates: Result<Vec<Plate>, String>,
    /// Each plate's tile once it's read; the version counts the reads.
    pub plate_thumbs: Vec<Option<RgbaImage>>,
    pub plate_version: u64,
    /// The plate taken is being read, and is on the face once it lands.
    pub mounting: bool,
    pub mounted: bool,
    /// The plate's hue (degrees) and saturation (percent), live until the
    /// Press: Zyme Draw's `plateTint`.
    pub tint: (f32, f32),
    /// Where the panel's pictures come from.
    pub sources: Sources,
    /// The panel grid as it was dealt, its tiles kept, so the picture put
    /// back finds the same grid.
    pub dealt: Vec<zyme_io::Drawn>,
    pub dealt_thumbs: Vec<Option<RgbaImage>>,
    /// The size the face is made at: the master's, 2235 × 3120. Tests cast
    /// on a smaller one, in proportion, so a whole cast runs in moments.
    pub master: (u32, u32),
    /// The faces the type may be dealt from (`fetchFontCatalog`).
    pub catalog: Vec<Face>,
    /// The type, once it's set, until the Press seals it.
    pub setting: Option<Setting>,
    /// A slot being dragged.
    pub drag: Option<setting::Drag>,
    /// The slots as last drawn at the master's scale, for the window and
    /// the Press alike, and the type's version they were drawn at.
    pub drawn: Vec<setting::Drawn>,
    pub drawn_version: u64,
    /// Why the type can't be set, when it can't.
    pub type_error: Option<String>,
    /// The sealed base: the master as the Press left it, which every
    /// impression of the run starts from.
    pub base: Option<RgbaImage>,
    /// The cast's thumbnail for the Proof's panel, once a Proof is dealt.
    pub thumb: Option<RgbaImage>,
}

impl Foundry {
    pub fn new(seed: u64, plates_folder: PathBuf) -> Foundry {
        Foundry {
            cast: Cast::new(seed),
            plates: Err(String::new()),
            plates_folder,
            plate_thumbs: Vec::new(),
            plate_version: 0,
            mounting: false,
            mounted: false,
            tint: plates::AS_PRINTED,
            sources: Sources::default(),
            dealt: Vec::new(),
            dealt_thumbs: Vec::new(),
            master: MASTER,
            catalog: Vec::new(),
            setting: None,
            drag: None,
            drawn: Vec::new(),
            drawn_version: 0,
            type_error: None,
            base: None,
            thumb: None,
        }
    }

    /// Master pixels a face pixel: 3 at the master's size.
    pub fn ppf(&self) -> f32 {
        self.master.0 as f32 / FACE.0 as f32
    }

    /// The header's note: "casting Ghost", and the impression of a run.
    pub fn note(&self) -> String {
        let Some(commission) = self.cast.commission() else { return String::new() };
        let mut note = format!("casting {}", commission.name);
        if self.cast.run() > 1 {
            note.push_str(&format!(" · impression {} of {}", self.cast.impression(), self.cast.run()));
        }
        note
    }
}

#[cfg(test)]
mod tests;
