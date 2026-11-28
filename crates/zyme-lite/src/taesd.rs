//! TAESD's decoder (madebyollin/taesd, MIT), which candle has none of:
//! diffusers' `DecoderTiny` for `AutoencoderTiny`'s SD 1.5 config, read
//! from its `decoder.layers.N` weights. Latents in (already scaled, as the
//! UNet leaves them), a picture in [0, 1] out, 8 times the size.
//!
//! Its layers, as numbered in the file: a 3 × 3 convolution from the 4
//! latent channels to 64 and a ReLU, then four stages of 3, 3, 3 and 1
//! residual blocks, each stage but the last followed by a 2× nearest
//! upsample and a bias-free convolution, the last by a convolution to RGB.

use candle_core::{Module, Result, Tensor};
use candle_nn::{Conv2dConfig, VarBuilder};

use crate::conv::{Conv2d, conv2d, conv2d_no_bias};

const CHANNELS: usize = 64;
const LATENT: usize = 4;
/// The residual blocks in each stage.
const STAGES: [usize; 4] = [3, 3, 3, 1];

/// Three convolutions with ReLUs between, added to the input, then a ReLU.
#[derive(Debug)]
struct Block {
    convs: [Conv2d; 3],
}

impl Block {
    fn new(vb: VarBuilder) -> Result<Block> {
        let conv = |index: usize| conv2d(CHANNELS, CHANNELS, 3, padded(), vb.pp("conv").pp(index));
        Ok(Block { convs: [conv(0)?, conv(2)?, conv(4)?] })
    }
}

impl Module for Block {
    fn forward(&self, xs: &Tensor) -> Result<Tensor> {
        let [a, b, c] = &self.convs;
        let ys = c.forward(&b.forward(&a.forward(xs)?.relu()?)?.relu()?)?;
        (ys + xs)?.relu()
    }
}

#[derive(Debug)]
enum Layer {
    Conv(Conv2d),
    Relu,
    Block(Block),
    Upsample,
}

/// The tiny decoder.
#[derive(Debug)]
pub(crate) struct TinyDecoder {
    layers: Vec<Layer>,
}

fn padded() -> Conv2dConfig {
    Conv2dConfig { padding: 1, ..Default::default() }
}

impl TinyDecoder {
    /// From the weights under `decoder.layers`.
    pub(crate) fn new(vb: VarBuilder) -> Result<TinyDecoder> {
        let vb = vb.pp("decoder").pp("layers");
        let mut layers = vec![Layer::Conv(conv2d(LATENT, CHANNELS, 3, padded(), vb.pp(0))?), Layer::Relu];
        for (stage, &blocks) in STAGES.iter().enumerate() {
            for _ in 0..blocks {
                layers.push(Layer::Block(Block::new(vb.pp(layers.len()))?));
            }
            let last = stage + 1 == STAGES.len();
            if !last {
                layers.push(Layer::Upsample);
            }
            let at = vb.pp(layers.len());
            let conv = if last {
                conv2d(CHANNELS, 3, 3, padded(), at)?
            } else {
                conv2d_no_bias(CHANNELS, CHANNELS, 3, padded(), at)?
            };
            layers.push(Layer::Conv(conv));
        }
        Ok(TinyDecoder { layers })
    }

    /// `latents` (1, 4, h, w) to a picture (1, 3, 8h, 8w) clamped to [0, 1].
    pub(crate) fn decode(&self, latents: &Tensor) -> Result<Tensor> {
        // TAESD clamps its input softly: 3·tanh(x / 3).
        let mut xs = ((latents / 3.0)?.tanh()? * 3.0)?;
        for layer in &self.layers {
            xs = match layer {
                Layer::Conv(conv) => conv.forward(&xs)?,
                Layer::Relu => xs.relu()?,
                Layer::Block(block) => block.forward(&xs)?,
                Layer::Upsample => {
                    let (_, _, h, w) = xs.dims4()?;
                    xs.upsample_nearest2d(2 * h, 2 * w)?
                }
            };
        }
        // diffusers maps it to [-1, 1] and the image processor back again,
        // clamped: the clamp is all that's left of the round trip.
        xs.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use candle_core::{DType, Device};

    /// Every weight name the file has, so a renumbering is caught.
    #[test]
    fn layers_are_numbered_as_the_file() -> Result<()> {
        let device = Device::Cpu;
        let mut names = Vec::new();
        let vb = VarBuilder::zeros(DType::F32, &device);
        let decoder = TinyDecoder::new(vb)?;
        for (index, layer) in decoder.layers.iter().enumerate() {
            match layer {
                Layer::Conv(_) => names.push(format!("conv {index}")),
                Layer::Block(_) => names.push(format!("block {index}")),
                Layer::Relu | Layer::Upsample => {}
            }
        }
        // TAESD's file: convs at 0, 6, 11, 16 and 18 (18 with a bias, to
        // RGB), blocks at 2–4, 7–9, 12–14 and 17.
        let expected: Vec<String> = [
            "conv 0", "block 2", "block 3", "block 4", "conv 6", "block 7", "block 8", "block 9", "conv 11",
            "block 12", "block 13", "block 14", "conv 16", "block 17", "conv 18",
        ]
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
        assert_eq!(names, expected);
        Ok(())
    }

    #[test]
    fn decodes_to_eight_times_the_size_in_range() -> Result<()> {
        let device = Device::Cpu;
        // Weights that make each layer pass something through.
        let vb = VarBuilder::from_backend(Box::new(Constant), DType::F32, device.clone());
        let decoder = TinyDecoder::new(vb)?;
        let latents = Tensor::randn(0f32, 1.0, (1, 4, 2, 3), &device)?;
        let picture = decoder.decode(&latents)?;
        assert_eq!(picture.dims(), &[1, 3, 16, 24]);
        let values = picture.flatten_all()?.to_vec1::<f32>()?;
        assert!(values.iter().all(|value| (0.0..=1.0).contains(value)));
        Ok(())
    }

    /// A VarBuilder backend that gives every weight 0.01 and every bias 0.5.
    struct Constant;

    impl candle_nn::var_builder::SimpleBackend for Constant {
        fn get(
            &self,
            shape: candle_core::Shape,
            name: &str,
            _: candle_nn::Init,
            dtype: DType,
            device: &Device,
        ) -> Result<Tensor> {
            let value = if name.ends_with("bias") { 0.5 } else { 0.01 };
            Tensor::full(value, shape, device)?.to_dtype(dtype)
        }

        fn get_unchecked(&self, name: &str, _: DType, _: &Device) -> Result<Tensor> {
            candle_core::bail!("no shape for {name}")
        }

        fn contains_tensor(&self, _: &str) -> bool {
            true
        }
    }
}
