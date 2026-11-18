//! A headless run: every picture in a file, a folder or stdin blasted and
//! its crops exported, with no window and no Slint started, in Matte's
//! shape (`zyme-matte --run`, Relay's `--run` contract, [50], #84).
//!
//! ```text
//! zyme-shotgun --run <file|folder|-> [--out <folder>] [--count <n>] [--min <%>] [--max <%>]
//!              [--size <512|1024|2048>] [--aim <x%>,<y%>] [--choke <0–1>] [--seed <n>]
//! ```
//!
//! Every flag is one of the window's settings, with its default and its
//! limits: the window's sliders are the contract, so a blast tuned there can
//! be written out here. Each crop's path goes to stdout, one a line, so the
//! next command reads them (`zyme-shotgun --run a.png | zyme-matte --run -`);
//! everything else goes to stderr.

use std::fs;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use zyme_io::Config;

use crate::blast::{self, Aim};
use crate::{SLUG, read};

/// What `--run` takes for "the paths on stdin".
pub const STDIN: &str = "-";

/// The hole sizes' slider range in the window (`Min size %`, `Max size %`).
pub const MIN_SHARE: f32 = 2.0;
pub const MAX_SHARE: f32 = 100.0;

pub const USAGE: &str = "\
usage: zyme-shotgun                    open the window
       zyme-shotgun --run <file|folder|-> [--out <folder>] [--count <n>] [--min <%>] [--max <%>]
                    [--size <512|1024|2048>] [--aim <x%>,<y%>] [--choke <0-1>] [--seed <n>]

Blasts every picture (PNG, JPEG, WebP, .zyme) with square holes and writes
each hole's crop as a PNG into --out or Shotgun's output folder (io.json,
\"shotgun\"; ~/Shotgun), as the window's Export does. Each crop's path is
printed, one a line; where it came from is recorded in the folder's
.zyme-library.json, for Files' lineage. io.json is never changed.

  --run -          read the files and folders from stdin, one a line
                   (find … | zyme-shotgun --run -)
  --out <folder>   write here instead (made if missing)
  --count <n>      holes per picture, 1-64 (12)
  --min <%>        the smallest hole, as a share of the short side, 2-100 (10)
  --max <%>        the largest hole, 2-100 (35)
  --size <px>      each crop's side: 512, 1024 or 2048 (1024)
  --aim <x>,<y>    cluster the holes around a point, in percent of the
                   picture's width and height (50,50 is the middle);
                   without it they scatter over the whole picture
  --choke <0-1>    how tight an aimed blast is, 0 wide to 1 tight (0.5)
  --seed <n>       lay every picture's blast from this seed, so a run can be
                   repeated exactly; without it each picture takes a fresh
                   one, said on stderr";

/// What a run was asked to do.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// A picture, a `.zyme` piece, a folder of them, or `-`.
    pub from: PathBuf,
    /// Where the crops go: `--out`, or Shotgun's `io.json` output.
    pub out: Option<PathBuf>,
    /// The count, the sizes and the choke; `at` is always `None` here, since
    /// a point in pixels is only known per picture (`aim`).
    pub blast: Aim,
    /// `--aim`, in percent of the picture's width and height.
    pub aim: Option<(f32, f32)>,
    /// Each crop's side.
    pub size: u32,
    /// `--seed`: every picture's blast from it, or a fresh one each.
    pub seed: Option<u64>,
}

impl Options {
    /// The aim for a picture `width` × `height`: `--aim`'s point in its
    /// pixels.
    pub fn aim(&self, width: u32, height: u32) -> Aim {
        let at = self.aim.map(|(x, y)| (x / 100.0 * width as f32, y / 100.0 * height as f32));
        Aim { at, ..self.blast }
    }
}

/// The command line as asked: `None` for `--help`. A value outside the
/// window's limits is a usage error, not quietly held to them.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Option<Options>, String> {
    let mut args = args.into_iter();
    let mut from = None;
    let mut options =
        Options { from: PathBuf::new(), out: None, blast: Aim::default(), aim: None, size: blast::SIZE, seed: None };
    while let Some(arg) = args.next() {
        let mut value = |what: &str| args.next().ok_or_else(|| format!("{arg} needs {what}"));
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--run" => from = Some(PathBuf::from(value("a file, a folder or -")?)),
            "--out" => options.out = Some(PathBuf::from(value("a folder")?)),
            "--count" => options.blast.count = within(&arg, &value("a number")?, 1, blast::MAX_COUNT)?,
            "--min" => options.blast.min_size = share(&arg, &value("a share")?)?,
            "--max" => options.blast.max_size = share(&arg, &value("a share")?)?,
            "--size" => {
                let given = value("512, 1024 or 2048")?;
                options.size = given
                    .parse()
                    .ok()
                    .filter(|size| blast::SIZES.contains(size))
                    .ok_or_else(|| format!("--size is 512, 1024 or 2048, not {given:?}"))?;
            }
            "--choke" => options.blast.choke = fraction(&arg, &value("a number from 0 to 1")?, 0.0, 1.0)?,
            "--aim" => {
                let given = value("<x>,<y>")?;
                let (x, y) =
                    given.split_once(',').ok_or_else(|| format!("--aim is <x>,<y> in percent, not {given:?}"))?;
                options.aim = Some((fraction(&arg, x, 0.0, 100.0)?, fraction(&arg, y, 0.0, 100.0)?));
            }
            "--seed" => {
                let given = value("a number")?;
                options.seed = Some(given.parse().map_err(|_| format!("--seed takes a whole number, not {given:?}"))?);
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    options.from = from.ok_or("nothing to run on: give --run <file|folder|->")?;
    Ok(Some(options))
}

/// A whole number from `low` to `high`.
fn within(flag: &str, given: &str, low: u32, high: u32) -> Result<u32, String> {
    given
        .trim()
        .parse()
        .ok()
        .filter(|n| (low..=high).contains(n))
        .ok_or_else(|| format!("{flag} takes a whole number from {low} to {high}, not {given:?}"))
}

/// A hole's share of the short side, in percent, in the sliders' range.
fn share(flag: &str, given: &str) -> Result<f32, String> {
    fraction(flag, given.trim().trim_end_matches('%'), MIN_SHARE, MAX_SHARE)
}

/// A number from `low` to `high`.
fn fraction(flag: &str, given: &str, low: f32, high: f32) -> Result<f32, String> {
    given
        .trim()
        .parse()
        .ok()
        .filter(|n: &f32| (low..=high).contains(n))
        .ok_or_else(|| format!("{flag} takes a number from {low} to {high}, not {given:?}"))
}

/// Where a run writes: `--out`, else Shotgun's output as `io.json` has it,
/// read and never written. No entry yet is the default (`~/Shotgun`, made
/// when the crops are written); an unlinked output is Home, as the window's
/// Export (`AppIo::export_folder`).
pub fn output(out: Option<&Path>, config: Option<&Config>) -> Result<PathBuf, String> {
    if let Some(out) = out {
        return Ok(out.to_owned());
    }
    let config = config.ok_or("no home folder for the output: give --out <folder>")?;
    let entries = config.read().map_err(|e| format!("can't read io.json ({e}): give --out <folder>"))?;
    Ok(match entries.get(SLUG) {
        None => config.default_output(SLUG),
        Some(folders) => match &folders.output {
            Some(output) => output.clone(),
            None => std::env::home_dir().unwrap_or_else(|| config.home().to_owned()),
        },
    })
}

/// The pictures `from` names: itself if it's a picture or a piece, or every
/// picture and piece in it, subfolders included, as an app's input is drawn
/// (`zyme_io::images`, every app's output in `skip` left out), and leaving
/// out anything in `out`, so a run over a folder holding its own output
/// doesn't shoot its crops. As Matte's run walks.
pub fn inputs(from: &Path, out: &Path, skip: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    if zyme_io::is_piece(from) || from.is_file() {
        return Ok(vec![from.to_owned()]);
    }
    if !from.is_dir() {
        return Err(format!("{} isn't a file or a folder", from.display()));
    }
    let out = fs::canonicalize(out).unwrap_or_else(|_| out.to_owned());
    let found = zyme_io::images(from, skip).map_err(|e| format!("can't read {}: {e}", from.display()))?;
    Ok(found
        .into_iter()
        .filter(|path| !fs::canonicalize(path).unwrap_or_else(|_| path.clone()).starts_with(&out))
        .collect())
}

/// `--run -`: the paths read from `lines`, one a line. A line's trailing
/// `\r` is dropped and blank lines skipped; nothing else is trimmed, since
/// a file's name can start or end with a space.
pub fn listed(lines: impl BufRead) -> std::io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for line in lines.lines() {
        let line = line?;
        let line = line.strip_suffix('\r').unwrap_or(&line);
        if !line.trim().is_empty() {
            paths.push(PathBuf::from(line));
        }
    }
    Ok(paths)
}

/// Blasts the picture at `path` from `seed` and writes its crops into `out`
/// at `stamp`, recording each one's source in `out`'s sidecar, as the
/// window's Export (`Job::run`). A record that can't be written is said on
/// stderr, not a failure: the crops are there.
pub fn one(path: &Path, out: &Path, options: &Options, seed: u64, stamp: &str) -> Result<Vec<PathBuf>, String> {
    let pixels = read(path)?;
    let (width, height) = pixels.dimensions();
    if width == 0 || height == 0 {
        return Err("the picture is empty".to_owned());
    }
    let holes = blast::fire(width, height, &options.aim(width, height), seed);
    let name = path.file_stem().map_or_else(|| "shot".to_owned(), |stem| stem.to_string_lossy().into_owned());
    let written = blast::export(&pixels, &holes, options.size, out, &name, stamp)
        .map_err(|e| format!("can't write into {}: {e}", out.display()))?;
    if let Err(e) = blast::record(out, path, &written, &holes) {
        eprintln!("zyme-shotgun: {}: where the crops came from wasn't recorded: {e}", path.display());
    }
    Ok(written)
}

/// The whole run into `out`: the pictures `options.from` names (`stdin`'s
/// lines for `-`), each blasted and exported, every crop handed to `print`.
/// 0 if every picture was blasted, 1 if any failed (the rest still run), 2
/// if `--run`'s own argument, or stdin, can't be read.
pub fn run(options: &Options, out: &Path, skip: &[PathBuf], stdin: impl BufRead, mut print: impl FnMut(&Path)) -> u8 {
    let mut failed = 0;
    let inputs = if options.from == Path::new(STDIN) {
        // Each line a file or a folder: one that's neither is a failure of
        // that line, not of the command.
        let listed = match listed(stdin) {
            Ok(listed) => listed,
            Err(e) => {
                eprintln!("zyme-shotgun: can't read stdin: {e}");
                return 2;
            }
        };
        let mut inputs = Vec::new();
        for path in &listed {
            match self::inputs(path, out, skip) {
                Ok(found) => inputs.extend(found),
                Err(e) => {
                    eprintln!("zyme-shotgun: {e}");
                    failed += 1;
                }
            }
        }
        inputs
    } else {
        match self::inputs(&options.from, out, skip) {
            Ok(inputs) => inputs,
            Err(e) => {
                eprintln!("zyme-shotgun: {e}");
                return 2;
            }
        }
    };
    if inputs.is_empty() {
        let from =
            if options.from == Path::new(STDIN) { "stdin".to_owned() } else { options.from.display().to_string() };
        eprintln!("zyme-shotgun: no pictures in {from}");
        return u8::from(failed > 0);
    }
    let total = inputs.len() + failed;
    let mut rng = fastrand::Rng::new();
    for path in &inputs {
        let seed = options.seed.unwrap_or_else(|| {
            // Said, so a blast that came out well can be repeated.
            let seed = rng.u64(..);
            eprintln!("zyme-shotgun: {}: --seed {seed}", path.display());
            seed
        });
        match one(path, out, options, seed, &zyme_io::stamp_now()) {
            Ok(written) => written.iter().for_each(|file| print(file)),
            Err(e) => {
                eprintln!("zyme-shotgun: {}: {e}", path.display());
                failed += 1;
            }
        }
    }
    if failed > 0 {
        eprintln!("zyme-shotgun: {failed} of {total} failed");
        return 1;
    }
    0
}

/// `--run` and the rest: the command line, with no window.
pub fn headless(args: Vec<String>) -> ExitCode {
    let options = match parse(args) {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("zyme-shotgun: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let config = Config::open();
    let out = match output(options.out.as_deref(), config.as_ref()) {
        Ok(out) => out,
        Err(e) => {
            eprintln!("zyme-shotgun: {e}");
            return ExitCode::from(2);
        }
    };
    // Every app's output is left out of a folder walked, as an input's draw.
    let skip = config.map(|config| config.skipped()).unwrap_or_default();
    ExitCode::from(run(&options, &out, &skip, std::io::stdin().lock(), |file| println!("{}", file.display())))
}
