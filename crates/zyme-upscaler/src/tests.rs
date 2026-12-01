//! The library: tiling against the untiled result, the 2× path, the
//! denoise mix, the model's pins, alpha, and the real model against
//! PyTorch's own output (`tests/`, written by `tools/convert.py`) on ONNX
//! Runtime, where its library loads.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};

use crate::model::{self, FILES};
use crate::net::PLANES;
use crate::onnx::{self, write};
use crate::tile::{self, CONTEXT};
use crate::{Error, Network, Options, Scale, Upscaler};

fn models() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("models")
}

fn reference(name: &str) -> RgbaImage {
    image::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(name)).expect("a reference").to_rgba8()
}

/// A stand-in body: each feature plane a weighted sum over a
/// `(2·RADIUS + 1)²` neighbourhood of one colour, zero past the window's
/// edge as a convolution's padding is. It notes each window size it's run
/// at.
struct Local {
    sizes: Mutex<HashSet<(usize, usize)>>,
}

const RADIUS: isize = 4;

impl Local {
    fn new() -> Local {
        Local { sizes: Mutex::new(HashSet::new()) }
    }
}

impl Network for Local {
    fn features(&self, input: Vec<f32>, height: usize, width: usize) -> Result<Vec<f32>, Error> {
        self.sizes.lock().expect("sizes").insert((height, width));
        let plane = height * width;
        let mut out = vec![0.0; PLANES * plane];
        for c in 0..3 {
            for y in 0..height as isize {
                for x in 0..width as isize {
                    // Two lopsided sums over the neighbourhood, so a pixel
                    // depends on all of it and not symmetrically.
                    let (mut a, mut b) = (0.0, 0.0);
                    for dy in -RADIUS..=RADIUS {
                        for dx in -RADIUS..=RADIUS {
                            let (sy, sx) = (y + dy, x + dx);
                            if sy < 0 || sx < 0 || sy >= height as isize || sx >= width as isize {
                                continue;
                            }
                            let value = input[c * plane + sy as usize * width + sx as usize];
                            a += ((3 * dy - 2 * dx).rem_euclid(7) as f32 - 3.0) * 0.01 * value;
                            b += (dx + RADIUS + 1) as f32 * 0.003 * value;
                        }
                    }
                    let at = y as usize * width + x as usize;
                    for k in 0..16 {
                        out[(c * 16 + k) * plane + at] = a * (k as f32 / 8.0 - 1.0) + b * (k % 3) as f32 - 0.1;
                    }
                }
            }
        }
        Ok(out)
    }
}

/// Bands, a checker and a ramp: something with edges for the tiles to cut.
fn picture(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        let checker = if (x / 7 + y / 5) % 2 == 0 { 200 } else { 40 };
        Rgba([(x * 255 / width) as u8, checker, ((x * 3 + y * 5) % 256) as u8, 255])
    })
}

fn largest_difference(a: &RgbaImage, b: &RgbaImage) -> u8 {
    assert_eq!(a.dimensions(), b.dimensions());
    a.as_raw().iter().zip(b.as_raw()).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0)
}

#[test]
fn a_tiled_picture_is_the_untiled_one() {
    // Tiles of 32 in windows of 32 + 2 × CONTEXT: several each way, the
    // last ones short, and windows slid in at both edges.
    let image = picture(170, 150);
    for scale in [Scale::X4, Scale::X2] {
        let net = Local::new();
        let whole = tile::upscale(&net, &image, scale, 4096).expect("whole");
        let tiled = tile::upscale(&Local::new(), &image, scale, 32).expect("tiled");
        assert_eq!(tiled.dimensions(), (170 * scale.factor(), 150 * scale.factor()));
        assert_eq!(largest_difference(&whole, &tiled), 0, "{scale:?}: a seam");
    }
    // Every window of a picture is one size, so an engine builds one plan.
    let net = Local::new();
    tile::upscale(&net, &image, Scale::X4, 32).expect("tiled");
    let side = (32 + 2 * CONTEXT) as usize;
    assert_eq!(*net.sizes.lock().expect("sizes"), HashSet::from([(side, side)]));
    // A picture smaller than a window is one window, its own size.
    let net = Local::new();
    tile::upscale(&net, &picture(50, 20), Scale::X4, 32).expect("small");
    assert_eq!(*net.sizes.lock().expect("sizes"), HashSet::from([(20, 50)]));
}

#[test]
fn too_little_context_would_show_the_seams() {
    // The check above is worth something: a stand-in that reaches past
    // CONTEXT does differ when tiled.
    struct Far;
    impl Network for Far {
        fn features(&self, input: Vec<f32>, height: usize, width: usize) -> Result<Vec<f32>, Error> {
            // Each pixel takes the window's mean: an infinite reach.
            let plane = height * width;
            let mean = input[..plane].iter().sum::<f32>() / plane as f32;
            Ok(vec![mean - 0.5; PLANES * plane])
        }
    }
    let image = picture(170, 150);
    let whole = tile::upscale(&Far, &image, Scale::X4, 4096).expect("whole");
    let tiled = tile::upscale(&Far, &image, Scale::X4, 32).expect("tiled");
    assert!(largest_difference(&whole, &tiled) > 0);
}

#[test]
fn two_times_is_four_times_halved_with_lanczos() {
    let image = picture(150, 110);
    let net = Local::new();
    let four = tile::upscale(&net, &image, Scale::X4, 4096).expect("4×");
    let two = tile::upscale(&net, &image, Scale::X2, 40).expect("2×, tiled");
    assert_eq!(two.dimensions(), (300, 220));
    // The library halves the 4× before rounding it to bytes; halving the
    // rounded 4× here differs by that rounding alone.
    let halved = imageops::resize(&four, 300, 220, FilterType::Lanczos3);
    assert!(largest_difference(&two, &halved) <= 1, "{}", largest_difference(&two, &halved));
}

#[test]
fn alpha_is_resampled_and_opaque_stays_opaque() {
    let net = Local::new();
    let opaque = tile::upscale(&net, &picture(40, 30), Scale::X2, 64).expect("opaque");
    assert!(opaque.pixels().all(|pixel| pixel[3] == 255));
    let mut holed = picture(40, 30);
    for y in 0..30 {
        for x in 20..40 {
            holed.get_pixel_mut(x, y)[3] = 0;
        }
    }
    let out = tile::upscale(&net, &holed, Scale::X4, 64).expect("with alpha");
    assert_eq!(out.get_pixel(10, 60)[3], 255, "opaque where it was");
    assert_eq!(out.get_pixel(150, 60)[3], 0, "clear where it was");
}

#[test]
fn the_tile_follows_the_memory() {
    const GB: u64 = 1 << 30;
    assert_eq!(tile::tile_for(Some(64 * GB)), 512);
    assert_eq!(tile::tile_for(Some(8 * GB)), 512);
    assert_eq!(tile::tile_for(Some(6 * GB)), 256);
    assert_eq!(tile::tile_for(Some(2 * GB)), 128);
    assert_eq!(tile::tile_for(None), 256);
    // A tile asked smaller than the least is taken as the least.
    let net = Local::new();
    tile::upscale(&net, &picture(300, 300), Scale::X4, 1).expect("tiled");
    let side = (tile::MIN_TILE + 2 * CONTEXT) as usize;
    assert_eq!(*net.sizes.lock().expect("sizes"), HashSet::from([(side, side)]));
}

/// The values of the `index`th weight of the model in `bytes`.
fn values(bytes: &[u8], index: usize) -> Vec<f32> {
    let tensor = &onnx::initializers(bytes).expect("read")[index];
    bytes[tensor.data.clone()].as_chunks::<4>().0.iter().map(|&bytes| f32::from_le_bytes(bytes)).collect()
}

#[test]
fn denoise_mixes_the_two_weight_sets() {
    let model = |name: &str, values: &[f32], raw: bool| write::model(&[write::tensor(name, values, raw)]);
    let a = model::mix(&model("w", &[1.0, 2.0, -4.0], true), &model("w", &[3.0, 2.0, 4.0], true), 0.25).expect("mixed");
    assert_eq!(values(&a, 0), [2.5, 2.0, 2.0], "0.25 × a + 0.75 × b");
    // Weights in float_data mix the same, in place.
    let listed =
        model::mix(&model("w", &[1.0, 2.0, -4.0], false), &model("w", &[3.0, 2.0, 4.0], false), 0.5).expect("mixed");
    assert_eq!(values(&listed, 0), [2.0, 2.0, 0.0]);
    // Two graphs that aren't the same are refused.
    assert!(model::mix(&model("w", &[1.0], true), &model("v", &[1.0], true), 0.5).is_err());
    assert!(model::mix(&model("w", &[1.0], true), &model("w", &[1.0, 2.0], true), 0.5).is_err());
    assert!(model::mix(&model("w", &[1.0], true), &model("w", &[1.0], false), 0.5).is_err());
    // Two weights in one graph: each mixed, nothing else in the file moved.
    let two = |x: f32| write::model(&[write::tensor("w", &[x, x], true), write::tensor("b", &[x], false)]);
    let mixed = model::mix(&two(1.0), &two(3.0), 0.5).expect("mixed");
    assert_eq!((values(&mixed, 0), values(&mixed, 1)), (vec![2.0, 2.0], vec![2.0]));
    assert_eq!(mixed.len(), two(1.0).len());

    // The real files: either end is one file alone, between is the mix.
    let strong = model::mixed(&models(), 1.0).expect("x4v3");
    let weak = model::mixed(&models(), 0.0).expect("wdn");
    let half = model::mixed(&models(), 0.5).expect("mixed");
    let count = onnx::initializers(&half).expect("read").len();
    assert_eq!(count, 101, "34 convolutions' weights and biases, 33 PReLUs");
    for index in [0, 50, count - 1] {
        let (s, w, h) = (values(&strong, index), values(&weak, index), values(&half, index));
        assert_ne!(s, w, "the two sets differ");
        for ((s, w), h) in s.iter().zip(&w).zip(&h) {
            assert!((0.5 * s + 0.5 * w - h).abs() <= 1e-6);
        }
    }
    // Everything but the weights is the strong file's, byte for byte.
    assert_eq!(half.len(), strong.len());
    let mut weight = vec![false; strong.len()];
    for tensor in onnx::initializers(&strong).expect("read") {
        weight[tensor.data].fill(true);
    }
    let outside =
        |bytes: &[u8]| -> Vec<u8> { bytes.iter().zip(&weight).filter(|(_, w)| !**w).map(|(b, _)| *b).collect() };
    assert_eq!(outside(&half), outside(&strong));
}

#[test]
fn a_model_file_that_isnt_pinned_isnt_run() {
    let dir = std::env::temp_dir().join(format!("zyme-upscaler-pins-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    assert!(matches!(model::mixed(&dir, 1.0), Err(Error::Missing(_))));
    for (name, _) in FILES {
        std::fs::write(dir.join(name), b"not a model").expect("a file");
    }
    let Err(Error::Checksum { expected, .. }) = model::mixed(&dir, 0.5) else { panic!("run unchecked") };
    assert!(FILES.iter().any(|(_, sha)| *sha == expected));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The real model on ONNX Runtime at `options`, or `None` (said on
/// stderr) where its library can't be loaded: CI has none, and the tests
/// that need it are passed over there.
fn on_onnx_runtime(options: Options) -> Option<Upscaler> {
    match Upscaler::open(options) {
        Ok(upscaler) => Some(upscaler),
        Err(Error::Unavailable(why)) => {
            eprintln!("not run: {why}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn the_model_matches_pytorch() {
    // tools/convert.py's reference: PyTorch's whole SRVGGNetCompact (the
    // shuffle and the residual too) on a 24 × 20 picture, rounded to bytes.
    let input = reference("reference.png");
    for (denoise, expected) in [(1.0, "reference-x4-dn1.png"), (0.5, "reference-x4-dn0.5.png")] {
        let Some(upscaler) = on_onnx_runtime(Options { denoise, threads: Some(2) }) else { return };
        let out = upscaler.upscale(&input, Scale::X4, 512).expect("upscaled");
        let difference = largest_difference(&out, &reference(expected));
        assert!(difference <= 1, "denoise {denoise}: off by {difference}");
    }
}

#[test]
fn the_model_tiled_is_the_model_whole() {
    let Some(upscaler) = on_onnx_runtime(Options { threads: Some(2), ..Options::default() }) else { return };
    let image = picture(112, 24);
    for scale in [Scale::X2, Scale::X4] {
        let whole = upscaler.upscale(&image, scale, 512).expect("whole");
        let tiled = upscaler.upscale(&image, scale, 32).expect("tiled");
        let difference = largest_difference(&whole, &tiled);
        assert!(difference <= 1, "{scale:?}: off by {difference}: the engine's rounding at most");
    }
}

/// Without ONNX Runtime's library the Upscaler says it can't run here and
/// why; with it, it loads. Either way, no other engine is tried.
#[test]
fn without_onnx_runtime_it_says_it_cant_run_here() {
    let opened = Upscaler::open(Options { threads: Some(1), ..Options::default() });
    match zyme_onnx::available() {
        Err(_) => {
            let Err(e) = opened else { panic!("ran without ONNX Runtime") };
            assert!(matches!(e, Error::Unavailable(_)), "{e}");
            let said = e.to_string();
            assert!(said.starts_with("the Upscaler can't run here: ONNX Runtime can't be loaded"), "{said}");
            assert!(said.contains("zyme-onnxruntime"), "{said}");
        }
        Ok(()) => assert!(opened.is_ok()),
    }
    let words = Error::Unavailable(zyme_onnx::Unavailable::new("no libonnxruntime.so.1")).to_string();
    assert!(words.contains("can't run here") && words.contains("no libonnxruntime.so.1"), "{words}");
}
