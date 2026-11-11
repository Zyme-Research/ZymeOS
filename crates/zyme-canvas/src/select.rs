//! The selection tools as one Select tool ([166], replacing [130]'s
//! flyout on the tool bar): one slot on Q, and its kind chosen first on the
//! options bar, from a dropdown (`@zyme`'s `ZFlyout`) listing them all. A
//! kind (`Member`) is a selection tool as the hand meets it, so Marquee's
//! two shapes and Lasso's three ways are kinds of their own, as Photoshop
//! lists them; Quick and Wand are one each. Cut out subject stays an action
//! (Select ▸, Mod + Shift + O), not a kind: it runs once, it isn't held.
//!
//! Q takes up Select at the kind last used (an app keeps it: Z in `z.json`,
//! Promise for the session); Q again, with Select in hand, the next kind in
//! the dropdown, and Shift + Q the previous one (`cycled`). M, L and A pick
//! nothing. Moved here from Z ([208]) so Promise's Select is Z's.

use crate::outline::{Shape, Trace};
use crate::tool::Kind;

/// A kind of the Select tool, in its dropdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Member {
    Rectangle,
    Ellipse,
    Lasso,
    Polygon,
    Magnetic,
    Quick,
    Wand,
}

/// In the dropdown's order, top first: the two that read the layer, then
/// the marquees and the lassos, as the spec lists them; Q cycles in it.
pub const MEMBERS: [Member; 7] =
    [Member::Quick, Member::Wand, Member::Rectangle, Member::Ellipse, Member::Lasso, Member::Polygon, Member::Magnetic];

/// The canvas's tools Select holds, in `Kind::ALL`'s order.
pub const KINDS: [Kind; 4] = [Kind::Marquee, Kind::Lasso, Kind::Quick, Kind::Wand];

/// Until one is used: quick selection, the first.
pub const DEFAULT: Member = Member::Quick;

/// The tool is one of Select's.
pub fn holds(tool: Kind) -> bool {
    KINDS.contains(&tool)
}

impl Member {
    /// The canvas's tool it is.
    pub fn tool(self) -> Kind {
        match self {
            Member::Rectangle | Member::Ellipse => Kind::Marquee,
            Member::Lasso | Member::Polygon | Member::Magnetic => Kind::Lasso,
            Member::Quick => Kind::Quick,
            Member::Wand => Kind::Wand,
        }
    }

    /// Marquee's shape, for the two marquees.
    pub fn shape(self) -> Option<Shape> {
        match self {
            Member::Rectangle => Some(Shape::Rectangle),
            Member::Ellipse => Some(Shape::Ellipse),
            _ => None,
        }
    }

    /// Lasso's way, for the three lassos.
    pub fn trace(self) -> Option<Trace> {
        match self {
            Member::Lasso => Some(Trace::Freehand),
            Member::Polygon => Some(Trace::Polygon),
            Member::Magnetic => Some(Trace::Magnetic),
            _ => None,
        }
    }

    /// The member `tool` is, with Marquee at `shape` and Lasso tracing
    /// `trace`; `None` for a tool outside the group.
    pub fn of(tool: Kind, shape: Shape, trace: Trace) -> Option<Member> {
        MEMBERS.into_iter().find(|member| {
            member.tool() == tool
                && member.shape().is_none_or(|own| own == shape)
                && member.trace().is_none_or(|own| own == trace)
        })
    }

    /// Its name in the dropdown.
    pub fn name(self) -> &'static str {
        match self {
            Member::Rectangle => "Rectangular marquee",
            Member::Ellipse => "Elliptical marquee",
            Member::Lasso => "Lasso",
            Member::Polygon => "Polygonal lasso",
            Member::Magnetic => "Magnetic lasso",
            Member::Quick => "Quick selection",
            Member::Wand => "Magic wand",
        }
    }

    /// Its name in an app's settings file (the kind last used) and the
    /// dropdown's choice: never changed.
    pub fn id(self) -> &'static str {
        match self {
            Member::Rectangle => "marquee",
            Member::Ellipse => "ellipse",
            Member::Lasso => "lasso",
            Member::Polygon => "polygon",
            Member::Magnetic => "magnetic",
            Member::Quick => "quick",
            Member::Wand => "wand",
        }
    }

    pub fn from_id(id: &str) -> Option<Member> {
        MEMBERS.into_iter().find(|member| member.id() == id)
    }

    /// Its glyph in the dropdown: SVG path commands in a 16 × 16 box, drawn
    /// as a hairline.
    pub fn glyph(self) -> &'static str {
        match self {
            Member::Rectangle => "M 2.5 3.5 L 13.5 3.5 L 13.5 12.5 L 2.5 12.5 Z",
            Member::Ellipse => "M 2 8 A 6 4.5 0 1 0 14 8 A 6 4.5 0 1 0 2 8 Z",
            Member::Lasso => {
                "M 8 2.5 C 13 2.5 14.5 6 12.5 8.5 C 10.5 10.5 5.5 10.5 3.5 8.5 C 1.5 6 3 2.5 8 2.5 Z M 5 10 C 4 12.5 5.5 14 7 13"
            }
            Member::Polygon => "M 3 4 L 10 2.5 L 13.5 8 L 8 13 L 2.5 10 Z",
            Member::Magnetic => {
                "M 8 2 L 9.5 4 L 12 3.5 L 12.5 6 L 14 8 L 12.5 10 L 12 12.5 L 9.5 12 L 8 14 L 6.5 12 L 4 12.5 L 3.5 10 L 2 8 L 3.5 6 L 4 3.5 L 6.5 4 Z"
            }
            Member::Quick => "M 3 8 A 5 5 0 1 0 13 8 A 5 5 0 1 0 3 8 Z M 8 5.5 L 8 10.5 M 5.5 8 L 10.5 8",
            Member::Wand => {
                "M 2.5 13.5 L 10 6 M 11.5 1.5 L 11.5 4.5 M 10 3 L 13 3 M 13.5 6 L 14.5 7 M 7.5 1.5 L 8.5 2.5"
            }
        }
    }

    /// The next kind in the dropdown (`back`: the previous one), wrapping.
    pub fn cycled(self, back: bool) -> Member {
        let at = MEMBERS.iter().position(|&member| member == self).unwrap_or(0);
        let step = if back { MEMBERS.len() - 1 } else { 1 };
        MEMBERS[(at + step) % MEMBERS.len()]
    }
}

/// What a press of Q picks ([166]): Select at `last`, the kind last used,
/// or, when Select is in hand already, the kind after it (Shift: before).
pub fn keyed(in_hand: Option<Member>, last: Member, back: bool) -> Member {
    match in_hand {
        Some(member) => member.cycled(back),
        None => last,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_member_is_its_tool_in_one_mode_and_named_once() {
        for member in MEMBERS {
            let shape = member.shape().unwrap_or_default();
            let trace = member.trace().unwrap_or_default();
            assert_eq!(Member::of(member.tool(), shape, trace), Some(member));
            assert_eq!(Member::from_id(member.id()), Some(member));
            assert!(holds(member.tool()));
        }
        assert_eq!(Member::of(Kind::Blur, Shape::Rectangle, Trace::Freehand), None);
        assert!(KINDS.into_iter().all(|tool| MEMBERS.iter().any(|member| member.tool() == tool)));
        assert!(!holds(Kind::Shape), "Shape selects, but it's its own tool");
    }

    #[test]
    fn q_cycles_through_the_kinds_in_the_dropdowns_order() {
        assert_eq!(MEMBERS[0], DEFAULT, "quick selection first, and the default");
        // From another tool: the kind last used.
        assert_eq!(keyed(None, Member::Ellipse, false), Member::Ellipse);
        assert_eq!(keyed(None, Member::Ellipse, true), Member::Ellipse);
        // In hand: the next, round the end; Shift the previous.
        let mut member = Member::Quick;
        let mut seen = Vec::new();
        for _ in MEMBERS {
            seen.push(member);
            member = keyed(Some(member), Member::Quick, false);
        }
        assert_eq!(seen, MEMBERS);
        assert_eq!(member, Member::Quick, "round");
        assert_eq!(keyed(Some(Member::Quick), Member::Quick, true), Member::Magnetic);
        assert_eq!(keyed(Some(Member::Rectangle), Member::Quick, true), Member::Wand);
    }
}
