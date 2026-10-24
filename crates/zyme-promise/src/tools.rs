//! The tools, how many strokes each is allowed per composition, and their
//! settings. A stroke is one press, drag and release (`apps/promise.md` §2).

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
        matches!(self, Tool::Blur | Tool::Noise | Tool::Erase | Tool::Smudge)
    }

    /// A stroke of it can reach past the layer's edge, anywhere on the
    /// canvas, so the layer grows to cover the canvas for it. Noise and Erase
    /// don't: grain on transparent pixels and erasing nothing change nothing.
    pub fn reaches_the_canvas(self) -> bool {
        matches!(self, Tool::Blur | Tool::Smudge)
    }

    /// Zyme Draw's defaults, with sizes in screen pixels
    /// (`core/app-feel.md` §3.3: open each tool at the size it's used at).
    /// The sizes are what each tool was opened at in canvas pixels before
    /// the camera (300, 300, 120, 200), seen at the fit zoom of the opening
    /// window (about 0.38): the footprints the tools were tuned at by using
    /// them, so a first stroke covers as much of the picture as it did.
    /// Zyme Draw's own (180, 180, 60, 120) cover more of a page this size.
    ///
    /// Noise opens at 0.11, not Zyme Draw's 0.15: 0.15 was the grain as it
    /// looked at fit when its cells were 2 × 2, which the screen showed at
    /// about 57% (0.15 × 0.57 ≈ 0.085). The 4 × 4 cells show at about 78%
    /// (`reveal::GRAIN_CELL`), so 0.11 keeps that look on screen, and now
    /// the saved piece has the grain you saw instead of more.
    pub fn defaults(self) -> Settings {
        let (size, strength) = match self {
            Tool::Blur => (115.0, 0.7),
            Tool::Noise => (115.0, 0.11),
            Tool::Erase => (45.0, 1.0),
            Tool::Smudge => (75.0, 0.6),
            Tool::Move | Tool::Warp => (0.0, 0.0),
        };
        Settings { size, softness: 0.5, strength, radius: 20.0 }
    }
}

/// The brush sizes, in screen pixels: one range for the slider, the keys and
/// Shift + drag (`core/app-feel.md` §3.3). The slider in `ui/app.slint`
/// carries the same two numbers.
pub const MIN_SIZE: f32 = 6.0;
pub const MAX_SIZE: f32 = 300.0;

/// A brush's settings, fixed for the length of a stroke.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Diameter: in screen pixels as the panel holds it, in canvas pixels
    /// once a stroke has taken it (`Studio::stroke_settings`).
    pub size: f32,
    /// 0 is a hard edge, 1 a soft falloff from near the centre.
    pub softness: f32,
    /// How far a stroke goes towards its effect: blur's and noise's
    /// intensity, erase's depth, smudge's pickup.
    pub strength: f32,
    /// Blur only: the blur's radius (its Gaussian sigma) in canvas pixels.
    pub radius: f32,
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
