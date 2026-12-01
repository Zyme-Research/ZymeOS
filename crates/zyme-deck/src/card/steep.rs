//! Steep (Zyme Draw's `steep.jsx`): the whole piece soaks in one dye. A
//! colour, a blend (`multiply`, `screen`, `overlay`, `color`) and an
//! influence that's how long it steeps. Zyme Draw lays a full-canvas rect
//! of the dye over everything with the blend as its
//! `globalCompositeOperation` and the influence as its opacity; here the
//! dye blended over the piece flattened is a layer over it (`wash::dye`),
//! at the influence's opacity, worked out again when the dye or the blend
//! changes. The commit's flatten bakes it in. No brush, no mask.

use image::RgbaImage;
use zyme_format::{Layer, flatten};

use super::wash::{self, Mode};
use super::{Canvas, Card, Choice, Control, Ctx, Input, Picture, Reply, Rgb, reopen, share, take_doc};
use crate::deck::Session;

/// Zyme Draw's `BLENDS`, in its order, each by its name.
const BLENDS: [(&str, Mode); 4] =
    [("multiply", Mode::Multiply), ("screen", Mode::Screen), ("overlay", Mode::Overlay), ("color", Mode::Color)];

pub struct Steep {
    hint: &'static str,
    dye: Rgb,
    /// Percent.
    influence: f32,
    /// Which of `BLENDS`.
    blend: usize,
    /// The piece as it stood at `begin`, flattened: what the dye blends
    /// over.
    below: RgbaImage,
    base: usize,
}

impl Steep {
    /// Zyme Draw's defaults (`registry.jsx`): `color` `#a06a3a` (a
    /// placeholder: each deal seeds a random hue), `intensity` 0.35,
    /// `blend` multiply.
    pub fn new(hint: &'static str) -> Steep {
        Steep { hint, dye: [0xa0, 0x6a, 0x3a], influence: 35.0, blend: 0, below: RgbaImage::new(0, 0), base: 0 }
    }

    fn wash(&self) -> RgbaImage {
        wash::dye(&self.below, BLENDS[self.blend].1, self.dye)
    }

    /// The dye or the blend changed: the layer worked out again, one undo
    /// step.
    fn steep(&self, canvas: &mut Canvas) {
        canvas.piece.settle_props();
        canvas.piece.set_layer_pixels(self.wash());
    }
}

impl Card for Steep {
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        let mut doc = take_doc(ctx.canvas);
        self.base = doc.layers.len();
        self.below = flatten(&doc);
        let mut layer = Layer::new("Steep", self.wash());
        layer.props.opacity = share(self.influence);
        doc.layers.push(layer);
        reopen(ctx.canvas, doc);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        let canvas = ctx.canvas;
        match input {
            Input::Slide { key: "influence", value } => {
                self.influence = value;
                canvas.piece.adjust_opacity(share(value));
            }
            Input::Release { .. } => canvas.piece.settle_props(),
            Input::Choose { key: "blend", option } if option < BLENDS.len() && option != self.blend => {
                self.blend = option;
                self.steep(canvas);
            }
            Input::Colour(dye) if dye != self.dye => {
                self.dye = dye;
                self.steep(canvas);
            }
            _ => return Reply::Nothing,
        }
        Reply::Changed
    }

    fn colour(&self) -> Option<Rgb> {
        Some(self.dye)
    }

    fn seed_colour(&mut self, colour: Rgb) {
        self.dye = colour;
    }

    fn cleanup(&mut self, ctx: Ctx) {
        let mut doc = take_doc(ctx.canvas);
        doc.layers.truncate(self.base);
        reopen(ctx.canvas, doc);
    }

    /// Zyme Draw's `SteepTools`: its description, Dye, Influence 0…100%,
    /// and the blends' buttons.
    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        vec![
            Control::Hint(self.hint.to_owned()),
            Control::Colour { key: "dye", label: "Dye", value: self.dye },
            Control::Slider {
                key: "influence",
                label: "Influence",
                value: self.influence,
                min: 0.0,
                max: 100.0,
                unit: "%",
            },
            Control::Modes {
                key: "blend",
                options: BLENDS.iter().map(|&(name, _)| Choice::named(name, "")).collect(),
                chosen: self.blend,
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;
    use crate::card::{Gate, TOOLS};
    use crate::studio::SIZE;

    /// Zyme Draw's controls and defaults; the dye, the blend and the
    /// influence each change the piece as the spec's blend at that
    /// opacity would; the layer goes at a cleanup.
    #[test]
    fn steep_s_controls_are_zyme_draw_s_and_its_dye_blends() {
        let session = Session::new(&crate::registry::deck(), 329);
        let mut canvas = Canvas::new(&TOOLS, Gate::default(), SIZE);
        let mut doc = take_doc(&mut canvas);
        let (width, height) = (doc.width, doc.height);
        doc.layers.push(Layer::new("ground", RgbaImage::from_pixel(width, height, Rgba([200, 100, 50, 255]))));
        reopen(&mut canvas, doc);
        let mut steep = Steep::new("Flood");
        steep.seed_colour([255, 0, 0]);
        steep.begin(Ctx { canvas: &mut canvas, session: &session }, Vec::new(), None);
        assert_eq!(
            steep.controls(&canvas, &session),
            [
                Control::Hint("Flood".to_owned()),
                Control::Colour { key: "dye", label: "Dye", value: [255, 0, 0] },
                Control::Slider { key: "influence", label: "Influence", value: 35.0, min: 0.0, max: 100.0, unit: "%" },
                Control::Modes {
                    key: "blend",
                    options: ["multiply", "screen", "overlay", "color"].map(|name| Choice::named(name, "")).to_vec(),
                    chosen: 0,
                },
            ]
        );
        let pixel = |canvas: &Canvas| flatten(&canvas.piece.doc).get_pixel(5, 7).0;
        // Multiply by red at 35%: green and blue go to 65% (32.5 rounding down).
        assert_eq!(pixel(&canvas), [200, 65, 32, 255]);
        for (input, after) in [
            (Input::Slide { key: "influence", value: 100.0 }, [200, 0, 0, 255]),
            (Input::Choose { key: "blend", option: 1 }, [255, 100, 50, 255]),
            (Input::Colour([0, 0, 255]), [200, 100, 255, 255]),
        ] {
            assert_eq!(steep.update(Ctx { canvas: &mut canvas, session: &session }, input), Reply::Changed);
            assert_eq!(pixel(&canvas), after, "{input:?}");
        }
        assert_eq!(steep.colour(), Some([0, 0, 255]));
        steep.cleanup(Ctx { canvas: &mut canvas, session: &session });
        assert_eq!(canvas.piece.doc.layers.len(), 1, "the Steep layer goes");
        assert_eq!(pixel(&canvas), [200, 100, 50, 255]);
    }
}
