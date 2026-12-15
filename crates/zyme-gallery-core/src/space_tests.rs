//! Tests of the two spaces through the room ([532]): each keeps its own
//! hanging across a switch and a restart, a picture that leaves the folder
//! leaves a gap in every space it hung in, and one that arrives lands in the
//! piles.

use std::sync::Arc;

use glam::{Quat, Vec3};

use crate::gallery::testing::{MemorySource, picture};
use crate::level::{Space, facing_rotation};
use crate::physics::FIXED_DT;
use crate::scene::Event;
use crate::source::{MemoryStore, PictureChange, PictureId, PictureSource};
use crate::state::{SavedSpaces, SavedState};
use crate::{Gallery, Input};

/// p000 hung on the room's south wall, p001 on the hall's north wall and
/// p002 on the hall's divider; the room shown.
const BOTH: &str = r#"{
  "version": 1,
  "canvases": {
    "p000.png": {
      "hung": true,
      "position": { "x": 0, "y": 1.5, "z": 9.555 },
      "rotation": { "x": 0, "y": 1, "z": 0, "w": 0 },
      "scale": 1
    }
  },
  "spaces": {
    "hall": {
      "canvases": {
        "p001.png": {
          "hung": true,
          "position": { "x": -6, "y": 1.6, "z": -9.555 },
          "rotation": { "x": 0, "y": 0, "z": 0, "w": 1 },
          "scale": 1.25
        },
        "p002.png": {
          "hung": true,
          "position": { "x": 2, "y": 1.6, "z": 3.245 },
          "rotation": { "x": 0, "y": 0, "z": 0, "w": 1 },
          "scale": 1
        }
      }
    }
  }
}"#;

fn run(g: &mut Gallery, frames: u32) {
    for _ in 0..frames {
        g.frame(&Input::default(), FIXED_DT);
    }
}

/// Every canvas as `(name, hung, position, rotation, scale)`, by name.
fn poses(g: &Gallery) -> Vec<(String, bool, Vec3, Quat, f32)> {
    let mut all: Vec<_> = g
        .canvases()
        .iter()
        .map(|c| {
            (
                c.picture.id.as_str().to_owned(),
                c.hung,
                c.position,
                c.rotation,
                c.scale,
            )
        })
        .collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

fn names(g: &Gallery) -> Vec<String> {
    poses(g).into_iter().map(|p| p.0).collect()
}

fn hung(g: &Gallery) -> Vec<String> {
    poses(g).into_iter().filter(|p| p.1).map(|p| p.0).collect()
}

fn open(pictures: usize, store: &MemoryStore) -> (Gallery, Arc<MemorySource>) {
    let source = Arc::new(MemorySource::with(pictures));
    let g = Gallery::new(
        Arc::clone(&source) as Arc<dyn PictureSource>,
        Box::new(store.clone()),
        3,
    );
    (g, source)
}

#[test]
fn a_document_without_spaces_opens_the_room() {
    let store = MemoryStore::default();
    let (g, _) = open(2, &store);
    assert_eq!(g.space(), Space::Room);
    assert_eq!(g.level().space(), Space::Room);
}

#[test]
fn switching_spaces_keeps_each_hanging() {
    let store = MemoryStore::with(BOTH);
    let (mut g, _) = open(4, &store);
    assert_eq!(g.space(), Space::Room);
    assert_eq!(hung(&g), ["p000.png"]);
    run(&mut g, 300);
    let room = poses(&g);
    g.drain_events().for_each(drop);

    // To the hall: its own two hang where it left them, and the pictures it
    // has never held fall into its piles.
    assert!(g.switch_space(Space::Hall));
    assert!(!g.switch_space(Space::Hall), "already there");
    assert_eq!(g.space(), Space::Hall);
    let events: Vec<Event> = g.drain_events().collect();
    let removed = events
        .iter()
        .filter(|e| matches!(e, Event::PictureRemoved { .. }))
        .count();
    let added = events
        .iter()
        .filter(|e| matches!(e, Event::PictureAdded { .. }))
        .count();
    assert_eq!((removed, added), (4, 4));
    assert_eq!(hung(&g), ["p001.png", "p002.png"]);
    let p001 = &poses(&g)[1];
    assert_eq!(p001.2, Vec3::new(-6.0, 1.6, -9.555));
    assert_eq!(p001.4, 1.25);
    // The player starts by the west door.
    assert!(g.player().translation(g.physics()).x < -15.0);
    run(&mut g, 300);
    for (name, is_hung, position, _, _) in poses(&g) {
        if !is_hung {
            let room = g.level().room();
            assert!(
                position.x.abs() < room.width / 2.0 + 1.0,
                "{name} {position:?}"
            );
            assert!(
                position.z.abs() < room.depth / 2.0 + 1.0,
                "{name} {position:?}"
            );
            assert!(position.y > 0.0 && position.y < 1.2, "{name} {position:?}");
        }
    }
    let hall = poses(&g);

    // And back: the room exactly as it was, then the hall exactly as it was.
    assert!(g.switch_space(Space::Room));
    assert_eq!(poses(&g), room);
    assert!(g.switch_space(Space::Hall));
    assert_eq!(poses(&g), hall);
}

#[test]
fn a_switch_is_written_at_once_and_a_restart_opens_the_last_space() {
    let store = MemoryStore::with(BOTH);
    let (mut g, _) = open(3, &store);
    run(&mut g, 300);
    let room = poses(&g);
    assert!(g.switch_space(Space::Hall));
    let hall = poses(&g);
    // Written at the switch, before the debounce would have.
    let saved = SavedSpaces::parse(&store.document().expect("saved"));
    assert_eq!(saved.space, Space::Hall);
    drop(g);

    let (mut again, _) = open(3, &store);
    assert_eq!(again.space(), Space::Hall);
    assert_eq!(poses(&again), hall);
    assert_eq!(again.spawn_report().restored, 3);
    assert!(again.switch_space(Space::Room));
    assert_eq!(poses(&again), room);
    // The room's hanging stays where the JavaScript build reads it.
    let document = store.document().expect("saved");
    assert_eq!(SavedState::parse(&document).canvases.len(), 3);
    assert_eq!(SavedSpaces::parse(&document).space, Space::Room);
}

#[test]
fn a_picture_removed_from_the_folder_leaves_a_gap_in_every_space() {
    let store = MemoryStore::with(BOTH);
    let (mut g, source) = open(3, &store);
    run(&mut g, 300);
    let room = poses(&g);
    assert!(g.switch_space(Space::Hall));
    run(&mut g, 300);
    let hall = poses(&g);

    // p000 hangs in the room and lies in a hall pile; p001 hangs in the hall.
    source.push(PictureChange::Removed(PictureId::new("p000.png")));
    source.push(PictureChange::Removed(PictureId::new("p001.png")));
    g.frame(&Input::default(), FIXED_DT);
    let without = |all: &[(String, bool, Vec3, Quat, f32)]| {
        all.iter()
            .filter(|p| p.0 == "p002.png")
            .cloned()
            .collect::<Vec<_>>()
    };
    // Nothing else moved: p002 still hangs on the divider.
    assert_eq!(poses(&g), without(&hall));
    assert!(g.switch_space(Space::Room));
    assert_eq!(poses(&g), without(&room));
    assert_eq!(names(&g), ["p002.png"]);

    // Nor do they come back after a restart, in either space.
    g.flush();
    drop(g);
    let document = store.document().expect("saved");
    assert!(!document.contains("p000.png") && !document.contains("p001.png"));
    let source = Arc::new(MemorySource::default());
    source.push(PictureChange::Added(picture("p002.png", 2400, 3000)));
    let mut again = Gallery::new(source, Box::new(MemoryStore::with(&document)), 4);
    again.frame(&Input::default(), FIXED_DT);
    assert_eq!(names(&again), ["p002.png"]);
}

#[test]
fn a_picture_gone_while_closed_leaves_a_gap_in_the_space_not_shown() {
    // The folder lost p001 while Gallery was closed: the hall shows nothing
    // where it hung, and the rest of the hall is as it was.
    let source = Arc::new(MemorySource::default());
    let store = MemoryStore::with(BOTH);
    let mut g = Gallery::new(
        Arc::clone(&source) as Arc<dyn PictureSource>,
        Box::new(store.clone()),
        1,
    );
    for name in ["p000.png", "p002.png"] {
        source.push(PictureChange::Added(picture(name, 2400, 3000)));
    }
    g.frame(&Input::default(), FIXED_DT);
    assert!(g.switch_space(Space::Hall));
    assert_eq!(hung(&g), ["p002.png"]);
    assert_eq!(names(&g), ["p000.png", "p002.png"]);
    assert_eq!(poses(&g)[1].2, Vec3::new(2.0, 1.6, 3.245));
}

#[test]
fn pictures_that_arrive_in_another_space_land_in_the_piles() {
    let store = MemoryStore::with(BOTH);
    let (mut g, source) = open(3, &store);
    run(&mut g, 120);
    let room = poses(&g);
    assert!(g.switch_space(Space::Hall));
    source.push(PictureChange::Added(picture("new.jpg", 1000, 500)));
    g.frame(&Input::default(), FIXED_DT);
    assert!(names(&g).contains(&"new.jpg".to_owned()));

    assert!(g.switch_space(Space::Room));
    // Everything the room held is where it was; the newcomer is in a pile,
    // dropped loose inside the pile area.
    let now = poses(&g);
    assert_eq!(
        now.iter()
            .filter(|p| p.0 != "new.jpg")
            .cloned()
            .collect::<Vec<_>>(),
        room
    );
    let new = now.iter().find(|p| p.0 == "new.jpg").expect("arrived");
    assert!(!new.1, "loose, not hung");
    let area = g.level().room();
    assert!(new.2.x.abs() <= area.width / 2.0 && new.2.z.abs() <= area.depth / 2.0);
    run(&mut g, 300);
    let settled = poses(&g);
    let new = settled.iter().find(|p| p.0 == "new.jpg").expect("arrived");
    assert!(new.2.y < 0.3, "on the floor: {:?}", new.2);
}

#[test]
fn view_only_switches_to_an_empty_space_for_the_host_to_hang() {
    let level = crate::Level::of(Space::Room);
    let slots = crate::view::slots(&level);
    let hung = crate::HungPicture {
        picture: picture("a.png", 100, 100),
        pose: slots[0],
        scale: 1.0,
    };
    let mut g = Gallery::view_only(vec![hung]);
    g.drain_events().for_each(drop);
    assert!(g.switch_space(Space::Hall));
    assert!(g.canvases().is_empty());
    let hall = crate::view::slots(g.level());
    assert!(hall.len() > 100);
    let again = crate::HungPicture {
        picture: picture("a.png", 100, 100),
        pose: hall[0],
        scale: 1.0,
    };
    assert!(g.hang(again).is_some());
    // Facing out of the wall it hangs on.
    let front = g.canvases()[0].rotation * Vec3::Z;
    let normal = facing_rotation(front) * Vec3::Z;
    assert!((front - normal).length() < 1e-5);
}
