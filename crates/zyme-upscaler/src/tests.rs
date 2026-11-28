//! The library: tiling against the untiled result, the 2× path, the
//! denoise mix, the model's pins, alpha, and the real model against
//! PyTorch's own output (`tests/`, written by `tools/convert.py`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use tract_onnx::pb::{GraphProto, ModelProto, TensorProto, tensor_proto::DataType};

use crate::model::{self, FILES};
use crate::net::PLANES;
use crate::tile::{self, CONTEXT};
use crate::{Engine, Error, Network, Options, Scale, Upscaler, choose};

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
fn a_square_power_of_two_is_split_for_an_engine_that_asks() {
    struct Splits(Local);
    impl Network for Splits {
        fn features(&self, input: Vec<f32>, height: usize, width: usize) -> Result<Vec<f32>, Error> {
            self.0.features(input, height, width)
        }
        fn avoids_square_powers(&self) -> bool {
            true
        }
    }
    let image = picture(256, 256);
    let plain = Local::new();
    let whole = tile::upscale(&plain, &image, Scale::X2, 512).expect("whole");
    assert_eq!(*plain.sizes.lock().expect("sizes"), HashSet::from([(256, 256)]));
    let split = Splits(Local::new());
    let halves = tile::upscale(&split, &image, Scale::X2, 512).expect("in halves");
    let tall = (128 + 2 * CONTEXT) as usize;
    assert_eq!(*split.0.sizes.lock().expect("sizes"), HashSet::from([(tall, 256)]));
    assert_eq!(largest_difference(&whole, &halves), 0);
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

/// A one-initializer model, its values as raw f32s.
fn proto(name: &str, values: &[f32]) -> ModelProto {
    let tensor = TensorProto {
        name: name.to_owned(),
        dims: vec![values.len() as i64],
        data_type: DataType::Float as i32,
        raw_data: values.iter().flat_map(|value| value.to_le_bytes()).collect(),
        ..TensorProto::default()
    };
    ModelProto {
        graph: Some(GraphProto { initializer: vec![tensor], ..GraphProto::default() }),
        ..ModelProto::default()
    }
}

fn values(proto: &ModelProto, index: usize) -> Vec<f32> {
    let tensor = &proto.graph.as_ref().expect("a graph").initializer[index];
    tensor.raw_data.as_chunks::<4>().0.iter().map(|&bytes| f32::from_le_bytes(bytes)).collect()
}

#[test]
fn denoise_mixes_the_two_weight_sets() {
    let mut a = proto("w", &[1.0, 2.0, -4.0]);
    model::mix(&mut a, &proto("w", &[3.0, 2.0, 4.0]), 0.25).expect("mixed");
    assert_eq!(values(&a, 0), [2.5, 2.0, 2.0], "0.25 × a + 0.75 × b");
    // Weights in float_data mix the same, and come out raw.
    let mut listed = proto("w", &[]);
    let tensor = &mut listed.graph.as_mut().expect("a graph").initializer[0];
    tensor.float_data = vec![1.0, 2.0, -4.0];
    tensor.dims = vec![3];
    model::mix(&mut listed, &proto("w", &[3.0, 2.0, 4.0]), 0.5).expect("mixed");
    assert_eq!(values(&listed, 0), [2.0, 2.0, 0.0]);
    // Two graphs that aren't the same are refused.
    assert!(model::mix(&mut proto("w", &[1.0]), &proto("v", &[1.0]), 0.5).is_err());
    assert!(model::mix(&mut proto("w", &[1.0]), &proto("w", &[1.0, 2.0]), 0.5).is_err());

    // The real files: either end is one file alone, between is the mix.
    let strong = model::mixed(&models(), 1.0).expect("x4v3");
    let weak = model::mixed(&models(), 0.0).expect("wdn");
    let half = model::mixed(&models(), 0.5).expect("mixed");
    let count = half.graph.as_ref().expect("a graph").initializer.len();
    assert_eq!(count, 101, "34 convolutions' weights and biases, 33 PReLUs");
    for index in [0, 50, count - 1] {
        let (s, w, h) = (values(&strong, index), values(&weak, index), values(&half, index));
        assert_ne!(s, w, "the two sets differ");
        for ((s, w), h) in s.iter().zip(&w).zip(&h) {
            assert!((0.5 * s + 0.5 * w - h).abs() <= 1e-6);
        }
    }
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

#[test]
fn the_model_matches_pytorch() {
    // tools/convert.py's reference: PyTorch's whole SRVGGNetCompact (the
    // shuffle and the residual too) on a 24 × 20 picture, rounded to bytes.
    let input = reference("reference.png");
    for (denoise, expected) in [(1.0, "reference-x4-dn1.png"), (0.5, "reference-x4-dn0.5.png")] {
        let options = Options { denoise, engine: Some(Engine::Tract), threads: Some(2) };
        let upscaler = Upscaler::open(options).expect("the model");
        let out = upscaler.upscale(&input, Scale::X4, 512).expect("upscaled");
        let difference = largest_difference(&out, &reference(expected));
        assert!(difference <= 1, "denoise {denoise}: off by {difference}");
    }
}

#[test]
fn the_model_tiled_is_the_model_whole() {
    let upscaler = Upscaler::open(Options { engine: Some(Engine::Tract), threads: Some(2), ..Options::default() })
        .expect("the model");
    let image = picture(112, 24);
    let whole = upscaler.upscale(&image, Scale::X4, 512).expect("whole");
    let tiled = upscaler.upscale(&image, Scale::X4, 32).expect("tiled");
    let difference = largest_difference(&whole, &tiled);
    assert!(difference <= 1, "off by {difference}: the engine's rounding at most");
}

/// ONNX Runtime's picture against tract's, where its library loads
/// (`ORT_DYLIB_PATH`, or `zyme-onnxruntime`); passed over where it doesn't,
/// so the tests never need it.
#[test]
fn onnx_runtime_gives_tracts_picture() {
    let on = |engine| Upscaler::open(Options { engine: Some(engine), threads: Some(2), ..Options::default() });
    let ort = match on(Engine::Ort) {
        Ok(ort) => ort,
        Err(Error::Engine(reason)) => {
            eprintln!("ONNX Runtime not here, not compared: {reason}");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    assert_eq!(ort.engine(), Engine::Ort);
    let tract = on(Engine::Tract).expect("the model");
    let image = picture(112, 24);
    for scale in [Scale::X2, Scale::X4] {
        let difference = largest_difference(
            &ort.upscale(&image, scale, 32).expect("ort"),
            &tract.upscale(&image, scale, 32).expect("tract"),
        );
        assert!(difference <= 1, "{scale:?}: off by {difference}");
    }
}

#[test]
fn onnx_runtime_is_the_default_and_tract_takes_over_when_it_is_missing() {
    assert_eq!(Engine::default(), Engine::Ort);
    assert_eq!(Options::default().engine, None);
    let missing = |_: &u8| -> Result<&str, Error> { Err(Error::Engine("no libonnxruntime.so.1".into())) };
    let loads = |_: &u8| -> Result<&str, Error> { Ok("ort") };
    let tract = |_: u8| "tract";

    // The default: ONNX Runtime when it loads, said as no fall-back.
    let chosen = choose(None, 0, loads, tract).expect("chosen");
    assert_eq!((chosen.net, chosen.engine, chosen.fell_back), ("ort", Engine::Ort, None));
    // Without its library: tract, and why.
    let chosen = choose(None, 0, missing, tract).expect("chosen");
    assert_eq!((chosen.net, chosen.engine), ("tract", Engine::Tract));
    assert_eq!(chosen.fell_back.as_deref(), Some("no libonnxruntime.so.1"));
    // A model ONNX Runtime refuses is not a missing runtime: no fall-back.
    let broken = |_: &u8| -> Result<&str, Error> { Err(Error::Model("bad graph".into())) };
    assert!(matches!(choose(None, 0, broken, tract), Err(Error::Model(_))));
}

#[test]
fn an_engine_asked_for_is_the_one_run_or_an_error() {
    let missing = |_: &u8| -> Result<&str, Error> { Err(Error::Engine("no libonnxruntime.so.1".into())) };
    let unused = |_: &u8| -> Result<&str, Error> { panic!("ONNX Runtime tried for --engine tract") };
    let tract = |_: u8| "tract";
    let chosen = choose(Some(Engine::Tract), 0, unused, tract).expect("chosen");
    assert_eq!((chosen.net, chosen.engine, chosen.fell_back), ("tract", Engine::Tract, None));
    let chosen = choose(Some(Engine::Ort), 0, |_: &u8| Ok("ort"), tract).expect("chosen");
    assert_eq!((chosen.net, chosen.engine), ("ort", Engine::Ort));
    // --engine ort without its library is refused, never tract.
    let Err(Error::Engine(reason)) = choose(Some(Engine::Ort), 0, missing, tract) else { panic!("fell back") };
    assert_eq!(reason, "no libonnxruntime.so.1");
}

/// Without the `ort` feature the real call says so, and the default runs.
#[cfg(not(feature = "ort"))]
#[test]
fn a_build_without_onnx_runtime_refuses_it_and_falls_back() {
    let Err(Error::Engine(reason)) = Upscaler::open(Options { engine: Some(Engine::Ort), ..Options::default() }) else {
        panic!("ran without ONNX Runtime")
    };
    assert!(reason.contains("without ONNX Runtime"), "{reason}");
    let upscaler = Upscaler::open(Options { threads: Some(1), ..Options::default() }).expect("the model");
    assert_eq!(upscaler.engine(), Engine::Tract);
    assert!(upscaler.fell_back().is_some_and(|why| why.contains("without ONNX Runtime")));
}
