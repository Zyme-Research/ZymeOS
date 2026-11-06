//! Z's tools: every kind of gesture the canvas knows, at its defaults, with
//! no limits (`apps/z.md` §2: the base has no opinions). Z adds only their
//! names and letters: Promise's, so the hands carry over, Photoshop's
//! M and L for the selection tools ([82]), and Q and A for Quick and Wand
//! ([83]): Photoshop gives both W, which is Warp here; Q for quick, and A
//! beside it, so the two that read the layer sit under one finger. Shape
//! ([88]) is U, Photoshop's key for its shape tools. The mask Brush
//! ([153]) is P, for paint: Photoshop's B is Blur here. It's on the bar
//! only while a mask is targeted, and its key does nothing otherwise.

use zyme_canvas::Kind;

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
        Kind::Noise => "Noise",
        Kind::Erase => "Erase",
        Kind::Brush => "Brush",
        Kind::Smudge => "Smudge",
        Kind::Warp => "Warp",
        Kind::Marquee => "Marquee",
        Kind::Lasso => "Lasso",
        Kind::Quick => "Quick",
        Kind::Wand => "Wand",
        Kind::Shape => "Shape",
    }
}

/// Its key, also shown on its button.
pub fn key(tool: Kind) -> &'static str {
    match tool {
        Kind::Move => "V",
        Kind::Blur => "B",
        Kind::Noise => "N",
        Kind::Erase => "E",
        Kind::Brush => "P",
        Kind::Smudge => "S",
        Kind::Warp => "W",
        Kind::Marquee => "M",
        Kind::Lasso => "L",
        Kind::Quick => "Q",
        Kind::Wand => "A",
        Kind::Shape => "U",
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
