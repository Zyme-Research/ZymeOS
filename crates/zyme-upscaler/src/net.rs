//! The network: the ONNX body run by ONNX Runtime (`session.rs`), then
//! SRVGGNetCompact's last two steps, done here.
//!
//! The ONNX files hold the 34 convolutions and their PReLUs only, a picture
//! (1, 3, H, W) in [0, 1] to 48 feature planes (1, 48, H, W)
//! (`tools/convert.py`). The pixel shuffle to (3, 4H, 4W) and the add of
//! the picture upscaled by nearest neighbour are [`shuffle`]: a reshuffle
//! and an add, kept out of the graph so it is two operators any engine
//! runs.

use crate::Error;

/// The model's own factor.
pub const FACTOR: usize = 4;

/// Feature planes out of the body: 3 colours × 4 × 4.
pub const PLANES: usize = 3 * FACTOR * FACTOR;

/// What runs the body: 3 planes of `height × width` in, [`PLANES`] planes
/// of the same size out, both channel-major (CHW). ONNX Runtime's session,
/// or a stand-in in tests.
pub trait Network: Send + Sync {
    fn features(&self, input: Vec<f32>, height: usize, width: usize) -> Result<Vec<f32>, Error>;
}

/// SRVGGNetCompact's end: `features` (48 planes of `height × width`)
/// shuffled into 3 planes 4× the size (PyTorch's `pixel_shuffle`: plane
/// `c·16 + i·4 + j` gives row `4y + i`, column `4x + j` of colour `c`),
/// plus `input` (3 planes of `height × width`) by nearest neighbour, then
/// held to [0, 1]. Interleaved RGB, row-major, `4·width` wide.
pub fn shuffle(features: &[f32], input: &[f32], height: usize, width: usize) -> Vec<f32> {
    let plane = height * width;
    let wide = FACTOR * width;
    let mut out = vec![0.0; 3 * plane * FACTOR * FACTOR];
    for c in 0..3 {
        for i in 0..FACTOR {
            for j in 0..FACTOR {
                let from = &features[(c * FACTOR * FACTOR + i * FACTOR + j) * plane..][..plane];
                for y in 0..height {
                    let row = (FACTOR * y + i) * wide;
                    for x in 0..width {
                        let at = y * width + x;
                        let value = from[at] + input[c * plane + at];
                        out[(row + FACTOR * x + j) * 3 + c] = value.clamp(0.0, 1.0);
                    }
                }
            }
        }
    }
    out
}
