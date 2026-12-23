//! The options bar's lines: what the tool in hand does and how its modifiers
//! work. Z's words, shared with Impress since [556].

use crate::keys::MOD;
use crate::{Greys, Kind, Trace};

/// The options bar's line for a brush on a targeted mask ([153]): the
/// Brush's greys and keys, or what the brush does to the mask. Empty off
/// a mask's brushes; the bar shows it only on one.
pub fn mask(tool: Kind, greys: Greys) -> String {
    let painting = match greys.fore {
        0 => "black hides",
        255 => "white reveals",
        _ => "grey shows in part",
    };
    match tool {
        Kind::Brush => format!("Painting the mask: {painting}. X swaps black and white, Shift + D resets."),
        Kind::Erase => "Painting the mask: Erase hides, as black does.".to_owned(),
        Kind::Noise => "Painting the mask: Dust lays grain on it.".to_owned(),
        Kind::Blur => "Painting the mask: Blur softens its edge.".to_owned(),
        Kind::Smudge => "Painting the mask: Smieer smears it.".to_owned(),
        _ => String::new(),
    }
}

/// What Move's handles and the corners do ([90]), which every canvas has.
pub fn handles() -> String {
    format!(
        "Drag to move; a handle resizes (Shift keeps the aspect). Drag just outside a corner to turn (Shift snaps to 15°); {MOD} + drag a corner distorts it, {MOD} + Shift skews."
    )
}

/// Move's line under its settings: its handles, its keys, and how a click
/// picks or puts the handles away ([129]).
pub fn moving() -> String {
    format!(
        "{} H flips horizontal, Shift + H vertical. Double-click a layer to pick it; click where none shows to hide the handles.",
        handles()
    )
}

/// The selection tool in hand's line under its settings: how its press
/// and its modifiers work.
pub fn selector(tool: Kind, trace: Trace) -> String {
    match tool {
        Kind::Lasso if trace == Trace::Magnetic => format!(
            "Click on an edge, then move along it: the outline snaps to the strongest edge within the width, anchoring as it goes. Click to anchor, Backspace takes the last anchor off; click the start, or Enter, to close. Esc cancels. Shift adds, {MOD} subtracts, both intersect."
        ),
        Kind::Shape => format!(
            "Drag out a shape (Shift keeps its aspect). Drag inside to move it, a handle to scale it, the knob to turn it (Shift snaps). Enter selects it as the mode says; Shift + Enter adds, {MOD} + Enter subtracts, both intersect. Esc drops it."
        ),
        Kind::Quick => format!(
            "Paint over what to take: it grows over like colour and stops at strong edges. It adds; {MOD} subtracts. [ ] or Shift + drag sizes it."
        ),
        Kind::Wand => {
            format!("Click to select by colour from the current layer. Shift adds, {MOD} subtracts, both intersect.")
        }
        _ => {
            let polygon = tool == Kind::Lasso && trace == Trace::Polygon;
            let close = if polygon {
                "Click each corner; click the first, or Enter, to close. Backspace takes the last corner off; Esc cancels. "
            } else {
                ""
            };
            format!("{close}Shift adds, {MOD} subtracts, both intersect; a click deselects.")
        }
    }
}
