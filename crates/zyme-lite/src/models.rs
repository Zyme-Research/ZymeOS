//! The weights: stack B's, fetched from Hugging Face at pinned revisions
//! into a folder of their own and checked against pinned SHA-256s.
//!
//! *Where:* `<data>/zyme/lite/models` (`~/.local/share` on Linux,
//! `~/Library/Application Support` on macOS, `%APPDATA%` on Windows), not
//! the cache folder Matte's 4.6 MB model lives in: 4.4 GB that a cache
//! cleaner may empty would have to come down again.
//!
//! *Resumable:* each file comes down into `.<name>.part` beside it, asked
//! for from where the part ends (an HTTP range) when there is one, hashed
//! as it goes, and renamed in only once whole and matching. A fetch cut off
//! picks up where it stopped; a fetch run again over a full folder only
//! checks it.
//!
//! *Checked once:* hashing 4.4 GB takes seconds, so a verified file's size
//! and modification time are kept in `verified.json`, and a file that still
//! has both isn't hashed again on load. A file changed since is hashed.
//!
//! *Two engines, two sources:* candle reads all seven files, fetched from
//! their own Hugging Face repositories ([`FILES`], [`fetch`]). ONNX Runtime
//! ([`Backend::Ort`]) reads the text encoder and the tokenizer's two from
//! here ([`needed`]) and its three models from the ONNX files ([`ONNX_FILES`],
//! in [`onnx_dir`]), exported once from these weights; all seven of its
//! files come from one GitHub release of this repository ([`RELEASE`],
//! [`ORT_FILES`], [`fetch_ort`]), the UNet's weights in two parts joined
//! back into one file as they arrive.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub use crate::release::TOKEN_VAR;
use crate::release::{Failed, Opened, Source, Why};
use crate::{Backend, Error};

const SD15: &str = "stable-diffusion-v1-5/stable-diffusion-v1-5";
const SD15_AT: &str = "451f4fe16113bff5a5d2269ed5ad43b0592e9a14";
const LCM_LORA: &str = "latent-consistency/lcm-lora-sdv1-5";
const LCM_LORA_AT: &str = "cf2fced511dbe7e26c8d1d397e728fbab875db4b";
const TAESD: &str = "madebyollin/taesd";
const TAESD_AT: &str = "614f76814bbe30edbe2e627ace1c2234c81a2c0e";

/// One file of weights: what it's called here, where it comes from, and
/// what it must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelFile {
    /// Its name in the models folder.
    pub name: &'static str,
    /// The Hugging Face repository, its pinned revision (a commit), and the
    /// file's path in it.
    pub repo: &'static str,
    pub revision: &'static str,
    pub path: &'static str,
    /// Its size in bytes.
    pub bytes: u64,
    /// Its SHA-256, lowercase hex.
    pub sha256: &'static str,
}

impl ModelFile {
    /// Where it's downloaded from.
    pub fn url(&self) -> String {
        format!("https://huggingface.co/{}/resolve/{}/{}", self.repo, self.revision, self.path)
    }
}

/// Every file the engine reads: SD 1.5's UNet, text encoder, VAE and
/// tokenizer, the LCM LoRA, and TAESD. Not SD 1.5's safety checker, or its
/// `.bin`, `.ckpt` and fp16 copies, as stack B skips them.
pub const FILES: [ModelFile; 7] = [
    ModelFile {
        name: "unet.safetensors",
        repo: SD15,
        revision: SD15_AT,
        path: "unet/diffusion_pytorch_model.safetensors",
        bytes: 3_438_167_540,
        sha256: "19da7aaa4b880e59d56843f1fcb4dd9b599c28a1d9d9af7c1143057c8ffae9f1",
    },
    ModelFile {
        name: "text_encoder.safetensors",
        repo: SD15,
        revision: SD15_AT,
        path: "text_encoder/model.safetensors",
        bytes: 492_265_874,
        sha256: "d008943c017f0092921106440254dbbe00b6a285f7883ec8ba160c3faad88334",
    },
    ModelFile {
        name: "vae.safetensors",
        repo: SD15,
        revision: SD15_AT,
        path: "vae/diffusion_pytorch_model.safetensors",
        bytes: 334_643_276,
        sha256: "a2b5134f4dbc140d9c11f11cba3233099e00af40f262f136c691fb7d38d2194c",
    },
    ModelFile {
        name: "vocab.json",
        repo: SD15,
        revision: SD15_AT,
        path: "tokenizer/vocab.json",
        bytes: 1_059_962,
        sha256: "e089ad92ba36837a0d31433e555c8f45fe601ab5c221d4f607ded32d9f7a4349",
    },
    ModelFile {
        name: "merges.txt",
        repo: SD15,
        revision: SD15_AT,
        path: "tokenizer/merges.txt",
        bytes: 524_619,
        sha256: "9fd691f7c8039210e0fced15865466c65820d09b63988b0174bfe25de299051a",
    },
    ModelFile {
        name: "lcm-lora.safetensors",
        repo: LCM_LORA,
        revision: LCM_LORA_AT,
        path: "pytorch_lora_weights.safetensors",
        bytes: 134_621_556,
        sha256: "8f90d840e075ff588a58e22c6586e2ae9a6f7922996ee6649a7f01072333afe4",
    },
    ModelFile {
        name: "taesd.safetensors",
        repo: TAESD,
        revision: TAESD_AT,
        path: "diffusion_pytorch_model.safetensors",
        bytes: 9_793_292,
        sha256: "db169d69145ec4ff064e49d99c95fa05d3eb04ee453de35824a6d0f325513549",
    },
];

/// What all of [`FILES`] come to, in bytes: about 4.4 GB.
pub fn total_bytes() -> u64 {
    FILES.iter().map(|file| file.bytes).sum()
}

/// The files `backend` reads from the models folder: all of them for
/// candle; for ONNX Runtime only the text encoder and the tokenizer's (the
/// prompt is still encoded on candle), not the 3.4 GB UNet, the VAE or
/// TAESD, which come as ONNX files instead.
pub fn needed(backend: Backend) -> Vec<&'static ModelFile> {
    let ort_reads = ["text_encoder.safetensors", "vocab.json", "merges.txt"];
    FILES.iter().filter(|file| backend == Backend::Candle || ort_reads.contains(&file.name)).collect()
}

/// Where the weights are kept: `<data>/zyme/lite/models`. `None` without a
/// data folder.
pub fn models_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|data| data.join("zyme").join("lite").join("models"))
}

/// How far a fetch has got, for a progress bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// The file coming down now (a split file by its own name, not a
    /// part's), and its size.
    pub name: &'static str,
    pub bytes: u64,
    /// Its bytes so far.
    pub file_done: u64,
    /// All the files' bytes so far, those already there included, and in all.
    pub done: u64,
    pub total: u64,
}

/// The files in `dir` that aren't there whole yet (by size alone; a fetch
/// checks them).
pub fn missing(dir: &Path) -> Vec<&'static ModelFile> {
    missing_of(dir, &FILES.iter().collect::<Vec<_>>())
}

/// Those of `files` that aren't in `dir` whole yet.
pub fn missing_of(dir: &Path, files: &[&'static ModelFile]) -> Vec<&'static ModelFile> {
    files
        .iter()
        .copied()
        .filter(|file| !fs::metadata(dir.join(file.name)).is_ok_and(|meta| meta.len() == file.bytes))
        .collect()
}

/// Makes `dir` hold every file of [`FILES`], whole and matching its hash:
/// a file already there is checked (hashed unless `verified.json` vouches
/// for it), anything missing or wrong is downloaded, a cut-off download
/// resumed. `progress` is called as bytes arrive (each megabyte or so).
pub fn fetch(dir: &Path, progress: impl FnMut(&Progress)) -> Result<(), Error> {
    fetch_files(dir, &FILES.iter().collect::<Vec<_>>(), progress)
}

/// A stop flag never raised: the command line's fetches run to the end.
static NEVER: AtomicBool = AtomicBool::new(false);

/// [`fetch`] for `files` alone (as [`needed`] lists them for an engine).
pub fn fetch_files(dir: &Path, files: &[&'static ModelFile], progress: impl FnMut(&Progress)) -> Result<(), Error> {
    fetch_files_until(dir, files, &NEVER, progress)
}

/// [`fetch_files`], stopped with [`Error::Stopped`] soon after `stop` is
/// raised (within a megabyte), what came down kept for the next fetch.
fn fetch_files_until(
    dir: &Path,
    files: &[&'static ModelFile],
    stop: &AtomicBool,
    mut progress: impl FnMut(&Progress),
) -> Result<(), Error> {
    fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    let mut ledger = Ledger::read(dir);
    let total = files.iter().map(|file| file.bytes).sum();
    let mut done = 0;
    for &file in files {
        let path = dir.join(file.name);
        let (name, bytes) = (file.name, file.bytes);
        if ledger.vouches(&path, name, file.sha256) || hash_matches(&path, bytes, file.sha256)? {
            ledger.record(&path, name, file.sha256);
            done += bytes;
            progress(&Progress { name, bytes, file_done: bytes, done, total });
            continue;
        }
        let url = file.url();
        let whole = [Piece { asset: name, offset: 0, bytes, sha256: file.sha256 }];
        let mut open = |_: &Piece<'_>, from: u64| hugging_face(&url, from);
        download(dir, &Pinned { name, bytes, sha256: file.sha256 }, &whole, &mut open, stop, &mut |file_done| {
            progress(&Progress { name, bytes, file_done, done: done + file_done, total });
        })?;
        ledger.record(&path, file.name, file.sha256);
        ledger.write(dir);
        done += file.bytes;
    }
    ledger.write(dir);
    Ok(())
}

/// Checks that every file is in `dir` and is the one pinned, hashing only
/// those `verified.json` doesn't vouch for. Downloads nothing.
pub fn verify(dir: &Path) -> Result<(), Error> {
    verify_files(dir, &FILES.iter().collect::<Vec<_>>())
}

/// [`verify`] for `files` alone: what one engine reads ([`needed`]).
pub fn verify_files(dir: &Path, files: &[&'static ModelFile]) -> Result<(), Error> {
    let pinned: Vec<(&str, &str)> = files.iter().map(|file| (file.name, file.sha256)).collect();
    for &(name, _) in &pinned {
        if !dir.join(name).is_file() {
            return Err(Error::Missing { file: name.to_owned(), dir: dir.to_owned() });
        }
    }
    check_pinned(dir, &pinned)
}

/// Checks each `(name, sha256)` in `dir` against its pin, hashing only what
/// the folder's `verified.json` doesn't vouch for, and noting what it hashed.
fn check_pinned(dir: &Path, pinned: &[(&str, &str)]) -> Result<(), Error> {
    let mut ledger = Ledger::read(dir);
    let before = ledger.files.clone();
    for &(name, sha256) in pinned {
        let path = dir.join(name);
        if ledger.vouches(&path, name, sha256) {
            continue;
        }
        let found = sha256_of(&path).map_err(|e| Error::io(&path, e))?;
        if found != sha256 {
            return Err(Error::Checksum { file: name.to_owned(), expected: sha256.to_owned(), found });
        }
        ledger.record(&path, name, sha256);
    }
    if ledger.files != before {
        ledger.write(dir);
    }
    Ok(())
}

/// The GitHub release the ONNX Runtime engine's files are the assets of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Release {
    pub owner: &'static str,
    pub repo: &'static str,
    pub tag: &'static str,
}

/// [410]'s bundle, attached to the ISO release that first fetches it. A
/// later release keeps this tag until the export changes. *If the release
/// is published under another tag, this line is the one edit.*
pub const RELEASE: Release = Release { owner: "stewratt", repo: "ZymeOS", tag: "zyme-os-20261125-zyme-lite-fetch" };

/// One asset a split file is cut into: plain bytes, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub name: &'static str,
    pub bytes: u64,
    /// The part's own SHA-256, so a bad part is caught as it ends, not
    /// gigabytes later.
    pub sha256: &'static str,
}

/// One file the ONNX Runtime engine reads, as its release holds it: one
/// asset of the same name, or `parts` joined in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleaseFile {
    /// Its name where it's kept, and the asset's when it isn't split.
    pub name: &'static str,
    /// The whole file's size and SHA-256, lowercase hex: what is checked.
    pub bytes: u64,
    pub sha256: &'static str,
    /// The assets it's cut into; empty when it's one.
    pub parts: &'static [Part],
}

impl ReleaseFile {
    /// One of [`FILES`], as the release holds it: unchanged, one asset.
    const fn as_is(file: &ModelFile) -> ReleaseFile {
        ReleaseFile { name: file.name, bytes: file.bytes, sha256: file.sha256, parts: &[] }
    }

    /// The assets it comes as, each at its offset in the file.
    fn pieces(&self) -> Vec<Piece<'static>> {
        if self.parts.is_empty() {
            return vec![Piece { asset: self.name, offset: 0, bytes: self.bytes, sha256: self.sha256 }];
        }
        let mut offset = 0;
        self.parts
            .iter()
            .map(|part| {
                let piece = Piece { asset: part.name, offset, bytes: part.bytes, sha256: part.sha256 };
                offset += part.bytes;
                piece
            })
            .collect()
    }

    fn pinned(&self) -> Pinned<'static> {
        Pinned { name: self.name, bytes: self.bytes, sha256: self.sha256 }
    }
}

/// The three of [`FILES`] the ONNX Runtime engine reads from the models
/// folder ([`needed`]), as its release holds them: the pins are
/// [`FILES`]'s own.
pub const ORT_MODELS: [ReleaseFile; 3] =
    [ReleaseFile::as_is(&FILES[1]), ReleaseFile::as_is(&FILES[3]), ReleaseFile::as_is(&FILES[4])];

/// The ONNX files, exported once from [`FILES`] by
/// `blendbench/tools/export_onnx.py` (the UNet with the LCM LoRA fused, the
/// VAE's encoder, TAESD's decoder; the UNet's weights in a file beside it,
/// being over the 2 GB a single ONNX file holds), pinned at the real
/// export's hashes (`apps/lite.md` §3). The UNet's weights are over the
/// 2 GiB a release asset may be, so the release holds them as two parts
/// ([410], `blendbench/tools/bundle_onnx.py`).
pub const ONNX_FILES: [ReleaseFile; 4] = [
    ReleaseFile {
        name: "vae_encoder.onnx",
        bytes: 136_717_194,
        sha256: "bbaae74edd9612d24912065eaf709e5c815da22e45cd73c5358f2bd348cc1e09",
        parts: &[],
    },
    ReleaseFile {
        name: "unet.onnx",
        bytes: 468_702,
        sha256: "771cfd27385e3d1ca3548987309b4c52248049bc0eafe9288744a2dd1f73edd9",
        parts: &[],
    },
    ReleaseFile {
        name: "unet.onnx.data",
        bytes: 3_438_084_480,
        sha256: "4b327192cc0c39b134447737dfe8c4a9de59a595a3708fe76076f46b2ee58784",
        parts: &[
            Part {
                name: "unet.onnx.data.001",
                bytes: 1_719_664_640,
                sha256: "684a0e2878ecd8c15a902db6c78c30ab65dc94135ea44ced909590490331bcc3",
            },
            Part {
                name: "unet.onnx.data.002",
                bytes: 1_718_419_840,
                sha256: "85fa0271b8cdc06917fd770ccebca10c3d3087863e18d939aa5658e1e3931e05",
            },
        ],
    },
    ReleaseFile {
        name: "taesd_decoder.onnx",
        bytes: 4_926_323,
        sha256: "e1765c556f141dae06c9a438c2c9af1fb6bc44ed4420327783ffc3fef87120d6",
        parts: &[],
    },
];

/// The ONNX files' folder when none is given: `<models>/onnx`.
pub fn onnx_dir(models: &Path) -> PathBuf {
    models.join("onnx")
}

/// Everything the ONNX Runtime engine reads, each with the folder it goes
/// in: [`ORT_MODELS`] in `models`, [`ONNX_FILES`] in `onnx`.
pub fn ort_files<'a>(models: &'a Path, onnx: &'a Path) -> Vec<(&'a Path, &'static ReleaseFile)> {
    let models = ORT_MODELS.iter().map(|file| (models, file));
    models.chain(ONNX_FILES.iter().map(|file| (onnx, file))).collect()
}

/// Those of [`ort_files`] not there whole yet (by size alone; a fetch
/// checks them).
pub fn missing_ort<'a>(models: &'a Path, onnx: &'a Path) -> Vec<(&'a Path, &'static ReleaseFile)> {
    let whole = |dir: &Path, file: &ReleaseFile| fs::metadata(dir.join(file.name)).is_ok_and(|m| m.len() == file.bytes);
    ort_files(models, onnx).into_iter().filter(|&(dir, file)| !whole(dir, file)).collect()
}

/// [`fetch`] for the ONNX Runtime engine: makes `models` and `onnx` hold
/// its seven files ([`ort_files`]) whole and matching their pins, from
/// [`RELEASE`]. A split file's parts come down in order into one file,
/// hashed as they arrive, renamed in only if whole and matching; a fetch cut
/// off, in a part or between two, resumes where it stopped. With a GitHub
/// token in `ZYME_LITE_GITHUB_TOKEN` the release is read the way a private
/// repository needs (`release.rs`); without, the public way.
pub fn fetch_ort(models: &Path, onnx: &Path, progress: impl FnMut(&Progress)) -> Result<(), Error> {
    fetch_release(&ort_files(models, onnx), &mut [Source::github(RELEASE)], progress)
}

/// Fetches `files` into their folders from `sources`, each asset from the
/// first source that has it.
pub(crate) fn fetch_release(
    files: &[(&Path, &'static ReleaseFile)],
    sources: &mut [Source],
    progress: impl FnMut(&Progress),
) -> Result<(), Error> {
    fetch_release_until(files, sources, &NEVER, progress)
}

/// [`fetch_release`], stopped soon after `stop` is raised.
fn fetch_release_until(
    files: &[(&Path, &'static ReleaseFile)],
    sources: &mut [Source],
    stop: &AtomicBool,
    mut progress: impl FnMut(&Progress),
) -> Result<(), Error> {
    let total = files.iter().map(|(_, file)| file.bytes).sum();
    let mut done = 0;
    for &(dir, file) in files {
        fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        let mut ledger = Ledger::read(dir);
        let path = dir.join(file.name);
        let (name, bytes) = (file.name, file.bytes);
        if !(ledger.vouches(&path, name, file.sha256) || hash_matches(&path, bytes, file.sha256)?) {
            let mut open = |piece: &Piece<'_>, from: u64| {
                let mut last = Failed::new("", "no source to fetch it from".to_owned(), Why::Other);
                for source in sources.iter_mut() {
                    match source.open(piece.asset, from) {
                        Ok(opened) => return Ok(opened),
                        Err(failed) => last = failed,
                    }
                }
                Err(last)
            };
            download(dir, &file.pinned(), &file.pieces(), &mut open, stop, &mut |file_done| {
                progress(&Progress { name, bytes, file_done, done: done + file_done, total });
            })?;
        }
        ledger.record(&path, name, file.sha256);
        ledger.write(dir);
        done += bytes;
        progress(&Progress { name, bytes, file_done: bytes, done, total });
    }
    Ok(())
}

/// Checks the ONNX files in `dir` (the fetched ones, or a folder given with
/// `--onnx`): each must be there and match its pin, hashed once, then
/// vouched for by the folder's own `verified.json`, as the weights are.
pub fn verify_onnx(dir: &Path) -> Result<(), Error> {
    for file in &ONNX_FILES {
        if !dir.join(file.name).is_file() {
            return Err(Error::Engine(format!(
                "{} isn't in {}: fetch the ONNX Runtime engine's files first (zyme-lite --fetch --engine ort), \
                 or give the folder they are in with --onnx",
                file.name,
                dir.display()
            )));
        }
    }
    let pinned: Vec<(&str, &str)> = ONNX_FILES.iter().map(|file| (file.name, file.sha256)).collect();
    check_pinned(dir, &pinned)
}

/// What an engine's files on disk come to, before anything is fetched: the
/// app's first-open check ([404]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OnDisk {
    /// Files not there, or not their full size yet (a fetch cut off).
    pub missing: Vec<&'static str>,
    /// Files there at their full size that aren't the ones pinned: never
    /// run, fetched again.
    pub mismatched: Vec<&'static str>,
    /// What a fetch would bring down, in bytes.
    pub to_fetch: u64,
    /// Everything the engine reads, in bytes.
    pub total: u64,
}

impl OnDisk {
    /// Every file there and matching its pin: no prompt, no fetch.
    pub fn ready(&self) -> bool {
        self.missing.is_empty() && self.mismatched.is_empty()
    }
}

/// Checks what `backend` reads with the library's own verification (as
/// [`verify_files`] and [`verify_onnx`] check): each file there whole and
/// matching its pin, hashed once and then vouched for by `verified.json`.
/// Downloads nothing. The first time, hashing 4 GB takes some seconds, so
/// it belongs off a window's thread. `onnx` is the ONNX files' folder
/// (`None`: [`onnx_dir`]).
pub fn check(backend: Backend, models: &Path, onnx: Option<&Path>) -> Result<OnDisk, Error> {
    let onnx = onnx.map_or_else(|| onnx_dir(models), Path::to_owned);
    let files: Vec<(&Path, &'static str, u64, &'static str)> = match backend {
        Backend::Candle => FILES.iter().map(|file| (models, file.name, file.bytes, file.sha256)).collect(),
        Backend::Ort => {
            ort_files(models, &onnx).into_iter().map(|(dir, file)| (dir, file.name, file.bytes, file.sha256)).collect()
        }
    };
    check_files(&files)
}

/// [`check`] over `(folder, name, bytes, sha256)`s.
fn check_files(files: &[(&Path, &'static str, u64, &'static str)]) -> Result<OnDisk, Error> {
    let mut found = OnDisk::default();
    let mut ledgers: HashMap<&Path, (Ledger, bool)> = HashMap::new();
    for &(dir, name, bytes, sha256) in files {
        found.total += bytes;
        let path = dir.join(name);
        if !fs::metadata(&path).is_ok_and(|meta| meta.is_file() && meta.len() == bytes) {
            found.missing.push(name);
            found.to_fetch += bytes;
            continue;
        }
        let (ledger, changed) = ledgers.entry(dir).or_insert_with(|| (Ledger::read(dir), false));
        if ledger.vouches(&path, name, sha256) {
            continue;
        }
        if sha256_of(&path).map_err(|e| Error::io(&path, e))? == sha256 {
            ledger.record(&path, name, sha256);
            *changed = true;
        } else {
            found.mismatched.push(name);
            found.to_fetch += bytes;
        }
    }
    for (dir, (ledger, changed)) in ledgers {
        if changed {
            ledger.write(dir);
        }
    }
    Ok(found)
}

/// Fetches what `backend` lacks, as [`fetch`] (candle, from Hugging Face)
/// or [`fetch_ort`] (ONNX Runtime, from the release) do, stopped with
/// [`Error::Stopped`] soon after `stop` is raised (within a megabyte). What
/// came down is kept, and a finished file is never fetched twice. The app's
/// download ([404]).
pub fn fetch_engine(
    backend: Backend,
    models: &Path,
    onnx: Option<&Path>,
    stop: &AtomicBool,
    progress: impl FnMut(&Progress),
) -> Result<(), Error> {
    match backend {
        Backend::Candle => fetch_files_until(models, &FILES.iter().collect::<Vec<_>>(), stop, progress),
        Backend::Ort => {
            let onnx = onnx.map_or_else(|| onnx_dir(models), Path::to_owned);
            fetch_release_until(&ort_files(models, &onnx), &mut [Source::github(RELEASE)], stop, progress)
        }
    }
}

/// Takes both engines' files out of `models` and its `onnx` folder (`None`:
/// [`onnx_dir`]), each by its own name, with its part-file and the folder's
/// `verified.json`. Nothing else in either folder is touched, and a folder
/// is taken away only when that leaves it empty. Returns the bytes freed.
/// The app's Remove ([404]).
pub fn remove(models: &Path, onnx: Option<&Path>) -> Result<u64, Error> {
    let onnx = onnx.map_or_else(|| onnx_dir(models), Path::to_owned);
    let names = |files: &mut dyn Iterator<Item = &'static str>| -> Vec<String> {
        files.flat_map(|name| [name.to_owned(), format!(".{name}.part")]).chain([LEDGER.to_owned()]).collect()
    };
    let in_models = names(&mut FILES.iter().map(|file| file.name));
    let in_onnx = names(&mut ONNX_FILES.iter().map(|file| file.name));
    let mut freed = 0;
    for (dir, names) in [(onnx.as_path(), in_onnx), (models, in_models)] {
        for name in names {
            let path = dir.join(name);
            match fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_file() => {
                    fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
                    freed += meta.len();
                }
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(Error::io(&path, e)),
            }
        }
        // Only if empty: anything else put there stays, and the folder with it.
        let _ = fs::remove_dir(dir);
    }
    Ok(freed)
}

/// Whether the file at `path` is there, `bytes` long, and hashes to `sha256`.
fn hash_matches(path: &Path, bytes: u64, sha256: &str) -> Result<bool, Error> {
    match fs::metadata(path) {
        Ok(meta) if meta.len() == bytes => Ok(sha256_of(path).map_err(|e| Error::io(path, e))? == sha256),
        _ => Ok(false),
    }
}

/// A file as pinned: its name, size and SHA-256.
struct Pinned<'a> {
    name: &'a str,
    bytes: u64,
    sha256: &'a str,
}

/// One asset (or address) a file comes down as, at its offset in the file;
/// a file not split is one piece, the whole.
#[derive(Debug, Clone, Copy)]
struct Piece<'a> {
    asset: &'a str,
    offset: u64,
    bytes: u64,
    sha256: &'a str,
}

/// Asks for a piece's bytes from an offset into it: the bytes, or the
/// address asked and why not.
type Open<'a> = dyn FnMut(&Piece<'_>, u64) -> Result<Opened, Failed> + 'a;

/// A GET of a Hugging Face file from byte `from` on.
fn hugging_face(url: &str, from: u64) -> Result<Opened, Failed> {
    let request = ureq::get(url);
    let request = if from > 0 { request.header("Range", format!("bytes={from}-")) } else { request };
    let response = request.call().map_err(|e| Failed::new(url, e.to_string(), crate::release::classify(&e)))?;
    let partial = response.status().as_u16() == 206;
    Ok(Opened { url: url.to_owned(), partial, body: Box::new(response.into_body().into_reader()) })
}

/// Downloads `file` into `dir` as `pieces`, in order, into one part-file
/// (`.<name>.part`), resuming it where it ends, hashing as it goes; renamed
/// in only if whole and matching. A piece already on disk is hashed again
/// (no network), a piece cut off is asked for from where it stopped, and a
/// piece that doesn't match its own pin is cut off the part-file, so the
/// next fetch asks for that piece again and keeps those before it.
fn download(
    dir: &Path,
    file: &Pinned<'_>,
    pieces: &[Piece<'_>],
    open: &mut Open<'_>,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<(), Error> {
    let part = dir.join(format!(".{}.part", file.name));
    let on_part = |e: io::Error| Error::io(&part, e);
    let mut out = OpenOptions::new().create(true).append(true).open(&part).map_err(on_part)?;
    let mut have = out.metadata().map_err(on_part)?.len();
    if have > file.bytes {
        out.set_len(0).map_err(on_part)?;
        have = 0;
    }
    let mut whole = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    for piece in pieces {
        let failed = |url: String, reason: String| Error::Download { file: piece.asset.to_owned(), url, reason };
        let end = piece.offset + piece.bytes;
        let before = whole.clone();
        // A split file's part has its own hash too; a whole file's is the end's.
        let split = piece.bytes != file.bytes;
        let mut own = Sha256::new();
        let mut present = have.min(end).saturating_sub(piece.offset);
        hash_span(&part, piece.offset, present, &mut whole, &mut own).map_err(on_part)?;
        let restart = |out: &mut File, whole: &mut Sha256, own: &mut Sha256| {
            out.set_len(piece.offset).map_err(on_part)?;
            (*whole, *own) = (before.clone(), Sha256::new());
            Ok::<_, Error>(())
        };
        if present == piece.bytes {
            if !split || hex(&own.clone().finalize()) == piece.sha256 {
                continue;
            }
            restart(&mut out, &mut whole, &mut own)?;
            (have, present) = (piece.offset, 0);
        }
        let opened = open(piece, present).map_err(|failed| {
            let (file, url, reason) = (piece.asset.to_owned(), failed.url, failed.reason);
            match failed.why {
                Why::Refused => Error::Refused { file, url, reason },
                Why::Unreachable => Error::Unreachable { file, url, reason },
                Why::Other => Error::Download { file, url, reason },
            }
        })?;
        // 206: the rest of the piece. Anything else: the whole piece again.
        if present > 0 && !opened.partial {
            restart(&mut out, &mut whole, &mut own)?;
            have = piece.offset;
        }
        let (url, mut body) = (opened.url, opened.body);
        let mut reported = have;
        progress(have);
        loop {
            if stop.load(Ordering::Relaxed) {
                // Kept as it is, so the next fetch resumes it.
                out.sync_all().map_err(on_part)?;
                return Err(Error::Stopped);
            }
            // Cut off mid-file: the network went, or the host stopped answering.
            let read = body.read(&mut buffer).map_err(|e| Error::Unreachable {
                file: piece.asset.to_owned(),
                url: url.clone(),
                reason: e.to_string(),
            })?;
            if read == 0 {
                break;
            }
            // Anything longer than the piece can't be it: stop rather than
            // fill the disk.
            if have + read as u64 > end {
                restart(&mut out, &mut whole, &mut own)?;
                let reason = format!("it is larger than the {} bytes expected", piece.bytes);
                return Err(failed(url.clone(), reason));
            }
            have += read as u64;
            whole.update(&buffer[..read]);
            own.update(&buffer[..read]);
            out.write_all(&buffer[..read]).map_err(on_part)?;
            if have - reported >= 1 << 20 {
                reported = have;
                progress(have);
            }
        }
        out.sync_all().map_err(on_part)?;
        progress(have);
        if have != end {
            // Kept, so the next fetch resumes it.
            let reason =
                format!("it stopped at {} of {} bytes; fetch again to resume", have - piece.offset, piece.bytes);
            return Err(failed(url.clone(), reason));
        }
        if split {
            let found = hex(&own.finalize());
            if found != piece.sha256 {
                out.set_len(piece.offset).map_err(on_part)?;
                let file = format!("{} (part of {})", piece.asset, file.name);
                return Err(Error::Checksum { file, expected: piece.sha256.to_owned(), found });
            }
        }
    }
    drop(out);
    let found = hex(&whole.finalize());
    if have != file.bytes || found != file.sha256 {
        let _ = fs::remove_file(&part);
        return Err(Error::Checksum { file: file.name.to_owned(), expected: file.sha256.to_owned(), found });
    }
    let path = dir.join(file.name);
    fs::rename(&part, &path).map_err(|e| Error::io(&path, e))
}

/// Feeds `len` bytes of the file at `path`, from `offset`, to both hashers.
fn hash_span(path: &Path, offset: u64, len: u64, whole: &mut Sha256, own: &mut Sha256) -> io::Result<()> {
    if len == 0 {
        return Ok(());
    }
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut reader = BufReader::with_capacity(1 << 20, file.take(len));
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            return Ok(());
        }
        whole.update(chunk);
        own.update(chunk);
        let read = chunk.len();
        reader.consume(read);
    }
}

/// `verified.json`: each file checked, with the size and modification time
/// it had then.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
struct Ledger {
    files: HashMap<String, Stamp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    bytes: u64,
    modified_ns: u128,
    #[serde(default)]
    sha256_prefix: u64,
}

const LEDGER: &str = "verified.json";

impl Ledger {
    fn read(dir: &Path) -> Ledger {
        fs::read(dir.join(LEDGER)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    fn write(&self, dir: &Path) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            // A ledger that can't be written only means hashing again.
            let _ = zyme_io::write_whole(&dir.join(LEDGER), &bytes);
        }
    }

    /// Whether the file `name` at `path` was checked against `sha256` and
    /// hasn't changed since.
    fn vouches(&self, path: &Path, name: &str, sha256: &str) -> bool {
        stamp(path, sha256).is_some_and(|now| self.files.get(name) == Some(&now))
    }

    fn record(&mut self, path: &Path, name: &str, sha256: &str) {
        if let Some(now) = stamp(path, sha256) {
            self.files.insert(name.to_owned(), now);
        }
    }
}

/// The file at `path` as the ledger notes it; the hash's first 16 digits
/// tie the entry to the pin it was checked against.
fn stamp(path: &Path, sha256: &str) -> Option<Stamp> {
    let meta = fs::metadata(path).ok()?;
    let modified_ns = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    let sha256_prefix = u64::from_str_radix(sha256.get(..16)?, 16).ok()?;
    Some(Stamp { bytes: meta.len(), modified_ns, sha256_prefix })
}

fn hash_into(path: &Path, hasher: &mut Sha256) -> io::Result<()> {
    io::copy(&mut BufReader::with_capacity(1 << 20, File::open(path)?), hasher).map(drop)
}

/// The SHA-256 of the file at `path`, in lowercase hex.
pub(crate) fn sha256_of(path: &Path) -> io::Result<String> {
    let mut hasher = Sha256::new();
    hash_into(path, &mut hasher)?;
    Ok(hex(&hasher.finalize()))
}

/// Bytes in lowercase hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-lite-models-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    #[test]
    fn hashes_as_sha256() {
        let dir = scratch("hash");
        let path = dir.join("abc");
        fs::write(&path, b"abc").expect("file");
        assert_eq!(
            sha256_of(&path).expect("hashed"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_pins_are_whole() {
        for file in &FILES {
            assert_eq!(file.sha256.len(), 64, "{}", file.name);
            assert!(file.sha256.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()));
            assert_eq!(file.revision.len(), 40, "{}", file.name);
            assert!(file.url().starts_with("https://huggingface.co/"));
        }
        assert_eq!(total_bytes(), 4_411_076_119);
        let names: std::collections::HashSet<&str> = FILES.iter().map(|file| file.name).collect();
        assert_eq!(names.len(), FILES.len(), "each file its own name");
    }

    #[test]
    fn an_empty_folder_misses_everything_and_fails_its_check() {
        let dir = scratch("empty");
        assert_eq!(missing(&dir).len(), FILES.len());
        assert!(matches!(verify(&dir), Err(Error::Missing { .. })));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_wrong_file_fails_its_hash_and_isnt_vouched_for() {
        let dir = scratch("wrong");
        for file in &FILES {
            fs::write(dir.join(file.name), b"not the weights").expect("file");
        }
        assert!(matches!(verify(&dir), Err(Error::Checksum { .. })));
        let ledger = Ledger::read(&dir);
        assert!(ledger.files.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn onnx_runtime_reads_only_the_text_encoder_and_tokenizer_from_here() {
        assert_eq!(needed(Backend::Candle).len(), FILES.len());
        let names: Vec<&str> = needed(Backend::Ort).iter().map(|file| file.name).collect();
        assert_eq!(names, ["text_encoder.safetensors", "vocab.json", "merges.txt"]);
        let dir = scratch("subset");
        // The tokenizer's two files, the right size but wrong: caught, though
        // the UNet isn't there at all.
        assert!(matches!(verify_files(&dir, &needed(Backend::Ort)), Err(Error::Missing { .. })));
        for file in needed(Backend::Ort) {
            fs::write(dir.join(file.name), b"not it").expect("file");
        }
        assert!(matches!(verify_files(&dir, &needed(Backend::Ort)), Err(Error::Checksum { .. })));
        assert_eq!(missing_of(&dir, &needed(Backend::Ort)).len(), 3, "by size, none whole");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_onnx_files_must_be_there_and_match_their_pins() {
        let dir = scratch("onnx");
        assert!(matches!(verify_onnx(&dir), Err(Error::Engine(_))));
        for file in &ONNX_FILES {
            fs::write(dir.join(file.name), b"graph").expect("file");
        }
        // A folder given with --onnx is held to the same pins.
        assert!(matches!(verify_onnx(&dir), Err(Error::Checksum { .. })));
        assert!(Ledger::read(&dir).files.is_empty());
        assert_eq!(onnx_dir(Path::new("/m")), Path::new("/m/onnx"));
        let _ = fs::remove_dir_all(&dir);
    }

    fn is_pin(sha256: &str) -> bool {
        sha256.len() == 64 && sha256.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    }

    #[test]
    fn the_release_pins_are_whole() {
        assert_eq!(RELEASE.tag, "zyme-os-20261125-zyme-lite-fetch");
        let (models, onnx) = (Path::new("/m"), Path::new("/m/onnx"));
        let files = ort_files(models, onnx);
        assert_eq!(files.len(), 7);
        // The three from the models folder are FILES' own, as needed() lists them.
        let from_models: Vec<&str> = files.iter().filter(|(dir, _)| *dir == models).map(|(_, f)| f.name).collect();
        let needed_names: Vec<&str> = needed(Backend::Ort).iter().map(|file| file.name).collect();
        assert_eq!(from_models, needed_names);
        for (file, pinned) in ORT_MODELS.iter().zip(needed(Backend::Ort)) {
            assert_eq!((file.bytes, file.sha256, file.parts.len()), (pinned.bytes, pinned.sha256, 0));
        }
        let mut assets = std::collections::HashSet::new();
        for (_, file) in &files {
            assert!(is_pin(file.sha256), "{}", file.name);
            for piece in file.pieces() {
                assert!(is_pin(piece.sha256) && piece.bytes < 2 << 30, "{}", piece.asset);
                assert!(assets.insert(piece.asset), "{} twice", piece.asset);
            }
            if !file.parts.is_empty() {
                assert_eq!(file.parts.iter().map(|part| part.bytes).sum::<u64>(), file.bytes, "{}", file.name);
            }
        }
        // The measured export's and [410]'s bundle's, as manifest.json has them.
        let data = &ONNX_FILES[2];
        assert_eq!(data.name, "unet.onnx.data");
        assert_eq!(data.pieces()[1].offset, 1_719_664_640);
        assert_eq!(files.iter().map(|(_, file)| file.bytes).sum::<u64>(), 4_074_047_154);
    }

    // The fetch from a release, against a server on 127.0.0.1.

    use crate::release::GitHub;
    use crate::test_server::{Reply, Seen, Server};
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    fn leak(text: String) -> &'static str {
        Box::leak(text.into_boxed_str())
    }

    fn sha(bytes: &[u8]) -> &'static str {
        leak(hex(&Sha256::digest(bytes)))
    }

    /// `bytes` as a release file called `name`, cut at `cuts` into parts.
    fn release_file(name: &'static str, bytes: &[u8], cuts: &[usize]) -> &'static ReleaseFile {
        let mut edges = vec![0];
        edges.extend_from_slice(cuts);
        edges.push(bytes.len());
        let parts: Vec<Part> = if cuts.is_empty() {
            Vec::new()
        } else {
            edges
                .windows(2)
                .enumerate()
                .map(|(i, edge)| Part {
                    name: leak(format!("{name}.{:03}", i + 1)),
                    bytes: (edge[1] - edge[0]) as u64,
                    sha256: sha(&bytes[edge[0]..edge[1]]),
                })
                .collect()
        };
        let parts = Box::leak(parts.into_boxed_slice());
        Box::leak(Box::new(ReleaseFile { name, bytes: bytes.len() as u64, sha256: sha(bytes), parts }))
    }

    /// A release on a local server: each asset's bytes by name, served at
    /// GitHub's public address; `answer` may answer first instead.
    fn serve(
        assets: Vec<(&'static str, Vec<u8>)>,
        answer: impl Fn(&Seen, &[u8]) -> Option<Reply> + Send + Sync + 'static,
    ) -> Server {
        let assets: HashMap<&str, Vec<u8>> = assets.into_iter().collect();
        Server::start(move |request| {
            let name = request.path.strip_prefix("/o/r/releases/download/t/").unwrap_or_default();
            match assets.get(name) {
                Some(bytes) => answer(request, bytes).unwrap_or_else(|| Reply::bytes(bytes.to_vec(), request)),
                None => Reply::status(404),
            }
        })
    }

    fn sources(server: &Server) -> [Source; 1] {
        let release = Release { owner: "o", repo: "r", tag: "t" };
        [Source::GitHub(GitHub::new(&server.url(), "http://127.0.0.1:9", release, None))]
    }

    fn content(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i * 7 % 251) as u8).collect()
    }

    /// Each part's bytes, by its asset name.
    fn assets_of(file: &ReleaseFile, bytes: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
        let pieces = file.pieces();
        pieces.iter().map(|p| (p.asset, bytes[p.offset as usize..(p.offset + p.bytes) as usize].to_vec())).collect()
    }

    #[test]
    fn a_split_file_is_joined_into_one_and_checked_whole() {
        let dir = scratch("join");
        let bytes = content(3 << 20);
        let file = release_file("big.data", &bytes, &[1 << 20, 2 << 20]);
        let small = release_file("small.onnx", b"a graph", &[]);
        let mut assets = assets_of(file, &bytes);
        assets.push(("small.onnx", b"a graph".to_vec()));
        let server = serve(assets, |_, _| None);
        let mut lines = Vec::new();
        fetch_release(&[(&dir, file), (&dir, small)], &mut sources(&server), |progress| {
            lines.push(progress.name);
        })
        .expect("fetched");
        assert_eq!(fs::read(dir.join("big.data")).expect("joined"), bytes);
        assert_eq!(fs::read(dir.join("small.onnx")).expect("there"), b"a graph");
        assert!(!dir.join(".big.data.part").exists());
        // Progress names the file, never a part.
        assert!(lines.iter().all(|name| *name == "big.data" || *name == "small.onnx"));
        let asked: Vec<String> = server.requests().into_iter().map(|seen| seen.path).collect();
        assert_eq!(asked.len(), 4, "{asked:?}");
        assert!(asked[0].ends_with("big.data.001") && asked[2].ends_with("big.data.003"), "in order");
        // Fetched again: checked, nothing asked for.
        fetch_release(&[(&dir, file), (&dir, small)], &mut sources(&server), |_| {}).expect("checked");
        assert_eq!(server.requests().len(), 4);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_fetch_cut_off_resumes_across_the_parts() {
        let dir = scratch("resume");
        let bytes = content(5000);
        let file = release_file("w.data", &bytes, &[2000]);
        // The second part is cut off at 700 bytes the first time it's asked for.
        let asked = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&asked);
        let server = serve(assets_of(file, &bytes), move |request, bytes| {
            let first = request.path.ends_with(".002") && counted.fetch_add(1, Ordering::SeqCst) == 0;
            first.then(|| Reply::bytes(bytes.to_vec(), request).cut_at(700))
        });
        let cut = fetch_release(&[(&dir, file)], &mut sources(&server), |_| {});
        // Cut off mid-file: the host stopped answering, said as no network.
        assert!(matches!(cut, Err(Error::Unreachable { .. })), "{cut:?}");
        assert!(!dir.join("w.data").exists());
        assert_eq!(fs::metadata(dir.join(".w.data.part")).expect("kept").len(), 2700);
        fetch_release(&[(&dir, file)], &mut sources(&server), |_| {}).expect("resumed");
        assert_eq!(fs::read(dir.join("w.data")).expect("whole"), bytes);
        let seen = server.requests();
        assert_eq!(seen.len(), 3, "the first part once: {seen:?}");
        assert!(seen[2].path.ends_with(".002") && seen[2].range.as_deref() == Some("bytes=700-"), "{seen:?}");

        // A part-file that ends where a part does: the next part from its start.
        fs::remove_file(dir.join("w.data")).expect("removed");
        fs::write(dir.join(".w.data.part"), &bytes[..2000]).expect("part-file");
        fetch_release(&[(&dir, file)], &mut sources(&server), |_| {}).expect("resumed");
        assert_eq!(fs::read(dir.join("w.data")).expect("whole"), bytes);
        let seen = server.requests();
        assert_eq!(seen.len(), 4);
        assert!(seen[3].path.ends_with(".002") && seen[3].range.is_none(), "{seen:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_corrupted_part_or_asset_is_refused() {
        let dir = scratch("corrupt");
        let bytes = content(4000);
        let file = release_file("w.data", &bytes, &[1500]);
        let single = release_file("one.onnx", &bytes[..900], &[]);
        let mut assets = assets_of(file, &bytes);
        assets.push(("one.onnx", bytes[..900].to_vec()));
        // The second part, and the single asset, served with one byte wrong.
        let server = serve(assets, |request, bytes| {
            let bad = request.path.ends_with(".002") || request.path.ends_with("one.onnx");
            bad.then(|| {
                let mut wrong = bytes.to_vec();
                wrong[10] ^= 1;
                Reply::bytes(wrong, request)
            })
        });
        let Err(Error::Checksum { file: named, .. }) = fetch_release(&[(&dir, file)], &mut sources(&server), |_| {})
        else {
            panic!("not refused")
        };
        assert!(named.contains("w.data.002") && named.contains("part of w.data"), "{named}");
        assert!(!dir.join("w.data").exists());
        // The good part before it is kept, the bad one cut off.
        assert_eq!(fs::metadata(dir.join(".w.data.part")).expect("kept").len(), 1500);
        let refused = fetch_release(&[(&dir, single)], &mut sources(&server), |_| {});
        assert!(matches!(refused, Err(Error::Checksum { .. })), "{refused:?}");
        assert!(!dir.join("one.onnx").exists() && !dir.join(".one.onnx.part").exists());
        // A part-file corrupted on disk is caught before anything is asked.
        let mut wrong = bytes[..1500].to_vec();
        wrong[0] ^= 1;
        fs::write(dir.join(".w.data.part"), &wrong).expect("part-file");
        let before = server.requests().len();
        assert!(fetch_release(&[(&dir, file)], &mut sources(&server), |_| {}).is_err());
        let seen = server.requests();
        assert!(seen[before].path.ends_with(".001") && seen[before].range.is_none(), "asked again: {seen:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_private_release_without_a_login_is_refused_plainly() {
        let dir = scratch("private");
        // GitHub answers 404 to a private repository's assets without a login.
        let server = Server::start(|_| Reply::status(404));
        let file = release_file("one.onnx", b"graph", &[]);
        let Err(e) = fetch_release(&[(&dir, file)], &mut sources(&server), |_| {}) else { panic!("not refused") };
        let said = e.to_string();
        assert!(said.contains(TOKEN_VAR) && said.contains("private") && said.contains("one.onnx"), "{said}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_first_open_check_finds_files_present_missing_and_mismatched() {
        let dir = scratch("check");
        let (a, b, c) = (b"the first".as_slice(), b"the second".as_slice(), b"the third".as_slice());
        let files = [
            (dir.as_path(), "a.onnx", a.len() as u64, sha(a)),
            (dir.as_path(), "b.onnx", b.len() as u64, sha(b)),
            (dir.as_path(), "c.onnx", c.len() as u64, sha(c)),
        ];
        // Nothing there: all missing, and the prompt's size is the whole.
        let empty = check_files(&files).expect("checked");
        assert_eq!((empty.missing.len(), empty.to_fetch, empty.total), (3, 28, 28));
        assert!(!empty.ready());
        // All there and matching (fetched earlier, or placed by hand): ready,
        // and vouched for, so the next check hashes nothing.
        for (name, bytes) in [("a.onnx", a), ("b.onnx", b), ("c.onnx", c)] {
            fs::write(dir.join(name), bytes).expect("file");
        }
        let present = check_files(&files).expect("checked");
        assert!(present.ready() && present.to_fetch == 0, "{present:?}");
        assert_eq!(Ledger::read(&dir).files.len(), 3);
        // One the right size but not the file pinned: mismatched, fetched again.
        fs::write(dir.join("b.onnx"), b"the sec0nd").expect("file");
        let mismatched = check_files(&files).expect("checked");
        assert_eq!((mismatched.mismatched.clone(), mismatched.to_fetch), (vec!["b.onnx"], 10));
        assert!(!mismatched.ready());
        // One short (a fetch cut off): missing.
        fs::write(dir.join("c.onnx"), b"the").expect("file");
        assert_eq!(check_files(&files).expect("checked").missing, ["c.onnx"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remove_takes_only_lites_own_files() {
        let dir = scratch("remove");
        let onnx = onnx_dir(&dir);
        fs::create_dir_all(&onnx).expect("onnx folder");
        fs::write(dir.join(FILES[0].name), b"weights").expect("file");
        fs::write(dir.join(format!(".{}.part", FILES[1].name)), b"half").expect("file");
        fs::write(dir.join(LEDGER), b"{}").expect("file");
        fs::write(onnx.join(ONNX_FILES[0].name), b"graph").expect("file");
        fs::write(dir.join("mine.txt"), b"not Lite's").expect("file");
        assert_eq!(remove(&dir, None).expect("removed"), 7 + 4 + 2 + 5);
        assert!(!onnx.exists(), "left empty, so gone");
        assert!(dir.join("mine.txt").exists(), "kept, and the folder with it");
        assert!(!dir.join(FILES[0].name).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_refused_release_is_a_refusal_and_no_network_is_unreachable() {
        let dir = scratch("kinds");
        let file = release_file("one.onnx", b"graph", &[]);
        let server = Server::start(|_| Reply::status(404));
        let refused = fetch_release(&[(&dir, file)], &mut sources(&server), |_| {});
        assert!(matches!(refused, Err(Error::Refused { .. })), "{refused:?}");
        // Nothing listens on port 9 of 127.0.0.1: no answer at all.
        let release = Release { owner: "o", repo: "r", tag: "t" };
        let mut nowhere = [Source::GitHub(GitHub::new("http://127.0.0.1:9", "http://127.0.0.1:9", release, None))];
        let offline = fetch_release(&[(&dir, file)], &mut nowhere, |_| {});
        assert!(matches!(offline, Err(Error::Unreachable { .. })), "{offline:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stopped_fetch_keeps_what_came_down() {
        let dir = scratch("stop");
        let bytes = content(3 << 20);
        let file = release_file("w.data", &bytes, &[]);
        let server = serve(assets_of(file, &bytes), |_, _| None);
        let stop = AtomicBool::new(false);
        let stopped = fetch_release_until(&[(&dir, file)], &mut sources(&server), &stop, |progress| {
            if progress.file_done >= 1 << 20 {
                stop.store(true, Ordering::Relaxed);
            }
        });
        assert!(matches!(stopped, Err(Error::Stopped)), "{stopped:?}");
        let kept = fs::metadata(dir.join(".w.data.part")).expect("kept").len();
        assert!(kept >= 1 << 20 && kept < bytes.len() as u64, "{kept}");
        fetch_release(&[(&dir, file)], &mut sources(&server), |_| {}).expect("resumed");
        assert_eq!(fs::read(dir.join("w.data")).expect("whole"), bytes);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_ledger_vouches_only_for_the_file_as_it_was() {
        let dir = scratch("ledger");
        let file = &FILES[3];
        let path = dir.join(file.name);
        fs::write(&path, b"checked").expect("file");
        let mut ledger = Ledger::default();
        ledger.record(&path, file.name, file.sha256);
        ledger.write(&dir);
        assert!(Ledger::read(&dir).vouches(&path, file.name, file.sha256));
        // Another size: not vouched for.
        fs::write(&path, b"changed since").expect("file");
        assert!(!Ledger::read(&dir).vouches(&path, file.name, file.sha256));
        // Nor against another pin.
        assert!(!Ledger::read(&dir).vouches(&path, file.name, FILES[4].sha256));
        let _ = fs::remove_dir_all(&dir);
    }
}
