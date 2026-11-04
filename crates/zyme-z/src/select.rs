//! The selection tools as one group on the tool bar ([130]): one Select
//! slot showing the last one used, and a flyout (`@zyme`'s `ZFlyout`)
//! listing them all. A member is a selection tool as the hand meets it, so
//! Marquee's two shapes and Lasso's three ways are members of their own, as
//! Photoshop lists them; Quick and Wand are one each. Cut out subject stays
//! an action (Select ▸, Mod + Shift + O), not a member: it runs once and
//! leaves a selection, it isn't held.
//!
//! The keys still pick the tools (`tools::key`), and a key shared by several
//! members (M, L) goes to the next of them when its tool is already in hand
//! (`keyed`), as Photoshop's do without Shift.

use zyme_canvas::Kind;
use zyme_canvas::{Shape, Trace};

/// A selection tool in the flyout.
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

/// In the flyout's order, top first: Photoshop's, by tool.
pub const MEMBERS: [Member; 7] =
    [Member::Rectangle, Member::Ellipse, Member::Lasso, Member::Polygon, Member::Magnetic, Member::Quick, Member::Wand];

/// The tools the group holds, in `tools::ALL`'s order.
pub const KINDS: [Kind; 4] = [Kind::Marquee, Kind::Lasso, Kind::Quick, Kind::Wand];

/// Shown until one is used: the first.
pub const DEFAULT: Member = Member::Rectangle;

/// The tool is one of the group's.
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

    /// Its name in the flyout.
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

    /// Its name on the slot's face, short enough for a tile.
    pub fn short(self) -> &'static str {
        match self {
            Member::Rectangle => "Marquee",
            Member::Ellipse => "Ellipse",
            Member::Lasso => "Lasso",
            Member::Polygon => "Polygon",
            Member::Magnetic => "Magnetic",
            Member::Quick => "Quick",
            Member::Wand => "Wand",
        }
    }

    /// Its tool's key.
    pub fn key(self) -> &'static str {
        crate::tools::key(self.tool())
    }

    /// Its name in Z's settings file (the slot's face) and the flyout's
    /// choice: never changed.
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

    /// Its glyph in the flyout: SVG path commands in a 16 × 16 box, drawn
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

    /// The next member on the same key, wrapping: itself when it's alone
    /// on its key.
    pub fn next_on_key(self) -> Member {
        let same: Vec<Member> = MEMBERS.into_iter().filter(|member| member.key() == self.key()).collect();
        let at = same.iter().position(|&member| member == self).unwrap_or(0);
        same[(at + 1) % same.len()]
    }
}

/// What a press of a group tool's key picks: `held`, that tool as it was
/// last left (Marquee at its shape, Lasso its way), or, when that's already
/// in hand, the next member on the key.
pub fn keyed(in_hand: Option<Member>, held: Member) -> Member {
    if in_hand == Some(held) { held.next_on_key() } else { held }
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
    fn a_shared_key_cycles_through_its_members() {
        // M: the marquee as last left, then the other, and round.
        assert_eq!(keyed(None, Member::Ellipse), Member::Ellipse, "from another tool");
        assert_eq!(keyed(Some(Member::Wand), Member::Rectangle), Member::Rectangle);
        assert_eq!(keyed(Some(Member::Rectangle), Member::Rectangle), Member::Ellipse);
        assert_eq!(keyed(Some(Member::Ellipse), Member::Ellipse), Member::Rectangle);
        // L: three.
        assert_eq!(keyed(Some(Member::Lasso), Member::Lasso), Member::Polygon);
        assert_eq!(keyed(Some(Member::Polygon), Member::Polygon), Member::Magnetic);
        assert_eq!(keyed(Some(Member::Magnetic), Member::Magnetic), Member::Lasso);
        // Alone on its key: itself.
        assert_eq!(keyed(Some(Member::Quick), Member::Quick), Member::Quick);
        assert_eq!(keyed(Some(Member::Wand), Member::Wand), Member::Wand);
    }
}
