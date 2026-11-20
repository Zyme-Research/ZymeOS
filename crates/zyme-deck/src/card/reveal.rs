//! The reveal brushes (Zyme Draw's `blur.jsx` and `dust.jsx`): an effect
//! painted into the piece where the brush goes, nothing changing until you
//! paint. Blur is the canvas's Blur and Dust its Noise, monochrome grain,
//! at the canvas's own opening sizes and strengths, which were tuned from
//! Zyme Draw's.

use zyme_canvas::Kind;

use super::{Canvas, Card, Control, Ctx, Input, Picture, Reply, share};
use crate::deck::Session;

pub struct Reveal {
    kind: Kind,
    hint: &'static str,
}

impl Reveal {
    pub fn blur(hint: &'static str) -> Reveal {
        Reveal { kind: Kind::Blur, hint }
    }

    pub fn dust(hint: &'static str) -> Reveal {
        Reveal { kind: Kind::Noise, hint }
    }
}

/// A brush's three sliders, shared by every card with a brush in hand
/// (`core/app-feel.md` §3.6: one shared brush block, never copied): its
/// size in screen pixels, its strength and its softness. The tool in hand's:
/// the card's own, taken up before its controls are shown.
pub fn brush_sliders(canvas: &Canvas) -> Vec<Control> {
    let settings = canvas.settings();
    vec![
        Control::Slider { key: "size", label: "Size", value: settings.size, min: 6.0, max: 300.0, unit: "px" },
        Control::Slider {
            key: "strength",
            label: "Strength",
            value: (settings.strength * 100.0).round(),
            min: 5.0,
            max: 100.0,
            unit: "%",
        },
        Control::Slider {
            key: "softness",
            label: "Softness",
            value: (settings.softness * 100.0).round(),
            min: 0.0,
            max: 100.0,
            unit: "%",
        },
    ]
}

impl Card for Reveal {
    fn begin(&mut self, _ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {}

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        let settings = ctx.canvas.settings_of_mut(self.kind);
        match input {
            Input::Slide { key: "size", value } => settings.size = value,
            Input::Slide { key: "strength", value } => settings.strength = share(value),
            Input::Slide { key: "softness", value } => settings.softness = share(value),
            Input::Slide { key: "radius", value } => settings.radius = value,
            _ => return Reply::Nothing,
        }
        Reply::Changed
    }

    fn controls(&self, canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let mut rows = vec![Control::Hint(self.hint.to_owned())];
        rows.extend(brush_sliders(canvas));
        if self.kind == Kind::Blur {
            rows.push(Control::Slider {
                key: "radius",
                label: "Radius",
                value: canvas.settings().radius.round(),
                min: 2.0,
                max: 100.0,
                unit: "px",
            });
        }
        rows
    }

    fn tool(&self) -> Option<Kind> {
        Some(self.kind)
    }
}
