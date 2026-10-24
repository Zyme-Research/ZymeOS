//! Promise's tools, their letters, and how many strokes each is allowed per
//! composition: its opinion on top of `zyme-canvas`, which knows what each
//! tool does (`Kind`). A stroke is one press, drag and release
//! (`apps/promise.md` §2).

use zyme_canvas::{Budget, Kind, Tool as _};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Move,
    Blur,
    Noise,
    Erase,
    Smudge,
    Warp,
}

/// How many images a composition can import.
pub const IMPORTS: u32 = 8;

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

    /// Strokes allowed per composition, or `None` for a tool that's free.
    /// *First guesses, to be tuned by using it (`apps/promise.md` §4).*
    pub fn budget(self) -> Option<u32> {
        match self {
            Tool::Move => None,
            Tool::Blur => Some(12),
            Tool::Noise => Some(6),
            Tool::Erase => Some(16),
            Tool::Smudge => Some(10),
            Tool::Warp => Some(5),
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

/// What's left of each tool, and of imports, in this composition.
pub struct Budgets {
    left: [Option<u32>; Tool::ALL.len()],
    imports: u32,
}

impl Budgets {
    pub fn full() -> Budgets {
        Budgets { left: Tool::ALL.map(Tool::budget), imports: IMPORTS }
    }

    /// Strokes left, or `None` for a free tool.
    pub fn left(&self, tool: Tool) -> Option<u32> {
        self.left[tool as usize]
    }

    pub fn can_use(&self, tool: Tool) -> bool {
        self.left(tool) != Some(0)
    }

    pub fn spend(&mut self, tool: Tool) {
        if let Some(left) = &mut self.left[tool as usize] {
            *left = left.saturating_sub(1);
        }
    }

    pub fn imports(&self) -> u32 {
        self.imports
    }

    /// Takes one import, if there's one left.
    pub fn spend_import(&mut self) -> bool {
        let spent = self.imports > 0;
        self.imports = self.imports.saturating_sub(1);
        spent
    }
}

/// The canvas asks before a tool is taken in hand or pressed, and spends at
/// the release of a stroke that marked.
impl Budget<Tool> for Budgets {
    fn can_use(&self, tool: Tool) -> bool {
        Budgets::can_use(self, tool)
    }

    fn spend(&mut self, tool: Tool) {
        Budgets::spend(self, tool);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spending_runs_out_and_stops() {
        let mut budgets = Budgets::full();
        for _ in 0..Tool::Warp.budget().unwrap_or_default() {
            assert!(budgets.can_use(Tool::Warp));
            budgets.spend(Tool::Warp);
        }
        assert!(!budgets.can_use(Tool::Warp));
        budgets.spend(Tool::Warp);
        assert_eq!(budgets.left(Tool::Warp), Some(0));
        assert!(budgets.can_use(Tool::Move));
        budgets.spend(Tool::Move);
        assert_eq!(budgets.left(Tool::Move), None);
    }

    #[test]
    fn imports_run_out() {
        let mut budgets = Budgets::full();
        assert_eq!((0..IMPORTS + 2).filter(|_| budgets.spend_import()).count(), IMPORTS as usize);
    }
}
