//! The recipe: how the brush designer made a mask, saved as `recipe.json`
//! beside it so the brush can be reopened and edited. Other apps ignore it
//! (`core/brush-format.md`), so its shape belongs to this app alone.
//!
//! A recipe is a linear stack: one source, then operations applied top to
//! bottom. `combine` brings in a second source. Every seed is stored, so a
//! recipe renders the same mask every time.

use std::hash::{BuildHasher, RandomState};

use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    pub recipe: u32,
    pub width: u32,
    pub height: u32,
    pub source: Source,
    pub steps: Vec<Op>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoiseKind {
    Value,
    Perlin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Source {
    /// Lattice noise; more than one octave makes it fBm. `vignette` fades it
    /// out towards the edges (0 = off), so the mask has no square border.
    Noise {
        noise: NoiseKind,
        scale: f32,
        octaves: u32,
        seed: u32,
        #[serde(default)]
        vignette: f32,
    },
    /// A centred ellipse: the plain round brush. `size` is the diameter as a
    /// fraction of the mask, `aspect` stretches it sideways.
    Shape { size: f32, aspect: f32, falloff: f32 },
    /// An image read as greyscale, keeping its aspect. At `scale` 1 it just
    /// covers the mask (cropped about its centre); 2 shows half as much of
    /// it, 0.5 leaves a black border. `offset_x` and `offset_y` move it right
    /// and down by a share of its own placed size, so ±0.5 brings its edge to
    /// the mask's centre and any part of it can be framed. A recipe from
    /// before placement has none of the three and renders as it did. `file`
    /// is relative to the bundle (`inputs/…`) once saved, or an absolute path
    /// before that. `vignette` as for noise.
    Image {
        file: String,
        #[serde(default)]
        vignette: f32,
        #[serde(default = "one")]
        scale: f32,
        #[serde(default)]
        offset_x: f32,
        #[serde(default)]
        offset_y: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Multiply,
    Screen,
    Min,
    Max,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum Op {
    Levels {
        black: f32,
        white: f32,
        gamma: f32,
    },
    Threshold {
        level: f32,
        softness: f32,
    },
    Blur {
        radius: f32,
    },
    Invert,
    /// Moves the mask's pixels along a noise field, `amount` px at most.
    Warp {
        amount: f32,
        scale: f32,
        seed: u32,
    },
    Combine {
        mode: Mode,
        source: Source,
    },
}

/// A fresh seed, for new steps and rerolls. Only the designer rolls seeds;
/// a recipe stores them.
fn one() -> f32 {
    1.0
}

pub fn new_seed() -> u32 {
    // Truncation is the point: any 32 bits of a random hash will do.
    RandomState::new().hash_one(0u8) as u32
}

impl Recipe {
    pub fn new() -> Self {
        Recipe { recipe: VERSION, width: 512, height: 512, source: Source::shape(), steps: Vec::new() }
    }
}

/// How far in a new noise or image source starts fading: on by default, since
/// a square edge is almost never what a brush wants.
pub const VIGNETTE: f32 = 0.4;

impl Source {
    /// The kinds of source, in the order the UI offers them.
    pub const KINDS: [&str; 3] = ["noise", "shape", "image"];

    pub fn noise() -> Self {
        Source::Noise { noise: NoiseKind::Perlin, scale: 64.0, octaves: 4, seed: new_seed(), vignette: VIGNETTE }
    }

    pub fn shape() -> Self {
        Source::Shape { size: 0.8, aspect: 1.0, falloff: 0.5 }
    }

    pub fn image() -> Self {
        Source::Image { file: String::new(), vignette: VIGNETTE, scale: 1.0, offset_x: 0.0, offset_y: 0.0 }
    }

    /// A new source of the given kind (an index into [`Source::KINDS`]).
    pub fn of_kind(kind: usize) -> Option<Source> {
        match kind {
            0 => Some(Source::noise()),
            1 => Some(Source::shape()),
            2 => Some(Source::image()),
            _ => None,
        }
    }

    pub fn kind(&self) -> usize {
        match self {
            Source::Noise { .. } => 0,
            Source::Shape { .. } => 1,
            Source::Image { .. } => 2,
        }
    }
}

impl Op {
    /// A new step of the named kind, with settings that visibly do something.
    pub fn new(kind: &str) -> Option<Op> {
        Some(match kind {
            "levels" => Op::Levels { black: 0.2, white: 0.8, gamma: 1.0 },
            "threshold" => Op::Threshold { level: 0.5, softness: 0.1 },
            "blur" => Op::Blur { radius: 4.0 },
            "invert" => Op::Invert,
            "warp" => Op::Warp { amount: 24.0, scale: 48.0, seed: new_seed() },
            "combine" => Op::Combine { mode: Mode::Multiply, source: Source::noise() },
            _ => return None,
        })
    }

    /// The step a new picture comes in with on an empty stack: a cut at the
    /// middle grey, a little soft, so the first thing seen is a black and
    /// white cutout with its level one slider away.
    pub fn cutout() -> Op {
        Op::Threshold { level: 0.5, softness: 0.05 }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Op::Levels { .. } => "levels",
            Op::Threshold { .. } => "threshold",
            Op::Blur { .. } => "blur",
            Op::Invert => "invert",
            Op::Warp { .. } => "warp",
            Op::Combine { .. } => "combine",
        }
    }
}

impl NoiseKind {
    pub const ALL: [NoiseKind; 2] = [NoiseKind::Value, NoiseKind::Perlin];

    pub fn name(self) -> &'static str {
        match self {
            NoiseKind::Value => "value",
            NoiseKind::Perlin => "perlin",
        }
    }
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Multiply, Mode::Screen, Mode::Min, Mode::Max];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Multiply => "multiply",
            Mode::Screen => "screen",
            Mode::Min => "min",
            Mode::Max => "max",
        }
    }
}
