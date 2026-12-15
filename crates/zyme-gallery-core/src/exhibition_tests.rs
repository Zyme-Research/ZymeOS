//! Tests of exhibitions ([534]): a hanging made into a manifest and opened
//! again hangs the same in either space, with its description; the visit
//! can't be changed; and a manifest from anywhere is read strictly.

use std::sync::Arc;

use glam::{Quat, Vec3};

use crate::exhibition::{self, Exhibition, MAX_DESCRIPTION};
use crate::gallery::testing::MemorySource;
use crate::level::Space;
use crate::physics::FIXED_DT;
use crate::scene::Event;
use crate::source::{MemoryStore, PictureSource};
use crate::{Gallery, Input};

/// p000 hung in the room, p001 and p002 in the hall (p002 on the divider,
/// larger); p003 is loose in the hall's piles.
const HUNG: &str = r#"{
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
          "scale": 1.5
        }
      }
    }
  }
}"#;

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

fn run(g: &mut Gallery, input: &Input, frames: u32) {
    for _ in 0..frames {
        g.frame(input, FIXED_DT);
    }
}

/// The room with `HUNG`'s hangings, showing `space`, settled.
fn arranged(space: Space) -> Gallery {
    let source = Arc::new(MemorySource::with(4));
    let mut g = Gallery::new_in(
        source as Arc<dyn PictureSource>,
        Box::new(MemoryStore::with(HUNG)),
        5,
        Some(space),
    );
    run(&mut g, &Input::default(), 240);
    g
}

/// Every canvas as `(name, hung, position, rotation, scale, width, height)`.
fn canvases(g: &Gallery) -> Vec<(String, bool, Vec3, Quat, f32, u32, u32)> {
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
                c.picture.width,
                c.picture.height,
            )
        })
        .collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

fn hung_only(g: &Gallery) -> Vec<(String, bool, Vec3, Quat, f32, u32, u32)> {
    canvases(g).into_iter().filter(|c| c.1).collect()
}

fn same(
    a: &[(String, bool, Vec3, Quat, f32, u32, u32)],
    b: &[(String, bool, Vec3, Quat, f32, u32, u32)],
) {
    assert_eq!(a.len(), b.len(), "{a:?}\n{b:?}");
    for (a, b) in a.iter().zip(b) {
        assert_eq!((&a.0, a.1, a.4, a.5, a.6), (&b.0, b.1, b.4, b.5, b.6));
        assert!(a.2.distance(b.2) < 1e-5, "{} at {} and {}", a.0, a.2, b.2);
        assert!(
            a.3.angle_between(b.3) < 1e-4,
            "{} turned {} and {}",
            a.0,
            a.3,
            b.3
        );
    }
}

#[test]
fn a_hanging_saved_and_opened_hangs_the_same_in_both_spaces() {
    for (space, names) in [
        (Space::Room, vec!["p000.png"]),
        (Space::Hall, vec!["p001.png", "p002.png"]),
    ] {
        let home = arranged(space);
        let exhibition = Exhibition::of(&home, "  Ten from the summer\nby the sea  ");
        assert_eq!(exhibition.space, space);
        assert_eq!(exhibition.description, "Ten from the summer\nby the sea");
        let listed: Vec<&str> = exhibition
            .pictures
            .iter()
            .map(|p| p.file.as_str())
            .collect();
        assert_eq!(listed, names, "only the hung pictures");

        let json = exhibition.to_json();
        let read = Exhibition::parse(&json).expect("its own manifest reads");
        assert_eq!(read, exhibition, "the manifest round-trips exactly");

        let mut visit = read.visit();
        assert!(visit.is_view_only());
        assert_eq!(visit.space(), space);
        run(&mut visit, &Input::default(), 120);
        same(&hung_only(&visit), &hung_only(&home));
        // Opened again from the visit, it's the same exhibition.
        let again = Exhibition::of(&visit, &read.description);
        assert_eq!(again.space, read.space);
        assert_eq!(again.description, read.description);
        assert_eq!(again.pictures.len(), read.pictures.len());
    }
}

#[test]
fn a_visit_cant_be_changed() {
    let home = arranged(Space::Hall);
    let mut visit = Exhibition::of(&home, "").visit();
    run(&mut visit, &Input::default(), 60);
    let before = canvases(&visit);
    // Face p001 on the hall's north wall from two metres and click it,
    // scroll over it, click again: nothing is taken up or resized.
    visit.place_player(Vec3::new(-6.0, 1.6, -7.5), 0.0, 0.0);
    run(&mut visit, &CAPTURED, 3);
    visit.drain_events().for_each(drop);
    let click = Input {
        interact: true,
        ..CAPTURED
    };
    visit.frame(&click, FIXED_DT);
    let events: Vec<Event> = visit.drain_events().collect();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Activated(id) if id.as_str() == "p001.png")),
        "the click reached the picture: {events:?}"
    );
    assert_eq!(visit.held(), None);
    let grow = Input {
        scroll: -300.0,
        ..CAPTURED
    };
    for _ in 0..10 {
        visit.frame(&grow, FIXED_DT);
        visit.frame(&click, FIXED_DT);
    }
    run(&mut visit, &CAPTURED, 120);
    assert_eq!(visit.held(), None);
    same(&canvases(&visit), &before);
    // Nothing was added to it, nor is anything saved or reported changed.
    assert!(
        !visit
            .drain_events()
            .any(|e| matches!(e, Event::LayoutChanged | Event::PictureAdded { .. }))
    );
    // A visit has no store: closing it writes nothing anywhere.
    visit.flush();
    assert!(
        !visit
            .drain_events()
            .any(|e| matches!(e, Event::SaveFailed(_)))
    );
}

#[test]
fn a_manifest_is_read_strictly() {
    let good = Exhibition::of(&arranged(Space::Hall), "x").to_json();
    assert!(Exhibition::parse(&good).is_ok());
    let refused = |from: &str, to: &str| {
        let bad = good.replacen(from, to, 1);
        assert_ne!(bad, good, "{from:?} is in the manifest");
        assert!(Exhibition::parse(&bad).is_err(), "{to:?} was read");
    };
    refused("zyme-gallery-exhibition", "something-else");
    refused("\"version\": 1", "\"version\": 2");
    refused("\"space\": \"hall\"", "\"space\": \"attic\"");
    refused("\"file\": \"p001.png\"", "\"file\": \"../p001.png\"");
    refused("\"file\": \"p001.png\"", "\"file\": \"/etc/p001.png\"");
    refused("\"file\": \"p001.png\"", "\"file\": \"sub/p001.png\"");
    refused("\"file\": \"p001.png\"", "\"file\": \"p001.exe\"");
    refused("\"file\": \"p001.png\"", "\"file\": \"p002.png\"");
    refused("\"scale\": 1.25", "\"scale\": -1");
    refused("\"width\": 2400", "\"width\": 0");
    assert!(Exhibition::parse("[]").is_err());
    assert!(Exhibition::parse("not json").is_err());

    for name in ["a.png", "Summer 2026.JPG", "x.webp", "é.jpeg"] {
        assert!(exhibition::is_picture_name(name), "{name}");
    }
    for name in [
        "",
        "..",
        "../a.png",
        "a/b.png",
        "a\\b.png",
        "C:a.png",
        ".png",
        ".hidden.png",
        "a.svg",
        "a\u{0}.png",
    ] {
        assert!(!exhibition::is_picture_name(name), "{name:?}");
    }
    let long = "x".repeat(MAX_DESCRIPTION + 50);
    assert_eq!(
        exhibition::tidy_description(&long).chars().count(),
        MAX_DESCRIPTION
    );
}
