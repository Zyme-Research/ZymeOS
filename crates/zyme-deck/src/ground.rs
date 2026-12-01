//! The ground ([443]): Zyme Draw's `GroundPicker.jsx`, the colour the
//! opening's placement sits on. The opening chooses it from eight curated
//! swatches or a free colour; the studio paints it straight onto the
//! piece's ground layer, so from the opening's commit on it is pixels like
//! anything else, carried by every flatten and the export with nothing to
//! remember (Zyme Draw's `fillMaster`). It isn't kept: each composition
//! opens on paper white again, as Zyme Draw's `useState` does. The
//! picker's words (`uiText.json`'s `ground`) are the window's
//! (`GroundPicker` in `ui/app.slint`).

use crate::card::{Rgb, hex};

/// Zyme Draw's default, `GROUND_DEFAULT`: paper white.
pub const PAPER: Rgb = [0xff, 0xff, 0xff];

/// A swatch: its name (`uiText.json`'s `ground.names`) and its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swatch {
    pub name: &'static str,
    pub colour: Rgb,
}

/// `GROUND_SWATCHES`, in its order: "two paper whites, two greys, a
/// black, three muted tones".
pub const SWATCHES: [Swatch; 8] = [
    Swatch { name: "Paper", colour: PAPER },
    Swatch { name: "Bone", colour: [0xf2, 0xec, 0xe0] },
    Swatch { name: "Ash", colour: [0xcf, 0xcc, 0xc5] },
    Swatch { name: "Slate", colour: [0x6e, 0x73, 0x78] },
    Swatch { name: "Ink", colour: [0x14, 0x16, 0x1a] },
    Swatch { name: "Clay", colour: [0xb4, 0x88, 0x6b] },
    Swatch { name: "Moss", colour: [0x77, 0x83, 0x6a] },
    Swatch { name: "Indigo", colour: [0x3c, 0x45, 0x60] },
];

/// The picker as the panel shows it: the ground chosen, the swatch it is
/// (none for a free colour), and its hex beside Custom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ground {
    pub colour: Rgb,
    pub chosen: Option<usize>,
    pub hex: String,
}

impl Ground {
    /// The picker on `colour`: a swatch is chosen when it is exactly that
    /// colour, as Zyme Draw's `selected` compares the hex.
    pub fn on(colour: Rgb) -> Ground {
        let chosen = SWATCHES.iter().position(|swatch| swatch.colour == colour);
        Ground { colour, chosen, hex: hex(colour) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Zyme Draw's eight, each its own colour, the first the default.
    #[test]
    fn the_swatches_are_zyme_draw_s_eight_with_paper_first() {
        assert_eq!(SWATCHES[0].colour, PAPER);
        let hexes: Vec<String> = SWATCHES.iter().map(|swatch| hex(swatch.colour)).collect();
        assert_eq!(hexes, ["#ffffff", "#f2ece0", "#cfccc5", "#6e7378", "#14161a", "#b4886b", "#77836a", "#3c4560"]);
    }

    /// A swatch's colour chooses it; any other colour chooses none, and
    /// the hex reads as the colour input's value, lower case.
    #[test]
    fn a_swatch_is_chosen_only_by_its_own_colour() {
        assert_eq!(Ground::on(PAPER).chosen, Some(0));
        assert_eq!(Ground::on([0x3c, 0x45, 0x60]).chosen, Some(7));
        let free = Ground::on([0x12, 0xab, 0xef]);
        assert_eq!((free.chosen, free.hex.as_str()), (None, "#12abef"));
    }
}
