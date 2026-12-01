//! Every card Deck can deal: its id, name and words, and how many copies the
//! house deck holds. Ported from Zyme Draw's `MOD_CARDS` (`deck.js`), with
//! the names and descriptions from its `copy/uiText.json`, word for word
//! ([321]).
//!
//! The **id** is the permanent key (faces, saved decks, the registry); the
//! name is only words, and can change without breaking anything.

/// What a card acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Works the picture on the canvas.
    Image,
    /// Reaches into the deck itself (Searcher, Skim, Delay).
    Deck,
}

/// How unusual a card is, as Zyme Draw's Foundry prints it on a face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rarity {
    Common,
    Scarce,
}

/// One card design.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Design {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// Copies in the house deck. Zero is a card in the pool only: a built
    /// deck may run it, the house deck doesn't.
    pub copies: u32,
    pub rarity: Rarity,
    pub family: Family,
}

const fn image(id: &'static str, name: &'static str, description: &'static str, copies: u32, rarity: Rarity) -> Design {
    Design { id, name, description, copies, rarity, family: Family::Image }
}

const fn deck(id: &'static str, name: &'static str, description: &'static str, copies: u32) -> Design {
    Design { id, name, description, copies, rarity: Rarity::Scarce, family: Family::Deck }
}

use Rarity::{Common, Scarce};

/// Every card a deck can be built from, in Zyme Draw's order. The house deck
/// is the twenty copies above zero. Rack, Transfer and Shattered Transfer are
/// retired or stashed in Zyme Draw and aren't listed, nor is the one card
/// left out for its heavy model ([454], `apps/deck.md`); a parked card
/// ([`PARKED`]) isn't either. A saved deck naming any of them loads with it
/// dropped.
pub const DESIGNS: &[Design] = &[
    image(
        "ghost",
        "Ghost",
        "Place a second image over the piece with a screen blend: only its light values survive.",
        1,
        Common,
    ),
    image(
        "stain",
        "Stain",
        "Place a second image over the piece with a multiply blend: only its dark values survive.",
        1,
        Common,
    ),
    image("stamp", "Stamp", "Cut out an image and stamp it onto the canvas.", 2, Common),
    image(
        "reverberate",
        "Reverberate",
        "Cut out an image's subject and paint with it. Every stroke lays down repeated stamps along its path.",
        1,
        Scarce,
    ),
    image(
        "rails",
        "Rails",
        "A random image is broken into fragments that arrive as a flat, single-color stencil. Arrange it, set the color, erase what you don't want.",
        1,
        Common,
    ),
    image(
        "char",
        "Char",
        "A random image is broken into fragments that keep the photo's own pixels. Arrange them, then darken and desaturate them toward black.",
        1,
        Common,
    ),
    image(
        "deeper",
        "Deeper",
        "Frame a region of the piece and crop to go deeper into the image. Upscaling restores the pixel values by 4x.",
        0,
        Common,
    ),
    image(
        "closer",
        "Closer",
        "Frame a region of the piece and crop to get closer into the image. No upscaling, faithful to the pixels.",
        1,
        Common,
    ),
    image(
        "fracture",
        "Fracture",
        "The whole piece breaks into chunks and slides apart. Seed the distribution, size the chunks, then erase the fracture back wherever the piece should stay whole.",
        0,
        Scarce,
    ),
    image(
        "gwarp",
        "Gwarp",
        "A lattice lies over the piece. Drag any point, or grab the surface between points, and the whole canvas bends to follow. The corners move too — enough to throw the piece into perspective.",
        0,
        Scarce,
    ),
    image("dust", "Dust", "Paint monochrome grain onto the piece. Nothing changes until you paint.", 2, Common),
    image("bruise", "Bruise", "Set the discoloration, then paint where the image should bruise.", 1, Common),
    image("blur", "Blur", "Paint blur onto the piece with a brush. Nothing changes until you paint.", 2, Common),
    image(
        "smieer",
        "Smieer",
        "Drag the piece into itself with a brush. Nothing new arrives and nothing is coloured — colour only travels along your stroke, and Strength is how far it carries.",
        0,
        Common,
    ),
    image(
        "steep",
        "Steep",
        "Flood the whole canvas with one color - pick the dye and the blend mode. Influence is steeping time.",
        1,
        Common,
    ),
    image(
        "hue",
        "Hue",
        "Shift hue, saturation, and brightness across the whole canvas. Influence sets how strongly it applies.",
        1,
        Common,
    ),
    image(
        "cure",
        "Cure",
        "The piece is blended over itself - contrast deepens, midtones richen. Influence is how far the cure has gone.",
        1,
        Common,
    ),
    image(
        "etch",
        "Subliminal Etch",
        "Place a small frame, zoom to its pixels, and draw a glyph square by square. At full size it will be almost nothing.",
        0,
        Scarce,
    ),
    deck(
        "searcher",
        "Searcher",
        "Look through everything left in the deck and take any card. The chosen card is the next action.",
        1,
    ),
    deck(
        "skim",
        "Skim",
        "Turn the deck's top card face-up. Keep it on top for the next deal, or bury it back into the deck.",
        2,
    ),
    deck(
        "delay",
        "Delay",
        "The first Coda dealt can be set aside, once. It shuffles back into the deck and can return on the very next draw.",
        1,
    ),
];

/// Cards built and then parked by the author's word: out of the pool, the
/// deck builder and every session, so `design` never finds one and a saved
/// deck naming one drops it as it drops a retired card. Each keeps its
/// design here, and its behaviour, face and tests in the crate, in case it
/// comes back. Lift is parked since [453] (30 November 2026): its drag
/// stopped answering once the box was drawn in a booted session, and the
/// author found it not interesting enough to keep.
pub const PARKED: &[Design] = &[image(
    "lift",
    "Lift",
    "Copy a rectangle of the piece and stamp it down elsewhere. The source stays where it is: a second impression, cropped where it runs off the edge.",
    0,
    Scarce,
)];

/// The card that ends a session. "Death card" is the design term; on
/// screen it's only ever the Coda.
pub const CODA: &str = "coda";
pub const CODA_NAME: &str = "Coda";
pub const CODA_DESCRIPTION: &str = "The piece is finished. The session ends here.";

/// The card that brings the stashed picture home. Never built into a deck:
/// the session shuffles one in at the opening pick, only if something was
/// stashed.
pub const STASH_RETURN: &str = "stashReturn";
pub const STASH_RETURN_NAME: &str = "Stash Return";
pub const STASH_RETURN_DESCRIPTION: &str = "The image you stashed returns. Place it into the piece as it now stands.";

/// The design with this id, if a deck can be built with it.
pub fn design(id: &str) -> Option<&'static Design> {
    DESIGNS.iter().find(|design| design.id == id)
}

/// A card's name on screen; an unknown id reads as itself.
pub fn name(id: &str) -> &str {
    match id {
        CODA => CODA_NAME,
        STASH_RETURN => STASH_RETURN_NAME,
        _ => design(id).map_or(id, |design| design.name),
    }
}

/// The family a card's face is coloured by. The Coda and Stash Return have
/// faces of their own and read as image cards here, as in Zyme Draw.
pub fn family(id: &str) -> Family {
    design(id).map_or(Family::Image, |design| design.family)
}
