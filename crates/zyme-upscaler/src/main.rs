//! `zyme-upscaler`: makes pictures bigger. With no arguments it opens the
//! Upscaler's window (`window`, [408], `apps/upscaler.md`): pictures in,
//! waiting in a grid, upscaled one after another at the Scale, Denoise and
//! Tile size chosen. With `--run` it's headless, and never starts the
//! window's toolkit:
//!
//! ```text
//! zyme-upscaler --run <file|folder|-> [--out <folder>] [--scale 2|4] [--denoise <0..1>] [--tile <px>]
//! ```
//!
//! Every picture (PNG, JPEG, WebP, or a `.zyme` piece, flattened) is written
//! as a PNG 2× or 4× its size into `--out` or the Upscaler's output folder
//! in `io.json` (`upscaler`, `~/Upscaler`), its source recorded in that
//! folder's `.zyme-library.json` (`derived`), as `zyme-matte --run` does.
//! `--run -` reads files and folders from stdin, one a line. Each file
//! written is printed on its own line; everything else goes to stderr.
//! Exits 0 if every picture was upscaled, 1 if any failed, 2 on a usage
//! error. Slint is never started.

mod queue;
mod run;
mod window;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use run::Options;
use zyme_io::Config;
use zyme_upscaler::{Engine, Scale, Upscaler};

/// The Upscaler's name in the central input/output config.
const SLUG: &str = "upscaler";

/// What `--run` takes for "the paths on stdin".
const STDIN: &str = "-";

const USAGE: &str = "\
usage: zyme-upscaler --run <file|folder|-> [--out <folder>] [--scale 2|4] [--denoise <0..1>] [--tile <px>]

Makes every picture (PNG, JPEG, WebP, .zyme) 2× or 4× bigger with Real-ESRGAN's
compact model, on the CPU, and writes it as a PNG into --out or the Upscaler's
output folder (io.json, \"upscaler\"; ~/Upscaler). Where each came from is
recorded in the folder's .zyme-library.json, for Files' lineage.

  --run -            read the files and folders from stdin, one a line
                     (find … | zyme-upscaler --run -)
  --out <folder>     write here instead
  --scale 2|4        how much bigger (2: the model's 4× halved; default 2)
  --denoise <0..1>   0 keeps the noise, 1 removes the most (default 0.5)
  --tile <px>        the side of the tiles a picture is worked in (default
                     from the machine's memory; smaller uses less)
  --threads <n>      threads for one picture (default half the cores, 1 to 8)
  --engine ort|tract the runtime, outright (default ONNX Runtime, or tract
                     when its library isn't installed)";

/// The command line as asked: `None` for `--help`.
fn parse(args: impl IntoIterator<Item = String>) -> Result<Option<Options>, String> {
    let mut args = args.into_iter();
    let mut from = None;
    let mut options = Options::new(PathBuf::new());
    while let Some(arg) = args.next() {
        let mut value = |flag: &str, what: &str| args.next().ok_or(format!("{flag} needs {what}"));
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--run" => from = Some(PathBuf::from(value("--run", "a file, a folder or -")?)),
            "--out" => options.out = Some(PathBuf::from(value("--out", "a folder")?)),
            "--scale" => {
                let text = value("--scale", "2 or 4")?;
                options.scale = Scale::parse(&text).ok_or(format!("--scale is 2 or 4, not {text}"))?;
            }
            "--denoise" => {
                let text = value("--denoise", "a strength from 0 to 1")?;
                options.denoise = text
                    .parse::<f32>()
                    .ok()
                    .filter(|strength| (0.0..=1.0).contains(strength))
                    .ok_or(format!("--denoise is a number from 0 to 1, not {text}"))?;
            }
            "--tile" => {
                let text = value("--tile", "a size in pixels")?;
                let tile = text.parse::<u32>().ok().filter(|&tile| tile >= zyme_upscaler::tile::MIN_TILE);
                options.tile =
                    Some(tile.ok_or(format!(
                        "--tile is a size of {} px or more, not {text}",
                        zyme_upscaler::tile::MIN_TILE
                    ))?);
            }
            "--threads" => {
                let text = value("--threads", "a count")?;
                options.threads = Some(
                    text.parse::<usize>().ok().filter(|&n| n > 0).ok_or(format!("--threads is a count, not {text}"))?,
                );
            }
            "--engine" => {
                let text = value("--engine", "ort or tract")?;
                options.engine = Some(Engine::parse(&text).ok_or(format!("--engine is ort or tract, not {text}"))?);
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    options.from = from.ok_or("nothing to run on: give --run <file|folder|->")?;
    Ok(Some(options))
}

/// The output folder: `--out`, or the Upscaler's in `io.json`. Joining adds
/// its entry (with an input, for Relay to feed) the first time, as every
/// app does on start.
fn output(options: &Options) -> Result<PathBuf, String> {
    let joined = Config::open().map(|config| config.join(SLUG, true));
    if let Some(out) = &options.out {
        return Ok(out.clone());
    }
    let (io, error) = joined.ok_or("no home folder for the output: give --out <folder>")?;
    if let Some(e) = error {
        eprintln!("zyme-upscaler: io.json: {e}");
    }
    Ok(io.export_folder())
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
            eprintln!("zyme-upscaler: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let out = match output(&options) {
        Ok(out) => out,
        Err(e) => {
            eprintln!("zyme-upscaler: {e}");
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
                eprintln!("zyme-upscaler: can't read stdin: {e}");
                return ExitCode::from(2);
            }
        };
        let mut inputs = Vec::new();
        for path in &listed {
            match run::inputs(path, &out, &skip) {
                Ok(found) => inputs.extend(found),
                Err(e) => {
                    eprintln!("zyme-upscaler: {e}");
                    failed += 1;
                }
            }
        }
        inputs
    } else {
        match run::inputs(&options.from, &out, &skip) {
            Ok(inputs) => inputs,
            Err(e) => {
                eprintln!("zyme-upscaler: {e}");
                return ExitCode::from(2);
            }
        }
    };
    if inputs.is_empty() {
        let from =
            if options.from == Path::new(STDIN) { "stdin".to_owned() } else { options.from.display().to_string() };
        eprintln!("zyme-upscaler: no pictures in {from}");
        return if failed > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS };
    }
    let upscaler = match Upscaler::open(options.load()) {
        Ok(upscaler) => upscaler,
        Err(e) => {
            eprintln!("zyme-upscaler: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(reason) = upscaler.fell_back() {
        eprintln!("zyme-upscaler: running on tract, not ONNX Runtime (slower, the same pictures): {reason}");
    }
    let total = inputs.len() + failed;
    for path in &inputs {
        match run::one(&upscaler, path, &out, &options, &zyme_io::stamp_now()) {
            Ok(file) => println!("{}", file.display()),
            Err(e) => {
                eprintln!("zyme-upscaler: {}: {e}", path.display());
                failed += 1;
            }
        }
    }
    if failed > 0 {
        eprintln!("zyme-upscaler: {failed} of {total} failed");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
