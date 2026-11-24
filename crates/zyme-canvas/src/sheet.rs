//! A test sheet ([399]): a brush tried on a plain buffer, with no
//! document, no layer and no undo. The brush designer's Dynamics tab
//! strokes one to show a brush's preset live. Its dabs are the canvas's
//! own: the same curve, spacing and dynamics (`brush::Trail`), the same
//! mask tip scaled once per stroke (`brush::Scaled`), the preset clamped as
//! a tool takes it (`tips::feel`), and each dab added to a coverage the way
//! a revealing brush adds to its mask (source-over, so a stroke saturates
//! at full). What it shows is what Z and Promise lay.
//!
//! Only what a move's dabs reach is worked: their rows, banded onto
//! threads as a revealing brush's tiles are (`brush::in_bands`), and the
//! picture's pixels repainted there, never the whole sheet per dab.

use std::sync::Arc;

use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
use zyme_brush::Preset;

use crate::brush::{self, Dab, Placed, Scaled, Trail};
use crate::rect::Rect;
use crate::{Settings, Stencil, tips};

/// A stroke in progress: its dab's shape and where its dabs fall.
struct Stroke {
    dab: Dab,
    trail: Trail,
}

/// A black sheet a stroke lays white on: its coverage, 0–1 a pixel, and
/// the picture of it, kept in step.
pub struct Sheet {
    width: u32,
    height: u32,
    cover: Vec<f32>,
    pixels: SharedPixelBuffer<Rgb8Pixel>,
    stroke: Option<Stroke>,
}

impl Sheet {
    /// A clear sheet `width` × `height` pixels (a pixel at least each way).
    pub fn new(width: u32, height: u32) -> Sheet {
        let (width, height) = (width.max(1), height.max(1));
        Sheet {
            width,
            height,
            cover: vec![0.0; width as usize * height as usize],
            pixels: SharedPixelBuffer::new(width, height),
            stroke: None,
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// A press at (`x`, `y`) in the sheet's pixels: the sheet clears and a
    /// stroke of `tip` begins, `size` pixels on its longer side, laid by
    /// `preset`'s spacing, flow and dynamics, its randomness `seed`'s.
    /// True if its first dab changed the picture.
    pub fn press(&mut self, tip: &Stencil, preset: &Preset, size: f32, seed: u64, x: f32, y: f32) -> bool {
        let (spacing, flow, dynamics) = tips::feel(preset);
        let settings = Settings { spacing, flow, dynamics, ..Settings::plain(size.max(1.0), 0.0, 1.0, 0.0) };
        let dab = Dab::new(&settings, Some(Arc::new(Scaled::new(tip, settings.size))));
        self.clear();
        self.stroke = Some(Stroke { dab, trail: Trail::new(&settings, seed) });
        self.to(x, y)
    }

    /// The pointer moved to (`x`, `y`) while pressed: the dabs that now
    /// fall. True if they changed the picture; nothing without a press.
    pub fn to(&mut self, x: f32, y: f32) -> bool {
        let Some(stroke) = &mut self.stroke else { return false };
        let dabs = stroke.trail.to(x, y);
        let changed = lay(&mut self.cover, (self.width, self.height), &stroke.dab, &dabs);
        self.paint(changed);
        !changed.is_empty()
    }

    /// The release: the stroke ends and the sheet clears, so the next try
    /// starts clean.
    pub fn release(&mut self) {
        self.stroke = None;
        self.clear();
    }

    /// A stroke is under way.
    pub fn stroking(&self) -> bool {
        self.stroke.is_some()
    }

    /// Back to black.
    pub fn clear(&mut self) {
        self.cover.fill(0.0);
        self.pixels.make_mut_slice().fill(Rgb8Pixel { r: 0, g: 0, b: 0 });
    }

    /// How far each pixel is covered, 0–1, row by row.
    pub fn cover(&self) -> &[f32] {
        &self.cover
    }

    /// The sheet as it shows: black, the stroke white.
    pub fn picture(&self) -> Image {
        Image::from_rgb8(self.pixels.clone())
    }

    /// The picture follows the coverage inside `area`.
    fn paint(&mut self, area: Rect) {
        if area.is_empty() {
            return;
        }
        let width = self.width as usize;
        let pixels = self.pixels.make_mut_slice();
        for y in area.y0 as usize..area.y1 as usize {
            let row = y * width;
            for x in area.x0 as usize..area.x1 as usize {
                let grey = (self.cover[row + x].clamp(0.0, 1.0) * 255.0).round() as u8;
                pixels[row + x] = Rgb8Pixel { r: grey, g: grey, b: grey };
            }
        }
    }
}

/// Lays `dabs`, in their order, on `cover` (`size` its width and height),
/// and returns what they reached. Each dab adds its alpha times its flow,
/// source-over, as a revealing brush adds to its mask; the rows go to
/// threads in bands, every dab's share of a row in the dabs' order.
fn lay(cover: &mut [f32], (wide, high): (u32, u32), dab: &Dab, dabs: &[Placed]) -> Rect {
    let placed: Vec<(&Placed, Rect)> = dabs
        .iter()
        .map(|placed| (placed, Rect::around(placed.x, placed.y, dab.reach(placed)).clip(wide, high)))
        .filter(|(_, area)| !area.is_empty())
        .collect();
    let changed = placed.iter().fold(Rect::sized(0, 0, 0, 0), |changed, (_, area)| changed.union(*area));
    if changed.is_empty() {
        return changed;
    }
    let rows: Vec<(usize, &mut [f32])> = cover
        .chunks_exact_mut(wide as usize)
        .enumerate()
        .skip(changed.y0 as usize)
        .take((changed.y1 - changed.y0) as usize)
        .collect();
    let work: usize = placed.iter().map(|(_, area)| area.size().0 as usize * area.size().1 as usize).sum();
    let per_row = work / rows.len().max(1);
    let placed = &placed;
    brush::in_bands(rows, per_row, |(y, row)| {
        let line = y as i32;
        for &(placed, area) in placed {
            if line < area.y0 || line >= area.y1 {
                continue;
            }
            let dy = y as f32 + 0.5 - placed.y;
            for (x, covered) in row.iter_mut().enumerate().take(area.x1 as usize).skip(area.x0 as usize) {
                if *covered >= 1.0 {
                    continue;
                }
                let alpha = dab.at(x as f32 + 0.5 - placed.x, dy, placed) * placed.flow;
                *covered += alpha * (1.0 - *covered);
            }
        }
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A white square mask: a dab covers its whole footprint.
    fn square() -> Stencil {
        Stencil::new("square", zyme_brush::Mask { width: 64, height: 64, data: vec![u16::MAX; 64 * 64] })
    }

    fn at(sheet: &Sheet, x: usize, y: usize) -> f32 {
        sheet.cover()[y * sheet.size().0 as usize + x]
    }

    /// A stroke lays white along its path and nowhere else, the picture
    /// following, and the release clears it.
    #[test]
    fn a_stroke_lays_white_and_the_release_clears_it() {
        let mut sheet = Sheet::new(200, 100);
        let preset = Preset::default();
        assert!(sheet.press(&square(), &preset, 20.0, 1, 20.0, 50.0));
        for x in [40.0, 60.0, 80.0, 100.0, 120.0] {
            sheet.to(x, 50.0);
        }
        assert!(sheet.stroking());
        assert!(at(&sheet, 20, 50) > 0.99, "under the first dab");
        assert!(at(&sheet, 90, 50) > 0.99, "along the stroke, a sample behind the pointer");
        assert_eq!(at(&sheet, 90, 10), 0.0, "clear beside it");
        assert_eq!(at(&sheet, 190, 50), 0.0, "clear past the pointer");
        let picture = sheet.pixels.as_slice();
        assert_eq!(picture[50 * 200 + 90], Rgb8Pixel { r: 255, g: 255, b: 255 });
        assert_eq!(picture[10 * 200 + 90], Rgb8Pixel { r: 0, g: 0, b: 0 });

        sheet.release();
        assert!(!sheet.stroking());
        assert!(sheet.cover().iter().all(|&c| c == 0.0), "clean for the next try");
        assert!(sheet.pixels.as_slice().iter().all(|p| p.r == 0));
        assert!(!sheet.to(150.0, 50.0), "no stroke without a press");
    }

    /// The preset is laid as a tool lays it: a lower flow covers less, and
    /// scatter moves dabs off the stroke's line.
    #[test]
    fn the_preset_is_what_the_stroke_shows() {
        let stroke = |preset: &Preset| {
            let mut sheet = Sheet::new(300, 200);
            sheet.press(&square(), preset, 10.0, 7, 20.0, 100.0);
            for x in [100.0, 200.0, 280.0] {
                sheet.to(x, 100.0);
            }
            sheet
        };
        let plain = stroke(&Preset::default());
        // Wide apart at a low flow: one dab's worth, not a pile.
        let thin = stroke(&Preset { flow: 0.25, spacing: 2.0, ..Preset::default() });
        assert!(at(&plain, 20, 100) > 0.99);
        assert!((at(&thin, 20, 100) - 0.25).abs() < 0.01, "a quarter flow: {}", at(&thin, 20, 100));
        let scattered = stroke(&Preset { scatter: 4.0, ..Preset::default() });
        let off_line = |sheet: &Sheet| (0..300).filter(|&x| at(sheet, x, 70) > 0.5 || at(sheet, x, 130) > 0.5).count();
        assert_eq!(off_line(&plain), 0);
        assert!(off_line(&scattered) > 0, "scatter moves dabs across the stroke");
    }

    /// The largest size ([400]) on a sheet smaller than it: the tip, scaled
    /// up past its own 64 pixels, is clipped to the sheet and covers it.
    #[test]
    fn a_tip_larger_than_the_sheet_covers_it() {
        let mut sheet = Sheet::new(300, 200);
        assert!(sheet.press(&square(), &Preset::default(), brush::MAX_SIZE, 3, 150.0, 100.0));
        sheet.to(160.0, 100.0);
        assert!(sheet.cover().iter().all(|&c| c > 0.99), "the whole sheet under one dab");
        sheet.release();
        assert!(sheet.cover().iter().all(|&c| c == 0.0));
    }

    /// What a long stroke costs: a big tip at the tightest spacing across
    /// a sheet the size of the designer's, by hand in release:
    /// `cargo test -p zyme-canvas --release -- --ignored a_long_stroke --nocapture`.
    #[test]
    #[ignore = "a measurement, by hand"]
    fn a_long_stroke_costs() {
        let mut sheet = Sheet::new(1200, 1300);
        let preset = Preset { spacing: 0.01, ..Preset::default() };
        let started = std::time::Instant::now();
        sheet.press(&square(), &preset, 300.0, 1, 100.0, 650.0);
        let moves = 200;
        for i in 1..=moves {
            sheet.to(100.0 + i as f32 * 5.0, 650.0 + (i as f32 / 10.0).sin() * 300.0);
        }
        let took = started.elapsed();
        eprintln!("{moves} moves: {took:?}, {:?} a move", took / moves);
    }
}
