//! `zyme-matte`: cuts the subject out of pictures. With no arguments it
//! opens Matte's window (`window`, `apps/matte.md`): pictures in, their
//! cut-outs reviewed in a grid, the kept ones exported. With `--run` it's
//! headless, and never starts the window's toolkit:
//!
//! ```text
//! zyme-matte --run <file|folder|-> [--out <folder> | --library <name>] [--mask] [--no-trim]
//! ```
//!
//! Every picture (PNG, JPEG, WebP, or a `.zyme` piece, flattened) is written
//! as a PNG with alpha, trimmed to its subject, into `--out`, a cutout
//! library (`--library`, `~/Zyme/cutouts/<name>`), or Matte's output folder
//! in `io.json` (`matte`, `~/Zyme/Matte`). Each part's source is
//! recorded in that folder's `.zyme-library.json` (`derived`), so Files'
//! lineage leads back to the picture it was cut from. `--run -` reads the
//! files and folders from stdin, one a line. Each file written is printed
//! on its own line; everything else goes to stderr. Exits 0 if every
//! picture was cut out (or had no subject), 1 if any failed, 2 on a usage
//! error.
//!
//! *One binary for both:* the window's code is linked in but sits idle
//! under `--run`, which only links Qt's libraries, as every app's package
//! already depends on them.

mod review;
mod run;
mod window;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use run::{Done, Options};
use zyme_io::Config;
use zyme_matte::{Matte, Model};

/// Matte's name in the central input/output config.
const SLUG: &str = "matte";

/// Where cutout libraries live, inside `~/Zyme`: one folder each.
const CUTOUTS: &str = "cutouts";

/// What `--run` takes for "the paths on stdin".
const STDIN: &str = "-";

const USAGE: &str = "\
usage: zyme-matte                    open the window
       zyme-matte --run <file|folder|-> [--out <folder> | --library <name>] [--mask] [--no-trim]

Cuts the subject out of every picture (PNG, JPEG, WebP, .zyme) and writes it
as a PNG with alpha, trimmed to the subject, into --out or Matte's output
folder (io.json, \"matte\"; ~/Zyme/Matte). Where each part came from
is recorded in the folder's .zyme-library.json, for Files' lineage.

  --run -           read the files and folders from stdin, one a line
                    (find … | zyme-matte --run -)
  --out <folder>    write here instead
  --library <name>  write into the cutout library ~/Zyme/cutouts/<name>
                    (made if missing); --out wins if both are given
  --mask            also write the greyscale mask, <name>-mask.png
  --no-trim         keep each cut-out the picture's full size";

/// The command line as asked: `None` for `--help`.
fn parse(args: impl IntoIterator<Item = String>) -> Result<Option<Options>, String> {
    let mut args = args.into_iter();
    let (mut from, mut out, mut library, mut mask, mut trim) = (None, None, None, false, true);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--run" => from = Some(PathBuf::from(args.next().ok_or("--run needs a file, a folder or -")?)),
            "--out" => out = Some(PathBuf::from(args.next().ok_or("--out needs a folder")?)),
            "--library" => library = Some(args.next().ok_or("--library needs a name")?),
            "--mask" => mask = true,
            "--no-trim" => trim = false,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let from = from.ok_or("nothing to run on: give --run <file|folder|->")?;
    if let Some(name) = &library {
        library_folder(Path::new(""), name)?;
    }
    Ok(Some(Options { from, out, library, mask, trim }))
}

/// The cutout library `name` inside `zyme` (`~/Zyme`): `cutouts/<name>`. A
/// name is one folder's name, never a path.
fn library_folder(zyme: &Path, name: &str) -> Result<PathBuf, String> {
    let plain = !name.trim().is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\'])
        && Path::new(name).components().count() == 1;
    if !plain {
        return Err(format!("--library takes a name, not a path: {name:?}"));
    }
    Ok(zyme.join(CUTOUTS).join(name))
}

/// Where a run writes when it's told: `--out`, else the library in `zyme`
/// (`~/Zyme`). `None` when neither was given: Matte's `io.json` output.
fn chosen(options: &Options, zyme: Option<&Path>) -> Result<Option<PathBuf>, String> {
    if let Some(out) = &options.out {
        return Ok(Some(out.clone()));
    }
    let Some(name) = &options.library else { return Ok(None) };
    let zyme = zyme.ok_or("no home folder for the library: give --out <folder>")?;
    library_folder(zyme, name).map(Some)
}

/// The output folder: `--out`, the `--library`, or Matte's in `io.json`.
/// Joining adds its entry (with an input, for Relay to feed) the first
/// time, as every app does on start.
fn output(options: &Options) -> Result<PathBuf, String> {
    let joined = Config::open().map(|config| config.join(SLUG, true));
    if let Some(out) = chosen(options, zyme_io::home().as_deref())? {
        return Ok(out);
    }
    let (io, error) = joined.ok_or("no home folder for the output: give --out <folder>")?;
    if let Some(e) = error {
        eprintln!("zyme-matte: io.json: {e}");
    }
    Ok(io.folders().output.clone())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return window::run();
    }
    run_headless(args)
}

/// `--run`: the command line, with no window.
fn run_headless(args: Vec<String>) -> ExitCode {
    let options = match parse(args) {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("zyme-matte: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let out = match output(&options) {
        Ok(out) => out,
        Err(e) => {
            eprintln!("zyme-matte: {e}");
            return ExitCode::from(2);
        }
    };
    // Every app's output is left out of a folder walked, as an input's draw.
    let skip = Config::open().map(|config| config.skipped()).unwrap_or_default();
    let mut failed = 0;
    let inputs = if options.from == Path::new(STDIN) {
        // Each line a file or a folder: one that's neither is a failure of
        // that line, not of the command.
        let listed = match run::listed(std::io::stdin().lock()) {
            Ok(listed) => listed,
            Err(e) => {
                eprintln!("zyme-matte: can't read stdin: {e}");
                return ExitCode::from(2);
            }
        };
        let mut inputs = Vec::new();
        for path in &listed {
            match run::inputs(path, &out, &skip) {
                Ok(found) => inputs.extend(found),
                Err(e) => {
                    eprintln!("zyme-matte: {e}");
                    failed += 1;
                }
            }
        }
        inputs
    } else {
        match run::inputs(&options.from, &out, &skip) {
            Ok(inputs) => inputs,
            Err(e) => {
                eprintln!("zyme-matte: {e}");
                return ExitCode::from(2);
            }
        }
    };
    if inputs.is_empty() {
        let from =
            if options.from == Path::new(STDIN) { "stdin".to_owned() } else { options.from.display().to_string() };
        eprintln!("zyme-matte: no pictures in {from}");
        return if failed > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS };
    }
    let matte = match Matte::open(Model::default(), |notice| eprintln!("zyme-matte: {notice}")) {
        Ok(matte) => matte,
        Err(e) => {
            eprintln!("zyme-matte: {e}");
            return ExitCode::FAILURE;
        }
    };
    let total = inputs.len() + failed;
    for path in &inputs {
        match run::one(&matte, path, &out, &options, &zyme_io::stamp_now()) {
            Ok(Done::Written(files)) => files.iter().for_each(|file| println!("{}", file.display())),
            Ok(Done::Empty) => eprintln!("zyme-matte: {}: no subject found, nothing written", path.display()),
            Err(e) => {
                eprintln!("zyme-matte: {}: {e}", path.display());
                failed += 1;
            }
        }
    }
    if failed > 0 {
        eprintln!("zyme-matte: {failed} of {total} failed");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
