//! What's drawn over the orb, as flat rectangles in window pixels: the panel
//! of live controls and presets, the right-click menu and a line of status.
//! Text is laid out from the built-in bitmap face (`font.rs`, Gallery's).
//! Where things are is worked out here too, so a press finds what it's on;
//! none of it needs a GPU.

use bytemuck::{Pod, Zeroable};

use crate::font;
use crate::look::{Control, Look};

const GROUND: [f32; 4] = [0.05, 0.05, 0.06, 0.88];
const LINE: [f32; 4] = [1.0, 1.0, 1.0, 0.16];
const CHOSEN: [f32; 4] = [1.0, 1.0, 1.0, 0.12];
const TEXT: [f32; 4] = [0.93, 0.94, 0.96, 0.95];
const FAINT: [f32; 4] = [0.93, 0.94, 0.96, 0.55];

/// Sizes in pixels at scale 1.
const MARGIN: f32 = 12.0;
const PAD: f32 = 10.0;
const WIDTH: f32 = 330.0;
const ROW: f32 = 24.0;
const BAR_X: f32 = 160.0;
const VALUE_X: f32 = 86.0;
const HINTS: [&str; 3] = ["S: SAVE AS A PRESET   R: RESET", "ENTER: RECALL   DELETE: REMOVE", "TAB: CLOSE"];
/// The longest a preset's name can be.
pub const NAME_MAX: usize = 20;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 2],
    pub color: [f32; 4],
}

/// The panel's state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Panel {
    pub open: bool,
    /// The row the keys act on: a control, then the presets by name.
    pub selected: usize,
    /// A preset's name being typed.
    pub naming: Option<String>,
}

/// What a point of the panel is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    /// A control's row, and how far along its bar the point is (`None` off
    /// the bar).
    Control(Control, Option<f32>),
    Preset(usize),
    /// The panel, but nothing to press.
    Ground,
}

/// Everything drawn over the orb this frame.
pub struct Overlay<'a> {
    pub width: f32,
    pub height: f32,
    /// The window's scale factor.
    pub scale: f32,
    pub look: &'a Look,
    pub panel: &'a Panel,
    pub presets: &'a [&'a str],
    /// The right-click menu's corner.
    pub menu: Option<[f32; 2]>,
    /// The pointer, to light the menu's item under it.
    pub pointer: [f32; 2],
    pub status: Option<&'a str>,
}

/// A rectangle: x, y, width, height.
type Rect = [f32; 4];

fn inside(rect: Rect, point: [f32; 2]) -> bool {
    point[0] >= rect[0] && point[0] < rect[0] + rect[2] && point[1] >= rect[1] && point[1] < rect[1] + rect[3]
}

/// Whether a typed character can be part of a preset's name: one the face
/// can draw, or a space.
pub fn nameable(c: char) -> bool {
    c == ' ' || font::glyph(c).is_some()
}

/// The panel's rows, top to bottom, as (y from the panel's top, what's
/// there), at scale 1, and the panel's whole height.
fn rows(presets: usize, naming: bool) -> (Vec<f32>, f32) {
    let mut y = PAD;
    let mut tops = Vec::new();
    for _ in 0..Control::ALL.len() {
        tops.push(y);
        y += ROW;
    }
    // The PRESETS heading.
    y += PAD + ROW;
    for _ in 0..presets {
        tops.push(y);
        y += ROW;
    }
    if naming {
        y += ROW;
    }
    y += PAD / 2.0 + HINTS.len() as f32 * ROW * 0.75 + PAD;
    (tops, y)
}

impl Overlay<'_> {
    /// Whole window pixels per font pixel, so glyph edges stay crisp.
    fn unit(&self) -> f32 {
        self.scale.round().max(1.0)
    }

    fn panel_rect(&self) -> Rect {
        let (_, height) = rows(self.presets.len(), self.panel.naming.is_some());
        [MARGIN * self.scale, MARGIN * self.scale, WIDTH * self.scale, height * self.scale]
    }

    fn bar_rect(&self, top: f32) -> Rect {
        let [x, y, w, _] = self.panel_rect();
        let s = self.scale;
        [x + BAR_X * s, y + (top + ROW / 2.0 - 3.0) * s, w - (BAR_X + PAD) * s, 6.0 * s]
    }

    /// What the window point is on the panel; `None` off it (or closed).
    pub fn hit(&self, point: [f32; 2]) -> Option<Hit> {
        if !self.panel.open || !inside(self.panel_rect(), point) {
            return None;
        }
        let [x, y, w, _] = self.panel_rect();
        let (tops, _) = rows(self.presets.len(), self.panel.naming.is_some());
        let row = tops.iter().position(|&top| inside([x, y + top * self.scale, w, ROW * self.scale], point));
        Some(match row {
            Some(row) if row < Control::ALL.len() => {
                let bar = self.bar_rect(tops[row]);
                // A little slack either end, so the ends can be reached.
                let slack = 6.0 * self.scale;
                let on_bar = point[0] >= bar[0] - slack && point[0] <= bar[0] + bar[2] + slack;
                Hit::Control(Control::ALL[row], on_bar.then(|| self.along(row, point[0])))
            }
            Some(row) => Hit::Preset(row - Control::ALL.len()),
            None => Hit::Ground,
        })
    }

    /// How far along control `row`'s bar the window x is, 0 to 1: for a drag
    /// that began on the bar and has left it.
    pub fn along(&self, row: usize, x: f32) -> f32 {
        let (tops, _) = rows(self.presets.len(), self.panel.naming.is_some());
        let bar = self.bar_rect(tops.get(row).copied().unwrap_or(0.0));
        ((x - bar[0]) / bar[2].max(1.0)).clamp(0.0, 1.0)
    }

    fn menu_rect(&self) -> Option<Rect> {
        let at = self.menu?;
        let s = self.scale;
        let (w, h) = (120.0 * s, 30.0 * s);
        // Kept inside the window.
        Some([at[0].min(self.width - w).max(0.0), at[1].min(self.height - h).max(0.0), w, h])
    }

    /// Whether the window point is on the menu's one item, Copy.
    pub fn on_copy(&self, point: [f32; 2]) -> bool {
        self.menu_rect().is_some_and(|rect| inside(rect, point))
    }

    /// The rectangles, as triangles in clip space.
    pub fn build(&self) -> Vec<Vertex> {
        let mut canvas = Canvas { vertices: Vec::new(), width: self.width.max(1.0), height: self.height.max(1.0) };
        let (s, size) = (self.scale, self.unit() * 2.0);
        let text_h = font::GLYPH_H as f32 * size;
        if self.panel.open {
            let rect = self.panel_rect();
            let [x, y, w, _] = rect;
            canvas.framed(rect, s);
            let (tops, _) = rows(self.presets.len(), self.panel.naming.is_some());
            let text_y = |top: f32| (y + top * s + (ROW * s - text_h) / 2.0).round();
            for (row, &top) in tops.iter().enumerate() {
                if row == self.panel.selected && self.panel.naming.is_none() {
                    canvas.rect([x, y + top * s, w, ROW * s], CHOSEN);
                }
                match Control::ALL.get(row) {
                    Some(&control) => {
                        canvas.text(control.name(), x + PAD * s, text_y(top), size, TEXT);
                        canvas.text(&self.look.text(control), x + VALUE_X * s, text_y(top), size, FAINT);
                        let bar = self.bar_rect(top);
                        canvas.rect(bar, LINE);
                        canvas.rect([bar[0], bar[1], bar[2] * self.look.fraction(control), bar[3]], TEXT);
                    }
                    None => {
                        let name = self.presets.get(row - Control::ALL.len()).copied().unwrap_or_default();
                        canvas.text(name, x + PAD * s, text_y(top), size, TEXT);
                    }
                }
            }
            let mut top = PAD + Control::ALL.len() as f32 * ROW + PAD;
            canvas.rect([x + PAD * s, y + (top - PAD / 2.0) * s, w - 2.0 * PAD * s, s.max(1.0)], LINE);
            let heading = if self.presets.is_empty() { "presets: none yet" } else { "presets" };
            canvas.text(heading, x + PAD * s, text_y(top), size, FAINT);
            top += ROW * (1 + self.presets.len()) as f32;
            if let Some(name) = &self.panel.naming {
                canvas.rect([x, y + top * s, w, ROW * s], CHOSEN);
                let label = format!("name: {name}");
                canvas.text(&label, x + PAD * s, text_y(top), size, TEXT);
                // The caret.
                let end = x + PAD * s + (label.chars().count() as u32 * font::ADVANCE) as f32 * size;
                canvas.rect([end, text_y(top), size, text_h], TEXT);
                top += ROW;
            }
            top += PAD / 2.0;
            let hints = if self.panel.naming.is_some() { ["ENTER: SAVE   ESC: CANCEL", "", ""] } else { HINTS };
            for hint in hints {
                // A font pixel smaller than the rows.
                let small = (size - self.unit()).max(1.0);
                canvas.text(hint, x + PAD * s, (y + top * s).round(), small, FAINT);
                top += ROW * 0.75;
            }
        }
        if let Some(status) = self.status {
            let w = font::text_width(status) as f32 * size + 2.0 * PAD * s;
            let rect = [((self.width - w) / 2.0).round(), self.height - (MARGIN + ROW + PAD) * s, w, (ROW + PAD) * s];
            canvas.framed(rect, s);
            canvas.text(status, rect[0] + PAD * s, (rect[1] + (rect[3] - text_h) / 2.0).round(), size, TEXT);
        }
        if let Some(rect) = self.menu_rect() {
            canvas.framed(rect, s);
            if inside(rect, self.pointer) {
                canvas.rect(rect, CHOSEN);
            }
            canvas.text("Copy", rect[0] + PAD * s, (rect[1] + (rect[3] - text_h) / 2.0).round(), size, TEXT);
            let keys = "CTRL C";
            let keys_x = rect[0] + rect[2] - PAD * s - font::text_width(keys) as f32 * (size - self.unit()).max(1.0);
            canvas.text(
                keys,
                keys_x,
                (rect[1] + (rect[3] - text_h) / 2.0 + self.unit() * 2.0).round(),
                (size - self.unit()).max(1.0),
                FAINT,
            );
        }
        canvas.vertices
    }
}

/// Builds rectangles in window pixels and converts them to clip space.
struct Canvas {
    vertices: Vec<Vertex>,
    width: f32,
    height: f32,
}

impl Canvas {
    fn rect(&mut self, [x, y, w, h]: Rect, color: [f32; 4]) {
        let to_clip = |px: f32, py: f32| [px / self.width * 2.0 - 1.0, 1.0 - py / self.height * 2.0];
        let (a, b, c, d) = (to_clip(x, y), to_clip(x + w, y), to_clip(x, y + h), to_clip(x + w, y + h));
        self.vertices.extend([a, c, b, b, c, d].map(|position| Vertex { position, color }));
    }

    /// A ground with a hairline round it.
    fn framed(&mut self, rect: Rect, scale: f32) {
        let line = scale.round().max(1.0);
        self.rect([rect[0] - line, rect[1] - line, rect[2] + 2.0 * line, rect[3] + 2.0 * line], LINE);
        self.rect(rect, GROUND);
    }

    /// Text with its top-left corner at (`x`, `y`), `size` window pixels per
    /// font pixel.
    fn text(&mut self, text: &str, x: f32, y: f32, size: f32, color: [f32; 4]) {
        font::layout(text, |fx, fy, run| {
            self.rect([x + fx as f32 * size, y + fy as f32 * size, run as f32 * size, size], color);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlay<'a>(look: &'a Look, panel: &'a Panel, presets: &'a [&'a str]) -> Overlay<'a> {
        Overlay {
            width: 1280.0,
            height: 720.0,
            scale: 1.0,
            look,
            panel,
            presets,
            menu: None,
            pointer: [0.0; 2],
            status: None,
        }
    }

    #[test]
    fn a_closed_panel_draws_nothing_and_takes_no_press() {
        let (look, panel) = (Look::default(), Panel::default());
        let overlay = overlay(&look, &panel, &[]);
        assert!(overlay.build().is_empty());
        assert_eq!(overlay.hit([40.0, 40.0]), None);
    }

    #[test]
    fn a_press_finds_the_control_and_how_far_along_its_bar() {
        let look = Look::default();
        let panel = Panel { open: true, ..Panel::default() };
        let presets = ["flat", "deep"];
        let overlay = overlay(&look, &panel, &presets);
        let vertices = overlay.build();
        assert!(!vertices.is_empty());
        assert!(vertices.iter().all(|v| v.position.iter().all(|c| (-1.0..=1.0).contains(c))), "inside the window");

        // Row by row down the left: the seven controls, off their bars.
        for (row, control) in Control::ALL.into_iter().enumerate() {
            let y = MARGIN + PAD + ROW * row as f32 + ROW / 2.0;
            assert_eq!(overlay.hit([MARGIN + 20.0, y]), Some(Hit::Control(control, None)));
            // The bar's two ends and its middle.
            let (left, right) = (MARGIN + BAR_X, MARGIN + WIDTH - PAD);
            assert_eq!(overlay.hit([left, y]), Some(Hit::Control(control, Some(0.0))));
            assert_eq!(overlay.hit([right, y]), Some(Hit::Control(control, Some(1.0))));
            let Some(Hit::Control(_, Some(middle))) = overlay.hit([(left + right) / 2.0, y]) else {
                panic!("the bar's middle");
            };
            assert!((middle - 0.5).abs() < 1e-4);
            assert_eq!(overlay.along(row, -500.0), 0.0);
            assert_eq!(overlay.along(row, 5000.0), 1.0);
        }
        // Then the presets, under their heading.
        let first = MARGIN + PAD + ROW * 7.0 + PAD + ROW + ROW / 2.0;
        assert_eq!(overlay.hit([MARGIN + 20.0, first]), Some(Hit::Preset(0)));
        assert_eq!(overlay.hit([MARGIN + 20.0, first + ROW]), Some(Hit::Preset(1)));
        assert_eq!(overlay.hit([MARGIN + 20.0, first - ROW]), Some(Hit::Ground), "the heading");
        // And nothing off the panel.
        assert_eq!(overlay.hit([MARGIN + WIDTH + 5.0, first]), None);
        assert_eq!(overlay.hit([640.0, 700.0]), None);
    }

    #[test]
    fn the_menu_stays_in_the_window() {
        let (look, panel) = (Look::default(), Panel::default());
        let mut overlay = overlay(&look, &panel, &[]);
        assert!(!overlay.on_copy([10.0, 10.0]));
        overlay.menu = Some([1275.0, 715.0]);
        assert!(overlay.on_copy([1270.0, 710.0]));
        assert!(!overlay.on_copy([1000.0, 710.0]));
        assert!(overlay.build().iter().all(|v| v.position.iter().all(|c| (-1.01..=1.01).contains(c))));
        overlay.menu = Some([100.0, 100.0]);
        assert!(overlay.on_copy([110.0, 110.0]));
        assert!(!overlay.on_copy([90.0, 110.0]));
    }

    #[test]
    fn every_word_drawn_is_in_the_face() {
        let words = HINTS.iter().copied().chain(Control::ALL.map(Control::name)).chain([
            "presets: none yet",
            "name: ",
            "Copy",
            "CTRL C",
            "ENTER: SAVE   ESC: CANCEL",
            "copied",
            "no pictures in",
            "could not open Look",
            "could not copy",
            "-0.87 4752 12.5",
        ]);
        for word in words {
            for c in word.chars().filter(|c| !c.is_whitespace()) {
                assert!(font::glyph(c).is_some(), "no glyph for {c:?} in {word:?}");
            }
        }
        assert!(nameable('a') && nameable(' ') && nameable('7') && !nameable('_') && !nameable('é'));
    }
}
