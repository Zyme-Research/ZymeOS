//! The overlay's one texture ([383]): an 8-bit coverage atlas holding every
//! glyph the HUD, the frame and the menus have set, and the few shapes they
//! draw that aren't rectangles (the corner mark, rounded corners, the title
//! buttons' strokes, the grip's dots), each rasterised once at the size it is
//! drawn at, in window pixels, so text and marks are sharp at any window
//! size and at a fractional scale.
//!
//! Glyphs are Inter and JetBrains Mono, the files `zyme-app` embeds for every
//! Slint app (`crates/zyme-app/ui/fonts`), rasterised by `ab_glyph`: outlines
//! to coverage, no hinting, a quarter-pixel of horizontal placement. Shapes
//! are sampled 8 × 8 times a pixel. The atlas packs them in shelves; when it
//! fills it is cleared and the overlay is laid out again (`Atlas::full`).

use std::collections::HashMap;

use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont, point};

/// The atlas' size, each way: within wgpu's downlevel limits.
pub const SIZE: u32 = 2048;

/// The embedded fonts: Inter for names and prose, JetBrains Mono for titles,
/// headers, menus' keys and values (`core/tight-bevel.md` §3.3).
static INTER: &[u8] = include_bytes!("../../zyme-app/ui/fonts/Inter-Regular.ttf");
static MONO: &[u8] = include_bytes!("../../zyme-app/ui/fonts/JetBrainsMono-Regular.ttf");

/// A typeface the overlay sets text in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Sans,
    Mono,
}

/// The two faces, parsed once.
pub struct Fonts {
    sans: FontRef<'static>,
    mono: FontRef<'static>,
}

impl Fonts {
    pub fn new() -> Fonts {
        // The files are the crate's own bytes: a failure is a broken build.
        #[allow(clippy::expect_used)]
        let parse =
            |bytes: &'static [u8]| FontRef::try_from_slice(bytes).expect("an embedded font");
        Fonts {
            sans: parse(INTER),
            mono: parse(MONO),
        }
    }

    pub fn font(&self, face: Face) -> &FontRef<'static> {
        match face {
            Face::Sans => &self.sans,
            Face::Mono => &self.mono,
        }
    }

    /// `ab_glyph`'s scale for an em of `size` pixels (CSS's and Slint's
    /// font size is the em; `ab_glyph`'s is ascent to descent).
    pub fn scale(&self, face: Face, size: f32) -> PxScale {
        let font = self.font(face);
        let em = font.units_per_em().unwrap_or(1000.0);
        PxScale::from(size * font.height_unscaled() / em)
    }
}

/// One thing kept in the atlas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// A glyph at a size (an em in 1/64 px) and a quarter-pixel offset.
    Glyph {
        face: Face,
        glyph: u16,
        size: u32,
        sub: u8,
    },
    /// A shape at a scale (in 1/64).
    Shape { shape: Shape, scale: u32 },
}

/// The shapes the overlay draws from the atlas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shape {
    /// A quarter disc of a radius (logical px), its corner top-left: the
    /// part of a rounded rectangle's corner that is filled.
    Corner(u8),
    /// The same quarter's 1px ring: a rounded border's corner.
    Ring(u8),
    /// Zyme's logo in the corner mark's 24 × 22 box, `true` 1px lower (the
    /// lip), `false` as cut (the etch).
    Logo(bool),
    /// A title button's glyph, 10 × 10.
    Button(ButtonGlyph),
    /// The status rail's grip, 8 × 8.
    Grip,
    /// A disc of a diameter (logical px): the crosshair.
    Dot(u8),
}

/// The glyphs of the title bar's buttons, as `TitleButton` draws them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ButtonGlyph {
    Minimise,
    Maximise,
    Restore,
    /// Original's cross, corner to corner.
    Close,
    /// Tight bevel's, a little smaller.
    CloseBevel,
}

/// Where something is in the atlas, and how it sits on its origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// Offset of its top-left from the pen (a glyph: the baseline point).
    pub left: i32,
    pub top: i32,
}

/// The atlas' pixels and what they hold.
pub struct Atlas {
    pub pixels: Vec<u8>,
    slots: HashMap<Key, Slot>,
    shelf_x: u32,
    shelf_y: u32,
    shelf_height: u32,
    /// Rows changed since the last upload.
    pub dirty: Option<(u32, u32)>,
    /// It ran out of room and was cleared: what was laid out with its old
    /// slots must be laid out again.
    pub full: bool,
}

impl Default for Atlas {
    fn default() -> Self {
        Atlas::new()
    }
}

impl Atlas {
    pub fn new() -> Atlas {
        let mut pixels = vec![0; (SIZE * SIZE) as usize];
        // A 2 × 2 white block at the origin: every solid rectangle samples it.
        for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            pixels[(y * SIZE + x) as usize] = 255;
        }
        Atlas {
            pixels,
            slots: HashMap::new(),
            shelf_x: 4,
            shelf_y: 0,
            shelf_height: 4,
            dirty: Some((0, SIZE)),
            full: false,
        }
    }

    fn clear(&mut self) {
        *self = Atlas::new();
        self.full = true;
    }

    /// A free place `width` × `height`, with a pixel of gap.
    fn allocate(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        if width + 1 > SIZE || height + 1 > SIZE {
            return None;
        }
        if self.shelf_x + width + 1 > SIZE {
            self.shelf_y += self.shelf_height;
            self.shelf_x = 0;
            self.shelf_height = 0;
        }
        if self.shelf_y + height + 1 > SIZE {
            return None;
        }
        let at = (self.shelf_x, self.shelf_y);
        self.shelf_x += width + 1;
        self.shelf_height = self.shelf_height.max(height + 1);
        Some(at)
    }

    /// Stores `coverage` (`width` × `height`, row by row) under `key`.
    fn store(
        &mut self,
        key: Key,
        width: u32,
        height: u32,
        left: i32,
        top: i32,
        coverage: &[u8],
    ) -> Option<Slot> {
        let (x, y) = match self.allocate(width, height) {
            Some(at) => at,
            None => {
                self.clear();
                self.allocate(width, height)?
            }
        };
        for row in 0..height {
            let from = (row * width) as usize;
            let to = ((y + row) * SIZE + x) as usize;
            self.pixels[to..to + width as usize]
                .copy_from_slice(&coverage[from..from + width as usize]);
        }
        self.dirty = Some(match self.dirty {
            Some((a, b)) => (a.min(y), b.max(y + height)),
            None => (y, y + height),
        });
        let slot = Slot {
            x,
            y,
            width,
            height,
            left,
            top,
        };
        self.slots.insert(key, slot);
        Some(slot)
    }

    /// A glyph's slot, rasterised the first time it's asked for; `None` for
    /// one with no ink (a space).
    pub fn glyph(
        &mut self,
        fonts: &Fonts,
        face: Face,
        glyph: GlyphId,
        size: f32,
        sub: u8,
    ) -> Option<Slot> {
        let key = Key::Glyph {
            face,
            glyph: glyph.0,
            size: (size * 64.0).round() as u32,
            sub,
        };
        if let Some(slot) = self.slots.get(&key) {
            return (slot.width > 0).then_some(*slot);
        }
        let font = fonts.font(face);
        let outlined = font.outline_glyph(glyph.with_scale_and_position(
            fonts.scale(face, size),
            point(f32::from(sub) / crate::paint::SUBPIXEL, 0.0),
        ));
        let Some(outlined) = outlined else {
            self.slots.insert(
                key,
                Slot {
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 0,
                    left: 0,
                    top: 0,
                },
            );
            return None;
        };
        let bounds = outlined.px_bounds();
        let (width, height) = (bounds.width() as u32, bounds.height() as u32);
        let mut coverage = vec![0_u8; (width * height) as usize];
        outlined.draw(|x, y, c| {
            if x < width && y < height {
                coverage[(y * width + x) as usize] = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        });
        self.store(
            key,
            width,
            height,
            bounds.min.x as i32,
            bounds.min.y as i32,
            &coverage,
        )
    }

    /// A shape's slot at `scale`, rasterised the first time.
    pub fn shape(&mut self, shape: Shape, scale: f32) -> Option<Slot> {
        let key = Key::Shape {
            shape,
            scale: (scale * 64.0).round() as u32,
        };
        if let Some(slot) = self.slots.get(&key) {
            return Some(*slot);
        }
        let (w, h) = shape.size();
        let (width, height) = (
            (w * scale).round().max(1.0) as u32,
            (h * scale).round().max(1.0) as u32,
        );
        let inside = shape.inside();
        let coverage = sample(width, height, scale, inside);
        self.store(key, width, height, 0, 0, &coverage)
    }
}

/// Coverage of `width` × `height` pixels, `inside` asked 8 × 8 times a
/// pixel in logical units (pixels over `scale`).
fn sample(width: u32, height: u32, scale: f32, inside: Box<dyn Fn(f32, f32) -> bool>) -> Vec<u8> {
    const N: u32 = 8;
    let mut out = vec![0_u8; (width * height) as usize];
    for py in 0..height {
        for px in 0..width {
            let mut hits = 0;
            for sy in 0..N {
                for sx in 0..N {
                    let x = (px as f32 + (sx as f32 + 0.5) / N as f32) / scale;
                    let y = (py as f32 + (sy as f32 + 0.5) / N as f32) / scale;
                    hits += u32::from(inside(x, y));
                }
            }
            out[(py * width + px) as usize] = (hits * 255 / (N * N)) as u8;
        }
    }
    out
}

/// The distance from `p` to the segment `a`–`b`.
fn to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (cx, cy) = (a.0 + t * dx, a.1 + t * dy);
    ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt()
}

/// A straight stroke from one point to another.
type Segment = ((f32, f32), (f32, f32));

/// Whether `p` lies on a 1px stroke along `segments`, butt-ended, as Slint
/// strokes a `Path`.
fn stroked(p: (f32, f32), segments: &[Segment]) -> bool {
    segments.iter().any(|&(a, b)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = (dx * dx + dy * dy).sqrt();
        // Butt caps: only between the ends, along the segment.
        let along = ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length.max(1e-6);
        (0.0..=length).contains(&along) && to_segment(p, a, b) <= 0.5
    })
}

/// A closed rectangle's outline as segments, its corners joined (mitred).
fn outline_of(x0: f32, y0: f32, x1: f32, y1: f32) -> [Segment; 4] {
    [
        ((x0 - 0.5, y0), (x1 + 0.5, y0)),
        ((x1, y0), (x1, y1)),
        ((x1 + 0.5, y1), (x0 - 0.5, y1)),
        ((x0, y1), (x0, y0)),
    ]
}

impl ButtonGlyph {
    /// The glyph's strokes in its 10 × 10 box, as `TitleButton`'s paths.
    fn segments(self) -> Vec<Segment> {
        match self {
            ButtonGlyph::Minimise => vec![((1.0, 5.5), (9.0, 5.5))],
            ButtonGlyph::Maximise => outline_of(1.0, 1.0, 9.0, 9.0).to_vec(),
            ButtonGlyph::Restore => {
                let mut lines = outline_of(1.0, 3.0, 7.0, 9.0).to_vec();
                lines.extend([
                    ((3.0, 3.0), (3.0, 0.5)),
                    ((3.0, 1.0), (9.5, 1.0)),
                    ((9.0, 1.0), (9.0, 7.5)),
                    ((9.0, 7.0), (7.0, 7.0)),
                ]);
                lines
            }
            ButtonGlyph::Close => vec![((1.0, 1.0), (9.0, 9.0)), ((9.0, 1.0), (1.0, 9.0))],
            ButtonGlyph::CloseBevel => vec![((1.5, 1.5), (8.5, 8.5)), ((8.5, 1.5), (1.5, 8.5))],
        }
    }
}

impl Shape {
    /// Its box in logical pixels.
    fn size(self) -> (f32, f32) {
        match self {
            Shape::Corner(r) | Shape::Ring(r) => (f32::from(r), f32::from(r)),
            Shape::Logo(_) => (24.0, 22.0),
            Shape::Button(_) => (10.0, 10.0),
            Shape::Grip => (8.0, 8.0),
            Shape::Dot(d) => (f32::from(d), f32::from(d)),
        }
    }

    /// Whether a point of its box (logical pixels) is inked.
    fn inside(self) -> Box<dyn Fn(f32, f32) -> bool> {
        match self {
            Shape::Corner(r) => {
                let r = f32::from(r);
                Box::new(move |x, y| (x - r).powi(2) + (y - r).powi(2) <= r * r)
            }
            Shape::Ring(r) => {
                let r = f32::from(r);
                Box::new(move |x, y| {
                    let d = ((x - r).powi(2) + (y - r).powi(2)).sqrt();
                    d <= r && d >= r - 1.0
                })
            }
            Shape::Logo(lip) => {
                let rings = logo();
                // The box shows 24 / 1.75 × 22 / 1.75 grid units from the
                // logo's centre; the lip is drawn a pixel lower.
                let shift = if lip { 1.0 } else { 0.0 };
                Box::new(move |x, y| {
                    let gx = 12.0 + x / LOGO_SCALE;
                    let gy = 12.0 + (y - shift) / LOGO_SCALE;
                    even_odd(&rings, gx, gy)
                })
            }
            Shape::Button(glyph) => {
                let segments = glyph.segments();
                Box::new(move |x, y| stroked((x, y), &segments))
            }
            Shape::Grip => Box::new(|x, y| {
                [(6.0, 2.5), (2.2, 6.0), (6.0, 6.0)]
                    .iter()
                    .any(|&(cx, cy): &(f32, f32)| (x - cx).powi(2) + (y - cy).powi(2) <= 0.81)
            }),
            Shape::Dot(d) => {
                let r = f32::from(d) / 2.0;
                Box::new(move |x, y| (x - r).powi(2) + (y - r).powi(2) <= r * r)
            }
        }
    }
}

/// The corner mark's scale: the logo at 1.75 with its centre on the
/// window's corner (`corner-mark.slint`).
const LOGO_SCALE: f32 = 1.75;

/// Zyme's logo, `crates/zyme-app/ui/icons/logo.svg`'s one even-odd path on
/// its 24-unit grid, as `corner-mark.slint` copies it.
pub const LOGO: &str = "M9.32 2.28C7.45 2.61 5.45 3.99 3.57 6.25C2.5 7.54 1.6 9.27 1.42 10.38C1.41 10.42 1.39 10.55 1.36 10.65C1.34 10.75 1.31 10.96 1.29 11.12C1.27 11.28 1.25 11.48 1.23 11.57C1 13.36 1.84 15.11 3.96 17.28C6.43 19.8 8.44 21.28 10.04 21.73C10.74 21.93 11.87 22.01 12.45 21.89C12.56 21.87 12.73 21.84 12.84 21.82C14.51 21.55 17.47 20.19 19.04 18.98C22.01 16.68 23 12.7 21.26 10.07C20.68 9.18 20.09 8.61 18.47 7.38C18.29 7.24 18.06 7.06 17.94 6.98C17.83 6.89 17.56 6.69 17.36 6.53C17.15 6.38 16.81 6.11 16.6 5.95C12.46 2.76 10.94 1.99 9.32 2.28ZM9.96 4.11C11.39 4.24 13.23 5.24 15.31 7.02C15.75 7.39 16.05 7.65 16.26 7.84C16.38 7.96 16.53 8.09 16.6 8.15C17.47 8.92 18.82 10.22 19.26 10.71C22.11 13.92 20.1 17.72 14.58 19.55C11.25 20.66 8.93 20.02 6.2 17.23C2.05 12.99 1.62 10.75 4.34 7.38C5.97 5.36 7.57 4.26 9.09 4.11C9.26 4.09 9.73 4.09 9.96 4.11ZM9.63 6.15C7.81 6.31 5.79 8.3 5.26 10.46C4.63 13.02 7.14 17.2 9.97 18.3C12 19.09 14.79 18.52 16.88 16.9C19.64 14.77 18.92 12.24 14.44 8.33C12.63 6.74 11.05 6.03 9.63 6.15ZM11.51 9.06C13.43 9.43 15.85 11.71 16.23 13.5C16.82 16.2 12.58 18.23 9.94 16.5C7.9 15.16 7.32 12.37 8.66 10.35C9.39 9.26 10.34 8.83 11.51 9.06Z";

/// The logo's path as closed polygons (each cubic flattened to 16 lines).
/// It holds only `M`, `C` and `Z`.
fn logo() -> Vec<Vec<(f32, f32)>> {
    let mut rings = Vec::new();
    let mut ring: Vec<(f32, f32)> = Vec::new();
    let mut numbers = Vec::new();
    let mut command = ' ';
    let flush = |command: char, numbers: &mut Vec<f32>, ring: &mut Vec<(f32, f32)>| {
        match command {
            'M' if numbers.len() >= 2 => ring.push((numbers[0], numbers[1])),
            'C' => {
                for c in numbers.as_chunks::<6>().0 {
                    let p0 = ring.last().copied().unwrap_or((c[4], c[5]));
                    let (p1, p2, p3) = ((c[0], c[1]), (c[2], c[3]), (c[4], c[5]));
                    for step in 1..=16 {
                        let t = step as f32 / 16.0;
                        let u = 1.0 - t;
                        let x = u * u * u * p0.0
                            + 3.0 * u * u * t * p1.0
                            + 3.0 * u * t * t * p2.0
                            + t * t * t * p3.0;
                        let y = u * u * u * p0.1
                            + 3.0 * u * u * t * p1.1
                            + 3.0 * u * t * t * p2.1
                            + t * t * t * p3.1;
                        ring.push((x, y));
                    }
                }
            }
            _ => {}
        }
        numbers.clear();
    };
    let mut token = String::new();
    for ch in LOGO.chars().chain(std::iter::once(' ')) {
        if ch.is_ascii_alphabetic() || ch == ' ' || ch == ',' {
            if let Ok(n) = token.parse::<f32>() {
                numbers.push(n);
            }
            token.clear();
            if ch.is_ascii_alphabetic() {
                flush(command, &mut numbers, &mut ring);
                if ch == 'Z' && !ring.is_empty() {
                    rings.push(std::mem::take(&mut ring));
                }
                command = ch;
            }
        } else {
            token.push(ch);
        }
    }
    rings
}

/// Whether `(x, y)` is inside `rings` by the even-odd rule.
fn even_odd(rings: &[Vec<(f32, f32)>], x: f32, y: f32) -> bool {
    let mut inside = false;
    for ring in rings {
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0) {
                inside = !inside;
            }
        }
    }
    inside
}

/// How a run of text is set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub face: Face,
    /// The em, in window pixels.
    pub size: f32,
    /// Added after every glyph, in window pixels (Slint's `letter-spacing`).
    pub spacing: f32,
}

impl TextStyle {
    pub fn new(face: Face, size: f32) -> TextStyle {
        TextStyle {
            face,
            size,
            spacing: 0.0,
        }
    }

    pub fn tracked(self, spacing: f32) -> TextStyle {
        TextStyle { spacing, ..self }
    }
}

/// A face's vertical measures at a size, in window pixels: from the
/// baseline up to the ascent and down to the descent, and a line's height.
pub fn metrics(fonts: &Fonts, style: TextStyle) -> (f32, f32, f32) {
    let font = fonts
        .font(style.face)
        .as_scaled(fonts.scale(style.face, style.size));
    let (ascent, descent) = (font.ascent(), -font.descent());
    (ascent, descent, ascent + descent + font.line_gap())
}

/// One glyph of a laid-out line: which, and where its pen stands.
#[derive(Debug, Clone, Copy)]
pub struct Placed {
    pub glyph: GlyphId,
    pub x: f32,
}

/// Lays `text` out on one line from x = 0: each glyph's pen position, and
/// the line's advance.
pub fn layout(fonts: &Fonts, style: TextStyle, text: &str) -> (Vec<Placed>, f32) {
    let font = fonts
        .font(style.face)
        .as_scaled(fonts.scale(style.face, style.size));
    let mut placed = Vec::with_capacity(text.len());
    let mut x = 0.0;
    let mut last: Option<GlyphId> = None;
    for ch in text.chars() {
        let glyph = font.glyph_id(ch);
        if let Some(last) = last {
            x += font.kern(last, glyph);
        }
        placed.push(Placed { glyph, x });
        x += font.h_advance(glyph) + style.spacing;
        last = Some(glyph);
    }
    (placed, x)
}

/// The width `text` takes.
pub fn width(fonts: &Fonts, style: TextStyle, text: &str) -> f32 {
    layout(fonts, style, text).1
}

/// `text`, cut short with an ellipsis where it would pass `room`.
pub fn elide(fonts: &Fonts, style: TextStyle, text: &str, room: f32) -> String {
    if width(fonts, style, text) <= room {
        return text.to_owned();
    }
    let mut cut = text.to_owned();
    while !cut.is_empty() {
        cut.pop();
        let tried = format!("{}…", cut.trim_end());
        if width(fonts, style, &tried) <= room {
            return tried;
        }
    }
    String::new()
}

/// `text` broken into lines no wider than `room`: at its own line breaks,
/// then between words, a word wider than `room` broken where it must; at
/// most `most` lines, the last cut short with an ellipsis when more would
/// follow ([534]: an exhibition's description in the menu).
pub fn wrap(fonts: &Fonts, style: TextStyle, text: &str, room: f32, most: usize) -> Vec<String> {
    let fits = |line: &str| width(fonts, style, line) <= room;
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let tried = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if fits(&tried) {
                line = tried;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            // A word too wide for a line of its own is broken in it.
            for ch in word.chars() {
                line.push(ch);
                if !fits(&line) && line.chars().count() > 1 {
                    line.pop();
                    lines.push(std::mem::replace(&mut line, ch.to_string()));
                }
            }
        }
        lines.push(line);
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    if lines.len() > most {
        lines.truncate(most);
        if let Some(last) = lines.last_mut() {
            *last = elide(fonts, style, &format!("{last} …"), room);
            if !last.ends_with('…') {
                last.push('…');
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_faces_set_every_character_the_overlay_uses() {
        let fonts = Fonts::new();
        let used = "GALLERY Click to look around · WASD 0123456789 ms fps % – ▸ ✓ …";
        for face in [Face::Sans, Face::Mono] {
            for ch in used.chars().filter(|c| !c.is_whitespace()) {
                // ▸ is drawn in the mono face only, ✓ in Inter, as ZMenu does.
                if (face == Face::Sans && ch == '▸') || (face == Face::Mono && ch == '✓') {
                    continue;
                }
                assert_ne!(fonts.font(face).glyph_id(ch).0, 0, "{face:?} has no {ch:?}");
            }
        }
    }

    #[test]
    fn a_glyph_is_rasterised_once_and_sized_by_its_em() {
        let fonts = Fonts::new();
        let mut atlas = Atlas::new();
        let h = fonts.font(Face::Sans).glyph_id('H');
        let small = atlas.glyph(&fonts, Face::Sans, h, 13.0, 0).expect("ink");
        assert_eq!(atlas.glyph(&fonts, Face::Sans, h, 13.0, 0), Some(small));
        let big = atlas.glyph(&fonts, Face::Sans, h, 26.0, 0).expect("ink");
        assert!(big.height >= small.height * 2 - 1 && big.height <= small.height * 2 + 1);
        // Inter's capitals are about 0.73 em.
        assert!((9..=11).contains(&small.height), "{small:?}");
        let space = fonts.font(Face::Sans).glyph_id(' ');
        assert_eq!(atlas.glyph(&fonts, Face::Sans, space, 13.0, 0), None);
    }

    #[test]
    fn text_is_tracked_and_elided() {
        let fonts = Fonts::new();
        let style = TextStyle::new(Face::Mono, 10.0);
        let plain = width(&fonts, style, "GALLERY");
        // JetBrains Mono's advance is 0.6 em.
        assert!((plain - 42.0).abs() < 0.5, "{plain}");
        let tracked = width(&fonts, style.tracked(0.8), "GALLERY");
        assert!((tracked - plain - 7.0 * 0.8).abs() < 1e-3);
        assert_eq!(elide(&fonts, style, "GALLERY", 100.0), "GALLERY");
        let cut = elide(&fonts, style, "GALLERY", 30.0);
        assert!(
            cut.ends_with('…') && width(&fonts, style, &cut) <= 30.0,
            "{cut}"
        );
    }

    #[test]
    fn the_logo_is_the_corner_marks_path_and_is_filled_even_odd() {
        let rings = logo();
        assert_eq!(rings.len(), 4, "four rings, as logo.svg has");
        // Down the middle the fill alternates at every ring's two edges:
        // two inked bands each side of the centre, the core left clear.
        let column: Vec<bool> = (0..2400)
            .map(|y| even_odd(&rings, 12.0, y as f32 / 100.0))
            .collect();
        let changes = column.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert_eq!(changes, 8);
        assert!(!even_odd(&rings, 12.0, 13.0), "the core is clear");
        assert!(!even_odd(&rings, 0.5, 0.5), "outside");
        let mut atlas = Atlas::new();
        let etch = atlas.shape(Shape::Logo(false), 1.0).expect("room");
        assert_eq!((etch.width, etch.height), (24, 22));
        let ink: u32 = (0..etch.height)
            .flat_map(|y| (0..etch.width).map(move |x| (x, y)))
            .map(|(x, y)| u32::from(atlas.pixels[((etch.y + y) * SIZE + etch.x + x) as usize]))
            .sum();
        assert!(ink > 0, "the quarter of the logo shows");
    }
}
