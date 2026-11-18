//! A canvas artwork: a shallow box with the picture on its front (+Z) face.
//! Sizing is ported from `src/canvas.js`; the render-interpolation
//! bookkeeping from `src/piles.js`.

use glam::{Quat, Vec3};
use rapier3d::prelude::*;

use crate::physics::Physics;
use crate::scene::CanvasKey;
use crate::source::Picture;

/// Longest edge of any canvas, metres.
pub const LONGEST_EDGE: f32 = 1.0;
/// Depth as a fraction of the longest edge.
pub const DEPTH_RATIO: f32 = 1.0 / 20.0;

/// High so stacked and leaning canvases grip.
pub const FRICTION: f32 = 0.9;
/// No bounce: piles slump, they do not scatter.
pub const RESTITUTION: f32 = 0.0;
pub const LINEAR_DAMPING: f32 = 0.6;
pub const ANGULAR_DAMPING: f32 = 1.2;
/// About 1–2 kg per canvas.
pub const DENSITY: f32 = 40.0;

/// Width, height and depth in metres for a picture of the given pixel size:
/// the longest edge is [`LONGEST_EDGE`], the aspect ratio is kept.
pub fn canvas_dimensions(pixel_width: u32, pixel_height: u32) -> Vec3 {
    let aspect = pixel_width as f32 / pixel_height as f32;
    let (width, height) = if aspect >= 1.0 {
        (LONGEST_EDGE, LONGEST_EDGE / aspect)
    } else {
        (LONGEST_EDGE * aspect, LONGEST_EDGE)
    };
    Vec3::new(width, height, LONGEST_EDGE * DEPTH_RATIO)
}

/// One canvas in the room.
#[derive(Debug, Clone)]
pub struct Canvas {
    pub key: CanvasKey,
    pub picture: Picture,
    pub(crate) body: RigidBodyHandle,
    /// Unscaled width, height, depth.
    pub native: Vec3,
    /// Uniform scale (resize on the wall).
    pub scale: f32,
    /// Fixed to a wall rather than loose.
    pub hung: bool,
    /// Pose one physics step behind the current one.
    prev: (Vec3, Quat),
    /// Pose this frame is drawn at.
    pub position: Vec3,
    pub rotation: Quat,
    /// The drawn pose is already the final resting pose of a body that cannot
    /// move until it is woken, re-typed or teleported.
    settled: bool,
}

impl Canvas {
    /// Create the rigid body and collider for a canvas at a pose. Hung
    /// canvases are Fixed; loose ones Dynamic. Both get the pile's damping so
    /// a later take-down behaves like a freshly spawned canvas.
    pub(crate) fn spawn(
        physics: &mut Physics,
        key: CanvasKey,
        picture: Picture,
        position: Vec3,
        rotation: Quat,
        scale: f32,
        hung: bool,
    ) -> Self {
        let native = canvas_dimensions(picture.width, picture.height);
        let half = native * scale / 2.0;
        let builder = if hung {
            RigidBodyBuilder::fixed()
        } else {
            RigidBodyBuilder::dynamic()
        };
        let (body, _) = physics.world.insert(
            builder
                .pose(Pose::from_parts(position, rotation))
                .linear_damping(LINEAR_DAMPING)
                .angular_damping(ANGULAR_DAMPING),
            ColliderBuilder::cuboid(half.x, half.y, half.z)
                .friction(FRICTION)
                .restitution(RESTITUTION)
                .density(DENSITY),
        );
        Self {
            key,
            picture,
            body,
            native,
            scale,
            hung,
            prev: (position, rotation),
            position,
            rotation,
            settled: false,
        }
    }

    /// Width, height, depth with the scale applied.
    pub fn size(&self) -> Vec3 {
        self.native * self.scale
    }

    /// Unit normal of the front face in world space.
    pub fn front(&self) -> Vec3 {
        self.rotation * Vec3::Z
    }

    /// Remember the body's pose as the previous physics state. Call once per
    /// sub-step before the world step. Bodies that cannot move are skipped.
    pub(crate) fn save_prev(&mut self, physics: &Physics) {
        if physics.can_move(self.body)
            && let Some(pose) = physics.pose(self.body)
        {
            self.prev = pose;
        }
    }

    /// Bring the drawn pose up to date. `alpha` in `[0, 1)` blends from the
    /// previous physics state to the current one.
    pub(crate) fn sync(&mut self, physics: &Physics, alpha: f32) {
        let moving = physics.can_move(self.body);
        if !moving && self.settled {
            return;
        }
        let Some((t, r)) = physics.pose(self.body) else {
            return;
        };
        if !moving {
            // First frame at rest: copy the pose verbatim. It is final, and
            // any alpha below 1 would freeze the canvas short of it.
            self.position = t;
            self.rotation = r;
            self.prev = (t, r);
            self.settled = true;
            return;
        }
        self.settled = false;
        if alpha >= 1.0 {
            self.position = t;
            self.rotation = r;
        } else {
            self.position = self.prev.0 + (t - self.prev.0) * alpha;
            self.rotation = self.prev.1.slerp(r, alpha);
        }
    }

    /// Snap the interpolation state to the body's current pose. Every teleport
    /// (hang, take-down, resize) calls this, or the next frame smears the
    /// canvas from where it used to be.
    pub(crate) fn reset_prev_pose(&mut self, physics: &Physics) {
        if let Some((t, r)) = physics.pose(self.body) {
            self.prev = (t, r);
            self.position = t;
            self.rotation = r;
        }
        self.settled = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longest_edge_is_one_metre_and_aspect_is_kept() {
        assert_eq!(canvas_dimensions(2400, 3000), Vec3::new(0.8, 1.0, 0.05));
        assert_eq!(canvas_dimensions(3000, 2400), Vec3::new(1.0, 0.8, 0.05));
        assert_eq!(canvas_dimensions(512, 512), Vec3::new(1.0, 1.0, 0.05));
        let wide = canvas_dimensions(4000, 1000);
        assert_eq!((wide.x, wide.y), (1.0, 0.25));
    }
}
