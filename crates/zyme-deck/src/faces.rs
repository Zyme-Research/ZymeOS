//! The card faces: Zyme Draw's own 745 × 1040 art (`assets/cards/`), for
//! the cards Deck deals so far, built into the program ([322]). Keyed by
//! the card's id, never its name, as Zyme Draw's `cardArt.js` keys them, so
//! a rename never touches which face a card wears. A card in two copies may
//! carry a second face (`ghost.2`); a copy without one wears the first.
//! A card with no face at all wears Zyme Draw's text face instead
//! (`text_face`): what it is, its name, and its family's tint.

use std::borrow::Cow;
use std::path::Path;

use crate::cards::{self, Family};

/// The ground of a card's text face: Zyme Draw's two families of cards
/// that take a round, coloured apart until their designed faces carry the
/// difference (`tokens.css`'s `--family-image-bg` and `--family-deck-bg`),
/// and the Coda's and Stash Return's plain ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Plain,
    /// Image cards: warm.
    Warm,
    /// Deck cards (Searcher, Skim, Delay): cool.
    Cool,
}

/// What a card with no face shows on its frame, above its name (Zyme
/// Draw's `Card.jsx` text face).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextFace {
    /// The small line saying what it is.
    pub kind: &'static str,
    pub tint: Tint,
}

/// The text face of card `id`: "the deck is done" for the Coda (and
/// Foundry's Proof), "the
/// stash" for Stash Return, untinted; "the deck" for a deck card, cool;
/// "modification" for an image card, warm.
pub fn text_face(id: &str) -> TextFace {
    match id {
        // Foundry's Proof has no art: Zyme Draw draws it as the Coda's kind.
        cards::CODA | crate::foundry::PROOF => TextFace { kind: "the deck is done", tint: Tint::Plain },
        cards::STASH_RETURN => TextFace { kind: "the stash", tint: Tint::Plain },
        _ => match cards::family(id) {
            Family::Deck => TextFace { kind: "the deck", tint: Tint::Cool },
            Family::Image => TextFace { kind: "modification", tint: Tint::Warm },
        },
    }
}

/// A face's size in pixels: every face is cut to it.
pub const WIDTH: u32 = 745;
pub const HEIGHT: u32 = 1040;

/// The faces, by file stem: `<id>` or `<id>.<variant>`.
const FACES: &[(&str, &[u8])] = &[
    ("ghost", include_bytes!("../faces/ghost.png")),
    ("ghost.2", include_bytes!("../faces/ghost.2.png")),
    ("stain", include_bytes!("../faces/stain.png")),
    ("stain.2", include_bytes!("../faces/stain.2.png")),
    ("stamp", include_bytes!("../faces/stamp.png")),
    ("stamp.2", include_bytes!("../faces/stamp.2.png")),
    ("reverberate", include_bytes!("../faces/reverberate.png")),
    ("rails", include_bytes!("../faces/rails.png")),
    ("char", include_bytes!("../faces/char.png")),
    ("deeper", include_bytes!("../faces/deeper.png")),
    ("closer", include_bytes!("../faces/closer.png")),
    ("lift", include_bytes!("../faces/lift.png")),
    ("fracture", include_bytes!("../faces/fracture.png")),
    ("gwarp", include_bytes!("../faces/gwarp.png")),
    ("blur", include_bytes!("../faces/blur.png")),
    ("dust", include_bytes!("../faces/dust.png")),
    ("dust.2", include_bytes!("../faces/dust.2.png")),
    ("bruise", include_bytes!("../faces/bruise.png")),
    ("smieer", include_bytes!("../faces/smieer.png")),
    ("steep", include_bytes!("../faces/steep.png")),
    ("hue", include_bytes!("../faces/hue.png")),
    ("cure", include_bytes!("../faces/cure.png")),
    ("etch", include_bytes!("../faces/etch.png")),
    ("searcher", include_bytes!("../faces/searcher.png")),
    ("skim", include_bytes!("../faces/skim.png")),
    ("delay", include_bytes!("../faces/delay.png")),
    ("coda", include_bytes!("../faces/coda.png")),
    ("stashReturn", include_bytes!("../faces/stashReturn.png")),
];

/// The face copy `variant` of card `id` wears, as PNG bytes: its own, else
/// the card's first, else none.
pub fn face(id: &str, variant: u32) -> Option<&'static [u8]> {
    let find = |stem: &str| FACES.iter().find(|(name, _)| *name == stem).map(|&(_, bytes)| bytes);
    (variant > 1).then(|| find(&format!("{id}.{variant}"))).flatten().or_else(|| find(id))
}

/// The face as `face`, with a set of alternate faces first (the opening
/// page's active set, a folder of PNGs named by card id): the set's own
/// copy face, then its first, then the built-in ones, as Zyme Draw's
/// `cardArtSources` walks them. A set that leaves a card out borrows the
/// built-in face.
pub fn face_in(set: Option<&Path>, id: &str, variant: u32) -> Option<Cow<'static, [u8]>> {
    let stems = [(variant > 1).then(|| format!("{id}.{variant}")), Some(id.to_owned())];
    let from_set = set.and_then(|folder| {
        stems.iter().flatten().find_map(|stem| std::fs::read(folder.join(format!("{stem}.png"))).ok())
    });
    from_set.map(Cow::Owned).or_else(|| face(id, variant).map(Cow::Borrowed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_is_worn_first_and_borrows_what_it_leaves_out() {
        let set = std::env::temp_dir().join(format!("zyme-deck-faces-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&set);
        std::fs::create_dir_all(&set).expect("set");
        std::fs::write(set.join("ghost.png"), b"mine").expect("face");
        assert_eq!(face_in(Some(&set), "ghost", 2).as_deref(), Some(b"mine".as_slice()), "its first, for a copy");
        assert_eq!(face_in(Some(&set), "blur", 1).as_deref(), face("blur", 1), "the built-in one it left out");
        assert_eq!(face_in(None, "ghost", 2).as_deref(), face("ghost", 2));
        let _ = std::fs::remove_dir_all(&set);
    }

    #[test]
    fn a_copy_without_its_own_face_wears_the_first() {
        assert_eq!(face("ghost", 2), Some(include_bytes!("../faces/ghost.2.png").as_slice()));
        assert_eq!(face("blur", 2), face("blur", 1));
        assert_eq!(face(crate::foundry::PROOF, 1), None);
    }

    #[test]
    fn a_card_with_no_face_says_what_it_is() {
        assert_eq!(text_face("ghost"), TextFace { kind: "modification", tint: Tint::Warm });
        assert_eq!(text_face("skim"), TextFace { kind: "the deck", tint: Tint::Cool });
        assert_eq!(text_face(cards::CODA), TextFace { kind: "the deck is done", tint: Tint::Plain });
        assert_eq!(text_face("proof"), text_face(cards::CODA), "Foundry's Proof");
        assert_eq!(text_face(cards::STASH_RETURN), TextFace { kind: "the stash", tint: Tint::Plain });
    }

    #[test]
    fn every_face_is_cut_to_the_one_size() {
        for (name, bytes) in FACES {
            let face = image::load_from_memory(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!((face.width(), face.height()), (WIDTH, HEIGHT), "{name}");
        }
    }
}
