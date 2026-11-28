//! A headless run: every picture in a file or a folder upscaled and written
//! into the output folder, as Relay's `--run` contract has it ([50], #84)
//! and `zyme-matte --run` does it.

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use image::{ImageFormat, RgbaImage};
use zyme_upscaler::{Engine, MODEL, Scale, Upscaler, default_tile, tile};

/// What a run was asked to do.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// A picture, a `.zyme` piece, or a folder of them.
    pub from: PathBuf,
    /// Where pictures go: `--out`, or its `io.json` output.
    pub out: Option<PathBuf>,
    pub scale: Scale,
    pub denoise: f32,
    /// `None`: [`default_tile`].
    pub tile: Option<u32>,
    pub threads: Option<usize>,
    /// `--engine`; `None`: ONNX Runtime, falling back to tract.
    pub engine: Option<Engine>,
}

impl Options {
    /// The defaults, run on `from`.
    pub fn new(from: PathBuf) -> Options {
        let load = zyme_upscaler::Options::default();
        Options {
            from,
            out: None,
            scale: Scale::default(),
            denoise: load.denoise,
            tile: None,
            threads: None,
            engine: load.engine,
        }
    }

    /// How the model is loaded for this run.
    pub fn load(&self) -> zyme_upscaler::Options {
        zyme_upscaler::Options { denoise: self.denoise, engine: self.engine, threads: self.threads }
    }

    /// What a picture's `derived` record says made it.
    pub fn how(&self) -> String {
        format!("zyme-upscaler {MODEL} x{} denoise {}", self.scale.factor(), self.denoise)
    }
}

/// The pictures `from` names: itself if it's a picture or a piece, or every
/// picture and piece in it, subfolders included, as an app's input is drawn
/// (`zyme_io::images`, so the subfolders in `skip`, every app's output in
/// `io.json`, are left out), and leaving out anything in `out`, so a run over
/// a folder holding its own output doesn't upscale its results.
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

/// Reads a picture: a raster, or a `.zyme` piece flattened.
pub fn read(path: &Path) -> Result<RgbaImage, String> {
    if zyme_io::is_piece(path) {
        return zyme_format::load(path).map(|doc| zyme_format::flatten(&doc)).map_err(|e| e.to_string());
    }
    image::open(path).map(|image| image.to_rgba8()).map_err(|e| e.to_string())
}

/// `--run -`: the paths read from `lines` (stdin), one a line. A line's
/// trailing `\r` is dropped, and blank lines are skipped; nothing else is
/// trimmed, since a file's name can start or end with a space.
pub fn listed(lines: impl std::io::BufRead) -> std::io::Result<Vec<PathBuf>> {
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

/// Upscales the picture at `path` and writes it into `out` at `stamp`,
/// recording where it came from in `out`'s sidecar. A result over
/// [`tile::LARGE`] on a side is warned about on stderr, and made all the
/// same. A record that can't be written is reported, not a failure.
pub fn one(upscaler: &Upscaler, path: &Path, out: &Path, options: &Options, stamp: &str) -> Result<PathBuf, String> {
    let image = read(path)?;
    let (width, height) = tile::result_size(image.width(), image.height(), options.scale);
    if width > tile::LARGE || height > tile::LARGE {
        eprintln!(
            "zyme-upscaler: {}: the result is {width} × {height}, over {} px on a side; going on",
            path.display(),
            tile::LARGE
        );
    }
    let (file, _) = made(upscaler, &image, path, out, options, stamp)?;
    Ok(file)
}

/// `image`, read from `path`, upscaled and written into `out` at `stamp`
/// with its record, as `--run` and the window both do it. The result is
/// handed back with the file's path, for the window's tile.
pub fn made(
    upscaler: &Upscaler,
    image: &RgbaImage,
    path: &Path,
    out: &Path,
    options: &Options,
    stamp: &str,
) -> Result<(PathBuf, RgbaImage), String> {
    let tile = options.tile.unwrap_or_else(default_tile);
    let result = upscaler.upscale(image, options.scale, tile).map_err(|e| e.to_string())?;
    let file = write(out, &source_name(path), stamp, options.scale, &result)?;
    if let Err(e) = record(out, path, &file, &options.how()) {
        eprintln!("zyme-upscaler: {}: where it came from wasn't recorded: {e}", path.display());
    }
    Ok((file, result))
}

/// The start of every name a picture's result is written under: its file's
/// name without the extension.
pub fn source_name(path: &Path) -> String {
    path.file_stem().map_or_else(|| "upscaled".to_owned(), |stem| stem.to_string_lossy().into_owned())
}

/// Records `written` as made from `source` in `out`'s `.zyme-library.json`,
/// under `derived`, `how` saying the model, scale and denoise.
pub fn record(out: &Path, source: &Path, written: &Path, how: &str) -> std::io::Result<()> {
    let Some(name) = written.file_name() else { return Ok(()) };
    let name = name.to_string_lossy().into_owned();
    zyme_io::record_derived(out, [(name, zyme_io::Derived::new(out, source, how))])
}

/// Writes `picture` as `<source>-<stamp>-x<scale>.png` in `out` (made if
/// missing). A name already taken gets `-2`, `-3`… after the stamp, as
/// Matte's. It goes through a hidden part-file renamed in, so a folder
/// watcher never sees half a file.
pub fn write(out: &Path, source: &str, stamp: &str, scale: Scale, picture: &RgbaImage) -> Result<PathBuf, String> {
    fs::create_dir_all(out).map_err(|e| format!("can't make {}: {e}", out.display()))?;
    let name = |stamp: &str| format!("{source}-{stamp}-x{}.png", scale.factor());
    let stamp = zyme_io::unclaimed(stamp, |stamp| out.join(name(stamp)).exists());
    save(&out.join(name(&stamp)), |file| picture.write_to(file, ImageFormat::Png))
}

/// Writes `path` through a hidden part-file beside it, renamed in once it's
/// whole.
fn save(path: &Path, encode: impl FnOnce(&mut BufWriter<File>) -> image::ImageResult<()>) -> Result<PathBuf, String> {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let part = path.with_file_name(format!(".{name}.part"));
    let written = File::create(&part)
        .map_err(|e| e.to_string())
        .and_then(|file| {
            let mut file = BufWriter::new(file);
            encode(&mut file).map_err(|e| e.to_string())?;
            let file = file.into_inner().map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())
        })
        .and_then(|()| fs::rename(&part, path).map_err(|e| e.to_string()));
    if let Err(e) = written {
        let _ = fs::remove_file(&part);
        return Err(format!("can't write {}: {e}", path.display()));
    }
    Ok(path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-upscaler-run-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    fn listing(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .expect("folder")
            .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn parse(args: &[&str]) -> Result<Option<Options>, String> {
        crate::parse(args.iter().map(|arg| (*arg).to_owned()))
    }

    #[test]
    fn parses_the_run_contract() {
        assert_eq!(
            parse(&["--run", "in", "--out", "o", "--scale", "4", "--denoise", "0.25", "--tile", "128"]),
            Ok(Some(Options {
                out: Some("o".into()),
                scale: Scale::X4,
                denoise: 0.25,
                tile: Some(128),
                ..Options::new("in".into())
            }))
        );
        let plain = parse(&["--run", "in"]).expect("parsed").expect("options");
        assert_eq!(plain, Options::new("in".into()));
        assert_eq!((plain.scale, plain.denoise, plain.engine), (Scale::X2, 0.5, None), "the defaults");
        for (name, engine) in [("ort", Engine::Ort), ("tract", Engine::Tract)] {
            assert_eq!(
                parse(&["--run", "in", "--engine", name]).expect("parsed").expect("options").engine,
                Some(engine)
            );
        }
        assert_eq!(parse(&["--run", "-"]).expect("parsed").expect("options").from, PathBuf::from(crate::STDIN));
        assert_eq!(parse(&["--help"]), Ok(None));
        for bad in [
            &[][..],
            &["--run"],
            &["--run", "in", "--bogus"],
            &["--run", "in", "--scale", "3"],
            &["--run", "in", "--denoise", "1.5"],
            &["--run", "in", "--denoise", "-0.1"],
            &["--run", "in", "--denoise"],
            &["--run", "in", "--tile", "8"],
            &["--run", "in", "--engine", "cuda"],
            &["--run", "in", "--threads", "0"],
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn run_dash_reads_the_paths_from_stdin() {
        let lines = "a.png\r\n\n  \n/pictures/with space.png\n folder \nlast.jpg";
        assert_eq!(
            listed(std::io::Cursor::new(lines)).expect("read"),
            vec![
                PathBuf::from("a.png"),
                PathBuf::from("/pictures/with space.png"),
                PathBuf::from(" folder "),
                PathBuf::from("last.jpg")
            ],
        );
        let root = scratch("stdin");
        fs::create_dir_all(root.join("sub")).expect("folders");
        fs::write(root.join("sub/b.png"), b"").expect("a file");
        let listed = listed(std::io::Cursor::new(format!("{}\n", root.join("sub").display()))).expect("read");
        assert_eq!(inputs(&listed[0], &root.join("out"), &[]).expect("listed"), vec![root.join("sub/b.png")]);
    }

    #[test]
    fn a_folder_gives_its_pictures_but_not_its_own_output() {
        let root = scratch("inputs");
        let out = root.join("out");
        fs::create_dir_all(root.join("sub")).expect("folders");
        fs::create_dir_all(&out).expect("folders");
        for name in ["a.png", "sub/b.jpg", "out/a-20261124-120000-x2.png", "notes.txt"] {
            fs::write(root.join(name), b"").expect("a file");
        }
        assert_eq!(inputs(&root, &out, &[]).expect("listed"), vec![root.join("a.png"), root.join("sub/b.jpg")]);
        assert!(inputs(&root.join("missing"), &out, &[]).is_err());
    }

    #[test]
    fn a_piece_is_flattened() {
        let root = scratch("piece");
        let mut doc = zyme_format::Document::new(4, 3);
        doc.layers.push(zyme_format::Layer::new("one", RgbaImage::from_pixel(4, 3, Rgba([10, 20, 30, 255]))));
        let piece = root.join("p.zyme");
        zyme_format::save(&piece, &mut doc).expect("saved");
        assert_eq!(inputs(&piece, &root.join("out"), &[]).expect("listed"), vec![piece.clone()]);
        assert_eq!(read(&piece).expect("flattened").get_pixel(1, 1).0, [10, 20, 30, 255]);
    }

    #[test]
    fn names_step_aside_and_each_result_records_its_source() {
        let root = scratch("names").canonicalize().expect("canonical");
        let out = root.join("made");
        let source = root.join("cat.png");
        let picture = RgbaImage::from_pixel(4, 2, Rgba([9, 9, 9, 255]));
        let first = write(&out, "cat", "20261124-120000", Scale::X2, &picture).expect("written");
        let second = write(&out, "cat", "20261124-120000", Scale::X2, &picture).expect("written");
        let four = write(&out, "cat", "20261124-120000", Scale::X4, &picture).expect("written");
        assert_eq!(first, out.join("cat-20261124-120000-x2.png"));
        assert_eq!(second, out.join("cat-20261124-120000-2-x2.png"));
        assert_eq!(four, out.join("cat-20261124-120000-x4.png"));
        let options = Options { scale: Scale::X4, denoise: 0.25, ..Options::new(source.clone()) };
        record(&out, &source, &four, &options.how()).expect("recorded");
        let sidecar: serde_json::Value =
            serde_json::from_slice(&fs::read(out.join(zyme_io::LIBRARY_FILE)).expect("the sidecar")).expect("json");
        let entry = &sidecar["derived"]["cat-20261124-120000-x4.png"];
        assert_eq!(entry["from"], source.display().to_string().as_str());
        assert_eq!(entry["how"], "zyme-upscaler realesr-general-x4v3 x4 denoise 0.25");
        assert_eq!(
            listing(&out),
            [
                ".zyme-library.json",
                "cat-20261124-120000-2-x2.png",
                "cat-20261124-120000-x2.png",
                "cat-20261124-120000-x4.png"
            ],
            "no part-files left"
        );
        assert_eq!(image::open(&first).expect("a PNG").to_rgba8(), picture);
    }

    /// The real model, end to end through `one`: a 2× and a 4× written
    /// headless at their sizes, with lineage.
    #[test]
    fn a_run_writes_the_2x_and_the_4x() {
        let root = scratch("one");
        let source = root.join("small.png");
        image::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reference.png"))
            .expect("the reference")
            .save(&source)
            .expect("copied");
        let out = root.join("out");
        let upscaler =
            Upscaler::open(zyme_upscaler::Options { threads: Some(2), ..Default::default() }).expect("the model");
        for (scale, side) in [(Scale::X2, (48, 40)), (Scale::X4, (96, 80))] {
            let options = Options { scale, tile: Some(32), ..Options::new(source.clone()) };
            let file = one(&upscaler, &source, &out, &options, "20261124-120000").expect("upscaled");
            assert_eq!(image::image_dimensions(&file).expect("a PNG"), side);
        }
        let sidecar: serde_json::Value =
            serde_json::from_slice(&fs::read(out.join(zyme_io::LIBRARY_FILE)).expect("the sidecar")).expect("json");
        assert_eq!(sidecar["derived"].as_object().map(serde_json::Map::len), Some(2));
    }
}
