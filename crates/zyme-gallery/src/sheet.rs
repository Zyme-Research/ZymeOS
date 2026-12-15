//! The Save exhibition sheet ([534]): Gallery's menu ▸ Save exhibition…
//! asks for a description before the `.gal` is written. A panel in the
//! menu's look, centred over the room: "Save exhibition", a field for the
//! description (plain text, typed; Backspace takes the last character back,
//! Enter saves, Escape cancels), where it goes (the output folder, io.json),
//! and Cancel and Save. The design system's `ZField` is Slint's and Gallery
//! links none, so the field is drawn here as the menu is: a channel under
//! Tight bevel, a hairline box under Original, the text wrapped in it and
//! the caret after its last character.

use gallery_core::exhibition::MAX_DESCRIPTION;
use zyme_settings::theme::Look;

use crate::atlas::{self, Face, Fonts, TextStyle};
use crate::paint::Painter;
use crate::palette::Palette;

/// The sheet's two buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Cancel,
    Save,
}

/// An open sheet: the description typed so far and where it will go.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub text: String,
    /// The output folder, as it's shown (`~/Gallery`).
    pub folder: String,
    pub hover: Option<Button>,
}

/// Where the sheet's parts lie, window pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub panel: [f32; 4],
    pub field: [f32; 4],
    pub cancel: [f32; 4],
    pub save: [f32; 4],
}

const WIDTH: f32 = 380.0;
const PAD: f32 = 16.0;
const LINE: f32 = 17.0;
/// Lines of the field shown; a longer description shows its end.
const FIELD_LINES: usize = 4;
const BUTTON: f32 = 26.0;

fn title_style(scale: f32) -> TextStyle {
    TextStyle::new(Face::Sans, 13.0 * scale)
}

fn text_style(scale: f32) -> TextStyle {
    TextStyle::new(Face::Sans, 12.0 * scale)
}

fn small_style(scale: f32) -> TextStyle {
    TextStyle::new(Face::Sans, 11.0 * scale)
}

impl Sheet {
    pub fn new(folder: String) -> Sheet {
        Sheet {
            text: String::new(),
            folder,
            hover: None,
        }
    }

    /// Typed text, its control characters left out, up to the longest
    /// description kept.
    pub fn type_text(&mut self, typed: &str) {
        for ch in typed.chars().filter(|ch| !ch.is_control()) {
            if self.text.chars().count() >= MAX_DESCRIPTION {
                return;
            }
            self.text.push(ch);
        }
    }

    pub fn backspace(&mut self) {
        self.text.pop();
    }

    /// The sheet in a `width` × `height` window, centred.
    pub fn layout(&self, scale: f32, width: f32, height: f32) -> Layout {
        let px = |v: f32| (v * scale).round();
        let w = px(WIDTH).min(width);
        let field_h = px(LINE) * FIELD_LINES as f32 + px(12.0);
        // Title, label, field, where, buttons, with the gaps between.
        let h = px(PAD)
            + px(20.0)
            + px(8.0)
            + px(16.0)
            + px(4.0)
            + field_h
            + px(6.0)
            + px(16.0)
            + px(14.0)
            + px(BUTTON)
            + px(PAD);
        let x = ((width - w) / 2.0).round().max(0.0);
        let y = ((height - h) / 2.0).round().max(0.0);
        let field_top = y + px(PAD) + px(20.0) + px(8.0) + px(16.0) + px(4.0);
        let field = [x + px(PAD), field_top, x + w - px(PAD), field_top + field_h];
        let buttons_top = y + h - px(PAD) - px(BUTTON);
        let save = [
            x + w - px(PAD) - px(72.0),
            buttons_top,
            x + w - px(PAD),
            buttons_top + px(BUTTON),
        ];
        let cancel = [
            save[0] - px(8.0) - px(72.0),
            buttons_top,
            save[0] - px(8.0),
            buttons_top + px(BUTTON),
        ];
        Layout {
            panel: [x, y, x + w, y + h],
            field,
            cancel,
            save,
        }
    }

    /// The button under `(x, y)`, if any.
    pub fn over(layout: &Layout, x: f32, y: f32) -> Option<Button> {
        let inside = |r: &[f32; 4]| x >= r[0] && x < r[2] && y >= r[1] && y < r[3];
        if inside(&layout.save) {
            Some(Button::Save)
        } else if inside(&layout.cancel) {
            Some(Button::Cancel)
        } else {
            None
        }
    }

    /// The lines the field shows: the description wrapped to it, its last
    /// [`FIELD_LINES`], so the caret is always in view.
    fn shown_lines(&self, fonts: &Fonts, scale: f32, room: f32) -> Vec<String> {
        let mut lines = atlas::wrap(fonts, text_style(scale), &self.text, room, usize::MAX);
        if self.text.ends_with(' ') && !lines.is_empty() {
            // The wrap trims a trailing space; the caret shouldn't lose it.
            if let Some(last) = lines.last_mut() {
                last.push(' ');
            }
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        let skip = lines.len().saturating_sub(FIELD_LINES);
        lines.split_off(skip)
    }

    pub fn paint(
        &self,
        painter: &mut Painter<'_>,
        look: Look,
        p: &Palette,
        width: f32,
        height: f32,
    ) {
        let scale = painter.scale;
        let px = |v: f32| (v * scale).round();
        let layout = self.layout(scale, width, height);
        let bevel = look.bevel();
        let radius = if bevel { 3.0 } else { 0.0 };
        let edge = if bevel { p.outline } else { p.line };
        let [x0, y0, x1, _] = layout.panel;
        painter.shadow(layout.panel, 16.0, p.scrim);
        painter.rounded(layout.panel, radius, &Painter::flat(p.ground));
        painter.rounded_border(layout.panel, radius, edge);

        let title = title_style(scale);
        let top = y0 + px(PAD);
        let baseline = painter.centre_line(title, top, top + px(20.0));
        painter.text(title, "Save exhibition", x0 + px(PAD), baseline, p.ink);
        let small = small_style(scale);
        let label_top = top + px(20.0) + px(8.0);
        let baseline = painter.centre_line(small, label_top, label_top + px(16.0));
        painter.text(small, "Description", x0 + px(PAD), baseline, p.muted);

        // The field: sunken under Tight bevel, boxed under Original.
        let field = layout.field;
        if bevel {
            painter.rounded(field, radius, &Painter::flat(p.channel));
        }
        painter.rounded_border(field, radius, edge);
        let style = text_style(scale);
        let room = field[2] - field[0] - px(16.0);
        let lines = self.shown_lines(painter.fonts, scale, room);
        let mut caret = (field[0] + px(8.0), field[1] + px(6.0));
        for (index, line) in lines.iter().enumerate() {
            let row = field[1] + px(6.0) + px(LINE) * index as f32;
            let baseline = painter.centre_line(style, row, row + px(LINE));
            let end = painter.text(style, line, field[0] + px(8.0), baseline, p.ink);
            caret = (end, row);
        }
        if self.text.is_empty() {
            let baseline = painter.centre_line(style, caret.1, caret.1 + px(LINE));
            painter.text(
                style,
                "What the exhibition is (optional)",
                field[0] + px(8.0),
                baseline,
                p.muted,
            );
        }
        let caret_x = caret.0.round();
        painter.rect(
            caret_x,
            caret.1 + px(2.0),
            caret_x + px(1.0).max(1.0),
            caret.1 + px(LINE) - px(2.0),
            p.ink,
        );

        let where_top = field[3] + px(6.0);
        let baseline = painter.centre_line(small, where_top, where_top + px(16.0));
        let place = atlas::elide(
            painter.fonts,
            small,
            &format!("Saved to {} as a .gal file", self.folder),
            x1 - x0 - 2.0 * px(PAD),
        );
        painter.text(small, &place, x0 + px(PAD), baseline, p.muted);

        for (button, rect, label) in [
            (Button::Cancel, layout.cancel, "Cancel"),
            (Button::Save, layout.save, "Save"),
        ] {
            let primary = button == Button::Save;
            if primary {
                painter.rounded(rect, radius, &Painter::flat(p.ink));
            } else {
                painter.rounded_border(rect, radius, edge);
            }
            if self.hover == Some(button) {
                if primary {
                    painter.rounded_border(rect, radius, p.ink);
                } else {
                    painter.rounded(rect, radius, &Painter::flat(p.wash));
                    painter.rounded_border(rect, radius, edge);
                }
            }
            let w = painter.width(style, label);
            let baseline = painter.centre_line(style, rect[1], rect[3]);
            let x = (rect[0] + (rect[2] - rect[0] - w) / 2.0).round();
            painter.text(
                style,
                label,
                x,
                baseline,
                if primary { p.ground } else { p.ink },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_keeps_text_and_drops_control_characters() {
        let mut sheet = Sheet::new("~/Gallery".into());
        sheet.type_text("Ten from\tthe sea\u{7f}");
        assert_eq!(sheet.text, "Ten fromthe sea");
        sheet.backspace();
        assert_eq!(sheet.text, "Ten fromthe se");
        sheet.type_text(&"x".repeat(MAX_DESCRIPTION * 2));
        assert_eq!(sheet.text.chars().count(), MAX_DESCRIPTION);
    }

    #[test]
    fn it_sits_in_the_middle_with_save_to_the_right_of_cancel() {
        let sheet = Sheet::new("~/Gallery".into());
        let layout = sheet.layout(1.0, 1280.0, 720.0);
        let [x0, y0, x1, y1] = layout.panel;
        assert_eq!(((x0 + x1) / 2.0).round(), 640.0);
        assert!((((y0 + y1) / 2.0) - 360.0).abs() <= 1.0);
        assert!(layout.cancel[2] < layout.save[0]);
        let mid = |r: [f32; 4]| ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
        let (sx, sy) = mid(layout.save);
        let (cx, cy) = mid(layout.cancel);
        assert_eq!(Sheet::over(&layout, sx, sy), Some(Button::Save));
        assert_eq!(Sheet::over(&layout, cx, cy), Some(Button::Cancel));
        assert_eq!(Sheet::over(&layout, x0 + 2.0, y0 + 2.0), None);
    }
}
