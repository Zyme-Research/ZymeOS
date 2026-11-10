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
