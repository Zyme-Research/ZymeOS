//! The ONNX Runtime engine ([`crate::Backend::Ort`], the `ort` feature): the
//! three models run from ONNX files, exported once from the same weights
//! (the export's contract: the VAE's encoder giving the latent
//! distribution's mean and standard deviation, the UNet with the LCM LoRA
//! fused, TAESD's decoder giving a picture in [0, 1]).
//!
//! *Why beside candle:* candle's CPU kernels made a picture about 2.8×
//! slower than PyTorch's (`apps/lite.md` §6); ONNX Runtime's MLAS kernels
//! are an inference engine's own. Both engines stay, so they can be
//! compared on the same machine.
//!
//! *The library is opened at run time* (`load-dynamic`): from
//! `ORT_DYLIB_PATH`, as `ort` itself reads it, else from the system's
//! library path, where Zyme OS's `zyme-onnxruntime` package puts it
//! (`libonnxruntime.so.1`, [409]). Nothing is downloaded at build time, and
//! the library can be that package's, the onnxruntime wheel's, or a GPU build.
//!
//! Tensors cross between candle and ONNX Runtime as plain `Vec<f32>`s at
//! the three calls: a copy of a few megabytes, nothing next to the models.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use candle_core::{Device, Tensor};
use ort::environment::Environment;
use ort::ep::{self, ExecutionProviderDispatch};
use ort::inputs;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::Tensor as OrtTensor;

use crate::{Error, models};

/// The three sessions. `run` needs each mutably, so each is behind a lock:
/// the engine stays `Send` and `Sync` with `&self` calls, and a picture
/// runs its models one at a time anyway.
pub(crate) struct Sessions {
    encoder: Mutex<Session>,
    unet: Mutex<Session>,
    decoder: Mutex<Session>,
}

impl Sessions {
    /// Opens ONNX Runtime (once per process) and the three ONNX files in
    /// `dir`, checked against their pins first ([`models::verify_onnx`]),
    /// each to run on `threads` intra-op threads.
    pub(crate) fn load(dir: &Path, threads: usize) -> Result<Sessions, Error> {
        models::verify_onnx(dir)?;
        Sessions::open(dir, threads)
    }

    /// [`Sessions::load`] unchecked: for the export's self-test graphs,
    /// which have random weights and so no pins.
    fn open(dir: &Path, threads: usize) -> Result<Sessions, Error> {
        let environment = environment()?;
        let open = |name: &str| session(&environment, &dir.join(name), threads).map(Mutex::new);
        Ok(Sessions {
            encoder: open("vae_encoder.onnx")?,
            unet: open("unet.onnx")?,
            decoder: open("taesd_decoder.onnx")?,
        })
    }

    /// The VAE's encoder: `pixels` (1, 3, H, W) in [-1, 1] to the latent
    /// distribution's `mean` and `std`, each (1, 4, H/8, W/8), unscaled.
    pub(crate) fn encode(&self, picture: &Tensor) -> Result<(Tensor, Tensor), Error> {
        // Said here, before any model runs, though it's the UNet that needs it.
        let (_, _, h, w) = picture.dims4()?;
        latent_sides(h / 8, w / 8)?;
        let mut session = lock(&self.encoder)?;
        let outputs = session.run(inputs!["pixels" => to_ort(picture)?]).map_err(model)?;
        Ok((from_ort(&outputs, "mean")?, from_ort(&outputs, "std")?))
    }

    /// The UNet: `sample` (1, 4, h, w) at `timestep` (i64 [1]), with
    /// `encoder_hidden_states` (1, 77, 768), to `noise_pred` (1, 4, h, w).
    pub(crate) fn unet(&self, latents: &Tensor, t: usize, context: &Tensor) -> Result<Tensor, Error> {
        let (_, _, h, w) = latents.dims4()?;
        latent_sides(h, w)?;
        let timestep = OrtTensor::from_array(([1usize], vec![t as i64])).map_err(model)?;
        let mut session = lock(&self.unet)?;
        let outputs = session
            .run(inputs![
                "sample" => to_ort(latents)?,
                "timestep" => timestep,
                "encoder_hidden_states" => to_ort(context)?,
            ])
            .map_err(model)?;
        from_ort(&outputs, "noise_pred")
    }

    /// TAESD's decoder: `latents` (1, 4, h, w), already scaled, to `pixels`
    /// (1, 3, 8h, 8w) in [0, 1].
    pub(crate) fn decode(&self, latents: &Tensor) -> Result<Tensor, Error> {
        let mut session = lock(&self.decoder)?;
        let outputs = session.run(inputs!["latents" => to_ort(latents)?]).map_err(model)?;
        from_ort(&outputs, "pixels")
    }
}

/// The exported UNet takes latents whose sides are multiples of 8 (its
/// three downsamplings each halve them, and the export traced no padding):
/// pictures in multiples of 64. candle's UNet takes any multiple of 8 in
/// pixels; this engine says plainly that it can't.
fn latent_sides(h: usize, w: usize) -> Result<(), Error> {
    if h.is_multiple_of(8) && w.is_multiple_of(8) {
        return Ok(());
    }
    Err(Error::Picture(format!(
        "the ONNX Runtime engine takes pictures whose sides are multiples of 64, not {} × {}",
        8 * w,
        8 * h
    )))
}

/// ONNX Runtime's environment: one per process (`ort` refuses a second),
/// made on the first load and kept.
fn environment() -> Result<Environment, Error> {
    static ENVIRONMENT: Mutex<Option<Environment>> = Mutex::new(None);
    let mut held =
        ENVIRONMENT.lock().map_err(|_| Error::Model("ONNX Runtime's environment lock was poisoned".into()))?;
    if let Some(environment) = held.as_ref() {
        return Ok(environment.clone());
    }
    let mut failures = Vec::new();
    for path in library_candidates() {
        match ort::init_from(&path) {
            Ok(builder) => {
                let environment = builder.with_name("zyme-lite").build().map_err(model)?;
                *held = Some(environment.clone());
                return Ok(environment);
            }
            Err(e) => failures.push(e.to_string()),
        }
    }
    Err(Error::Engine(format!(
        "can't load ONNX Runtime ({}). On Zyme OS, `sudo apt install zyme-onnxruntime`; elsewhere set \
         ORT_DYLIB_PATH to its library, version 1.17 or later: `pip install onnxruntime` puts one under \
         site-packages/onnxruntime/capi/ (libonnxruntime.so.1.*)",
        failures.join("; ")
    )))
}

/// Where the library is looked for: `ORT_DYLIB_PATH` alone when set (as
/// `ort` reads it), else the system's library path. On Linux, first by
/// Microsoft's soname, `libonnxruntime.so.1`, the one `zyme-onnxruntime`
/// installs (a runtime package ships no `-dev` symlink), then by the
/// name `ort` uses. *Soname first:* a `libonnxruntime.so` from another
/// package (Debian's `libonnxruntime-dev` points it at its own 1.21) must
/// not win over the runtime Zyme ships and tested.
fn library_candidates() -> Vec<PathBuf> {
    if let Some(path) = std::env::var_os("ORT_DYLIB_PATH").filter(|path| !path.is_empty()) {
        return vec![PathBuf::from(path)];
    }
    let name = format!("{}onnxruntime{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX);
    let mut candidates = Vec::new();
    if cfg!(target_os = "linux") {
        candidates.push(PathBuf::from(format!("{name}.1")));
    }
    candidates.push(PathBuf::from(name));
    candidates
}

/// The execution providers a session asks for, in order: the one place a
/// GPU or another accelerator would be added (each needs its `ort` feature
/// and a runtime built with it). For now the CPU's alone.
///
/// *Its memory arena off* (ONNX Runtime has it on): measured on the
/// full-size UNet at 512 × 512, 4 threads, ONNX Runtime 1.31.1, the arena
/// held its peak at 6.5 GB, off it is 4.9 GB, a step the same 2.1–2.3 s.
/// The memory pattern (planned buffers) stays on: off, it saved nothing
/// more and made a step about 30% slower.
fn execution_providers() -> Vec<ExecutionProviderDispatch> {
    vec![ep::CPU::default().with_arena_allocator(false).build()]
}

/// A session on the model at `path`, every graph optimisation on, on
/// `threads` intra-op threads (the count [`crate::threads`] settles; ONNX
/// Runtime's own default would be one per physical core).
fn session(environment: &Environment, path: &Path, threads: usize) -> Result<Session, Error> {
    let failed = |e: ort::Error<_>| Error::Model(format!("{}: {e}", path.display()));
    Session::builder(environment)
        .map_err(|e| Error::Model(format!("{}: {e}", path.display())))?
        .with_optimization_level(GraphOptimizationLevel::All)
        .map_err(failed)?
        .with_execution_providers(execution_providers())
        .map_err(failed)?
        .with_intra_threads(threads.max(1))
        .map_err(failed)?
        .with_intra_op_spinning(SPINNING)
        .map_err(failed)?
        .commit_from_file(path)
        .map_err(|e| Error::Model(format!("{}: {e}", path.display())))
}

/// Whether the intra-op threads spin while they wait for work: off ([414]),
/// where ONNX Runtime has it on. A spinning thread shows as a busy core
/// and burns its cycles. Measured on the Ryzen desktop, 4 and 6 threads,
/// ONNX Runtime 1.31.1 (`apps/lite.md` §6): off, a picture is 2–3% slower
/// (within the 3% the issue allowed) and the process uses 6–12% less CPU.
const SPINNING: bool = false;

fn lock(session: &Mutex<Session>) -> Result<std::sync::MutexGuard<'_, Session>, Error> {
    session.lock().map_err(|_| Error::Model("an ONNX Runtime session's lock was poisoned".into()))
}

fn model(e: impl std::fmt::Display) -> Error {
    Error::Model(e.to_string())
}

/// A candle tensor as ONNX Runtime's, f32, same shape.
fn to_ort(tensor: &Tensor) -> Result<OrtTensor<f32>, Error> {
    let shape: Vec<i64> = tensor.dims().iter().map(|&dim| dim as i64).collect();
    let values = tensor.flatten_all()?.to_vec1::<f32>()?;
    OrtTensor::from_array((shape, values)).map_err(model)
}

/// The output `name` as a candle tensor.
fn from_ort(outputs: &ort::session::SessionOutputs<'_>, name: &str) -> Result<Tensor, Error> {
    let value = outputs.get(name).ok_or_else(|| Error::Model(format!("the model gave no output {name:?}")))?;
    let (shape, values) = value.try_extract_tensor::<f32>().map_err(model)?;
    let dims = shape
        .iter()
        .map(|&dim| usize::try_from(dim))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| Error::Model(format!("{name} came out with the shape {shape:?}")))?;
    Ok(Tensor::from_slice(values, dims, &Device::Cpu)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn the_library_is_looked_for_where_ort_looks() {
        // Not set in the test run unless the reference test is wanted:
        // either way the list is never empty and starts where ort looks.
        let candidates = library_candidates();
        assert!(!candidates.is_empty());
        if std::env::var_os("ORT_DYLIB_PATH").is_none_or(|path| path.is_empty()) {
            assert!(candidates[0].to_string_lossy().contains("onnxruntime"));
            if cfg!(target_os = "linux") {
                // zyme-onnxruntime's soname before any bare libonnxruntime.so.
                assert_eq!(candidates[0], PathBuf::from("libonnxruntime.so.1"));
                assert_eq!(candidates[1], PathBuf::from("libonnxruntime.so"));
            }
        }
    }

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

    fn tensor(dir: &Path, entry: &Value) -> Tensor {
        let (shape, bytes) = reference(dir, entry);
        Tensor::from_vec(floats(&bytes), shape, &Device::Cpu).expect("tensor")
    }

    /// The largest absolute difference from the reference, and the
    /// reference's own largest magnitude.
    fn compare(dir: &Path, entry: &Value, found: &Tensor) -> (f32, f32) {
        let (shape, bytes) = reference(dir, entry);
        assert_eq!(found.dims(), shape.as_slice());
        let expected = floats(&bytes);
        let found = found.flatten_all().and_then(|t| t.to_vec1::<f32>()).expect("values");
        let diff = expected.iter().zip(&found).map(|(e, f)| (e - f).abs()).fold(0f32, f32::max);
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
        let (mean, std) = sessions.encode(&tensor(&dir, &vae["inputs"]["pixels"]))?;
        let unet = &index["unet"];
        let (_, t) = reference(&dir, &unet["inputs"]["timestep"]);
        let t = i64::from_le_bytes(t[..8].try_into().expect("an i64"));
        let noise = sessions.unet(
            &tensor(&dir, &unet["inputs"]["sample"]),
            usize::try_from(t).expect("a timestep"),
            &tensor(&dir, &unet["inputs"]["encoder_hidden_states"]),
        )?;
        let taesd = &index["taesd_decoder"];
        let pixels = sessions.decode(&tensor(&dir, &taesd["inputs"]["latents"]))?;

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
