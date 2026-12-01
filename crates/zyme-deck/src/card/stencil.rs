//! Rails and Char (Zyme Draw's `rails.jsx` and `char.jsx`, [330]), the
//! Stencil family: one picture drawn at random, with no grid, read for its
//! most shattered form (`crate::shatter`, on the worker, "Breaking the
//! image into fragments…"), and the winning mask cut out of it as a
//! stencil laid over the piece, arranged and worked with the standing mask
//! brush as a graft's picture is (`graft::Graft`: Move's handles, Arrange,
//! Erase and Restore, the arranging keys). The commit's flatten bakes it
//! on.
//!
//! Rails' fragments are one flat colour, `color` (seeded on a random hue
//! at each deal, N rolling another): the layer's pixels are the colour,
//! the mask their alpha. A new colour is laid into the layer as it stands,
//! its alpha kept, so a stencil already arranged keeps its place, turn and
//! size, as Fabric's object keeps its transform over a re-tinted element.
//!
//! Char's fragments keep the photo's own pixels, scorched: Darken crushes
//! every tone toward black and Saturation keeps that much of the hue. The
//! layer's pixels are the photo cut to the mask, and the scorch is its
//! filter (`LayerProps::filter`), CSS's `saturate()` then `brightness()`,
//! so a stencil arranged and then scorched again is scorched where it now
//! lies, never put back, as Zyme Draw's re-scorched element is drawn
//! through its object's transform. Its `saturate()` greys toward Rec.
//! 601's luma (0.299, 0.587, 0.114) as Zyme Draw's `scorch` does, not CSS's
//! Rec. 709 (`Luma::Rec601`, the filter's opt-in weights): the same sum,
//! `(lum + (c − lum)·saturation)·(1 − darken)`, within a level of rounding.

use std::ops::Range;

use zyme_canvas::Kind;
use zyme_format::{Filter, Luma};

use super::graft::{Config, Graft, Sliders};
use super::{Canvas, Card, Control, Ctx, Input, Picture, Placed, Reply, Rgb};
use crate::deck::Session;
use crate::shatter;

/// What the panel says while the picture is read (`UI.shared.shattering`).
pub const SHATTERING: &str = "Breaking the image into fragments…";

/// What the fragments are made of.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ink {
    /// Rails: one colour.
    Solid(Rgb),
    /// Char: the photo's own pixels, darkened and desaturated, each in
    /// percent.
    Char { darken: f32, saturation: f32 },
}

pub struct Stencil {
    graft: Graft,
    ink: Ink,
    /// The card's own description, after the reading's sentence.
    description: &'static str,
    /// Percent.
    opacity: f32,
    /// What the picture shattered along, once it's read.
    reading: Option<shatter::Kind>,
}

impl Stencil {
    /// Rails, at Zyme Draw's defaults (`registry.jsx`): `color` `#c43c28`
    /// (a placeholder: each deal seeds a random hue) and full opacity.
    pub fn rails(description: &'static str) -> Stencil {
        Stencil::new(description, Ink::Solid([0xc4, 0x3c, 0x28]), "the image")
    }

    /// Char, at Zyme Draw's defaults: Darken and Saturation at 50%, full
    /// opacity.
    pub fn char(description: &'static str) -> Stencil {
        Stencil::new(description, Ink::Char { darken: 50.0, saturation: 50.0 }, "the char")
    }

    fn new(description: &'static str, ink: Ink, subject: &'static str) -> Stencil {
        let graft = Graft::new(Config {
            pick: None,
            blend: zyme_format::Blend::Normal,
            scale: 1.0,
            subject,
            intro: "",
            arrange: description,
            sliders: Sliders::None,
            cutter: None,
            waiting: SHATTERING,
        });
        Stencil { graft, ink, description, opacity: 100.0, reading: None }
    }

    /// Char's scorch as the layer's filter: `saturate()` keeps the
    /// saturation's share of the hue, then `brightness()` the share Darken
    /// leaves, toward Rec. 601's grey. Rails has none.
    fn filter(&self) -> Filter {
        match self.ink {
            Ink::Solid(_) => Filter::NONE,
            Ink::Char { darken, saturation } => {
                Filter { saturate: saturation, brightness: 100.0 - darken, luma: Luma::Rec601, ..Filter::NONE }
            }
        }
    }

    /// The picture as its stencil: Rails' colour, or the photo, its alpha
    /// the mask's (Char's the photo's own and the mask's together, as
    /// `destination-in` keeps them).
    fn cut(&self, mut picture: Picture) -> Picture {
        let Some(reading) = picture.reading.take() else { return picture };
        for (pixel, mask) in picture.pixels.pixels_mut().zip(reading.mask.pixels()) {
            let [keep] = mask.0;
            pixel.0 = match self.ink {
                Ink::Solid([r, g, b]) => [r, g, b, keep],
                Ink::Char { .. } => {
                    let [r, g, b, a] = pixel.0;
                    [r, g, b, ((u32::from(a) * u32::from(keep) + 127) / 255) as u8]
                }
            };
        }
        picture
    }

    /// The stencil's layer is the one a change to it reaches: the current
    /// one, chosen again if a press off it left another current.
    fn aim(&self, canvas: &mut Canvas) -> Option<usize> {
        let placed = self.graft.placed(canvas);
        let index = canvas.piece.current().filter(|index| placed.contains(index)).or_else(|| placed.clone().next())?;
        if canvas.piece.current() != Some(index) {
            canvas.piece.choose(index);
        }
        Some(index)
    }

    /// Rails' new colour laid into the stencil as it stands: every pixel
    /// the colour, its alpha kept. One undo step.
    fn tint(&self, canvas: &mut Canvas, [r, g, b]: Rgb) {
        let Some(index) = self.aim(canvas) else { return };
        let Some(layer) = canvas.piece.doc.layers.get(index) else { return };
        let mut pixels = layer.pixels().clone();
        for pixel in pixels.pixels_mut() {
            pixel.0 = [r, g, b, pixel.0[3]];
        }
        canvas.piece.settle_props();
        canvas.piece.set_layer_pixels(pixels);
    }

    fn slider(key: &'static str, label: &'static str, value: f32, min: f32) -> Control {
        Control::Slider { key, label, value, min, max: 100.0, unit: "%" }
    }
}

impl Card for Stencil {
    fn sample(&self) -> usize {
        1
    }

    fn shatters(&self) -> bool {
        true
    }

    fn waiting(&self) -> &'static str {
        SHATTERING
    }

    fn begin(&mut self, ctx: Ctx, pictures: Vec<Picture>, note: Option<String>) {
        self.reading = pictures.first().and_then(|picture| picture.reading.as_ref()).map(|r| r.candidate.kind);
        let pictures = pictures.into_iter().map(|picture| self.cut(picture)).collect();
        self.graft.look(self.filter());
        self.graft.begin(ctx, pictures, note);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        let canvas = ctx.canvas;
        match (input, &mut self.ink) {
            (Input::Colour(colour), Ink::Solid(ink)) => {
                if colour == *ink {
                    return Reply::Nothing;
                }
                *ink = colour;
                self.tint(canvas, colour);
            }
            (Input::Slide { key: "darken", value }, Ink::Char { darken, .. }) => {
                *darken = value;
                self.aim(canvas);
                canvas.piece.filter_layer(self.filter());
            }
            (Input::Slide { key: "saturation", value }, Ink::Char { saturation, .. }) => {
                *saturation = value;
                self.aim(canvas);
                canvas.piece.filter_layer(self.filter());
            }
            (Input::Slide { key: "opacity", value }, _) => {
                self.opacity = value;
                self.aim(canvas);
                return self.graft.update(Ctx { canvas, session: ctx.session }, input);
            }
            _ => return self.graft.update(Ctx { canvas, session: ctx.session }, input),
        }
        Reply::Changed
    }

    fn colour(&self) -> Option<Rgb> {
        match self.ink {
            Ink::Solid(colour) => Some(colour),
            Ink::Char { .. } => None,
        }
    }

    fn seed_colour(&mut self, colour: Rgb) {
        if let Ink::Solid(ink) = &mut self.ink {
            *ink = colour;
        }
    }

    fn cleanup(&mut self, ctx: Ctx) {
        self.graft.cleanup(ctx);
    }

    /// Zyme Draw's `RailsTools` and `CharTools`: the reading and the card's
    /// description (Char's the brush's words while it erases or restores,
    /// Rails' always), the mask brush's modes and block, then Rails'
    /// Color, or Char's Darken and Saturation (0…100%), and Opacity
    /// (5…100%).
    fn controls(&self, canvas: &Canvas, session: &Session) -> Vec<Control> {
        let mut rows = self.graft.controls(canvas, session);
        let says_brush = matches!(self.ink, Ink::Char { .. }) && !self.graft.arranging();
        if let (Some(kind), false, Some(first)) = (self.reading, says_brush, rows.first_mut()) {
            *first = Control::Hint(format!("This image {}. {}", kind.label(), self.description));
        }
        match self.ink {
            Ink::Solid(value) => rows.push(Control::Colour { key: "color", label: "Color", value }),
            Ink::Char { darken, saturation } => {
                rows.push(Stencil::slider("darken", "Darken", darken, 0.0));
                rows.push(Stencil::slider("saturation", "Saturation", saturation, 0.0));
            }
        }
        rows.push(Stencil::slider("opacity", "Opacity", self.opacity, 5.0));
        rows
    }

    fn tool(&self) -> Option<Kind> {
        self.graft.tool()
    }

    fn placed(&self, canvas: &Canvas) -> Range<usize> {
        self.graft.placed(canvas)
    }

    fn layers(&self, canvas: &Canvas) -> Vec<Placed> {
        self.graft.layers(canvas)
    }
}

#[cfg(test)]
mod tests {
    use image::{GrayImage, Luma, Rgba, RgbaImage};
    use zyme_format::flatten;

    use super::*;
    use crate::card::{Gate, TOOLS};
    use crate::shatter::{Candidate, Reading};
    use crate::studio::SIZE;

    /// A 4 × 2 photo, its left half kept by the reading.
    fn picture() -> Picture {
        let mask = GrayImage::from_fn(4, 2, |x, _| Luma([if x < 2 { 255 } else { 0 }]));
        Picture {
            name: "photo".to_owned(),
            pixels: RgbaImage::from_pixel(4, 2, Rgba([200, 100, 50, 255])),
            derived_from: "photo.png".to_owned(),
            reading: Some(Reading { candidate: Candidate { kind: shatter::Kind::Edges, param: 140 }, mask }),
        }
    }

    /// Rails' fragments are its colour with the mask for alpha, Char's the
    /// photo's own pixels with it, and Char's rows are Zyme Draw's with its
    /// scorch the layer's filter: at Darken and Saturation 50%, CSS's
    /// `saturate(50%)` then `brightness(50%)`.
    #[test]
    fn the_stencils_cut_the_picture_to_the_reading() {
        let session = Session::new(&crate::registry::deck(), 330);
        let mut canvas = Canvas::new(&TOOLS, Gate { open: true }, SIZE);
        let mut rails = Stencil::rails("Rails' words.");
        rails.seed_colour([10, 20, 30]);
        rails.begin(Ctx { canvas: &mut canvas, session: &session }, vec![picture()], None);
        let layer = &canvas.piece.doc.layers[0];
        assert_eq!(layer.pixels().get_pixel(0, 0).0, [10, 20, 30, 255]);
        assert_eq!(layer.pixels().get_pixel(3, 1).0, [10, 20, 30, 0]);
        let rows = rails.controls(&canvas, &session);
        assert_eq!(rows[0], Control::Hint("This image shattered along its edges. Rails' words.".to_owned()));
        assert_eq!(rows[rows.len() - 2], Control::Colour { key: "color", label: "Color", value: [10, 20, 30] });

        let mut canvas = Canvas::new(&TOOLS, Gate { open: true }, SIZE);
        let mut scorched = Stencil::char("Char's words.");
        scorched.begin(Ctx { canvas: &mut canvas, session: &session }, vec![picture()], None);
        let layer = &canvas.piece.doc.layers[0];
        assert_eq!(layer.pixels().get_pixel(1, 0).0, [200, 100, 50, 255], "the photo's own");
        assert_eq!(layer.pixels().get_pixel(2, 0).0[3], 0);
        let defaults = Filter { saturate: 50.0, brightness: 50.0, luma: zyme_format::Luma::Rec601, ..Filter::NONE };
        assert_eq!(layer.props.filter, defaults);
        let shown: Vec<(&str, f32, f32, f32)> = scorched
            .controls(&canvas, &session)
            .iter()
            .filter_map(|row| match *row {
                Control::Slider { label, value, min, max, .. } => Some((label, value, min, max)),
                _ => None,
            })
            .collect();
        assert_eq!(
            shown,
            [("Darken", 50.0, 0.0, 100.0), ("Saturation", 50.0, 0.0, 100.0), ("Opacity", 100.0, 5.0, 100.0)]
        );
        let at = |canvas: &Canvas| {
            let layer = &canvas.piece.doc.layers[0];
            flatten(&canvas.piece.doc).get_pixel(layer.props.x as u32, layer.props.y as u32).0
        };
        assert_eq!(at(&canvas), defaults.filter([200, 100, 50, 255]));
        assert_eq!(scorched.colour(), None);
        let mut slide = |canvas: &mut Canvas, key, value| {
            scorched.update(Ctx { canvas, session: &session }, Input::Slide { key, value })
        };
        assert_eq!(slide(&mut canvas, "saturation", 0.0), Reply::Changed);
        assert_eq!(slide(&mut canvas, "darken", 0.0), Reply::Changed);
        // Saturation 0: Rec. 601's grey, undarkened, 0.299·200 + 0.587·100
        // + 0.114·50 = 124.2.
        assert_eq!(at(&canvas), [124, 124, 124, 255]);
        scorched.cleanup(Ctx { canvas: &mut canvas, session: &session });
        assert!(canvas.piece.doc.layers.is_empty(), "the stencil goes");
    }

    /// [445]: Char on pure green at its defaults is `char.jsx`'s `scorch`,
    /// within a level: `lum = 0.587·255`, each channel `(lum + (c − lum)·½)
    /// ·½`, as the stencil flattens.
    #[test]
    fn char_greys_on_zyme_draw_s_weights() {
        let session = Session::new(&crate::registry::deck(), 445);
        let mut canvas = Canvas::new(&TOOLS, Gate { open: true }, SIZE);
        let mut scorched = Stencil::char("Char's words.");
        let mut green = picture();
        green.pixels = RgbaImage::from_pixel(4, 2, Rgba([0, 255, 0, 255]));
        scorched.begin(Ctx { canvas: &mut canvas, session: &session }, vec![green], None);
        let layer = &canvas.piece.doc.layers[0];
        let shown = flatten(&canvas.piece.doc).get_pixel(layer.props.x as u32, layer.props.y as u32).0;
        let lum = 0.299 * 0.0 + 0.587 * 255.0 + 0.114 * 0.0;
        let js = [0.0, 255.0, 0.0].map(|c: f64| (lum + (c - lum) * 0.5) * 0.5);
        for (shown, js) in shown.iter().zip(js) {
            assert!((f64::from(*shown) - js).abs() <= 1.0, "{shown} against Zyme Draw's {js}");
        }
        assert_eq!(shown, [37, 101, 37, 255]);
    }
}
