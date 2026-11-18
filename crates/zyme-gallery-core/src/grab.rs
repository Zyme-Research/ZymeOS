//! The interaction verb, ported from `src/grab.js`: grab and carry, hang on a
//! wall, take down, resize on the wall. One state machine over one input, the
//! click, because a click has to resolve against combined state (carrying? a
//! wall ahead? is the thing under the crosshair hung?).
//!
//! - Idle, crosshair on a loose canvas within reach: click picks it up.
//! - Carrying: a velocity spring keeps the still-colliding dynamic body ahead
//!   of the camera. With a wall in range a ghost previews the hang; click
//!   hangs it, otherwise click drops it.
//! - Idle, crosshair on a hung canvas: click takes it down into carry; scroll
//!   resizes it in place.

use glam::{Quat, Vec3};
use rapier3d::prelude::*;

use crate::canvas::Canvas;
use crate::level::facing_rotation;
use crate::physics::{Physics, RayHit};
use crate::scene::{Camera, CanvasKey, Ghost, Hint};

/// Clicking a canvas within this range (metres) picks it up.
pub const PICKUP_RANGE: f32 = 3.0;
/// The carry point, metres ahead of the camera.
pub const HOLD_DISTANCE: f32 = 1.5;
/// Position spring gain, 1/s.
pub const FOLLOW_STIFFNESS: f32 = 12.0;
/// Cap so a large gap cannot launch the body, m/s.
pub const MAX_FOLLOW_SPEED: f32 = 12.0;
/// Orientation spring gain, 1/s.
pub const ORIENT_STIFFNESS: f32 = 10.0;
pub const MAX_ANGULAR_SPEED: f32 = 12.0;
/// How far the body may trail its target before it counts as wedged…
pub const WEDGE_DISTANCE: f32 = 1.4;
/// …and for how long before it is let go.
pub const WEDGE_TIME: f32 = 0.6;
/// A wall this close enters placement mode.
pub const PLACEMENT_RANGE: f32 = 2.5;
/// A surface is a hangable wall only if its normal is near-horizontal.
pub const WALL_NORMAL_MAX_Y: f32 = 0.5;
/// Gap between a hung canvas's back face and the wall.
pub const WALL_OFFSET: f32 = 0.02;
pub const MIN_SCALE: f32 = 0.25;
pub const MAX_SCALE: f32 = 4.0;
/// Scale factor per unit of wheel travel is `exp(-delta * this)`: about
/// 1.16× per notch, a constant ratio at any size.
pub const SCALE_SENSITIVITY: f32 = 0.0015;

#[derive(Debug, Clone, Copy)]
struct Held {
    key: CanvasKey,
    body: RigidBodyHandle,
    /// Scaled width, height, depth: sizes the ghost and the flush offset.
    dims: Vec3,
    saved_gravity: f32,
    saved_lin_damp: f32,
    saved_ang_damp: f32,
}

/// Where the carried canvas would hang.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub center: Vec3,
    pub rotation: Quat,
}

/// The grab-and-hang state.
#[derive(Debug, Default)]
pub struct Grab {
    held: Option<Held>,
    wedge_timer: f32,
    placement: Option<Placement>,
}

fn index_of_body(canvases: &[Canvas], body: RigidBodyHandle) -> Option<usize> {
    canvases.iter().position(|c| c.body == body)
}

fn center_ray(
    physics: &Physics,
    camera: &Camera,
    max_toi: f32,
    exclude: Option<RigidBodyHandle>,
) -> Option<RayHit> {
    physics.cast_ray(camera.position, camera.forward(), max_toi, exclude)
}

impl Grab {
    pub fn new() -> Self {
        Self::default()
    }

    /// The canvas being carried.
    pub fn held(&self) -> Option<CanvasKey> {
        self.held.map(|h| h.key)
    }

    /// The hang pose a click would use, while carrying with a wall in range.
    pub fn placement(&self) -> Option<Placement> {
        self.placement
    }

    /// The preview to draw.
    pub fn ghost(&self) -> Option<Ghost> {
        let (held, placement) = (self.held?, self.placement?);
        Some(Ghost {
            position: placement.center,
            rotation: placement.rotation,
            size: held.dims,
        })
    }

    /// What a click would do right now. Mirrors [`Grab::interact`] exactly:
    /// the same ray from the same camera.
    pub fn hint(&self, physics: &Physics, canvases: &[Canvas], camera: &Camera) -> Option<Hint> {
        if self.held.is_some() {
            return Some(if self.placement.is_some() {
                Hint::Hang
            } else {
                Hint::Drop
            });
        }
        let hit = center_ray(physics, camera, PICKUP_RANGE, None)?;
        let canvas = &canvases[index_of_body(canvases, hit.body)?];
        Some(if canvas.hung {
            Hint::TakeDownOrResize
        } else {
            Hint::PickUp
        })
    }

    /// Resolve one click. Returns true if a canvas changed grab or hang state.
    pub fn interact(
        &mut self,
        physics: &mut Physics,
        canvases: &mut [Canvas],
        camera: &Camera,
    ) -> bool {
        if self.held.is_some() {
            // In placement mode a click hangs; otherwise it drops.
            if self.placement.is_some() {
                self.hang(physics, canvases)
            } else {
                self.release(physics)
            }
        } else {
            self.grab_or_take_down(physics, canvases, camera)
        }
    }

    fn grab_or_take_down(
        &mut self,
        physics: &mut Physics,
        canvases: &mut [Canvas],
        camera: &Camera,
    ) -> bool {
        let Some(hit) = center_ray(physics, camera, PICKUP_RANGE, None) else {
            return false;
        };
        // A wall, the floor: nothing to grab.
        let Some(index) = index_of_body(canvases, hit.body) else {
            return false;
        };
        let canvas = &mut canvases[index];
        if canvas.hung {
            // Take it off the wall straight into carry.
            canvas.hung = false;
            if let Some(body) = physics.body_mut(canvas.body) {
                body.set_body_type(RigidBodyType::Dynamic, true);
                body.set_linvel(Vec3::ZERO, true);
                body.set_angvel(Vec3::ZERO, true);
            }
            // While it hung it was skipped as immobile, so its previous pose
            // is as old as the hang. Snap it.
            canvas.reset_prev_pose(physics);
        }
        self.grab(physics, canvas)
    }

    fn grab(&mut self, physics: &mut Physics, canvas: &Canvas) -> bool {
        let Some(body) = physics.body_mut(canvas.body) else {
            return false;
        };
        self.held = Some(Held {
            key: canvas.key,
            body: canvas.body,
            // Scaled, so a resized piece keeps its size through a re-hang.
            dims: canvas.size(),
            saved_gravity: body.gravity_scale(),
            saved_lin_damp: body.linear_damping(),
            saved_ang_damp: body.angular_damping(),
        });
        // Float freely while carried; damping would fight the spring.
        body.set_gravity_scale(0.0, true);
        body.set_linear_damping(0.0);
        body.set_angular_damping(0.0);
        body.wake_up(true);
        self.wedge_timer = 0.0;
        self.placement = None;
        true
    }

    /// Drop the held canvas, keeping its velocity (a drop, not a throw).
    pub fn release(&mut self, physics: &mut Physics) -> bool {
        let Some(held) = self.held.take() else {
            return false;
        };
        if let Some(body) = physics.body_mut(held.body) {
            body.set_gravity_scale(held.saved_gravity, true);
            body.set_linear_damping(held.saved_lin_damp);
            body.set_angular_damping(held.saved_ang_damp);
        }
        self.wedge_timer = 0.0;
        self.placement = None;
        true
    }

    /// Fix the carried canvas flush on the wall at the cached placement.
    fn hang(&mut self, physics: &mut Physics, canvases: &mut [Canvas]) -> bool {
        let (Some(held), Some(placement)) = (self.held, self.placement) else {
            return false;
        };
        if let Some(body) = physics.body_mut(held.body) {
            body.set_linvel(Vec3::ZERO, false);
            body.set_angvel(Vec3::ZERO, false);
            body.set_body_type(RigidBodyType::Fixed, true);
            body.set_translation(placement.center, true);
            body.set_rotation(placement.rotation, true);
            // Put the canvas's own dynamics back so a later take-down returns
            // a normal dynamic canvas.
            body.set_gravity_scale(held.saved_gravity, false);
            body.set_linear_damping(held.saved_lin_damp);
            body.set_angular_damping(held.saved_ang_damp);
        }
        if let Some(index) = index_of_body(canvases, held.body) {
            let canvas = &mut canvases[index];
            canvas.hung = true;
            // A teleport between frames: without this the canvas smears from
            // mid-air to the wall across one frame.
            canvas.reset_prev_pose(physics);
        }
        self.held = None;
        self.placement = None;
        self.wedge_timer = 0.0;
        true
    }

    /// Scroll over a hung canvas: resize it in place. `wheel_delta` is in DOM
    /// `deltaY` units (negative grows). Returns true if the scale changed.
    pub fn scroll(
        &mut self,
        physics: &mut Physics,
        canvases: &mut [Canvas],
        camera: &Camera,
        wheel_delta: f32,
    ) -> bool {
        let Some(hit) = center_ray(physics, camera, PICKUP_RANGE, None) else {
            return false;
        };
        let Some(index) = index_of_body(canvases, hit.body) else {
            return false;
        };
        scale_hung(physics, &mut canvases[index], wheel_delta)
    }

    /// Drive the held body toward the carry point and toward facing the
    /// camera. Call once per sub-step before the world step, with the camera
    /// at the true physics pose. Returns true if the canvas was let go because
    /// it stayed wedged.
    pub fn update(&mut self, dt: f32, physics: &mut Physics, camera: &Camera) -> bool {
        let Some(held) = self.held else {
            return false;
        };
        let Some(body) = physics.body_mut(held.body) else {
            return false;
        };

        // Position: proportional velocity toward the carry point.
        let target = camera.position + camera.forward() * HOLD_DISTANCE;
        let to_target = target - body.translation();
        let dist = to_target.length();
        body.set_linvel(
            (to_target * FOLLOW_STIFFNESS).clamp_length_max(MAX_FOLLOW_SPEED),
            true,
        );

        // Orientation: front (+Z) toward the camera, i.e. the camera's own
        // rotation. World-space shortest-arc delta.
        let mut error = camera.rotation * body.rotation().inverse();
        if error.w < 0.0 {
            error = -error;
        }
        let w = error.w.clamp(-1.0, 1.0);
        let sin_half = (1.0 - w * w).sqrt();
        if sin_half < 1e-4 {
            body.set_angvel(Vec3::ZERO, true);
        } else {
            let angle = 2.0 * w.acos();
            let axis = Vec3::new(error.x, error.y, error.z) / sin_half;
            body.set_angvel(
                (axis * angle * ORIENT_STIFFNESS).clamp_length_max(MAX_ANGULAR_SPEED),
                true,
            );
        }

        // Let go if wedged out of reach for a sustained time.
        if dist > WEDGE_DISTANCE {
            self.wedge_timer += dt;
            if self.wedge_timer >= WEDGE_TIME {
                return self.release(physics);
            }
        } else {
            self.wedge_timer = 0.0;
        }
        false
    }

    /// Refresh the wall-placement preview. Call once per frame with the camera
    /// at the pose the frame renders, so the ghost, the hint and the click all
    /// agree.
    pub fn refresh_placement(&mut self, physics: &Physics, canvases: &[Canvas], camera: &Camera) {
        self.placement = None;
        let Some(held) = self.held else {
            return;
        };
        // The carried canvas must not occlude its own placement ray.
        let Some(hit) = center_ray(physics, camera, PLACEMENT_RANGE, Some(held.body)) else {
            return;
        };
        // Floors and ceilings are not walls, and neither is another canvas.
        if hit.normal.y.abs() > WALL_NORMAL_MAX_Y || index_of_body(canvases, hit.body).is_some() {
            return;
        }
        let normal = hit.normal.normalize();
        let point = camera.position + camera.forward() * hit.time_of_impact;
        self.placement = Some(Placement {
            // The back face sits WALL_OFFSET proud of the wall.
            center: point + normal * (held.dims.z / 2.0 + WALL_OFFSET),
            rotation: facing_rotation(normal),
        });
    }

    /// Forget a canvas that is being removed. If it was the one carried, the
    /// carry is torn down first.
    pub fn forget(&mut self, key: CanvasKey) {
        if self.held.is_some_and(|h| h.key == key) {
            self.held = None;
            self.placement = None;
            self.wedge_timer = 0.0;
        }
    }
}

/// Apply a wheel delta to a hung canvas: uniform scale (aspect locked),
/// multiplicative, clamped. The collider follows, and the centre slides half
/// the depth change along the front normal so the back stays on the wall.
/// Loose and carried canvases ignore the wheel.
pub fn scale_hung(physics: &mut Physics, canvas: &mut Canvas, wheel_delta: f32) -> bool {
    if !canvas.hung {
        return false;
    }
    let old = canvas.scale;
    let new = (old * (-wheel_delta * SCALE_SENSITIVITY).exp()).clamp(MIN_SCALE, MAX_SCALE);
    if new == old {
        return false; // Already clamped at an extreme.
    }
    let half = canvas.native * new / 2.0;
    let collider = {
        let Some(body) = physics.body_mut(canvas.body) else {
            return false;
        };
        let front = *body.rotation() * Vec3::Z;
        let half_depth_delta = canvas.native.z * (new - old) / 2.0;
        let moved = body.translation() + front * half_depth_delta;
        body.set_translation(moved, true);
        body.colliders().first().copied()
    };
    if let Some(collider) = collider.and_then(|h| physics.world.colliders.get_mut(h)) {
        collider.set_shape(SharedShape::cuboid(half.x, half.y, half.z));
    }
    canvas.scale = new;
    canvas.reset_prev_pose(physics);
    true
}
