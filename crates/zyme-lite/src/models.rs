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
//! *Two engines:* candle reads all seven files; ONNX Runtime ([`Backend::Ort`])
//! reads only the text encoder and the tokenizer's two from here ([`needed`]),
//! and its three models from the ONNX files ([`ONNX_FILES`], in [`onnx_dir`]),
//! exported once from these weights.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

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
    /// The file coming down now.
    pub file: &'static ModelFile,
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

/// [`fetch`] for `files` alone (as [`needed`] lists them for an engine).
pub fn fetch_files(dir: &Path, files: &[&'static ModelFile], mut progress: impl FnMut(&Progress)) -> Result<(), Error> {
    fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    let mut ledger = Ledger::read(dir);
    let total = files.iter().map(|file| file.bytes).sum();
    let mut done = 0;
    for &file in files {
        let path = dir.join(file.name);
        if ledger.vouches(&path, file.name, file.sha256) || hash_matches(&path, file)? {
            ledger.record(&path, file.name, file.sha256);
            done += file.bytes;
            progress(&Progress { file, file_done: file.bytes, done, total });
            continue;
        }
        download(file, dir, |file_done| progress(&Progress { file, file_done, done: done + file_done, total }))?;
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

/// One file the ONNX Runtime engine reads: its name in the ONNX folder and
/// its SHA-256, once there is one to pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnnxFile {
    pub name: &'static str,
    /// Lowercase hex; `None` until the export has been run and its files
    /// published at fixed hashes.
    pub sha256: Option<&'static str>,
}

/// The ONNX files, exported once from [`FILES`] (the UNet with the LCM LoRA
/// fused, the VAE's encoder, TAESD's decoder; the UNet's weights in a file
/// beside it, being over the 2 GB a single ONNX file holds). *Not pinned
/// yet:* the export hasn't been run where its output could be kept, so
/// these are `None`, and the files are used as found until the hashes from
/// its `manifest.json` are filled in here.
pub const ONNX_FILES: [OnnxFile; 4] = [
    OnnxFile { name: "vae_encoder.onnx", sha256: None },
    OnnxFile { name: "unet.onnx", sha256: None },
    OnnxFile { name: "unet.onnx.data", sha256: None },
    OnnxFile { name: "taesd_decoder.onnx", sha256: None },
];

/// The ONNX files' folder when none is given: `<models>/onnx`.
pub fn onnx_dir(models: &Path) -> PathBuf {
    models.join("onnx")
}

/// Checks the ONNX files in `dir`: each must be there, and each that is
/// pinned must match its pin (hashed once, then vouched for by the folder's
/// own `verified.json`, as the weights are). Returns the names of those not
/// pinned, which are used as found: nothing is hashed for them, since
/// hashing 3.4 GB on every load only to print it would tell no one anything.
pub fn verify_onnx(dir: &Path) -> Result<Vec<&'static str>, Error> {
    for file in &ONNX_FILES {
        if !dir.join(file.name).is_file() {
            return Err(Error::Engine(format!(
                "{} isn't in {}: the ONNX Runtime engine needs its ONNX files, exported once from the weights \
                 (give their folder with --onnx)",
                file.name,
                dir.display()
            )));
        }
    }
    let pinned: Vec<(&str, &str)> =
        ONNX_FILES.iter().filter_map(|file| file.sha256.map(|sha256| (file.name, sha256))).collect();
    if !pinned.is_empty() {
        check_pinned(dir, &pinned)?;
    }
    Ok(ONNX_FILES.iter().filter(|file| file.sha256.is_none()).map(|file| file.name).collect())
}

/// Whether the file at `path` is there and hashes to `file`'s SHA-256.
fn hash_matches(path: &Path, file: &ModelFile) -> Result<bool, Error> {
    match fs::metadata(path) {
        Ok(meta) if meta.len() == file.bytes => Ok(sha256_of(path).map_err(|e| Error::io(path, e))? == file.sha256),
        _ => Ok(false),
    }
}

/// Downloads `file` into `dir`, resuming a part-file left there, hashing
/// as it goes; renamed in only if whole and matching.
fn download(file: &ModelFile, dir: &Path, mut progress: impl FnMut(u64)) -> Result<(), Error> {
    let url = file.url();
    let failed = |reason: String| Error::Download { file: file.name.to_owned(), url: url.clone(), reason };
    let part = dir.join(format!(".{}.part", file.name));
    let mut have = fs::metadata(&part).map_or(0, |meta| meta.len());
    if have > file.bytes {
        have = 0;
    }
    let request = ureq::get(&url);
    let request = if have > 0 { request.header("Range", format!("bytes={have}-")) } else { request };
    let response = request.call().map_err(|e| failed(e.to_string()))?;
    // 206: the rest, after the part. Anything else: the whole file again.
    let resumed = have > 0 && response.status().as_u16() == 206;
    let mut hasher = Sha256::new();
    let mut out = if resumed {
        hash_into(&part, &mut hasher).map_err(|e| Error::io(&part, e))?;
        OpenOptions::new().append(true).open(&part).map_err(|e| Error::io(&part, e))?
    } else {
        have = 0;
        File::create(&part).map_err(|e| Error::io(&part, e))?
    };
    let mut body = response.into_body().into_reader();
    let mut buffer = vec![0; 1 << 20];
    let mut reported = have;
    progress(have);
    loop {
        let read = body.read(&mut buffer).map_err(|e| failed(e.to_string()))?;
        if read == 0 {
            break;
        }
        have += read as u64;
        // Anything longer than the file can't be it: stop rather than
        // fill the disk.
        if have > file.bytes {
            drop(out);
            let _ = fs::remove_file(&part);
            return Err(failed(format!("it is larger than the {} bytes expected", file.bytes)));
        }
        hasher.update(&buffer[..read]);
        out.write_all(&buffer[..read]).map_err(|e| Error::io(&part, e))?;
        if have - reported >= 1 << 20 {
            reported = have;
            progress(have);
        }
    }
    out.sync_all().map_err(|e| Error::io(&part, e))?;
    drop(out);
    progress(have);
    if have != file.bytes {
        // Kept, so the next fetch resumes it.
        return Err(failed(format!("it stopped at {have} of {} bytes; fetch again to resume", file.bytes)));
    }
    let found = hex(&hasher.finalize());
    if found != file.sha256 {
        let _ = fs::remove_file(&part);
        return Err(Error::Checksum { file: file.name.to_owned(), expected: file.sha256.to_owned(), found });
    }
    let path = dir.join(file.name);
    fs::rename(&part, &path).map_err(|e| Error::io(&path, e))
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
    fn onnx_files_must_be_there_and_unpinned_ones_are_named() {
        let dir = scratch("onnx");
        assert!(matches!(verify_onnx(&dir), Err(Error::Engine(_))));
        for file in &ONNX_FILES {
            fs::write(dir.join(file.name), b"graph").expect("file");
        }
        let unpinned = verify_onnx(&dir).expect("there");
        assert_eq!(unpinned.len(), ONNX_FILES.iter().filter(|file| file.sha256.is_none()).count());
        for file in &ONNX_FILES {
            if let Some(sha256) = file.sha256 {
                assert_eq!(sha256.len(), 64, "{}", file.name);
            }
        }
        // A pinned file that doesn't match is refused.
        let bad = [("unet.onnx", FILES[0].sha256)];
        assert!(matches!(check_pinned(&dir, &bad), Err(Error::Checksum { .. })));
        assert_eq!(onnx_dir(Path::new("/m")), Path::new("/m/onnx"));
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
