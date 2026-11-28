//! A 2-D convolution that is quick at full picture size.
//!
//! candle 0.11's CPU convolution gathers its patches one tile at a time and
//! runs at 10–20 GFLOP/s on a 3 × 3 kernel over a 512 × 512 picture with 64
//! or 128 channels (4 threads, `apps/lite.md` §6), where its matrix product
//! runs at 300 and more. So a 3 × 3, stride 1, padding 1 convolution over a
//! picture of 128 × 128 or more is done here as nine matrix products instead,
//! one for each tap of the kernel, each over the padded picture read flat
//! and shifted by that tap: no patches gathered at all, two columns a row
//! computed and thrown away. That is 5–7 times quicker on the VAE encoder's
//! and TAESD's full-size layers. Anything else (smaller pictures, 1 × 1,
//! stride 2) is candle's own, which does well there.

use candle_core::{Module, Result, Tensor};
use candle_nn::{Conv2dConfig, VarBuilder};

/// Pictures this many pixels or more take the shifted products.
const LARGE: usize = 128 * 128;

#[derive(Debug, Clone)]
pub(crate) struct Conv2d {
    weight: Tensor,
    bias: Option<Tensor>,
    config: Conv2dConfig,
}

/// A convolution with a bias, read from `weight` and `bias` under `vb`.
pub(crate) fn conv2d(
    input: usize,
    output: usize,
    kernel: usize,
    config: Conv2dConfig,
    vb: VarBuilder,
) -> Result<Conv2d> {
    let weight = vb.get((output, input, kernel, kernel), "weight")?;
    let bias = Some(vb.get(output, "bias")?);
    Ok(Conv2d { weight, bias, config })
}

/// A convolution without a bias.
pub(crate) fn conv2d_no_bias(
    input: usize,
    output: usize,
    kernel: usize,
    config: Conv2dConfig,
    vb: VarBuilder,
) -> Result<Conv2d> {
    let weight = vb.get((output, input, kernel, kernel), "weight")?;
    Ok(Conv2d { weight, bias: None, config })
}

/// A 3 × 3, stride 1, padding 1 convolution of `xs` (1, c, h, w) by
/// `weight` (o, c, 3, 3) as nine shifted matrix products.
pub(crate) fn shifted_3x3(xs: &Tensor, weight: &Tensor) -> Result<Tensor> {
    let (_, channels, h, w) = xs.dims4()?;
    let outputs = weight.dim(0)?;
    let row = w + 2;
    // Padded one all round, and one row more below so the last tap's
    // window stays inside; then read as one long row per channel.
    let flat = xs.pad_with_zeros(2, 1, 2)?.pad_with_zeros(3, 1, 1)?.reshape((channels, (h + 3) * row))?;
    let mut sum: Option<Tensor> = None;
    for ky in 0..3 {
        for kx in 0..3 {
            let tap = weight.narrow(2, ky, 1)?.narrow(3, kx, 1)?.reshape((outputs, channels))?;
            let product = tap.matmul(&flat.narrow(1, ky * row + kx, h * row)?)?;
            sum = Some(match sum {
                Some(sum) => (sum + product)?,
                None => product,
            });
        }
    }
    let Some(sum) = sum else { candle_core::bail!("a 3 × 3 kernel has nine taps") };
    // Each output row has two columns past the picture's edge: drop them.
    sum.reshape((outputs, h, row))?.narrow(2, 0, w)?.contiguous()?.unsqueeze(0)
}

impl Module for Conv2d {
    fn forward(&self, xs: &Tensor) -> Result<Tensor> {
        let (_, _, kh, kw) = self.weight.dims4()?;
        let (batch, _, h, w) = xs.dims4()?;
        let c = &self.config;
        let shifted =
            kh == 3 && kw == 3 && c.stride == 1 && c.padding == 1 && c.dilation == 1 && c.groups == 1 && batch == 1;
        let ys = if shifted && h * w >= LARGE {
            shifted_3x3(xs, &self.weight)?
        } else {
            xs.conv2d(&self.weight, c.padding, c.stride, c.dilation, c.groups)?
        };
        match &self.bias {
            Some(bias) => ys.broadcast_add(&bias.reshape((1, (), 1, 1))?),
            None => Ok(ys),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use candle_core::{DType, Device};

    #[test]
    fn shifted_products_are_candles_convolution() -> Result<()> {
        let device = Device::Cpu;
        let xs = Tensor::randn(0f32, 1.0, (1, 5, 9, 13), &device)?;
        let weight = Tensor::randn(0f32, 1.0, (7, 5, 3, 3), &device)?;
        let expected = xs.conv2d(&weight, 1, 1, 1, 1)?;
        let found = shifted_3x3(&xs, &weight)?;
        assert_eq!(found.dims(), expected.dims());
        let error = (found - expected)?.abs()?.max_all()?.to_scalar::<f32>()?;
        assert!(error < 1e-4, "largest difference {error}");
        Ok(())
    }

    #[test]
    fn a_large_picture_takes_the_shifted_path_with_its_bias() -> Result<()> {
        let device = Device::Cpu;
        let xs = Tensor::randn(0f32, 1.0, (1, 2, 128, 130), &device)?;
        let weight = Tensor::randn(0f32, 1.0, (3, 2, 3, 3), &device)?;
        let bias = Tensor::new(&[1f32, -2.0, 0.5], &device)?;
        let tensors =
            std::collections::HashMap::from([("weight".to_owned(), weight.clone()), ("bias".to_owned(), bias)]);
        let vb = VarBuilder::from_tensors(tensors, DType::F32, &device);
        let conv = conv2d(2, 3, 3, Conv2dConfig { padding: 1, ..Default::default() }, vb)?;
        let expected = xs
            .conv2d(&weight, 1, 1, 1, 1)?
            .broadcast_add(&Tensor::new(&[1f32, -2.0, 0.5], &device)?.reshape((1, 3, 1, 1))?)?;
        let error = (conv.forward(&xs)? - expected)?.abs()?.max_all()?.to_scalar::<f32>()?;
        assert!(error < 1e-4, "largest difference {error}");
        Ok(())
    }
}
