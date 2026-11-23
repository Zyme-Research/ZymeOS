//! Gallery's own frame and title bar ([383]): `zyme-app`'s `AppWindow`
//! drawn by hand in the overlay, over the room, in both looks, so Gallery
//! keeps its own winit window and wgpu renderer and still wears the
//! desktop's chrome. Every measure is `AppWindow`'s (`TitleBar` in
//! `crates/zyme-app/ui/theme.slint`, `zyme_app::title_bar`'s margins); a
//! change there is a change here, and `the_frame_matches_app_window` fails
//! until it is made.
//!
//! **Original** ([317]): a 20px bar of the ground over the room (washed
//! while another window has the focus), the title in 11px mono caps 10px in,
//! minimise, maximise and close as ink glyphs in 28px buttons, and a 1px
//! hairline round the window. **Tight bevel** ([335]): the metal gradient
//! down the window showing as a 22px bar, 3px sides and the 18px status
//! rail, the corner mark cut into its top left, the title in 10px mono caps
//! from 25px in, 18px buttons with muted glyphs, the edges (the outline
//! round the window and the body, the lit top edge, the dark foot), and the
//! rail's channel and grip. Maximised the border, or the side frame and the
//! edges, go, as `AppWindow`'s do.
//!
//! The room is still drawn over the whole window, under the frame: the bar
//! and the rail hide its top and bottom rows rather than the renderer being
//! handed a smaller view, so the room's draw is exactly what it was.

use zyme_settings::theme::Look;

use crate::atlas::{ButtonGlyph, Face, Shape, TextStyle};
use crate::paint::{Gradient, Painter};
use crate::palette::{Palette, Rgba, with_alpha};

/// `TitleBar`'s measures, logical pixels.
pub const ORIGINAL_BAR: f32 = 20.0;
pub const BEVEL_BAR: f32 = 22.0;
pub const FRAME: f32 = 3.0;
pub const RADIUS: f32 = 3.0;
pub const RAIL: f32 = 18.0;
const CHANNEL: f32 = 12.0;
const GRIP: f32 = 8.0;
const GRIP_GAP: f32 = 7.0;
const TITLE_X: f32 = 25.0;
/// The invisible resize margin inside each edge, how far along an edge a
/// corner reaches, and Tight bevel's bottom-right grip square
/// (`zyme_app::title_bar::{MARGIN, CORNER, GRIP_AREA}`).
pub const MARGIN: f32 = 4.0;
pub const CORNER: f32 = 12.0;
pub const GRIP_AREA: f32 = 18.0;
/// The time within which a second press on the bar is a double-click.
pub const DOUBLE_CLICK_MS: u128 = 400;

/// One of the bar's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Minimise,
    Maximise,
    Close,
}

/// Where a point of the window falls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// The room (and the HUD over it).
    Body,
    /// The bar outside the buttons: a press moves the window.
    Bar,
    Button(Button),
    /// A resize margin: which edges (winit's directions, by name).
    Edge(Edge),
}

/// A resize direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

/// The frame as it is to be drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub look: Look,
    pub palette: Palette,
    pub title: String,
    /// The window has the focus.
    pub active: bool,
    pub maximised: bool,
    /// The button under the pointer.
    pub hover: Option<Button>,
    /// The status rail's words (Tight bevel): left and right, as written.
    pub rail_state: String,
    pub rail_place: String,
}

/// The rectangle of the window the room shows in, inside the frame:
/// left, top, right, bottom in window pixels.
pub type Body = [f32; 4];

impl Frame {
    fn bevel(&self) -> bool {
        self.look.bevel()
    }

    /// The bar's height, logical.
    pub fn bar(&self) -> f32 {
        if self.bevel() {
            BEVEL_BAR
        } else {
            ORIGINAL_BAR
        }
    }

    fn button_width(&self) -> f32 {
        if self.bevel() { 18.0 } else { 28.0 }
    }

    /// The side frame's width, logical: Tight bevel's 3px while not
    /// maximised.
    fn side(&self) -> f32 {
        if self.bevel() && !self.maximised {
            FRAME
        } else {
            0.0
        }
    }

    /// The part of a `width` × `height` window (window pixels) inside the
    /// frame.
    pub fn body(&self, width: f32, height: f32, scale: f32) -> Body {
        let px = |v: f32| (v * scale).round();
        let rail = if self.bevel() { px(RAIL) } else { 0.0 };
        [
            px(self.side()),
            px(self.bar()),
            width - px(self.side()),
            height - rail,
        ]
    }

    /// Each button's left and right edge, in window pixels, in the bar's
    /// order: minimise, maximise, close.
    fn buttons(&self, width: f32, scale: f32) -> [(Button, f32, f32); 3] {
        let px = |v: f32| (v * scale).round();
        let right = width - if self.bevel() { px(4.0) } else { 0.0 };
        let w = px(self.button_width());
        [
            (Button::Minimise, right - 3.0 * w, right - 2.0 * w),
            (Button::Maximise, right - 2.0 * w, right - w),
            (Button::Close, right - w, right),
        ]
    }

    /// What a point of the window is, as `AppWindow`'s touch areas and
    /// `zyme_app::title_bar::edges` have it: the resize margins first (not
    /// while maximised), then the buttons, then the bar.
    pub fn hit(&self, x: f32, y: f32, width: f32, height: f32, scale: f32) -> Hit {
        if !self.maximised
            && let Some(edge) = self.edge(x, y, width, height, scale)
        {
            return Hit::Edge(edge);
        }
        if y < (self.bar() * scale).round() {
            for (button, left, right) in self.buttons(width, scale) {
                if (left..right).contains(&x) {
                    return Hit::Button(button);
                }
            }
            return Hit::Bar;
        }
        Hit::Body
    }

    fn edge(&self, x: f32, y: f32, width: f32, height: f32, scale: f32) -> Option<Edge> {
        let (margin, corner) = (MARGIN * scale, CORNER * scale);
        let grip = GRIP_AREA * scale;
        if self.bevel() && x >= width - grip && y >= height - grip {
            return Some(Edge::SouthEast);
        }
        let (left, right) = (x < margin, x >= width - margin);
        let (top, bottom) = (y < margin, y >= height - margin);
        let (near_left, near_right) = (x < corner, x >= width - corner);
        let (near_top, near_bottom) = (y < corner, y >= height - corner);
        Some(match () {
            _ if (top && near_left) || (left && near_top) => Edge::NorthWest,
            _ if (top && near_right) || (right && near_top) => Edge::NorthEast,
            _ if (bottom && near_left) || (left && near_bottom) => Edge::SouthWest,
            _ if (bottom && near_right) || (right && near_bottom) => Edge::SouthEast,
            _ if top => Edge::North,
            _ if bottom => Edge::South,
            _ if left => Edge::West,
            _ if right => Edge::East,
            _ => return None,
        })
    }

    /// Draws the frame over a `width` × `height` window.
    pub fn paint(&self, painter: &mut Painter<'_>, width: f32, height: f32) {
        if self.bevel() {
            self.paint_bevel(painter, width, height);
        } else {
            self.paint_original(painter, width, height);
        }
    }

    fn title_colour(&self) -> Rgba {
        if self.active {
            self.palette.ink
        } else {
            self.palette.muted
        }
    }

    /// The title, from `x` to the first button, elided.
    fn paint_title(
        &self,
        painter: &mut Painter<'_>,
        style: TextStyle,
        x: f32,
        bar: f32,
        width: f32,
    ) {
        let first = self.buttons(width, painter.scale)[0].1;
        let title = self.title.to_uppercase();
        let shown = crate::atlas::elide(painter.fonts, style, &title, (first - x).max(0.0));
        let baseline = painter.centre_line(style, 0.0, bar);
        painter.text(style, &shown, x, baseline, self.title_colour());
    }

    fn paint_buttons(&self, painter: &mut Painter<'_>, width: f32, bar: f32) {
        let scale = painter.scale;
        let p = self.palette;
        for (button, left, right) in self.buttons(width, scale) {
            let hovered = self.hover == Some(button);
            if hovered {
                painter.rect(left, 0.0, right, bar, p.wash);
            }
            let glyph = match button {
                Button::Minimise => ButtonGlyph::Minimise,
                Button::Maximise if self.maximised => ButtonGlyph::Restore,
                Button::Maximise => ButtonGlyph::Maximise,
                Button::Close if self.bevel() => ButtonGlyph::CloseBevel,
                Button::Close => ButtonGlyph::Close,
            };
            let colour = if hovered || !self.bevel() {
                p.ink
            } else {
                p.muted
            };
            let size = painter.px(10.0);
            let x = left + ((right - left - size) / 2.0).round();
            let y = ((bar - size) / 2.0).round();
            painter.shape(Shape::Button(glyph), x, y, colour);
        }
    }

    fn paint_original(&self, painter: &mut Painter<'_>, width: f32, height: f32) {
        let p = self.palette;
        let bar = painter.px(ORIGINAL_BAR);
        // The bar is the window's ground, the focused one's running into
        // the app beneath; another's is washed.
        painter.rect(0.0, 0.0, width, bar, p.ground);
        if !self.active {
            painter.rect(0.0, 0.0, width, bar, p.wash);
        }
        let style =
            TextStyle::new(Face::Mono, 11.0 * painter.scale).tracked(0.064 * 11.0 * painter.scale);
        self.paint_title(painter, style, painter.px(10.0), bar, width);
        self.paint_buttons(painter, width, bar);
        if !self.maximised {
            // The hairline round the window, over its edge pixel.
            let w = painter.hairline();
            painter.rect(0.0, 0.0, width, w, p.line);
            painter.rect(0.0, height - w, width, height, p.line);
            painter.rect(0.0, w, w, height - w, p.line);
            painter.rect(width - w, w, width, height - w, p.line);
        }
    }

    fn paint_bevel(&self, painter: &mut Painter<'_>, width: f32, height: f32) {
        let p = self.palette;
        let scale = painter.scale;
        let px = move |v: f32| (v * scale).round();
        let (bar, rail, side) = (px(BEVEL_BAR), px(RAIL), px(self.side()));
        let framed = !self.maximised;
        let metal = Gradient {
            y0: 0.0,
            y1: height,
            top: if self.active {
                p.metal_top
            } else {
                p.metal_middle
            },
            middle: p.metal_middle,
            bottom: p.metal_bottom,
        };
        // The metal, only where it shows: the bar, the sides, the rail.
        let radius = if framed { RADIUS } else { 0.0 };
        if framed {
            // Opaque surface: the outer corners can't show what's behind
            // the window, so they are the outline's colour.
            let r = px(RADIUS);
            for (x0, y0) in [
                (0.0, 0.0),
                (width - r, 0.0),
                (0.0, height - r),
                (width - r, height - r),
            ] {
                painter.rect(x0, y0, x0 + r, y0 + r, p.outline);
            }
            painter.rounded([0.0, 0.0, width, bar], radius, &metal);
            painter.rounded([0.0, height - rail, width, height], radius, &metal);
            // The corner pieces drawn with the bar and the rail are only
            // the rounded ones' tops and feet: square the inside ends.
            painter.gradient(0.0, bar - px(RADIUS), width, bar, &metal);
            painter.gradient(
                0.0,
                height - rail,
                width,
                height - rail + px(RADIUS),
                &metal,
            );
            painter.gradient(0.0, bar, side, height - rail, &metal);
            painter.gradient(width - side, bar, width, height - rail, &metal);
        } else {
            painter.gradient(0.0, 0.0, width, bar, &metal);
            painter.gradient(0.0, height - rail, width, height, &metal);
        }

        // The corner mark, cut into the metal: the lip, then the logo.
        let lip = with_alpha(p.ink, if self.active { 0.1 } else { 0.05 });
        painter.shape(Shape::Logo(true), 0.0, 0.0, lip);
        painter.shape(Shape::Logo(false), 0.0, 0.0, p.etch);

        let size = 10.0 * painter.scale;
        let style = TextStyle::new(Face::Mono, size).tracked(0.08 * size);
        self.paint_title(painter, style, px(TITLE_X), bar, width);
        self.paint_buttons(painter, width, bar);
        self.paint_rail(painter, width, height, side);

        if framed {
            let w = painter.hairline();
            // The body's dark inset edge.
            let body = [side, bar, width - side, height - rail];
            painter.rect(body[0], body[1], body[2], body[1] + w, p.outline);
            painter.rect(body[0], body[3] - w, body[2], body[3], p.outline);
            painter.rect(body[0], body[1] + w, body[0] + w, body[3] - w, p.outline);
            painter.rect(body[2] - w, body[1] + w, body[2], body[3] - w, p.outline);
            // The lit top edge, past the corner mark.
            if self.active {
                painter.rect(
                    px(TITLE_X - 1.0),
                    w,
                    width - px(RADIUS),
                    2.0 * w,
                    with_alpha(p.ink, 0.2),
                );
            }
            // The dark foot.
            painter.rect(
                px(RADIUS),
                height - 2.0 * w,
                width - px(RADIUS),
                height - w,
                with_alpha(p.outline, 0.85),
            );
            // The outline round the window.
            painter.rounded_border([0.0, 0.0, width, height], RADIUS, p.outline);
        }
    }

    /// The status rail: one channel holding the state and the place, and
    /// the grip.
    fn paint_rail(&self, painter: &mut Painter<'_>, width: f32, height: f32, inset: f32) {
        let p = self.palette;
        let scale = painter.scale;
        let px = move |v: f32| (v * scale).round();
        let top = height - px(RAIL);
        let y0 = top + px((RAIL - CHANNEL) / 2.0);
        let x1 = width - px(FRAME + GRIP + GRIP_GAP);
        let channel = [inset, y0, x1, y0 + px(CHANNEL)];
        if channel[2] > channel[0] {
            painter.rounded(channel, RADIUS, &Painter::flat(p.channel));
            let w = painter.hairline();
            painter.rect(
                channel[0] + px(RADIUS - 1.0),
                y0,
                channel[2] - px(RADIUS - 1.0),
                y0 + w,
                p.inset,
            );
            let size = 9.0 * painter.scale;
            let style = TextStyle::new(Face::Mono, size).tracked(0.08 * size);
            let baseline = painter.centre_line(style, channel[1], channel[3]);
            let pad = px(8.0);
            let place = self.rail_place.to_uppercase();
            let room = channel[2] - channel[0] - 2.0 * pad;
            let place = crate::atlas::elide(painter.fonts, style, &place, (width - inset) / 2.0);
            let place_width = painter.width(style, &place);
            let state = self.rail_state.to_uppercase();
            let state = crate::atlas::elide(
                painter.fonts,
                style,
                &state,
                (room - place_width - pad).max(0.0),
            );
            painter.text(style, &state, channel[0] + pad, baseline, p.muted);
            painter.text(
                style,
                &place,
                channel[2] - pad - place_width,
                baseline,
                p.muted,
            );
        }
        let grip_y = top + px((RAIL + CHANNEL) / 2.0 - GRIP);
        painter.shape(Shape::Grip, width - px(FRAME + GRIP), grip_y, p.muted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(look: Look) -> Frame {
        Frame {
            look,
            palette: Palette::default(),
            title: "Gallery".into(),
            active: true,
            maximised: false,
            hover: None,
            rail_state: String::new(),
            rail_place: String::new(),
        }
    }

    #[test]
    fn the_body_sits_inside_each_looks_frame() {
        assert_eq!(
            frame(Look::Original).body(480.0, 320.0, 1.0),
            [0.0, 20.0, 480.0, 320.0]
        );
        assert_eq!(
            frame(Look::TightBevel).body(480.0, 320.0, 1.0),
            [3.0, 22.0, 477.0, 302.0]
        );
        let maximised = Frame {
            maximised: true,
            ..frame(Look::TightBevel)
        };
        assert_eq!(maximised.body(480.0, 320.0, 1.0), [0.0, 22.0, 480.0, 302.0]);
        assert_eq!(
            frame(Look::TightBevel).body(960.0, 640.0, 2.0),
            [6.0, 44.0, 954.0, 604.0]
        );
    }

    #[test]
    fn the_buttons_are_where_app_window_puts_them() {
        let bevel = frame(Look::TightBevel);
        // Tight bevel: 18px each, the last ending 4px in.
        assert_eq!(
            bevel.hit(470.0, 10.0, 480.0, 320.0, 1.0),
            Hit::Button(Button::Close)
        );
        assert_eq!(
            bevel.hit(450.0, 10.0, 480.0, 320.0, 1.0),
            Hit::Button(Button::Maximise)
        );
        assert_eq!(
            bevel.hit(430.0, 10.0, 480.0, 320.0, 1.0),
            Hit::Button(Button::Minimise)
        );
        assert_eq!(bevel.hit(410.0, 10.0, 480.0, 320.0, 1.0), Hit::Bar);
        assert_eq!(bevel.hit(200.0, 100.0, 480.0, 320.0, 1.0), Hit::Body);
        // Original: 28px each, to the window's edge.
        let original = frame(Look::Original);
        assert_eq!(
            original.hit(470.0, 10.0, 480.0, 320.0, 1.0),
            Hit::Button(Button::Close)
        );
        assert_eq!(
            original.hit(440.0, 10.0, 480.0, 320.0, 1.0),
            Hit::Button(Button::Maximise)
        );
        assert_eq!(
            original.hit(410.0, 10.0, 480.0, 320.0, 1.0),
            Hit::Button(Button::Minimise)
        );
        assert_eq!(original.hit(380.0, 10.0, 480.0, 320.0, 1.0), Hit::Bar);
        assert_eq!(original.hit(200.0, 21.0, 480.0, 320.0, 1.0), Hit::Body);
    }

    #[test]
    fn the_margins_resize_and_go_while_maximised() {
        let bevel = frame(Look::TightBevel);
        let hit = |x, y| bevel.hit(x, y, 480.0, 320.0, 1.0);
        assert_eq!(hit(200.0, 1.0), Hit::Edge(Edge::North));
        assert_eq!(hit(200.0, 318.0), Hit::Edge(Edge::South));
        assert_eq!(hit(1.0, 100.0), Hit::Edge(Edge::West));
        assert_eq!(hit(478.0, 100.0), Hit::Edge(Edge::East));
        assert_eq!(hit(10.0, 1.0), Hit::Edge(Edge::NorthWest));
        assert_eq!(hit(1.0, 10.0), Hit::Edge(Edge::NorthWest));
        assert_eq!(hit(478.0, 10.0), Hit::Edge(Edge::NorthEast));
        assert_eq!(hit(1.0, 315.0), Hit::Edge(Edge::SouthWest));
        // Tight bevel's grip square, 18px from the corner.
        assert_eq!(hit(465.0, 305.0), Hit::Edge(Edge::SouthEast));
        assert_eq!(
            frame(Look::Original).hit(465.0, 305.0, 480.0, 320.0, 1.0),
            Hit::Body
        );
        let maximised = Frame {
            maximised: true,
            ..bevel
        };
        assert_eq!(maximised.hit(200.0, 1.0, 480.0, 320.0, 1.0), Hit::Bar);
        assert_eq!(maximised.hit(1.0, 100.0, 480.0, 320.0, 1.0), Hit::Body);
    }
}
