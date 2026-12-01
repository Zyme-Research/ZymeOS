//! The card registry (Zyme Draw's `cards/registry.jsx`): each card's id to
//! its behaviour, a `card::Card` trait object. Adding a card is an entry
//! here and a behaviour in `card/`, built on the shared chassis (graft,
//! reveal); never a branch in the window or the studio. Every card the
//! deck can deal resolves: one with no entry yet is a placeholder round.

use image::{GrayImage, RgbaImage};
use zyme_format::Blend;

use crate::card::bruise::Bruise;
use crate::card::closer::Closer;
use crate::card::cure::Cure;
use crate::card::deckwise::{Delay, Placeholder, Searcher, Skim};
use crate::card::deeper::{Deeper, Opener};
use crate::card::etch::Etch;
use crate::card::fracture::Fracture;
use crate::card::graft::{Config, Graft, Sliders};
use crate::card::gwarp::Gwarp;
use crate::card::hue::Hue;
use crate::card::reveal::Reveal;
use crate::card::reverberate::Reverberate;
use crate::card::smieer::Smieer;
use crate::card::steep::Steep;
use crate::card::stencil::Stencil;
use crate::card::{Card, Cutter, Pick};
use crate::cards;
use crate::deck::Line;

/// The cards built so far ([322]): the thirteen image cards (Bruise since
/// [328], Steep and Cure since [329], Rails and Char since [330], Closer
/// and Reverberate since [331]), the light pool's (Smieer, Fracture and
/// Subliminal Etch since [332], Gwarp since [441], Deeper since [333]),
/// and the deck cards, in Zyme Draw's order. Deck deals these, each at its
/// house deck copies: the whole house deck since [331], and the pool's at
/// none, dealt only from a deck the editor builds. Lift, built in [332],
/// is parked since [453] (`cards::PARKED`): `card::lift` stays in the
/// crate, and no id here makes one.
pub const BUILT: [&str; 21] = [
    "ghost",
    "stain",
    "stamp",
    "reverberate",
    "rails",
    "char",
    "deeper",
    "closer",
    "fracture",
    "gwarp",
    "blur",
    "dust",
    "bruise",
    "smieer",
    "steep",
    "hue",
    "cure",
    "etch",
    "searcher",
    "skim",
    "delay",
];

/// What the cards are made with that the program and its tests supply
/// differently: Stamp's cutter, what opens Deeper's Upscaler (so no test
/// loads its model), and the registry itself (`card`), which a
/// test replaces to deal a card of its own in a built card's place ([438]:
/// the trait's pieces each proved by a test card, no card built for them).
#[derive(Debug, Clone, Copy)]
pub struct Kit {
    pub cutter: Cutter,
    pub upscaler: Opener,
    pub cards: fn(&str, Kit) -> Box<dyn Card>,
}

impl Default for Kit {
    fn default() -> Kit {
        Kit { cutter: cut_subject, upscaler: zyme_upscaler::Upscaler::open, cards: card }
    }
}

/// The deck this window deals: the built cards at their house copies.
pub fn deck() -> Vec<Line> {
    BUILT
        .iter()
        .filter_map(|id| cards::design(id))
        .map(|design| Line { id: design.id.to_owned(), copies: design.copies })
        .collect()
}

/// The words the card's own description gives, Zyme Draw's.
fn described(id: &str) -> &'static str {
    cards::design(id).map_or("", |design| design.description)
}

/// The card `id`'s behaviour, new for a round.
pub fn card(id: &str, kit: Kit) -> Box<dyn Card> {
    match id {
        "ghost" => Box::new(Graft::new(Config {
            pick: Some(Pick {
                count: 8,
                title: "GHOST",
                hint: "Eight images. Take one, and it joins the piece as a second exposure: only its light survives.",
                confirm: "Continue",
            }),
            blend: Blend::Screen,
            scale: 1.0,
            subject: "the ghost",
            intro: "",
            arrange: described(id),
            sliders: Sliders::All,
            cutter: None,
            waiting: "Preparing…",
        })),
        "stain" => Box::new(Graft::new(Config {
            pick: Some(Pick {
                count: 8,
                title: "STAIN",
                hint: "Eight images. Take one, and it soaks into the piece: only its dark survives.",
                confirm: "Continue",
            }),
            blend: Blend::Multiply,
            scale: 1.0,
            subject: "the stain",
            intro: "",
            arrange: described(id),
            sliders: Sliders::All,
            cutter: None,
            waiting: "Preparing…",
        })),
        "stamp" => Box::new(Graft::new(Config {
            pick: Some(Pick {
                count: 6,
                title: "STAMP",
                hint: "Six images. Take one, and its subject is cut out and stamped onto the piece.",
                confirm: "Continue: cut it out",
            }),
            blend: Blend::Normal,
            scale: 0.5,
            subject: "the stamp",
            intro: "",
            arrange: described(id),
            sliders: Sliders::Opacity,
            cutter: Some(kit.cutter),
            waiting: "Cutting out the subject… on a machine's first cutout this downloads the model and can take a minute.",
        })),
        "reverberate" => Box::new(Reverberate::new(described(id), kit.cutter)),
        "rails" => Box::new(Stencil::rails(described(id))),
        "char" => Box::new(Stencil::char(described(id))),
        "deeper" => Box::new(Deeper::new(described(id), kit.upscaler)),
        "closer" => Box::new(Closer::new(described(id))),
        "fracture" => Box::new(Fracture::new(described(id))),
        "gwarp" => Box::new(Gwarp::new(described(id))),
        "blur" => Box::new(Reveal::blur(described(id))),
        "dust" => Box::new(Reveal::dust(described(id))),
        "bruise" => Box::new(Bruise::new(described(id))),
        "smieer" => Box::new(Smieer::new(described(id))),
        "steep" => Box::new(Steep::new(described(id))),
        "hue" => Box::new(Hue::new(described(id))),
        "cure" => Box::new(Cure::new(described(id))),
        "etch" => Box::new(Etch::new()),
        "searcher" => Box::new(Searcher),
        "skim" => Box::new(Skim),
        "delay" => Box::new(Delay),
        _ => Box::new(Placeholder),
    }
}

/// Stamp's and Reverberate's cutter: the subject found by `zyme_matte::subject` (U²-Net-p in
/// pure Rust), its weights downloaded the first time. Without them (no
/// network the first time) it fails, and Stamp places the whole picture,
/// the erase brush its scissors.
fn cut_subject(pixels: &RgbaImage) -> Result<GrayImage, String> {
    let matte = zyme_matte::subject::matte(|_| {})?;
    matte.mask(pixels).map_err(zyme_matte::subject::readable)
}

/// What Stamp says when the cutout couldn't be made.
pub const DEGRADED: &str =
    "The cutout couldn't be made, so the whole image was placed. The erase brush is your scissors.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_card_is_a_card_the_deck_knows() {
        for id in BUILT {
            assert!(cards::design(id).is_some(), "{id}");
        }
        let copies: u32 = deck().iter().map(|line| line.copies).sum();
        // Ghost, Stain, Reverberate, Rails, Char, Closer, Bruise, Steep,
        // Hue, Cure, Searcher and Delay once; Stamp, Blur, Dust and Skim
        // twice: Zyme Draw's whole house deck.
        assert_eq!(copies, 20);
        let house: u32 = cards::DESIGNS.iter().map(|design| design.copies).sum();
        assert_eq!(copies, house);
    }
}
