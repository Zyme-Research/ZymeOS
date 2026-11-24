//! `zyme-lite`: blends two pictures into one, headless, as `zyme-matte
//! --run` cuts them out. No window: the app is [404].
//!
//! ```text
//! zyme-lite --run <a> <b> | <folder> [--out <folder>] [--seed <n>] [--models <folder>]
//! zyme-lite --fetch [--models <folder>]
//! zyme-lite --bench <mixed.png> --out <file.png> --seed <n> --timings <file.json> [...]
//! ```
//!
//! `--run` writes one picture into `--out` or Lite's output folder in
//! `io.json` (`lite`, `~/Lite`) and prints its path; everything else goes
//! to stderr. The weights are fetched on first use. `--bench` is blendbench's
//! chain K: one load, one untimed warm-up, then timed runs, the timings
//! written as JSON. The thread count is candle's: `RAYON_NUM_THREADS`, else
//! one per physical core.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use zyme_io::Config;
use zyme_lite::{Engine, Error, PROMPT, Settings, draw_pair, models, read};

/// Lite's name in the central input/output config.
const SLUG: &str = "lite";

const USAGE: &str = "\
usage: zyme-lite --run <a> <b> [--out <folder>] [--seed <n>] [--models <folder>]
       zyme-lite --run <folder> [...]    two pictures drawn at random from it
       zyme-lite --fetch [--models <folder>]
       zyme-lite --bench <mixed.png> --out <file.png> --seed <n> --timings <file.json>
                 [--prompt <text>] [--steps <n>] [--strength <x>] [--repeat <n>]

Blends two pictures (PNG, JPEG, WebP, .zyme) into one with Stable Diffusion
1.5 and the LCM LoRA, on the CPU, and writes it as a PNG into --out or Lite's
output folder (io.json, \"lite\"; ~/Lite), printing its path.

  --seed <n>        PyTorch's seed: blendbench's stack B makes the same picture
  --models <folder> where the weights are (default ~/.local/share/zyme/lite/models)
  --fetch           download the weights now (4.4 GB, once; resumes if cut off)
  --bench           blendbench's chain K: load, warm up, time --repeat runs
                    (default 1) on a picture already mixed, write --timings";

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
        input: PathBuf,
        out: PathBuf,
        timings: PathBuf,
        prompt: String,
        settings: Settings,
        repeat: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct Cli {
    command: Command,
    models: Option<PathBuf>,
}

/// The command line as asked: `None` for `--help`.
fn parse(args: impl IntoIterator<Item = String>) -> Result<Option<Cli>, String> {
    fn value(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
        args.next().ok_or(format!("{flag} needs a value"))
    }
    fn number<T: std::str::FromStr>(text: &str, flag: &str) -> Result<T, String> {
        text.parse().map_err(|_| format!("{flag} takes a number, not {text:?}"))
    }
    let mut args = args.into_iter().peekable();
    let (mut run, mut fetch, mut bench) = (None, false, None);
    let (mut out, mut seed, mut models, mut timings, mut prompt) = (None, None, None, None, None);
    let (mut steps, mut strength, mut repeat) = (4, 0.5, 1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--run" => {
                let mut from = vec![PathBuf::from(value(&mut args, "--run")?)];
                // A second path, if the next argument isn't a flag.
                if let Some(second) = args.next_if(|next| !next.starts_with("--")) {
                    from.push(PathBuf::from(second));
                }
                run = Some(from);
            }
            "--fetch" => fetch = true,
            "--bench" => bench = Some(PathBuf::from(value(&mut args, "--bench")?)),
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
    let command = match (run, fetch, bench) {
        (Some(from), false, None) => Command::Run { from, out, seed },
        (None, true, None) => Command::Fetch,
        (None, false, Some(input)) => {
            let out = out.ok_or("--bench needs --out <file.png>")?;
            let timings = timings.ok_or("--bench needs --timings <file.json>")?;
            let seed = seed.ok_or("--bench needs --seed <n>")?;
            if repeat == 0 {
                return Err("--repeat takes 1 or more".into());
            }
            let prompt = prompt.unwrap_or_else(|| PROMPT.to_owned());
            Command::Bench { input, out, timings, prompt, settings: Settings { steps, strength, seed }, repeat }
        }
        (None, false, None) => return Err("nothing to do: give --run, --fetch or --bench".into()),
        _ => return Err("give one of --run, --fetch and --bench".into()),
    };
    Ok(Some(Cli { command, models }))
}

fn main() -> ExitCode {
    let cli = match parse(std::env::args().skip(1)) {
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
    let Some(dir) = cli.models.or_else(models::models_dir) else {
        eprintln!("zyme-lite: no data folder for the weights: give --models <folder>");
        return ExitCode::from(2);
    };
    let done = match cli.command {
        Command::Fetch => fetch(&dir),
        Command::Run { from, out, seed } => run(&dir, &from, out, seed),
        Command::Bench { input, out, timings, prompt, settings, repeat } => {
            bench(&dir, &input, &out, &timings, &prompt, &settings, repeat)
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("zyme-lite: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Fetches whatever weights `dir` lacks, saying how far on stderr every
/// 256 MB; with nothing missing, only checks them.
fn fetch(dir: &Path) -> Result<(), Error> {
    if models::missing(dir).is_empty() {
        return models::fetch(dir, |_| {});
    }
    let gigabytes = models::total_bytes() as f64 / 1e9;
    eprintln!("zyme-lite: fetching the weights ({gigabytes:.1} GB) into {}. This happens once.", dir.display());
    let mut said: Option<(&str, u64)> = None;
    models::fetch(dir, |progress| {
        let now = (progress.file.name, progress.file_done >> 28);
        if said != Some(now) {
            said = Some(now);
            eprintln!(
                "zyme-lite: {} {:.0} of {:.0} MB ({:.0}% of all)",
                progress.file.name,
                progress.file_done as f64 / 1e6,
                progress.file.bytes as f64 / 1e6,
                progress.done as f64 * 100.0 / progress.total as f64
            );
        }
    })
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

/// `--run`: two pictures (or two drawn from a folder) into one.
fn run(dir: &Path, from: &[PathBuf], out: Option<PathBuf>, seed: Option<u64>) -> Result<(), Error> {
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
    fetch(dir)?;
    let seed = seed.unwrap_or_else(|| fastrand::u64(..1 << 31));
    eprintln!("zyme-lite: {} + {}, seed {seed}", a.display(), b.display());
    let engine = Engine::load(dir, PROMPT)?;
    let picture = engine.blend(&picture_a, &picture_b, &Settings::seeded(seed))?;
    let written = write(&out, &a, &b, &picture)?;
    println!("{}", written.display());
    Ok(())
}

/// Writes `picture` as `<a>+<b>-<stamp>.png` in `out` (made if missing),
/// whole or not at all, and records it as made from `a` (with `b` named in
/// how) in the folder's `.zyme-library.json`.
fn write(out: &Path, a: &Path, b: &Path, picture: &image::RgbImage) -> Result<PathBuf, Error> {
    std::fs::create_dir_all(out).map_err(|e| Error::Io { path: out.to_owned(), source: e })?;
    let stem = |path: &Path| path.file_stem().map_or_else(|| "lite".into(), |stem| stem.to_string_lossy().into_owned());
    let name = format!("{}+{}", stem(a), stem(b));
    let stamp = zyme_io::unclaimed(&zyme_io::stamp_now(), |stamp| out.join(format!("{name}-{stamp}.png")).exists());
    let path = out.join(format!("{name}-{stamp}.png"));
    let mut bytes = Vec::new();
    picture
        .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
        .map_err(|e| Error::Picture(e.to_string()))?;
    zyme_io::write_whole(&path, &bytes).map_err(|e| Error::Io { path: path.clone(), source: e })?;
    let how = format!("zyme-lite sd15-lcm, blended with {}", zyme_io::reference(out, b));
    let file = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    if let Err(e) = zyme_io::record_derived(out, [(file, zyme_io::Derived::new(out, a, &how))]) {
        eprintln!("zyme-lite: {}: where it came from wasn't recorded: {e}", path.display());
    }
    Ok(path)
}

/// `--bench`: blendbench's chain K, timed as `run_chain.py` times a chain.
fn bench(
    dir: &Path,
    input: &Path,
    out: &Path,
    timings: &Path,
    prompt: &str,
    settings: &Settings,
    repeat: usize,
) -> Result<(), Error> {
    let mixed = read(input)?;
    let started = Instant::now();
    let engine = Engine::load(dir, prompt)?;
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
    let report = serde_json::json!({
        "load_s": load_s, "warmup_s": warmup_s, "gen_s": gen_s, "gen_runs": runs, "stages": stages,
        "notes": format!("candle, LoRA {} layers fused, prompt {prompt:?}", engine.lora_layers()),
    });
    std::fs::write(timings, report.to_string()).map_err(|e| Error::Io { path: timings.to_owned(), source: e })?;
    eprintln!("zyme-lite: load {load_s:.1} s, warm-up {warmup_s:.1} s, picture {gen_s:.1} s (median of {repeat})");
    Ok(())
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
        let name = first.file_name().expect("a name").to_string_lossy().into_owned();
        assert!(name.starts_with("cat+dog-") && name.ends_with(".png"), "{name}");
        let library = std::fs::read_to_string(dir.join(zyme_io::LIBRARY_FILE)).expect("recorded");
        assert!(library.contains("/in/cat.jpg") && library.contains("blended with /in/dog.png"), "{library}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
