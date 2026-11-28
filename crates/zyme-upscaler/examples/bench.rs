//! The engine measurement ([407], `apps/upscaler.md` §6): one picture, one
//! engine, one scale, in a process of its own so the peak RAM is that run's.
//!
//! ```text
//! cargo run --release -p zyme-upscaler --example bench [--features ort] -- \
//!     <tract|ort> <picture> <2|4> <out.png> [threads 4] [tile 512] [denoise 0.5] [repeats 3]
//! ```
//!
//! Prints the load time, each upscale's seconds, and the process's peak
//! resident memory (`VmHWM`, Linux) on one line.

use std::process::ExitCode;
use std::time::Instant;

use zyme_upscaler::{Engine, Options, Scale, Upscaler};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |index: usize, default: &str| args.get(index).cloned().unwrap_or_else(|| default.to_owned());
    let (Some(engine), Some(scale)) = (Engine::parse(&arg(0, "")), Scale::parse(&arg(2, ""))) else {
        eprintln!("usage: bench <tract|ort> <picture> <2|4> <out.png> [threads] [tile] [denoise] [repeats]");
        return ExitCode::from(2);
    };
    let (picture, out) = (arg(1, ""), arg(3, "out.png"));
    let threads: usize = arg(4, "4").parse().unwrap_or(4);
    let tile: u32 = arg(5, "512").parse().unwrap_or(512);
    let denoise: f32 = arg(6, "0.5").parse().unwrap_or(0.5);
    let repeats: usize = arg(7, "3").parse().unwrap_or(3);
    let image = match image::open(&picture) {
        Ok(image) => image.to_rgba8(),
        Err(e) => {
            eprintln!("{picture}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let started = Instant::now();
    let upscaler = match Upscaler::open(Options { denoise, engine: Some(engine), threads: Some(threads) }) {
        Ok(upscaler) => upscaler,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let load = started.elapsed().as_secs_f64();
    let mut seconds = Vec::new();
    let mut result = None;
    for _ in 0..repeats.max(1) {
        let started = Instant::now();
        match upscaler.upscale(&image, scale, tile) {
            Ok(done) => result = Some(done),
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
        }
        seconds.push(started.elapsed().as_secs_f64());
    }
    if let Some(result) = result
        && let Err(e) = result.save(&out)
    {
        eprintln!("{out}: {e}");
    }
    let peak = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            let line = status.lines().find(|line| line.starts_with("VmHWM:"))?.to_owned();
            line.split_whitespace().nth(1)?.parse::<u64>().ok()
        })
        .map_or_else(|| "?".to_owned(), |kib| format!("{:.0}", kib as f64 / 1024.0));
    // The process's CPU time, user and system, from /proc/self/stat (in
    // clock ticks, 100 a second on Linux): what spinning threads burn.
    let cpu = std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|stat| {
            let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
            Some(fields.get(11)?.parse::<u64>().ok()? + fields.get(12)?.parse::<u64>().ok()?)
        })
        .map_or_else(|| "?".to_owned(), |ticks| format!("{:.1}", ticks as f64 / 100.0));
    let runs: Vec<String> = seconds.iter().map(|s| format!("{s:.2}")).collect();
    println!(
        "engine={} picture={}x{} scale={} threads={threads} tile={tile} load_s={load:.2} upscale_s=[{}] peak_mb={peak} cpu_s={cpu}",
        engine.name(),
        image.width(),
        image.height(),
        scale.factor(),
        runs.join(", ")
    );
    ExitCode::SUCCESS
}
