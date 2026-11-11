//! Promise's tools and their letters: its names on top of `zyme-canvas`,
//! which knows what each tool does (`Kind`). No tool runs out
//! (`apps/promise.md` §2).
//!
//! Select ([208]) is Z's one Select tool on Q ([166]): a slot on the bar
//! whose kind (`Member`, `zyme_canvas::select`, shared with Z) is chosen on
//! the options bar, each kind a tool of the canvas's of its own. On the bar,
//! in the settings' TOOLBAR list and in `promise.json` it's one entry
//! (`slot`), whatever kind is in hand.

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
}

impl Tool {
    /// The bar's entries, in its default order: Select last, after what
    /// Promise had, as Z's Select sits after its brushes.
    pub const ALL: [Tool; 7] =
        [Tool::Move, Tool::Blur, Tool::Noise, Tool::Erase, Tool::Smudge, Tool::Warp, Tool::Select(select::DEFAULT)];

    /// The canvas's tools: the bar's, with every one of Select's kinds, so
    /// each keeps its own settings (Quick its size).
    pub const CANVAS: [Tool; 13] = [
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
            Tool::Noise => "Noise",
            Tool::Erase => "Erase",
            Tool::Smudge => "Smudge",
            Tool::Warp => "Warp",
            Tool::Select(_) => "Select",
        }
    }

    /// Its key, also shown on its button: Z's Q for Select.
    pub fn key(self) -> &'static str {
        match self {
            Tool::Move => "V",
            Tool::Blur => "B",
            Tool::Noise => "N",
            Tool::Erase => "E",
            Tool::Smudge => "S",
            Tool::Warp => "W",
            Tool::Select(_) => "Q",
        }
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
        }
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
}
