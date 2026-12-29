//! Z's tools: every kind of gesture the canvas knows, at its defaults, with
//! no limits (`apps/z.md` §2: the base has no opinions). Z adds only their
//! names and letters: Promise's, so the hands carry over, and Q for every
//! selection tool, the kinds of one Select tool ([166], `select`), which
//! the key cycles: Photoshop's M, L and W are free. Gwarp, Smieer and Dust
//! are Deck's names and G, S and D their keys ([470], the author's ruling
//! of 30 November 2026; `D` is Dust on a mask too, the mask Brush's reset
//! moved to Shift + D). Shape
//! ([88]) is U, Photoshop's key for its shape tools. The mask Brush
//! ([153]) is P, for paint: Photoshop's B is Blur here. It's on the bar
//! only while a mask is targeted, and its key does nothing otherwise.
//! Impress reads the same table since [556].

use crate::Kind;

/// In the tool bar's default order (the settings can change it, `toolbar`).
pub const ALL: [Kind; 12] = Kind::ALL;

pub fn from_index(index: i32) -> Option<Kind> {
    usize::try_from(index).ok().and_then(|index| ALL.get(index).copied())
}

/// Its place in `ALL`, which `from_index` reads back: how the bar's
/// buttons name a tool, wherever it sits on the bar ([105]).
pub fn index(tool: Kind) -> i32 {
    ALL.iter().position(|&each| each == tool).and_then(|index| i32::try_from(index).ok()).unwrap_or(-1)
}

pub fn name(tool: Kind) -> &'static str {
    match tool {
        Kind::Move => "Move",
        Kind::Blur => "Blur",
        Kind::Noise => "Dust",
        Kind::Erase => "Erase",
        Kind::Brush => "Brush",
        Kind::Smudge => "Smieer",
        Kind::Warp => "Gwarp",
        Kind::Marquee => "Marquee",
        Kind::Lasso => "Lasso",
        Kind::Quick => "Quick",
        Kind::Wand => "Wand",
        Kind::Shape => "Shape",
    }
}

/// Its key, also shown on its button: Select's Q for its kinds.
pub fn key(tool: Kind) -> &'static str {
    match tool {
        Kind::Move => "V",
        Kind::Blur => "B",
        Kind::Noise => "D",
        Kind::Erase => "E",
        Kind::Brush => "P",
        Kind::Smudge => "S",
        Kind::Warp => "G",
        Kind::Marquee | Kind::Lasso | Kind::Quick | Kind::Wand => "Q",
        Kind::Shape => "U",
    }
}

/// Its hover tip on the bar, its name and its key: "Gwarp — G", "Blur — B"
/// ([473]: no plain word beside a name Deck gave).
pub fn hint(tool: Kind) -> String {
    format!("{} — {}", name(tool), key(tool))
}

/// Its documentation page ([265]): its name on screen in lower case
/// (`gwarp`), a file in `docs/z/`. Not `id`, which stays as stored.
pub fn page(tool: Kind) -> &'static str {
    match tool {
        Kind::Noise => "dust",
        Kind::Smudge => "smieer",
        Kind::Warp => "gwarp",
        _ => id(tool),
    }
}

/// Its name in Z's settings file (the toolbar's order, [105]): lower case
/// and never changed, so a stored order outlives a tool renamed on screen.
pub fn id(tool: Kind) -> &'static str {
    match tool {
        Kind::Move => "move",
        Kind::Blur => "blur",
        Kind::Noise => "noise",
        Kind::Erase => "erase",
        Kind::Brush => "brush",
        Kind::Smudge => "smudge",
        Kind::Warp => "warp",
        Kind::Marquee => "marquee",
        Kind::Lasso => "lasso",
        Kind::Quick => "quick",
        Kind::Wand => "wand",
        Kind::Shape => "shape",
    }
}

/// The tool stored as `id`, if there still is one.
pub fn from_id(id: &str) -> Option<Kind> {
    ALL.into_iter().find(|&tool| self::id(tool) == id)
}
