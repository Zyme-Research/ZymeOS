//! The sheet and the picture on it, in inches: paper sizes, the margin the
//! printer can't reach, and Fit, Fill, Actual size and Centre
//! (`apps/print.md` §2). Plain sums, no window and no CUPS, so the tests
//! hold every one of them.
//!
//! Everything is measured from the sheet's top-left corner as it's shown:
//! a landscape sheet is wider than it is tall here, and only the page
//! written for the printer (`crate::pdf`) is turned.

/// Pixels per inch for Actual size: a picture's pixels at print resolution.
pub const ACTUAL_PPI: f64 = 300.0;

/// Under this many pixels per inch the size readout warns that the print
/// may look soft.
pub const SOFT_PPI: f64 = 150.0;

/// The margin assumed all round: a quarter inch. CUPS's command-line tools
/// don't report a printer's unprintable area, and a quarter inch is more
/// than nearly every printer needs (`apps/print.md` §3).
pub const MARGIN: f64 = 0.25;

/// Millimetres in an inch.
pub const MM: f64 = 25.4;

/// The smallest a picture can be scaled to by its corners, in inches.
const SMALLEST: f64 = 0.1;

/// A paper size, upright.
#[derive(Clone, Debug, PartialEq)]
pub struct Paper {
    /// CUPS's name for it, what `lp -o media=` is given: `Letter`, `A4`, `4x6`.
    pub name: String,
    /// What it's called on screen: `Letter`, `A4`, `4 × 6 in`.
    pub label: String,
    /// Inches, the short side first.
    pub width: f64,
    pub height: f64,
}

/// The sizes Print knows by name: CUPS's PPD names for them (what
/// `lpoptions -l` lists under `PageSize`), the label shown, and the size in
/// inches. Any other `<w>x<h>` name is read as inches ([`paper`]).
const KNOWN: [(&str, &str, f64, f64); 12] = [
    ("Letter", "Letter", 8.5, 11.0),
    ("A4", "A4", 210.0 / MM, 297.0 / MM),
    ("Legal", "Legal", 8.5, 14.0),
    ("Executive", "Executive", 7.25, 10.5),
    ("Tabloid", "Tabloid", 11.0, 17.0),
    ("A3", "A3", 297.0 / MM, 420.0 / MM),
    ("A5", "A5", 148.0 / MM, 210.0 / MM),
    ("A6", "A6", 105.0 / MM, 148.0 / MM),
    ("B5", "B5", 176.0 / MM, 250.0 / MM),
    ("Postcard", "Postcard", 100.0 / MM, 148.0 / MM),
    ("Photo4x6", "4 × 6 in", 4.0, 6.0),
    ("Photo5x7", "5 × 7 in", 5.0, 7.0),
];

/// The paper CUPS calls `name`, if Print knows its size: one of the names
/// above, or `<w>x<h>` in inches (`4x6`, `5x7`, `3.5x5`). Borderless and
/// other variants (`Letter.Borderless`) and custom sizes aren't offered.
pub fn paper(name: &str) -> Option<Paper> {
    if let Some((_, label, width, height)) = KNOWN.iter().find(|(known, ..)| known.eq_ignore_ascii_case(name)) {
        return Some(Paper { name: name.to_owned(), label: (*label).to_owned(), width: *width, height: *height });
    }
    let (w, h) = name.split_once(['x', 'X'])?;
    let (w, h) = (w.parse::<f64>().ok()?, h.parse::<f64>().ok()?);
    if !(w > 0.0 && h > 0.0 && w <= 60.0 && h <= 60.0) {
        return None;
    }
    let number = |n: f64| if n.fract() == 0.0 { format!("{n:.0}") } else { format!("{n}") };
    Some(Paper {
        name: name.to_owned(),
        label: format!("{} × {} in", number(w.min(h)), number(w.max(h))),
        width: w.min(h),
        height: w.max(h),
    })
}

/// The papers offered for a printer that reports `reported` (CUPS's names,
/// its default first or not): Letter and A4 always, first, then whatever
/// else it reports that Print knows, in its order, each once.
pub fn offered(reported: &[String]) -> Vec<Paper> {
    let mut papers: Vec<Paper> = ["Letter", "A4"].iter().filter_map(|name| paper(name)).collect();
    // The printer's own spelling of Letter or A4 is the one sent.
    for paper in &mut papers {
        if let Some(own) = reported.iter().find(|name| name.eq_ignore_ascii_case(&paper.name)) {
            paper.name.clone_from(own);
        }
    }
    for name in reported {
        let Some(paper) = paper(name) else { continue };
        if !papers.iter().any(|p| p.name.eq_ignore_ascii_case(&paper.name) || same_size(p, &paper)) {
            papers.push(paper);
        }
    }
    papers
}

/// Two names for one size (`4x6` and `Photo4x6`).
fn same_size(a: &Paper, b: &Paper) -> bool {
    (a.width - b.width).abs() < 0.01 && (a.height - b.height).abs() < 0.01
}

/// Which way up the sheet is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Orientation {
    #[default]
    Portrait,
    Landscape,
}

/// What the sizes are shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Units {
    #[default]
    Inches,
    Millimetres,
}

/// A rectangle on the sheet, in inches from its top-left corner.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn centre(&self) -> (f64, f64) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// The part of this inside `other`, if any.
    pub fn within(&self, other: &Rect) -> Option<Rect> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = (self.x + self.width).min(other.x + other.width);
        let y1 = (self.y + self.height).min(other.y + other.height);
        (x1 > x0 && y1 > y0).then_some(Rect { x: x0, y: y0, width: x1 - x0, height: y1 - y0 })
    }
}

/// The sheet as shown: its size the right way up and the margin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    pub width: f64,
    pub height: f64,
    pub orientation: Orientation,
    /// The same all round ([`MARGIN`]).
    pub margin: f64,
}

impl Sheet {
    pub fn new(paper: &Paper, orientation: Orientation) -> Sheet {
        let (width, height) = match orientation {
            Orientation::Portrait => (paper.width, paper.height),
            Orientation::Landscape => (paper.height, paper.width),
        };
        Sheet { width, height, orientation, margin: MARGIN }
    }

    /// The whole sheet.
    pub fn bounds(&self) -> Rect {
        Rect { x: 0.0, y: 0.0, width: self.width, height: self.height }
    }

    /// Where the printer can print: inside the margin.
    pub fn printable(&self) -> Rect {
        Rect {
            x: self.margin,
            y: self.margin,
            width: (self.width - 2.0 * self.margin).max(0.0),
            height: (self.height - 2.0 * self.margin).max(0.0),
        }
    }
}

/// A picture `pixels` wide and tall, as large as fits inside the margin,
/// centred there. How every new picture arrives.
pub fn fit(sheet: &Sheet, pixels: (u32, u32)) -> Rect {
    let area = sheet.printable();
    let aspect = aspect(pixels);
    let width = area.width.min(area.height * aspect);
    centred(&area, width, width / aspect)
}

/// The picture covering the whole sheet, margin and all, centred, the rest
/// cropped off (the printer leaves the margin white anyway).
pub fn fill(sheet: &Sheet, pixels: (u32, u32)) -> Rect {
    let area = sheet.bounds();
    let aspect = aspect(pixels);
    let width = area.width.max(area.height * aspect);
    centred(&area, width, width / aspect)
}

/// The picture at [`ACTUAL_PPI`], its centre where it was.
pub fn actual(pixels: (u32, u32), now: &Rect) -> Rect {
    let width = f64::from(pixels.0.max(1)) / ACTUAL_PPI;
    let height = f64::from(pixels.1.max(1)) / ACTUAL_PPI;
    let (cx, cy) = now.centre();
    Rect { x: cx - width / 2.0, y: cy - height / 2.0, width, height }
}

/// The picture as it is, centred inside the margin.
pub fn centre(sheet: &Sheet, now: &Rect) -> Rect {
    centred(&sheet.printable(), now.width, now.height)
}

/// `held` moved by `dx`, `dy` inches.
pub fn moved(held: &Rect, dx: f64, dy: f64) -> Rect {
    Rect { x: held.x + dx, y: held.y + dy, ..*held }
}

/// A corner of the picture, where its handles are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Corner; 4] = [Corner::TopLeft, Corner::TopRight, Corner::BottomLeft, Corner::BottomRight];

    /// Which way the corner's x and y grow the picture: -1 or 1.
    fn signs(self) -> (f64, f64) {
        match self {
            Corner::TopLeft => (-1.0, -1.0),
            Corner::TopRight => (1.0, -1.0),
            Corner::BottomLeft => (-1.0, 1.0),
            Corner::BottomRight => (1.0, 1.0),
        }
    }

    /// Where this corner of `rect` is.
    pub fn of(self, rect: &Rect) -> (f64, f64) {
        let (sx, sy) = self.signs();
        (if sx < 0.0 { rect.x } else { rect.x + rect.width }, if sy < 0.0 { rect.y } else { rect.y + rect.height })
    }
}

/// `held` scaled by dragging `corner` `dx`, `dy` inches, its proportions
/// kept and the opposite corner still: the larger of the two pulls wins,
/// so the corner follows the pointer along either side.
pub fn resized(held: &Rect, corner: Corner, dx: f64, dy: f64) -> Rect {
    let (sx, sy) = corner.signs();
    let aspect = held.width / held.height;
    let by_x = held.width + sx * dx;
    let by_y = (held.height + sy * dy) * aspect;
    let width = by_x.max(by_y).max(SMALLEST * aspect.max(1.0));
    let height = width / aspect;
    let x = if sx < 0.0 { held.x + held.width - width } else { held.x };
    let y = if sy < 0.0 { held.y + held.height - height } else { held.y };
    Rect { x, y, width, height }
}

/// The picture's pixels per inch at the size it's placed: its width in
/// pixels over its width on the sheet.
pub fn ppi(pixels: (u32, u32), place: &Rect) -> f64 {
    if place.width <= 0.0 { 0.0 } else { f64::from(pixels.0) / place.width }
}

/// Whether the picture is spread thin enough to print soft.
pub fn soft(ppi: f64) -> bool {
    ppi < SOFT_PPI
}

/// A length as shown: inches to two places, millimetres whole.
pub fn length(inches: f64, units: Units) -> String {
    match units {
        Units::Inches => format!("{inches:.2}"),
        Units::Millimetres => format!("{:.0}", inches * MM),
    }
}

/// The picture's printed size: `8.00 × 5.33 in`, `203 × 135 mm`.
pub fn size(place: &Rect, units: Units) -> String {
    let unit = match units {
        Units::Inches => "in",
        Units::Millimetres => "mm",
    };
    format!("{} × {} {unit}", length(place.width, units), length(place.height, units))
}

/// The pixels per inch said in the chosen units: `300 per inch`, or
/// `11.8 per mm` (the same thing, a millimetre's worth).
pub fn density(ppi: f64, units: Units) -> String {
    match units {
        Units::Inches => format!("{ppi:.0} pixels per inch"),
        Units::Millimetres => format!("{:.1} pixels per mm", ppi / MM),
    }
}

/// A paper's size as shown: `8.50 × 11.00 in`, `210 × 297 mm`.
pub fn paper_size(paper: &Paper, units: Units) -> String {
    size(&Rect { x: 0.0, y: 0.0, width: paper.width, height: paper.height }, units)
}

fn aspect(pixels: (u32, u32)) -> f64 {
    f64::from(pixels.0.max(1)) / f64::from(pixels.1.max(1))
}

fn centred(area: &Rect, width: f64, height: f64) -> Rect {
    let (cx, cy) = area.centre();
    Rect { x: cx - width / 2.0, y: cy - height / 2.0, width, height }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn rect_close(a: &Rect, b: &Rect) {
        assert!(
            close(a.x, b.x) && close(a.y, b.y) && close(a.width, b.width) && close(a.height, b.height),
            "{a:?} != {b:?}"
        );
    }

    fn letter() -> Paper {
        paper("Letter").expect("Letter")
    }

    #[test]
    fn papers_are_read_by_name_and_in_inches() {
        assert_eq!((letter().width, letter().height), (8.5, 11.0));
        let a4 = paper("A4").expect("A4");
        assert!(close(a4.width * MM, 210.0) && close(a4.height * MM, 297.0));
        let photo = paper("4x6").expect("4x6");
        assert_eq!((photo.width, photo.height, photo.label.as_str()), (4.0, 6.0, "4 × 6 in"));
        assert_eq!(paper("3.5x5").map(|p| p.label), Some("3.5 × 5 in".to_owned()));
        assert_eq!(paper("7x5").map(|p| (p.width, p.height)), Some((5.0, 7.0)), "the short side first");
        assert_eq!(paper("Letter.Borderless"), None);
        assert_eq!(paper("Custom.WIDTHxHEIGHT"), None);
        assert_eq!(paper("Env10"), None);
    }

    #[test]
    fn letter_and_a4_are_always_offered_first_then_what_the_printer_reports() {
        let names = |papers: Vec<Paper>| papers.into_iter().map(|p| p.name).collect::<Vec<_>>();
        assert_eq!(names(offered(&[])), ["Letter", "A4"]);
        let reported: Vec<String> =
            ["A4", "Legal", "4x6", "Photo4x6", "5x7", "Env10", "letter"].iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(names(offered(&reported)), ["letter", "A4", "Legal", "4x6", "5x7"]);
    }

    #[test]
    fn a_landscape_sheet_is_the_paper_turned() {
        let sheet = Sheet::new(&letter(), Orientation::Landscape);
        assert_eq!((sheet.width, sheet.height), (11.0, 8.5));
        rect_close(&sheet.printable(), &Rect { x: 0.25, y: 0.25, width: 10.5, height: 8.0 });
    }

    #[test]
    fn fit_puts_the_whole_picture_inside_the_margin_centred() {
        let sheet = Sheet::new(&letter(), Orientation::Portrait);
        // A wide picture: as wide as the printable area, centred down it.
        let wide = fit(&sheet, (3000, 2000));
        rect_close(&wide, &Rect { x: 0.25, y: 5.5 - 8.0 / 3.0, width: 8.0, height: 16.0 / 3.0 });
        // A tall one: as tall as it, centred across.
        let tall = fit(&sheet, (1000, 4000));
        rect_close(&tall, &Rect { x: 4.25 - 1.3125, y: 0.25, width: 2.625, height: 10.5 });
        for place in [wide, tall] {
            let inside = place.within(&sheet.printable()).expect("on the sheet");
            rect_close(&inside, &place);
        }
    }

    #[test]
    fn fill_covers_the_whole_sheet_cropping_the_rest() {
        let sheet = Sheet::new(&letter(), Orientation::Portrait);
        let wide = fill(&sheet, (3000, 2000));
        rect_close(&wide, &Rect { x: 4.25 - 8.25, y: 0.0, width: 16.5, height: 11.0 });
        let tall = fill(&sheet, (1000, 4000));
        rect_close(&tall, &Rect { x: 0.0, y: 5.5 - 17.0, width: 8.5, height: 34.0 });
        // The sheet's own shape fills it exactly.
        rect_close(&fill(&sheet, (850, 1100)), &sheet.bounds());
    }

    #[test]
    fn actual_size_is_the_pixels_at_300_per_inch_about_the_same_centre() {
        let now = Rect { x: 1.0, y: 1.0, width: 4.0, height: 2.0 };
        let place = actual((1200, 600), &now);
        rect_close(&place, &Rect { x: 1.0, y: 1.0, width: 4.0, height: 2.0 });
        let place = actual((600, 300), &now);
        rect_close(&place, &Rect { x: 2.0, y: 1.5, width: 2.0, height: 1.0 });
        assert!(close(ppi((600, 300), &place), ACTUAL_PPI));
    }

    #[test]
    fn centre_puts_it_in_the_middle_of_the_printable_area_at_its_size() {
        let sheet = Sheet::new(paper("A4").as_ref().expect("A4"), Orientation::Landscape);
        let now = Rect { x: 0.0, y: 0.0, width: 2.0, height: 1.0 };
        let place = centre(&sheet, &now);
        assert_eq!((place.width, place.height), (2.0, 1.0));
        let (cx, cy) = place.centre();
        assert!(close(cx, sheet.width / 2.0) && close(cy, sheet.height / 2.0));
    }

    #[test]
    fn a_corner_scales_with_the_proportions_kept_and_the_opposite_corner_still() {
        let held = Rect { x: 1.0, y: 1.0, width: 4.0, height: 2.0 };
        // The bottom-right corner pulled 2 in to the right: half as wide again.
        let bigger = resized(&held, Corner::BottomRight, 2.0, 0.0);
        rect_close(&bigger, &Rect { x: 1.0, y: 1.0, width: 6.0, height: 3.0 });
        // Pulled down 2 in instead: the height leads, twice as tall.
        let taller = resized(&held, Corner::BottomRight, 0.0, 2.0);
        rect_close(&taller, &Rect { x: 1.0, y: 1.0, width: 8.0, height: 4.0 });
        // The top-left corner pushed in: smaller, the bottom-right corner still.
        let smaller = resized(&held, Corner::TopLeft, 2.0, 1.0);
        rect_close(&smaller, &Rect { x: 3.0, y: 2.0, width: 2.0, height: 1.0 });
        assert_eq!(Corner::BottomRight.of(&smaller), Corner::BottomRight.of(&held));
        // Never smaller than a tenth of an inch, nor turned inside out.
        let least = resized(&held, Corner::TopRight, -10.0, 10.0);
        assert!(least.width > 0.0 && close(least.width / least.height, 2.0));
        assert!(close(least.x, held.x) && close(least.y + least.height, held.y + held.height));
    }

    #[test]
    fn a_drag_moves_it_by_as_much() {
        let held = Rect { x: 1.0, y: 1.0, width: 4.0, height: 2.0 };
        rect_close(&moved(&held, -0.5, 2.0), &Rect { x: 0.5, y: 3.0, width: 4.0, height: 2.0 });
    }

    #[test]
    fn sizes_read_in_inches_or_millimetres() {
        let place = Rect { x: 0.0, y: 0.0, width: 8.0, height: 16.0 / 3.0 };
        assert_eq!(size(&place, Units::Inches), "8.00 × 5.33 in");
        assert_eq!(size(&place, Units::Millimetres), "203 × 135 mm");
        assert_eq!(paper_size(&paper("A4").expect("A4"), Units::Millimetres), "210 × 297 mm");
        assert_eq!(density(300.0, Units::Inches), "300 pixels per inch");
        assert_eq!(density(300.0, Units::Millimetres), "11.8 pixels per mm");
    }

    #[test]
    fn under_150_per_inch_is_soft() {
        let place = Rect { x: 0.0, y: 0.0, width: 8.0, height: 6.0 };
        assert!(close(ppi((1200, 900), &place), 150.0));
        assert!(!soft(ppi((1200, 900), &place)));
        assert!(soft(ppi((1192, 894), &place)));
    }
}
