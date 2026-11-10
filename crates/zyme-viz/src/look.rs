//! How a board shows behind its pictures (`apps/viz.md`, [141]): its
//! background colour and its grid, set from File ▸ Board settings… and
//! saved in the board's `.zyme` (`zyme_format::BoardLook`).
//!
//! Each is `None` until it's set, so a board that never had one opens as
//! boards always have (the theme's pasteboard, `Theme.pasteboard`, which
//! follows the theme's ground, [219]; no grid) and,
//! saved unchanged, writes no new fields. The grid follows the camera: it's
//! board points, drawn under the pictures, and its spacing doubles as the
//! view zooms out, so lines or dots never come closer than [`LEAST_GAP`]
//! screen pixels.
//!
//! Plain Rust, no Slint: the grid is handed to the window as path commands.

use std::fmt::Write;

use zyme_format::BoardLook;

use crate::camera::Camera;

/// A board's colour, red, green and blue.
pub type Rgb = [u8; 3];

/// The canvas apps' pasteboard grey: every board before [141], and the
/// first swatch. A board's background until one is chosen is the theme's
/// pasteboard, which the window has (`Look::background`).
pub const GROUND: Rgb = [0x0e, 0x0e, 0x0f];

/// The swatches offered, dark ground first: neutral greys from the
/// pasteboard to paper, so a board's ground never tints the pictures on it.
pub const SWATCHES: [Rgb; 6] =
    [GROUND, [0x1f, 0x1f, 0x21], [0x3a, 0x3a, 0x3d], [0x80, 0x80, 0x80], [0xd6, 0xd6, 0xd0], [0xf4, 0xf4, 0xef]];

/// The grid's spacing on the board, at 100%: doubled or halved by whole
/// steps as the view zooms, never under [`LEAST_SPACING`] board pixels.
const SPACING: f64 = 32.0;
const LEAST_SPACING: f64 = 4.0;

/// The least gap between two lines or dots, in screen pixels: zoomed out
/// further, the spacing doubles.
pub const LEAST_GAP: f64 = 28.0;

/// A dot's side, in screen pixels; a line's width.
const DOT: f32 = 2.0;
const LINE: f32 = 1.0;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Grid {
    #[default]
    None,
    Dots,
    Lines,
}

impl Grid {
    /// As the manifest writes it.
    fn name(self) -> &'static str {
        match self {
            Grid::None => "none",
            Grid::Dots => "dots",
            Grid::Lines => "lines",
        }
    }

    fn named(name: &str) -> Option<Grid> {
        [Grid::None, Grid::Dots, Grid::Lines].into_iter().find(|grid| grid.name() == name)
    }

    /// The window's index: 0 none, 1 dots, 2 lines.
    pub fn index(self) -> i32 {
        match self {
            Grid::None => 0,
            Grid::Dots => 1,
            Grid::Lines => 2,
        }
    }

    pub fn from_index(index: i32) -> Option<Grid> {
        [Grid::None, Grid::Dots, Grid::Lines].into_iter().find(|grid| grid.index() == index)
    }
}

/// A board's look: what's set of it, the rest as boards always were.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub background: Option<Rgb>,
    pub grid: Option<Grid>,
}

impl Look {
    /// The background: `pasteboard` (the theme's) until one is chosen.
    pub fn background(&self, pasteboard: Rgb) -> Rgb {
        self.background.unwrap_or(pasteboard)
    }

    pub fn grid(&self) -> Grid {
        self.grid.unwrap_or_default()
    }

    /// As a piece holds it. A value Viz doesn't read (a colour that isn't
    /// `#rrggbb`, a grid it doesn't draw) is as if it weren't there.
    pub fn read(board: Option<&BoardLook>) -> Look {
        let Some(board) = board else { return Look::default() };
        Look {
            background: board.background.as_deref().and_then(parse_hex),
            grid: board.grid.as_deref().and_then(Grid::named),
        }
    }

    /// As a piece holds it: `None` while nothing is set.
    pub fn written(&self) -> Option<BoardLook> {
        let board =
            BoardLook { background: self.background.map(hex), grid: self.grid.map(|grid| grid.name().to_owned()) };
        (!board.is_empty()).then_some(board)
    }
}

/// `#rrggbb` (the `#` may be left out, either case), or `#rgb`.
pub fn parse_hex(text: &str) -> Option<Rgb> {
    let digits = text.trim();
    let digits = digits.strip_prefix('#').unwrap_or(digits);
    if !digits.is_ascii() {
        return None;
    }
    let byte = |pair: &str| u8::from_str_radix(pair, 16).ok();
    match digits.len() {
        6 => Some([byte(&digits[0..2])?, byte(&digits[2..4])?, byte(&digits[4..6])?]),
        3 => {
            let one = |i: usize| byte(&digits[i..=i]).map(|v| v * 17);
            Some([one(0)?, one(1)?, one(2)?])
        }
        _ => None,
    }
}

/// `#rrggbb`, lowercase.
pub fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The grid's colour over `background`: light on a dark ground, dark on a
/// light one, faint (lines fainter than dots, which are smaller), red,
/// green, blue and alpha.
pub fn grid_colour(background: Rgb, grid: Grid) -> [u8; 4] {
    let [r, g, b] = background.map(f32::from);
    let light = 0.2126 * r + 0.7152 * g + 0.0722 * b > 128.0;
    let alpha = if grid == Grid::Lines { 0x1c } else { 0x38 };
    if light { [0, 0, 0, alpha] } else { [255, 255, 255, alpha] }
}

/// The grid's spacing on the board at `zoom`: 32 board pixels doubled or
/// halved by whole steps to the least that's [`LEAST_GAP`] apart on screen.
pub fn spacing(zoom: f32) -> f64 {
    let zoom = f64::from(zoom).max(f64::MIN_POSITIVE);
    let steps = (LEAST_GAP / (SPACING * zoom)).log2().ceil();
    (SPACING * steps.exp2()).max(LEAST_SPACING)
}

/// The grid over the view, as path commands in screen pixels (the view's
/// top left at 0, 0): a small square at each point for dots, a thin bar
/// along each line for lines, one fill for them all. Empty for none.
pub fn path(camera: &Camera, grid: Grid) -> String {
    let (width, height) = camera.view();
    if grid == Grid::None || width <= 0.0 || height <= 0.0 {
        return String::new();
    }
    let gap = spacing(camera.zoom());
    // The board lines on screen along one axis, from the first at or before
    // the view's edge, on whole pixels so a line is crisp.
    let across = |origin: f32, zoom: f32, size: f32| {
        let screen = gap * f64::from(zoom);
        let first = (-f64::from(origin) / screen).floor();
        (0..)
            .map(move |i| (f64::from(origin) + (first + f64::from(i)) * screen).round() as f32)
            .take_while(move |&at| at <= size)
            .filter(|&at| at > -DOT)
    };
    let (origin, zoom) = (camera.origin(), camera.zoom());
    let mut commands = String::new();
    match grid {
        Grid::None => {}
        Grid::Lines => {
            for x in across(origin.0, zoom, width) {
                let _ = write!(commands, "M{x} 0h{LINE}v{height}h-{LINE}z");
            }
            for y in across(origin.1, zoom, height) {
                let _ = write!(commands, "M0 {y}h{width}v{LINE}h-{width}z");
            }
        }
        Grid::Dots => {
            let half = DOT / 2.0;
            let rows: Vec<f32> = across(origin.1, zoom, height).collect();
            for x in across(origin.0, zoom, width) {
                for &y in &rows {
                    let _ = write!(commands, "M{} {}h{DOT}v{DOT}h-{DOT}z", x - half, y - half);
                }
            }
        }
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_reads_and_writes() {
        assert_eq!(parse_hex("#0e0e0f"), Some(GROUND));
        assert_eq!(parse_hex(" E9E9E3 "), Some([0xe9, 0xe9, 0xe3]));
        assert_eq!(parse_hex("#fff"), Some([255, 255, 255]));
        for bad in ["", "#12345", "#12345g", "red", "#1234567", "#ééé"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
        assert_eq!(hex([0xe9, 0xe9, 0xe3]), "#e9e9e3");
        assert_eq!(SWATCHES[0], GROUND, "dark ground first");
    }

    #[test]
    fn a_look_is_written_only_where_it_s_set() {
        assert_eq!(Look::default().written(), None);
        assert_eq!(Look::read(None), Look::default());
        let look = Look { background: Some([1, 2, 3]), grid: Some(Grid::Lines) };
        let written = look.written().expect("set");
        assert_eq!(written.background.as_deref(), Some("#010203"));
        assert_eq!(written.grid.as_deref(), Some("lines"));
        assert_eq!(Look::read(Some(&written)), look);
        let only = Look { grid: Some(Grid::Dots), ..Look::default() }.written().expect("set");
        assert_eq!(only.background, None);
        // What Viz doesn't read is as if it weren't there.
        let unknown = BoardLook { background: Some("teal".to_owned()), grid: Some("hexes".to_owned()) };
        assert_eq!(Look::read(Some(&unknown)), Look::default());
    }

    #[test]
    fn the_spacing_is_never_too_dense() {
        assert_eq!(spacing(1.0), 32.0);
        assert_eq!(spacing(0.5), 64.0);
        assert_eq!(spacing(0.4), 128.0);
        assert_eq!(spacing(16.0), 4.0, "never under four board pixels");
        let mut zoom = crate::camera::MIN_ZOOM;
        while zoom <= crate::camera::MAX_ZOOM {
            let gap = spacing(zoom) * f64::from(zoom);
            assert!(gap >= LEAST_GAP - 1e-6, "{gap} at {zoom}");
            assert!(gap < LEAST_GAP * 2.0 || spacing(zoom) == LEAST_SPACING, "{gap} at {zoom}");
            zoom *= 1.07;
        }
    }

    #[test]
    fn the_grid_follows_the_camera() {
        let mut camera = Camera::default();
        camera.set_view(100.0, 100.0);
        camera.fit(None);
        assert_eq!(path(&camera, Grid::None), "");
        // The origin in the middle at 100%: lines at 18, 50 and 82 each way.
        let lines = path(&camera, Grid::Lines);
        assert!(lines.starts_with("M18 0h1v100h-1z") && lines.contains("M50 0") && lines.contains("M82 0"), "{lines}");
        assert!(lines.contains("M0 50h100v1h-100z"), "{lines}");
        assert_eq!(lines.matches('M').count(), 6);
        // Panned 10 right: every line goes with the board.
        camera.pan(camera.origin(), 10.0, 0.0);
        assert!(path(&camera, Grid::Lines).contains("M60 0"));
        let dots = path(&camera, Grid::Dots);
        assert!(dots.contains("M59 49h2v2h-2z"), "{dots}");
        assert_eq!(dots.matches('M').count(), 3 * 3, "three across, three down");
    }

    #[test]
    fn the_grid_shows_on_any_ground() {
        assert_eq!(grid_colour(GROUND, Grid::Dots)[0..3], [255, 255, 255]);
        assert_eq!(grid_colour([0xf4, 0xf4, 0xef], Grid::Lines)[0..3], [0, 0, 0]);
    }
}
