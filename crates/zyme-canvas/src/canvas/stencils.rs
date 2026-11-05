//! Shapes: the stencil chosen, its press, and the placed shape until it's
//! drawn.

use super::*;

impl<T: Tool, B: Budget<T>> Canvas<T, B> {
    /// A Shape press at (`x`, `y`) on the canvas: on the placement's knob
    /// it turns it, on a handle it scales it, inside it moves it; anywhere
    /// else a new shape is dragged out, replacing it. Needs no layer, and
    /// a shape to drag out (`choose_stencil`); never a step.
    pub(super) fn press_shape(&mut self, x: f32, y: f32) -> Pressed {
        if !self.budget.can_use(self.tool) {
            return Pressed::Spent;
        }
        let zoom = self.camera.zoom();
        let reach = HANDLE_REACH / zoom;
        if let Some(placement) = &self.placement
            && let Some(grab) = placement.frame.grab(x, y, reach, zoom)
        {
            self.stroke = Some(Stroke::Place { grab, from: (x, y), start: placement.frame, before: None });
            return Pressed::Started;
        }
        let Some(stencil) = &self.stencil else { return Pressed::Missed };
        let start = Frame::dragged_out(stencil.aspect(), (x, y), (x, y), false);
        let before = self.placement.replace(Placement { stencil: Arc::clone(stencil), frame: start });
        self.stroke = Some(Stroke::Place { grab: Grab::Out, from: (x, y), start, before });
        Pressed::Started
    }

    /// The shape the Shape tool drags out next; a shape already placed
    /// takes it too, keeping its frame.
    pub fn choose_stencil(&mut self, stencil: Arc<Stencil>) {
        if let Some(placement) = &mut self.placement {
            placement.stencil = Arc::clone(&stencil);
        }
        self.stencil = Some(stencil);
    }

    /// The shape on the canvas, not yet committed.
    pub fn placement(&self) -> Option<&Placement> {
        self.placement.as_ref()
    }

    /// A shape is placed on the canvas: Enter commits it, Esc drops it.
    pub fn placed(&self) -> bool {
        self.placement.is_some()
    }

    /// A shape is being dragged out, moved, scaled or turned.
    pub fn placing(&self) -> bool {
        matches!(self.stroke, Some(Stroke::Place { .. }))
    }

    /// Enter: the placed shape's mask meets the selection as `how` says
    /// (Shift adds, Mod subtracts, both intersect), and it's done. Not
    /// during a press. True if there was one.
    pub(crate) fn place(&mut self, how: Combine) -> bool {
        if self.pressing() {
            return false;
        }
        let Some(placement) = self.placement.take() else { return false };
        self.select(placement.mask(self.piece.size()), how);
        true
    }
}
