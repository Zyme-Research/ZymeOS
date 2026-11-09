//! The warp, scale and pose previews while a gesture is under way, and
//! their commits at its release.

use super::*;
use crate::overlay::Standing;

impl<T: Tool, B: Budget<T>> Canvas<T, B> {
    /// Shows the warp being dragged, if its lattice has moved: the layer bent
    /// at the drag's display scale (`core/app-feel.md` §3.2, preview cheap,
    /// commit once), standing in the layer in the drag's overlay ([179]),
    /// and shown as it is past the canvas's edge. Where there's no overlay
    /// it's stretched back to full size to stand in the layer and flatten
    /// with the rest. It has the full warp's mesh and bounds, so the
    /// release changes only its sharpness. Only the part in the view is
    /// drawn.
    pub(super) fn preview_warp(&mut self) {
        let Some(Stroke::Warp { bend, at, scale, small, mask_small, stale, .. }) = &mut self.stroke else { return };
        if !std::mem::take(stale) {
            return;
        }
        let seen = self.camera.seen().map(|[x0, y0, x1, y1]| {
            let (ax, ay) = (at.0 as f32, at.1 as f32);
            [x0 - ax, y0 - ay, x1 - ax, y1 - ay]
        });
        let (shown, (width, height), dx, dy) =
            warp::preview(small.as_ref().unwrap_or(&bend.source), &bend.lattice, *scale, seen);
        if self.piece.overlaid() {
            let mask = bend
                .mask
                .as_ref()
                .map(|mask| warp::preview(mask_small.as_ref().unwrap_or(mask), &bend.lattice, *scale, seen).0);
            let rect = Rect::sized(at.0 + dx, at.1 + dy, width, height);
            let Some(index) = self.piece.current() else { return };
            self.piece.repixeled_as(&shown, false);
            self.piece.stand(index, Standing { image: shown, mask, rect, adjusted: false });
            return;
        }
        // The mask bends with the pixels, through the same mesh.
        let mask = bend.mask.as_ref().map(|mask| {
            let (shown, ..) = warp::preview(mask_small.as_ref().unwrap_or(mask), &bend.lattice, *scale, seen);
            stand_in(&shown, width, height)
        });
        let old = self.piece.layer_rect();
        let Some(layer) = self.piece.layer_mut() else { return };
        set_mask(layer, mask);
        if shown.dimensions() == (width, height) {
            // At full scale the preview is the warp itself.
            layer.set_pixels(shown);
            self.piece.repixeled();
        } else {
            let reuse = std::mem::take(layer.pixels_mut());
            layer.set_pixels(warp::enlarge(&shown, width, height, reuse));
            self.piece.repixeled_as(&shown, false);
        }
        if let Some(layer) = self.piece.layer_mut() {
            (layer.props.x, layer.props.y) = (at.0 + dx, at.1 + dy);
        }
        self.piece.touch(old.union(self.piece.layer_rect()));
    }

    /// Shows the layer resize being dragged, if its rectangle has moved: the
    /// layer resampled at the drag's display scale, only where the view is,
    /// standing in the layer as a warp drag's preview does (stretched back
    /// to the new size without an overlay). The rectangle is the
    /// release's, so the release changes only its sharpness.
    pub(super) fn preview_scale(&mut self) {
        let Some(Stroke::Scale { source, small, mask_source, mask_small, scale, adjusted, to, stale, .. }) =
            &mut self.stroke
        else {
            return;
        };
        let adjusted = *adjusted;
        if !std::mem::take(stale) {
            return;
        }
        let to = *to;
        let (width, height) = ((to.x1 - to.x0) as u32, (to.y1 - to.y0) as u32);
        let shown = |full: u32| ((full as f32 * *scale).ceil() as u32).clamp(1, full);
        let (pw, ph) = (shown(width), shown(height));
        // The view, in the preview's own pixels, a pixel wider each way.
        let window = self.camera.seen().map(|[x0, y0, x1, y1]| {
            let at = |v: f32, from: i32, size: u32, full: u32| ((v - from as f32) * size as f32 / full as f32).max(0.0);
            [
                (at(x0, to.x0, pw, width).floor() as u32).saturating_sub(1),
                (at(y0, to.y0, ph, height).floor() as u32).saturating_sub(1),
                at(x1, to.x0, pw, width).ceil() as u32 + 1,
                at(y1, to.y0, ph, height).ceil() as u32 + 1,
            ]
        });
        let preview = scale::resample(small.as_ref().unwrap_or(source), pw, ph, window);
        if self.piece.overlaid() {
            let mask =
                mask_source.as_ref().map(|mask| scale::resample(mask_small.as_ref().unwrap_or(mask), pw, ph, window));
            let Some(index) = self.piece.current() else { return };
            self.piece.repixeled_as(&preview, adjusted);
            self.piece.stand(index, Standing { image: preview, mask, rect: to, adjusted });
            return;
        }
        // The mask resamples with the pixels.
        let mask = mask_source
            .as_ref()
            .map(|mask| stand_in(&scale::resample(mask_small.as_ref().unwrap_or(mask), pw, ph, window), width, height));
        let old = self.piece.layer_rect();
        let Some(layer) = self.piece.layer_mut() else { return };
        set_mask(layer, mask);
        if (pw, ph) == (width, height) {
            show_preview(layer, preview, adjusted);
            self.piece.repixeled();
        } else {
            let reuse = std::mem::take(layer.pixels_mut());
            show_preview(layer, warp::enlarge(&preview, width, height, reuse), adjusted);
            self.piece.repixeled_as(&preview, adjusted);
        }
        if let Some(layer) = self.piece.layer_mut() {
            (layer.props.x, layer.props.y) = (to.x0, to.y0);
        }
        self.piece.touch(old.union(to));
    }

    /// Shows the turn or distort being dragged, if its corners have moved:
    /// each layer mapped onto its corners at the drag's display scale, only
    /// where the view is, standing in the layer as a resize's preview does.
    /// The bounds are the release's.
    pub(super) fn preview_pose(&mut self) {
        let Some(Stroke::Pose(posing)) = &mut self.stroke else { return };
        if !std::mem::take(&mut posing.stale) {
            return;
        }
        let scale = posing.scale;
        for (member, to) in posing.members.iter().zip(posing.quads()) {
            let rect = transform::bounds(&to);
            let (width, height) = ((rect.x1 - rect.x0) as u32, (rect.y1 - rect.y0) as u32);
            let shown = |full: u32| ((full as f32 * scale).ceil() as u32).clamp(1, full);
            let (pw, ph) = (shown(width), shown(height));
            // The view, in the preview's own pixels, a pixel wider each way.
            let window = self.camera.seen().map(|[x0, y0, x1, y1]| {
                let at =
                    |v: f32, from: i32, size: u32, full: u32| ((v - from as f32) * size as f32 / full as f32).max(0.0);
                [
                    (at(x0, rect.x0, pw, width).floor() as u32).saturating_sub(1),
                    (at(y0, rect.y0, ph, height).floor() as u32).saturating_sub(1),
                    at(x1, rect.x0, pw, width).ceil() as u32 + 1,
                    at(y1, rect.y0, ph, height).ceil() as u32 + 1,
                ]
            });
            let from = member.small.as_ref().unwrap_or(&member.pose.source);
            let (preview, _) = transform::render(from, &to, scale, window);
            if self.piece.overlaid() {
                let mask =
                    member.pose.mask.as_ref().map(|mask| {
                        transform::render(member.mask_small.as_ref().unwrap_or(mask), &to, scale, window).0
                    });
                let (index, adjusted) = (member.index, member.adjusted);
                self.piece.repixeled_as_at(index, &preview, adjusted);
                self.piece.stand(index, Standing { image: preview, mask, rect, adjusted });
                continue;
            }
            // The mask maps with the pixels.
            let mask = member.pose.mask.as_ref().map(|mask| {
                let (shown, _) = transform::render(member.mask_small.as_ref().unwrap_or(mask), &to, scale, window);
                stand_in(&shown, width, height)
            });
            let (index, adjusted) = (member.index, member.adjusted);
            let old = self.piece.rect_of(index);
            let Some(layer) = self.piece.doc.layers.get_mut(index) else { continue };
            set_mask(layer, mask);
            if preview.dimensions() == (width, height) {
                show_preview(layer, preview, adjusted);
                self.piece.repixeled_at(index);
            } else {
                let reuse = std::mem::take(layer.pixels_mut());
                show_preview(layer, warp::enlarge(&preview, width, height, reuse), adjusted);
                self.piece.repixeled_as_at(index, &preview, adjusted);
            }
            if let Some(layer) = self.piece.doc.layers.get_mut(index) {
                (layer.props.x, layer.props.y) = (rect.x0, rect.y0);
            }
            self.piece.touch(old.union(rect));
        }
    }

    /// A turn or distort ends: each pose's source mapped once, at full
    /// resolution, onto its corners under the hand (from the source
    /// averaged down if they shrink it), and the pose kept with them, so
    /// the next turn or distort starts from the same source and doesn't
    /// compound the blur. It spends nothing, and a kept warp ends. A drag
    /// that ends where it started leaves the layers as they were.
    pub(super) fn commit_pose(&mut self, posing: Posing) {
        if posing.to == posing.start {
            return self.unpose(posing);
        }
        let quads = posing.quads();
        for (member, to) in posing.members.into_iter().zip(quads) {
            let Posed { index, pose, .. } = member;
            let mapped = |source: &RgbaImage| {
                let level = transform::level(source, &to, 1.0);
                transform::render(level.as_ref().unwrap_or(source), &to, 1.0, None)
            };
            let (pixels, rect) = mapped(&pose.source);
            let mask = pose.mask.as_ref().map(|mask| mask::read_back(&mapped(mask).0));
            let old = self.piece.rect_of(index);
            if let Some(layer) = self.piece.doc.layers.get_mut(index) {
                set_mask(layer, mask);
                layer.set_pixels(pixels);
                (layer.props.x, layer.props.y) = (rect.x0, rect.y0);
            }
            self.piece.repixeled_at(index);
            self.piece.touch(old.union(rect));
            let corners = transform::offset(&to, -rect.x0 as f32, -rect.y0 as f32);
            self.piece.keep_pose_at(index, Pose { corners, ..pose });
        }
        self.piece.unsaved = true;
    }

    /// A layer resize ends: the layer as it was at the press, resampled once
    /// at full resolution to the rectangle under the hand. It spends
    /// nothing, and its kept warp ends: the resampled layer is just pixels.
    /// A drag that ends where it started leaves the layer as it was.
    pub(super) fn commit_scale(&mut self, start: Rect, sources: (RgbaImage, Option<RgbaImage>), held: Held, to: Rect) {
        let (source, mask_source) = sources;
        if to == start {
            return self.unscale(start, source, held.0, held.1);
        }
        let (width, height) = ((to.x1 - to.x0) as u32, (to.y1 - to.y0) as u32);
        let pixels = scale::resample(&source, width, height, None);
        let mask = mask_source.map(|mask| mask::read_back(&scale::resample(&mask, width, height, None)));
        let old = self.piece.layer_rect();
        if let Some(layer) = self.piece.layer_mut() {
            set_mask(layer, mask);
            layer.set_pixels(pixels);
            (layer.props.x, layer.props.y) = (to.x0, to.y0);
        }
        self.piece.repixeled();
        self.piece.touch(old.union(to));
        self.piece.unsaved = true;
    }

    /// A warp drag ends: the layer is bent once at full resolution, from its
    /// source through the whole lattice, into the layer. Called at the
    /// release, before the frame that shows it. The bend is kept, with the
    /// source's corner now relative to the bent layer's.
    pub(super) fn commit_warp(&mut self, mut bend: Bend, at: (i32, i32)) {
        let (pixels, dx, dy) = warp::warp(&bend.source, &bend.lattice);
        let mask = bend.mask.as_ref().map(|mask| mask::read_back(&warp::warp(mask, &bend.lattice).0));
        let old = self.piece.layer_rect();
        if let Some(layer) = self.piece.layer_mut() {
            set_mask(layer, mask);
            layer.set_pixels(pixels);
            (layer.props.x, layer.props.y) = (at.0 + dx, at.1 + dy);
        }
        self.piece.repixeled();
        self.piece.touch(old.union(self.piece.layer_rect()));
        bend.from = (-dx, -dy);
        self.piece.keep_bend(bend);
    }
}
