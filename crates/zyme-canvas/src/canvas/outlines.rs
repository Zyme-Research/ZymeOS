//! Marquee and Lasso by hand: the outline's press, its open polygon or
//! magnetic lasso between presses, and its finish into a selection.

use super::*;

impl<T: Tool, B: Budget<T>> Canvas<T, B> {
    /// A Marquee or Lasso press at (`x`, `y`) on the canvas. Shift adds,
    /// Mod subtracts, both intersect, and without either the new outline
    /// replaces the selection. A polygon or magnetic lasso already open
    /// takes it as a click instead: on its first corner it closes, anywhere
    /// else it's a new corner (which the drag moves) or anchor. Needs no
    /// layer, but for the magnetic lasso, which reads its edges; never a
    /// step.
    pub(super) fn press_outline(&mut self, x: f32, y: f32, command: bool) -> Pressed {
        if !self.budget.can_use(self.tool) {
            return Pressed::Spent;
        }
        let kind = self.tool.kind();
        // An outline open from before goes on only if it's still the mode.
        let open = kind == Kind::Lasso && matches!(self.lasso.trace, Trace::Polygon | Trace::Magnetic);
        if !open {
            self.outline = None;
        }
        let scale = 1.0 / self.camera.zoom();
        let reach = HANDLE_REACH * scale;
        if let Some(outline) = &mut self.outline {
            let closes = match outline.as_magnetic() {
                Some(magnetic) => magnetic.click((x, y), reach, scale, self.lasso.magnet),
                None => outline.click(x, y, reach),
            };
            if closes {
                self.finish_outline();
                return Pressed::Started;
            }
        } else {
            let shift = self.shift.held();
            let how = self.combining(command);
            self.outline = Some(match (kind, self.lasso.trace) {
                (Kind::Marquee, _) => Outline::marquee(self.marquee.shape, (x, y), how, shift),
                (_, Trace::Freehand) => Outline::freehand((x, y), how),
                (_, Trace::Polygon) => Outline::polygon((x, y), how),
                (_, Trace::Magnetic) => {
                    let Some(layer) = self.piece.layer() else { return Pressed::NoLayer };
                    let at = (layer.props.x, layer.props.y);
                    let sample = Sample::of(layer.pixels(), at, layer.mask.as_ref(), self.piece.size());
                    let edges = Arc::new(Edges::of(&sample));
                    Outline::magnetic(Magnetic::new(edges, (x, y), scale, self.lasso.magnet), how)
                }
            });
        }
        self.stroke = Some(Stroke::Outline);
        Pressed::Started
    }

    /// The outline is done: filled, finished as its tool's settings say,
    /// and met with the selection. One too small to be a selection is a
    /// click, which deselects, unless a modifier was held.
    pub(super) fn finish_outline(&mut self) {
        let Some(outline) = self.outline.take() else { return };
        self.stroke = None;
        if outline.is_click(self.camera.zoom()) {
            if outline.how == Combine::Replace && self.selection.is_some() {
                self.set_selection(None);
            }
            return;
        }
        let finish: Finish = if outline.is_marquee() { self.marquee.finish } else { self.lasso.finish };
        let mask = outline.mask(self.piece.size(), finish);
        self.select(mask, outline.how);
    }

    /// Enter: the polygon or magnetic lasso being clicked closes, as a
    /// click on its start does (the magnetic one's live wire is kept, and
    /// runs on back to the start along the edges if it's near). True if
    /// there was one.
    pub(crate) fn close_outline(&mut self) -> bool {
        if self.stroke.is_some() || !self.tracing() {
            return false;
        }
        let scale = 1.0 / self.camera.zoom();
        if let Some(magnetic) = self.outline.as_mut().and_then(Outline::as_magnetic) {
            magnetic.seal(scale, self.lasso.magnet);
        }
        self.finish_outline();
        true
    }

    /// Backspace: the polygon's last corner, or the magnetic lasso's last
    /// anchor, comes off. True if one did; with only its start left,
    /// nothing does.
    pub(crate) fn unanchor(&mut self) -> bool {
        if self.stroke.is_some() {
            return false;
        }
        let scale = 1.0 / self.camera.zoom();
        let Some(outline) = self.outline.as_mut() else { return false };
        outline.unpoint() || outline.as_magnetic().is_some_and(|magnetic| magnetic.unanchor(scale, self.lasso.magnet))
    }

    /// A polygon or magnetic lasso is open between its clicks: Enter
    /// closes it, and the pointer's moves reach it without a press.
    pub fn tracing(&self) -> bool {
        self.outline.as_ref().is_some_and(Outline::is_open)
    }

    /// A polygon or magnetic lasso is open: Backspace takes its last corner
    /// or anchor off.
    pub fn anchoring(&self) -> bool {
        self.outline.as_ref().is_some_and(Outline::is_open)
    }

    /// Drops an outline being drawn, as Esc does, unless a press is under
    /// way: for an app whose tool's mode changed under an open polygon.
    pub fn drop_outline(&mut self) -> bool {
        if self.pressing() {
            return false;
        }
        self.outline.take().is_some()
    }

    /// The outline being drawn, as ants (`Outline::dashes`), at the ants'
    /// dash length; empty when there's none.
    pub fn outline_dashes(&self) -> [String; 2] {
        let dash = self.ants_dash() as f32;
        match (&self.outline, &self.placement) {
            (Some(outline), _) => outline.dashes(dash),
            (None, Some(placement)) => placement.dashes(dash),
            (None, None) => Default::default(),
        }
    }

    /// Whether an outline is being drawn, or a shape is placed: either
    /// shows as ants of its own.
    pub fn outlining(&self) -> bool {
        self.outline.is_some() || self.placement.is_some()
    }
}
