//! The network: the ONNX body run by an engine, then SRVGGNetCompact's last
//! two steps, done here.
//!
//! The ONNX files hold the 34 convolutions and their PReLUs only, a picture
//! (1, 3, H, W) in [0, 1] to 48 feature planes (1, 48, H, W)
//! (`tools/convert.py`). The pixel shuffle to (3, 4H, 4W) and the add of
//! the picture upscaled by nearest neighbour are [`shuffle`]: a reshuffle
//! and an add, kept out of the graph so it is two operators any engine
//! runs.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tract_linalg::multithread::{Executor, multithread_tract_scope};
use tract_onnx::pb::ModelProto;
use tract_onnx::prelude::*;

use crate::Error;

/// The model's own factor.
pub const FACTOR: usize = 4;

/// Feature planes out of the body: 3 colours × 4 × 4.
pub const PLANES: usize = 3 * FACTOR * FACTOR;

/// What runs the body: 3 planes of `height × width` in, [`PLANES`] planes
/// of the same size out, both channel-major (CHW).
pub trait Network: Send + Sync {
    fn features(&self, input: Vec<f32>, height: usize, width: usize) -> Result<Vec<f32>, Error>;

    /// Whether a window both of whose sides are powers of two should be
    /// avoided (tract's, [`crate::tile::upscale`]).
    fn avoids_square_powers(&self) -> bool {
        false
    }
}

/// The body on tract: built once for each window size it's asked for (a
/// picture's tiles are all one size), its matrix products on a pool of
/// `threads`.
pub(crate) struct Tract {
    proto: ModelProto,
    plans: Mutex<HashMap<(usize, usize), Arc<TypedRunnableModel>>>,
    executor: Executor,
}

impl Tract {
    pub(crate) fn new(proto: ModelProto, threads: usize) -> Tract {
        let executor = if threads > 1 {
            Executor::multithread_with_name(threads, "zyme-upscaler")
        } else {
            Executor::SingleThread
        };
        Tract { proto, plans: Mutex::new(HashMap::new()), executor }
    }

    /// The plan for a window of `height × width`, built the first time.
    fn plan(&self, height: usize, width: usize) -> Result<Arc<TypedRunnableModel>, Error> {
        let mut plans = self.plans.lock().map_err(|_| Error::Model("the plans' lock was poisoned".to_owned()))?;
        if let Some(plan) = plans.get(&(height, width)) {
            return Ok(Arc::clone(plan));
        }
        // A picture's windows share one size, and a run's pictures a few:
        // keep the last few, not every size a folder ever had.
        if plans.len() >= 4 {
            plans.clear();
        }
        let plan = tract_onnx::onnx()
            .model_for_proto_model(&self.proto)?
            .with_input_fact(0, f32::fact([1, 3, height, width]).into())?
            .into_optimized()?
            .into_runnable()?;
        plans.insert((height, width), Arc::clone(&plan));
        Ok(plan)
    }
}

impl Network for Tract {
    fn features(&self, input: Vec<f32>, height: usize, width: usize) -> Result<Vec<f32>, Error> {
        let plan = self.plan(height, width)?;
        let input = tract_ndarray::Array4::from_shape_vec((1, 3, height, width), input)
            .map_err(|e| Error::Model(e.to_string()))?;
        let outputs = multithread_tract_scope(self.executor.clone(), || plan.run(tvec!(Tensor::from(input).into())))?;
        let features = outputs.first().ok_or_else(|| Error::Model("no output".to_owned()))?;
        let plain = features.try_as_plain_ram()?;
        let values = plain.as_slice::<f32>()?;
        if values.len() != PLANES * height * width {
            return Err(Error::Model(format!("{} values out, not {PLANES} × {height} × {width}", values.len())));
        }
        Ok(values.to_vec())
    }

    fn avoids_square_powers(&self) -> bool {
        true
    }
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
