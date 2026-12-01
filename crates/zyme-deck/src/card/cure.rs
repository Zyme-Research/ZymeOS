//! Cure (Zyme Draw's `cure.jsx`): the piece cures in its own bath, laid
//! over itself in soft light, so contrast deepens and the midtones richen.
//! Influence is how far the cure has gone. Zyme Draw lays the master over
//! the canvas with `globalCompositeOperation` `soft-light` at the
//! influence's opacity; here the piece flattened, soft-lit over itself
//! (`wash::cure`), is a layer over it at that opacity, worked out once: as
//! in Zyme Draw, the influence moves only the opacity. The commit's
//! flatten bakes it in.

use zyme_format::{Layer, flatten};

use super::{Canvas, Card, Control, Ctx, Input, Picture, Reply, reopen, share, take_doc, wash};
use crate::deck::Session;

pub struct Cure {
    hint: &'static str,
    /// Percent.
    influence: f32,
    base: usize,
}

impl Cure {
    /// Zyme Draw's default (`registry.jsx`): `intensity` 0.5.
    pub fn new(hint: &'static str) -> Cure {
        Cure { hint, influence: 50.0, base: 0 }
    }
}

impl Card for Cure {
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        let mut doc = take_doc(ctx.canvas);
        self.base = doc.layers.len();
        let mut layer = Layer::new("Cure", wash::cure(&flatten(&doc)));
        layer.props.opacity = share(self.influence);
        doc.layers.push(layer);
        reopen(ctx.canvas, doc);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        match input {
            Input::Slide { key: "influence", value } => {
                self.influence = value;
                ctx.canvas.piece.adjust_opacity(share(value));
            }
            Input::Release { .. } => ctx.canvas.piece.settle_props(),
            _ => return Reply::Nothing,
        }
        Reply::Changed
    }

    fn cleanup(&mut self, ctx: Ctx) {
        let mut doc = take_doc(ctx.canvas);
        doc.layers.truncate(self.base);
        reopen(ctx.canvas, doc);
    }

    /// Zyme Draw's `CureTools`: its description and Influence 0…100%.
    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        vec![
            Control::Hint(self.hint.to_owned()),
            Control::Slider {
                key: "influence",
                label: "Influence",
                value: self.influence,
                min: 0.0,
                max: 100.0,
                unit: "%",
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use super::*;
    use crate::card::{Gate, TOOLS};
    use crate::studio::SIZE;

    /// Zyme Draw's one slider at its default; the piece over itself in
    /// soft light at the influence; the layer goes at a cleanup.
    #[test]
    fn cure_lays_the_piece_over_itself_in_soft_light() {
        let session = Session::new(&crate::registry::deck(), 329);
        let mut canvas = Canvas::new(&TOOLS, Gate::default(), SIZE);
        let mut doc = take_doc(&mut canvas);
        let (width, height) = (doc.width, doc.height);
        doc.layers.push(Layer::new("ground", RgbaImage::from_pixel(width, height, Rgba([51, 204, 0, 255]))));
        reopen(&mut canvas, doc);
        let mut cure = Cure::new("Cure");
        cure.begin(Ctx { canvas: &mut canvas, session: &session }, Vec::new(), None);
        assert_eq!(
            cure.controls(&canvas, &session),
            [
                Control::Hint("Cure".to_owned()),
                Control::Slider { key: "influence", label: "Influence", value: 50.0, min: 0.0, max: 100.0, unit: "%" },
            ]
        );
        let pixel = |canvas: &Canvas| flatten(&canvas.piece.doc).get_pixel(5, 7).0;
        // Soft light of 0.2 over itself is 0.104, of 0.8 about 0.857:
        // halfway there at 50%.
        assert_eq!(pixel(&canvas), [39, 211, 0, 255]);
        let full = Input::Slide { key: "influence", value: 100.0 };
        assert_eq!(cure.update(Ctx { canvas: &mut canvas, session: &session }, full), Reply::Changed);
        assert_eq!(pixel(&canvas), [27, 218, 0, 255]);
        cure.cleanup(Ctx { canvas: &mut canvas, session: &session });
        assert_eq!(canvas.piece.doc.layers.len(), 1, "the Cure layer goes");
    }
}
