//! What may be commissioned (Zyme Draw's `COMMISSIONS`, `foundryDeck.js`):
//! every card design in the deck, in Zyme Draw's order, then the Coda and
//! the Stash Return, each of which has a face to cast like any other. A
//! commission carries what the face will print, from Deck's card data
//! (`crate::cards`): the name, the type line (the card's family, which is
//! a Foundry concern) and the rarity (`rarity.js`'s tier).

use crate::cards::{self, Family, Rarity};

/// The type line a face prints: Zyme Draw's family, `image` or `deck`
/// for a design, `coda` and `stash` for the two that aren't.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeLine {
    Image,
    Deck,
    Coda,
    Stash,
}

impl TypeLine {
    /// As the face prints it.
    pub fn as_str(self) -> &'static str {
        match self {
            TypeLine::Image => "image",
            TypeLine::Deck => "deck",
            TypeLine::Coda => "coda",
            TypeLine::Stash => "stash",
        }
    }
}

/// The rarity mark a face is stamped with (`rarity.js`): a hard diamond
/// for the two singular families, a filled blot for a strange card, an
/// open ring for an everyday one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Singular,
    Scarce,
    Common,
}

/// One face that may be cast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Commission {
    pub id: &'static str,
    pub name: &'static str,
    /// Copies in the house deck; none for the Coda and the Stash Return.
    pub copies: u32,
    pub type_line: TypeLine,
    /// The design's own rarity; the Coda and the Stash Return have none,
    /// their tier being their family's.
    pub rarity: Option<Rarity>,
}

impl Commission {
    /// The tier its mark prints, `rarityTier`: singular by family, else
    /// scarce or common as the design says.
    pub fn tier(&self) -> Tier {
        match (self.type_line, self.rarity) {
            (TypeLine::Coda | TypeLine::Stash, _) => Tier::Singular,
            (_, Some(Rarity::Scarce)) => Tier::Scarce,
            _ => Tier::Common,
        }
    }
}

/// Every commission, in Zyme Draw's order: the designs, the Coda, the
/// Stash Return.
pub fn all() -> Vec<Commission> {
    let designs = cards::DESIGNS.iter().map(|design| Commission {
        id: design.id,
        name: design.name,
        copies: design.copies,
        type_line: match design.family {
            Family::Image => TypeLine::Image,
            Family::Deck => TypeLine::Deck,
        },
        rarity: Some(design.rarity),
    });
    let ends = [
        Commission { id: cards::CODA, name: cards::CODA_NAME, copies: 0, type_line: TypeLine::Coda, rarity: None },
        Commission {
            id: cards::STASH_RETURN,
            name: cards::STASH_RETURN_NAME,
            copies: 0,
            type_line: TypeLine::Stash,
            rarity: None,
        },
    ];
    designs.chain(ends).collect()
}

/// The commission for card `id`, if it may be cast.
pub fn find(id: &str) -> Option<Commission> {
    all().into_iter().find(|commission| commission.id == id)
}
