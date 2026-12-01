//! The cutout's measurement ([455], `apps/matte.md` §7): one picture size,
//! on ONNX Runtime, in a process of its own.
//!
//! ```text
//! cargo run --release -p zyme-matte --example bench -- \
//!     <weights.onnx> [width 2400] [height 3000] [threads] [repeats 5]
//! ```
//!
//! The picture is a fixed synthetic one (a disc on a gradient), so a run
//! needs no file but the weights. Prints the load and each mask's seconds
//! (`Matte::mask` whole: the resample down, the model, the resample back).

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use image::{Rgba, RgbaImage};
use zyme_matte::{Matte, Model, Options};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |index: usize, default: &str| args.get(index).cloned().unwrap_or_else(|| default.to_owned());
    if args.is_empty() {
        eprintln!("usage: bench <weights.onnx> [width] [height] [threads] [repeats]");
        return ExitCode::from(2);
    }
    let weights = arg(0, "u2netp.onnx");
    let width: u32 = arg(1, "2400").parse().unwrap_or(2400);
    let height: u32 = arg(2, "3000").parse().unwrap_or(3000);
    let threads: Option<usize> = arg(3, "").parse().ok();
    let repeats: usize = arg(4, "5").parse().unwrap_or(5);
    let picture = picture(width, height);

    let started = Instant::now();
    let options = Options { threads };
    let matte = match Matte::load_with(Model::default(), Path::new(&weights), options) {
        Ok(matte) => matte,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let load = started.elapsed().as_secs_f64();
    let mut seconds = Vec::new();
    for _ in 0..repeats.max(1) {
        let started = Instant::now();
        if let Err(e) = matte.mask(&picture) {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
        seconds.push(started.elapsed().as_secs_f64());
    }
    let first = seconds[0];
    let mut rest = seconds[1..].to_vec();
    rest.sort_by(f64::total_cmp);
    let median = rest.get(rest.len() / 2).copied().unwrap_or(first);
    println!(
        "ort {width}x{height} threads {} load {load:.3} s first {first:.3} s median after {median:.3} s all {seconds:.3?}",
        threads.map_or_else(|| "default".to_owned(), |threads| threads.to_string()),
    );
    ExitCode::SUCCESS
}

/// A dark disc on a light gradient, its middle third.
fn picture(width: u32, height: u32) -> RgbaImage {
    let (cx, cy, r) = (width as f32 / 2.0, height as f32 / 2.0, width.min(height) as f32 / 4.0);
    RgbaImage::from_fn(width, height, |x, y| {
        if (x as f32 - cx).hypot(y as f32 - cy) < r {
            Rgba([170, 30, 30, 255])
        } else {
            let shade = 200 + (55 * y / height.max(1)) as u8;
            Rgba([shade, shade, shade - 5, 255])
        }
    })
}
