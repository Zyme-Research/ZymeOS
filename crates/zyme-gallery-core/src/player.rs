//! First-person player, ported from `src/player.js`: a Rapier capsule driven
//! by a kinematic character controller. Gravity is integrated by hand into a
//! vertical velocity; the controller only resolves collisions.

use glam::{Quat, Vec3};
use rapier3d::control::{CharacterLength, KinematicCharacterController};
use rapier3d::prelude::*;

use crate::input::Input;
use crate::physics::Physics;

pub const CAPSULE_RADIUS: f32 = 0.3;
/// Cylinder half-height; total height 1.8 m.
pub const CAPSULE_HALF_HEIGHT: f32 = 0.6;
/// Camera height above the capsule centre.
pub const EYE_OFFSET: f32 = 0.6;
pub const MOVE_SPEED: f32 = 5.0;
pub const JUMP_SPEED: f32 = 7.5;
pub const GRAVITY: f32 = 20.0;
/// Radians per pixel of pointer travel.
pub const MOUSE_SENSITIVITY: f32 = 0.002;
pub const SPAWN: Vec3 = Vec3::new(0.0, CAPSULE_HALF_HEIGHT + CAPSULE_RADIUS + 0.2, 8.0);
/// Shape-cast skin width of the character controller.
pub const CONTROLLER_OFFSET: f32 = 0.02;
/// Largest drop resolved as a snap instead of a fall.
pub const SNAP_TO_GROUND: f32 = 0.05;
/// Loose artwork does not obstruct the player; hung art and the level do.
pub const WALK_THROUGH_LOOSE_ART: bool = true;
const PITCH_LIMIT: f32 = std::f32::consts::FRAC_PI_2 - 0.01;

/// The player.
pub struct Player {
    body: RigidBodyHandle,
    controller: KinematicCharacterController,
    flat_controller: KinematicCharacterController,
    shape: Capsule,
    pub yaw: f32,
    pub pitch: f32,
    vertical_velocity: f32,
    grounded: bool,
    prev_translation: Vec3,
}

impl Player {
    /// A player at the room's [`SPAWN`], facing north.
    pub fn new(physics: &mut Physics) -> Self {
        Self::at(physics, SPAWN, 0.0)
    }

    /// A player whose capsule starts at `translation`, facing `yaw`.
    pub fn at(physics: &mut Physics, translation: Vec3, yaw: f32) -> Self {
        let (body, _) = physics.world.insert(
            RigidBodyBuilder::kinematic_position_based().translation(translation),
            ColliderBuilder::capsule_y(CAPSULE_HALF_HEIGHT, CAPSULE_RADIUS),
        );
        let controller = KinematicCharacterController {
            up: Vec3::Y,
            offset: CharacterLength::Absolute(CONTROLLER_OFFSET),
            slide: true,
            // The level is flat; autostep is what let the capsule climb art.
            autostep: None,
            snap_to_ground: Some(CharacterLength::Absolute(SNAP_TO_GROUND)),
            ..KinematicCharacterController::default()
        };
        // See `Player::update`: used to redo a step the controller dropped.
        let flat_controller = KinematicCharacterController {
            min_slope_slide_angle: -1.0,
            ..controller
        };
        Self {
            body,
            controller,
            flat_controller,
            shape: Capsule::new_y(CAPSULE_HALF_HEIGHT, CAPSULE_RADIUS),
            yaw,
            pitch: 0.0,
            vertical_velocity: 0.0,
            grounded: false,
            prev_translation: translation,
        }
    }

    /// The player's rigid body.
    pub fn body(&self) -> RigidBodyHandle {
        self.body
    }

    /// Move the player so the eye is at `eye`, with the given view angles.
    pub fn place(&mut self, physics: &mut Physics, eye: Vec3, yaw: f32, pitch: f32) {
        let centre = eye - Vec3::Y * EYE_OFFSET;
        if let Some(body) = physics.body_mut(self.body) {
            body.set_translation(centre, true);
        }
        self.prev_translation = centre;
        self.yaw = yaw;
        self.pitch = pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
        self.vertical_velocity = 0.0;
    }

    /// Apply a pointer delta in pixels. The caller gates this on capture.
    pub fn look(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * MOUSE_SENSITIVITY;
        self.pitch = (self.pitch - dy * MOUSE_SENSITIVITY).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// View rotation: yaw about Y, then pitch about X (three's `YXZ` order).
    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch)
    }

    /// Unit view direction.
    pub fn forward(&self) -> Vec3 {
        self.rotation() * Vec3::NEG_Z
    }

    /// True if the last sub-step ended on the ground.
    pub fn grounded(&self) -> bool {
        self.grounded
    }

    /// One fixed sub-step: resolve the wished movement against the world and
    /// queue the kinematic move. Call before the world step.
    pub fn update(&mut self, dt: f32, input: &Input, physics: &mut Physics) {
        let forward = Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos());
        let right = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        // Digital keys give 0 or ±1 per axis and a diagonal is normalised, as
        // in the JS; analog axes keep their magnitude below 1.
        let wish = (forward * input.move_forward + right * input.move_right).clamp_length_max(1.0);

        if self.grounded && self.vertical_velocity <= 0.0 {
            // A small downward bias keeps snap-to-ground stable.
            self.vertical_velocity = if input.jump { JUMP_SPEED } else { -1.0 };
        } else {
            self.vertical_velocity -= GRAVITY * dt;
        }

        let desired = Vec3::new(
            wish.x * MOVE_SPEED * dt,
            self.vertical_velocity * dt,
            wish.z * MOVE_SPEED * dt,
        );

        let Some(position) = physics.body(self.body).map(|b| *b.position()) else {
            return;
        };
        let base = if WALK_THROUGH_LOOSE_ART {
            QueryFilter::exclude_dynamic()
        } else {
            QueryFilter::default()
        };
        let filter = base.exclude_rigid_body(self.body);
        let movement = {
            let queries = physics.world.query_pipeline_with_filter(filter);
            let mut only_floor_hits = true;
            let movement =
                self.controller
                    .move_shape(dt, &queries, &self.shape, &position, desired, |c| {
                        only_floor_hits &= c.hit.normal1.y > 0.999
                    });
            // Rapier 0.36 decomposes the remaining motion against the hit
            // normal, and when that normal is exactly vertical (a flat floor,
            // about one step in thirty) the whole horizontal move lands in the
            // component its non-slip-slope branch discards: the step is lost,
            // an 8 cm hitch the JS build (Rapier 0.14) never shows. Nothing
            // but floor was touched, so nothing legitimately blocked the move:
            // redo that one step with the branch turned off. Every collider
            // here is an axis-aligned box, so there is no slope for it to act
            // on. (Leaving it off for every step instead lets noisy floor
            // normals bleed gravity into a sideways drift, 1.5 cm over 33 m.)
            let wanted = Vec3::new(desired.x, 0.0, desired.z).length();
            let got = Vec3::new(movement.translation.x, 0.0, movement.translation.z).length();
            if only_floor_hits && wanted > 0.0 && got < wanted * 0.5 {
                self.flat_controller.move_shape(
                    dt,
                    &queries,
                    &self.shape,
                    &position,
                    desired,
                    |_| {},
                )
            } else {
                movement
            }
        };
        self.grounded = movement.grounded;
        if let Some(body) = physics.body_mut(self.body) {
            let next = body.translation() + movement.translation;
            body.set_next_kinematic_translation(next);
        }
    }

    /// Remember the current translation as the previous physics state. Call
    /// once per sub-step, right before the world step.
    pub fn save_prev_state(&mut self, physics: &Physics) {
        if let Some(body) = physics.body(self.body) {
            self.prev_translation = body.translation();
        }
    }

    /// Capsule centre at the true physics state.
    pub fn translation(&self, physics: &Physics) -> Vec3 {
        physics
            .body(self.body)
            .map_or(self.prev_translation, |b| b.translation())
    }

    /// Eye position at the true physics state, with no render interpolation.
    /// Distance-based decisions (LOD, standing-in-front) read this.
    pub fn eye(&self, physics: &Physics) -> Vec3 {
        self.translation(physics) + Vec3::Y * EYE_OFFSET
    }

    /// Eye position interpolated between the previous and current physics
    /// states. `alpha` in `[0, 1)` is the fraction of a step still owed.
    pub fn eye_interpolated(&self, physics: &Physics, alpha: f32) -> Vec3 {
        let t = self.translation(physics);
        let p = if alpha < 1.0 {
            self.prev_translation + (t - self.prev_translation) * alpha
        } else {
            t
        };
        p + Vec3::Y * EYE_OFFSET
    }
}
