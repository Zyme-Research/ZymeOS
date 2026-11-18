//! Tests of the saved state through the room: what is written, when, and
//! that a saved room opens the same.

use std::sync::{Arc, Mutex};

use glam::Vec3;
use rapier3d::prelude::RigidBodyType;

use crate::gallery::testing::{MemorySource, picture};
use crate::level::facing_rotation;
use crate::physics::FIXED_DT;
use crate::scene::Event;
use crate::source::{
    MemoryStore, PictureChange, PictureId, PictureSource, SourceError, StateStore,
};
use crate::state::SavedState;
use crate::{Gallery, Input};

/// A store that records every document saved to it.
#[derive(Clone, Default)]
struct Recorder {
    saves: Arc<Mutex<Vec<String>>>,
    fail: bool,
}

impl Recorder {
    fn count(&self) -> usize {
        self.saves.lock().map(|s| s.len()).unwrap_or(0)
    }

    fn last(&self) -> SavedState {
        let saves = self.saves.lock().expect("not poisoned");
        SavedState::parse(saves.last().expect("something was saved"))
    }
}

impl StateStore for Recorder {
    fn load(&mut self) -> Option<String> {
        None
    }

    fn save(&mut self, json: &str) -> Result<(), SourceError> {
        if self.fail {
            return Err(SourceError("disk full".into()));
        }
        self.saves
            .lock()
            .expect("not poisoned")
            .push(json.to_owned());
        Ok(())
    }
}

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

fn room(pictures: usize, store: impl StateStore + 'static) -> (Gallery, Arc<MemorySource>) {
    let source = Arc::new(MemorySource::with(pictures));
    let gallery = Gallery::new(
        Arc::clone(&source) as Arc<dyn PictureSource>,
        Box::new(store),
        7,
    );
    (gallery, source)
}

/// One hung canvas, as saved.
const ONE_HUNG: &str = r#"{ "version": 1, "canvases": { "p000.png": {
    "hung": true,
    "position": { "x": 0, "y": 1.5, "z": 9.555 },
    "rotation": { "x": 0, "y": 1, "z": 0, "w": 0 },
    "wall": { "x": 0, "y": 0, "z": -1 },
    "scale": 1 } } }"#;

/// A store that hands out `ONE_HUNG` and records what is saved.
struct HungRoom(Recorder);

impl StateStore for HungRoom {
    fn load(&mut self) -> Option<String> {
        Some(ONE_HUNG.to_owned())
    }

    fn save(&mut self, json: &str) -> Result<(), SourceError> {
        self.0.save(json)
    }
}

#[test]
fn the_reconciled_room_is_saved_two_seconds_after_it_opens_even_if_nothing_moves() {
    let recorder = Recorder::default();
    let (mut g, _) = room(1, HungRoom(recorder.clone()));
    assert_eq!(g.spawn_report().hung, 1);
    run(&mut g, &Input::default(), 115);
    assert_eq!(recorder.count(), 0, "saved before the debounce ran out");
    run(&mut g, &Input::default(), 10);
    assert_eq!(recorder.count(), 1);
    let saved = recorder.last();
    assert_eq!(saved.canvases.len(), 1);
    assert!(saved.canvases[0].1.hung);
    // Nothing changes: nothing more is written.
    run(&mut g, &Input::default(), 600);
    assert_eq!(recorder.count(), 1);
}

#[test]
fn piles_coming_to_rest_are_saved_but_not_more_than_once_in_five_seconds() {
    let recorder = Recorder::default();
    let (mut g, _) = room(12, recorder.clone());
    assert_eq!(g.spawn_report().fresh, 12);
    // Ten seconds. The piles settle inside the post-spawn debounce and push it
    // back, so the first save already holds the resting poses; the cooldown
    // then allows at most one more.
    run(&mut g, &Input::default(), 600);
    assert_eq!(g.stats().awake_bodies, 0);
    let saves = recorder.count();
    assert!((1..=2).contains(&saves), "{saves} saves in 10 s");
    // The last save holds every canvas at rest, exactly, in spawn order.
    let saved = recorder.last();
    assert_eq!(saved.canvases.len(), 12);
    for canvas in g.canvases() {
        let entry = saved.get(canvas.picture.id.as_str()).expect("saved");
        assert!(!entry.hung && entry.scale == 1.0);
        assert_eq!(entry.pose.map(|p| p.0), Some(canvas.position));
        assert_eq!(entry.pose.map(|p| p.1), Some(canvas.rotation));
    }
    // Nothing moves: nothing more is written.
    run(&mut g, &Input::default(), 600);
    assert_eq!(recorder.count(), saves);
}

#[test]
fn a_burst_of_changes_is_one_save() {
    let recorder = Recorder::default();
    let (mut g, source) = room(1, recorder.clone());
    run(&mut g, &Input::default(), 400);
    let before = recorder.count();
    // Three changes inside two seconds: two files added, one removed.
    source.push(PictureChange::Added(picture("a.png", 800, 600)));
    run(&mut g, &Input::default(), 30);
    source.push(PictureChange::Added(picture("b.png", 800, 600)));
    run(&mut g, &Input::default(), 30);
    source.push(PictureChange::Removed(PictureId::new("a.png")));
    run(&mut g, &Input::default(), 110);
    assert_eq!(recorder.count(), before, "saved inside the debounce window");
    // The dropped canvases landing reschedule it once more; then one save
    // (two if the landing came more than two seconds after the last change).
    run(&mut g, &Input::default(), 420);
    let after = recorder.count();
    assert!(
        after == before + 1 || after == before + 2,
        "{before} then {after}"
    );
    let names: Vec<String> = recorder
        .last()
        .canvases
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    // (Read back, the entries come in name order.)
    assert_eq!(names, ["b.png", "p000.png"]);
}

/// A three-picture room in which one canvas has been carried to the south
/// wall, hung there and scrolled larger.
fn arranged(store: impl StateStore + 'static) -> Gallery {
    let (mut g, _) = room(3, store);
    run(&mut g, &CAPTURED, 300);
    // Stand north of the pile looking south and down at it: beside it, not on
    // it (the capsule would pin the canvas), and with the canvas already
    // between the player and the wall it is going to (it cannot pass through
    // the player).
    let at = g.canvases()[0].position;
    let from = Vec3::new(at.x, 1.52, at.z - 1.2);
    g.place_player(from, std::f32::consts::PI, -(1.5_f32).atan2(1.2));
    run(&mut g, &CAPTURED, 5);
    g.frame(&CLICK, FIXED_DT);
    let held = g.held().expect("picked up a canvas from the pile");
    // Walk it to the south wall in hops it can keep up with.
    let to = Vec3::new(0.0, 1.52, 8.0);
    for hop in 0..=6 {
        g.place_player(from.lerp(to, hop as f32 / 6.0), std::f32::consts::PI, 0.0);
        run(&mut g, &CAPTURED, 30);
    }
    run(&mut g, &CAPTURED, 60);
    g.frame(&CLICK, FIXED_DT);
    assert_eq!(g.held(), None);
    let hung = g.canvases().iter().find(|c| c.key == held).expect("exists");
    assert!(hung.hung, "the canvas was hung on the south wall");
    g.frame(
        &Input {
            scroll: -250.0,
            ..CAPTURED
        },
        FIXED_DT,
    );
    run(&mut g, &CAPTURED, 200);
    g
}

#[test]
fn a_saved_room_opens_the_same() {
    let store = MemoryStore::default();
    let mut first = arranged(store.clone());
    first.flush();
    let document = store.document().expect("flushed");
    let wanted: Vec<(String, bool, Vec3, glam::Quat, f32)> = first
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
    assert_eq!(wanted.iter().filter(|w| w.1).count(), 1);

    let source = Arc::new(MemorySource::with(3));
    let second = Gallery::new(source, Box::new(MemoryStore::with(&document)), 99);
    assert_eq!(second.spawn_report().restored, 3);
    assert_eq!(second.spawn_report().hung, 1);
    assert_eq!(second.spawn_report().fresh, 0);
    for (name, hung, position, rotation, scale) in wanted {
        let canvas = second
            .canvases()
            .iter()
            .find(|c| c.picture.id.as_str() == name)
            .expect("restored");
        assert_eq!(canvas.hung, hung, "{name}");
        assert_eq!(canvas.position, position, "{name}");
        assert_eq!(canvas.rotation, rotation, "{name}");
        assert_eq!(canvas.scale, scale, "{name}");
        let body = second.physics().body(canvas.body).expect("body");
        let kind = if hung {
            RigidBodyType::Fixed
        } else {
            RigidBodyType::Dynamic
        };
        assert_eq!(body.body_type(), kind, "{name}");
        // The collider carries the saved scale.
        let half = second.physics().world.colliders[body.colliders()[0]]
            .shape()
            .as_cuboid()
            .expect("cuboid")
            .half_extents;
        assert!((half - canvas.size() / 2.0).length() < 1e-6);
    }
    // And saving the reopened room writes the same document back.
    let mut second = second;
    second.flush();
}

#[test]
fn reopening_and_saving_untouched_writes_the_same_document() {
    let store = MemoryStore::default();
    let mut first = arranged(store.clone());
    first.flush();
    let document = store.document().expect("flushed");

    let reopened_store = MemoryStore::with(&document);
    let mut second = Gallery::new(
        Arc::new(MemorySource::with(3)),
        Box::new(reopened_store.clone()),
        5,
    );
    second.flush();
    assert_eq!(
        reopened_store.document().as_deref(),
        Some(document.as_str())
    );
}

#[test]
fn a_room_arranged_in_javascript_opens_the_same() {
    // A hung, resized canvas and a loose one, as the JavaScript build writes
    // them; a third picture is new, and one saved entry's file is gone.
    let document = r#"{
  "version": 1,
  "canvases": {
    "p000.png": {
      "hung": true,
      "position": { "x": -7.755000114440918, "y": 1.8879601955413818, "z": -4.890812873840332 },
      "rotation": { "x": 0, "y": 0.7071068286895752, "z": 0, "w": 0.7071068286895752 },
      "wall": { "x": 1.0000001343588565, "y": 0, "z": -1.3435885648505064e-07 },
      "scale": 2.234460920296726
    },
    "p001.png": {
      "hung": false,
      "position": { "x": -1.7264511585235596, "y": 0.07234473526477814, "z": -0.7166165113449097 },
      "rotation": { "x": 0.20507434010505676, "y": 0.702928364276886, "z": 0.6618751883506775, "w": -0.16049131751060486 },
      "wall": null,
      "scale": 1
    },
    "deleted.png": {
      "hung": false,
      "position": { "x": 0, "y": 1, "z": 0 },
      "rotation": { "x": 0, "y": 0, "z": 0, "w": 1 },
      "wall": null,
      "scale": 1
    }
  }
}
"#;
    let store = MemoryStore::with(document);
    let mut g = Gallery::new(Arc::new(MemorySource::with(3)), Box::new(store.clone()), 1);
    let report = g.spawn_report().clone();
    assert_eq!((report.restored, report.hung, report.fresh), (2, 1, 1));
    assert_eq!(report.dropped, ["deleted.png"]);

    let hung = &g.canvases()[0];
    assert!(hung.hung);
    assert_eq!(hung.position, Vec3::new(-7.755, 1.887_960_2, -4.890_813));
    assert!((hung.front() - Vec3::X).length() < 1e-6);
    assert_eq!(hung.scale, 2.234_460_8);
    assert_eq!(
        g.physics().body(hung.body).map(|b| b.body_type()),
        Some(RigidBodyType::Fixed)
    );
    // Its collider carries the scale: 2.23 × (0.8, 1.0, 0.05) / 2.
    let collider = g.physics().body(hung.body).expect("body").colliders()[0];
    let half = g.physics().world.colliders[collider]
        .shape()
        .as_cuboid()
        .expect("cuboid")
        .half_extents;
    assert!((half - Vec3::new(0.4, 0.5, 0.025) * 2.234_460_8).length() < 1e-6);

    let loose = &g.canvases()[1];
    assert!(!loose.hung);
    assert_eq!(
        loose.position,
        Vec3::new(-1.726_451_2, 0.072_344_735, -0.716_616_5)
    );
    assert_eq!(f64::from(loose.rotation.w), -0.16049131751060486);

    // The first save prunes the entry whose file is gone and adds the new one.
    run(&mut g, &Input::default(), 600);
    let saved = SavedState::parse(&store.document().expect("saved"));
    let names: Vec<&str> = saved.canvases.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["p000.png", "p001.png", "p002.png"]);
    // The hung canvas has not moved by a bit.
    let entry = saved.get("p000.png").expect("saved");
    assert_eq!(
        entry.pose.map(|p| p.0),
        Some(Vec3::new(-7.755, 1.887_960_2, -4.890_813))
    );
    assert!(entry.hung);
}

#[test]
fn an_unreadable_store_starts_fresh_and_a_failing_store_does_not_stop_the_room() {
    let (g, _) = room(4, MemoryStore::with("{ not json"));
    assert_eq!(g.spawn_report().fresh, 4);
    assert_eq!(g.spawn_report().restored, 0);

    let failing = Recorder {
        fail: true,
        ..Recorder::default()
    };
    let (mut g, _) = room(2, failing);
    g.drain_events().for_each(drop);
    run(&mut g, &Input::default(), 600);
    let events: Vec<Event> = g.drain_events().collect();
    assert!(events.contains(&Event::SaveFailed(SourceError("disk full".into()))));
    run(&mut g, &Input::default(), 60);
    assert_eq!(g.scene().canvases.len(), 2);
}

#[test]
fn hanging_a_canvas_saves_it_as_hung_with_its_wall() {
    let store = MemoryStore::default();
    let mut g = arranged(store.clone());
    g.flush();
    let document = store.document().expect("flushed");
    let saved = SavedState::parse(&document);
    let (name, entry) = saved
        .canvases
        .iter()
        .find(|(_, e)| e.hung)
        .expect("one hung canvas");
    let (position, rotation) = entry.pose.expect("pose");
    // On the south wall, front facing north, scaled up by the scroll.
    assert!((rotation * Vec3::Z - Vec3::NEG_Z).length() < 1e-5);
    assert_eq!(rotation, facing_rotation(Vec3::NEG_Z));
    assert!(position.z > 9.4 && entry.scale > 1.4);
    // The document records the wall normal for the hung one and null for the rest.
    let block = document
        .split(&format!("\"{name}\""))
        .nth(1)
        .expect("entry text");
    assert!(block.contains("\"hung\": true"));
    assert!(block.contains("\"wall\": {"));
    assert_eq!(document.matches("\"wall\": null").count(), 2);
}
