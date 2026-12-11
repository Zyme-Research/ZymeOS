//! `zyme-lite`: blends two pictures into one. With no arguments it opens
//! Zyme Lite's window (`window`, [404]): the engine's files checked at
//! open (and downloaded once, after asking), then Start blends two
//! pictures drawn from the input folder into the output folder, again and
//! again until Stop. With a command it's headless, as `zyme-matte --run`
//! cuts pictures out, and never starts the window's toolkit:
//!
//! ```text
//! zyme-lite --run <a> <b> | <folder> [--out <folder>] [--seed <n>] [--models <folder>] [--engine ...]
//! zyme-lite --fetch [--models <folder>] [--engine candle|ort]
//! zyme-lite --bench <mixed.png> | <a> <b> --out <file.png> --seed <n> --timings <file.json> [...]
//! zyme-lite --diff <a.png> <b.png>
//! ```
//!
//! `--run` writes one picture into `--out` or Lite's output folder in
//! `io.json` (`lite`, `~/Lite`) and prints its path; everything else goes
//! to stderr. The weights are fetched on first use. `--bench` is blendbench's
//! chain K: one load, one untimed warm-up, then timed runs, the timings
//! written as JSON (with the engine and the peak resident memory). Given
//! two pictures it fits and mixes them first, as `--run` does. `--diff`
//! says how far apart two pictures are, as blendbench's `compare.py`.
//!
//! `--engine candle|ort` picks what runs the models (candle by default;
//! `ort` needs a build with `--features ort` and ONNX Runtime's library,
//! from `ORT_DYLIB_PATH` or the system's), `--onnx` where its ONNX files
//! are. `--threads <n>` is how many threads both engines run on, before
//! `RAYON_NUM_THREADS`; with neither, half the physical cores, 1 to 8
//! ([`zyme_lite::threads`]).
//!
//! *One binary for both:* the window's code is linked in but sits idle
//! under a command, as Matte's does.

mod app;
mod window;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use zyme_io::Config;
use zyme_lite::{Backend, Engine, Error, PROMPT, SIDE, Settings, draw_pair, fit, mix, models, read};

/// Lite's name in the central input/output config.
const SLUG: &str = "lite";

const USAGE: &str = "\
usage: zyme-lite                     open the window
       zyme-lite --run <a> <b> [--out <folder>] [--seed <n>] [--models <folder>]
       zyme-lite --run <folder> [...]    two pictures drawn at random from it
       zyme-lite --fetch [--models <folder>] [--engine candle|ort]
       zyme-lite --bench <mixed.png> | <a> <b> --out <file.png> --seed <n> --timings <file.json>
                 [--prompt <text>] [--steps <n>] [--strength <x>] [--repeat <n>]
       zyme-lite --diff <a.png> <b.png>
       --run, --fetch and --bench also take [--engine candle|ort] [--onnx <folder>]
                 [--threads <n>]

Blends two pictures (PNG, JPEG, WebP, .zyme) into one with Stable Diffusion
1.5 and the LCM LoRA, on the CPU, and writes it as a PNG into --out or Lite's
output folder (io.json, \"lite\"; ~/Lite), printing its path.

  --seed <n>        PyTorch's seed: blendbench's stack B makes the same picture
  --models <folder> where the weights are (default ~/.local/share/zyme/lite/models)
  --fetch           download the weights now, once (resumes if cut off): candle's
                    4.4 GB from Hugging Face, or ort's 4.1 GB from Zyme's GitHub
                    release (while it is private, set ZYME_LITE_GITHUB_TOKEN)
  --bench           blendbench's chain K: load, warm up, time --repeat runs
                    (default 1) on a picture already mixed, or on two fitted
                    and mixed 50/50 first; write --timings
  --engine <name>   what runs the models: candle (default), or ort (ONNX
                    Runtime: a build with --features ort, its library from
                    ORT_DYLIB_PATH or the system's)
  --onnx <folder>   the ort engine's ONNX files (default <models>/onnx), fetched
                    into or checked there against the same pins
  --threads <n>     how many threads either engine runs on (before
                    RAYON_NUM_THREADS). Default: half the physical cores, 1 to
                    8 (4 on an 8-core laptop): past a few, a picture is no
                    quicker, only every core busy and the machine hotter
  --diff           mean absolute difference (0-255) and PSNR of two pictures";

#[derive(Debug, Clone, PartialEq)]
enum Command {
    /// Two pictures, or one folder to draw two from.
    Run {
        from: Vec<PathBuf>,
        out: Option<PathBuf>,
        seed: Option<u64>,
    },
    Fetch,
    Bench {
        /// One picture already mixed, or two to fit and mix.
        inputs: Vec<PathBuf>,
        out: PathBuf,
        timings: PathBuf,
        prompt: String,
        settings: Settings,
        repeat: usize,
    },
    Diff {
        a: PathBuf,
        b: PathBuf,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct Cli {
    command: Command,
    models: Option<PathBuf>,
    engine: Backend,
    onnx: Option<PathBuf>,
    /// `--threads`, 1 or more; `None` for the default.
    threads: Option<usize>,
}

/// The command line as asked: `None` for `--help`.
fn parse(args: impl IntoIterator<Item = String>) -> Result<Option<Cli>, String> {
    fn value(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
        args.next().ok_or(format!("{flag} needs a value"))
    }
    fn number<T: std::str::FromStr>(text: &str, flag: &str) -> Result<T, String> {
        text.parse().map_err(|_| format!("{flag} takes a number, not {text:?}"))
    }
    /// One path, and a second if the next argument isn't a flag.
    fn one_or_two(
        args: &mut std::iter::Peekable<impl Iterator<Item = String>>,
        flag: &str,
    ) -> Result<Vec<PathBuf>, String> {
        let mut paths = vec![PathBuf::from(value(args, flag)?)];
        if let Some(second) = args.next_if(|next| !next.starts_with("--")) {
            paths.push(PathBuf::from(second));
        }
        Ok(paths)
    }
    let mut args = args.into_iter().peekable();
    let (mut run, mut fetch, mut bench, mut diff) = (None, false, None, None);
    let (mut out, mut seed, mut models, mut timings, mut prompt) = (None, None, None, None, None);
    let (mut engine, mut onnx, mut threads) = (Backend::Candle, None, None);
    let (mut steps, mut strength, mut repeat) = (4, 0.5, 1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--run" => run = Some(one_or_two(&mut args, "--run")?),
            "--fetch" => fetch = true,
            "--bench" => bench = Some(one_or_two(&mut args, "--bench")?),
            "--diff" => {
                let a = PathBuf::from(value(&mut args, "--diff")?);
                diff = Some((a, PathBuf::from(value(&mut args, "--diff")?)));
            }
            "--engine" => engine = value(&mut args, "--engine")?.parse().map_err(|e: Error| e.to_string())?,
            "--onnx" => onnx = Some(PathBuf::from(value(&mut args, "--onnx")?)),
            "--threads" => match number(&value(&mut args, "--threads")?, "--threads")? {
                0 => return Err("--threads takes 1 or more".into()),
                count => threads = Some(count),
            },
            "--out" => out = Some(PathBuf::from(value(&mut args, "--out")?)),
            "--seed" => seed = Some(number(&value(&mut args, "--seed")?, "--seed")?),
            "--models" => models = Some(PathBuf::from(value(&mut args, "--models")?)),
            "--timings" => timings = Some(PathBuf::from(value(&mut args, "--timings")?)),
            "--prompt" => prompt = Some(value(&mut args, "--prompt")?),
            "--steps" => steps = number(&value(&mut args, "--steps")?, "--steps")?,
            "--strength" => strength = number(&value(&mut args, "--strength")?, "--strength")?,
            "--repeat" => repeat = number(&value(&mut args, "--repeat")?, "--repeat")?,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let command = match (run, fetch, bench, diff) {
        (Some(from), false, None, None) => Command::Run { from, out, seed },
        (None, true, None, None) => Command::Fetch,
        (None, false, None, Some((a, b))) => Command::Diff { a, b },
        (None, false, Some(inputs), None) => {
            let out = out.ok_or("--bench needs --out <file.png>")?;
            let timings = timings.ok_or("--bench needs --timings <file.json>")?;
            let seed = seed.ok_or("--bench needs --seed <n>")?;
            if repeat == 0 {
                return Err("--repeat takes 1 or more".into());
            }
            let prompt = prompt.unwrap_or_else(|| PROMPT.to_owned());
            Command::Bench { inputs, out, timings, prompt, settings: Settings { steps, strength, seed }, repeat }
        }
        (None, false, None, None) => return Err("nothing to do: give --run, --fetch, --bench or --diff".into()),
        _ => return Err("give one of --run, --fetch, --bench and --diff".into()),
    };
    Ok(Some(Cli { command, models, engine, onnx, threads }))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return window::run();
    }
    let cli = match parse(args) {
        Ok(Some(cli)) => cli,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("zyme-lite: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if let Command::Diff { a, b } = &cli.command {
        return finish(diff(a, b));
    }
    let Some(dir) = cli.models.or_else(models::models_dir) else {
        eprintln!("zyme-lite: no data folder for the weights: give --models <folder>");
        return ExitCode::from(2);
    };
    let threads = zyme_lite::threads::resolve(cli.threads);
    let load = Load { dir: &dir, engine: cli.engine, onnx: cli.onnx.as_deref(), threads };
    finish(match cli.command {
        Command::Fetch => fetch(&dir, cli.engine, cli.onnx.as_deref()),
        Command::Run { from, out, seed } => run(&load, &from, out, seed),
        Command::Bench { inputs, out, timings, prompt, settings, repeat } => {
            bench(&load, &inputs, &out, &timings, &prompt, &settings, repeat)
        }
        Command::Diff { .. } => Ok(()),
    })
}

/// The exit code for how it went, the error said on stderr.
fn finish(done: Result<(), Error>) -> ExitCode {
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("zyme-lite: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Fetches whatever `engine` lacks, saying how much first and how far on
/// stderr every 256 MB; with nothing missing, only checks what's there.
/// Candle's seven files come from Hugging Face into `dir`; the ort
/// engine's seven from Zyme's GitHub release, three into `dir` and the ONNX
/// files into `onnx` (by default `<dir>/onnx`).
fn fetch(dir: &Path, engine: Backend, onnx: Option<&Path>) -> Result<(), Error> {
    let announce = |missing: u64, what: &str, into: String| {
        if missing > 0 {
            eprintln!("zyme-lite: fetching {what} ({:.1} GB) into {into}. This happens once.", missing as f64 / 1e9);
        }
    };
    match engine {
        Backend::Candle => {
            let files = models::needed(engine);
            let missing = models::missing_of(dir, &files).iter().map(|file| file.bytes).sum();
            announce(missing, "the weights", dir.display().to_string());
            models::fetch_files(dir, &files, report(missing))
        }
        Backend::Ort => {
            let onnx = onnx.map_or_else(|| models::onnx_dir(dir), Path::to_owned);
            let missing = models::missing_ort(dir, &onnx).iter().map(|(_, file)| file.bytes).sum();
            let into = format!("{} and {}", dir.display(), onnx.display());
            announce(missing, "the ONNX Runtime engine's files", into);
            models::fetch_ort(dir, &onnx, report(missing))
        }
    }
}

/// A fetch's progress on stderr, a line a file every 256 MB, when anything
/// comes down at all (`missing` bytes).
fn report(missing: u64) -> impl FnMut(&models::Progress) {
    let mut said: Option<(&str, u64)> = None;
    move |progress| {
        let now = (progress.name, progress.file_done >> 28);
        if missing > 0 && said != Some(now) {
            said = Some(now);
            eprintln!(
                "zyme-lite: {} {:.0} of {:.0} MB ({:.0}% of all)",
                progress.name,
                progress.file_done as f64 / 1e6,
                progress.bytes as f64 / 1e6,
                progress.done as f64 * 100.0 / progress.total as f64
            );
        }
    }
}

/// The output folder: `--out`, or Lite's in `io.json`, joined the first
/// time as every app joins.
fn output(out: Option<PathBuf>) -> Result<PathBuf, Error> {
    if let Some(out) = out {
        return Ok(out);
    }
    let (io, error) = Config::open()
        .map(|config| config.join(SLUG, true))
        .ok_or(Error::Picture("no home folder for the output: give --out <folder>".into()))?;
    if let Some(e) = error {
        eprintln!("zyme-lite: io.json: {e}");
    }
    Ok(io.export_folder())
}

/// Where the weights are, which engine runs them, where its ONNX files are
/// if it reads them, and on how many threads.
struct Load<'a> {
    dir: &'a Path,
    engine: Backend,
    onnx: Option<&'a Path>,
    threads: usize,
}

impl Load<'_> {
    fn engine(&self, prompt: &str) -> Result<Engine, Error> {
        Engine::load_with(self.dir, prompt, self.engine, self.onnx, self.threads)
    }
}

/// `--run`: two pictures (or two drawn from a folder) into one.
fn run(load: &Load<'_>, from: &[PathBuf], out: Option<PathBuf>, seed: Option<u64>) -> Result<(), Error> {
    let out = output(out)?;
    let (a, b) = match from {
        [folder] if folder.is_dir() => {
            let skip = Config::open().map(|config| config.skipped()).unwrap_or_default();
            draw_pair(folder, &skip, &mut zyme_io::Draw::new())?
        }
        [a, b] => (a.clone(), b.clone()),
        _ => return Err(Error::Picture("--run takes two pictures or one folder".into())),
    };
    let (picture_a, picture_b) = (read(&a)?, read(&b)?);
    if !load.engine.built_in() {
        // Said before any weights come down for it.
        return load.engine(PROMPT).map(drop);
    }
    fetch(load.dir, load.engine, load.onnx)?;
    let seed = seed.unwrap_or_else(|| fastrand::u64(..1 << 31));
    eprintln!(
        "zyme-lite: {} + {}, seed {seed}, on {}, {} threads",
        a.display(),
        b.display(),
        load.engine,
        load.threads
    );
    let engine = load.engine(PROMPT)?;
    let picture = engine.blend(&picture_a, &picture_b, &Settings::seeded(seed))?;
    let written = write(&out, &a, &b, &picture)?;
    println!("{}", written.display());
    Ok(())
}

/// The PNG text chunk (iTXt, so any name survives) that names a blend's two
/// parents: their file names as read, no folders, as a JSON array ([539]).
const PARENTS_KEY: &str = "zyme:parents";

/// Writes `picture` as `blend-<YYYYMMDD>-<HHMMSS>.png` (local time; `-2`,
/// `-3`… when taken) in `out` (made if missing), whole or not at all, with
/// `a` and `b` named in its [`PARENTS_KEY`] chunk, and records it as made
/// from `a` (with `b` named in how) in the folder's `.zyme-library.json`.
/// The name says when, not what: parents' names in it grew with every
/// blend of blends ([539]).
fn write(out: &Path, a: &Path, b: &Path, picture: &image::RgbImage) -> Result<PathBuf, Error> {
    std::fs::create_dir_all(out).map_err(|e| Error::Io { path: out.to_owned(), source: e })?;
    let now = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let stamp = zyme_io::unclaimed(&now, |stamp| out.join(format!("blend-{stamp}.png")).exists());
    let path = out.join(format!("blend-{stamp}.png"));
    let bytes = encode(picture, [a, b]).map_err(|e| Error::Picture(format!("can't encode the blend: {e}")))?;
    zyme_io::write_whole(&path, &bytes).map_err(|e| Error::Io { path: path.clone(), source: e })?;
    let how = format!("zyme-lite sd15-lcm, blended with {}", zyme_io::reference(out, b));
    let file = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    if let Err(e) = zyme_io::record_derived(out, [(file, zyme_io::Derived::new(out, a, &how))]) {
        eprintln!("zyme-lite: {}: where it came from wasn't recorded: {e}", path.display());
    }
    Ok(path)
}

/// `picture` as an 8-bit RGB PNG carrying its parents' file names.
fn encode(picture: &image::RgbImage, parents: [&Path; 2]) -> Result<Vec<u8>, png::EncodingError> {
    let names =
        parents.map(|path| path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default());
    let names = serde_json::to_string(&names).map_err(std::io::Error::other)?;
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, picture.width(), picture.height());
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.add_itxt_chunk(PARENTS_KEY.into(), names)?;
    let mut writer = encoder.write_header()?;
    writer.write_image_data(picture.as_raw())?;
    writer.finish()?;
    Ok(bytes)
}

/// `--bench`: blendbench's chain K, timed as `run_chain.py` times a chain,
/// on a picture already mixed or on two mixed here as [`Engine::blend`]
/// mixes them.
fn bench(
    load: &Load<'_>,
    inputs: &[PathBuf],
    out: &Path,
    timings: &Path,
    prompt: &str,
    settings: &Settings,
    repeat: usize,
) -> Result<(), Error> {
    let mixed = match inputs {
        [mixed] => read(mixed)?,
        [a, b] => mix(&fit(&read(a)?, SIDE), &fit(&read(b)?, SIDE))?,
        _ => return Err(Error::Picture("--bench takes one mixed picture or two to mix".into())),
    };
    let started = Instant::now();
    let engine = load.engine(prompt)?;
    let load_s = started.elapsed().as_secs_f64();
    let started = Instant::now();
    engine.render(&mixed, settings)?;
    let warmup_s = started.elapsed().as_secs_f64();
    let mut runs = Vec::with_capacity(repeat);
    let mut picture = None;
    let mut stages = Vec::with_capacity(repeat);
    for _ in 0..repeat {
        let started = Instant::now();
        let (made, timed) = engine.render_timed(&mixed, settings)?;
        runs.push(started.elapsed().as_secs_f64());
        picture = Some(made);
        stages.push(serde_json::json!({
            "encode_s": timed.encode.as_secs_f64(),
            "steps_s": timed.steps.iter().map(Duration::as_secs_f64).collect::<Vec<_>>(),
            "decode_s": timed.decode.as_secs_f64(),
        }));
    }
    let mut sorted = runs.clone();
    sorted.sort_by(f64::total_cmp);
    let gen_s = sorted[sorted.len() / 2];
    if let Some(picture) = picture {
        picture.save(out).map_err(|e| Error::Picture(format!("can't write {}: {e}", out.display())))?;
    }
    let notes = match engine.backend() {
        Backend::Candle => format!("candle, LoRA {} layers fused, prompt {prompt:?}", engine.lora_layers()),
        Backend::Ort => format!("ort (ONNX Runtime), LoRA fused at export, prompt {prompt:?}"),
    };
    let peak_rss_bytes = std::fs::read_to_string("/proc/self/status").ok().as_deref().and_then(peak_rss);
    let report = serde_json::json!({
        "load_s": load_s, "warmup_s": warmup_s, "gen_s": gen_s, "gen_runs": runs, "stages": stages,
        "engine": engine.backend().name(), "threads": engine.threads(), "peak_rss_bytes": peak_rss_bytes,
        "notes": notes,
    });
    std::fs::write(timings, report.to_string()).map_err(|e| Error::Io { path: timings.to_owned(), source: e })?;
    eprintln!(
        "zyme-lite: {}, {} threads: load {load_s:.1} s, warm-up {warmup_s:.1} s, picture {gen_s:.1} s (median of \
         {repeat})",
        engine.backend(),
        engine.threads()
    );
    Ok(())
}

/// The process's peak resident memory in bytes, from `/proc/self/status`'s
/// `VmHWM` (Linux): what blendbench's harness reads for a chain as
/// `ru_maxrss`. `None` where there is no such line.
fn peak_rss(status: &str) -> Option<u64> {
    let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"))?;
    let kilobytes: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kilobytes * 1024)
}

/// `--diff`: how far apart two pictures of one size are, printed as
/// blendbench's `tools/compare.py` computes it.
fn diff(a: &Path, b: &Path) -> Result<(), Error> {
    let (mad, psnr) = difference(&read(a)?, &read(b)?)?;
    println!("mean absolute difference {mad:.4} of 255, PSNR {psnr:.2} dB");
    Ok(())
}

/// The mean absolute difference (0–255) over every channel of every pixel,
/// and the PSNR in dB (infinite for the same picture).
fn difference(a: &image::RgbImage, b: &image::RgbImage) -> Result<(f64, f64), Error> {
    if a.dimensions() != b.dimensions() || a.is_empty() {
        return Err(Error::Picture(format!("can't compare {:?} with {:?}", a.dimensions(), b.dimensions())));
    }
    let (mut absolute, mut squared) = (0f64, 0f64);
    for (&p, &q) in a.iter().zip(b.iter()) {
        let d = f64::from(p) - f64::from(q);
        absolute += d.abs();
        squared += d * d;
    }
    let count = a.len() as f64;
    let mse = squared / count;
    let psnr = if mse > 0.0 { 10.0 * (255f64.powi(2) / mse).log10() } else { f64::INFINITY };
    Ok((absolute / count, psnr))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn run_takes_two_pictures_or_a_folder() {
        let cli = parse(args("--run a.jpg b.png --seed 7 --out o")).expect("parsed").expect("not help");
        assert_eq!(
            cli.command,
            Command::Run { from: vec!["a.jpg".into(), "b.png".into()], out: Some("o".into()), seed: Some(7) }
        );
        let cli = parse(args("--run pictures --models m")).expect("parsed").expect("not help");
        assert_eq!(cli.command, Command::Run { from: vec!["pictures".into()], out: None, seed: None });
        assert_eq!(cli.models, Some("m".into()));
    }

    #[test]
    fn bench_needs_its_files_and_seed() {
        assert!(parse(args("--bench in.png --out o.png --timings t.json")).is_err());
        let cli = parse(args("--bench in.png --out o.png --timings t.json --seed 3 --steps 8 --repeat 3"))
            .expect("parsed")
            .expect("not help");
        let Command::Bench { settings, repeat, prompt, .. } = cli.command else { panic!("not a bench") };
        assert_eq!((settings, repeat), (Settings { steps: 8, strength: 0.5, seed: 3 }, 3));
        assert_eq!(prompt, PROMPT);
    }

    #[test]
    fn bench_takes_one_picture_or_two_and_an_engine() {
        let cli = parse(args("--bench a.png b.jpg --out o.png --timings t.json --seed 3 --engine ort --onnx x"))
            .expect("parsed")
            .expect("not help");
        let Command::Bench { inputs, .. } = &cli.command else { panic!("not a bench") };
        assert_eq!(inputs, &[PathBuf::from("a.png"), PathBuf::from("b.jpg")]);
        assert_eq!((cli.engine, cli.onnx), (Backend::Ort, Some("x".into())));
        let cli = parse(args("--bench mixed.png --out o.png --timings t.json --seed 3")).expect("parsed");
        let Some(Cli { command: Command::Bench { inputs, .. }, engine, onnx, .. }) = cli else { panic!("not a bench") };
        assert_eq!((inputs, engine, onnx), (vec![PathBuf::from("mixed.png")], Backend::Candle, None));
        assert!(parse(args("--run a b --engine onnx")).is_err());
        assert!(parse(args("--run a b --engine")).is_err());
    }

    #[test]
    fn threads_are_chosen_on_run_fetch_and_bench() {
        let threads = |line: &str| parse(args(line)).expect("parsed").expect("not help").threads;
        assert_eq!(threads("--run a b --engine ort --threads 2"), Some(2));
        assert_eq!(threads("--threads 3 --fetch --engine ort"), Some(3));
        assert_eq!(threads("--bench m.png --out o.png --timings t.json --seed 1 --threads 6"), Some(6));
        assert_eq!(threads("--run a b"), None, "the default is settled later, from the cores");
        let refused = |line: &str| parse(args(line)).expect_err("refused");
        assert_eq!(refused("--run a b --threads 0"), "--threads takes 1 or more");
        assert_eq!(refused("--run a b --threads four"), "--threads takes a number, not \"four\"");
        assert_eq!(refused("--run a b --threads"), "--threads needs a value");
    }

    #[test]
    fn diff_takes_two_pictures() {
        let cli = parse(args("--diff a.png b.png")).expect("parsed").expect("not help");
        assert_eq!(cli.command, Command::Diff { a: "a.png".into(), b: "b.png".into() });
        assert!(parse(args("--diff a.png")).is_err());
        assert!(parse(args("--diff a.png b.png --run c d")).is_err());
    }

    #[test]
    fn differences_are_compare_pys() {
        let a = image::RgbImage::from_pixel(2, 2, image::Rgb([10, 20, 30]));
        assert_eq!(difference(&a, &a).expect("same size"), (0.0, f64::INFINITY));
        // Every channel 5 apart: MAD 5, MSE 25, PSNR 10·log10(255² / 25).
        let b = image::RgbImage::from_pixel(2, 2, image::Rgb([15, 15, 35]));
        let (mad, psnr) = difference(&a, &b).expect("same size");
        assert_eq!(mad, 5.0);
        assert!((psnr - 34.151_403_521_958_1).abs() < 1e-9, "{psnr}");
        assert!(difference(&a, &image::RgbImage::new(2, 3)).is_err());
    }

    #[test]
    fn peak_memory_is_vmhwm() {
        let status = "Name:\tzyme-lite\nVmPeak:\t 9000000 kB\nVmHWM:\t 4980736 kB\nVmRSS:\t  123 kB\n";
        assert_eq!(peak_rss(status), Some(4_980_736 * 1024));
        assert_eq!(peak_rss("Name:\tzyme-lite\n"), None);
        assert_eq!(peak_rss("VmHWM:\t lots kB\n"), None);
    }

    #[test]
    fn usage_errors_are_errors() {
        assert!(parse(args("")).is_err());
        assert!(parse(args("--run")).is_err());
        assert!(parse(args("--run a b --fetch")).is_err());
        assert!(parse(args("--seed x --run a b")).is_err());
        assert!(parse(args("--frobnicate")).is_err());
        assert_eq!(parse(args("--help")), Ok(None));
        assert_eq!(parse(args("--fetch")).expect("parsed").map(|cli| cli.command), Some(Command::Fetch));
    }

    #[test]
    fn writes_the_blend_and_records_its_sources() {
        let dir = std::env::temp_dir().join(format!("zyme-lite-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let picture = image::RgbImage::new(8, 8);
        let first = write(&dir, Path::new("/in/cat.jpg"), Path::new("/in/dog.png"), &picture).expect("written");
        let second = write(&dir, Path::new("/in/cat.jpg"), Path::new("/in/dog.png"), &picture).expect("written");
        assert_ne!(first, second, "a name already taken gets another");
        // blend-YYYYMMDD-HHMMSS.png, then -2: no parent's name in it.
        let name = first.file_name().expect("a name").to_string_lossy().into_owned();
        let stamp = name.strip_prefix("blend-").and_then(|rest| rest.strip_suffix(".png")).expect("blend-….png");
        let (date, time) = stamp.split_once('-').expect("date-time");
        assert!(date.len() == 8 && time.len() == 6, "{name}");
        assert!(stamp.chars().all(|c| c.is_ascii_digit() || c == '-'), "{name}");
        assert!(!name.contains("cat") && !name.contains("dog"), "{name}");
        // The parents, by file name only, in the PNG's text chunk.
        let file = std::fs::File::open(&first).expect("open");
        let reader = png::Decoder::new(std::io::BufReader::new(file)).read_info().expect("a png");
        let chunk = reader.info().utf8_text.iter().find(|chunk| chunk.keyword == PARENTS_KEY).expect("parents chunk");
        assert_eq!(chunk.get_text().expect("text"), r#"["cat.jpg","dog.png"]"#);
        assert_eq!(image::open(&first).expect("reads back").to_rgb8(), picture);
        let library = std::fs::read_to_string(dir.join(zyme_io::LIBRARY_FILE)).expect("recorded");
        assert!(library.contains("/in/cat.jpg") && library.contains("blended with /in/dog.png"), "{library}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
