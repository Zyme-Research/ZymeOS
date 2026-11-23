//! The deck editor ([357]): a room off the opening page where the next
//! session's deck is built under the cap, with no window (`main.rs` and
//! `ui/app.slint` draw it). It is Zyme Draw's `DeckEditor.jsx`, its rules
//! and its words (`uiText.json`'s `deckEditor`).
//!
//! **What a deck may hold lives here, not in `deck`**, as Zyme Draw keeps
//! it out of `deck.js`: the rules run on any list they're handed, and the
//! cap and the floor only gate what this room will hand them. Its whole
//! output is a [`Chosen`] deck: a name and a spec, or the house deck.
//!
//! Saved decks are kept in Deck's settings file (`deck.json`, its `decks`
//! key), the whole list written at each save or delete, as Zyme Draw's
//! `POST /api/decks` replaces it. The deck chosen is held for this run of
//! Deck only, as Zyme Draw's `App.jsx` holds it: Deck opens on the house
//! deck.
//!
//! **The pool is every card a deck can be built from** (`cards::DESIGNS`),
//! in Zyme Draw's order; a card Deck hasn't built yet is shown as Zyme Draw
//! shows a card its machine can't run (`cardAvailability.js`): dimmed and
//! tagged, never added.

use std::io;
use std::path::Path;

use zyme_io::settings::{self, Value};

use crate::cards::{self, Family};
use crate::deck::Line;
use crate::registry;

/// The most cards a deck may hold: set-knowledge is free only while the
/// set fits in your head (Zyme Draw's `DECK_CAP`).
pub const DECK_CAP: u32 = 20;
/// The fewest: the two acts take six cards before the Codas, so twelve
/// leaves a real late game (`DECK_FLOOR`).
pub const DECK_FLOOR: u32 = 12;
/// The most copies of one design (`MAX_COPIES`).
pub const MAX_COPIES: u32 = 3;

/// The key in Deck's settings file that holds the saved decks.
const DECKS: &str = "decks";
/// What a stored list keeps, as Zyme Draw's server cleans it: so many decks,
/// a name so long, so many copies of a line.
const MOST_DECKS: usize = 50;
const LONGEST_NAME: usize = 60;
const MOST_STORED_COPIES: u32 = 9;
/// What a save says when the list already holds the most decks.
const FULL: &str = "The list is full: 50 decks are saved. Delete one, then save this deck.";

/// The house deck's name, Zyme Draw's.
pub const HOUSE_DECK: &str = "House deck";
/// A deck used without a name.
pub const CUSTOM_DECK: &str = "Custom deck";

/// The deck the next session shuffles: the house deck (no spec), or one
/// built here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    pub name: String,
    pub spec: Option<Vec<Line>>,
}

impl Default for Chosen {
    fn default() -> Chosen {
        Chosen { name: HOUSE_DECK.to_owned(), spec: None }
    }
}

impl Chosen {
    /// The spec a session is dealt from: its own, or the house deck's.
    pub fn lines(&self) -> Vec<Line> {
        self.spec.clone().unwrap_or_else(registry::deck)
    }

    /// How many cards it holds.
    pub fn count(&self) -> u32 {
        self.lines().iter().map(|line| line.copies).sum()
    }

    /// The opening page's deck line: its name and count.
    pub fn line(&self) -> String {
        format!("{} · {} cards", self.name, self.count())
    }

    /// The cards it would deal that Deck hasn't built: a session holding
    /// one is turned back to the editor, as Zyme Draw's is for a card its
    /// machine can't run.
    pub fn unbuilt(&self) -> Vec<&'static str> {
        self.lines()
            .iter()
            .filter(|line| line.copies > 0)
            .filter_map(|line| cards::design(&line.id))
            .map(|design| design.id)
            .filter(|id| !available(id))
            .collect()
    }
}

/// A deck kept on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub name: String,
    pub cards: Vec<Line>,
}

impl Saved {
    /// Its name and how many cards, as the saved list shows it.
    pub fn label(&self) -> String {
        format!("{} ({})", self.name, self.cards.iter().map(|line| line.copies).sum::<u32>())
    }
}

/// Whether Deck can deal this card: it's built (`registry::BUILT`).
pub fn available(id: &str) -> bool {
    registry::BUILT.contains(&id)
}

/// One card in the pool, as the window draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub copies: u32,
    /// Searcher, Skim and Delay carry the "deck card" tag.
    pub deck_card: bool,
    /// Not built yet: tagged, dimmed, its + disabled.
    pub unavailable: bool,
    pub can_add: bool,
    pub can_remove: bool,
}

/// The room's state.
#[derive(Debug, Clone)]
pub struct Editor {
    /// Copies of each design, in the pool's order (`cards::DESIGNS`).
    counts: Vec<u32>,
    /// The name typed, to save the deck under.
    pub name: String,
    /// What went wrong with the last save or delete.
    pub save_error: Option<String>,
    /// The decks saved on this machine.
    pub decks: Vec<Saved>,
    /// The cards a turned-away session arrived with.
    blocked: Vec<&'static str>,
}

impl Editor {
    /// The room opened on the deck chosen now (the house deck's counts when
    /// it's the house deck), the saved decks listed, and the cards that
    /// turned a session away, if one was.
    pub fn new(chosen: &Chosen, decks: Vec<Saved>, blocked: Vec<&'static str>) -> Editor {
        Editor {
            counts: counts_of(&chosen.lines()),
            // A name only for a deck built here: the house deck's isn't one
            // to save under.
            name: if chosen.spec.is_some() { chosen.name.clone() } else { String::new() },
            save_error: None,
            decks,
            blocked,
        }
    }

    /// The cards in the deck as it stands.
    pub fn total(&self) -> u32 {
        self.counts.iter().sum()
    }

    /// Between the floor and the cap: it can be saved and used.
    pub fn legal(&self) -> bool {
        (DECK_FLOOR..=DECK_CAP).contains(&self.total())
    }

    /// The running count.
    pub fn count_line(&self) -> String {
        format!("{} of {DECK_CAP} cards · minimum {DECK_FLOOR}", self.total())
    }

    /// What the count says when the deck can't be used.
    pub fn count_note(&self) -> &'static str {
        match self.total() {
            total if total < DECK_FLOOR => "Too few. Add cards to reach the minimum.",
            total if total > DECK_CAP => "Over the cap. Remove cards.",
            _ => "",
        }
    }

    /// Why a session was turned back, while the card is still in the deck.
    pub fn notice(&self) -> String {
        let names: Vec<&str> = self.blocked.iter().filter(|id| self.copies(id) > 0).map(|id| cards::name(id)).collect();
        if names.is_empty() {
            return String::new();
        }
        format!("This deck holds {}, which this machine can't run. Take it out, then use the deck.", names.join(", "))
    }

    fn copies(&self, id: &str) -> u32 {
        cards::DESIGNS.iter().position(|design| design.id == id).map_or(0, |at| self.counts[at])
    }

    /// The pool, every design in order.
    pub fn rows(&self) -> Vec<Row> {
        cards::DESIGNS
            .iter()
            .zip(&self.counts)
            .map(|(design, &copies)| {
                let unavailable = !available(design.id);
                Row {
                    id: design.id,
                    name: design.name,
                    description: design.description,
                    copies,
                    deck_card: design.family == Family::Deck,
                    unavailable,
                    can_add: copies < MAX_COPIES && !unavailable,
                    can_remove: copies > 0,
                }
            })
            .collect()
    }

    /// A design's − or + pressed: one copy fewer or more, between none and
    /// the most. A card Deck can't deal is never added.
    pub fn step(&mut self, row: usize, more: bool) {
        let Some((design, copies)) = cards::DESIGNS.get(row).zip(self.counts.get_mut(row)) else { return };
        if more && available(design.id) {
            *copies = (*copies + 1).min(MAX_COPIES);
        } else if !more {
            *copies = copies.saturating_sub(1);
        }
    }

    /// The House deck starting point: its counts, the name kept.
    pub fn house(&mut self) {
        self.counts = counts_of(&registry::deck());
    }

    /// A saved deck loaded: its counts and its name.
    pub fn load(&mut self, index: usize) {
        let Some(deck) = self.decks.get(index) else { return };
        self.counts = counts_of(&deck.cards);
        self.name = deck.name.clone();
    }

    /// A saved deck taken off the list, the list written again.
    pub fn delete(&mut self, index: usize, settings: Option<&Path>) {
        if index >= self.decks.len() {
            return;
        }
        let mut rest = self.decks.clone();
        rest.remove(index);
        self.persist(rest, settings);
    }

    /// Save deck can be pressed: a name, and a legal deck.
    pub fn can_save(&self) -> bool {
        !self.name.trim().is_empty() && self.legal()
    }

    /// Save deck: kept under its name, replacing a deck saved under it
    /// before, at the end of the list. A new name with the list full is
    /// refused and said so, the deck left in the room: Zyme Draw's server
    /// cuts the list to its first 50, which drops the deck just saved with
    /// nothing said, and no saved deck is dropped to make room either.
    pub fn save(&mut self, settings: Option<&Path>) {
        if !self.can_save() {
            return;
        }
        let name = self.name.trim().to_owned();
        if self.decks.len() >= MOST_DECKS && !self.decks.iter().any(|deck| deck.name == name) {
            self.save_error = Some(FULL.to_owned());
            return;
        }
        let mut decks: Vec<Saved> = self.decks.iter().filter(|deck| deck.name != name).cloned().collect();
        decks.push(Saved { name, cards: self.spec() });
        self.persist(decks, settings);
    }

    fn persist(&mut self, decks: Vec<Saved>, settings: Option<&Path>) {
        self.save_error = None;
        match store(settings, decks) {
            Ok(decks) => self.decks = decks,
            Err(e) => self.save_error = Some(format!("Could not save: {e}")),
        }
    }

    /// The deck as a spec: the designs with copies, in the pool's order.
    fn spec(&self) -> Vec<Line> {
        cards::DESIGNS
            .iter()
            .zip(&self.counts)
            .filter(|&(_, &copies)| copies > 0)
            .map(|(design, &copies)| Line { id: design.id.to_owned(), copies })
            .collect()
    }

    /// Use this deck: the house deck if it's the house deck's counts, else
    /// this one, under the name typed or "Custom deck". None while it isn't
    /// legal.
    pub fn chosen(&self) -> Option<Chosen> {
        if !self.legal() {
            return None;
        }
        if self.counts == counts_of(&registry::deck()) {
            return Some(Chosen::default());
        }
        let name = match self.name.trim() {
            "" => CUSTOM_DECK.to_owned(),
            name => name.to_owned(),
        };
        Some(Chosen { name, spec: Some(self.spec()) })
    }
}

/// Copies of each design in the pool's order, from a spec: a line naming
/// no design drops, and none holds more than the most.
fn counts_of(spec: &[Line]) -> Vec<u32> {
    let mut counts = vec![0; cards::DESIGNS.len()];
    for line in spec {
        if let Some(at) = cards::DESIGNS.iter().position(|design| design.id == line.id) {
            counts[at] = line.copies.min(MAX_COPIES);
        }
    }
    counts
}

/// The decks saved in Deck's settings file; none if it can't be read.
pub fn saved(settings: Option<&Path>) -> Vec<Saved> {
    let stored = settings.and_then(settings::read);
    let decks = stored.as_ref().and_then(|s| s.get(DECKS)).and_then(Value::as_array);
    clean(decks.into_iter().flatten().filter_map(read_deck).collect())
}

fn read_deck(value: &Value) -> Option<Saved> {
    let name = value.get("name")?.as_str()?.to_owned();
    let cards = value
        .get("cards")?
        .as_array()?
        .iter()
        .filter_map(|line| {
            let id = line.get("id")?.as_str()?.to_owned();
            let copies = u32::try_from(line.get("copies")?.as_u64()?).ok()?;
            Some(Line { id, copies })
        })
        .collect();
    Some(Saved { name, cards })
}

/// The list as Zyme Draw's server keeps it: so many decks, each name
/// trimmed and cut short, lines with copies only, so many at most, and a
/// deck with no name or no cards dropped. Ids aren't checked against the
/// pool: the rules drop one they don't know.
fn clean(decks: Vec<Saved>) -> Vec<Saved> {
    decks
        .into_iter()
        .take(MOST_DECKS)
        .map(|deck| Saved {
            name: deck.name.trim().chars().take(LONGEST_NAME).collect(),
            cards: deck
                .cards
                .into_iter()
                .filter(|line| line.copies > 0)
                .map(|line| Line { copies: line.copies.min(MOST_STORED_COPIES), ..line })
                .collect(),
        })
        .filter(|deck| !deck.name.is_empty() && !deck.cards.is_empty())
        .collect()
}

/// The whole list written to Deck's settings file, cleaned; what was kept.
fn store(settings: Option<&Path>, decks: Vec<Saved>) -> io::Result<Vec<Saved>> {
    let file = settings.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "there is no settings file"))?;
    let decks = clean(decks);
    let list: Vec<Value> = decks
        .iter()
        .map(|deck| {
            let cards: Vec<Value> = deck
                .cards
                .iter()
                .map(|line| {
                    [("id", Value::from(line.id.as_str())), ("copies", Value::from(line.copies))].into_iter().collect()
                })
                .collect();
            [("name", Value::from(deck.name.as_str())), ("cards", Value::from(cards))].into_iter().collect()
        })
        .collect();
    settings::store(file, DECKS, Some(Value::from(list)))?;
    Ok(decks)
}

#[cfg(test)]
mod tests;
