//! The composition: a `.zyme` document, which layer is being worked on, and
//! the view of it on screen. Only what a gesture changed is flattened again,
//! onto white, the paper.

use std::path::{Path, PathBuf};

use image::RgbaImage;
use image::imageops::{self, FilterType};
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
use zyme_format::{Area, Document, Layer};

use crate::rect::Rect;

/// The canvas, in pixels: 4:5, as Zyme Draw's.
pub const WIDTH: u32 = 1600;
pub const HEIGHT: u32 = 2000;

/// An import lands this large, at most, on each side of the canvas.
const PLACED: f32 = 0.65;

pub struct Piece {
    pub doc: Document,
    /// Index into `doc.layers` (bottom to top) of the layer being worked on.
    pub current: Option<usize>,
    /// Where it was last saved: saving again writes there.
    pub saved_to: Option<PathBuf>,
    /// Changed since it was last saved.
    pub unsaved: bool,
    flat: RgbaImage,
    view: SharedPixelBuffer<Rgb8Pixel>,
    /// What's changed since the view was last drawn, on the canvas.
    dirty: Rect,
}

impl Piece {
    pub fn new() -> Piece {
        Piece {
            doc: Document::new(WIDTH, HEIGHT),
            current: None,
            saved_to: None,
            unsaved: false,
            flat: RgbaImage::new(WIDTH, HEIGHT),
            view: SharedPixelBuffer::new(WIDTH, HEIGHT),
            dirty: Rect::sized(0, 0, WIDTH, HEIGHT),
        }
    }

    pub fn layer(&self) -> Option<&Layer> {
        self.current.and_then(|index| self.doc.layers.get(index))
    }

    pub fn layer_mut(&mut self) -> Option<&mut Layer> {
        self.current.and_then(|index| self.doc.layers.get_mut(index))
    }

    /// Where the current layer covers the canvas.
    pub fn layer_rect(&self) -> Rect {
        self.layer().map_or(Rect::sized(0, 0, 0, 0), |layer| {
            Rect::sized(layer.props.x, layer.props.y, layer.pixels().width(), layer.pixels().height())
        })
    }

    /// Marks `area`, on the canvas, to be drawn again.
    pub fn touch(&mut self, area: Rect) {
        self.dirty = self.dirty.union(area);
    }

    /// Marks `area`, in the current layer's own pixels, to be drawn again.
    pub fn touch_layer(&mut self, area: Rect) {
        let origin = self.layer().map_or((0, 0), |layer| (layer.props.x, layer.props.y));
        self.touch(area.offset(origin.0, origin.1));
    }

    /// Adds an imported image as the top layer, centred, and works on it.
    pub fn place(&mut self, name: String, pixels: RgbaImage, derived_from: String) {
        let mut layer = Layer::new(name, pixels);
        layer.props.x = (WIDTH as i32 - layer.pixels().width() as i32) / 2;
        layer.props.y = (HEIGHT as i32 - layer.pixels().height() as i32) / 2;
        layer.props.derived_from = Some(derived_from);
        self.doc.layers.push(layer);
        self.current = Some(self.doc.layers.len() - 1);
        self.touch(self.layer_rect());
        self.unsaved = true;
    }

    /// The view, if anything has changed since it was last drawn.
    pub fn redraw(&mut self) -> Option<Image> {
        let area = self.dirty.clip(WIDTH, HEIGHT);
        self.dirty = Rect::sized(0, 0, 0, 0);
        if area.is_empty() {
            return None;
        }
        let (x0, y0, x1, y1) = (area.x0 as u32, area.y0 as u32, area.x1 as u32, area.y1 as u32);
        zyme_format::flatten_area(&self.doc, &mut self.flat, Area { x: x0, y: y0, width: x1 - x0, height: y1 - y0 });
        let view = self.view.make_mut_slice();
        for y in y0..y1 {
            for x in x0..x1 {
                let pixel = self.flat.get_pixel(x, y);
                let alpha = u32::from(pixel[3]);
                let over_white = |c: u8| ((u32::from(c) * alpha + 255 * (255 - alpha) + 127) / 255) as u8;
                view[(y * WIDTH + x) as usize] = Rgb8Pixel::new(over_white(pixel[0]), over_white(pixel[1]), over_white(pixel[2]));
            }
        }
        Some(Image::from_rgb8(self.view.clone()))
    }

    /// Saves in place, where it was saved before (`to` is `None`), or as a
    /// whole new `.zyme` at `to`, replacing what's there safely; the piece
    /// then belongs to `to`, so later saves go there. `.zyme` is added to a
    /// name without it. A piece saved somewhere new after being saved
    /// elsewhere records where it came from as its `derived_from`, as the
    /// brush designer does for a brush saved under a new name.
    pub fn save(&mut self, to: Option<&Path>) -> Result<PathBuf, String> {
        let written = match (to, &self.saved_to) {
            (Some(to), saved_to) => {
                let path = zyme_path(to);
                let lineage = self.doc.derived_from.clone();
                if let Some(old) = saved_to.as_ref().filter(|old| **old != path) {
                    self.doc.derived_from = Some(old.display().to_string());
                }
                zyme_format::save_as(&path, &mut self.doc).map(|()| path).inspect_err(|_| self.doc.derived_from = lineage)
            }
            (None, Some(path)) => zyme_format::save(path, &mut self.doc).map(|()| path.clone()),
            (None, None) => return Err("choose where to save".to_owned()),
        };
        let path = written.map_err(|e| e.to_string())?;
        self.saved_to = Some(path.clone());
        self.unsaved = false;
        Ok(path)
    }

    /// What the save dialog offers: where it was saved, or a new name in
    /// `folder` (the output folder) when it hasn't been.
    pub fn suggested(&self, folder: Option<&Path>) -> PathBuf {
        self.saved_to.clone().unwrap_or_else(|| {
            let name = format!("{UNTITLED}.{}", zyme_format::EXTENSION);
            folder.map_or_else(|| PathBuf::from(&name), |folder| folder.join(&name))
        })
    }
}

/// A new piece's name in the save dialog.
const UNTITLED: &str = "untitled";

/// `path`, ending in `.zyme` (any case): as given if it does, else with it
/// added, so `collage.png` saves as `collage.png.zyme`.
pub fn zyme_path(path: &Path) -> PathBuf {
    if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case(zyme_format::EXTENSION)) {
        return path.to_owned();
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(zyme_format::EXTENSION);
    PathBuf::from(name)
}

/// Reads a drawn picture: a raster, or a `.zyme` piece flattened onto a
/// transparent canvas its size, since Promise works one layer at a time.
pub fn read(path: &Path) -> Result<RgbaImage, String> {
    if zyme_io::is_piece(path) {
        return zyme_format::load(path).map(|doc| zyme_format::flatten(&doc)).map_err(|e| e.to_string());
    }
    image::open(path).map(|image| image.to_rgba8()).map_err(|e| e.to_string())
}

/// Scales an imported image to land at most 65% of the canvas on each side,
/// as Zyme Draw places them, keeping its proportions.
pub fn fit(pixels: RgbaImage) -> RgbaImage {
    let (width, height) = (pixels.width() as f32, pixels.height() as f32);
    let scale = (PLACED * WIDTH as f32 / width).min(PLACED * HEIGHT as f32 / height);
    let (to_width, to_height) = ((width * scale).round().max(1.0) as u32, (height * scale).round().max(1.0) as u32);
    if (to_width, to_height) == pixels.dimensions() {
        return pixels;
    }
    imageops::resize(&pixels, to_width, to_height, FilterType::CatmullRom)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn names_end_in_zyme() {
        assert_eq!(zyme_path(Path::new("/p/collage")), Path::new("/p/collage.zyme"));
        assert_eq!(zyme_path(Path::new("/p/collage.zyme")), Path::new("/p/collage.zyme"));
        assert_eq!(zyme_path(Path::new("/p/collage.ZYME")), Path::new("/p/collage.ZYME"));
        assert_eq!(zyme_path(Path::new("/p/collage.png")), Path::new("/p/collage.png.zyme"));
        assert_eq!(Piece::new().suggested(None), Path::new("untitled.zyme"));
        assert_eq!(Piece::new().suggested(Some(Path::new("/z/out"))), Path::new("/z/out/untitled.zyme"));
    }

    #[test]
    fn save_as_makes_a_second_copy_and_later_saves_go_to_it() {
        let dir = std::env::temp_dir().join(format!("zyme-promise-save-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        let mut piece = Piece::new();
        assert!(piece.save(None).is_err(), "nowhere yet");

        piece.place("one".to_owned(), RgbaImage::new(4, 4), "one.png".to_owned());
        let first = piece.save(Some(&dir.join("mine"))).expect("first save");
        assert_eq!(first, dir.join("mine.zyme"));
        assert!(!piece.unsaved);
        assert_eq!(piece.suggested(Some(&dir)), first);

        let second = piece.save(Some(&dir.join("other.zyme"))).expect("save as");
        assert_eq!(piece.saved_to.as_deref(), Some(second.as_path()));

        piece.place("two".to_owned(), RgbaImage::new(4, 4), "two.png".to_owned());
        assert_eq!(piece.save(None).expect("save"), second);
        assert_eq!(zyme_format::load(&second).expect("second").layers.len(), 2);
        assert_eq!(zyme_format::load(&first).expect("first").layers.len(), 1, "the first copy stays as it was");
        let lineage = zyme_format::load_manifest(&second).expect("manifest").derived_from;
        assert_eq!(lineage, Some(first.display().to_string()), "the copy says where it came from");
        assert_eq!(zyme_format::load_manifest(&first).expect("manifest").derived_from, None);

        // Saving over the first replaces it whole.
        piece.save(Some(&first)).expect("replace");
        assert_eq!(zyme_format::load(&first).expect("first").layers.len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }
}
