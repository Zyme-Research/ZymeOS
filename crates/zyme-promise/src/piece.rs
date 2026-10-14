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

    /// Saves to where it was saved before, or as a new `.zyme` in `folder`.
    pub fn save(&mut self, folder: Option<&Path>) -> Result<PathBuf, String> {
        let path = match (&self.saved_to, folder) {
            (Some(path), _) => path.clone(),
            (None, Some(folder)) => free_name(folder),
            (None, None) => return Err("choose a folder to save in".to_owned()),
        };
        zyme_format::save(&path, &mut self.doc).map_err(|e| e.to_string())?;
        self.saved_to = Some(path.clone());
        self.unsaved = false;
        Ok(path)
    }
}

/// The first `promise-N.zyme` not already in `folder`.
fn free_name(folder: &Path) -> PathBuf {
    (1..)
        .map(|n| folder.join(format!("promise-{n}.{}", zyme_format::EXTENSION)))
        .find(|path| !path.exists())
        .unwrap_or_else(|| folder.join(format!("promise.{}", zyme_format::EXTENSION)))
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
