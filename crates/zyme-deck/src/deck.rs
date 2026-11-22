//! The deck: a session's rules with no window, no canvas and no pixels
//! ([321]). Ported from Zyme Draw's `deck.js`, its pure reducer, so a whole
//! session can be played and tested before Deck has a window ([322]).
//!
//! A [`Session`] holds card ids and picture names only. The window sends it
//! an [`Action`] for each thing the user does; [`Session::apply`] answers
//! whether it was allowed. An action out of turn (dealing mid-card, picking
//! three pictures) changes nothing, as Zyme Draw's reducer returns the state
//! unchanged.
//!
//! The arc: the opening pick (take two of [`OPENING_GRID`] pictures, one
//! placed and one stashed), placement, then rounds. After
//! [`ACT_ONE_ROUNDS`] + [`ACT_TWO_ROUNDS`] rounds, [`CODAS`] Codas are
//! shuffled into whatever remains, and the first one dealt ends the piece.
//!
//! **Legibility is enforced by privacy.** Which cards remain is free to know
//! ([`Session::remaining`]); their order never is, and a Coda never shows
//! among them. The deck itself has no public accessor, so a window can't
//! leak what it can't read. Skim is the one, paid, exception: it turns the
//! top card over for one round.

use crate::cards::{self, CODA, STASH_RETURN};

/// Pictures dealt into the opening pick (6 × 4).
pub const OPENING_GRID: usize = 24;
/// Rounds in Act I.
pub const ACT_ONE_ROUNDS: u32 = 4;
/// Rounds in Act II, after which the Codas join the deck.
pub const ACT_TWO_ROUNDS: u32 = 2;
/// Codas shuffled into the deck at the end of Act II.
pub const CODAS: usize = 3;

/// What kind of card this copy is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A card that takes a round: an image card or a deck card.
    Mod,
    /// Stash Return: the stashed picture comes home. Costs no round.
    Stash,
    /// The Coda: the session ends.
    Coda,
}

/// One card in the deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    pub id: &'static str,
    pub kind: Kind,
    /// Which of a design's copies this is, from 1: a card in two copies may
    /// carry two different faces.
    pub variant: u32,
}

impl Card {
    /// The card's name on screen.
    pub fn name(&self) -> &'static str {
        cards::name(self.id)
    }
}

/// Where the session stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The grid is up: take two.
    OpeningPick,
    /// The picked picture is being arranged.
    Placement,
    /// Stash Return was dealt: the notice is up, waiting to be acknowledged.
    StashReturnNotice,
    /// The stashed picture is being arranged.
    StashReturn,
    /// Rounds: deal, work the card, commit.
    Working,
    /// A Coda was dealt while Delay is held: accept it, or set it aside once.
    CodaChoice,
    /// The piece is finished.
    Complete,
}

/// Skim's turned-up card, for the round Skim is in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Skim {
    /// The top card, or none when the deck is empty.
    pub card: Option<Card>,
    pub choice: Option<SkimChoice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkimChoice {
    /// It stays on top: the next deal.
    Kept,
    /// It went back in anywhere at random, not to the bottom by rule.
    Buried,
}

/// One line of the session's record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The opening pick.
    Pick { placed: Vec<String>, stashed: Vec<String> },
    /// The placement ended.
    Placement,
    /// The stash was placed.
    StashReturned,
    /// A card was spent (committed, or Stash Return drawn).
    Card(&'static str),
    /// Searcher took this card from the deck.
    Searched(&'static str),
    /// A Coda was set aside with Delay.
    Delayed,
    /// A Coda ended the session.
    Coda,
}

/// One line of a deck spec: a design and how many copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub id: String,
    pub copies: u32,
}

/// Something the user does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// The window drew the opening grid's pictures (drawing them is the
    /// window's job, not the rules').
    SetGrid(Vec<String>),
    /// Take two: one placed and one stashed, or both placed.
    ConfirmPick { placed: Vec<String>, stashed: Vec<String> },
    /// The stash's notice is acknowledged: its placement goes live.
    AckStashReturn,
    /// A placement is done.
    EndPlacement,
    /// Draw the next card.
    Deal,
    /// Accept the Coda while Delay is held.
    AcceptCoda,
    /// Set the Coda aside with Delay: it shuffles back in.
    DelayCoda,
    /// Searcher takes this card from what remains.
    PickFromDeck(String),
    /// Skim turns the top card over.
    Skim,
    /// Skim keeps it on top.
    SkimKeep,
    /// Skim buries it.
    SkimBury,
    /// The card in hand is done: it's spent, and the round counts.
    Commit,
    /// Start again from the same deck spec.
    Restart,
}

/// A card design and how many copies of it, in what remains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Count {
    pub id: &'static str,
    pub name: &'static str,
    pub count: usize,
}

/// One spent card, in the order spent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spent {
    pub id: &'static str,
    pub kind: Kind,
    /// "searched" for a Searcher round, "set aside" for a delayed Coda.
    pub tag: Option<&'static str>,
}

/// A session: everything the rules know.
pub struct Session {
    spec: Vec<Line>,
    rng: fastrand::Rng,
    phase: Phase,
    grid: Vec<String>,
    to_place: Vec<String>,
    stash: Vec<String>,
    /// The shuffled deck, dealt from the front. Private: see the module's
    /// note on legibility.
    deck: Vec<Card>,
    rounds_dealt: u32,
    stash_returned: bool,
    codas_shuffled: bool,
    current: Option<Card>,
    skim: Option<Skim>,
    delay_held: bool,
    history: Vec<Event>,
}

impl Session {
    /// A session dealt from `spec` (an empty or wholly unknown spec is the
    /// house deck), shuffled from `seed`, so a seed replays a session.
    pub fn new(spec: &[Line], seed: u64) -> Self {
        let mut rng = fastrand::Rng::with_seed(seed);
        let deck = build(&resolve(spec), &mut rng);
        Session {
            spec: spec.to_vec(),
            rng,
            phase: Phase::OpeningPick,
            grid: Vec::new(),
            to_place: Vec::new(),
            stash: Vec::new(),
            deck,
            rounds_dealt: 0,
            stash_returned: false,
            codas_shuffled: false,
            current: None,
            skim: None,
            delay_held: false,
            history: Vec::new(),
        }
    }

    /// The house deck.
    pub fn house(seed: u64) -> Self {
        Session::new(&[], seed)
    }

    /// The spec the session was dealt from, as it was handed in: which
    /// designs and how many, never their order.
    pub fn spec(&self) -> &[Line] {
        &self.spec
    }

    /// A new session dealt from another spec (the deck editor's, [357]),
    /// shuffled from this one's next seed, as `Restart` is: so a session
    /// started from a seed replays with a custom deck too.
    pub fn redeal(&mut self, spec: &[Line]) {
        let seed = self.rng.u64(..);
        *self = Session::new(spec, seed);
    }

    /// Does what the user did, if the rules allow it now; false (and nothing
    /// changed) if they don't.
    pub fn apply(&mut self, action: Action) -> bool {
        match action {
            Action::SetGrid(pictures) => self.set_grid(pictures),
            Action::ConfirmPick { placed, stashed } => self.confirm_pick(placed, stashed),
            Action::AckStashReturn => self.ack_stash_return(),
            Action::EndPlacement => self.end_placement(),
            Action::Deal => self.deal(),
            Action::AcceptCoda => self.accept_coda(),
            Action::DelayCoda => self.delay_coda(),
            Action::PickFromDeck(id) => self.pick_from_deck(&id),
            Action::Skim => self.skim_top(),
            Action::SkimKeep => self.skim_choose(SkimChoice::Kept),
            Action::SkimBury => self.skim_choose(SkimChoice::Buried),
            Action::Commit => self.commit(),
            Action::Restart => {
                let seed = self.rng.u64(..);
                *self = Session::new(&self.spec, seed);
                true
            }
        }
    }

    fn set_grid(&mut self, pictures: Vec<String>) -> bool {
        if self.phase != Phase::OpeningPick {
            return false;
        }
        self.grid = pictures;
        true
    }

    fn confirm_pick(&mut self, placed: Vec<String>, stashed: Vec<String>) -> bool {
        // Take two: one placed and one stashed, or both placed, in which case
        // the session has no stash and no Stash Return card.
        let shape = matches!((placed.len(), stashed.len()), (1, 1) | (2, 0));
        let offered = placed.iter().chain(&stashed).all(|picture| self.grid.contains(picture));
        if self.phase != Phase::OpeningPick || !shape || !offered {
            return false;
        }
        // The stash's return joins the whole deck now, at random: it may
        // come home on the first deal, much later, or never, if a Coda comes
        // first (Zyme Draw #113).
        if !stashed.is_empty() {
            let at = self.rng.usize(..=self.deck.len());
            self.deck.insert(at, Card { id: STASH_RETURN, kind: Kind::Stash, variant: 1 });
        }
        self.phase = Phase::Placement;
        self.to_place = placed.clone();
        self.stash = stashed.clone();
        self.history.push(Event::Pick { placed, stashed });
        true
    }

    fn ack_stash_return(&mut self) -> bool {
        if self.phase != Phase::StashReturnNotice {
            return false;
        }
        // The card was written into the record when it was drawn.
        self.phase = Phase::StashReturn;
        self.current = None;
        true
    }

    fn end_placement(&mut self) -> bool {
        match self.phase {
            Phase::Placement => self.history.push(Event::Placement),
            Phase::StashReturn => {
                self.stash.clear();
                self.stash_returned = true;
                self.history.push(Event::StashReturned);
            }
            _ => return false,
        }
        self.phase = Phase::Working;
        self.to_place.clear();
        true
    }

    fn deal(&mut self) -> bool {
        if self.phase != Phase::Working || self.current.is_some() || self.deck.is_empty() {
            return false;
        }
        let card = self.deck.remove(0);
        match card.kind {
            // Nothing stashed (it can't happen through the pick, but a deck
            // shouldn't jam on it): the card is simply gone.
            Kind::Stash if self.stash.is_empty() => {}
            Kind::Stash => {
                // Its own beat: the notice, then the stash's placement. It
                // takes no round.
                self.phase = Phase::StashReturnNotice;
                self.current = Some(card);
                self.to_place = self.stash.clone();
                self.history.push(Event::Card(card.id));
            }
            // Delay held: the ending becomes a choice, once. The record is
            // written by whichever answer follows.
            Kind::Coda if self.delay_held => {
                self.phase = Phase::CodaChoice;
                self.current = Some(card);
            }
            // The end, at once: no last press, no last change.
            Kind::Coda => {
                self.phase = Phase::Complete;
                self.current = Some(card);
                self.history.push(Event::Coda);
            }
            Kind::Mod => self.current = Some(card),
        }
        true
    }

    fn accept_coda(&mut self) -> bool {
        if self.phase != Phase::CodaChoice {
            return false;
        }
        self.phase = Phase::Complete;
        self.history.push(Event::Coda);
        true
    }

    fn delay_coda(&mut self) -> bool {
        let (Phase::CodaChoice, Some(coda)) = (self.phase, self.current) else {
            return false;
        };
        // Not yet: it slips back in anywhere at random and the next deal is
        // blind; it can come straight back. The right is spent.
        let at = self.rng.usize(..=self.deck.len());
        self.deck.insert(at, coda);
        self.phase = Phase::Working;
        self.current = None;
        self.delay_held = false;
        self.history.push(Event::Delayed);
        true
    }

    fn pick_from_deck(&mut self, id: &str) -> bool {
        // Only a card that takes a round can be taken: never the Coda, and
        // never Stash Return, whose timing is meant to be chance.
        let searching = self.phase == Phase::Working && self.current.is_some_and(|card| card.id == "searcher");
        let Some(at) = self.deck.iter().position(|card| card.kind == Kind::Mod && card.id == id) else {
            return false;
        };
        if !searching {
            return false;
        }
        let card = self.deck.remove(at);
        self.current = Some(card);
        self.history.push(Event::Searched(card.id));
        true
    }

    fn skim_top(&mut self) -> bool {
        let skimming = self.phase == Phase::Working && self.current.is_some_and(|card| card.id == "skim");
        if !skimming || self.skim.is_some() {
            return false;
        }
        // It sees whatever is on top, a Coda included: the one paid
        // exception to the Coda's timing staying secret.
        self.skim = Some(Skim { card: self.deck.first().copied(), choice: None });
        true
    }

    fn skim_choose(&mut self, choice: SkimChoice) -> bool {
        let Some(skim @ Skim { card: Some(_), choice: None }) = self.skim else {
            return false;
        };
        if choice == SkimChoice::Buried {
            // Back in anywhere at random among the rest, not sent to the
            // bottom: knowing "it comes last" would be lasting order-knowledge.
            let top = self.deck.remove(0);
            let at = self.rng.usize(..=self.deck.len());
            self.deck.insert(at, top);
        }
        self.skim = Some(Skim { choice: Some(choice), ..skim });
        true
    }

    fn commit(&mut self) -> bool {
        let (Phase::Working, Some(card)) = (self.phase, self.current) else {
            return false;
        };
        let kept_top = self.skim.is_some_and(|skim| skim.choice == Some(SkimChoice::Kept));
        self.rounds_dealt += 1;
        self.current = None;
        self.skim = None;
        // Ending Delay's round grants the right, however it got here: dealt,
        // searched or kept by Skim.
        self.delay_held |= card.id == "delay";
        self.history.push(Event::Card(card.id));

        // The end of Act II, or a deck with no round left in it (a lone
        // Stash Return costs none): the Codas go in with whatever remains.
        let acts_done = self.rounds_dealt >= ACT_ONE_ROUNDS + ACT_TWO_ROUNDS;
        let out_of_cards = !self.deck.iter().any(|card| card.kind == Kind::Mod);
        if !self.codas_shuffled && (acts_done || out_of_cards) {
            let codas = (0..CODAS).map(|n| Card { id: CODA, kind: Kind::Coda, variant: n as u32 + 1 });
            // Skim's promise: a card just kept on top stays on top, so the
            // Codas go in behind it.
            let keep = usize::from(kept_top && !self.deck.is_empty());
            let mut rest = self.deck.split_off(keep);
            rest.extend(codas);
            self.rng.shuffle(&mut rest);
            self.deck.append(&mut rest);
            self.codas_shuffled = true;
        }
        true
    }

    // What a window may know.

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The opening grid's pictures.
    pub fn grid(&self) -> &[String] {
        &self.grid
    }

    /// The pictures in the current placement.
    pub fn to_place(&self) -> &[String] {
        &self.to_place
    }

    /// The stashed picture, until it's placed.
    pub fn stash(&self) -> &[String] {
        &self.stash
    }

    /// The card in hand (the Coda, once it has ended the session).
    pub fn current(&self) -> Option<Card> {
        self.current
    }

    /// Skim's turned-up card, while Skim is in hand.
    pub fn skim(&self) -> Option<Skim> {
        self.skim
    }

    /// Rounds committed so far.
    pub fn rounds_dealt(&self) -> u32 {
        self.rounds_dealt
    }

    /// Whether the Codas are in the deck yet. Public: that they're armed is
    /// known, only where they are isn't.
    pub fn codas_shuffled(&self) -> bool {
        self.codas_shuffled
    }

    /// Whether the stashed picture came home.
    pub fn stash_returned(&self) -> bool {
        self.stash_returned
    }

    /// Whether Delay's right is held: the next Coda will be a choice.
    pub fn delay_held(&self) -> bool {
        self.delay_held
    }

    pub fn history(&self) -> &[Event] {
        &self.history
    }

    /// The cards spent so far, in order: the Coda once it has ended the
    /// piece, never the card still in hand. A Searcher round reads as two
    /// entries, Searcher ("searched") and then the card it took.
    pub fn spent(&self) -> Vec<Spent> {
        self.history
            .iter()
            .filter_map(|event| match *event {
                Event::Searched(_) => Some(Spent { id: "searcher", kind: Kind::Mod, tag: Some("searched") }),
                Event::Delayed => Some(Spent { id: CODA, kind: Kind::Coda, tag: Some("set aside") }),
                Event::Card(id) if id == STASH_RETURN => Some(Spent { id, kind: Kind::Stash, tag: None }),
                Event::Card(id) => Some(Spent { id, kind: Kind::Mod, tag: None }),
                Event::Coda => Some(Spent { id: CODA, kind: Kind::Coda, tag: None }),
                _ => None,
            })
            .collect()
    }

    /// What remains, without its order and without the Codas, by name.
    pub fn remaining(&self) -> Vec<Count> {
        counts(&self.deck, |card| card.kind != Kind::Coda)
    }

    /// What Searcher may take: cards that take a round, nothing else.
    pub fn findable(&self) -> Vec<Count> {
        counts(&self.deck, |card| card.kind == Kind::Mod)
    }

    /// Where the session stands, in words, while rounds are being dealt.
    pub fn progress(&self) -> Option<String> {
        if self.phase != Phase::Working {
            return None;
        }
        if self.codas_shuffled {
            return Some("late: the Coda is in the deck".into());
        }
        Some(if self.rounds_dealt < ACT_ONE_ROUNDS {
            format!("Act I · round {} of {ACT_ONE_ROUNDS}", self.rounds_dealt + 1)
        } else {
            format!("Act II · round {} of {ACT_TWO_ROUNDS}", self.rounds_dealt - ACT_ONE_ROUNDS + 1)
        })
    }
}

/// The spec's lines that name a known design with copies, or the house deck
/// if none do. The designs come from the table, so a spec can't spoof a
/// card, and a retired id drops out rather than failing.
fn resolve(spec: &[Line]) -> Vec<(&'static str, u32)> {
    let lines: Vec<_> = spec
        .iter()
        .filter(|line| line.copies > 0)
        .filter_map(|line| cards::design(&line.id).map(|design| (design.id, line.copies)))
        .collect();
    if lines.is_empty() {
        cards::DESIGNS.iter().filter(|design| design.copies > 0).map(|design| (design.id, design.copies)).collect()
    } else {
        lines
    }
}

fn build(lines: &[(&'static str, u32)], rng: &mut fastrand::Rng) -> Vec<Card> {
    let mut deck: Vec<Card> = lines
        .iter()
        .flat_map(|&(id, copies)| (1..=copies).map(move |variant| Card { id, kind: Kind::Mod, variant }))
        .collect();
    rng.shuffle(&mut deck);
    deck
}

fn counts(deck: &[Card], include: impl Fn(&Card) -> bool) -> Vec<Count> {
    let mut out: Vec<Count> = Vec::new();
    for card in deck.iter().filter(|card| include(card)) {
        match out.iter_mut().find(|count| count.id == card.id) {
            Some(count) => count.count += 1,
            None => out.push(Count { id: card.id, name: card.name(), count: 1 }),
        }
    }
    out.sort_by(|a, b| a.name.cmp(b.name));
    out
}

#[cfg(test)]
mod tests;
