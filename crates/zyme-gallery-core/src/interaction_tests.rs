//! Tests of the interaction rules through the public frame loop: pick up,
//! carry, drop, hang, take down, resize. They mirror the headless Rapier sims
//! the JavaScript worklog describes for issues [05], [06] and [10].

use std::sync::Arc;

use glam::{Quat, Vec3};
use rapier3d::prelude::*;

use crate::gallery::testing::{MemorySource, picture};
use crate::grab::{
    HOLD_DISTANCE, MAX_FOLLOW_SPEED, MAX_SCALE, MIN_SCALE, SCALE_SENSITIVITY, WALL_OFFSET,
};
use crate::level::facing_rotation;
use crate::physics::FIXED_DT;
use crate::scene::{CanvasKey, Event, Hint};
use crate::source::{MemoryStore, PictureChange, PictureId, PictureSource};
use crate::{Gallery, Input};

/// Eye height of a player standing on the floor.
const EYE_Y: f32 = 1.52;
/// Inner face of the south boundary wall.
const SOUTH_WALL_Z: f32 = 9.6;

const IDLE: Input = Input {
    move_forward: 0.0,
    move_right: 0.0,
    look_dx: 0.0,
    look_dy: 0.0,
    jump: false,
    interact: false,
    scroll: 0.0,
    captured: true,
};
const CLICK: Input = Input {
    interact: true,
    ..IDLE
};

fn run(g: &mut Gallery, input: &Input, frames: u32) {
    for _ in 0..frames {
        g.frame(input, FIXED_DT);
    }
}

fn scroll(delta: f32) -> Input {
    Input {
        scroll: delta,
        ..IDLE
    }
}

fn layout_changes(g: &mut Gallery) -> usize {
    g.drain_events()
        .filter(|e| *e == Event::LayoutChanged)
        .count()
}

fn body_of(g: &Gallery, key: CanvasKey) -> &RigidBody {
    let canvas = g
        .canvases()
        .iter()
        .find(|c| c.key == key)
        .expect("canvas exists");
    g.physics().body(canvas.body).expect("body exists")
}

fn canvas(g: &Gallery, key: CanvasKey) -> &crate::canvas::Canvas {
    g.canvases()
        .iter()
        .find(|c| c.key == key)
        .expect("canvas exists")
}

/// A room with one loose canvas lying face up on the floor at `(0, 6)`, and
/// the player at the spawn looking down at it, 2.5 m away.
fn canvas_on_the_floor() -> (Gallery, CanvasKey) {
    let mut g = Gallery::empty();
    let face_up = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let key = g.spawn_canvas(
        picture("a.png", 2400, 3000),
        Vec3::new(0.0, 0.03, 6.0),
        face_up,
        1.0,
        false,
    );
    g.place_player(Vec3::new(0.0, EYE_Y, 8.0), 0.0, -(1.495_f32).atan2(2.0));
    run(&mut g, &IDLE, 30);
    g.drain_events().for_each(drop);
    (g, key)
}

/// A room with one loose canvas floating between the player and the south
/// wall, the player facing the wall 1.6 m from it.
fn canvas_before_the_south_wall() -> (Gallery, CanvasKey) {
    let mut g = Gallery::empty();
    let key = g.spawn_canvas(
        picture("a.png", 2400, 3000),
        Vec3::new(0.0, EYE_Y, 9.0),
        facing_rotation(Vec3::NEG_Z),
        1.0,
        false,
    );
    g.place_player(Vec3::new(0.0, EYE_Y, 8.0), std::f32::consts::PI, 0.0);
    // One step, so the physics world can answer rays about the new canvas.
    run(&mut g, &IDLE, 1);
    g.drain_events().for_each(drop);
    (g, key)
}

#[test]
fn hint_and_click_pick_up_a_canvas_within_reach() {
    let (mut g, key) = canvas_on_the_floor();
    assert_eq!(g.hint(), Some(Hint::PickUp));
    assert_eq!(g.hint().map(Hint::text), Some("click to pick up"));
    assert_eq!(g.held(), None);

    g.frame(&CLICK, FIXED_DT);
    assert_eq!(g.held(), Some(key));
    assert_eq!(layout_changes(&mut g), 1);
    // Gravity and damping are zeroed while carried.
    let body = body_of(&g, key);
    assert_eq!(body.gravity_scale(), 0.0);
    assert_eq!(body.linear_damping(), 0.0);
    assert_eq!(body.angular_damping(), 0.0);
    assert!(!body.is_sleeping());
}

#[test]
fn nothing_is_picked_up_out_of_range_or_without_capture() {
    let mut g = Gallery::empty();
    let face_up = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    // 4 m ahead on the floor: 4.27 m from the eye, past the 3 m reach.
    let _far = g.spawn_canvas(
        picture("far.png", 2400, 3000),
        Vec3::new(0.0, 0.03, 4.0),
        face_up,
        1.0,
        false,
    );
    g.place_player(Vec3::new(0.0, EYE_Y, 8.0), 0.0, -(1.495_f32).atan2(4.0));
    run(&mut g, &IDLE, 30);
    assert_eq!(g.hint(), None);
    g.frame(&CLICK, FIXED_DT);
    assert_eq!(g.held(), None);

    // In reach, but the pointer is not captured: no hint, no click.
    let (mut g, _) = canvas_on_the_floor();
    let loose = Input {
        captured: false,
        ..CLICK
    };
    g.frame(&loose, FIXED_DT);
    assert_eq!(g.hint(), None);
    assert_eq!(g.held(), None);
}

#[test]
fn a_carried_canvas_tracks_the_carry_point_facing_the_player() {
    let (mut g, key) = canvas_on_the_floor();
    g.frame(&CLICK, FIXED_DT);
    for _ in 0..180 {
        g.frame(&IDLE, FIXED_DT);
        let v = body_of(&g, key).linvel();
        assert!(v.is_finite() && v.length() <= MAX_FOLLOW_SPEED + 1e-3);
    }
    let camera = g.scene().camera;
    let target = camera.position + camera.forward() * HOLD_DISTANCE;
    let c = canvas(&g, key);
    // Steady state: on the carry point, front (+Z) toward the camera.
    assert!(
        c.position.distance(target) < 0.01,
        "off by {}",
        c.position.distance(target)
    );
    assert!(c.front().dot(-camera.forward()) > 0.999);
    // Looking at the floor there is no wall to hang on: a click would drop.
    assert_eq!(g.hint(), Some(Hint::Drop));
    assert_eq!(g.scene().ghost, None);

    // It follows a turn and a walk, and never falls behind for long.
    let turn = Input {
        look_dx: -400.0,
        look_dy: -300.0,
        ..IDLE
    };
    g.frame(&turn, FIXED_DT);
    let walk = Input {
        move_forward: 1.0,
        ..IDLE
    };
    run(&mut g, &walk, 60);
    run(&mut g, &IDLE, 60);
    let camera = g.scene().camera;
    let target = camera.position + camera.forward() * HOLD_DISTANCE;
    assert_eq!(g.held(), Some(key));
    assert!(canvas(&g, key).position.distance(target) < 0.02);
}

#[test]
fn a_click_with_no_wall_drops_the_canvas_and_it_falls() {
    let (mut g, key) = canvas_on_the_floor();
    g.frame(&CLICK, FIXED_DT);
    run(&mut g, &IDLE, 90);
    let carried_height = canvas(&g, key).position.y;
    assert!(carried_height > 0.3);
    g.drain_events().for_each(drop);

    g.frame(&CLICK, FIXED_DT);
    assert_eq!(g.held(), None);
    assert_eq!(layout_changes(&mut g), 1);
    // Its own dynamics are back.
    let body = body_of(&g, key);
    assert_eq!(body.gravity_scale(), 1.0);
    assert_eq!(body.linear_damping(), crate::canvas::LINEAR_DAMPING);
    assert_eq!(body.angular_damping(), crate::canvas::ANGULAR_DAMPING);
    run(&mut g, &IDLE, 240);
    assert!(canvas(&g, key).position.y < 0.2);
    assert!(!canvas(&g, key).hung);
}

#[test]
fn a_wedged_canvas_is_let_go_after_six_tenths_of_a_second() {
    let (mut g, key) = canvas_on_the_floor();
    g.frame(&CLICK, FIXED_DT);
    run(&mut g, &IDLE, 60);
    g.drain_events().for_each(drop);
    // The player is suddenly 13 m away: at 12 m/s the canvas cannot close
    // to within 1.4 m in 0.6 s.
    g.place_player(Vec3::new(0.0, EYE_Y, -5.0), 0.0, 0.0);
    run(&mut g, &IDLE, 30);
    assert_eq!(g.held(), Some(key));
    run(&mut g, &IDLE, 10);
    assert_eq!(g.held(), None);
    assert_eq!(layout_changes(&mut g), 1);
    assert_eq!(body_of(&g, key).gravity_scale(), 1.0);
}

#[test]
fn carrying_near_a_wall_previews_the_hang_and_a_click_hangs_it() {
    let (mut g, key) = canvas_before_the_south_wall();
    g.frame(&CLICK, FIXED_DT);
    assert_eq!(g.held(), Some(key));
    g.frame(&IDLE, FIXED_DT);

    // Placement mode: the ghost sits flush on the wall, facing the room.
    assert_eq!(g.hint(), Some(Hint::Hang));
    let ghost = g.scene().ghost.expect("a ghost previews the hang");
    // At the height the crosshair meets the wall: the eye's, looking level.
    let eye_y = g.scene().camera.position.y;
    assert!((eye_y - EYE_Y).abs() < 0.01);
    let expected = Vec3::new(0.0, eye_y, SOUTH_WALL_Z - (0.025 + WALL_OFFSET));
    assert!(
        ghost.position.distance(expected) < 2e-3,
        "{:?}",
        ghost.position
    );
    assert!((ghost.rotation * Vec3::Z).distance(Vec3::NEG_Z) < 1e-5);
    assert!((ghost.rotation * Vec3::Y).distance(Vec3::Y) < 1e-5);
    assert_eq!(ghost.size, Vec3::new(0.8, 1.0, 0.05));
    g.drain_events().for_each(drop);

    g.frame(&CLICK, FIXED_DT);
    assert_eq!(g.held(), None);
    assert_eq!(layout_changes(&mut g), 1);
    assert_eq!(g.scene().ghost, None);
    let c = canvas(&g, key);
    assert!(c.hung);
    // Drawn on the wall at once: no smear from mid-air.
    assert_eq!(c.position, ghost.position);
    assert_eq!(c.rotation, ghost.rotation);
    let body = body_of(&g, key);
    assert_eq!(body.body_type(), RigidBodyType::Fixed);
    assert_eq!(body.translation(), ghost.position);
    // Its dynamics are restored for a later take-down.
    assert_eq!(body.gravity_scale(), 1.0);
    assert_eq!(body.linear_damping(), crate::canvas::LINEAR_DAMPING);

    // It stays exactly put.
    run(&mut g, &IDLE, 120);
    assert_eq!(canvas(&g, key).position, ghost.position);
    assert_eq!(body_of(&g, key).translation(), ghost.position);
    assert_eq!(g.hint(), Some(Hint::TakeDownOrResize));
    assert_eq!(
        g.hint().map(Hint::text),
        Some("click to take down · scroll to resize")
    );
}

#[test]
fn a_hung_canvas_comes_down_into_carry_and_can_be_hung_again() {
    let (mut g, key) = canvas_before_the_south_wall();
    g.frame(&CLICK, FIXED_DT);
    g.frame(&IDLE, FIXED_DT);
    g.frame(&CLICK, FIXED_DT);
    run(&mut g, &IDLE, 30);
    let hung_at = canvas(&g, key).position;
    g.drain_events().for_each(drop);

    // Take down: straight into carry, a dynamic body again.
    g.frame(&CLICK, FIXED_DT);
    assert_eq!(g.held(), Some(key));
    assert!(!canvas(&g, key).hung);
    assert_eq!(body_of(&g, key).body_type(), RigidBodyType::Dynamic);
    assert_eq!(body_of(&g, key).gravity_scale(), 0.0);
    assert_eq!(layout_changes(&mut g), 1);
    run(&mut g, &IDLE, 60);
    assert!(canvas(&g, key).position.distance(hung_at) > 0.05);

    // Re-hang at the same spot.
    assert_eq!(g.hint(), Some(Hint::Hang));
    g.frame(&CLICK, FIXED_DT);
    assert!(canvas(&g, key).hung);
    // (The eye bobs by millimetres as the capsule rests, so the height does.)
    assert!(canvas(&g, key).position.distance(hung_at) < 0.01);
}

#[test]
fn floors_and_other_canvases_are_not_walls() {
    // Looking at the floor while carrying: no placement.
    let (mut g, _) = canvas_on_the_floor();
    g.frame(&CLICK, FIXED_DT);
    run(&mut g, &IDLE, 30);
    assert_eq!(g.hint(), Some(Hint::Drop));

    // A hung canvas in front of the wall is not itself a wall.
    let (mut g, first) = canvas_before_the_south_wall();
    g.frame(&CLICK, FIXED_DT);
    g.frame(&IDLE, FIXED_DT);
    g.frame(&CLICK, FIXED_DT);
    assert!(canvas(&g, first).hung);
    let second = g.spawn_canvas(
        picture("b.png", 2400, 3000),
        Vec3::new(0.0, EYE_Y, 8.8),
        facing_rotation(Vec3::NEG_Z),
        1.0,
        false,
    );
    g.frame(&IDLE, FIXED_DT);
    g.frame(&CLICK, FIXED_DT);
    assert_eq!(g.held(), Some(second));
    run(&mut g, &IDLE, 5);
    assert_eq!(g.hint(), Some(Hint::Drop));
    assert_eq!(g.scene().ghost, None);
}

#[test]
fn scrolling_resizes_a_hung_canvas_in_place() {
    let (mut g, key) = canvas_before_the_south_wall();
    g.frame(&CLICK, FIXED_DT);
    g.frame(&IDLE, FIXED_DT);
    g.frame(&CLICK, FIXED_DT);
    run(&mut g, &IDLE, 2);
    g.drain_events().for_each(drop);
    let wall_plane = SOUTH_WALL_Z - WALL_OFFSET;
    let back_face = |g: &Gallery| {
        let c = canvas(g, key);
        c.position.z + c.size().z / 2.0
    };
    assert!((back_face(&g) - wall_plane).abs() < 2e-3);
    let centre_before = canvas(&g, key).position;

    // One notch away from the user grows it by exp(0.15), about 1.16×.
    g.frame(&scroll(-100.0), FIXED_DT);
    let c = canvas(&g, key);
    let expected = (100.0 * SCALE_SENSITIVITY).exp();
    assert!((c.scale - expected).abs() < 1e-6);
    assert_eq!(layout_changes(&mut g), 1);
    // Aspect locked, centred, still flush: only the depth offset moved.
    let c = canvas(&g, key);
    assert!((c.size() - Vec3::new(0.8, 1.0, 0.05) * expected).length() < 1e-6);
    assert!((back_face(&g) - wall_plane).abs() < 2e-3);
    assert!((c.position.x - centre_before.x).abs() < 1e-6);
    assert!((c.position.y - centre_before.y).abs() < 1e-6);
    // The collider follows the visible size.
    let collider = body_of(&g, key).colliders()[0];
    let half = g.physics().world.colliders[collider]
        .shape()
        .as_cuboid()
        .expect("a cuboid")
        .half_extents;
    assert!((half - c.size() / 2.0).length() < 1e-6);

    // Clamped at both ends; a scroll past the clamp changes nothing.
    g.frame(&scroll(-1.0e6), FIXED_DT);
    assert_eq!(canvas(&g, key).scale, MAX_SCALE);
    g.drain_events().for_each(drop);
    g.frame(&scroll(-100.0), FIXED_DT);
    assert_eq!(layout_changes(&mut g), 0);
    assert!((back_face(&g) - wall_plane).abs() < 2e-3);
    g.frame(&scroll(1.0e6), FIXED_DT);
    assert_eq!(canvas(&g, key).scale, MIN_SCALE);
    assert!((back_face(&g) - wall_plane).abs() < 2e-3);
}

#[test]
fn a_resized_canvas_keeps_its_size_through_take_down_and_re_hang() {
    let (mut g, key) = canvas_before_the_south_wall();
    g.frame(&CLICK, FIXED_DT);
    g.frame(&IDLE, FIXED_DT);
    g.frame(&CLICK, FIXED_DT);
    run(&mut g, &IDLE, 2);
    g.frame(&scroll(200.0), FIXED_DT);
    let scale = canvas(&g, key).scale;
    assert!(scale < 1.0);

    g.frame(&CLICK, FIXED_DT);
    assert_eq!(g.held(), Some(key));
    run(&mut g, &IDLE, 20);
    let ghost = g.scene().ghost.expect("wall still in range");
    assert!((ghost.size - Vec3::new(0.8, 1.0, 0.05) * scale).length() < 1e-6);
    g.frame(&CLICK, FIXED_DT);
    let c = canvas(&g, key);
    assert!(c.hung && c.scale == scale);
    // Flush with the scaled depth.
    let back = c.position.z + c.size().z / 2.0;
    assert!((back - (SOUTH_WALL_Z - WALL_OFFSET)).abs() < 2e-3);
}

#[test]
fn loose_and_carried_canvases_ignore_the_wheel() {
    let (mut g, key) = canvas_on_the_floor();
    g.frame(&scroll(-300.0), FIXED_DT);
    assert_eq!(canvas(&g, key).scale, 1.0);
    g.frame(&CLICK, FIXED_DT);
    g.frame(&scroll(-300.0), FIXED_DT);
    assert_eq!(canvas(&g, key).scale, 1.0);
}

#[test]
fn the_player_walks_through_loose_art_but_not_hung_art() {
    let forward = Input {
        move_forward: 1.0,
        captured: false,
        ..IDLE
    };
    // A canvas standing across the path, 2 m north of the spawn.
    let across = |hung: bool| {
        let mut g = Gallery::empty();
        g.spawn_canvas(
            picture("a.png", 2400, 3000),
            Vec3::new(0.0, 0.52, 6.0),
            facing_rotation(Vec3::Z),
            1.0,
            hung,
        );
        run(&mut g, &Input::default(), 30);
        run(&mut g, &forward, 90);
        g.player().translation(g.physics()).z
    };
    // Loose: 1.5 s at 5 m/s from z = 8 carries the player well past it.
    assert!(
        across(false) < 1.0,
        "blocked by loose art at z = {}",
        across(false)
    );
    // Hung (Fixed): solid. Stopped a capsule radius before its front face.
    let stopped = across(true);
    assert!(stopped > 6.3 && stopped < 6.4, "z = {stopped}");
}

#[test]
fn removing_the_carried_picture_tears_the_carry_down() {
    let source = Arc::new(MemorySource::with(1));
    let mut g = Gallery::new(
        Arc::clone(&source) as Arc<dyn PictureSource>,
        Box::new(MemoryStore::default()),
        2,
    );
    run(&mut g, &IDLE, 240);
    // Stand over the settled canvas and look straight down at it.
    let at = g.canvases()[0].position;
    g.place_player(
        Vec3::new(at.x, EYE_Y, at.z + 0.01),
        0.0,
        -std::f32::consts::FRAC_PI_2,
    );
    run(&mut g, &IDLE, 5);
    assert_eq!(g.hint(), Some(Hint::PickUp));
    g.frame(&CLICK, FIXED_DT);
    assert!(g.held().is_some());
    g.drain_events().for_each(drop);

    source.push(PictureChange::Removed(PictureId::new("p000.png")));
    g.frame(&IDLE, FIXED_DT);
    assert_eq!(g.held(), None);
    assert_eq!(g.scene().canvases.len(), 0);
    assert_eq!(g.scene().ghost, None);
    assert_eq!(g.hint(), None);
    // A click afterwards finds nothing and does nothing.
    g.frame(&CLICK, FIXED_DT);
    assert_eq!(g.held(), None);
}

#[test]
fn moving_canvases_are_drawn_between_physics_states() {
    let mut g = Gallery::empty();
    let key = g.spawn_canvas(
        picture("a.png", 2400, 3000),
        Vec3::new(3.0, 4.0, 3.0),
        Quat::IDENTITY,
        1.0,
        false,
    );
    run(&mut g, &Input::default(), 20);
    // After whole steps the drawn pose is (almost) one step behind the body.
    let one_behind = canvas(&g, key).position.y;
    let current = body_of(&g, key).translation().y;
    assert!(one_behind > current, "falling: the drawn pose trails");
    // Half a step later, with no new physics step, it is drawn half way.
    g.frame(&Input::default(), FIXED_DT * 0.5);
    assert_eq!(g.stats().substeps, 0);
    let drawn = canvas(&g, key).position.y;
    let midway = (one_behind + current) / 2.0;
    assert!(
        (drawn - midway).abs() < (one_behind - current) * 0.05,
        "{drawn} vs {midway}"
    );
}
