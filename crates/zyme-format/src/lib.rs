//! The Zyme layered format (`core/file-format.md`).
//!
//! A `.zyme` is a directory: a small mutable manifest saying how the layers
//! stack, plus immutable chunks of pixels named by the BLAKE3 hash of their
//! PNG bytes. It's Git's object model applied to pixels.
//!
//! ```text
//! name.zyme/
//! ├── manifest.json   size, layers bottom to top, lineage
//! └── chunks/
//!     └── <blake3>.png   8-bit RGBA, sRGB, straight alpha; never overwritten
//! ```
//!
//! A layer's pixels are only reachable through [`Layer::pixels_mut`] and
//! [`Layer::set_pixels`], which forget the layer's chunk. That's how saving
//! knows which layers changed: an untouched layer keeps its chunk and costs
//! nothing, a changed one is encoded and hashed into a new chunk.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, Cursor};
use std::path::{Path, PathBuf};

use image::{ImageFormat, Rgb, RgbImage, Rgba};
use serde::{Deserialize, Deserializer, Serialize};

pub use image::RgbaImage;

/// The format version this crate reads and writes.
pub const VERSION: u32 = 1;
/// A bundle's file extension.
pub const EXTENSION: &str = "zyme";

const MANIFEST: &str = "manifest.json";
const CHUNKS: &str = "chunks";

/// How a layer mixes with what's under it. The separable modes of the W3C
/// Compositing and Blending spec that matter for paper and print.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Blend {
    #[default]
    Normal,
    Multiply,
    Screen,
    Darken,
    Lighten,
}

impl Blend {
    /// The blend function B(backdrop, source) on one channel, 0.0–1.0.
    fn apply(self, cb: f32, cs: f32) -> f32 {
        match self {
            Blend::Normal => cs,
            Blend::Multiply => cb * cs,
            Blend::Screen => cb + cs - cb * cs,
            Blend::Darken => cb.min(cs),
            Blend::Lighten => cb.max(cs),
        }
    }
}

/// A mode this crate doesn't know reads as `normal`, so a file from a newer
/// app still opens.
impl<'de> Deserialize<'de> for Blend {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match String::deserialize(deserializer)?.as_str() {
            "multiply" => Blend::Multiply,
            "screen" => Blend::Screen,
            "darken" => Blend::Darken,
            "lighten" => Blend::Lighten,
            _ => Blend::Normal,
        })
    }
}

/// Everything about a layer except its pixels: the same in memory and on disk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerProps {
    pub name: String,
    /// Offset of the layer's top-left corner on the canvas. Either may be
    /// negative, and a layer may run past the canvas: it's clipped on
    /// flatten, never cropped.
    pub x: i32,
    pub y: i32,
    #[serde(default)]
    pub blend: Blend,
    /// 0.0–1.0.
    #[serde(default = "opaque")]
    pub opacity: f32,
    #[serde(default = "shown")]
    pub visible: bool,
    /// Lineage: what this layer came from, as a free string for now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived_from: Option<String>,
}

fn opaque() -> f32 {
    1.0
}

fn shown() -> bool {
    true
}

/// A layer as the manifest records it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManifestLayer {
    #[serde(flatten)]
    pub props: LayerProps,
    /// The chunk's BLAKE3 hash, 64 lowercase hex characters.
    pub chunk: String,
    /// The chunk's size, so a reader can lay out a document without decoding.
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// Format version; always [`VERSION`] when written.
    pub zyme: u32,
    pub width: u32,
    pub height: u32,
    /// Lineage of the whole composition, as a free string for now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived_from: Option<String>,
    /// Bottom to top: the order they're composited in.
    pub layers: Vec<ManifestLayer>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub props: LayerProps,
    pixels: RgbaImage,
    /// The chunk holding `pixels`, while they're unchanged since the last
    /// load or save.
    chunk: Option<String>,
}

impl Layer {
    /// A new, visible, normal, fully opaque layer at the canvas origin.
    pub fn new(name: impl Into<String>, pixels: RgbaImage) -> Self {
        let props = LayerProps {
            name: name.into(),
            x: 0,
            y: 0,
            blend: Blend::Normal,
            opacity: 1.0,
            visible: true,
            derived_from: None,
        };
        Layer { props, pixels, chunk: None }
    }

    pub fn pixels(&self) -> &RgbaImage {
        &self.pixels
    }

    /// The pixels, to change. The layer gets a new chunk on the next save.
    pub fn pixels_mut(&mut self) -> &mut RgbaImage {
        self.chunk = None;
        &mut self.pixels
    }

    /// Replaces the pixels; the size may change. The layer gets a new chunk
    /// on the next save.
    pub fn set_pixels(&mut self, pixels: RgbaImage) {
        self.chunk = None;
        self.pixels = pixels;
    }

    /// The chunk holding these pixels, if they haven't changed since the last
    /// load or save.
    pub fn chunk(&self) -> Option<&str> {
        self.chunk.as_deref()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    pub derived_from: Option<String>,
    /// Bottom to top.
    pub layers: Vec<Layer>,
}

impl Document {
    /// An empty, transparent canvas.
    pub fn new(width: u32, height: u32) -> Self {
        Document { width, height, derived_from: None, layers: Vec::new() }
    }
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Manifest(serde_json::Error),
    Image(image::ImageError),
    /// A format version this crate doesn't know.
    Version(u32),
    /// A chunk is missing, misnamed, damaged, or not the size the manifest says.
    Chunk(String),
    /// A flat format this crate doesn't write.
    Unsupported(PathBuf),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Manifest(e) => write!(f, "manifest: {e}"),
            Error::Image(e) => write!(f, "image: {e}"),
            Error::Version(v) => write!(f, "zyme format version {v} is newer than this app ({VERSION})"),
            Error::Chunk(why) => write!(f, "chunk: {why}"),
            Error::Unsupported(path) => write!(f, "{}: only PNG and JPEG are written", path.display()),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<image::ImageError> for Error {
    fn from(e: image::ImageError) -> Self {
        Error::Image(e)
    }
}

/// Whether `path` is a `.zyme` bundle: a directory with the extension and a
/// manifest.
pub fn is_bundle(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == EXTENSION) && path.join(MANIFEST).is_file()
}

/// Reads only the manifest: layout and lineage, without decoding any pixels.
pub fn load_manifest(dir: &Path) -> Result<Manifest, Error> {
    let manifest: Manifest =
        serde_json::from_reader(BufReader::new(File::open(dir.join(MANIFEST))?)).map_err(Error::Manifest)?;
    if manifest.zyme > VERSION {
        return Err(Error::Version(manifest.zyme));
    }
    // The name becomes a path, so it must be a hash and nothing else.
    if let Some(bad) = manifest.layers.iter().find(|layer| !is_hash(&layer.chunk)) {
        return Err(Error::Chunk(format!("\"{}\" isn't a BLAKE3 hash", bad.chunk)));
    }
    Ok(manifest)
}

/// Reads a bundle: the manifest and every layer's pixels. Each chunk is
/// checked against its hash.
pub fn load(dir: &Path) -> Result<Document, Error> {
    let manifest = load_manifest(dir)?;
    let layers = manifest
        .layers
        .into_iter()
        .map(|entry| {
            let pixels = read_chunk(dir, &entry)?;
            Ok(Layer { props: entry.props, pixels, chunk: Some(entry.chunk) })
        })
        .collect::<Result<_, Error>>()?;
    Ok(Document { width: manifest.width, height: manifest.height, derived_from: manifest.derived_from, layers })
}

/// Opens a `.zyme` bundle, or a flat image (PNG, JPEG) as a one-layer
/// document its own size. A flat image's path becomes its lineage, so
/// importing a scan starts its ancestry.
pub fn open(path: &Path) -> Result<Document, Error> {
    if is_bundle(path) {
        return load(path);
    }
    let pixels = image::open(path)?.to_rgba8();
    let origin = path.display().to_string();
    let name = path.file_stem().map_or_else(|| origin.clone(), |stem| stem.to_string_lossy().into_owned());
    let mut layer = Layer::new(name, pixels);
    layer.props.derived_from = Some(origin.clone());
    let mut doc = Document::new(layer.pixels.width(), layer.pixels.height());
    doc.derived_from = Some(origin);
    doc.layers.push(layer);
    Ok(doc)
}

/// Writes `doc` into `dir`, creating it if needed. Layers changed since the
/// last load or save become new chunks; existing chunks are never
/// overwritten, and chunks no longer referenced stay on disk. The manifest is
/// replaced last and in one rename, so a failed save leaves the old document
/// whole.
pub fn save(dir: &Path, doc: &mut Document) -> Result<(), Error> {
    let chunks = dir.join(CHUNKS);
    fs::create_dir_all(&chunks)?;
    let mut layers = Vec::with_capacity(doc.layers.len());
    for layer in &mut doc.layers {
        // A layer loaded from elsewhere has a chunk that isn't here yet.
        let kept = layer.chunk.take().filter(|hash| chunk_path(dir, hash).is_file());
        let hash = match kept {
            Some(hash) => hash,
            None => write_chunk(dir, &layer.pixels)?,
        };
        layers.push(ManifestLayer {
            props: layer.props.clone(),
            chunk: hash.clone(),
            width: layer.pixels.width(),
            height: layer.pixels.height(),
        });
        layer.chunk = Some(hash);
    }
    let manifest =
        Manifest { zyme: VERSION, width: doc.width, height: doc.height, derived_from: doc.derived_from.clone(), layers };
    let json = serde_json::to_string_pretty(&manifest).map_err(Error::Manifest)?;
    write_atomic(&dir.join(MANIFEST), (json + "\n").as_bytes())
}

/// Writes `doc` as a whole new bundle at `path`, replacing whatever is
/// there: what Save As and a first save do. The new bundle is written beside
/// it under a hidden name first, then swapped in by renames, so a failed
/// save leaves the old piece (or nothing) where it was, never half of
/// either. Every layer gets a chunk in the new bundle, re-encoded if it
/// isn't there.
pub fn save_as(path: &Path, doc: &mut Document) -> Result<(), Error> {
    let fresh = beside(path, "saving");
    // A leftover from a save that crashed; ours, so it can go.
    let _ = fs::remove_dir_all(&fresh);
    if let Err(e) = save(&fresh, doc) {
        let _ = fs::remove_dir_all(&fresh);
        return Err(e);
    }
    swap_in(&fresh, path).map_err(|e| {
        let _ = fs::remove_dir_all(&fresh);
        Error::Io(e)
    })
}

/// Moves `fresh` to `path`. Anything already at `path` is renamed aside
/// first and removed only once `fresh` is in place; if that last rename
/// fails, it's put back.
fn swap_in(fresh: &Path, path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return fs::rename(fresh, path),
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    let old = beside(path, "replaced");
    remove_any(&old);
    fs::rename(path, &old)?;
    if let Err(e) = fs::rename(fresh, path) {
        let _ = fs::rename(&old, path);
        return Err(e);
    }
    // Failing to clear the old one leaves a hidden leftover, not a lost save.
    remove_any(&old);
    Ok(())
}

/// A hidden sibling of `path` for a save in progress: `.name.zyme.<pid>.<what>.zyme`.
/// Ending in the extension makes it a bundle to everything that skips them
/// (an app drawing from its input folder, the file browser), so its chunks
/// never show on their own.
fn beside(path: &Path, what: &str) -> PathBuf {
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or(path.as_os_str()));
    name.push(format!(".{}.{what}.{EXTENSION}", std::process::id()));
    path.with_file_name(name)
}

fn remove_any(path: &Path) {
    let _ = match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(_) => Ok(()),
    };
}

/// Composites the visible layers bottom to top onto a transparent canvas the
/// document's size, in sRGB with straight alpha, as Photoshop, Krita and GIMP
/// do by default.
pub fn flatten(doc: &Document) -> RgbaImage {
    let mut canvas = RgbaImage::new(doc.width, doc.height);
    flatten_area(doc, &mut canvas, Area { x: 0, y: 0, width: doc.width, height: doc.height });
    canvas
}

/// A rectangle on the canvas, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Flattens only `area` of `doc` into `canvas` (which must be the document's
/// size), leaving the rest of it as it was. An app redraws just what a stroke
/// changed this way, and gets the same pixels as [`flatten`].
pub fn flatten_area(doc: &Document, canvas: &mut RgbaImage, area: Area) {
    let x1 = area.x.saturating_add(area.width).min(canvas.width());
    let y1 = area.y.saturating_add(area.height).min(canvas.height());
    let (x0, y0) = (area.x.min(x1), area.y.min(y1));
    for y in y0..y1 {
        for x in x0..x1 {
            canvas.put_pixel(x, y, Rgba([0; 4]));
        }
    }
    let clip = (i64::from(x0), i64::from(y0), i64::from(x1), i64::from(y1));
    for layer in doc.layers.iter().filter(|layer| layer.props.visible && layer.props.opacity > 0.0) {
        composite(canvas, layer, clip);
    }
}

/// Flattens `doc` into a PNG or JPEG, chosen by `path`'s extension. JPEG has
/// no alpha, so it's flattened onto white, the paper.
pub fn export(doc: &Document, path: &Path) -> Result<(), Error> {
    let flat = flatten(doc);
    match ImageFormat::from_path(path)? {
        ImageFormat::Png => flat.save(path)?,
        ImageFormat::Jpeg => onto_white(&flat).save(path)?,
        _ => return Err(Error::Unsupported(path.to_owned())),
    }
    Ok(())
}

/// Composites `layer` onto `canvas` within `clip` (x0, y0, x1, y1).
fn composite(canvas: &mut RgbaImage, layer: &Layer, clip: (i64, i64, i64, i64)) {
    let (x, y) = (i64::from(layer.props.x), i64::from(layer.props.y));
    let (width, height) = (i64::from(layer.pixels.width()), i64::from(layer.pixels.height()));
    let opacity = layer.props.opacity.clamp(0.0, 1.0);
    let columns = x.max(clip.0)..(x + width).min(clip.2);
    for cy in y.max(clip.1)..(y + height).min(clip.3) {
        for cx in columns.clone() {
            // Both are inside their images: the ranges are the intersection.
            let source = *layer.pixels.get_pixel((cx - x) as u32, (cy - y) as u32);
            let backdrop = canvas.get_pixel_mut(cx as u32, cy as u32);
            *backdrop = blend_pixel(layer.props.blend, source, *backdrop, opacity);
        }
    }
}

/// One pixel of W3C "source-over with a blend mode", straight alpha in and out.
fn blend_pixel(mode: Blend, source: Rgba<u8>, backdrop: Rgba<u8>, opacity: f32) -> Rgba<u8> {
    let alpha_s = unit(source[3]) * opacity;
    if alpha_s == 0.0 {
        return backdrop;
    }
    let alpha_b = unit(backdrop[3]);
    let alpha_o = alpha_s + alpha_b * (1.0 - alpha_s);
    Rgba(std::array::from_fn(|i| {
        if i == 3 {
            return byte(alpha_o);
        }
        let (cs, cb) = (unit(source[i]), unit(backdrop[i]));
        // Where there's no backdrop, the source shows unblended.
        let mixed = (1.0 - alpha_b) * cs + alpha_b * mode.apply(cb, cs);
        byte((alpha_s * mixed + (1.0 - alpha_s) * alpha_b * cb) / alpha_o)
    }))
}

fn onto_white(flat: &RgbaImage) -> RgbImage {
    RgbImage::from_fn(flat.width(), flat.height(), |x, y| {
        let pixel = flat.get_pixel(x, y);
        let alpha = unit(pixel[3]);
        Rgb(std::array::from_fn(|i| byte(unit(pixel[i]) * alpha + (1.0 - alpha))))
    })
}

fn unit(value: u8) -> f32 {
    f32::from(value) / 255.0
}

fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn is_hash(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn chunk_path(dir: &Path, hash: &str) -> PathBuf {
    dir.join(CHUNKS).join(format!("{hash}.png"))
}

fn read_chunk(dir: &Path, entry: &ManifestLayer) -> Result<RgbaImage, Error> {
    let bytes = fs::read(chunk_path(dir, &entry.chunk))
        .map_err(|e| Error::Chunk(format!("{} for layer \"{}\": {e}", entry.chunk, entry.props.name)))?;
    if blake3::hash(&bytes).to_hex().as_str() != entry.chunk {
        return Err(Error::Chunk(format!("{} doesn't match its hash: the file is damaged", entry.chunk)));
    }
    let pixels = image::load_from_memory_with_format(&bytes, ImageFormat::Png)?.to_rgba8();
    if pixels.dimensions() != (entry.width, entry.height) {
        return Err(Error::Chunk(format!(
            "{} is {}×{}, the manifest says {}×{}",
            entry.chunk,
            pixels.width(),
            pixels.height(),
            entry.width,
            entry.height
        )));
    }
    Ok(pixels)
}

/// Encodes the pixels as a PNG chunk named by its hash, writing it only if
/// it isn't there already, and returns the hash.
fn write_chunk(dir: &Path, pixels: &RgbaImage) -> Result<String, Error> {
    let mut bytes = Vec::new();
    pixels.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)?;
    let hash = blake3::hash(&bytes).to_hex().to_string();
    let path = chunk_path(dir, &hash);
    if !path.is_file() {
        write_atomic(&path, &bytes)?;
    }
    Ok(hash)
}

/// Writes beside `path` and renames over it, so a reader never sees half a file.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    fs::write(&temp, bytes)?;
    fs::rename(&temp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh bundle path, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("zyme-format-test-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch dir");
            Scratch(dir)
        }

        fn bundle(&self) -> PathBuf {
            self.0.join("test.zyme")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn solid(width: u32, height: u32, rgba: [u8; 4]) -> RgbaImage {
        RgbaImage::from_pixel(width, height, Rgba(rgba))
    }

    fn chunk_count(bundle: &Path) -> usize {
        fs::read_dir(bundle.join(CHUNKS)).expect("chunks").count()
    }

    fn two_layers() -> Document {
        let mut doc = Document::new(4, 3);
        doc.derived_from = Some("a sketch".to_owned());
        doc.layers.push(Layer::new("paper", solid(4, 3, [250, 245, 235, 255])));
        let mut torn = Layer::new("torn map", solid(2, 5, [10, 80, 160, 200]));
        torn.props = LayerProps {
            x: -1,
            y: 1,
            blend: Blend::Multiply,
            opacity: 0.5,
            derived_from: Some("scans/harbour-map.jpg".to_owned()),
            ..torn.props
        };
        doc.layers.push(torn);
        doc
    }

    #[test]
    fn round_trip() {
        let scratch = Scratch::new("round-trip");
        let mut doc = two_layers();
        save(&scratch.bundle(), &mut doc).expect("save");
        assert!(is_bundle(&scratch.bundle()));
        assert_eq!(load(&scratch.bundle()).expect("load"), doc);
    }

    #[test]
    fn unchanged_layers_keep_their_chunk() {
        let scratch = Scratch::new("unchanged");
        let mut doc = two_layers();
        save(&scratch.bundle(), &mut doc).expect("save");
        let paper = doc.layers[0].chunk().map(str::to_owned);
        let torn = doc.layers[1].chunk().map(str::to_owned);

        doc.layers[1].pixels_mut().put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        assert_eq!(doc.layers[1].chunk(), None);
        save(&scratch.bundle(), &mut doc).expect("save again");

        assert_eq!(doc.layers[0].chunk().map(str::to_owned), paper);
        assert_ne!(doc.layers[1].chunk().map(str::to_owned), torn);
        // The old chunk stays: chunks are never deleted by a save.
        assert_eq!(chunk_count(&scratch.bundle()), 3);
    }

    #[test]
    fn identical_layers_share_a_chunk() {
        let scratch = Scratch::new("shared");
        let mut doc = Document::new(2, 2);
        doc.layers.push(Layer::new("a", solid(2, 2, [1, 2, 3, 4])));
        doc.layers.push(Layer::new("b", solid(2, 2, [1, 2, 3, 4])));
        save(&scratch.bundle(), &mut doc).expect("save");
        assert_eq!(chunk_count(&scratch.bundle()), 1);
    }

    #[test]
    fn an_area_flattens_as_the_whole_does() {
        let mut doc = Document::new(6, 5);
        doc.layers.push(Layer::new("under", RgbaImage::from_pixel(6, 5, Rgba([200, 40, 40, 255]))));
        let mut over = Layer::new("over", RgbaImage::from_pixel(3, 3, Rgba([20, 90, 220, 180])));
        over.props.x = 2;
        over.props.y = -1;
        over.props.blend = Blend::Multiply;
        doc.layers.push(over);
        let whole = flatten(&doc);
        let mut part = RgbaImage::from_pixel(6, 5, Rgba([1, 2, 3, 4]));
        flatten_area(&doc, &mut part, Area { x: 1, y: 0, width: 3, height: 9 });
        for (x, y, pixel) in part.enumerate_pixels() {
            let expected = if (1..4).contains(&x) { *whole.get_pixel(x, y) } else { Rgba([1, 2, 3, 4]) };
            assert_eq!(*pixel, expected, "at {x},{y}");
        }
    }

    #[test]
    fn save_as_writes_the_chunks_it_needs() {
        let scratch = Scratch::new("save-as");
        let mut doc = two_layers();
        save(&scratch.bundle(), &mut doc).expect("save");
        let elsewhere = scratch.0.join("copy.zyme");
        save(&elsewhere, &mut doc).expect("save as");
        assert_eq!(load(&elsewhere).expect("load copy"), doc);
    }

    #[test]
    fn missing_and_unknown_fields() {
        let scratch = Scratch::new("fields");
        let mut doc = Document::new(1, 1);
        doc.layers.push(Layer::new("only", solid(1, 1, [9, 9, 9, 255])));
        save(&scratch.bundle(), &mut doc).expect("save");
        let hash = doc.layers[0].chunk().expect("chunk");
        let json = format!(
            r#"{{"zyme": 1, "width": 1, "height": 1, "from_the_future": true,
                "layers": [{{"name": "only", "chunk": "{hash}", "x": 0, "y": 0,
                "width": 1, "height": 1, "blend": "overlay"}}]}}"#
        );
        fs::write(scratch.bundle().join(MANIFEST), json).expect("write manifest");
        let props = &load(&scratch.bundle()).expect("load").layers[0].props;
        assert_eq!(props.blend, Blend::Normal);
        assert_eq!(props.opacity, 1.0);
        assert!(props.visible);
    }

    #[test]
    fn save_as_replaces_a_bundle_whole() {
        let scratch = Scratch::new("replace");
        let bundle = scratch.bundle();
        let mut old = two_layers();
        save(&bundle, &mut old).expect("old piece");
        let mut new = Document::new(2, 2);
        new.layers.push(Layer::new("only", solid(2, 2, [9, 9, 9, 255])));
        save_as(&bundle, &mut new).expect("save as");
        let loaded = load(&bundle).expect("load");
        assert_eq!(loaded.layers.len(), 1);
        assert_eq!(chunk_count(&bundle), 1, "a whole new bundle, not the old one's chunks plus");
        let left: Vec<_> = fs::read_dir(&scratch.0).expect("read").filter_map(Result::ok).map(|e| e.file_name()).collect();
        assert_eq!(left, [std::ffi::OsString::from("test.zyme")], "nothing left beside it");
    }

    #[test]
    fn save_as_carries_chunks_into_a_new_bundle() {
        let scratch = Scratch::new("save-as-copy");
        let first = scratch.bundle();
        let second = scratch.0.join("second.zyme");
        let mut doc = two_layers();
        save(&first, &mut doc).expect("first");
        save_as(&second, &mut doc).expect("second");
        assert_eq!(load(&second).expect("load").layers.len(), 2);
        assert_eq!(load(&first).expect("first stays").layers.len(), 2);
    }

    #[test]
    fn a_failed_save_as_keeps_the_old_piece() {
        let scratch = Scratch::new("save-as-fails");
        let bundle = scratch.bundle();
        let mut old = two_layers();
        save(&bundle, &mut old).expect("old piece");
        // Something that can't be written into sits where the new one goes.
        fs::write(beside(&bundle, "saving"), "in the way").expect("block");
        let mut new = Document::new(2, 2);
        new.layers.push(Layer::new("only", solid(2, 2, [9, 9, 9, 255])));
        assert!(save_as(&bundle, &mut new).is_err());
        assert_eq!(load(&bundle).expect("old piece").layers.len(), 2);
    }

    #[test]
    fn a_failed_swap_puts_the_old_one_back() {
        let scratch = Scratch::new("swap-fails");
        let bundle = scratch.bundle();
        save(&bundle, &mut two_layers()).expect("old piece");
        assert!(swap_in(&scratch.0.join("never-written"), &bundle).is_err());
        assert_eq!(load(&bundle).expect("old piece").layers.len(), 2);
        assert!(!beside(&bundle, "replaced").exists());
    }

    #[test]
    fn newer_versions_are_refused() {
        let scratch = Scratch::new("version");
        let bundle = scratch.bundle();
        fs::create_dir_all(&bundle).expect("bundle");
        fs::write(bundle.join(MANIFEST), r#"{"zyme": 2, "width": 1, "height": 1, "layers": []}"#).expect("write");
        assert!(matches!(load(&bundle), Err(Error::Version(2))));
    }

    #[test]
    fn chunk_names_must_be_hashes() {
        let scratch = Scratch::new("names");
        let bundle = scratch.bundle();
        fs::create_dir_all(&bundle).expect("bundle");
        let json = r#"{"zyme": 1, "width": 1, "height": 1, "layers": [{"name": "x", "chunk": "../../secret",
            "x": 0, "y": 0, "width": 1, "height": 1}]}"#;
        fs::write(bundle.join(MANIFEST), json).expect("write");
        assert!(matches!(load(&bundle), Err(Error::Chunk(_))));
    }

    #[test]
    fn damaged_chunks_are_refused() {
        let scratch = Scratch::new("damaged");
        let mut doc = two_layers();
        save(&scratch.bundle(), &mut doc).expect("save");
        let hash = doc.layers[0].chunk().expect("chunk");
        let other = solid(4, 3, [0, 0, 0, 255]);
        other.save_with_format(chunk_path(&scratch.bundle(), hash), ImageFormat::Png).expect("overwrite");
        assert!(matches!(load(&scratch.bundle()), Err(Error::Chunk(_))));
    }

    #[test]
    fn flatten_blends_and_clips() {
        let mut doc = Document::new(3, 1);
        doc.layers.push(Layer::new("ground", solid(3, 1, [200, 100, 50, 255])));
        let mut over = Layer::new("over", solid(2, 1, [100, 255, 0, 255]));
        over.props.x = 2; // Only its first column lands on the canvas.
        over.props.blend = Blend::Multiply;
        doc.layers.push(over);
        let mut hidden = Layer::new("hidden", solid(3, 1, [0, 0, 0, 255]));
        hidden.props.visible = false;
        doc.layers.push(hidden);

        let flat = flatten(&doc);
        assert_eq!(*flat.get_pixel(0, 0), Rgba([200, 100, 50, 255]));
        // 200·100/255, 100·255/255, 50·0.
        assert_eq!(*flat.get_pixel(2, 0), Rgba([78, 100, 0, 255]));
    }

    #[test]
    fn flatten_opacity_and_empty_backdrop() {
        let mut doc = Document::new(2, 1);
        let mut half = Layer::new("half", solid(1, 1, [255, 0, 0, 255]));
        half.props.opacity = 0.5;
        doc.layers.push(Layer::new("white", solid(1, 1, [255, 255, 255, 255])));
        doc.layers.push(half);
        let mut alone = Layer::new("alone", solid(1, 1, [0, 0, 255, 255]));
        alone.props.x = 1;
        alone.props.blend = Blend::Multiply; // Nothing to multiply with: shows as is.
        doc.layers.push(alone);

        let flat = flatten(&doc);
        assert_eq!(*flat.get_pixel(0, 0), Rgba([255, 128, 128, 255]));
        assert_eq!(*flat.get_pixel(1, 0), Rgba([0, 0, 255, 255]));
    }

    #[test]
    fn flat_images_open_as_one_layer() {
        let scratch = Scratch::new("flat");
        let path = scratch.0.join("scan.png");
        solid(5, 2, [7, 8, 9, 255]).save(&path).expect("write png");
        let doc = open(&path).expect("open");
        assert_eq!((doc.width, doc.height, doc.layers.len()), (5, 2, 1));
        assert_eq!(doc.layers[0].props.name, "scan");
        assert_eq!(doc.layers[0].props.derived_from.as_deref(), Some(path.to_str().expect("utf-8")));
        assert_eq!(doc.derived_from, doc.layers[0].props.derived_from);
    }

    #[test]
    fn export_flattens_jpeg_onto_white() {
        let scratch = Scratch::new("export");
        let mut doc = Document::new(8, 8);
        doc.layers.push(Layer::new("nothing", solid(8, 8, [0, 0, 0, 0])));
        let path = scratch.0.join("out.jpg");
        export(&doc, &path).expect("export");
        let pixel = *image::open(&path).expect("read jpeg").to_rgb8().get_pixel(4, 4);
        assert!(pixel.0.iter().all(|&c| c > 250), "{pixel:?}");
        assert!(matches!(export(&doc, &scratch.0.join("out.bmp")), Err(Error::Unsupported(_))));
    }
}
