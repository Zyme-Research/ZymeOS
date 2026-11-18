//! Tests of view-only mode: pictures hung by the host, no grab, no piles, and
//! the two events a game listens for.

use std::sync::Arc;

use glam::Vec3;
use rapier3d::prelude::RigidBodyType;

use crate::gallery::testing::{MemorySource, picture};
use crate::level::{HangPose, Level, facing_rotation};
use crate::physics::FIXED_DT;
use crate::scene::{Event, Hint, Tier};
use crate::source::{MemoryStore, PictureId};
use crate::view::{self, HungPicture, STAND_ENTER, STAND_LEAVE};
use crate::{Gallery, Input};

const EYE_Y: f32 = 1.52;
/// A picture's centre when hung on the south wall (inner face z = 9.6).
const ON_SOUTH_WALL_Z: f32 = 9.6 - 0.045;

const CAPTURED: Input = Input {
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
    ..CAPTURED
};

fn run(g: &mut Gallery, input: &Input, frames: u32) {
    for _ in 0..frames {
        g.frame(input, FIXED_DT);
    }
}

/// A picture on the south wall at `x`, facing north into the room.
fn on_south_wall(name: &str, x: f32) -> HungPicture {
    HungPicture {
        picture: picture(name, 2400, 3000),
        pose: HangPose {
            position: Vec3::new(x, 1.6, ON_SOUTH_WALL_Z),
            rotation: facing_rotation(Vec3::NEG_Z),
        },
        scale: 1.0,
    }
}

/// Two pictures on the south wall, 3 m apart; the player well back from both.
fn two_pictures() -> Gallery {
    let mut g = Gallery::view_only(vec![
        on_south_wall("left.png", 1.5),
        on_south_wall("right.png", -1.5),
    ]);
    g.place_player(Vec3::new(0.0, EYE_Y, 4.0), std::f32::consts::PI, 0.0);
    run(&mut g, &CAPTURED, 5);
    g.drain_events().for_each(drop);
    g
}

fn standing_events(g: &mut Gallery) -> Vec<Option<String>> {
    g.drain_events()
        .filter_map(|e| match e {
            Event::StandingInFront(id) => Some(id.map(|id| id.as_str().to_owned())),
            _ => None,
        })
        .collect()
}

#[test]
fn pictures_hang_where_the_host_put_them_and_nothing_piles() {
    let g = Gallery::view_only(vec![
        on_south_wall("a.png", 1.5),
        on_south_wall("b.png", -1.5),
    ]);
    assert!(g.is_view_only());
    assert_eq!(g.canvases().len(), 2);
    for (canvas, x) in g.canvases().iter().zip([1.5, -1.5]) {
        assert!(canvas.hung);
        assert_eq!(canvas.position, Vec3::new(x, 1.6, ON_SOUTH_WALL_Z));
        assert_eq!(
            g.physics().body(canvas.body).map(|b| b.body_type()),
            Some(RigidBodyType::Fixed)
        );
    }
    // The host is told about each canvas so it can load textures.
    let mut g = g;
    let added = g
        .drain_events()
        .filter(|e| matches!(e, Event::PictureAdded { .. }))
        .count();
    assert_eq!(added, 2);
    // Nothing moves, ever.
    run(&mut g, &Input::default(), 120);
    assert_eq!(g.stats().awake_bodies, 0);
    assert_eq!(
        g.canvases()[0].position,
        Vec3::new(1.5, 1.6, ON_SOUTH_WALL_Z)
    );
}

#[test]
fn clicking_a_picture_activates_it_and_does_not_pick_it_up() {
    let mut g = two_pictures();
    // Stand 1.5 m before the left picture and look at it.
    g.place_player(Vec3::new(1.5, EYE_Y, 8.0), std::f32::consts::PI, 0.0);
    run(&mut g, &CAPTURED, 3);
    assert_eq!(g.hint(), Some(Hint::Activate));
    assert_eq!(g.hint().map(Hint::text), Some("click to view"));
    g.drain_events().for_each(drop);

    g.frame(&CLICK, FIXED_DT);
    // (Texture-streaming events for the two pictures arrive alongside.)
    let activated = |g: &mut Gallery| -> Vec<Event> {
        g.drain_events()
            .filter(|e| matches!(e, Event::Activated(_) | Event::StandingInFront(_)))
            .collect()
    };
    assert_eq!(
        activated(&mut g),
        [Event::Activated(PictureId::new("left.png"))]
    );
    // Still on the wall, untouched; a second click activates again.
    assert_eq!(g.held(), None);
    assert!(g.canvases()[0].hung);
    assert_eq!(
        g.canvases()[0].position,
        Vec3::new(1.5, 1.6, ON_SOUTH_WALL_Z)
    );
    g.frame(&CLICK, FIXED_DT);
    assert_eq!(
        activated(&mut g),
        [Event::Activated(PictureId::new("left.png"))]
    );

    // The wheel does not resize it, and nothing is ever reported as a layout
    // change or saved.
    g.frame(
        &Input {
            scroll: -300.0,
            ..CAPTURED
        },
        FIXED_DT,
    );
    run(&mut g, &CAPTURED, 300);
    assert_eq!(g.canvases()[0].scale, 1.0);
    assert!(g.drain_events().all(|e| e != Event::LayoutChanged));
}

#[test]
fn a_click_on_nothing_or_without_capture_activates_nothing() {
    let mut g = two_pictures();
    // Between the two pictures, facing bare wall.
    g.place_player(Vec3::new(0.0, EYE_Y, 8.0), std::f32::consts::PI, 0.0);
    run(&mut g, &CAPTURED, 3);
    assert_eq!(g.hint(), None);
    g.drain_events().for_each(drop);
    g.frame(&CLICK, FIXED_DT);
    assert!(g.drain_events().all(|e| !matches!(e, Event::Activated(_))));

    // In front of a picture, but the pointer is not captured.
    g.place_player(Vec3::new(1.5, EYE_Y, 8.0), std::f32::consts::PI, 0.0);
    run(&mut g, &Input::default(), 3);
    g.drain_events().for_each(drop);
    g.frame(
        &Input {
            captured: false,
            ..CLICK
        },
        FIXED_DT,
    );
    assert!(g.drain_events().all(|e| !matches!(e, Event::Activated(_))));
    assert_eq!(g.hint(), None);

    // Too far to reach: 4 m back.
    g.place_player(Vec3::new(1.5, EYE_Y, 5.5), std::f32::consts::PI, 0.0);
    run(&mut g, &CAPTURED, 3);
    g.drain_events().for_each(drop);
    g.frame(&CLICK, FIXED_DT);
    assert!(g.drain_events().all(|e| !matches!(e, Event::Activated(_))));
}

#[test]
fn walking_up_to_a_picture_raises_standing_once_and_walking_away_clears_it() {
    let mut g = two_pictures();
    assert_eq!(g.standing_in_front(), None);
    // Start 5.5 m in front of the left picture and walk straight at it.
    g.place_player(Vec3::new(1.5, EYE_Y, 4.0), std::f32::consts::PI, 0.0);
    let forward = Input {
        move_forward: 1.0,
        ..CAPTURED
    };
    let mut events = Vec::new();
    let mut entered_at = None;
    for _ in 0..90 {
        g.frame(&forward, FIXED_DT);
        let new = standing_events(&mut g);
        if !new.is_empty() && entered_at.is_none() {
            entered_at = Some(ON_SOUTH_WALL_Z - g.player().translation(g.physics()).z);
        }
        events.extend(new);
    }
    // Exactly one event, raised as the player came within 2.5 m.
    assert_eq!(events, [Some("left.png".to_owned())]);
    let entered_at = entered_at.expect("entered");
    assert!(
        entered_at <= STAND_ENTER && entered_at > STAND_ENTER - 0.1,
        "entered at {entered_at}"
    );
    assert_eq!(
        g.standing_in_front().map(PictureId::as_str),
        Some("left.png")
    );

    // Standing still, or shuffling, raises nothing more.
    run(&mut g, &CAPTURED, 120);
    assert_eq!(standing_events(&mut g), []);

    // Walking backwards: it clears once, past 3 m.
    let back = Input {
        move_forward: -1.0,
        ..CAPTURED
    };
    let mut left_at = None;
    for _ in 0..90 {
        g.frame(&back, FIXED_DT);
        if standing_events(&mut g) == [None] && left_at.is_none() {
            left_at = Some(ON_SOUTH_WALL_Z - g.player().translation(g.physics()).z);
        }
    }
    let left_at = left_at.expect("left");
    assert!(
        left_at > STAND_LEAVE && left_at < STAND_LEAVE + 0.1,
        "left at {left_at}"
    );
    assert_eq!(g.standing_in_front(), None);
}

#[test]
fn standing_does_not_chatter_in_the_dead_band_or_need_the_pointer() {
    let mut g = two_pictures();
    // 2.75 m out: inside the leave distance, outside the enter distance.
    g.place_player(Vec3::new(1.5, EYE_Y, ON_SOUTH_WALL_Z - 2.75), 0.0, 0.0);
    run(&mut g, &Input::default(), 60);
    assert_eq!(standing_events(&mut g), []);
    // Step in to 2.3 m, back out to 2.75 m: one event, and it holds. The
    // pointer is not captured and the player faces away; standing is where
    // you are, not where you look.
    g.place_player(Vec3::new(1.5, EYE_Y, ON_SOUTH_WALL_Z - 2.3), 0.0, 0.0);
    run(&mut g, &Input::default(), 10);
    g.place_player(Vec3::new(1.5, EYE_Y, ON_SOUTH_WALL_Z - 2.75), 0.0, 0.0);
    run(&mut g, &Input::default(), 60);
    assert_eq!(standing_events(&mut g), [Some("left.png".to_owned())]);
    assert_eq!(
        g.standing_in_front().map(PictureId::as_str),
        Some("left.png")
    );
}

#[test]
fn the_nearer_picture_wins_and_a_switch_needs_a_margin() {
    let mut g = two_pictures();
    // 2 m out, nearer the left picture (x = 1.5) than the right (x = -1.5).
    g.place_player(
        Vec3::new(0.6, EYE_Y, ON_SOUTH_WALL_Z - 2.0),
        std::f32::consts::PI,
        0.0,
    );
    run(&mut g, &CAPTURED, 5);
    assert_eq!(standing_events(&mut g), [Some("left.png".to_owned())]);
    // Just past the midpoint the right one is nearer, but not by the margin.
    g.place_player(
        Vec3::new(-0.1, EYE_Y, ON_SOUTH_WALL_Z - 2.0),
        std::f32::consts::PI,
        0.0,
    );
    run(&mut g, &CAPTURED, 5);
    assert_eq!(standing_events(&mut g), []);
    // Well over: it switches, once, straight from one to the other.
    g.place_player(
        Vec3::new(-0.9, EYE_Y, ON_SOUTH_WALL_Z - 2.0),
        std::f32::consts::PI,
        0.0,
    );
    run(&mut g, &CAPTURED, 5);
    assert_eq!(standing_events(&mut g), [Some("right.png".to_owned())]);
}

#[test]
fn beside_or_behind_a_picture_is_not_in_front_of_it() {
    // A picture on the east face of the fin at x = 10 (z from -1 to 5).
    let fin_east = HungPicture {
        picture: picture("fin.png", 2400, 3000),
        pose: HangPose {
            position: Vec3::new(10.2 + 0.045, 1.6, 2.0),
            rotation: facing_rotation(Vec3::X),
        },
        scale: 1.0,
    };
    let mut g = Gallery::view_only(vec![fin_east]);
    // 1 m away on the west side of the fin: close, but behind the wall.
    g.place_player(Vec3::new(9.0, EYE_Y, 2.0), 0.0, 0.0);
    run(&mut g, &CAPTURED, 10);
    assert_eq!(g.standing_in_front(), None);
    // On the east side but far off to the side, nearly edge-on (about 72°).
    g.place_player(Vec3::new(10.9, EYE_Y, 4.0), 0.0, 0.0);
    run(&mut g, &CAPTURED, 10);
    assert_eq!(g.standing_in_front(), None);
    // Squarely before it.
    g.place_player(Vec3::new(12.0, EYE_Y, 2.2), 0.0, 0.0);
    run(&mut g, &CAPTURED, 10);
    assert_eq!(
        g.standing_in_front().map(PictureId::as_str),
        Some("fin.png")
    );
}

#[test]
fn the_host_can_hang_and_take_away_pictures_while_the_room_runs() {
    let mut g = two_pictures();
    g.place_player(Vec3::new(1.5, EYE_Y, 8.0), std::f32::consts::PI, 0.0);
    run(&mut g, &CAPTURED, 5);
    assert_eq!(standing_events(&mut g), [Some("left.png".to_owned())]);

    // A duplicate id is refused; a new one hangs.
    assert_eq!(g.hang(on_south_wall("left.png", 4.5)), None);
    let key = g.hang(on_south_wall("third.png", 4.5)).expect("hung");
    assert_eq!(g.canvases().len(), 3);
    let added: Vec<Event> = g.drain_events().collect();
    assert!(matches!(&added[..], [Event::PictureAdded { key: k, .. }] if *k == key));

    // Taking away the picture the player stands before clears the standing.
    assert!(g.take_away(&PictureId::new("left.png")));
    assert!(!g.take_away(&PictureId::new("left.png")));
    let events: Vec<Event> = g.drain_events().collect();
    assert!(events.contains(&Event::StandingInFront(None)));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::PictureRemoved { id, .. } if id.as_str() == "left.png"
    )));
    assert_eq!(g.standing_in_front(), None);
    run(&mut g, &CAPTURED, 5);
    assert_eq!(g.hint(), None);
}

#[test]
fn an_arranging_room_refuses_view_only_calls_and_raises_neither_event() {
    let mut g = Gallery::new(
        Arc::new(MemorySource::with(8)),
        Box::new(MemoryStore::default()),
        3,
    );
    assert!(!g.is_view_only());
    assert_eq!(g.hang(on_south_wall("x.png", 0.0)), None);
    assert!(!g.take_away(&PictureId::new("p000.png")));
    // Walk through the piles clicking all the way.
    let walk = Input {
        move_forward: 1.0,
        ..CLICK
    };
    for _ in 0..300 {
        g.frame(&walk, FIXED_DT);
        for event in g.drain_events() {
            assert!(!matches!(
                event,
                Event::StandingInFront(_) | Event::Activated(_)
            ));
        }
    }
    assert_eq!(g.standing_in_front(), None);
}

#[test]
fn hang_in_slots_fills_the_walls_and_streams_like_any_room() {
    let level = Level::compile();
    let pictures = (0..200)
        .map(|i| picture(&format!("g{i:03}.jpg"), 1600, 1000))
        .collect();
    let hung = view::hang_in_slots(&level, pictures);
    assert_eq!(hung.len(), 200);
    // The first row is at eye level.
    assert!((hung[0].pose.position.y - 1.6).abs() < 1e-6);
    let mut g = Gallery::view_only(hung);
    assert_eq!(g.canvases().len(), 200);
    assert!(g.canvases().iter().all(|c| c.hung));

    // More pictures than slots: the rest are left out.
    let many = (0..400)
        .map(|i| picture(&format!("m{i}.jpg"), 100, 100))
        .collect();
    assert_eq!(view::hang_in_slots(&level, many).len(), 324);

    // Texture streaming runs as in any room.
    g.drain_events().for_each(drop);
    let mut loads = 0;
    for _ in 0..120 {
        g.frame(&Input::default(), FIXED_DT);
        let events: Vec<Event> = g.drain_events().collect();
        for event in events {
            if let Event::LoadFull(key) = event {
                loads += 1;
                g.full_decoded(key, true);
            }
        }
    }
    assert!(loads > 0);
    assert!(g.scene().canvases.iter().any(|c| c.tier == Tier::Full));
}
