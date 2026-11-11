//! Selections ([81]): a whole-canvas greyscale mask, white selected, black
//! not, the values between partly selected. It belongs to the canvas, not
//! the piece: it's never saved in `.zyme`, and changing it isn't an undo
//! step (what it does to the pixels is).
//!
//! The mask is the canvas's size, a byte a pixel, as the canvas's other
//! working buffers are (`flat`, `below`): the simplest thing that every
//! later tool can write into, and a whole-canvas mask is 3.2 MB at
//! 1600 × 2000. A tool that makes a selection builds a mask the canvas's
//! size and hands it over with how it meets the one there is (`Combine`:
//! replace, add, subtract, intersect); `Canvas::select` does the rest.
//!
//! On screen the selection is its 50% contour, the edges between pixels on
//! either side of half, as marching ants (`ants`): dashes a few screen
//! pixels long, in two sets the view draws black and white and swaps.

use image::{GrayImage, Luma, RgbaImage};

use crate::rect::Rect;
use crate::reveal;

/// Where a mask is selected enough to count as inside the ants: half.
const HALF: u8 = 128;

/// How a new mask meets the selection there is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combine {
    /// It becomes the selection.
    Replace,
    /// Each pixel is as selected as the more selected of the two.
    Add,
    /// What it selects is taken out, as far as it selects it.
    Subtract,
    /// Each pixel is as selected as the less selected of the two.
    Intersect,
}

/// A selection: a mask the canvas's size, never wholly empty (nothing
/// selected is no selection at all), and what the view needs of it, found
/// once per change.
pub struct Selection {
    mask: GrayImage,
    /// Where it selects anything, on the canvas.
    bounds: Rect,
    /// The 50% contour as straight runs between pixels.
    edges: Vec<Edge>,
}

/// A straight run of the contour, on the lines between pixels: from
/// (`x`, `y`) `length` pixels along x (`across`) or down y.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Edge {
    x: u32,
    y: u32,
    length: u32,
    across: bool,
}

impl Selection {
    /// `mask` as a selection; `None` if it selects nothing.
    pub(crate) fn new(mask: GrayImage) -> Option<Selection> {
        let bounds = selected_bounds(&mask);
        if bounds.is_empty() {
            return None;
        }
        let edges = contour(&mask);
        Some(Selection { mask, bounds, edges })
    }

    /// Everything on a canvas `size` big.
    pub(crate) fn all(size: (u32, u32)) -> Option<Selection> {
        Selection::new(GrayImage::from_pixel(size.0, size.1, Luma([255])))
    }

    /// The mask, the canvas's size.
    pub fn mask(&self) -> &GrayImage {
        &self.mask
    }

    /// The canvas size it was made for.
    pub(crate) fn size(&self) -> (u32, u32) {
        self.mask.dimensions()
    }

    /// Where it selects anything, on the canvas.
    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    /// How selected the canvas pixel (`x`, `y`) is, 0–255; 0 off the canvas.
    pub fn at(&self, x: i32, y: i32) -> u8 {
        match (u32::try_from(x), u32::try_from(y)) {
            (Ok(x), Ok(y)) if x < self.mask.width() && y < self.mask.height() => self.mask.get_pixel(x, y)[0],
            _ => 0,
        }
    }

    /// The other way round: what was selected isn't, and what wasn't is.
    /// `None` when that's nothing (it was everything).
    pub(crate) fn inverted(&self) -> Option<Selection> {
        let mut mask = self.mask.clone();
        mask.iter_mut().for_each(|value| *value = 255 - *value);
        Selection::new(mask)
    }

    /// Softened by a Gaussian blur of `radius` canvas pixels (the Blur
    /// tool's radius, its sigma). The canvas's edge holds what's at it, so
    /// a selection that reaches the edge stays selected there.
    pub(crate) fn feathered(&self, radius: f32) -> Option<Selection> {
        if radius <= 0.0 {
            return Selection::new(self.mask.clone());
        }
        Selection::new(feather(&self.mask, radius))
    }

    /// This selection with `mask` (the same size) met as `how` says; `None`
    /// when nothing is left, or when `mask` is another size.
    pub(crate) fn combined(self, mask: GrayImage, how: Combine) -> Option<Selection> {
        if mask.dimensions() != self.mask.dimensions() {
            return None;
        }
        let mut out = self.mask;
        combine(&mut out, &mask, how);
        Selection::new(out)
    }

    /// The ants, as two sets of path commands in canvas pixels: the
    /// contour cut into dashes `dash` canvas pixels long, every other one
    /// in each set. A dash's set comes from where it is (`x + y`), not
    /// from following the contour round, so the two sets alternate along
    /// every straight run and the view swaps their colours to march.
    pub(crate) fn ants(&self, dash: u32) -> [String; 2] {
        let dash = dash.max(1);
        let mut sets = [String::new(), String::new()];
        for edge in &self.edges {
            let (along, other) = if edge.across { (edge.x, edge.y) } else { (edge.y, edge.x) };
            let end = along + edge.length;
            let mut from = along;
            while from < end {
                let k = (from + other) / dash;
                let to = ((k + 1) * dash - other).min(end);
                let (x0, y0, x1, y1) = if edge.across { (from, other, to, other) } else { (other, from, other, to) };
                sets[(k % 2) as usize].push_str(&format!("M {x0} {y0} L {x1} {y1} "));
                from = to;
            }
        }
        sets
    }
}

/// The dash length, in whole canvas pixels, that's about four screen pixels
/// at `zoom`: a power of two, so it changes only when the zoom crosses an
/// octave and the ants aren't remade at every turn of the wheel.
pub(crate) fn dash(zoom: f32) -> u32 {
    let canvas = (4.0 / zoom.max(f32::EPSILON)).ceil().clamp(1.0, 4096.0) as u32;
    canvas.next_power_of_two()
}

/// `mask` met with `into` (the same size) as `how` says, in place.
pub(crate) fn combine(into: &mut GrayImage, mask: &GrayImage, how: Combine) {
    for (a, &b) in into.iter_mut().zip(mask.iter()) {
        *a = match how {
            Combine::Replace => b,
            Combine::Add => (*a).max(b),
            Combine::Subtract => scale(*a, 255 - b),
            Combine::Intersect => (*a).min(b),
        };
    }
}

/// `a` scaled by `b`, both 0–255 as 0–1, rounded.
fn scale(a: u8, b: u8) -> u8 {
    ((u32::from(a) * u32::from(b) + 127) / 255) as u8
}

/// Clears what `selection` selects of a layer whose pixels are `pixels`
/// with their corner at `at` on the canvas: each pixel's alpha falls by
/// how selected it is. What hangs off the canvas is never selected. The
/// rectangle that changed, in the layer's own pixels.
pub(crate) fn clear(pixels: &mut RgbaImage, at: (i32, i32), selection: &Selection) -> Rect {
    let area = selection.bounds().intersect(Rect::sized(at.0, at.1, pixels.width(), pixels.height()));
    let mut changed = Rect::sized(0, 0, 0, 0);
    if area.is_empty() {
        return changed;
    }
    for y in area.y0..area.y1 {
        for x in area.x0..area.x1 {
            let m = selection.at(x, y);
            let (lx, ly) = ((x - at.0) as u32, (y - at.1) as u32);
            let pixel = pixels.get_pixel_mut(lx, ly);
            let alpha = scale(pixel[3], 255 - m);
            if alpha != pixel[3] {
                pixel[3] = alpha;
                changed = changed.union(Rect::sized(lx as i32, ly as i32, 1, 1));
            }
        }
    }
    changed
}

/// Keeps a change inside `selection` ([208]): `after` is a layer's pixels
/// changed from `before` (the same size, the corner at `at` on the
/// canvas); where nothing is selected they go back to `before`, and on a
/// feathered edge they're mixed between the two by how selected they are.
/// Only `area`, in the layer's own pixels, is looked at. What hangs off
/// the canvas is never selected, so it goes back too. A brush confined to
/// the selection (`Canvas::confined`) and an app's whole-layer change
/// (Promise's ADJUST) both keep inside it through here.
pub fn confine(after: &mut RgbaImage, before: &RgbaImage, at: (i32, i32), selection: &Selection, area: Rect) {
    if after.dimensions() != before.dimensions() {
        return;
    }
    let area = area.intersect(Rect::sized(0, 0, after.width(), after.height()));
    for y in area.y0..area.y1 {
        for x in area.x0..area.x1 {
            let m = selection.at(x + at.0, y + at.1);
            if m == 255 {
                continue;
            }
            let (x, y) = (x as u32, y as u32);
            let was = before.get_pixel(x, y).0;
            let pixel = after.get_pixel_mut(x, y);
            pixel.0 = if m == 0 { was } else { crate::reveal::mix(was, pixel.0, f32::from(m) / 255.0) };
        }
    }
}

/// What `selection` selects of a layer whose pixels are `pixels`, with their
/// corner at `at` on the canvas: those pixels, each as opaque as it is
/// times how selected it is, trimmed to the selection's bounds (within the
/// layer), and where that lies on the canvas. `None` if nothing of the
/// layer is selected, or all of what is is transparent.
pub(crate) fn lift(pixels: &RgbaImage, at: (i32, i32), selection: &Selection) -> Option<(RgbaImage, Rect)> {
    let area = selection.bounds().intersect(Rect::sized(at.0, at.1, pixels.width(), pixels.height()));
    if area.is_empty() {
        return None;
    }
    let (width, height) = ((area.x1 - area.x0) as u32, (area.y1 - area.y0) as u32);
    let mut any = false;
    let lifted = RgbaImage::from_fn(width, height, |x, y| {
        let (cx, cy) = (area.x0 + x as i32, area.y0 + y as i32);
        let mut pixel = *pixels.get_pixel((cx - at.0) as u32, (cy - at.1) as u32);
        pixel[3] = scale(pixel[3], selection.at(cx, cy));
        any |= pixel[3] != 0;
        pixel
    });
    any.then_some((lifted, area))
}

/// What Export as PNG writes of a layer whose pixels are `pixels`, with
/// their corner at `at` on the canvas: with a selection, what it selects of
/// them (`lift`); without one, all of them, what hangs off the canvas too.
/// Either way trimmed to where anything shows, at the layer's own
/// resolution. `None` if nothing does.
pub fn part(pixels: &RgbaImage, at: (i32, i32), selection: Option<&Selection>) -> Option<RgbaImage> {
    match selection {
        Some(selection) => lift(pixels, at, selection).and_then(|(lifted, _)| trim(&lifted)),
        None => trim(pixels),
    }
}

/// `pixels` cut down to the pixels that aren't wholly transparent; `None`
/// if none are.
pub(crate) fn trim(pixels: &RgbaImage) -> Option<RgbaImage> {
    let width = pixels.width() as usize;
    let mut bounds = Rect::sized(0, 0, 0, 0);
    if width == 0 {
        return None;
    }
    for (y, row) in (0..).zip(pixels.as_raw().chunks_exact(width * 4)) {
        let (row, _) = row.as_chunks::<4>();
        let shows = |pixel: &[u8; 4]| pixel[3] != 0;
        let Some(first) = row.iter().position(shows) else { continue };
        let last = row.iter().rposition(shows).unwrap_or(first);
        bounds = bounds.union(Rect { x0: first as i32, y0: y, x1: last as i32 + 1, y1: y + 1 });
    }
    if bounds.is_empty() {
        return None;
    }
    let (x, y) = (bounds.x0 as u32, bounds.y0 as u32);
    let (w, h) = ((bounds.x1 - bounds.x0) as u32, (bounds.y1 - bounds.y0) as u32);
    Some(image::imageops::crop_imm(pixels, x, y, w, h).to_image())
}

/// Where `mask` is anything but 0; empty if nowhere.
fn selected_bounds(mask: &GrayImage) -> Rect {
    let width = mask.width() as usize;
    let mut bounds = Rect::sized(0, 0, 0, 0);
    if width == 0 {
        return bounds;
    }
    for (y, row) in (0..).zip(mask.as_raw().chunks_exact(width)) {
        let Some(first) = row.iter().position(|&m| m != 0) else { continue };
        let last = row.iter().rposition(|&m| m != 0).unwrap_or(first);
        bounds = bounds.union(Rect { x0: first as i32, y0: y, x1: last as i32 + 1, y1: y + 1 });
    }
    bounds
}

/// The lines between pixels where `mask` crosses half, the canvas's edge
/// counting as unselected, as straight runs as long as they go.
fn contour(mask: &GrayImage) -> Vec<Edge> {
    let (width, height) = mask.dimensions();
    let inside = |x: i64, y: i64| {
        x >= 0
            && y >= 0
            && x < i64::from(width)
            && y < i64::from(height)
            && mask.get_pixel(x as u32, y as u32)[0] >= HALF
    };
    let mut edges = Vec::new();
    // Along each line between rows (and above the first, below the last).
    for y in 0..=height {
        let mut run: Option<u32> = None;
        for x in 0..=width {
            let crosses = x < width && inside(i64::from(x), i64::from(y) - 1) != inside(i64::from(x), i64::from(y));
            match (crosses, run) {
                (true, None) => run = Some(x),
                (false, Some(start)) => {
                    edges.push(Edge { x: start, y, length: x - start, across: true });
                    run = None;
                }
                _ => {}
            }
        }
    }
    // Down each line between columns.
    for x in 0..=width {
        let mut run: Option<u32> = None;
        for y in 0..=height {
            let crosses = y < height && inside(i64::from(x) - 1, i64::from(y)) != inside(i64::from(x), i64::from(y));
            match (crosses, run) {
                (true, None) => run = Some(y),
                (false, Some(start)) => {
                    edges.push(Edge { x, y: start, length: y - start, across: false });
                    run = None;
                }
                _ => {}
            }
        }
    }
    edges
}

/// `mask` blurred by a Gaussian of `sigma`: three box blurs each way, as
/// the Blur tool's (`reveal::box_radii`), with the edge's value held past
/// the edge rather than fading out.
pub(crate) fn feather(mask: &GrayImage, sigma: f32) -> GrayImage {
    let (width, height) = (mask.width() as usize, mask.height() as usize);
    let radii = reveal::box_radii(sigma);
    let mut values: Vec<f32> = mask.iter().map(|&m| f32::from(m)).collect();
    let mut line = Vec::with_capacity(width.max(height));
    for row in values.chunks_exact_mut(width.max(1)) {
        for radius in radii {
            line.clear();
            line.extend_from_slice(row);
            box_held(&line, radius, row);
        }
    }
    let mut column = vec![0.0f32; height];
    for x in 0..width {
        for (y, value) in column.iter_mut().enumerate() {
            *value = values[y * width + x];
        }
        for radius in radii {
            line.clear();
            line.extend_from_slice(&column);
            box_held(&line, radius, &mut column);
        }
        for (y, value) in column.iter().enumerate() {
            values[y * width + x] = *value;
        }
    }
    let raw = values.into_iter().map(|v| v.round().clamp(0.0, 255.0) as u8).collect();
    GrayImage::from_raw(mask.width(), mask.height(), raw).unwrap_or_else(|| mask.clone())
}

/// One box blur of `radius` along `line` into `out`, the ends' values held
/// beyond them.
fn box_held(line: &[f32], radius: usize, out: &mut [f32]) {
    let Some(last) = line.len().checked_sub(1) else { return };
    let at = |i: isize| line[i.clamp(0, last as isize) as usize];
    let r = radius as isize;
    let size = (2 * radius + 1) as f32;
    let mut sum: f32 = (-r..=r).map(at).sum();
    for (i, out) in out.iter_mut().enumerate() {
        *out = sum / size;
        let i = i as isize;
        sum += at(i + r + 1) - at(i - r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A canvas `size` with the rectangle `rect` selected.
    fn boxed(size: (u32, u32), rect: Rect) -> Selection {
        let mask = GrayImage::from_fn(size.0, size.1, |x, y| {
            let inside = (rect.x0..rect.x1).contains(&(x as i32)) && (rect.y0..rect.y1).contains(&(y as i32));
            Luma([if inside { 255 } else { 0 }])
        });
        Selection::new(mask).expect("something selected")
    }

    #[test]
    fn nothing_selected_is_no_selection() {
        assert!(Selection::new(GrayImage::new(20, 10)).is_none());
        let all = Selection::all((20, 10)).expect("all");
        assert_eq!(all.bounds(), Rect::sized(0, 0, 20, 10));
        assert!(all.inverted().is_none(), "everything inverted is nothing");
    }

    #[test]
    fn invert_twice_is_the_selection() {
        let a = boxed((40, 30), Rect::sized(5, 6, 10, 7));
        let inverted = a.inverted().expect("the rest");
        assert_eq!(inverted.at(0, 0), 255);
        assert_eq!(inverted.at(7, 8), 0);
        assert!(inverted.inverted().expect("back").mask() == a.mask());
    }

    /// The ants of a rectangle are its outline: each dash on the lines
    /// between pixels, covering the perimeter exactly once.
    #[test]
    fn the_ants_go_round_the_edge() {
        let a = boxed((40, 30), Rect::sized(5, 6, 10, 7));
        let total: u32 = a.edges.iter().map(|edge| edge.length).sum();
        assert_eq!(total, 2 * (10 + 7));
        let [even, odd] = a.ants(2);
        let dashes = |s: &str| s.matches('M').count();
        assert!(dashes(&even) > 0 && dashes(&odd) > 0);
        assert!(even.contains("M 5 6 L 6 6") || odd.contains("M 5 6 L 6 6"), "{even} | {odd}");
        let all = Selection::all((8, 4)).expect("all");
        let total: u32 = all.edges.iter().map(|edge| edge.length).sum();
        assert_eq!(total, 2 * (8 + 4), "everything's ants are the canvas's edge");
    }

    #[test]
    fn the_dash_is_a_power_of_two_about_four_screen_pixels() {
        assert_eq!(dash(1.0), 4);
        assert_eq!(dash(0.36), 16);
        assert_eq!(dash(4.0), 1);
        assert_eq!(dash(16.0), 1);
    }

    /// Feathering softens the edge both ways, keeps the middle and the far
    /// outside, and holds a selection that reaches the canvas's edge.
    #[test]
    fn feather_softens_the_edge() {
        let a = boxed((80, 60), Rect::sized(20, 20, 40, 20));
        let soft = a.feathered(3.0).expect("still selected");
        assert_eq!(soft.at(40, 30), 255, "the middle");
        assert_eq!(soft.at(2, 2), 0, "far outside");
        let (inside, outside) = (soft.at(20, 30), soft.at(19, 30));
        assert!(inside < 255 && inside > 64, "just inside: {inside}");
        assert!(outside > 0 && outside < 192, "just outside: {outside}");
        let all = Selection::all((30, 20)).expect("all").feathered(5.0).expect("all");
        assert!(all.mask().iter().all(|&m| m == 255), "the canvas's edge holds");
    }

    #[test]
    fn masks_combine() {
        let a = boxed((30, 30), Rect::sized(0, 0, 20, 30));
        let b = boxed((30, 30), Rect::sized(10, 0, 20, 30));
        let mask = || b.mask().clone();
        let add = boxed((30, 30), Rect::sized(0, 0, 20, 30)).combined(mask(), Combine::Add).expect("some");
        assert_eq!(add.bounds(), Rect::sized(0, 0, 30, 30));
        let sub = boxed((30, 30), Rect::sized(0, 0, 20, 30)).combined(mask(), Combine::Subtract).expect("some");
        assert_eq!(sub.bounds(), Rect::sized(0, 0, 10, 30));
        let both = boxed((30, 30), Rect::sized(0, 0, 20, 30)).combined(mask(), Combine::Intersect).expect("some");
        assert_eq!(both.bounds(), Rect::sized(10, 0, 10, 30));
        assert!(a.combined(GrayImage::new(30, 30), Combine::Replace).is_none());
    }

    /// Clearing and lifting through a soft mask split each pixel's alpha
    /// between the two, near enough to add back up.
    #[test]
    fn clear_and_lift_split_the_alpha() {
        let mut mask = GrayImage::new(50, 50);
        for x in 10..30 {
            for y in 10..30 {
                mask.put_pixel(x, y, Luma([if x < 20 { 255 } else { 100 }]));
            }
        }
        let selection = Selection::new(mask).expect("some");
        let layer = RgbaImage::from_pixel(30, 30, image::Rgba([10, 20, 30, 200]));
        let at = (5, 5);
        let (lifted, rect) = lift(&layer, at, &selection).expect("lifted");
        assert_eq!(rect, Rect::sized(10, 10, 20, 20), "trimmed to the selection");
        let mut cleared = layer.clone();
        let changed = clear(&mut cleared, at, &selection);
        assert_eq!(changed, Rect::sized(5, 5, 20, 20), "in the layer's own pixels");
        assert_eq!(lifted.get_pixel(0, 0)[3], 200);
        assert_eq!(cleared.get_pixel(5, 5)[3], 0);
        let (l, c) = (lifted.get_pixel(15, 0)[3], cleared.get_pixel(20, 5)[3]);
        assert!((i32::from(l) + i32::from(c) - 200).abs() <= 1, "{l} + {c}");
        assert_eq!(cleared.get_pixel(0, 0)[3], 200, "outside untouched");
        assert!(lift(&layer, (200, 200), &selection).is_none(), "the layer isn't under it");
    }

    /// Export as PNG's part: trimmed to what shows, its alpha the layer's
    /// times the mask, at the layer's resolution, off-canvas pixels kept
    /// with no selection; nothing showing is nothing.
    #[test]
    fn a_part_is_trimmed_to_what_shows() {
        // A 40 × 30 layer at (-10, 5): transparent but for a block at
        // layer (2..12, 4..9), alpha 200, half of it off the canvas.
        let mut layer = RgbaImage::new(40, 30);
        for x in 2..12 {
            for y in 4..9 {
                layer.put_pixel(x, y, image::Rgba([1, 2, 3, 200]));
            }
        }
        let at = (-10, 5);
        let whole = part(&layer, at, None).expect("whole layer");
        assert_eq!(whole.dimensions(), (10, 5), "trimmed, off-canvas kept");
        assert!(whole.pixels().all(|p| p[3] == 200));
        // A selection over canvas (0..50, 0..50) at 100: only the block's
        // on-canvas half, at alpha 200 × 100 / 255.
        let selection = Selection::new(GrayImage::from_pixel(50, 50, Luma([100]))).expect("some");
        let selected = part(&layer, at, Some(&selection)).expect("selected");
        assert_eq!(selected.dimensions(), (2, 5), "canvas x 0..2 is layer x 10..12");
        assert!(selected.pixels().all(|p| p[3] == scale(200, 100) && p[0] == 1));
        // A selection over only transparent pixels: nothing.
        let mut mask = GrayImage::new(50, 50);
        mask.put_pixel(40, 40, Luma([255]));
        assert!(part(&layer, at, Selection::new(mask).as_ref()).is_none());
        assert!(part(&RgbaImage::new(8, 8), (0, 0), None).is_none(), "an empty layer");
        // Partly transparent edges count; wholly transparent ones don't.
        let mut edge = RgbaImage::new(9, 9);
        edge.put_pixel(1, 7, image::Rgba([0, 0, 0, 1]));
        edge.put_pixel(6, 2, image::Rgba([0, 0, 0, 255]));
        assert_eq!(trim(&edge).expect("some").dimensions(), (6, 6));
    }

    /// What a whole 1600 × 2000 canvas costs: making a selection (its
    /// contour), feathering it, and its ants at the fit zoom. Run in
    /// release: `cargo test --release -p zyme-canvas -- --ignored --nocapture selection_timing`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn selection_timing() {
        let ms = |start: std::time::Instant| start.elapsed().as_secs_f64() * 1000.0;
        let start = std::time::Instant::now();
        let a = boxed((1600, 2000), Rect::sized(300, 400, 900, 1100));
        eprintln!("select: {:.1} ms", ms(start));
        let start = std::time::Instant::now();
        let soft = a.feathered(10.0).expect("some");
        eprintln!("feather 10: {:.1} ms", ms(start));
        let start = std::time::Instant::now();
        let ants = soft.ants(dash(0.36));
        eprintln!("ants: {:.2} ms, {} bytes", ms(start), ants[0].len() + ants[1].len());
    }
}
