//! View-only mode: the room as a place to look at pictures, for a host (a
//! game) that supplies the pictures and decides where they hang. There is no
//! grabbing, no piles and no saved state. Two things come out: which picture
//! the player is standing in front of, and which picture the player clicked.

use glam::Vec3;

use crate::canvas::{Canvas, DEPTH_RATIO, LONGEST_EDGE};
use crate::grab::WALL_OFFSET;
use crate::level::{HangPose, Level};
use crate::physics::Physics;
use crate::scene::CanvasKey;
use crate::source::Picture;

/// The player starts standing in front of a picture within this horizontal
/// distance of it, metres…
pub const STAND_ENTER: f32 = 2.5;
/// …and stops beyond this. The gap keeps the event from chattering at the edge.
pub const STAND_LEAVE: f32 = 3.0;
/// "In front" means within 60° of the picture's normal (cosine 0.5) to start…
pub const FRONT_ENTER_COS: f32 = 0.5;
/// …and within about 66° (cosine 0.4) to stay.
pub const FRONT_LEAVE_COS: f32 = 0.4;
/// Another picture takes over only if it is this much nearer, metres.
pub const SWITCH_MARGIN: f32 = 0.25;

/// Centre-to-centre spacing of [`hang_in_slots`], metres.
pub const SLOT_SPACING: f32 = 1.5;
/// Centre heights of the rows [`hang_in_slots`] fills, lowest first, metres.
pub const SLOT_HEIGHTS: [f32; 3] = [1.6, 2.9, 4.2];

/// A picture and where the host hangs it.
#[derive(Debug, Clone, PartialEq)]
pub struct HungPicture {
    pub picture: Picture,
    /// Centre of the canvas and its rotation (front along +Z of the rotation).
    pub pose: HangPose,
    /// Uniform scale; 1 is a one-metre longest edge.
    pub scale: f32,
}

/// The wall slots a host can hang pictures in: eye-level row first, walls in
/// level order, 1.5 m apart, flush like a canvas hung by hand (324 in this
/// level).
pub fn slots(level: &Level) -> Vec<HangPose> {
    let standoff = LONGEST_EDGE * DEPTH_RATIO / 2.0 + WALL_OFFSET;
    level.hang_slots(SLOT_SPACING, &SLOT_HEIGHTS, standoff)
}

/// Hang `pictures` in [`slots`], in order. A convenience for a host with no
/// layout of its own. Pictures beyond the number of slots are left out; the
/// count hung is the length returned.
pub fn hang_in_slots(level: &Level, pictures: Vec<Picture>) -> Vec<HungPicture> {
    slots(level)
        .into_iter()
        .zip(pictures)
        .map(|(pose, picture)| HungPicture {
            picture,
            pose,
            scale: 1.0,
        })
        .collect()
}

/// How a canvas sits relative to the eye.
struct Standing {
    /// Horizontal distance from the eye to the canvas centre.
    horizontal: f32,
    /// Cosine of the angle between the picture's normal and the direction
    /// from the picture to the eye, in the horizontal plane.
    facing: f32,
    /// Straight-line distance, for choosing between candidates.
    distance: f32,
}

fn standing(eye: Vec3, canvas: &Canvas) -> Standing {
    let offset = eye - canvas.position;
    let flat = Vec3::new(offset.x, 0.0, offset.z);
    let horizontal = flat.length();
    let facing = if horizontal > 1e-6 {
        canvas.front().dot(flat / horizontal)
    } else {
        0.0
    };
    Standing {
        horizontal,
        facing,
        distance: offset.length(),
    }
}

/// True if nothing stands between the eye and the canvas.
fn in_sight(physics: &Physics, eye: Vec3, canvas: &Canvas) -> bool {
    let to = canvas.position - eye;
    let distance = to.length();
    if distance < 1e-4 {
        return true;
    }
    physics
        .cast_ray(eye, to / distance, distance + 0.1, None)
        .is_some_and(|hit| hit.body == canvas.body)
}

/// The picture the player is standing in front of, given the one they were
/// standing in front of a moment ago. `eye` is the raw physics eye position.
pub fn standing_in_front(
    physics: &Physics,
    canvases: &[Canvas],
    eye: Vec3,
    current: Option<CanvasKey>,
) -> Option<CanvasKey> {
    // The picture held so far stays while the player is loosely before it.
    let held = current
        .and_then(|key| canvases.iter().find(|c| c.key == key))
        .map(|canvas| (canvas.key, standing(eye, canvas)))
        .filter(|(_, s)| s.horizontal <= STAND_LEAVE && s.facing >= FRONT_LEAVE_COS);

    // The nearest picture the player is squarely before, and can see.
    let mut candidates: Vec<(&Canvas, Standing)> = canvases
        .iter()
        .filter(|c| c.hung)
        .map(|c| (c, standing(eye, c)))
        .filter(|(_, s)| s.horizontal <= STAND_ENTER && s.facing >= FRONT_ENTER_COS)
        .collect();
    candidates.sort_by(|a, b| a.1.distance.total_cmp(&b.1.distance));
    let nearest = candidates
        .into_iter()
        .find(|(canvas, _)| Some(canvas.key) == current || in_sight(physics, eye, canvas))
        .map(|(canvas, s)| (canvas.key, s));

    match (held, nearest) {
        (Some((held_key, held)), Some((near_key, near))) => {
            if near_key != held_key && near.distance + SWITCH_MARGIN < held.distance {
                Some(near_key)
            } else {
                Some(held_key)
            }
        }
        (Some((key, _)), None) | (None, Some((key, _))) => Some(key),
        (None, None) => None,
    }
}
