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
        let grab = self.placement.as_ref().and_then(|placement| {
            let grab = placement.frame.grab(x, y, reach, zoom)?;
            // A frame has no edge handles: there, it's the frame itself;
            // and an upright one has no knob.
            match (grab, &self.framed) {
                (Grab::Scale(handle), Some(_)) if !handle.is_corner() => {
                    placement.frame.contains(x, y).then_some(Grab::Move)
                }
                (Grab::Turn, Some(framing)) if framing.upright => placement.frame.contains(x, y).then_some(Grab::Move),
                (grab, _) => Some(grab),
            }
        });
        if let (Some(grab), Some(placement)) = (grab, &self.placement) {
            self.stroke = Some(Stroke::Place { grab, from: (x, y), start: placement.frame, before: None });
            return Pressed::Started;
        }
        // A press off a frame drags nothing out.
        if self.framed.is_some() {
            return Pressed::Missed;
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

    /// A frame laid on the canvas by the app (Deck's Closer): `stencil` in
    /// `frame`, a placement the Shape tool moves and turns as any, but
    /// whose corners keep its aspect, with no edge handles, never larger
    /// than `largest`, and off which a press drags nothing out. It stays
    /// until the app lifts it (`lift_frame`); Enter's `place` is the app's
    /// to send or not. The app takes the Shape tool up first: another
    /// tool drops a placement.
    pub fn lay_frame(&mut self, stencil: Arc<Stencil>, frame: Frame, largest: (f32, f32)) {
        self.lay_frame_with(stencil, frame, Framing::up_to(largest));
    }

    /// `lay_frame` with its limits spelt out (`Framing`): a least size its
    /// corners stop at, and upright, with no knob (Z's Deeper, [469]).
    pub fn lay_frame_with(&mut self, stencil: Arc<Stencil>, frame: Frame, framing: Framing) {
        self.placement = Some(Placement { stencil, frame });
        self.framed = Some(framing);
    }

    /// A frame the app laid (`lay_frame`) is on the canvas: not lifted,
    /// dropped by Esc or gone with another tool.
    pub fn framed(&self) -> bool {
        self.framed.is_some() && self.placement.is_some()
    }

    /// The frame laid, taken off the canvas, as it stands: none if there's
    /// none (or it went with another tool).
    pub fn lift_frame(&mut self) -> Option<Frame> {
        self.framed.take()?;
        self.placement.take().map(|placement| placement.frame)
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
