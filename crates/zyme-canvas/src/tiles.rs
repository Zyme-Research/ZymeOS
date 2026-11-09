//! A layer in tiles ([180]): what a brush stroke keeps of the pixels it's
//! about to change (and, for Blur, Noise and Erase, how far each has been
//! revealed and what it's revealed towards), made tile by tile as the
//! brush first reaches each one. Before, the press copied the whole layer,
//! allocated a mask of the same size and blurred or grained all of it:
//! about 130 ms at 4096², however small the stroke.
//!
//! A tile the brush hasn't reached is still as the press found it, so it's
//! read from the layer itself; one it has is read from what it kept.

use std::ops::Range;

use image::RgbaImage;

use crate::rect::Rect;

/// A tile's side in pixels. 64 keeps a tile's kept pixels and its mask
/// (32 KB together) in the cache while a dab works them, and a dab 476
/// pixels across (a 100 px brush on a fitted 4096² canvas) reaches about
/// 64 tiles in 8 rows: enough rows to split across a 4-core machine's
/// threads, few enough tiles that keeping track of them costs nothing.
pub(crate) const TILE: u32 = 64;

/// Tiles over an image `width` × `height`, each made when it's first
/// needed.
pub(crate) struct Grid<T> {
    width: u32,
    height: u32,
    across: u32,
    pub(crate) tiles: Vec<Option<Box<T>>>,
}

impl<T> Grid<T> {
    pub(crate) fn new((width, height): (u32, u32)) -> Grid<T> {
        let (across, down) = (width.div_ceil(TILE), height.div_ceil(TILE));
        Grid { width, height, across, tiles: (0..across * down).map(|_| None).collect() }
    }

    /// Tiles in a row of the grid.
    pub(crate) fn across(&self) -> usize {
        self.across as usize
    }

    /// The columns and rows of the tiles `area` (inside the image) meets.
    pub(crate) fn span(&self, area: Rect) -> (Range<usize>, Range<usize>) {
        let area = area.clip(self.width, self.height);
        if area.is_empty() {
            return (0..0, 0..0);
        }
        let tile = TILE as usize;
        let ((x0, y0), (x1, y1)) = ((area.x0 as usize, area.y0 as usize), (area.x1 as usize, area.y1 as usize));
        (x0 / tile..x1.div_ceil(tile), y0 / tile..y1.div_ceil(tile))
    }

    /// The pixels tile (`tx`, `ty`) covers: `TILE` square, or less at the
    /// image's right and bottom edges.
    pub(crate) fn rect(&self, tx: usize, ty: usize) -> Rect {
        let tile = TILE as i32;
        Rect { x0: tx as i32 * tile, y0: ty as i32 * tile, x1: (tx as i32 + 1) * tile, y1: (ty as i32 + 1) * tile }
            .clip(self.width, self.height)
    }

    /// The tiles `area` meets that haven't been made yet.
    pub(crate) fn missing(&self, area: Rect) -> Vec<(usize, usize)> {
        let (columns, rows) = self.span(area);
        rows.flat_map(|ty| columns.clone().map(move |tx| (tx, ty)))
            .filter(|&(tx, ty)| self.tiles[ty * self.across() + tx].is_none())
            .collect()
    }

    /// How many tiles `area` meets.
    pub(crate) fn count(&self, area: Rect) -> usize {
        let (columns, rows) = self.span(area);
        columns.len() * rows.len()
    }

    pub(crate) fn set(&mut self, (tx, ty): (usize, usize), tile: T) {
        let across = self.across();
        self.tiles[ty * across + tx] = Some(Box::new(tile));
    }

    /// The bounding box of the tiles made so far.
    pub(crate) fn covers(&self) -> Rect {
        let across = self.across();
        (self.tiles.iter().enumerate())
            .filter(|(_, tile)| tile.is_some())
            .fold(Rect::sized(0, 0, 0, 0), |covers, (i, _)| covers.union(self.rect(i % across, i / across)))
    }

    /// `layer` in `rect` as it was before the stroke: the kept pixels
    /// (`before` of each tile made) over the layer's own.
    pub(crate) fn original(&self, layer: &RgbaImage, rect: Rect, before: impl Fn(&T) -> &[[u8; 4]]) -> RgbaImage {
        let rect = rect.clip(self.width, self.height);
        let mut out = crop(layer, rect);
        let (columns, rows) = self.span(rect);
        let stride = (rect.x1 - rect.x0).max(0) as usize;
        let pixels = out.as_chunks_mut::<4>().0;
        for ty in rows {
            for tx in columns.clone() {
                let Some(tile) = self.tiles[ty * self.across() + tx].as_deref() else { continue };
                let at = self.rect(tx, ty);
                let both = at.intersect(rect);
                let side = (at.x1 - at.x0) as usize;
                let run = (both.x1 - both.x0) as usize;
                for y in both.y0..both.y1 {
                    let from = (y - at.y0) as usize * side + (both.x0 - at.x0) as usize;
                    let into = (y - rect.y0) as usize * stride + (both.x0 - rect.x0) as usize;
                    pixels[into..into + run].copy_from_slice(&before(tile)[from..from + run]);
                }
            }
        }
        out
    }
}

/// `image`'s pixels in `rect` (inside it), as an image of their own.
pub(crate) fn crop(image: &RgbaImage, rect: Rect) -> RgbaImage {
    let (width, height) = ((rect.x1 - rect.x0).max(0) as u32, (rect.y1 - rect.y0).max(0) as u32);
    let mut out = Vec::with_capacity(width as usize * height as usize * 4);
    if width > 0 {
        let (stride, run) = (image.width() as usize * 4, width as usize * 4);
        for y in rect.y0..rect.y1 {
            let start = y as usize * stride + rect.x0 as usize * 4;
            out.extend_from_slice(&image.as_raw()[start..start + run]);
        }
    }
    RgbaImage::from_raw(width, height, out).unwrap_or_default()
}

/// `image`'s pixels in `rect` (inside it), row by row.
pub(crate) fn pixels_in(image: &RgbaImage, rect: Rect) -> Vec<[u8; 4]> {
    crop(image, rect).as_chunks::<4>().0.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn the_original_is_the_kept_tiles_over_the_layer() {
        let layer = RgbaImage::from_fn(150, 70, |x, y| Rgba([x as u8, y as u8, 0, 255]));
        let mut grid: Grid<Vec<[u8; 4]>> = Grid::new(layer.dimensions());
        assert_eq!(grid.span(Rect::sized(60, 0, 10, 70)), (0..2, 0..2));
        assert_eq!(grid.rect(2, 1), Rect { x0: 128, y0: 64, x1: 150, y1: 70 });
        for (tx, ty) in grid.missing(Rect::sized(100, 10, 50, 60)) {
            grid.set((tx, ty), vec![[9, 9, 9, 9]; 64 * 64]);
        }
        assert_eq!(grid.covers(), Rect { x0: 64, y0: 0, x1: 150, y1: 70 });
        assert!(grid.missing(Rect::sized(140, 60, 5, 5)).is_empty());
        let original = grid.original(&layer, Rect::sized(50, 5, 30, 4), |tile| tile);
        assert_eq!(original.dimensions(), (30, 4));
        assert_eq!(*original.get_pixel(0, 0), Rgba([50, 5, 0, 255]));
        assert_eq!(*original.get_pixel(13, 3), Rgba([63, 8, 0, 255]));
        assert_eq!(*original.get_pixel(14, 3), Rgba([9, 9, 9, 9]));
    }
}
