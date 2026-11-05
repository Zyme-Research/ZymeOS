//! Quick and Wand: selections made from the current layer.

use super::*;

impl<T: Tool, B: Budget<T>> Canvas<T, B> {
    /// A Quick or Wand press at (`x`, `y`) on the canvas. Both read the
    /// current layer, so they need one. Wand selects at the release, met
    /// with the selection as the modifiers say (as Marquee's). Quick
    /// dabs here and grows as it's dragged; it adds (Shift is its
    /// default, and Shift + drag sizes it, as every brush), and with Mod
    /// subtracts. Never a step.
    pub(super) fn press_region(&mut self, x: f32, y: f32, command: bool) -> Pressed {
        if !self.budget.can_use(self.tool) {
            return Pressed::Spent;
        }
        let Some(layer) = self.piece.layer() else { return Pressed::NoLayer };
        if self.tool.kind() == Kind::Wand {
            self.stroke = Some(Stroke::Wand { at: (x, y), how: self.combining(command) });
            return Pressed::Started;
        }
        let sample = Sample::of(layer.pixels(), (layer.props.x, layer.props.y), layer.mask.as_ref(), self.piece.size());
        let mut grow = Grow::new(&sample, self.quick.tolerance, self.stroke_settings().size / 2.0);
        grow.to(x, y);
        let before = self.selection.as_ref().map(|selection| selection.mask().clone());
        // Quick only adds or subtracts: the panel's Subtract, or Alt or Mod.
        let subtract = match self.combining(command) {
            Combine::Subtract => true,
            Combine::Replace | Combine::Add | Combine::Intersect => false,
        };
        let how = if subtract { Combine::Subtract } else { Combine::Add };
        self.stroke = Some(Stroke::Quick { grow: Box::new(grow), before, how, stale: true });
        self.preview_quick();
        Pressed::Started
    }

    /// Shows the Quick stroke's region so far, if it has grown: the
    /// selection the press found met with it, as the release will (hard,
    /// before the release closes and finishes it).
    pub(super) fn preview_quick(&mut self) {
        let Some(Stroke::Quick { grow, before, how, stale }) = &mut self.stroke else { return };
        if !std::mem::take(stale) {
            return;
        }
        let mut mask = before.clone().unwrap_or_else(|| GrayImage::new(grow.grown().width(), grow.grown().height()));
        selection::combine(&mut mask, grow.grown(), *how);
        self.set_selection(Selection::new(mask));
    }

    /// A Quick or Wand press is done: its mask, finished as its tool's
    /// settings say, meets the selection.
    pub(super) fn finish_region(&mut self, stroke: Stroke) {
        match stroke {
            Stroke::Wand { at, how } => {
                let Some(layer) = self.piece.layer() else { return };
                let at_canvas = (at.0.floor() as i32, at.1.floor() as i32);
                let sample =
                    Sample::of(layer.pixels(), (layer.props.x, layer.props.y), layer.mask.as_ref(), self.piece.size());
                if let Some(mask) = region::wand(&sample, at_canvas, self.wand.tolerance, self.wand.contiguous) {
                    self.select(region::finish(mask, self.wand.finish), how);
                }
            }
            Stroke::Quick { grow, before, how, .. } => {
                let made = grow.mask(self.quick.finish);
                let mut mask = before.unwrap_or_else(|| GrayImage::new(made.width(), made.height()));
                selection::combine(&mut mask, &made, how);
                self.set_selection(Selection::new(mask));
            }
            _ => {}
        }
    }
}
