//! The full VAE's encoder alone, with its `quant_conv`, for SD 1.5's VAE
//! config. candle's `AutoEncoderKL` always builds the decoder too, which
//! stack B drops (`pipe.vae.decoder = None`, about 200 MB), and its blocks
//! convolve with candle's own convolution, slow at full picture size
//! ([`crate::conv`]). So the down blocks and their resnets are rebuilt here,
//! as diffusers' `DownEncoderBlock2D` and `ResnetBlock2D`, on the quick
//! convolution; the middle block (at 64 × 64) is candle's.

use candle_core::{Module, Result, Tensor};
use candle_nn::{Conv2dConfig, GroupNorm, VarBuilder, group_norm, ops::silu};
use candle_transformers::models::stable_diffusion::unet_2d_blocks::{UNetMidBlock2D, UNetMidBlock2DConfig};

use crate::conv::{Conv2d, conv2d};

/// SD 1.5's `vae/config.json`.
const BLOCKS: [usize; 4] = [128, 256, 512, 512];
const LAYERS_PER_BLOCK: usize = 2;
const GROUPS: usize = 32;
const LATENT: usize = 4;
const EPS: f64 = 1e-6;
/// The latents the UNet takes are the VAE's times this.
pub(crate) const SCALING: f64 = 0.182_15;

fn padded() -> Conv2dConfig {
    Conv2dConfig { padding: 1, ..Default::default() }
}

/// diffusers' `ResnetBlock2D` without a time embedding: two normalised,
/// SiLU'd convolutions added to the input (through a 1 × 1 convolution when
/// the channels change).
#[derive(Debug)]
struct Resnet {
    norm1: GroupNorm,
    conv1: Conv2d,
    norm2: GroupNorm,
    conv2: Conv2d,
    shortcut: Option<Conv2d>,
}

impl Resnet {
    fn new(vb: VarBuilder, input: usize, output: usize) -> Result<Resnet> {
        Ok(Resnet {
            norm1: group_norm(GROUPS, input, EPS, vb.pp("norm1"))?,
            conv1: conv2d(input, output, 3, padded(), vb.pp("conv1"))?,
            norm2: group_norm(GROUPS, output, EPS, vb.pp("norm2"))?,
            conv2: conv2d(output, output, 3, padded(), vb.pp("conv2"))?,
            shortcut: (input != output)
                .then(|| conv2d(input, output, 1, Default::default(), vb.pp("conv_shortcut")))
                .transpose()?,
        })
    }
}

impl Module for Resnet {
    fn forward(&self, xs: &Tensor) -> Result<Tensor> {
        let ys = self.conv1.forward(&silu(&self.norm1.forward(xs)?)?)?;
        let ys = self.conv2.forward(&silu(&self.norm2.forward(&ys)?)?)?;
        match &self.shortcut {
            Some(shortcut) => shortcut.forward(xs)? + ys,
            None => xs + ys,
        }
    }
}

/// diffusers' `DownEncoderBlock2D`: resnets, then (but in the last block)
/// a 3 × 3 stride-2 convolution after padding right and bottom by one.
#[derive(Debug)]
struct DownBlock {
    resnets: Vec<Resnet>,
    downsample: Option<Conv2d>,
}

impl DownBlock {
    fn new(vb: VarBuilder, input: usize, output: usize, downsample: bool) -> Result<DownBlock> {
        let resnets = (0..LAYERS_PER_BLOCK)
            .map(|index| Resnet::new(vb.pp("resnets").pp(index), if index == 0 { input } else { output }, output))
            .collect::<Result<_>>()?;
        let stride2 = Conv2dConfig { stride: 2, ..Default::default() };
        let downsample = downsample
            .then(|| conv2d(output, output, 3, stride2, vb.pp("downsamplers").pp(0).pp("conv")))
            .transpose()?;
        Ok(DownBlock { resnets, downsample })
    }
}

impl Module for DownBlock {
    fn forward(&self, xs: &Tensor) -> Result<Tensor> {
        let mut xs = xs.clone();
        for resnet in &self.resnets {
            xs = resnet.forward(&xs)?;
        }
        match &self.downsample {
            Some(conv) => conv.forward(&xs.pad_with_zeros(3, 0, 1)?.pad_with_zeros(2, 0, 1)?),
            None => Ok(xs),
        }
    }
}

#[derive(Debug)]
pub(crate) struct VaeEncoder {
    conv_in: Conv2d,
    down: Vec<DownBlock>,
    mid: UNetMidBlock2D,
    norm_out: GroupNorm,
    conv_out: Conv2d,
    quant_conv: Conv2d,
}

impl VaeEncoder {
    /// From the weights under `encoder` and `quant_conv`.
    pub(crate) fn new(vb: VarBuilder) -> Result<VaeEncoder> {
        let encoder = vb.pp("encoder");
        let conv_in = conv2d(3, BLOCKS[0], 3, padded(), encoder.pp("conv_in"))?;
        let down = BLOCKS
            .iter()
            .enumerate()
            .map(|(index, &output)| {
                let input = if index == 0 { BLOCKS[0] } else { BLOCKS[index - 1] };
                DownBlock::new(encoder.pp("down_blocks").pp(index), input, output, index + 1 < BLOCKS.len())
            })
            .collect::<Result<_>>()?;
        let last = BLOCKS[BLOCKS.len() - 1];
        let mid_config = UNetMidBlock2DConfig {
            resnet_eps: EPS,
            output_scale_factor: 1.0,
            attn_num_head_channels: None,
            resnet_groups: Some(GROUPS),
            ..Default::default()
        };
        let mid = UNetMidBlock2D::new(encoder.pp("mid_block"), last, None, mid_config)?;
        let norm_out = group_norm(GROUPS, last, EPS, encoder.pp("conv_norm_out"))?;
        let conv_out = conv2d(last, 2 * LATENT, 3, padded(), encoder.pp("conv_out"))?;
        let quant_conv = conv2d(2 * LATENT, 2 * LATENT, 1, Default::default(), vb.pp("quant_conv"))?;
        Ok(VaeEncoder { conv_in, down, mid, norm_out, conv_out, quant_conv })
    }

    /// A picture (1, 3, h, w) in [-1, 1] to its latent distribution's mean
    /// and standard deviation, each (1, 4, h/8, w/8). The log-variance is
    /// clamped to [-30, 20] first, as diffusers does.
    pub(crate) fn encode(&self, picture: &Tensor) -> Result<(Tensor, Tensor)> {
        let mut xs = self.conv_in.forward(picture)?;
        for block in &self.down {
            xs = block.forward(&xs)?;
        }
        let xs = self.norm_out.forward(&self.mid.forward(&xs, None)?)?;
        let moments = self.quant_conv.forward(&self.conv_out.forward(&silu(&xs)?)?)?;
        let mean = moments.narrow(1, 0, LATENT)?;
        let log_var = moments.narrow(1, LATENT, LATENT)?.clamp(-30f32, 20f32)?;
        let std = (log_var * 0.5)?.exp()?;
        Ok((mean, std))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use candle_core::{DType, Device};

    #[test]
    fn a_picture_encodes_to_an_eighth_in_four_channels() -> Result<()> {
        let device = Device::Cpu;
        let encoder = VaeEncoder::new(VarBuilder::zeros(DType::F32, &device))?;
        let picture = Tensor::zeros((1, 3, 32, 48), DType::F32, &device)?;
        let (mean, std) = encoder.encode(&picture)?;
        assert_eq!(mean.dims(), &[1, 4, 4, 6]);
        assert_eq!(std.dims(), &[1, 4, 4, 6]);
        // All-zero weights: log-variance 0, so a standard deviation of 1.
        assert!(std.flatten_all()?.to_vec1::<f32>()?.iter().all(|&value| (value - 1.0).abs() < 1e-6));
        Ok(())
    }

    #[test]
    fn a_resnet_adds_its_input_back() -> Result<()> {
        let device = Device::Cpu;
        // Zero weights: both convolutions give zero, so the output is the input.
        let resnet = Resnet::new(VarBuilder::zeros(DType::F32, &device), 32, 32)?;
        let xs = Tensor::randn(0f32, 1.0, (1, 32, 4, 4), &device)?;
        let error = (resnet.forward(&xs)? - &xs)?.abs()?.max_all()?.to_scalar::<f32>()?;
        assert!(error < 1e-6);
        Ok(())
    }
}
