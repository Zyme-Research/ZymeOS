//! Hue (Zyme Draw's `hue.jsx`): hue, saturation and lightness shifted
//! across the whole piece, with an influence that's how strongly it
//! applies. Here it's an HSV adjustment layer over the piece
//! (`Effect::Hsv`), its opacity the influence, both live as the sliders
//! move; the commit's flatten bakes it in. No brush, no mask: the influence
//! is the judgment.

use image::{GrayImage, Luma};
use zyme_format::{Effect, Layer, Mask};

use super::{Canvas, Card, Control, Ctx, Input, Picture, Reply, reopen, share, take_doc};
use crate::deck::Session;

pub struct Hue {
    hint: &'static str,
    hue: f32,
    saturation: f32,
    lightness: f32,
    /// Percent.
    influence: f32,
    base: usize,
}

impl Hue {
    pub fn new(hint: &'static str) -> Hue {
        Hue { hint, hue: 0.0, saturation: 0.0, lightness: 0.0, influence: 100.0, base: 0 }
    }

    fn effect(&self) -> Effect {
        Effect::Hsv { hue: self.hue, saturation: self.saturation, lightness: self.lightness }
    }
}

impl Card for Hue {
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        let mut doc = take_doc(ctx.canvas);
        self.base = doc.layers.len();
        let (width, height) = (doc.width, doc.height);
        let mut layer = Layer::adjustment("Hue", self.effect(), width, height);
        // Over the whole piece: a white mask (an adjustment layer's own
        // starts black, the effect nowhere).
        layer.mask = Some(Mask::new(0, 0, GrayImage::from_pixel(width, height, Luma([255])), 255));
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
                return Reply::Changed;
            }
            Input::Slide { key: "hue", value } => self.hue = value,
            Input::Slide { key: "saturation", value } => self.saturation = value,
            Input::Slide { key: "lightness", value } => self.lightness = value,
            // A slider let go: what it changed is one undo step.
            Input::Release { .. } => {
                canvas.piece.settle_props();
                return Reply::Changed;
            }
            _ => return Reply::Nothing,
        }
        canvas.adjust_effect(self.effect());
        Reply::Changed
    }

    fn cleanup(&mut self, ctx: Ctx) {
        let mut doc = take_doc(ctx.canvas);
        doc.layers.truncate(self.base);
        reopen(ctx.canvas, doc);
    }

    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let slider = |key, label, value, min, max, unit| Control::Slider { key, label, value, min, max, unit };
        vec![
            Control::Hint(self.hint.to_owned()),
            slider("hue", "Hue", self.hue, -180.0, 180.0, "°"),
            slider("saturation", "Saturation", self.saturation, -100.0, 100.0, ""),
            slider("lightness", "Lightness", self.lightness, -100.0, 100.0, ""),
            slider("influence", "Influence", self.influence, 0.0, 100.0, "%"),
        ]
    }
}
