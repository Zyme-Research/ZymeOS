//! Deck: card-deck collage, Zyme Draw rebuilt in Rust as a derivation of
//! `zyme-canvas` (`apps/deck.md`). A session deals cards; each card is the
//! one tool for its round; committing it flattens the piece and deals the
//! next, until a Coda ends it.
//!
//! This library is Deck with no window, so the window (`main.rs`) drives it
//! rather than holds it:
//!
//! - [`cards`]: every card design, its name and words, and the house deck.
//! - [`deck`]: a session's rules, as Zyme Draw's `deck.js` has them ([321]).
//! - [`text`]: a whole session dealt in a terminal (`zyme-deck --deal`).
//! - [`card`]: what a card is to the window, a trait object ([322]), and
//!   the behaviours built so far.
//! - [`registry`]: each card's id to its behaviour, and the deck dealt.
//! - [`studio`]: a session at the table: the rules, the canvas, the card
//!   in hand, the grids and the folders, with no window.
//! - [`faces`]: Zyme Draw's card faces, built in, and a set's in their place.
//! - [`opening`]: the opening page ([356]), Zyme Draw's Setup: the folders,
//!   the card faces and the way into a session.
//! - [`editor`]: the deck editor ([357]), Zyme Draw's: the next session's
//!   deck built under the cap, and the decks saved on this machine.

pub mod card;
pub mod cards;
pub mod deck;
pub mod editor;
pub mod faces;
pub mod opening;
pub mod registry;
pub mod studio;
pub mod text;
