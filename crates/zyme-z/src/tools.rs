//! Z's tools: every kind of gesture the canvas knows, at its defaults, with
//! no limits (`apps/z.md` §2: the base has no opinions). Z adds only their
//! names and letters: Promise's, so the hands carry over, Photoshop's
//! M and L for the selection tools ([82]), and Q and A for Quick and Wand
//! ([83]): Photoshop gives both W, which is Warp here; Q for quick, and A
//! beside it, so the two that read the layer sit under one finger. Shape
//! ([88]) is U, Photoshop's key for its shape tools.

use zyme_canvas::Kind;

/// In the order of the tool bar.
pub const ALL: [Kind; 11] = Kind::ALL;

pub fn from_index(index: i32) -> Option<Kind> {
    usize::try_from(index).ok().and_then(|index| ALL.get(index).copied())
}

pub fn name(tool: Kind) -> &'static str {
    match tool {
        Kind::Move => "Move",
        Kind::Blur => "Blur",
        Kind::Noise => "Noise",
        Kind::Erase => "Erase",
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
        Kind::Smudge => "S",
        Kind::Warp => "W",
        Kind::Marquee => "M",
        Kind::Lasso => "L",
        Kind::Quick => "Q",
        Kind::Wand => "A",
        Kind::Shape => "U",
    }
}
