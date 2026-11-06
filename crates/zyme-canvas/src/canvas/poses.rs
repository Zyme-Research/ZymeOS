//! Move and transform: what a press grabs, the grips and corners shown, and
//! the pose under way.

use super::*;

impl<T: Tool, B: Budget<T>> Canvas<T, B> {
    /// A Warp press at (`x`, `y`) on the canvas: the node of the current
    /// layer's lattice it takes, its kept one or a fresh one over it, as a
    /// drag. A press away from every node is nothing, costs nothing, and
    /// leaves the lattice where it is.
    pub(super) fn grab(&mut self, x: f32, y: f32) -> Option<Stroke> {
        let layer = self.piece.layer()?;
        let corner = (layer.props.x, layer.props.y);
        let from = self.piece.bend().map_or((0, 0), |bend| bend.from);
        let at = (corner.0 + from.0, corner.1 + from.1);
        let zoom = self.camera.zoom();
        let reach = HANDLE_REACH / zoom;
        let (lx, ly) = (x - at.0 as f32, y - at.1 as f32);
        let node = match self.piece.bend() {
            Some(bend) => bend.lattice.nearest(lx, ly, reach),
            None => Lattice::new(layer.pixels().width(), layer.pixels().height()).nearest(lx, ly, reach),
        }?;
        let bend = match self.piece.take_bend() {
            Some(bend) => bend,
            None => {
                let layer = self.piece.layer()?;
                let mut bend = Bend::new(layer.pixels().clone());
                let (width, height) = layer.pixels().dimensions();
                bend.mask = layer.mask.as_ref().map(|mask| mask::proxy(mask.covering(width, height).pixels()));
                bend
            }
        };
        let scale = zoom.min(1.0);
        let small = warp::shrink(&bend.source, scale);
        let mask_small = bend.mask.as_ref().and_then(|mask| warp::shrink(mask, scale));
        Some(Stroke::Warp { node, bend, at, scale, small, mask_small, bent: false, stale: false })
    }

    /// A Move press at (`x`, `y`) on the canvas: the handle of the current
    /// layer it takes, within 14 screen px, as a resize. With transforms
    /// on, Mod (`command`) on a corner of the layer distorts it, and a
    /// press just outside a corner (past the handles, within `TURN_REACH`
    /// screen px) turns it. Anywhere else it's a move.
    pub(super) fn grip(&mut self, x: f32, y: f32, command: bool) -> Option<Stroke> {
        let start = self.grips()?;
        let zoom = self.camera.zoom();
        let handle = Handle::at(start, x, y, HANDLE_REACH / zoom);
        if let Some(quad) = self.quad().filter(|_| self.transforms) {
            let take = if command {
                transform::corner_at(&quad, x, y, HANDLE_REACH / zoom).map(Take::Corner)
            } else {
                (handle.is_none() && transform::turns_at(&quad, x, y, transform::TURN_REACH / zoom))
                    .then_some(Take::Turn)
            };
            if let Some(take) = take {
                return self.pose_stroke(take, (x, y), quad);
            }
        }
        let handle = handle?;
        // A group's handles resize its bounds, its layers mapped onto them.
        if self.piece.grouped() {
            return self.pose_stroke(Take::Scale(handle), (x, y), transform::rect_corners(start));
        }
        let layer = self.piece.layer()?;
        let source = layer.pixels().clone();
        let mask = layer.mask.clone();
        let mask_source =
            mask.as_ref().map(|mask| mask::proxy(mask.covering(source.width(), source.height()).pixels()));
        // Previewed through its adjustment, made once here ([162]).
        let shown = through_adjust(layer, &source, true);
        let bend = self.piece.take_bend();
        let scale = zoom.min(1.0);
        let adjusted = shown.is_some();
        let small = warp::shrink(shown.as_ref().unwrap_or(&source), scale).or(shown);
        let mask_small = mask_source.as_ref().and_then(|mask| warp::shrink(mask, scale));
        Some(Stroke::Scale {
            handle,
            from: (x, y),
            start,
            source,
            bend,
            mask,
            mask_source,
            mask_small,
            scale,
            small,
            adjusted,
            to: start,
            stale: false,
        })
    }

    /// A turn or distort's press: for each layer it maps (the current one,
    /// or a group's), its kept pose, or a fresh one of its pixels and mask
    /// as they are, and the source averaged down for the drag's previews.
    pub(super) fn pose_stroke(&mut self, take: Take, from: (f32, f32), quad: Quad) -> Option<Stroke> {
        let scale = self.camera.zoom().min(1.0);
        let layers = self.piece.gesture_layers();
        let mut members = Vec::with_capacity(layers.len());
        for index in layers {
            let rect = self.piece.rect_of(index);
            let kept = self.piece.take_pose_at(index);
            let bend = if kept.is_none() { self.piece.take_bend_at(index) } else { None };
            let Some(layer) = self.piece.doc.layers.get(index) else { continue };
            let at = (layer.props.x, layer.props.y);
            let mask = layer.mask.clone();
            let start = match &kept {
                Some(pose) => transform::offset(&pose.corners, at.0 as f32, at.1 as f32),
                None => transform::rect_corners(rect),
            };
            let (pose, held) = match kept {
                Some(pose) => (pose, Some(layer.pixels().clone())),
                None => {
                    let source = layer.pixels().clone();
                    let (width, height) = source.dimensions();
                    let proxy = mask.as_ref().map(|mask| mask::proxy(mask.covering(width, height).pixels()));
                    (Pose::new(source, proxy), None)
                }
            };
            // Previewed through its adjustment, made once here ([162]).
            let shown = through_adjust(layer, &pose.source, held.is_none());
            let adjusted = shown.is_some();
            let small = transform::level(shown.as_ref().unwrap_or(&pose.source), &start, scale).or(shown);
            let mask_small = pose.mask.as_ref().and_then(|mask| transform::level(mask, &start, scale));
            let kept = held.is_some();
            members.push(Posed { index, start, kept, pose, held, at, mask, bend, small, mask_small, adjusted });
        }
        if members.is_empty() {
            return None;
        }
        Some(Stroke::Pose(Box::new(Posing { take, from, start: quad, to: quad, members, scale, stale: false })))
    }

    /// The current layer's four corners on the canvas, while Move is in
    /// hand: where a turn or distort under way has them, or its kept
    /// pose's, or its rectangle's.
    pub fn quad(&self) -> Option<Quad> {
        if let Some(Stroke::Pose(posing)) = &self.stroke {
            return Some(posing.to);
        }
        let rect = self.grips()?;
        // A group's are its bounds' ([102]): its layers' own poses stay
        // theirs.
        if self.piece.grouped() {
            return Some(transform::rect_corners(rect));
        }
        Some(match self.piece.pose() {
            Some(pose) => transform::offset(&pose.corners, rect.x0 as f32, rect.y0 as f32),
            None => transform::rect_corners(rect),
        })
    }

    /// The corners a turn or distort acts on, for the view's cursor, while
    /// transforms are on; none otherwise.
    pub fn corners(&self) -> Vec<(f32, f32)> {
        self.quad().filter(|_| self.transforms).map(Vec::from).unwrap_or_default()
    }

    /// A Mod press at (`x`, `y`) on the canvas would distort a corner of
    /// the current layer, not pan.
    pub fn distorts_at(&self, x: f32, y: f32) -> bool {
        self.transforms
            && self.budget.can_use(self.tool)
            && self
                .quad()
                .is_some_and(|quad| transform::corner_at(&quad, x, y, HANDLE_REACH / self.camera.zoom()).is_some())
    }

    /// Mod is held with transforms on and Move in hand, so a press on a
    /// corner distorts it (the view's cursor there says so).
    pub fn corner_mod(&self) -> bool {
        self.transforms && self.tool.kind() == Kind::Move && self.hand.control() && !self.hand.space()
    }

    /// A turn is being dragged (the view's cursor shows it).
    pub fn turning(&self) -> bool {
        matches!(&self.stroke, Some(Stroke::Pose(posing)) if posing.take == Take::Turn)
    }

    /// A turn or a distort is being dragged.
    pub fn posing(&self) -> bool {
        matches!(self.stroke, Some(Stroke::Pose(_)))
    }

    /// Flip horizontal (`across`) or vertical (`down`): the current layer
    /// flipped in place (`Piece::flip`). One undo step; not during a press.
    pub fn flip(&mut self, flip: Flip) -> bool {
        !self.pressing() && self.piece.flip(flip)
    }

    /// The current layer's bounds, where its handles are, while a Move tool
    /// is in hand: no other tool shows them or takes a press on them.
    pub fn grips(&self) -> Option<Rect> {
        // A group's are around all of its layers ([102]).
        let rect = self.piece.group_rect();
        // Put away by a click off every layer, they're none ([129]).
        let shown = self.tool.kind() == Kind::Move && !self.handles_hidden;
        (shown && self.piece.layer().is_some() && !rect.is_empty()).then_some(rect)
    }

    /// The handle being dragged, if a layer resize is under way.
    pub fn scaling(&self) -> Option<Handle> {
        match &self.stroke {
            Some(Stroke::Scale { handle, .. }) => Some(*handle),
            _ => None,
        }
    }
}
