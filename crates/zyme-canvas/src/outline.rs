//! The hand-made selection tools ([82]): **Marquee** (a rectangle or an
//! ellipse dragged corner to corner) and **Lasso** (freehand, dragged; or a
//! polygon, clicked point by point). Each draws an outline on the canvas,
//! and when it's done the outline is filled into a mask the canvas's size
//! (`Outline::mask`), softened as its tool's settings say (`Finish`:
//! anti-aliased, feathered), and handed to `Canvas::select` with how it
//! meets the selection there is (`Combine`, from the modifiers at the
//! press).
//!
//! The modes are enums each tool switches between in its settings
//! (`Shape`, `Trace`); [84]'s magnetic lasso is the third `Trace` and a
//! third `Form` (`magnetic`), filled the same way.
//!
//! While it's being drawn the outline shows as ants of its own
//! (`Outline::dashes`): the same black and white dashes as the selection's,
//! so it reads as a selection to be.

use image::GrayImage;

use crate::magnetic::{Magnet, Magnetic};
use crate::selection::{self, Combine};

/// A drag smaller than this on screen, both ways, is a click, not a
/// selection (`core/app-feel.md` §3.1). Screen pixels, so it's the hand's
/// jitter at any zoom.
pub(crate) const CLICK: f32 = 6.0;

/// Sub-scanlines per pixel row when anti-aliasing; across each one the
/// coverage is exact.
const SAMPLES: u32 = 4;

/// Marquee's shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    #[default]
    Rectangle,
    Ellipse,
}

impl Shape {
    /// In the order of the settings' switch.
    pub const ALL: [Shape; 2] = [Shape::Rectangle, Shape::Ellipse];

    pub fn name(self) -> &'static str {
        match self {
            Shape::Rectangle => "Rectangle",
            Shape::Ellipse => "Ellipse",
        }
    }
}

/// Lasso's ways of tracing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Trace {
    /// Dragged: the outline follows the pointer, and the release closes it
    /// with a straight line back to the start.
    #[default]
    Freehand,
    /// Clicked: each click adds a corner; a click on the first, or Enter,
    /// closes it.
    Polygon,
    /// Moved: the outline snaps to the strongest edge near the pointer
    /// between anchors that drop as it goes (`magnetic`); a click anchors,
    /// a click on the start or Enter closes it.
    Magnetic,
}

impl Trace {
    /// In the order of the settings' switch.
    pub const ALL: [Trace; 3] = [Trace::Freehand, Trace::Polygon, Trace::Magnetic];

    pub fn name(self) -> &'static str {
        match self {
            Trace::Freehand => "Freehand",
            Trace::Polygon => "Polygon",
            Trace::Magnetic => "Magnetic",
        }
    }
}

/// What every selection tool does to the mask it makes: its edge
/// anti-aliased (each pixel as selected as the outline covers it) or hard
/// (selected or not, by its centre), then feathered by `feather` canvas
/// pixels (a Gaussian, as Feather's), 0 for none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finish {
    pub feather: f32,
    pub anti_alias: bool,
}

impl Default for Finish {
    fn default() -> Finish {
        Finish { feather: 0.0, anti_alias: true }
    }
}

/// The Marquee tool's settings.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Marquee {
    pub shape: Shape,
    pub finish: Finish,
}

/// The Lasso tool's settings; `magnet` is the magnetic mode's width and
/// contrast.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lasso {
    pub trace: Trace,
    pub finish: Finish,
    pub magnet: Magnet,
}

/// An outline being drawn, in canvas pixels, and how the mask it makes
/// will meet the selection.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Outline {
    pub how: Combine,
    form: Form,
    /// Shift was down at the press (it meant Add) and hasn't been let go
    /// since: it constrains a marquee only once it's pressed again.
    shift_from_press: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Form {
    /// From one corner to the other; square or round when constrained.
    Marquee { shape: Shape, from: (f32, f32), to: (f32, f32), constrain: bool },
    /// Every point the drag passed, a step apart.
    Freehand(Vec<(f32, f32)>),
    /// The corners clicked so far, and where the pointer is, which the next
    /// side runs to.
    Polygon { points: Vec<(f32, f32)>, hover: Option<(f32, f32)> },
    /// A live wire along the layer's edges, between anchors.
    Magnetic(Box<Magnetic>),
}

impl Outline {
    /// A marquee pressed at `at`; `shift` is Shift at the press.
    pub(crate) fn marquee(shape: Shape, at: (f32, f32), how: Combine, shift: bool) -> Outline {
        Outline { how, form: Form::Marquee { shape, from: at, to: at, constrain: false }, shift_from_press: shift }
    }

    /// A freehand lasso pressed at `at`.
    pub(crate) fn freehand(at: (f32, f32), how: Combine) -> Outline {
        Outline { how, form: Form::Freehand(vec![at]), shift_from_press: false }
    }

    /// A polygon lasso's first corner, clicked at `at`.
    pub(crate) fn polygon(at: (f32, f32), how: Combine) -> Outline {
        Outline { how, form: Form::Polygon { points: vec![at], hover: None }, shift_from_press: false }
    }

    /// A magnetic lasso, started at its first click.
    pub(crate) fn magnetic(magnetic: Magnetic, how: Combine) -> Outline {
        Outline { how, form: Form::Magnetic(Box::new(magnetic)), shift_from_press: false }
    }

    /// The magnetic lasso, if it's one: the canvas moves it on itself,
    /// since it needs the zoom and the lasso's settings.
    pub(crate) fn as_magnetic(&mut self) -> Option<&mut Magnetic> {
        match &mut self.form {
            Form::Magnetic(magnetic) => Some(magnetic),
            _ => None,
        }
    }

    /// A polygon lasso's last corner taken off (Backspace), while it has
    /// one past its first. True if one came off.
    pub(crate) fn unpoint(&mut self) -> bool {
        match &mut self.form {
            Form::Polygon { points, .. } if points.len() > 1 => points.pop().is_some(),
            _ => false,
        }
    }

    pub(crate) fn is_marquee(&self) -> bool {
        matches!(self.form, Form::Marquee { .. })
    }

    /// It's open between presses until it's closed: a polygon or a
    /// magnetic lasso.
    pub(crate) fn is_open(&self) -> bool {
        matches!(self.form, Form::Polygon { .. } | Form::Magnetic(_))
    }

    /// The press goes on to (`x`, `y`): a marquee's far corner (constrained
    /// while Shift is held, once it's been pressed since the press), a
    /// freehand's next point if it's `step` canvas pixels from the last, or
    /// the polygon's newest corner.
    pub(crate) fn to(&mut self, x: f32, y: f32, shift: bool, step: f32) {
        if !shift {
            self.shift_from_press = false;
        }
        let constrained = shift && !self.shift_from_press;
        match &mut self.form {
            Form::Marquee { to, constrain, .. } => {
                *to = (x, y);
                *constrain = constrained;
            }
            Form::Freehand(points) => {
                let far = points.last().is_none_or(|&(px, py)| (x - px).hypot(y - py) >= step);
                if far {
                    points.push((x, y));
                }
            }
            Form::Polygon { points, hover } => {
                if let Some(last) = points.last_mut() {
                    *last = (x, y);
                }
                *hover = None;
            }
            Form::Magnetic(_) => {}
        }
    }

    /// The pointer is at (`x`, `y`) between a polygon's clicks.
    pub(crate) fn hover(&mut self, x: f32, y: f32) {
        if let Form::Polygon { hover, .. } = &mut self.form {
            *hover = Some((x, y));
        }
    }

    /// A polygon's click at (`x`, `y`): true if it's on the first corner
    /// (within `reach` canvas pixels) of a polygon with three or more, which
    /// closes it; otherwise it adds a corner there.
    pub(crate) fn click(&mut self, x: f32, y: f32, reach: f32) -> bool {
        let Form::Polygon { points, hover } = &mut self.form else { return false };
        *hover = None;
        let closes = points.len() >= 3 && points.first().is_some_and(|&(fx, fy)| (x - fx).hypot(y - fy) <= reach);
        if !closes {
            points.push((x, y));
        }
        closes
    }

    /// The outline as a closed shape, its corners in canvas pixels: what's
    /// filled. A polygon's pointer isn't part of it.
    pub(crate) fn shape(&self) -> Vec<(f32, f32)> {
        match &self.form {
            Form::Marquee { shape, from, to, constrain } => {
                let (x0, y0, x1, y1) = corners(*from, *to, *constrain);
                match shape {
                    Shape::Rectangle => vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)],
                    Shape::Ellipse => ellipse(x0, y0, x1, y1),
                }
            }
            Form::Freehand(points) | Form::Polygon { points, .. } => points.clone(),
            Form::Magnetic(magnetic) => magnetic.points(),
        }
    }

    /// It's too small to be a selection at `zoom`: under `CLICK` screen
    /// pixels both ways, or fewer than three corners.
    pub(crate) fn is_click(&self, zoom: f32) -> bool {
        let shape = self.shape();
        if shape.len() < 3 {
            return true;
        }
        let (x0, y0, x1, y1) = extent(&shape);
        (x1 - x0) * zoom < CLICK && (y1 - y0) * zoom < CLICK
    }

    /// The mask it makes on a canvas `size` big, finished as `finish` says.
    pub(crate) fn mask(&self, size: (u32, u32), finish: Finish) -> GrayImage {
        let mask = fill(size, &self.shape(), finish.anti_alias);
        if finish.feather > 0.0 { selection::feather(&mask, finish.feather) } else { mask }
    }

    /// The outline as it's drawn now, as ants: two sets of path commands in
    /// canvas pixels, dashes `dash` canvas pixels long, every other one in
    /// each set. A marquee is closed; a lasso is open, a polygon running on
    /// to the pointer.
    pub(crate) fn dashes(&self, dash: f32) -> [String; 2] {
        let (mut line, closed) = match &self.form {
            Form::Marquee { .. } => (self.shape(), true),
            Form::Freehand(points) => (points.clone(), false),
            Form::Polygon { points, hover } => (points.iter().copied().chain(*hover).collect(), false),
            Form::Magnetic(magnetic) => (magnetic.points(), false),
        };
        if closed && let Some(&first) = line.first() {
            line.push(first);
        }
        dashed(&line, dash.max(0.5))
    }
}

/// A marquee's rectangle from its two corners, on whole canvas pixels (the
/// master grid, `core/app-feel.md`), as x0, y0, x1, y1; square when
/// `constrain`ed, growing from `from` toward `to`.
fn corners(from: (f32, f32), to: (f32, f32), constrain: bool) -> (f32, f32, f32, f32) {
    let (mut dx, mut dy) = (to.0 - from.0, to.1 - from.1);
    if constrain {
        let side = dx.abs().max(dy.abs());
        dx = side.copysign(dx);
        dy = side.copysign(dy);
    }
    let (ax, ay) = (from.0.round(), from.1.round());
    let (bx, by) = ((from.0 + dx).round(), (from.1 + dy).round());
    (ax.min(bx), ay.min(by), ax.max(bx), ay.max(by))
}

/// The ellipse inside a rectangle, as corners about two canvas pixels apart
/// (at least 16, at most 2048: a chord's error is a small fraction of a
/// pixel at any size the canvas takes).
pub(crate) fn ellipse(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<(f32, f32)> {
    let (cx, cy, rx, ry) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0) / 2.0, (y1 - y0) / 2.0);
    let around = std::f32::consts::PI * (rx + ry);
    let count = (around / 2.0).ceil().clamp(16.0, 2048.0) as usize;
    (0..count)
        .map(|i| {
            let angle = std::f32::consts::TAU * i as f32 / count as f32;
            (cx + rx * angle.cos(), cy + ry * angle.sin())
        })
        .collect()
}

/// The box round `points`: x0, y0, x1, y1.
fn extent(points: &[(f32, f32)]) -> (f32, f32, f32, f32) {
    points.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(x0, y0, x1, y1), &(x, y)| {
        (x0.min(x), y0.min(y), x1.max(x), y1.max(y))
    })
}

/// The closed shape with corners `points` filled into a mask `size` big,
/// white inside by the non-zero rule (a loop drawn round twice stays
/// selected; a figure eight selects both lobes). Anti-aliased, each pixel
/// is as selected as the shape covers it: `SAMPLES` scanlines down each
/// pixel row, and across each one the exact share of each pixel inside.
/// Hard, a pixel is selected when its centre is inside.
pub(crate) fn fill(size: (u32, u32), points: &[(f32, f32)], anti_alias: bool) -> GrayImage {
    let (width, height) = size;
    let mut mask = GrayImage::new(width, height);
    if points.len() < 3 || width == 0 {
        return mask;
    }
    let (_, top, _, bottom) = extent(points);
    let first = top.floor().max(0.0) as u32;
    let last = (bottom.ceil().max(0.0) as u32).min(height);
    let samples = if anti_alias { SAMPLES } else { 1 };
    let weight = 1.0 / samples as f32;
    let mut cover = vec![0.0f32; width as usize];
    let mut crossings: Vec<(f32, i32)> = Vec::new();
    let sides: Vec<((f32, f32), (f32, f32))> =
        points.iter().copied().zip(points.iter().copied().cycle().skip(1)).collect();
    for row in first..last {
        cover.fill(0.0);
        for sample in 0..samples {
            let y = row as f32 + (sample as f32 + 0.5) * weight;
            crossings.clear();
            for &((ax, ay), (bx, by)) in &sides {
                if (ay <= y) != (by <= y) {
                    let x = ax + (y - ay) * (bx - ax) / (by - ay);
                    crossings.push((x, if by > ay { 1 } else { -1 }));
                }
            }
            crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut winding = 0;
            let mut start = 0.0;
            for &(x, direction) in &crossings {
                let was = winding;
                winding += direction;
                if was == 0 && winding != 0 {
                    start = x;
                } else if was != 0 && winding == 0 {
                    if anti_alias {
                        span_covered(&mut cover, start, x, weight);
                    } else {
                        span_centres(&mut cover, start, x);
                    }
                }
            }
        }
        let start = row as usize * width as usize;
        let out = &mut mask.as_mut()[start..start + width as usize];
        for (pixel, &c) in out.iter_mut().zip(&cover) {
            *pixel = (c * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    mask
}

/// Adds `weight` times how much of each pixel the span `a`..`b` covers.
fn span_covered(cover: &mut [f32], a: f32, b: f32, weight: f32) {
    let width = cover.len() as f32;
    let (a, b) = (a.clamp(0.0, width), b.clamp(0.0, width));
    if b <= a {
        return;
    }
    let (first, last) = (a.floor() as usize, (b.ceil() as usize).min(cover.len()));
    for (x, value) in cover.iter_mut().enumerate().take(last).skip(first) {
        let x = x as f32;
        *value += (b.min(x + 1.0) - a.max(x)).max(0.0) * weight;
    }
}

/// Selects each pixel whose centre the span `a`..`b` holds.
fn span_centres(cover: &mut [f32], a: f32, b: f32) {
    let first = (a - 0.5).ceil().max(0.0) as usize;
    let last = ((b - 0.5).ceil().max(0.0) as usize).min(cover.len());
    for value in cover.iter_mut().take(last).skip(first) {
        *value = 1.0;
    }
}

/// `line` cut into dashes `dash` long by the distance along it, every other
/// one in each set, as path commands.
fn dashed(line: &[(f32, f32)], dash: f32) -> [String; 2] {
    let mut sets = [String::new(), String::new()];
    let mut along = 0.0f32;
    for pair in line.windows(2) {
        let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
        let length = (bx - ax).hypot(by - ay);
        if length <= 0.0 {
            continue;
        }
        let mut done = 0.0f32;
        while done < length {
            let k = ((along + done) / dash).floor();
            let next = ((k + 1.0) * dash - along).min(length);
            let next = if next <= done { length.min(done + dash) } else { next };
            let (t0, t1) = (done / length, next / length);
            let (x0, y0) = (ax + (bx - ax) * t0, ay + (by - ay) * t0);
            let (x1, y1) = (ax + (bx - ax) * t1, ay + (by - ay) * t1);
            sets[(k as i64).rem_euclid(2) as usize].push_str(&format!("M {x0:.1} {y0:.1} L {x1:.1} {y1:.1} "));
            done = next;
        }
        along += length;
    }
    sets
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (u32, u32) = (200, 160);

    fn hard() -> Finish {
        Finish { feather: 0.0, anti_alias: false }
    }

    fn selected(mask: &GrayImage) -> u32 {
        mask.iter().filter(|&&m| m >= 128).count() as u32
    }

    #[test]
    fn a_rectangle_is_whole_pixels_either_way() {
        let mut outline = Outline::marquee(Shape::Rectangle, (20.3, 30.6), Combine::Replace, false);
        outline.to(70.4, 50.2, false, 1.0);
        for finish in [hard(), Finish::default()] {
            let mask = outline.mask(SIZE, finish);
            assert_eq!(selected(&mask), 50 * 19, "{finish:?}");
            assert!(mask.iter().all(|&m| m == 0 || m == 255), "{finish:?}: no partial pixels on the grid");
            assert_eq!(mask.get_pixel(20, 31)[0], 255);
            assert_eq!(mask.get_pixel(19, 31)[0], 0);
            assert_eq!(mask.get_pixel(69, 49)[0], 255);
            assert_eq!(mask.get_pixel(70, 49)[0], 0);
        }
    }

    #[test]
    fn dragged_backwards_is_the_same_rectangle() {
        let mut a = Outline::marquee(Shape::Rectangle, (10.0, 10.0), Combine::Replace, false);
        a.to(60.0, 40.0, false, 1.0);
        let mut b = Outline::marquee(Shape::Rectangle, (60.0, 40.0), Combine::Replace, false);
        b.to(10.0, 10.0, false, 1.0);
        assert!(a.mask(SIZE, hard()) == b.mask(SIZE, hard()));
    }

    /// Shift held through from the press (it added) doesn't constrain;
    /// pressed again during the drag, it does.
    #[test]
    fn shift_constrains_once_pressed_during_the_drag() {
        let mut outline = Outline::marquee(Shape::Rectangle, (10.0, 10.0), Combine::Add, true);
        outline.to(70.0, 30.0, true, 1.0);
        assert_eq!(extent(&outline.shape()), (10.0, 10.0, 70.0, 30.0), "held from the press");
        outline.to(70.0, 30.0, false, 1.0);
        outline.to(70.0, 30.0, true, 1.0);
        assert_eq!(extent(&outline.shape()), (10.0, 10.0, 70.0, 70.0), "a square");
        let mut up_left = Outline::marquee(Shape::Ellipse, (100.0, 100.0), Combine::Replace, false);
        up_left.to(90.0, 60.0, true, 1.0);
        let (x0, y0, x1, y1) = extent(&up_left.shape());
        // Its corners are on the circle, so its box is the square's within a chord.
        assert!((x1 - x0 - 40.0).abs() < 0.1 && (y1 - y0 - 40.0).abs() < 0.1, "a circle, up and left");
        assert!((x1 - 100.0).abs() < 0.1 && (y1 - 100.0).abs() < 0.1);
    }

    /// An ellipse's area is π·a·b, hard or anti-aliased, and anti-aliasing
    /// puts partial pixels only on its edge.
    #[test]
    fn an_ellipse_fills_its_area() {
        let mut outline = Outline::marquee(Shape::Ellipse, (20.0, 20.0), Combine::Replace, false);
        outline.to(180.0, 120.0, false, 1.0);
        let area = std::f32::consts::PI * 80.0 * 50.0;
        let hard_mask = outline.mask(SIZE, hard());
        assert!((selected(&hard_mask) as f32 - area).abs() < area * 0.01);
        let soft = outline.mask(SIZE, Finish::default());
        let total: f32 = soft.iter().map(|&m| f32::from(m) / 255.0).sum();
        assert!((total - area).abs() < area * 0.005, "{total} vs {area}");
        assert!(soft.iter().any(|&m| m > 0 && m < 255), "a soft edge");
        assert_eq!(soft.get_pixel(100, 70)[0], 255, "the middle");
        assert_eq!(soft.get_pixel(22, 22)[0], 0, "the corner of its box");
        assert!(hard_mask.iter().all(|&m| m == 0 || m == 255));
    }

    #[test]
    fn feather_softens_what_the_tool_makes() {
        let mut outline = Outline::marquee(Shape::Rectangle, (50.0, 50.0), Combine::Replace, false);
        outline.to(150.0, 110.0, false, 1.0);
        let soft = outline.mask(SIZE, Finish { feather: 4.0, anti_alias: true });
        assert_eq!(soft.get_pixel(100, 80)[0], 255);
        let edge = soft.get_pixel(50, 80)[0];
        assert!(edge > 64 && edge < 192, "{edge}");
        assert!(soft.get_pixel(46, 80)[0] > 0, "it spreads out");
    }

    /// A freehand closes with a straight line back to its start; points
    /// closer than the step are skipped.
    #[test]
    fn a_freehand_closes_straight() {
        let mut outline = Outline::freehand((20.0, 20.0), Combine::Replace);
        for &(x, y) in &[(20.2, 20.1), (120.0, 20.0), (120.0, 120.0)] {
            outline.to(x, y, false, 1.0);
        }
        assert_eq!(outline.shape().len(), 3, "the near point skipped");
        let mask = outline.mask(SIZE, hard());
        // A right triangle, half of 100 × 100.
        assert!((selected(&mask) as i32 - 5000).abs() < 150, "{}", selected(&mask));
        assert_eq!(mask.get_pixel(110, 30)[0], 255);
        assert_eq!(mask.get_pixel(30, 110)[0], 0, "the other side of the closing line");
    }

    /// A polygon's corners come from clicks (and a press's drag moves the
    /// newest); a click on the first closes it once there are three.
    #[test]
    fn a_polygon_closes_on_its_first_corner() {
        let mut outline = Outline::polygon((20.0, 20.0), Combine::Replace);
        assert!(!outline.click(21.0, 21.0, 5.0), "too few to close: a corner");
        outline.to(120.0, 20.0, false, 1.0);
        assert!(!outline.click(120.0, 120.0, 5.0));
        assert!(!outline.click(20.0, 120.0, 5.0));
        outline.hover(60.0, 60.0);
        assert!(outline.dashes(4.0).iter().any(|set| set.contains("60.0")), "it runs on to the pointer");
        assert!(outline.click(22.0, 18.0, 5.0), "closed");
        assert_eq!(outline.shape().len(), 4);
        let mask = outline.mask(SIZE, hard());
        assert_eq!(selected(&mask), 100 * 100);
    }

    #[test]
    fn small_is_a_click_at_the_zoom() {
        let mut outline = Outline::marquee(Shape::Rectangle, (10.0, 10.0), Combine::Replace, false);
        outline.to(20.0, 20.0, false, 1.0);
        assert!(outline.is_click(0.5), "5 screen px");
        assert!(!outline.is_click(1.0), "10 screen px");
        outline.to(20.0, 12.0, false, 1.0);
        assert!(!outline.is_click(1.0), "one side is enough");
        assert!(Outline::polygon((0.0, 0.0), Combine::Replace).is_click(1.0), "a single corner");
    }

    /// The non-zero rule: a loop drawn round twice is still selected.
    #[test]
    fn going_round_twice_stays_selected() {
        let square = [(10.0, 10.0), (60.0, 10.0), (60.0, 60.0), (10.0, 60.0)];
        let twice: Vec<(f32, f32)> = square.iter().chain(square.iter()).copied().collect();
        assert_eq!(selected(&fill(SIZE, &twice, false)), 2500);
    }

    #[test]
    fn the_dashes_alternate_along_the_outline() {
        let [even, odd] = dashed(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], 4.0);
        assert_eq!(even.matches('M').count() + odd.matches('M').count(), 6, "{even} | {odd}");
        assert!(even.starts_with("M 0.0 0.0 L 4.0 0.0"));
        assert!(odd.starts_with("M 4.0 0.0 L 8.0 0.0"));
    }

    /// What the tools cost on a whole 1600 × 2000 canvas: a large ellipse
    /// filled anti-aliased, and feathered by 10. Run in release:
    /// `cargo test --release -p zyme-canvas -- --ignored --nocapture outline_timing`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn outline_timing() {
        let ms = |start: std::time::Instant| start.elapsed().as_secs_f64() * 1000.0;
        let mut outline = Outline::marquee(Shape::Ellipse, (100.0, 100.0), Combine::Replace, false);
        outline.to(1500.0, 1900.0, false, 1.0);
        let start = std::time::Instant::now();
        let _ = outline.mask((1600, 2000), Finish::default());
        eprintln!("ellipse, anti-aliased: {:.1} ms", ms(start));
        let start = std::time::Instant::now();
        let _ = outline.mask((1600, 2000), Finish { feather: 10.0, anti_alias: true });
        eprintln!("and feathered 10: {:.1} ms", ms(start));
    }
}
