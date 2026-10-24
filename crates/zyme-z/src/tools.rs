//! Z's tools: every kind of gesture the canvas knows, at its defaults, with
//! no limits (`apps/z.md` §2: the base has no opinions). Z adds only their
//! names and letters, Promise's, so the hands carry over.

use zyme_canvas::Kind;

/// In the order of the tool bar.
pub const ALL: [Kind; 6] = Kind::ALL;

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
    }
}
