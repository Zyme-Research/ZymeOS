//! Promise's tools and their letters: its names on top of `zyme-canvas`,
//! which knows what each tool does (`Kind`). No tool runs out
//! (`apps/promise.md` §2).

use zyme_canvas::{Kind, Tool as _};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Move,
    Blur,
    Noise,
    Erase,
    Smudge,
    Warp,
}

impl Tool {
    /// In the order of the tool bar.
    pub const ALL: [Tool; 6] = [Tool::Move, Tool::Blur, Tool::Noise, Tool::Erase, Tool::Smudge, Tool::Warp];

    pub fn from_index(index: i32) -> Option<Tool> {
        usize::try_from(index).ok().and_then(|index| Tool::ALL.get(index).copied())
    }

    pub fn name(self) -> &'static str {
        match self {
            Tool::Move => "Move",
            Tool::Blur => "Blur",
            Tool::Noise => "Noise",
            Tool::Erase => "Erase",
            Tool::Smudge => "Smudge",
            Tool::Warp => "Warp",
        }
    }

    /// Its key, also shown on its button.
    pub fn key(self) -> &'static str {
        match self {
            Tool::Move => "V",
            Tool::Blur => "B",
            Tool::Noise => "N",
            Tool::Erase => "E",
            Tool::Smudge => "S",
            Tool::Warp => "W",
        }
    }

    /// Its place in `ALL`, which `from_index` reads back: how the bar's
    /// tiles name a tool, wherever it sits on the bar ([204]).
    pub fn index(self) -> i32 {
        Tool::ALL.iter().position(|&each| each == self).and_then(|index| i32::try_from(index).ok()).unwrap_or(-1)
    }

    /// Its name in `promise.json` (the tool bar's order, `toolbar`): lower
    /// case and never changed, so a stored order outlives a tool renamed on
    /// screen. Z's names for the same tools.
    pub fn id(self) -> &'static str {
        match self {
            Tool::Move => "move",
            Tool::Blur => "blur",
            Tool::Noise => "noise",
            Tool::Erase => "erase",
            Tool::Smudge => "smudge",
            Tool::Warp => "warp",
        }
    }

    /// The tool stored as `id`, if there still is one.
    pub fn from_id(id: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|tool| tool.id() == id)
    }

    pub fn is_brush(self) -> bool {
        self.kind().is_brush()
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
        }
    }
}
