//! The single Rapier world, ported from `src/physics.js` and the collider
//! half of `src/level.js`. Everything (level, player, canvases) lives here.

use glam::{Quat, Vec3};
use rapier3d::prelude::*;

use crate::level::Level;

/// World gravity, m/s².
pub const GRAVITY: Vec3 = Vec3::new(0.0, -20.0, 0.0);
/// The fixed physics step, seconds.
pub const FIXED_DT: f32 = 1.0 / 60.0;

/// What a centre-screen ray hit.
#[derive(Debug, Clone, Copy)]
pub struct RayHit {
    pub body: RigidBodyHandle,
    pub time_of_impact: f32,
    pub normal: Vec3,
}

/// The physics world.
pub struct Physics {
    pub(crate) world: PhysicsWorld,
}

impl Physics {
    /// A world holding one static cuboid per level chunk. Colliders are never
    /// merged: merging would fuse separate walls into one convex body.
    pub fn new(level: &Level) -> Self {
        let mut world = PhysicsWorld::new();
        world.gravity = GRAVITY;
        world.integration_parameters.dt = FIXED_DT;
        for chunk in level.chunks() {
            let half = chunk.size / 2.0;
            world.insert(
                RigidBodyBuilder::fixed().translation(chunk.center),
                ColliderBuilder::cuboid(half.x, half.y, half.z),
            );
        }
        Self { world }
    }

    /// Advance one fixed step.
    pub fn step(&mut self) {
        self.world.step();
    }

    /// Closest hit along a ray, solid, skipping kinematic bodies (the player's
    /// own capsule, which the eye sits inside) and optionally one more body.
    pub fn cast_ray(
        &self,
        origin: Vec3,
        dir: Vec3,
        max_toi: f32,
        exclude: Option<RigidBodyHandle>,
    ) -> Option<RayHit> {
        let mut filter = QueryFilter::exclude_kinematic();
        if let Some(body) = exclude {
            filter = filter.exclude_rigid_body(body);
        }
        let ray = Ray::new(origin, dir);
        let (collider, hit) = self
            .world
            .cast_ray_and_get_normal(&ray, max_toi, true, filter)?;
        let body = self.world.colliders.get(collider)?.parent()?;
        Some(RayHit {
            body,
            time_of_impact: hit.time_of_impact,
            normal: hit.normal,
        })
    }

    /// A body's translation and rotation.
    pub fn pose(&self, body: RigidBodyHandle) -> Option<(Vec3, Quat)> {
        let b = self.world.bodies.get(body)?;
        Some((b.translation(), *b.rotation()))
    }

    /// True if the body is Dynamic and awake, i.e. may have moved.
    pub fn can_move(&self, body: RigidBodyHandle) -> bool {
        self.world
            .bodies
            .get(body)
            .is_some_and(|b| b.body_type() == RigidBodyType::Dynamic && !b.is_sleeping())
    }

    /// True if any Dynamic body is awake. Every Dynamic body is a canvas: the
    /// level is Fixed and the player is kinematic.
    pub fn any_dynamic_awake(&self) -> bool {
        self.world.islands.active_bodies().any(|h| {
            self.world
                .bodies
                .get(h)
                .is_some_and(|b| b.body_type() == RigidBodyType::Dynamic)
        })
    }

    /// Number of awake Dynamic bodies.
    pub fn awake_dynamic_count(&self) -> usize {
        self.world
            .islands
            .active_bodies()
            .filter(|h| {
                self.world
                    .bodies
                    .get(*h)
                    .is_some_and(|b| b.body_type() == RigidBodyType::Dynamic)
            })
            .count()
    }

    pub(crate) fn body_mut(&mut self, body: RigidBodyHandle) -> Option<&mut RigidBody> {
        self.world.bodies.get_mut(body)
    }

    pub(crate) fn remove_body(&mut self, body: RigidBodyHandle) {
        self.world.remove_body(body);
    }

    pub(crate) fn body(&self, body: RigidBodyHandle) -> Option<&RigidBody> {
        self.world.bodies.get(body)
    }
}
