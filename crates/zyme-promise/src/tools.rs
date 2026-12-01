//! Promise's tools and their letters: its names on top of `zyme-canvas`,
//! which knows what each tool does (`Kind`). No tool runs out
//! (`apps/promise.md` §2).
//!
//! Select ([208]) is Z's one Select tool on Q ([166]): a slot on the bar
//! whose kind (`Member`, `zyme_canvas::select`, shared with Z) is chosen on
//! the options bar, each kind a tool of the canvas's of its own. On the bar,
//! in the settings' TOOLBAR list and in `promise.json` it's one entry
//! (`slot`), whatever kind is in hand.
//!
//! Shape ([225]) is Z's Shape on U ([88]), last on the bar as on Z's: a
//! primitive or a `.zb` placed and committed to the selection, a cookie
//! cutter for Select's Delete and Cut.
//!
//! Gwarp, Smieer and Dust are Deck's names, on G, S and D, as in Z ([470]):
//! only what's shown changed, so `id` (and `promise.json`) keeps `warp`,
//! `smudge` and `noise`.

use zyme_canvas::Kind;
use zyme_canvas::select::{self, Member};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Move,
    Blur,
    Noise,
    Erase,
    Smudge,
    Warp,
    /// Select at one of its kinds ([208]).
    Select(Member),
    /// Shape ([225]): a mask shape placed and committed to the selection.
    Shape,
}

impl Tool {
    /// The bar's entries, in its default order: Select after what Promise
    /// had, as Z's Select sits after its brushes, and Shape after it, last,
    /// as on Z's.
    pub const ALL: [Tool; 8] = [
        Tool::Move,
        Tool::Blur,
        Tool::Noise,
        Tool::Erase,
        Tool::Smudge,
        Tool::Warp,
        Tool::Select(select::DEFAULT),
        Tool::Shape,
    ];

    /// The canvas's tools: the bar's, with every one of Select's kinds, so
    /// each keeps its own settings (Quick its size).
    pub const CANVAS: [Tool; 14] = [
        Tool::Move,
        Tool::Blur,
        Tool::Noise,
        Tool::Erase,
        Tool::Smudge,
        Tool::Warp,
        Tool::Select(select::MEMBERS[0]),
        Tool::Select(select::MEMBERS[1]),
        Tool::Select(select::MEMBERS[2]),
        Tool::Select(select::MEMBERS[3]),
        Tool::Select(select::MEMBERS[4]),
        Tool::Select(select::MEMBERS[5]),
        Tool::Select(select::MEMBERS[6]),
        Tool::Shape,
    ];

    pub fn from_index(index: i32) -> Option<Tool> {
        usize::try_from(index).ok().and_then(|index| Tool::ALL.get(index).copied())
    }

    /// Its entry on the bar: Select at whatever kind is the one Select.
    pub fn slot(self) -> Tool {
        match self {
            Tool::Select(_) => Tool::Select(select::DEFAULT),
            tool => tool,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Tool::Move => "Move",
            Tool::Blur => "Blur",
            Tool::Noise => "Dust",
            Tool::Erase => "Erase",
            Tool::Smudge => "Smieer",
            Tool::Warp => "Gwarp",
            Tool::Select(_) => "Select",
            Tool::Shape => "Shape",
        }
    }

    /// Its key, also shown on its button: Z's Q for Select and U for Shape.
    pub fn key(self) -> &'static str {
        match self {
            Tool::Move => "V",
            Tool::Blur => "B",
            Tool::Noise => "D",
            Tool::Erase => "E",
            Tool::Smudge => "S",
            Tool::Warp => "G",
            Tool::Select(_) => "Q",
            Tool::Shape => "U",
        }
    }

    /// Its hover tip on the bar, its name and its key: "Gwarp — G",
    /// "Blur — B" ([473]: no plain word beside a name Deck gave).
    pub fn hint(self) -> String {
        format!("{} — {}", self.name(), self.key())
    }

    /// Its slot's place in `ALL`, which `from_index` reads back: how the
    /// bar's tiles name a tool, wherever it sits on the bar ([204]).
    pub fn index(self) -> i32 {
        let slot = self.slot();
        Tool::ALL.iter().position(|&each| each == slot).and_then(|index| i32::try_from(index).ok()).unwrap_or(-1)
    }

    /// Its name in `promise.json` (the tool bar's order, `toolbar`): lower
    /// case and never changed, so a stored order outlives a tool renamed on
    /// screen. Z's names for the same tools, Select's slot among them.
    pub fn id(self) -> &'static str {
        match self {
            Tool::Move => "move",
            Tool::Blur => "blur",
            Tool::Noise => "noise",
            Tool::Erase => "erase",
            Tool::Smudge => "smudge",
            Tool::Warp => "warp",
            Tool::Select(_) => "select",
            Tool::Shape => "shape",
        }
    }

    /// Its documentation entry ([265]): `promise/blur`, a page in
    /// `docs/promise/`, named as the tool is on screen (`promise/gwarp`,
    /// [470]), not by `id`. Select's one page covers every kind.
    pub fn docs(self) -> String {
        let page = match self {
            Tool::Noise => "dust",
            Tool::Smudge => "smieer",
            Tool::Warp => "gwarp",
            tool => tool.id(),
        };
        format!("{}/{page}", crate::SLUG)
    }

    /// The tool stored as `id`, if there still is one.
    pub fn from_id(id: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|tool| tool.id() == id)
    }

    /// Select's kind, if it's Select.
    pub fn member(self) -> Option<Member> {
        match self {
            Tool::Select(member) => Some(member),
            _ => None,
        }
    }
}

/// Each of Promise's tools is one of the canvas's kinds, at its defaults.
impl zyme_canvas::Tool for Tool {
    fn kind(self) -> Kind {
        match self {
            Tool::Move => Kind::Move,
            Tool::Blur => Kind::Blur,
            Tool::Noise => Kind::Noise,
            Tool::Erase => Kind::Erase,
            Tool::Smudge => Kind::Smudge,
            Tool::Warp => Kind::Warp,
            Tool::Select(member) => member.tool(),
            Tool::Shape => Kind::Shape,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zyme_canvas::Tool as _;

    #[test]
    fn select_is_one_slot_and_every_kind_a_canvas_tool() {
        assert_eq!(Tool::ALL.iter().filter(|tool| tool.member().is_some()).count(), 1);
        for member in select::MEMBERS {
            let tool = Tool::Select(member);
            assert!(Tool::CANVAS.contains(&tool), "{member:?}");
            assert_eq!(tool.slot(), Tool::ALL[6]);
            assert_eq!(Tool::from_index(tool.index()), Some(Tool::ALL[6]));
            assert_eq!(tool.kind(), member.tool());
        }
        assert!(Tool::ALL.iter().all(|tool| Tool::CANVAS.contains(tool)));
        assert_eq!(Tool::from_id("select"), Some(Tool::Select(select::DEFAULT)));
    }

    /// Shape ([225]) is Z's: U, stored as `shape`, the canvas's Shape.
    #[test]
    fn shape_is_zs_shape() {
        assert_eq!(Tool::ALL.last(), Some(&Tool::Shape));
        assert!(Tool::CANVAS.contains(&Tool::Shape));
        assert_eq!((Tool::Shape.key(), Tool::Shape.id(), Tool::Shape.kind()), ("U", "shape", Kind::Shape));
        assert_eq!(Tool::from_id("shape"), Some(Tool::Shape));
        assert_eq!(Tool::from_index(Tool::Shape.index()), Some(Tool::Shape));
    }

    /// [470]: Deck's names and keys on screen, the hover tip the name and
    /// key alone ([473]), the docs page by the new name, and the stored
    /// names unchanged.
    #[test]
    fn gwarp_smieer_and_dust_keep_their_stored_names() {
        for (tool, name, key, stored, page) in [
            (Tool::Warp, "Gwarp", "G", "warp", "promise/gwarp"),
            (Tool::Smudge, "Smieer", "S", "smudge", "promise/smieer"),
            (Tool::Noise, "Dust", "D", "noise", "promise/dust"),
        ] {
            assert_eq!((tool.name(), tool.key(), tool.id(), tool.docs().as_str()), (name, key, stored, page));
            assert_eq!(Tool::from_id(stored), Some(tool));
        }
        assert_eq!(Tool::Warp.hint(), "Gwarp — G");
        assert_eq!(Tool::Blur.hint(), "Blur — B");
    }
}
