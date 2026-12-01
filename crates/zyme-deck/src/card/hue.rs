//! Hue (Zyme Draw's `hue.jsx`): the whole piece's colour shifted, CSS's
//! `hue-rotate()`, `saturate()` and `brightness()` in that order
//! (`bruise.jsx`'s `hsvFilterString`), with an influence that's how
//! strongly it applies. As Zyme Draw's, the shifted copy of the piece sits
//! over it at the influence's opacity: here a layer of the piece flattened,
//! its own filter (`LayerProps::filter`) the shift, both live as the
//! sliders move; the commit's flatten bakes it in. No brush, no mask: the
//! influence is the judgment.

use zyme_format::{Filter, Layer, flatten};

use super::{Canvas, Card, Control, Ctx, Input, Picture, Reply, reopen, share, take_doc};
use crate::deck::Session;

pub struct Hue {
    hint: &'static str,
    /// Degrees.
    hue: f32,
    /// Percent, each: Zyme Draw's `s` and `v`.
    saturation: f32,
    brightness: f32,
    influence: f32,
    base: usize,
}

impl Hue {
    /// Zyme Draw's defaults (`registry.jsx`): `h` 0, `s` 100, `v` 100,
    /// `intensity` 1.
    pub fn new(hint: &'static str) -> Hue {
        Hue { hint, hue: 0.0, saturation: 100.0, brightness: 100.0, influence: 100.0, base: 0 }
    }

    fn filter(&self) -> Filter {
        Filter { hue_rotate: self.hue, saturate: self.saturation, brightness: self.brightness, ..Filter::NONE }
    }
}

impl Card for Hue {
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        let mut doc = take_doc(ctx.canvas);
        self.base = doc.layers.len();
        // The piece as it stands, one layer over it, as Zyme Draw draws the
        // master into its `effected` canvas.
        let mut layer = Layer::new("Hue", flatten(&doc));
        layer.props.filter = self.filter();
        layer.props.opacity = share(self.influence);
        doc.layers.push(layer);
        reopen(ctx.canvas, doc);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        let canvas = ctx.canvas;
        // While a slider is dragged the layer is shown at the view's
        // pixels, its filter and opacity put on there ([452]); its release
        // draws the piece whole.
        if matches!(input, Input::Slide { .. }) {
            canvas.piece.hold_view();
        }
        match input {
            Input::Slide { key: "influence", value } => {
                self.influence = value;
                canvas.piece.adjust_opacity(share(value));
                return Reply::Changed;
            }
            Input::Slide { key: "hue", value } => self.hue = value,
            Input::Slide { key: "saturation", value } => self.saturation = value,
            Input::Slide { key: "brightness", value } => self.brightness = value,
            // A slider let go: what it changed is one undo step.
            Input::Release { .. } => {
                canvas.piece.let_go_view();
                canvas.piece.settle_props();
                return Reply::Changed;
            }
            _ => return Reply::Nothing,
        }
        canvas.piece.filter_layer(self.filter());
        Reply::Changed
    }

    fn cleanup(&mut self, ctx: Ctx) {
        let mut doc = take_doc(ctx.canvas);
        doc.layers.truncate(self.base);
        reopen(ctx.canvas, doc);
    }

    /// Zyme Draw's `HsvSliders` and its Influence: Hue −180…180°,
    /// Saturation 0…200%, Brightness 25…200%, Influence 0…100%.
    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let mut rows = vec![Control::Hint(self.hint.to_owned())];
        rows.extend(hsv_sliders(self.hue, self.saturation, self.brightness));
        rows.push(Control::Slider {
            key: "influence",
            label: "Influence",
            value: self.influence,
            min: 0.0,
            max: 100.0,
            unit: "%",
        });
        rows
    }
}

/// Zyme Draw's `HsvSliders` (`bruise.jsx`), which Hue and Bruise share:
/// Hue −180…180°, Saturation 0…200% and Brightness 25…200% at `hue`,
/// `saturation` and `brightness`.
pub fn hsv_sliders(hue: f32, saturation: f32, brightness: f32) -> [Control; 3] {
    let slider = |key, label, value, min, max, unit| Control::Slider { key, label, value, min, max, unit };
    [
        slider("hue", "Hue", hue, -180.0, 180.0, "°"),
        slider("saturation", "Saturation", saturation, 0.0, 200.0, "%"),
        slider("brightness", "Brightness", brightness, 25.0, 200.0, "%"),
    ]
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;
    use crate::card::{Gate, TOOLS};
    use crate::studio::SIZE;

    /// [433], G-29: Zyme Draw's sliders, names, ranges, units and
    /// defaults; Brightness at 200% doubles the piece, held at white, as
    /// CSS's `brightness()` does, and the influence mixes it in.
    #[test]
    fn hue_s_sliders_are_zyme_draw_s_and_brightness_multiplies() {
        let session = Session::new(&crate::registry::deck(), 433);
        let mut canvas = Canvas::new(&TOOLS, Gate::default(), SIZE);
        let mut doc = take_doc(&mut canvas);
        let (width, height) = (doc.width, doc.height);
        doc.layers.push(Layer::new("ground", image::RgbaImage::from_pixel(width, height, Rgba([60, 100, 200, 255]))));
        reopen(&mut canvas, doc);
        let mut hue = Hue::new("");
        hue.begin(Ctx { canvas: &mut canvas, session: &session }, Vec::new(), None);
        let shown: Vec<(&str, f32, f32, f32, &str)> = hue
            .controls(&canvas, &session)
            .iter()
            .filter_map(|row| match *row {
                Control::Slider { label, value, min, max, unit, .. } => Some((label, value, min, max, unit)),
                _ => None,
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("Hue", 0.0, -180.0, 180.0, "°"),
                ("Saturation", 100.0, 0.0, 200.0, "%"),
                ("Brightness", 100.0, 25.0, 200.0, "%"),
                ("Influence", 100.0, 0.0, 100.0, "%"),
            ]
        );
        let pixel = |canvas: &Canvas| flatten(&canvas.piece.doc).get_pixel(5, 7).0;
        assert_eq!(pixel(&canvas), [60, 100, 200, 255], "at the defaults, unchanged");
        for (input, after) in [
            (Input::Slide { key: "brightness", value: 200.0 }, [120, 200, 255, 255]),
            (Input::Slide { key: "influence", value: 50.0 }, [90, 150, 228, 255]),
        ] {
            assert_eq!(hue.update(Ctx { canvas: &mut canvas, session: &session }, input), Reply::Changed);
            assert_eq!(pixel(&canvas), after);
        }
        hue.cleanup(Ctx { canvas: &mut canvas, session: &session });
        assert_eq!(canvas.piece.doc.layers.len(), 1, "the Hue layer goes");
    }
}
