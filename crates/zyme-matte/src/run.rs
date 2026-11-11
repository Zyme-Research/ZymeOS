//! A headless run: every picture in a file or a folder cut out and written
//! into the output folder, as Relay's `--run` contract has it ([50], #84).

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use image::{GrayImage, ImageFormat, RgbaImage};
use zyme_matte::{Matte, cut};

/// What a run was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// A picture, a `.zyme` piece, or a folder of them.
    pub from: PathBuf,
    /// Where cut-outs go: `--out`, or its `io.json` output.
    pub out: Option<PathBuf>,
    /// A cutout library to write into instead, `~/Zyme/cutouts/<name>`
    /// (`--out` wins).
    pub library: Option<String>,
    /// Write the greyscale mask beside each cut-out.
    pub mask: bool,
    /// Trim each cut-out to its subject.
    pub trim: bool,
}

/// The pictures `from` names: itself if it's a picture or a piece, or every
/// picture and piece in it, subfolders included, as an app's input is drawn
/// (`zyme_io::images`, so the subfolders in `skip`, every app's output in
/// `io.json`, are left out), and leaving out anything in `out`, so a run over
/// a folder holding its own output doesn't cut its cut-outs.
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

/// What one picture became.
#[derive(Debug, PartialEq, Eq)]
pub enum Done {
    /// The files written, the cut-out first.
    Written(Vec<PathBuf>),
    /// The model found no subject to trim to: nothing written.
    Empty,
}

/// Cuts out the picture at `path` and writes it into `out` at `stamp`,
/// recording where each file came from in `out`'s sidecar. A record that
/// can't be written is reported, not a failure: the parts are there.
pub fn one(matte: &Matte, path: &Path, out: &Path, options: &Options, stamp: &str) -> Result<Done, String> {
    let image = read(path)?;
    let mask = matte.mask(&image).map_err(|e| e.to_string())?;
    let Some(cutout) = cut(&image, &mask, options.trim) else { return Ok(Done::Empty) };
    let delivered = deliver(out, path, stamp, &cutout, options.mask.then_some(&mask), matte.model().name())?;
    if let Some(e) = delivered.unrecorded {
        eprintln!("zyme-matte: {}: where it came from wasn't recorded: {e}", path.display());
    }
    Ok(Done::Written(delivered.files))
}

/// What [`deliver`] wrote.
#[derive(Debug, PartialEq, Eq)]
pub struct Delivered {
    /// The files written, the cut-out first.
    pub files: Vec<PathBuf>,
    /// Why where they came from couldn't be recorded, if it couldn't: the
    /// files are there all the same.
    pub unrecorded: Option<String>,
}

/// Writes one cut-out of the picture at `path` (and its mask, if given)
/// into `out` at `stamp` ([`write`]) and records where they came from
/// ([`record`], `how` naming `model`). Both `--run` and the window's Export
/// write through this, so a cut-out is named, written and recorded the same
/// way whichever made it.
pub fn deliver(
    out: &Path,
    path: &Path,
    stamp: &str,
    cutout: &RgbaImage,
    mask: Option<&GrayImage>,
    model: &str,
) -> Result<Delivered, String> {
    let files = write(out, &source_name(path), stamp, cutout, mask)?;
    let unrecorded = record(out, path, &files, model).err().map(|e| e.to_string());
    Ok(Delivered { files, unrecorded })
}

/// The start of every name a picture's cut-out is written under: its file's
/// name without the extension.
pub fn source_name(path: &Path) -> String {
    path.file_stem().map_or_else(|| "matte".to_owned(), |stem| stem.to_string_lossy().into_owned())
}

/// `--run -`: the paths read from `lines` (stdin), one a line, as another
/// command prints them (`find`, another Zyme tool's output). A line's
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

/// Records `written` (the cut-out, then the mask if any) as made from
/// `source` in `out`'s `.zyme-library.json`, under `derived`: `how` is
/// `zyme-matte <model>`, and `zyme-matte <model> mask` for the mask.
pub fn record(out: &Path, source: &Path, written: &[PathBuf], model: &str) -> std::io::Result<()> {
    let entries = written.iter().enumerate().filter_map(|(index, file)| {
        let name = file.file_name()?.to_string_lossy().into_owned();
        let how = if index == 0 { format!("zyme-matte {model}") } else { format!("zyme-matte {model} mask") };
        Some((name, zyme_io::Derived::new(out, source, &how)))
    });
    zyme_io::record_derived(out, entries)
}

/// Writes `cutout` as `<source>-<stamp>.png` in `out` (made if missing),
/// and `mask` as `<source>-<stamp>-mask.png` if given. A name already
/// taken (two pictures with one name, or two runs in one second) gets `-2`,
/// `-3`… after the stamp, as Shotgun's export. Each goes through a hidden
/// part-file renamed in, so a folder watcher never sees half a file.
pub fn write(
    out: &Path,
    source: &str,
    stamp: &str,
    cutout: &RgbaImage,
    mask: Option<&GrayImage>,
) -> Result<Vec<PathBuf>, String> {
    fs::create_dir_all(out).map_err(|e| format!("can't make {}: {e}", out.display()))?;
    let stamp = zyme_io::unclaimed(stamp, |stamp| names(source, stamp).iter().any(|name| out.join(name).exists()));
    let [cutout_name, mask_name] = names(source, &stamp);
    let mut written = vec![save(&out.join(cutout_name), |file| cutout.write_to(file, ImageFormat::Png))?];
    if let Some(mask) = mask {
        written.push(save(&out.join(mask_name), |file| mask.write_to(file, ImageFormat::Png))?);
    }
    Ok(written)
}

/// The cut-out's and the mask's names.
fn names(source: &str, stamp: &str) -> [String; 2] {
    [format!("{source}-{stamp}.png"), format!("{source}-{stamp}-mask.png")]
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
    use image::{Luma, Rgba};
    use zyme_matte::Model;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-matte-run-{name}-{}", std::process::id()));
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

    #[test]
    fn parses_the_run_contract() {
        let parse = |args: &[&str]| crate::parse(args.iter().map(|arg| (*arg).to_owned()));
        assert_eq!(
            parse(&["--run", "in", "--out", "o", "--mask", "--no-trim"]),
            Ok(Some(Options { from: "in".into(), out: Some("o".into()), library: None, mask: true, trim: false }))
        );
        assert_eq!(
            parse(&["--run", "in"]),
            Ok(Some(Options { from: "in".into(), out: None, library: None, mask: false, trim: true }))
        );
        assert_eq!(parse(&["--help"]), Ok(None));
        assert!(parse(&[]).is_err());
        assert!(parse(&["--run"]).is_err());
        assert!(parse(&["--run", "in", "--bogus"]).is_err());
    }

    #[test]
    fn run_dash_reads_the_paths_from_stdin() {
        let parse = |args: &[&str]| crate::parse(args.iter().map(|arg| (*arg).to_owned()));
        assert_eq!(
            parse(&["--run", "-", "--library", "birds"]),
            Ok(Some(Options {
                from: crate::STDIN.into(),
                out: None,
                library: Some("birds".to_owned()),
                mask: false,
                trim: true
            }))
        );
        let lines = "a.png\r\n\n  \n/pictures/with space.png\n folder \nlast.jpg";
        assert_eq!(
            listed(std::io::Cursor::new(lines)).expect("read"),
            vec![
                PathBuf::from("a.png"),
                PathBuf::from("/pictures/with space.png"),
                PathBuf::from(" folder "),
                PathBuf::from("last.jpg")
            ],
            "one a line, CRs and blank lines dropped, nothing else trimmed"
        );
        assert!(listed(std::io::Cursor::new("")).expect("read").is_empty());
        // Each line is walked as --run walks its argument.
        let root = scratch("stdin");
        fs::create_dir_all(root.join("sub")).expect("folders");
        fs::write(root.join("sub/b.png"), b"").expect("a file");
        let listed = listed(std::io::Cursor::new(format!("{}\n", root.join("sub").display()))).expect("read");
        assert_eq!(inputs(&listed[0], &root.join("out"), &[]).expect("listed"), vec![root.join("sub/b.png")]);
    }

    #[test]
    fn library_writes_into_the_cutouts_folder_unless_out_is_given() {
        let parse = |args: &[&str]| crate::parse(args.iter().map(|arg| (*arg).to_owned()));
        let zyme = Path::new("/home/me/Zyme");
        let options = parse(&["--run", "in", "--library", "test"]).expect("parsed").expect("options");
        assert_eq!(options.library.as_deref(), Some("test"));
        assert_eq!(crate::chosen(&options, Some(zyme)), Ok(Some(zyme.join("cutouts/test"))));
        assert!(crate::chosen(&options, None).is_err(), "no home folder: it says so");

        let both = parse(&["--run", "in", "--library", "test", "--out", "o"]).expect("parsed").expect("options");
        assert_eq!(crate::chosen(&both, Some(zyme)), Ok(Some("o".into())), "--out wins");
        let neither = parse(&["--run", "in"]).expect("parsed").expect("options");
        assert_eq!(crate::chosen(&neither, Some(zyme)), Ok(None), "io.json's output");

        assert!(parse(&["--run", "in", "--library"]).is_err());
        for name in ["", "..", ".", "a/b", "/abs", "a\\b", "  "] {
            assert!(parse(&["--run", "in", "--library", name]).is_err(), "{name:?} is a path, not a name");
        }
    }

    #[test]
    fn every_part_records_where_it_came_from() {
        let root = scratch("record").canonicalize().expect("canonical");
        let library = root.join("Zyme/cutouts/test");
        let source = root.join("in/cat.png");
        fs::create_dir_all(source.parent().expect("in")).expect("in");
        disc(40, 30).save(&source).expect("a picture");
        let cutout = RgbaImage::from_pixel(3, 2, Rgba([9, 9, 9, 255]));
        let mask = GrayImage::from_pixel(3, 2, Luma([255]));
        let written = write(&library, "cat", "20261103-120000", &cutout, Some(&mask)).expect("written");
        record(&library, &source, &written, "u2netp").expect("recorded");

        let sidecar: serde_json::Value =
            serde_json::from_slice(&fs::read(library.join(zyme_io::LIBRARY_FILE)).expect("the sidecar")).expect("json");
        let from = source.display().to_string();
        assert_eq!(sidecar["derived"]["cat-20261103-120000.png"]["from"], from.as_str());
        assert_eq!(sidecar["derived"]["cat-20261103-120000.png"]["how"], "zyme-matte u2netp");
        assert_eq!(sidecar["derived"]["cat-20261103-120000-mask.png"]["how"], "zyme-matte u2netp mask");
        assert_eq!(
            listing(&library),
            [".zyme-library.json", "cat-20261103-120000-mask.png", "cat-20261103-120000.png"],
            "no part-files left"
        );
        // A second run adds to the record rather than replacing it.
        let again = write(&library, "cat", "20261103-120000", &cutout, None).expect("written");
        record(&library, &source, &again, "u2netp").expect("recorded");
        let sidecar: serde_json::Value =
            serde_json::from_slice(&fs::read(library.join(zyme_io::LIBRARY_FILE)).expect("the sidecar")).expect("json");
        assert_eq!(sidecar["derived"].as_object().map(serde_json::Map::len), Some(3));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn names_follow_the_stamp_and_step_aside_from_taken_ones() {
        let out = scratch("names").join("made");
        let cutout = RgbaImage::from_pixel(3, 2, Rgba([9, 9, 9, 255]));
        let mask = GrayImage::from_pixel(3, 2, Luma([255]));
        let first = write(&out, "cat", "20261027-120000", &cutout, None).expect("written");
        assert_eq!(first, vec![out.join("cat-20261027-120000.png")]);
        // The same second again: -2, and the mask beside it.
        let second = write(&out, "cat", "20261027-120000", &cutout, Some(&mask)).expect("written");
        assert_eq!(second, vec![out.join("cat-20261027-120000-2.png"), out.join("cat-20261027-120000-2-mask.png")]);
        // A mask alone taking a name is enough to step aside.
        fs::write(out.join("dog-20261027-120000-mask.png"), b"").expect("a stray mask");
        let third = write(&out, "dog", "20261027-120000", &cutout, None).expect("written");
        assert_eq!(third, vec![out.join("dog-20261027-120000-2.png")]);
        assert_eq!(
            listing(&out),
            [
                "cat-20261027-120000-2-mask.png",
                "cat-20261027-120000-2.png",
                "cat-20261027-120000.png",
                "dog-20261027-120000-2.png",
                "dog-20261027-120000-mask.png",
            ],
            "no part-files left"
        );
        let read = image::open(out.join("cat-20261027-120000.png")).expect("a PNG").to_rgba8();
        assert_eq!(read, cutout);
    }

    #[test]
    fn a_folder_gives_its_pictures_but_not_its_own_output() {
        let root = scratch("inputs");
        let out = root.join("out");
        fs::create_dir_all(root.join("sub")).expect("folders");
        fs::create_dir_all(&out).expect("folders");
        for name in ["a.png", "sub/b.jpg", "out/a-20261027-120000.png", "notes.txt"] {
            fs::write(root.join(name), b"").expect("a file");
        }
        assert_eq!(inputs(&root, &out, &[]).expect("listed"), vec![root.join("a.png"), root.join("sub/b.jpg")]);
        assert_eq!(
            inputs(&root.join("notes.txt"), &out, &[]).expect("listed"),
            vec![root.join("notes.txt")],
            "a file is taken as asked"
        );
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

    /// A dark disc on a light ground.
    fn disc(width: u32, height: u32) -> RgbaImage {
        let (cx, cy, r) = (width as f32 / 2.0, height as f32 / 2.0, width.min(height) as f32 / 4.0);
        RgbaImage::from_fn(width, height, |x, y| {
            if (x as f32 - cx).hypot(y as f32 - cy) < r { Rgba([170, 30, 30, 255]) } else { Rgba([235, 235, 230, 255]) }
        })
    }

    // Needs the model's weights: downloaded into the platform cache the
    // first time (4.6 MB). Run with `cargo test -p zyme-matte -- --ignored`.
    #[test]
    #[ignore = "downloads the model weights on first run"]
    fn a_folder_run_writes_trimmed_cutouts_and_masks() {
        let root = scratch("folder");
        let out = root.join("cut");
        disc(400, 300).save(root.join("wide.png")).expect("a picture");
        disc(300, 400).save(root.join("tall.png")).expect("a picture");
        let matte = Matte::open(Model::default(), |line| eprintln!("{line}")).expect("the model");
        let options = Options { from: root.clone(), out: Some(out.clone()), library: None, mask: true, trim: true };
        for path in inputs(&root, &out, &[]).expect("listed") {
            let Done::Written(files) = one(&matte, &path, &out, &options, "20261027-120000").expect("cut out") else {
                panic!("no subject in {}", path.display())
            };
            let cutout = image::open(&files[0]).expect("the cut-out").to_rgba8();
            let mask = image::open(&files[1]).expect("the mask").to_luma8();
            let full = read(&path).expect("the picture").dimensions();
            assert_eq!(mask.dimensions(), full, "the mask is the picture's size");
            // Trimmed to about the disc (a quarter of the short side in radius).
            let side = full.0.min(full.1);
            assert!(cutout.width() < full.0 && cutout.height() < full.1, "{:?} from {full:?}", cutout.dimensions());
            assert!(cutout.width() >= side / 2 - 4 && cutout.height() >= side / 2 - 4, "{:?}", cutout.dimensions());
            assert!(cutout.get_pixel(cutout.width() / 2, cutout.height() / 2).0[3] > 200);
            assert!(cutout.get_pixel(0, 0).0[3] < 128, "the trimmed corner is outside the disc");
        }
        assert_eq!(
            listing(&out),
            [
                ".zyme-library.json",
                "tall-20261027-120000-mask.png",
                "tall-20261027-120000.png",
                "wide-20261027-120000-mask.png",
                "wide-20261027-120000.png"
            ]
        );
        // --no-trim keeps the full size.
        let options = Options { trim: false, mask: false, ..options };
        let Done::Written(files) =
            one(&matte, &root.join("wide.png"), &out, &options, "20261027-120001").expect("cut out")
        else {
            panic!("no subject")
        };
        assert_eq!(image::open(&files[0]).expect("the cut-out").to_rgba8().dimensions(), (400, 300));
    }
}
