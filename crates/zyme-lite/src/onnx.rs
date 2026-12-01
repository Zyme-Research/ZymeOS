//! The three models on ONNX Runtime ([405]; the one engine since [459]),
//! run from ONNX files exported once from the real weights (the export's
//! contract: the VAE's encoder giving the latent distribution's mean and
//! standard deviation, the UNet with the LCM LoRA fused, TAESD's decoder
//! giving a picture in [0, 1]).
//!
//! *Why ONNX Runtime:* candle's CPU kernels made a picture about 2.8×
//! slower than PyTorch's, ONNX Runtime's matched it (`apps/lite.md` §6), and
//! every AI tool in the suite runs on the one runtime (the author's ruling,
//! 30 November 2026). The library is found and each session set up by
//! `zyme-onnx`, as the Upscaler's and Matte's are: from `ORT_DYLIB_PATH`,
//! else `libonnxruntime.so.1`, which Zyme OS's `zyme-onnxruntime` package
//! installs; nothing is downloaded at build time.
//!
//! Tensors go in and come out as plain `Vec<f32>`s ([`Planes`]): a copy of
//! a few megabytes at each call, nothing next to the models.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use zyme_onnx::Source;
use zyme_onnx::ort::inputs;
use zyme_onnx::ort::session::{Session, SessionOutputs};
use zyme_onnx::ort::value::Tensor;

use crate::{Error, models};

/// A tensor between the models: its four dimensions (batch, channels,
/// height, width) and its values, row-major.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Planes {
    pub dims: [usize; 4],
    pub values: Vec<f32>,
}

impl Planes {
    fn tensor(&self) -> Result<Tensor<f32>, Error> {
        Tensor::from_array((self.dims.map(|dim| dim as i64), self.values.clone())).map_err(model)
    }
}

/// The three sessions. `run` needs each mutably, so each is behind a lock:
/// the engine stays `Send` and `Sync` with `&self` calls, and a picture
/// runs its models one at a time anyway.
pub(crate) struct Sessions {
    encoder: Mutex<Session>,
    unet: Mutex<Session>,
    decoder: Mutex<Session>,
}

impl Sessions {
    /// The three ONNX files in `dir`, checked against their pins first
    /// ([`models::verify_onnx`]), each to run on `threads` intra-op threads.
    pub(crate) fn load(dir: &Path, threads: usize) -> Result<Sessions, Error> {
        models::verify_onnx(dir)?;
        Sessions::open(dir, threads)
    }

    /// [`Sessions::load`] unchecked: for the export's self-test graphs,
    /// which have random weights and so no pins.
    fn open(dir: &Path, threads: usize) -> Result<Sessions, Error> {
        let open = |name: &str| {
            zyme_onnx::session(Source::File(&dir.join(name)), threads).map(Mutex::new).map_err(Error::from)
        };
        Ok(Sessions {
            encoder: open("vae_encoder.onnx")?,
            unet: open("unet.onnx")?,
            decoder: open("taesd_decoder.onnx")?,
        })
    }

    /// The VAE's encoder: `pixels` (1, 3, H, W) in [-1, 1] to the latent
    /// distribution's `mean` and `std`, each (1, 4, H/8, W/8), unscaled.
    pub(crate) fn encode(&self, picture: &Planes) -> Result<(Planes, Planes), Error> {
        // Said here, before any model runs, though it's the UNet that needs it.
        let [_, _, h, w] = picture.dims;
        latent_sides(h / 8, w / 8)?;
        let mut session = lock(&self.encoder);
        let outputs = session.run(inputs!["pixels" => picture.tensor()?]).map_err(model)?;
        Ok((output(&outputs, "mean")?, output(&outputs, "std")?))
    }

    /// The UNet: `sample` (1, 4, h, w) at `timestep` (i64 [1]), with
    /// `encoder_hidden_states` (1, `tokens`, 768: the prompt's
    /// embedding, `context`), to `noise_pred` (1, 4, h, w).
    pub(crate) fn unet(&self, latents: &Planes, t: usize, context: &[f32], tokens: usize) -> Result<Planes, Error> {
        let [_, _, h, w] = latents.dims;
        latent_sides(h, w)?;
        let timestep = Tensor::from_array(([1usize], vec![t as i64])).map_err(model)?;
        let width = context.len() / tokens.max(1);
        let context = Tensor::from_array(([1usize, tokens, width], context.to_vec())).map_err(model)?;
        let mut session = lock(&self.unet);
        let outputs = session
            .run(inputs![
                "sample" => latents.tensor()?,
                "timestep" => timestep,
                "encoder_hidden_states" => context,
            ])
            .map_err(model)?;
        output(&outputs, "noise_pred")
    }

    /// TAESD's decoder: `latents` (1, 4, h, w), already scaled, to `pixels`
    /// (1, 3, 8h, 8w) in [0, 1].
    pub(crate) fn decode(&self, latents: &Planes) -> Result<Planes, Error> {
        let mut session = lock(&self.decoder);
        let outputs = session.run(inputs!["latents" => latents.tensor()?]).map_err(model)?;
        output(&outputs, "pixels")
    }
}

/// The exported UNet takes latents whose sides are multiples of 8 (its
/// three downsamplings each halve them, and the export traced no padding):
/// pictures in multiples of 64. Said plainly rather than left to fail.
fn latent_sides(h: usize, w: usize) -> Result<(), Error> {
    if h.is_multiple_of(8) && w.is_multiple_of(8) {
        return Ok(());
    }
    Err(Error::Picture(format!("Zyme Lite takes pictures whose sides are multiples of 64, not {} × {}", 8 * w, 8 * h)))
}

fn lock(session: &Mutex<Session>) -> MutexGuard<'_, Session> {
    session.lock().unwrap_or_else(PoisonError::into_inner)
}

fn model(e: impl std::fmt::Display) -> Error {
    Error::Model(e.to_string())
}

/// The output `name`, a four-dimensional f32 tensor.
fn output(outputs: &SessionOutputs<'_>, name: &str) -> Result<Planes, Error> {
    let value = outputs.get(name).ok_or_else(|| Error::Model(format!("the model gave no output {name:?}")))?;
    let (shape, values) = value.try_extract_tensor::<f32>().map_err(model)?;
    let dims: Vec<usize> = shape.iter().filter_map(|&dim| usize::try_from(dim).ok()).collect();
    let dims: [usize; 4] =
        dims.try_into().map_err(|_| Error::Model(format!("{name} came out with the shape {shape:?}")))?;
    Ok(Planes { dims, values: values.to_vec() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::path::PathBuf;

    #[test]
    fn pictures_in_multiples_of_64() {
        assert!(latent_sides(64, 64).is_ok());
        assert!(latent_sides(8, 16).is_ok());
        let Err(Error::Picture(reason)) = latent_sides(64, 63) else { panic!("not refused") };
        assert!(reason.contains("504 × 512"), "{reason}");
    }

    /// A reference tensor from the export's self-test folder.
    fn reference(dir: &Path, entry: &Value) -> (Vec<usize>, Vec<u8>) {
        let shape = entry["shape"].as_array().expect("shape").iter().map(|dim| dim.as_u64().expect("dim") as usize);
        let file = entry["file"].as_str().expect("file");
        (shape.collect(), std::fs::read(dir.join("reference").join(file)).expect("reference file"))
    }

    fn floats(bytes: &[u8]) -> Vec<f32> {
        bytes.as_chunks::<4>().0.iter().map(|&b| f32::from_le_bytes(b)).collect()
    }

    fn planes(dir: &Path, entry: &Value) -> Planes {
        let (shape, bytes) = reference(dir, entry);
        let mut dims = [1; 4];
        dims[4 - shape.len()..].copy_from_slice(&shape);
        Planes { dims, values: floats(&bytes) }
    }

    /// The largest absolute difference from the reference, and the
    /// reference's own largest magnitude.
    fn compare(dir: &Path, entry: &Value, found: &Planes) -> (f32, f32) {
        let (shape, bytes) = reference(dir, entry);
        assert_eq!(&found.dims[4 - shape.len()..], shape.as_slice());
        let expected = floats(&bytes);
        let diff = expected.iter().zip(&found.values).map(|(e, f)| (e - f).abs()).fold(0f32, f32::max);
        (diff, expected.iter().map(|e| e.abs()).fold(0f32, f32::max))
    }

    /// The three graphs of the export's self-test (random weights, SD 1.5's
    /// configs), run through the sessions as the engine runs them, against
    /// PyTorch's outputs: within 1e-3, the UNet's relative to its outputs'
    /// scale. `ZYME_LITE_ONNX_REFERENCE=<dir>` (holding `onnx/` and
    /// `reference/`), and `ORT_DYLIB_PATH` or a system ONNX Runtime.
    #[test]
    #[ignore = "needs ZYME_LITE_ONNX_REFERENCE and ONNX Runtime's library"]
    fn the_graphs_match_pytorch() -> Result<(), Error> {
        let dir = PathBuf::from(std::env::var("ZYME_LITE_ONNX_REFERENCE").expect("ZYME_LITE_ONNX_REFERENCE"));
        let index: Value =
            serde_json::from_slice(&std::fs::read(dir.join("reference").join("index.json")).expect("index.json"))
                .expect("index.json");
        let sessions = Sessions::open(&dir.join("onnx"), crate::threads::resolve(None))?;

        let vae = &index["vae_encoder"];
        let (mean, std) = sessions.encode(&planes(&dir, &vae["inputs"]["pixels"]))?;
        let unet = &index["unet"];
        let (_, t) = reference(&dir, &unet["inputs"]["timestep"]);
        let t = i64::from_le_bytes(t[..8].try_into().expect("an i64"));
        let context = planes(&dir, &unet["inputs"]["encoder_hidden_states"]);
        let noise = sessions.unet(
            &planes(&dir, &unet["inputs"]["sample"]),
            usize::try_from(t).expect("a timestep"),
            &context.values,
            context.dims[2],
        )?;
        let taesd = &index["taesd_decoder"];
        let pixels = sessions.decode(&planes(&dir, &taesd["inputs"]["latents"]))?;

        let mut failures = Vec::new();
        for (name, entry, found, relative) in [
            ("vae_encoder.mean", &vae["outputs"]["mean"], &mean, false),
            ("vae_encoder.std", &vae["outputs"]["std"], &std, false),
            ("unet.noise_pred", &unet["outputs"]["noise_pred"], &noise, true),
            ("taesd_decoder.pixels", &taesd["outputs"]["pixels"], &pixels, false),
        ] {
            let (diff, scale) = compare(&dir, entry, found);
            let tolerance = if relative { 1e-3 * scale.max(1.0) } else { 1e-3 };
            eprintln!("{name}: max abs difference {diff:.3e} (scale {scale:.3e}, tolerance {tolerance:.1e})");
            if diff > tolerance {
                failures.push(name);
            }
        }
        assert!(failures.is_empty(), "outside tolerance: {failures:?}");
        Ok(())
    }
}
